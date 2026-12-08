//! Seam 3: the links around a file. A plugin reads a file's backlinks,
//! outgoing links and unlinked mentions and the file you're looking at
//! under `workspace-read`, turns a mention into a link under
//! `link-mentions` and `workspace-read`, and opens a file at a range or its own page in the
//! side panel under `views`. Paths and ranges are checked before any
//! service sees them.

use crate::support;
use std::{
    ops::Range,
    sync::{Arc, Mutex},
};

use plugin_host::{
    Backlink, Event, FileRead, IncomingLink, LinkPlace, Listed, MentionLinker, MentioningFile,
    MentioningFiles, Navigation, ObjectRead, OutgoingLink, Placement, ServiceError, Services,
    Snippet, TextRange, UnlinkedMention, WorkspacePath, WorkspaceReads,
};
use support::plugins;

const READS: [&str; 2] = ["name = \"workspace-read\"", "name = \"views\""];
const ALL: [&str; 3] = [
    "name = \"workspace-read\"",
    "name = \"views\"",
    "name = \"link-mentions\"",
];

/// A workspace whose `Garden.md` has one backlink, one outgoing link and
/// one unlinked mention, and that records the calls that reach it.
#[derive(Default)]
struct Links {
    active: Option<&'static str>,
    calls: Mutex<Vec<String>>,
}

impl Links {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn garden(&self, call: &str, path: &WorkspacePath) -> Result<(), ServiceError> {
        self.calls.lock().unwrap().push(format!("{call} {path}"));
        if path.as_str() == "Garden.md" {
            Ok(())
        } else {
            Err(ServiceError::NotFound(path.to_string()))
        }
    }
}

fn snippet(before: &str, highlight: &str, after: &str) -> Option<Snippet> {
    Some(Snippet {
        before: before.into(),
        highlight: highlight.into(),
        after: after.into(),
    })
}

impl WorkspaceReads for Links {
    fn list_entries(&self) -> Result<Vec<Listed>, ServiceError> {
        Ok(Vec::new())
    }

    fn read_file(&self, path: &WorkspacePath) -> Result<FileRead, ServiceError> {
        Err(ServiceError::NotFound(path.to_string()))
    }

    fn read_object(&self, id: &str) -> Result<ObjectRead, ServiceError> {
        Err(ServiceError::NotFound(id.to_owned()))
    }

    fn read_object_at(&self, path: &WorkspacePath) -> Result<ObjectRead, ServiceError> {
        Err(ServiceError::NotFound(path.to_string()))
    }

    fn backlinks(&self, path: &WorkspacePath) -> Result<Vec<Backlink>, ServiceError> {
        self.garden("backlinks", path)?;
        Ok(vec![Backlink {
            path: "Notes/Plan.md".into(),
            title: "Plan".into(),
            revision: "rev-plan".into(),
            links: vec![
                IncomingLink {
                    place: LinkPlace::Body,
                    range: Some(TextRange { start: 6, end: 16 }),
                    snippet: snippet("Plant ", "[[Garden]]", " soon."),
                },
                IncomingLink {
                    place: LinkPlace::Property("project".into()),
                    range: None,
                    snippet: None,
                },
            ],
        }])
    }

    fn outgoing_links(&self, path: &WorkspacePath) -> Result<Vec<OutgoingLink>, ServiceError> {
        self.garden("outgoing", path)?;
        Ok(vec![OutgoingLink {
            target: "Beds".into(),
            fragment: Some("North".into()),
            path: None,
            title: "Beds".into(),
            embed: true,
            place: LinkPlace::Body,
            range: Some(TextRange { start: 0, end: 15 }),
        }])
    }

    fn unlinked_mentions(&self, path: &WorkspacePath) -> Result<MentioningFiles, ServiceError> {
        self.garden("unlinked", path)?;
        let files = vec![MentioningFile {
            path: "Diary.md".into(),
            title: "Diary".into(),
            revision: "rev-diary".into(),
            mentions: vec![UnlinkedMention {
                range: TextRange { start: 4, end: 10 },
                text: "garden".into(),
                snippet: snippet("The ", "garden", " grew."),
            }],
        }];
        // The search stopped early.
        Ok(MentioningFiles {
            files,
            complete: false,
        })
    }

    fn active_file(&self) -> Result<Option<WorkspacePath>, ServiceError> {
        self.calls.lock().unwrap().push("active-file".into());
        Ok(self.active.map(|path| WorkspacePath::new(path).unwrap()))
    }
}

/// Links mentions, refusing a revision other than `rev-diary`.
#[derive(Default)]
struct Linker(Mutex<Vec<String>>);

impl MentionLinker for Linker {
    fn link_mention(
        &self,
        source: &WorkspacePath,
        range: Range<usize>,
        expected_revision: &str,
        target: &WorkspacePath,
    ) -> Result<String, ServiceError> {
        self.0.lock().unwrap().push(format!(
            "{source} {}-{} {expected_revision} {target}",
            range.start, range.end
        ));
        if expected_revision == "rev-diary" {
            Ok("rev-linked".into())
        } else {
            Err(ServiceError::RevisionConflict(source.to_string()))
        }
    }
}

/// Records what a plugin asked to open.
#[derive(Default)]
struct Opener(Mutex<Vec<String>>);

impl Navigation for Opener {
    fn open_object(&self, id: &str, _placement: Placement) -> Result<(), ServiceError> {
        self.0.lock().unwrap().push(format!("object {id}"));
        Ok(())
    }

    fn open_page(&self, page: &str) -> Result<(), ServiceError> {
        self.0.lock().unwrap().push(format!("page {page}"));
        Ok(())
    }

    fn open_settings(&self, _section: plugin_host::SettingsSection) -> Result<(), ServiceError> {
        Ok(())
    }

    fn trash_object(&self, _id: &str) -> Result<(), ServiceError> {
        Ok(())
    }

    fn open_file(
        &self,
        path: &WorkspacePath,
        range: Option<Range<usize>>,
        placement: Placement,
    ) -> Result<(), ServiceError> {
        let range = range.map_or("-".to_owned(), |range| {
            format!("{}-{}", range.start, range.end)
        });
        self.0
            .lock()
            .unwrap()
            .push(format!("file {path} {range} {placement:?}"));
        Ok(())
    }

    fn open_page_in_side_panel(&self, page: &str) -> Result<(), ServiceError> {
        self.0.lock().unwrap().push(format!("side page {page}"));
        Ok(())
    }
}

struct Probe {
    plugin: Arc<plugin_host::RunningPlugin>,
    links: Arc<Links>,
    linker: Arc<Linker>,
    opener: Arc<Opener>,
    _folders: [tempfile::TempDir; 2],
}

impl Probe {
    fn texts(&self, page: &str) -> Vec<String> {
        plugins::texts(&self.plugin.render(page).unwrap())
    }
}

/// The probe with `capabilities`, on a workspace whose active file is
/// `active`.
fn probe(capabilities: &[&str], active: Option<&'static str>) -> Option<Probe> {
    let component = plugins::built("probe_plugin")?;
    let links = Arc::new(Links {
        active,
        ..Links::default()
    });
    let linker = Arc::new(Linker::default());
    let opener = Arc::new(Opener::default());
    let (plugin, folders) = plugins::running_as(
        "probe",
        &component,
        capabilities,
        Services {
            workspace: Some(links.clone()),
            links: Some(linker.clone()),
            navigation: Some(opener.clone()),
            ..Services::default()
        },
    );
    Some(Probe {
        plugin,
        links,
        linker,
        opener,
        _folders: folders,
    })
}

#[test]
fn backlinks_outgoing_links_and_mentions_cross_with_ranges_and_snippets() {
    let Some(probe) = probe(&READS, None) else {
        return;
    };

    assert_eq!(
        probe.texts("backlinks:Garden.md"),
        [
            "backlink Notes/Plan.md title Plan revision rev-plan",
            "link body range 6-16 snippet Plant [[[Garden]]] soon.",
            "link property:project range - snippet -",
        ]
    );
    assert_eq!(
        probe.texts("outgoing:Garden.md"),
        ["outgoing Beds fragment North path - title Beds embed true body range 0-15"]
    );
    assert_eq!(
        probe.texts("unlinked:Garden.md"),
        [
            "mentioned Diary.md title Diary revision rev-diary",
            "mention garden range 4-10 snippet The [garden] grew.",
            "complete false",
        ]
    );
    assert_eq!(
        probe.texts("backlinks:Gone.md"),
        ["error not-found Gone.md"]
    );
}

#[test]
fn a_path_that_leaves_the_workspace_reaches_no_service() {
    let Some(probe) = probe(&ALL, None) else {
        return;
    };

    for path in [
        "../Garden.md",
        "/Garden.md",
        "Notes/./Garden.md",
        "a\\b.md",
        "",
    ] {
        assert_eq!(
            probe.texts(&format!("backlinks:{path}")),
            [format!("error invalid-path {path}")]
        );
        assert_eq!(
            probe.texts(&format!("outgoing:{path}")),
            [format!("error invalid-path {path}")]
        );
        assert_eq!(
            probe.texts(&format!("unlinked:{path}")),
            [format!("error invalid-path {path}")]
        );
    }
    assert_eq!(
        probe.texts("link-mention:../Diary.md:4:10:rev-diary:Garden.md"),
        ["error invalid-path ../Diary.md"]
    );
    assert_eq!(
        probe.texts("link-mention:Diary.md:4:10:rev-diary:/Garden.md"),
        ["error invalid-path /Garden.md"]
    );
    assert!(probe.links.calls().is_empty(), "{:?}", probe.links.calls());
    assert!(probe.linker.0.lock().unwrap().is_empty());
}

#[test]
fn each_call_needs_its_capability() {
    let Some(views) = probe(&["name = \"views\""], Some("Garden.md")) else {
        return;
    };
    for page in [
        "backlinks:Garden.md",
        "outgoing:Garden.md",
        "unlinked:Garden.md",
        "active-file",
    ] {
        assert_eq!(
            views.texts(page),
            ["error capability-not-declared workspace-read"],
            "{page}"
        );
    }
    assert_eq!(
        views.texts("link-mention:Diary.md:4:10:rev-diary:Garden.md"),
        ["error capability-not-declared link-mentions"]
    );
    assert!(views.links.calls().is_empty());
    assert!(views.linker.0.lock().unwrap().is_empty());

    // What you're looking at is for a plugin that shows you something.
    let Some(reads) = probe(
        &["name = \"workspace-read\"", "name = \"tools\""],
        Some("Garden.md"),
    ) else {
        return;
    };
    assert_eq!(
        reads.plugin.call_tool("active-file", "{}").unwrap(),
        Ok("error capability-not-declared views".to_owned())
    );
    assert!(reads.links.calls().is_empty());

    // Linking a mention tells which files exist, so it needs
    // `workspace-read` too.
    let Some(linker) = probe(
        &["name = \"views\"", "name = \"link-mentions\""],
        Some("Garden.md"),
    ) else {
        return;
    };
    for page in [
        "link-mention:Diary.md:4:10:rev-diary:Garden.md",
        "link-mention:Gone.md:4:10:rev-diary:Garden.md",
    ] {
        assert_eq!(
            linker.texts(page),
            ["error capability-not-declared workspace-read"],
            "{page}"
        );
    }
    assert!(linker.linker.0.lock().unwrap().is_empty());
}

#[test]
fn the_active_file_reads_as_its_path_or_none() {
    let Some(looking) = probe(&READS, Some("Notes/Plan.md")) else {
        return;
    };
    assert_eq!(looking.texts("active-file"), ["active Notes/Plan.md"]);
    assert_eq!(looking.links.calls(), ["active-file"]);

    let Some(none) = probe(&READS, None) else {
        return;
    };
    assert_eq!(none.texts("active-file"), ["active -"]);
}

#[test]
fn a_mention_turns_into_a_link_with_its_revision_checked() {
    let Some(probe) = probe(&ALL, None) else {
        return;
    };

    assert_eq!(
        probe.texts("link-mention:Diary.md:4:10:rev-diary:Garden.md"),
        ["linked rev-linked"]
    );
    assert_eq!(
        probe.texts("link-mention:Diary.md:4:10:rev-old:Garden.md"),
        ["error revision-conflict Diary.md"]
    );
    // A range that ends before it starts reaches no service.
    assert_eq!(
        probe.texts("link-mention:Diary.md:10:4:rev-diary:Garden.md"),
        ["error failed A text range must end at or after its start."]
    );
    assert_eq!(
        *probe.linker.0.lock().unwrap(),
        [
            "Diary.md 4-10 rev-diary Garden.md",
            "Diary.md 4-10 rev-old Garden.md",
        ]
    );
}

#[test]
fn a_press_opens_a_file_at_a_range_or_a_page_in_the_side_panel() {
    let Some(probe) = probe(&READS, None) else {
        return;
    };

    for node in [
        "open-file:Notes/Plan.md:6-16:preview",
        "open-file:Report.pdf:-:new-tab",
        "open-file:../Plan.md:-:preview",
        "open-file:Plan.md:9-2:preview",
        "open-side-page:events",
    ] {
        probe
            .plugin
            .handle_event("hello", &Event::Pressed(node.into()))
            .unwrap();
    }

    assert_eq!(
        *probe.opener.0.lock().unwrap(),
        [
            "file Notes/Plan.md 6-16 Placement::Preview",
            "file Report.pdf - Placement::NewTab",
            "side page events",
        ]
    );
    assert_eq!(
        probe.texts("events"),
        [
            "hello open ok",
            "hello open ok",
            "hello open error invalid-path ../Plan.md",
            "hello open error failed A text range must end at or after its start.",
            "hello open ok",
        ]
    );
}

#[test]
fn opening_a_file_needs_views() {
    let Some(probe) = probe(&["name = \"workspace-read\""], None) else {
        return;
    };
    // Without `views` Noura never sends the plugin a press.
    assert_eq!(
        probe
            .plugin
            .handle_event(
                "hello",
                &Event::Pressed("open-file:Plan.md:-:preview".into())
            )
            .unwrap_err(),
        plugin_host::PluginError::CapabilityNotDeclared {
            capability: "views"
        }
    );
    assert!(probe.opener.0.lock().unwrap().is_empty());
}
