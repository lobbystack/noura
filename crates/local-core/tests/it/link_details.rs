//! Backlinks with their links, outgoing links, aliases and unlinked
//! mentions: the index finds the files, and the engine reads each one, so
//! every range points into the file on disk at the revision it reports.
//! Ranges index the text `read_raw_markdown` gives, without a byte-order
//! mark and with LF line breaks.

use std::path::Path;

use local_core::{
    Backlink, LinkMention, LinkPlace, UnlinkedMention, UnlinkedMentions, WorkspaceEngine,
};
use tempfile::TempDir;

const GARDEN: &str = "project_01j00000000000000000000001";
const TASK: &str = "task_01j00000000000000000000002";

struct Fixture {
    root: TempDir,
    app_data: TempDir,
    engine: Option<WorkspaceEngine>,
}

impl Fixture {
    fn new(files: &[(&str, &str)]) -> Self {
        let root = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        for (path, text) in files {
            write(root.path(), path, text.as_bytes());
        }
        let engine = WorkspaceEngine::create_with_app_data(root.path(), app_data.path()).unwrap();
        engine.reconcile().unwrap();
        Self {
            root,
            app_data,
            engine: Some(engine),
        }
    }

    fn engine(&self) -> &WorkspaceEngine {
        self.engine.as_ref().unwrap()
    }

    fn read(&self, path: &str) -> Vec<u8> {
        std::fs::read(self.root.path().join(path)).unwrap()
    }

    /// The file's text as the editor reads it, which ranges index, and
    /// the revision of its bytes.
    fn text(&self, path: &str) -> (String, String) {
        let read = self.engine().read_raw_markdown(path).unwrap();
        assert_eq!(read.revision, workspace_format::revision(&self.read(path)));
        (read.body, read.revision)
    }

    fn write(&self, path: &str, text: &str) {
        write(self.root.path(), path, text.as_bytes());
    }

    /// Close the engine, delete every file of its index, and open the
    /// workspace again, as after you delete `index.sqlite`.
    fn delete_index_and_reopen(&mut self) {
        let index = self.engine().index_path().to_owned();
        drop(self.engine.take());
        let folder = index.parent().unwrap();
        let name = index.file_name().unwrap().to_str().unwrap().to_owned();
        for entry in std::fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name().to_str().unwrap().starts_with(&name) {
                std::fs::remove_file(entry.path()).unwrap();
            }
        }
        assert!(!index.exists());
        let engine =
            WorkspaceEngine::open_with_app_data(self.root.path(), self.app_data.path()).unwrap();
        engine.reconcile().unwrap();
        self.engine = Some(engine);
    }
}

fn write(root: &Path, path: &str, bytes: &[u8]) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn project(id: &str) -> String {
    format!(
        "---\nid: {id}\ntype: project\naliases: [Backyard, Plot]\n---\nOverview of [[Garden]].\n"
    )
}

fn task(id: &str) -> String {
    format!(
        "---\nid: {id}\ntype: task\nstatus: todo\nproject: '[[Garden]]'\nrelated: ['[[Garden#Beds]]', '[[Plan]]']\n---\nSee [[Garden]].\n"
    )
}

const PLAN: &str = "Start with [[Garden#Beds|the beds]], then ![[Garden]].\n\
                    `[[Garden]]` stays.\n```\n[[Garden]]\n```\nThe garden needs [[Soil]].\n";

fn workspace() -> Fixture {
    Fixture::new(&[
        ("Projects/Garden/Garden.md", &project(GARDEN)),
        ("Tasks/Weed.md", &task(TASK)),
        ("Notes/Plan.md", PLAN),
        ("Notes/Other.md", "Nothing about it.\n"),
    ])
}

/// Each mention's text in the file, or its property's name.
fn shown(fixture: &Fixture, backlinks: &[Backlink]) -> Vec<(String, Vec<String>)> {
    backlinks
        .iter()
        .map(|backlink| {
            let (text, revision) = fixture.text(&backlink.source);
            assert_eq!(backlink.revision, revision, "{}", backlink.source);
            let mentions = backlink
                .mentions
                .iter()
                .map(|mention| match mention {
                    LinkMention {
                        place: LinkPlace::Body,
                        range: Some(range),
                    } => text[range.clone()].to_owned(),
                    LinkMention {
                        place: LinkPlace::Property(name),
                        range: None,
                    } => format!("property {name}"),
                    other => panic!("unexpected mention {other:?}"),
                })
                .collect();
            (backlink.source.clone(), mentions)
        })
        .collect()
}

fn pairs(found: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    found
        .iter()
        .map(|(source, mentions)| {
            (
                (*source).to_owned(),
                mentions.iter().map(|text| (*text).to_owned()).collect(),
            )
        })
        .collect()
}

/// Each mention's file and text, once the search read every file.
fn mentions(fixture: &Fixture, found: &UnlinkedMentions) -> Vec<(String, String)> {
    assert!(found.complete);
    found
        .mentions
        .iter()
        .map(|mention| {
            let (text, revision) = fixture.text(&mention.source);
            assert_eq!(mention.revision, revision);
            assert_eq!(text[mention.range.clone()], mention.text);
            (mention.source.clone(), mention.text.clone())
        })
        .collect()
}

#[test]
fn backlinks_report_each_link_in_bodies_and_properties_but_not_in_code_or_the_file_itself() {
    let fixture = workspace();
    let found = fixture
        .engine()
        .backlink_details("Projects/Garden/Garden.md")
        .unwrap();
    assert_eq!(
        shown(&fixture, &found),
        pairs(&[
            (
                "Notes/Plan.md",
                &["[[Garden#Beds|the beds]]", "![[Garden]]"]
            ),
            (
                "Tasks/Weed.md",
                &["[[Garden]]", "property project", "property related"]
            ),
        ])
    );
    assert!(
        fixture
            .engine()
            .backlink_details("Notes/Other.md")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn ranges_index_the_text_without_the_byte_order_mark_and_with_lf_line_breaks() {
    let windows =
        "\u{feff}---\r\ntitle: '[[Garden]]'\r\n---\r\nOne\r\nTwo\r\n\r\nÉté: [[Garden]] garden\r\n";
    let fixture = Fixture::new(&[("Garden.md", "Garden.\n"), ("Notes/Windows.md", windows)]);
    let text = "---\ntitle: '[[Garden]]'\n---\nOne\nTwo\n\nÉté: [[Garden]] garden\n";
    assert_eq!(fixture.text("Notes/Windows.md").0, text);
    let link = text.find("[[Garden]] garden").unwrap();
    let mention = text.rfind("garden").unwrap();

    let found = fixture.engine().backlink_details("Garden.md").unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].mentions,
        [
            LinkMention {
                place: LinkPlace::Body,
                range: Some(link..link + "[[Garden]]".len()),
            },
            LinkMention {
                place: LinkPlace::Property("title".into()),
                range: None,
            },
        ]
    );
    let outgoing = fixture.engine().outgoing_links("Notes/Windows.md").unwrap();
    assert_eq!(outgoing[0].range, Some(link..link + "[[Garden]]".len()));
    let mentions = fixture
        .engine()
        .unlinked_mentions("Garden.md")
        .unwrap()
        .mentions;
    assert_eq!(mentions.len(), 1);
    assert_eq!(mentions[0].range, mention..mention + "garden".len());
}

#[test]
fn a_rebuilt_index_finds_the_same_links_aliases_and_mentions() {
    let mut fixture = workspace();
    let garden = "Projects/Garden/Garden.md";
    let before = (
        fixture.engine().backlink_details(garden).unwrap(),
        fixture.engine().outgoing_links("Tasks/Weed.md").unwrap(),
        fixture.engine().link_aliases().unwrap(),
        fixture.engine().unlinked_mentions(garden).unwrap(),
    );
    assert!(!before.0.is_empty() && !before.2.is_empty() && !before.3.mentions.is_empty());

    fixture.delete_index_and_reopen();

    let after = (
        fixture.engine().backlink_details(garden).unwrap(),
        fixture.engine().outgoing_links("Tasks/Weed.md").unwrap(),
        fixture.engine().link_aliases().unwrap(),
        fixture.engine().unlinked_mentions(garden).unwrap(),
    );
    assert_eq!(after, before);

    fixture.engine().rebuild_index().unwrap();
    assert_eq!(fixture.engine().backlink_details(garden).unwrap(), before.0);
}

#[test]
fn external_edits_change_backlinks_and_a_stale_index_reports_only_what_files_hold() {
    let fixture = workspace();
    let garden = "Projects/Garden/Garden.md";
    fixture.write("Notes/New.md", "A new link to [[garden]].\n");
    fixture.engine().reconcile().unwrap();
    let sources = |fixture: &Fixture| -> Vec<String> {
        fixture
            .engine()
            .backlink_details(garden)
            .unwrap()
            .into_iter()
            .map(|backlink| backlink.source)
            .collect()
    };
    assert_eq!(
        sources(&fixture),
        ["Notes/New.md", "Notes/Plan.md", "Tasks/Weed.md"]
    );

    // Another app removes the link and moves the rest of the text; the
    // index hasn't seen the edit yet.
    fixture.write("Notes/Plan.md", "No links now.\n");
    fixture.write("Notes/New.md", "Moved: x [[Garden]].\n");
    let found = fixture.engine().backlink_details(garden).unwrap();
    assert_eq!(
        shown(&fixture, &found),
        pairs(&[
            ("Notes/New.md", &["[[Garden]]"]),
            (
                "Tasks/Weed.md",
                &["[[Garden]]", "property project", "property related"]
            ),
        ])
    );

    fixture.engine().reconcile().unwrap();
    assert_eq!(sources(&fixture), ["Notes/New.md", "Tasks/Weed.md"]);
}

#[test]
fn backlinks_follow_moves_and_renames() {
    let fixture = workspace();
    fixture
        .engine()
        .move_file("Notes/Plan.md", "Archive/Plan.md")
        .unwrap();
    let revision = fixture.engine().read_object(GARDEN).unwrap().revision;
    fixture
        .engine()
        .move_object(GARDEN, "Projects/Garden/Orchard.md", &revision)
        .unwrap();

    let found = fixture
        .engine()
        .backlink_details("Projects/Garden/Orchard.md")
        .unwrap();
    assert_eq!(
        shown(&fixture, &found),
        pairs(&[
            (
                "Archive/Plan.md",
                &["[[Orchard#Beds|the beds]]", "![[Orchard]]"]
            ),
            (
                "Tasks/Weed.md",
                &["[[Orchard]]", "property project", "property related"]
            ),
        ])
    );
    assert!(
        fixture
            .engine()
            .backlink_details("Projects/Garden/Garden.md")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn two_files_sharing_a_title_each_get_their_own_backlinks() {
    let fixture = Fixture::new(&[
        ("Home/Plan.md", "Home plan.\n"),
        ("Work/Plan.md", "Work plan.\n"),
        ("Work/Notes.md", "[[Plan]] here is the work plan.\n"),
        ("Index.md", "[[Home/Plan]] and [[Work/Plan]]\n"),
    ]);
    let work = fixture.engine().backlink_details("Work/Plan.md").unwrap();
    assert_eq!(
        shown(&fixture, &work),
        pairs(&[
            ("Index.md", &["[[Work/Plan]]"]),
            ("Work/Notes.md", &["[[Plan]]"]),
        ])
    );
    let home = fixture.engine().backlink_details("Home/Plan.md").unwrap();
    assert_eq!(
        shown(&fixture, &home),
        pairs(&[("Index.md", &["[[Home/Plan]]"])])
    );
}

#[test]
fn a_pdf_has_backlinks_and_outgoing_links_lead_to_it() {
    let fixture = Fixture::new(&[
        ("Files/Report.pdf", "%PDF-1.4\n"),
        (
            "Files/Summary.md",
            "Read ![[Report.pdf#page=2]] and [[Missing]].\n",
        ),
        ("Notes/Elsewhere.md", "See [[Files/Report.pdf]].\n"),
    ]);
    let found = fixture
        .engine()
        .backlink_details("Files/Report.pdf")
        .unwrap();
    assert_eq!(
        shown(&fixture, &found),
        pairs(&[
            ("Files/Summary.md", &["![[Report.pdf#page=2]]"]),
            ("Notes/Elsewhere.md", &["[[Files/Report.pdf]]"]),
        ])
    );

    let links = fixture.engine().outgoing_links("Files/Summary.md").unwrap();
    let summary: Vec<_> = links
        .iter()
        .map(|link| {
            (
                link.target.as_str(),
                link.fragment.as_deref(),
                link.resolved.as_deref(),
                link.embed,
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("Report.pdf", Some("page=2"), Some("Files/Report.pdf"), true),
            ("Missing", None, None, false),
        ]
    );
    assert!(
        fixture
            .engine()
            .outgoing_links("Files/Report.pdf")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn outgoing_links_come_in_file_order_body_first() {
    let fixture = workspace();
    let links = fixture.engine().outgoing_links("Tasks/Weed.md").unwrap();
    let text = fixture.text("Tasks/Weed.md").0;
    let summary: Vec<_> = links
        .iter()
        .map(|link| {
            (
                link.target.as_str(),
                link.fragment.as_deref(),
                link.resolved.as_deref(),
                link.place.clone(),
                link.range.clone().map(|range| text[range].to_owned()),
            )
        })
        .collect();
    let garden = Some("Projects/Garden/Garden.md");
    assert_eq!(
        summary,
        [
            (
                "Garden",
                None,
                garden,
                LinkPlace::Body,
                Some("[[Garden]]".to_owned())
            ),
            (
                "Garden",
                None,
                garden,
                LinkPlace::Property("project".into()),
                None
            ),
            (
                "Garden",
                Some("Beds"),
                garden,
                LinkPlace::Property("related".into()),
                None
            ),
            (
                "Plan",
                None,
                Some("Notes/Plan.md"),
                LinkPlace::Property("related".into()),
                None
            ),
        ]
    );
    // The file's link to itself counts as an outgoing link.
    let own = fixture
        .engine()
        .outgoing_links("Projects/Garden/Garden.md")
        .unwrap();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].resolved, garden.map(str::to_owned));
    assert!(
        fixture
            .engine()
            .outgoing_links("../outside.md")
            .is_err_and(|error| error.code == "unsafe_path")
    );
}

#[test]
fn aliases_come_from_frontmatter_and_follow_edits() {
    let mut fixture = Fixture::new(&[
        (
            "Garden.md",
            &format!(
                "---\nid: {GARDEN}\ntype: project\naliases: [Backyard, ' backyard ', Plot]\n---\n"
            ),
        ),
        ("Plain.md", "---\naliases: Kitchen\n---\nBody.\n"),
        ("Broken.md", "---\naliases: [Oops\n---\nBody.\n"),
        ("None.md", "No frontmatter.\n"),
    ]);
    let pairs =
        |fixture: &Fixture| -> Vec<(String, String)> { fixture.engine().link_aliases().unwrap() };
    let owned = |found: &[(&str, &str)]| -> Vec<(String, String)> {
        found
            .iter()
            .map(|(alias, path)| ((*alias).to_owned(), (*path).to_owned()))
            .collect()
    };
    assert_eq!(
        pairs(&fixture),
        owned(&[
            ("Backyard", "Garden.md"),
            ("Plot", "Garden.md"),
            ("Kitchen", "Plain.md"),
        ])
    );

    fixture.write("Plain.md", "---\naliases: [Pantry, Larder]\n---\nBody.\n");
    fixture.write("Broken.md", "---\naliases: [Fixed]\n---\nBody.\n");
    fixture.engine().reconcile().unwrap();
    let edited = owned(&[
        ("Fixed", "Broken.md"),
        ("Backyard", "Garden.md"),
        ("Plot", "Garden.md"),
        ("Pantry", "Plain.md"),
        ("Larder", "Plain.md"),
    ]);
    assert_eq!(pairs(&fixture), edited);

    fixture.delete_index_and_reopen();
    assert_eq!(pairs(&fixture), edited);

    // An alias doesn't change where a link leads.
    assert_eq!(
        fixture.engine().resolve_link(None, "[[Backyard]]").unwrap(),
        None
    );
}

#[test]
fn unlinked_mentions_skip_links_code_frontmatter_and_the_file_itself() {
    let fixture = workspace();
    fixture.write(
        "Notes/Diary.md",
        "---\ntitle: Garden\n---\nThe GARDEN grew. [[Garden]] and `garden` and\n\
         ```\ngarden\n```\nmy backyard, the plot, gardening, https://garden.example #garden\n",
    );
    fixture.write("Notes/Unicode.md", "Été au garden-party, plot\u{e9}.\n");
    fixture.engine().reconcile().unwrap();

    let found = fixture
        .engine()
        .unlinked_mentions("Projects/Garden/Garden.md")
        .unwrap();
    let owned = |found: &[(&str, &str)]| -> Vec<(String, String)> {
        found
            .iter()
            .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
            .collect()
    };
    assert_eq!(
        mentions(&fixture, &found),
        owned(&[
            ("Notes/Diary.md", "GARDEN"),
            ("Notes/Diary.md", "backyard"),
            ("Notes/Diary.md", "plot"),
            ("Notes/Plan.md", "garden"),
            ("Notes/Unicode.md", "garden"),
        ])
    );
    assert!(
        fixture
            .engine()
            .unlinked_mentions("Notes/Missing.md")
            .is_err_and(|error| error.code == "link_target_missing")
    );
}

/// The mention of `text` in `source` that `unlinked_mentions` reports for
/// `target`.
fn mention_of(fixture: &Fixture, target: &str, source: &str, text: &str) -> UnlinkedMention {
    fixture
        .engine()
        .unlinked_mentions(target)
        .unwrap()
        .mentions
        .into_iter()
        .find(|mention| mention.source == source && mention.text == text)
        .unwrap_or_else(|| panic!("no mention of {text} in {source}"))
}

#[test]
fn linking_a_mention_writes_only_the_link_and_keeps_every_other_byte() {
    let garden = "Projects/Garden/Garden.md";
    // A CRLF file with a byte-order mark, frontmatter, and one LF line.
    let fixture = Fixture::new(&[
        (garden, &project(GARDEN)),
        (
            "Notes/Log.md",
            "\u{feff}---\r\ntags: [log]\r\n---\r\n# Log\r\n\r\nMonday.\n\
             Tuesday: the garden grows.\r\nBackyard too, and Garden.\r\n```\r\ngarden\r\n```\r\n",
        ),
    ]);
    let mut text = fixture.text("Notes/Log.md").0;
    for (mention, link) in [
        ("garden", "[[Garden|garden]]"),
        ("Backyard", "[[Garden|Backyard]]"),
        ("Garden", "[[Garden]]"),
    ] {
        let found = mention_of(&fixture, garden, "Notes/Log.md", mention);
        assert_eq!(text[found.range.clone()], *mention);
        let revision = fixture
            .engine()
            .link_mention("Notes/Log.md", found.range.clone(), &found.revision, garden)
            .unwrap();
        // The bytes are on disk when the call returns.
        assert_eq!(
            revision,
            workspace_format::revision(&fixture.read("Notes/Log.md"))
        );
        text.replace_range(found.range, link);
        assert_eq!(fixture.text("Notes/Log.md").0, text);
    }
    assert_eq!(
        String::from_utf8(fixture.read("Notes/Log.md")).unwrap(),
        "\u{feff}---\r\ntags: [log]\r\n---\r\n# Log\r\n\r\nMonday.\n\
         Tuesday: the [[Garden|garden]] grows.\r\n[[Garden|Backyard]] too, and [[Garden]].\r\n\
         ```\r\ngarden\r\n```\r\n"
    );
    assert!(
        fixture
            .engine()
            .unlinked_mentions(garden)
            .unwrap()
            .mentions
            .is_empty()
    );
    let found = fixture.engine().backlink_details(garden).unwrap();
    assert_eq!(
        shown(&fixture, &found),
        pairs(&[(
            "Notes/Log.md",
            &["[[Garden|garden]]", "[[Garden|Backyard]]", "[[Garden]]"]
        )])
    );
}

#[test]
fn a_mention_of_a_shared_title_links_by_path() {
    let fixture = Fixture::new(&[
        ("Home/Plan.md", "Home plan.\n"),
        ("Work/Plan.md", "Work plan.\n"),
        ("Notes/Today.md", "Review the plan.\n"),
    ]);
    let found = mention_of(&fixture, "Work/Plan.md", "Notes/Today.md", "plan");
    fixture
        .engine()
        .link_mention(
            "Notes/Today.md",
            found.range,
            &found.revision,
            "Work/Plan.md",
        )
        .unwrap();
    assert_eq!(
        fixture.read("Notes/Today.md"),
        b"Review the [[Work/Plan|plan]].\n"
    );
    assert_eq!(
        fixture
            .engine()
            .resolve_link(Some("Notes/Today.md"), "[[Work/Plan]]")
            .unwrap()
            .as_deref(),
        Some("Work/Plan.md")
    );
}

#[test]
fn linking_a_mention_refuses_a_changed_file_a_range_that_is_no_mention_and_unsafe_paths() {
    let garden = "Projects/Garden/Garden.md";
    let fixture = workspace();
    let found = mention_of(&fixture, garden, "Notes/Plan.md", "garden");
    let before = fixture.read("Notes/Plan.md");
    let refused = |source: &str, range: std::ops::Range<usize>, revision: &str, target: &str| {
        fixture
            .engine()
            .link_mention(source, range, revision, target)
            .unwrap_err()
            .code
    };

    // A stale revision.
    let stale = workspace_format::revision(b"older bytes");
    assert_eq!(
        refused("Notes/Plan.md", found.range.clone(), &stale, garden),
        "revision_conflict"
    );
    // A range inside a link, in code, cut short, or of another word.
    let text = String::from_utf8(before.clone()).unwrap();
    let in_link = text.find("Garden#Beds").unwrap();
    let in_code = text.find("`[[Garden]]`").unwrap() + 3;
    for range in [
        in_link..in_link + 6,
        in_code..in_code + 6,
        found.range.start..found.range.end - 1,
        0..5,
        text.len()..text.len() + 6,
    ] {
        assert_eq!(
            refused("Notes/Plan.md", range, &found.revision, garden),
            "mention_changed"
        );
    }
    // A file that names nothing else, or the target itself.
    assert_eq!(
        refused(
            "Notes/Plan.md",
            found.range.clone(),
            &found.revision,
            "Notes/Other.md"
        ),
        "mention_changed"
    );
    assert_eq!(
        refused(garden, 0..6, &found.revision, garden),
        "mention_in_target"
    );
    // Paths that leave the workspace, and a target that's gone.
    assert_eq!(
        refused("../Plan.md", found.range.clone(), &found.revision, garden),
        "unsafe_path"
    );
    assert_eq!(
        refused(
            "Notes/Plan.md",
            found.range.clone(),
            &found.revision,
            "../x.md"
        ),
        "unsafe_path"
    );
    assert_eq!(
        refused(
            "Notes/Plan.md",
            found.range.clone(),
            &found.revision,
            "Gone.md"
        ),
        "link_target_missing"
    );
    assert_eq!(fixture.read("Notes/Plan.md"), before);

    // Another app's edit moves the mention: the old range no longer is one.
    fixture.write("Notes/Plan.md", &format!("Moved. {text}"));
    let revision = workspace_format::revision(&fixture.read("Notes/Plan.md"));
    assert_eq!(
        refused("Notes/Plan.md", found.range.clone(), &revision, garden),
        "mention_changed"
    );
}

#[test]
fn unlinked_mentions_ignore_case_in_any_script_and_read_names_as_plain_text() {
    let fixture = Fixture::new(&[
        ("Été.md", "Summer.\n"),
        ("NEAR(goals) OR NOT -draft^.md", "Plan.\n"),
        (
            "Notes/A.md",
            "ÉTÉ was long. Our near(goals) or not -draft^ are set.\n",
        ),
        ("Notes/B.md", "Goals near or not draft, l'été.\n"),
    ]);
    let summer = fixture.engine().unlinked_mentions("Été.md").unwrap();
    assert_eq!(
        mentions(&fixture, &summer),
        [
            ("Notes/A.md".to_owned(), "ÉTÉ".to_owned()),
            ("Notes/B.md".to_owned(), "été".to_owned()),
        ]
    );
    let goals = fixture
        .engine()
        .unlinked_mentions("NEAR(goals) OR NOT -draft^.md")
        .unwrap();
    assert_eq!(
        mentions(&fixture, &goals),
        [(
            "Notes/A.md".to_owned(),
            "near(goals) or not -draft^".to_owned()
        )]
    );
}

#[test]
fn linking_a_mention_in_a_table_row_escapes_the_pipe_before_the_label() {
    let garden = "Projects/Garden/Garden.md";
    let fixture = Fixture::new(&[
        (garden, &project(GARDEN)),
        (
            "Notes/Beds.md",
            "| Bed | Where |\n| --- | --- |\n| One | the garden |\n\nThe garden.\n",
        ),
    ]);
    for mention in ["garden", "garden"] {
        let found = mention_of(&fixture, garden, "Notes/Beds.md", mention);
        fixture
            .engine()
            .link_mention("Notes/Beds.md", found.range, &found.revision, garden)
            .unwrap();
    }
    assert_eq!(
        String::from_utf8(fixture.read("Notes/Beds.md")).unwrap(),
        "| Bed | Where |\n| --- | --- |\n| One | the [[Garden\\|garden]] |\n\nThe [[Garden|garden]].\n"
    );
    let found = fixture.engine().backlink_details(garden).unwrap();
    assert_eq!(
        shown(&fixture, &found),
        pairs(&[(
            "Notes/Beds.md",
            &["[[Garden\\|garden]]", "[[Garden|garden]]"]
        )])
    );
    let outgoing = fixture.engine().outgoing_links("Notes/Beds.md").unwrap();
    assert!(
        outgoing
            .iter()
            .all(|link| link.target == "Garden" && link.resolved.as_deref() == Some(garden))
    );
    assert!(
        fixture
            .engine()
            .unlinked_mentions(garden)
            .unwrap()
            .mentions
            .is_empty()
    );
}

/// Everything the Links panel reads to draw the links around `path`: its
/// backlinks, its outgoing links and its unlinked mentions, with the text
/// of each file that holds one.
fn draw(engine: &WorkspaceEngine, path: &str) -> Vec<String> {
    let mut drawn = Vec::new();
    for backlink in engine.backlink_details(path).unwrap() {
        let text = engine
            .link_text(&backlink.source, &backlink.revision)
            .unwrap();
        drawn.extend(
            backlink
                .mentions
                .iter()
                .filter_map(|mention| mention.range.clone())
                .map(|range| format!("{}: {}", backlink.source, &text[range])),
        );
    }
    for link in engine.outgoing_links(path).unwrap() {
        drawn.push(format!("to {:?}", link.resolved));
    }
    for mention in engine.unlinked_mentions(path).unwrap().mentions {
        let text = engine
            .link_text(&mention.source, &mention.revision)
            .unwrap();
        drawn.push(format!("{}: {}", mention.source, &text[mention.range]));
    }
    drawn
}

#[test]
fn drawing_the_links_again_reads_no_file_until_one_changes() {
    let garden = "Projects/Garden/Garden.md";
    let fixture = workspace();
    let engine = fixture.engine();
    let reads = || engine.link_file_reads_for_testing();
    let first = draw(engine, garden);
    let after_first = reads();
    assert!(after_first > 0);
    assert_eq!(draw(engine, garden), first);
    assert_eq!(reads(), after_first);

    // Another app edits a linking file: the next draw reads it once.
    fixture.write("Notes/Plan.md", "Now [[Garden]], and the garden.\n");
    engine.reconcile().unwrap();
    let edited = draw(engine, garden);
    assert!(edited.contains(&"Notes/Plan.md: [[Garden]]".to_owned()));
    assert!(edited.contains(&"Notes/Plan.md: garden".to_owned()));
    assert_eq!(reads(), after_first + 1);
    assert_eq!(draw(engine, garden), edited);
    assert_eq!(reads(), after_first + 1);

    // Linking a mention writes the file: the next draw reads it once.
    let found = mention_of(&fixture, garden, "Notes/Plan.md", "garden");
    engine
        .link_mention("Notes/Plan.md", found.range, &found.revision, garden)
        .unwrap();
    let linked = draw(engine, garden);
    assert!(linked.contains(&"Notes/Plan.md: [[Garden|garden]]".to_owned()));
    let after_link = reads();
    assert_eq!(draw(engine, garden), linked);
    assert_eq!(reads(), after_link);

    // A file the index hasn't seen yet reads from disk, at its revision.
    fixture.write("Notes/Fresh.md", "Fresh [[Garden]].\n");
    let revision = workspace_format::revision(&fixture.read("Notes/Fresh.md"));
    assert_eq!(
        engine.link_text("Notes/Fresh.md", &revision).as_deref(),
        Some("Fresh [[Garden]].\n")
    );
    assert_eq!(engine.link_text("Notes/Fresh.md", "other"), None);
}

#[test]
fn a_stale_index_with_a_kept_file_still_reports_what_the_file_holds() {
    let garden = "Projects/Garden/Garden.md";
    let fixture = workspace();
    let engine = fixture.engine();
    draw(engine, garden);
    // Same size, other bytes: the modification time tells the change.
    let plan = String::from_utf8(fixture.read("Notes/Plan.md")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    fixture.write("Notes/Plan.md", &plan.replace("![[Garden]]", "![[Garten]]"));
    let found = engine.backlink_details(garden).unwrap();
    assert_eq!(
        shown(&fixture, &found),
        pairs(&[
            ("Notes/Plan.md", &["[[Garden#Beds|the beds]]"]),
            (
                "Tasks/Weed.md",
                &["[[Garden]]", "property project", "property related"]
            ),
        ])
    );
}

#[test]
fn unlinked_mentions_say_when_they_stop_early_and_read_unlinked_files_first() {
    let mut files: Vec<(String, String)> = vec![("Garden.md".into(), "Garden.\n".into())];
    // The first file by path links the garden too, so it comes last.
    files.push(("Notes/A.md".into(), "[[Garden]] and the garden.\n".into()));
    for at in 0..local_core::MAX_UNLINKED_MENTION_SOURCES {
        files.push((format!("Notes/N{at:03}.md"), "The garden.\n".into()));
    }
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let fixture = Fixture::new(&borrowed);
    let found = fixture.engine().unlinked_mentions("Garden.md").unwrap();
    assert!(!found.complete);
    let sources: Vec<&str> = found
        .mentions
        .iter()
        .map(|mention| mention.source.as_str())
        .collect();
    assert_eq!(sources.len(), local_core::MAX_UNLINKED_MENTION_SOURCES);
    assert!(!sources.contains(&"Notes/A.md"));
    assert!(sources.is_sorted());

    std::fs::remove_file(fixture.root.path().join("Notes/N000.md")).unwrap();
    fixture.engine().reconcile().unwrap();
    let found = fixture.engine().unlinked_mentions("Garden.md").unwrap();
    assert!(found.complete);
    assert_eq!(found.mentions[0].source, "Notes/A.md");
    assert_eq!(
        found.mentions.len(),
        local_core::MAX_UNLINKED_MENTION_SOURCES
    );
}

#[test]
fn link_reads_leave_out_files_over_the_limit() {
    let limit = usize::try_from(local_core::MAX_LINK_READ_BYTES).unwrap();
    let big = format!("[[Garden]] the garden {}\n", "x".repeat(limit));
    let fixture = Fixture::new(&[
        ("Garden.md", "Garden.\n"),
        ("Big.md", &big),
        ("Small.md", "[[Garden]] the garden\n"),
    ]);
    let found = fixture.engine().backlink_details("Garden.md").unwrap();
    assert_eq!(
        shown(&fixture, &found),
        pairs(&[("Small.md", &["[[Garden]]"])])
    );
    let found = fixture.engine().unlinked_mentions("Garden.md").unwrap();
    assert_eq!(
        mentions(&fixture, &found),
        [("Small.md".to_owned(), "garden".to_owned())]
    );
    assert_eq!(
        fixture.engine().outgoing_links("Big.md").unwrap_err().code,
        "link_file_too_large"
    );
}

#[cfg(unix)]
#[test]
fn link_reads_and_linking_refuse_symlinks() {
    let garden = "Projects/Garden/Garden.md";
    let fixture = workspace();
    let root = fixture.root.path();
    std::os::unix::fs::symlink(root.join("Notes/Plan.md"), root.join("Notes/Alias.md")).unwrap();
    std::os::unix::fs::symlink(root.join("Notes"), root.join("Linked")).unwrap();
    fixture.engine().reconcile().unwrap();
    let found = mention_of(&fixture, garden, "Notes/Plan.md", "garden");
    let before = fixture.read("Notes/Plan.md");
    let engine = fixture.engine();
    let link = |source: &str, target: &str| {
        engine
            .link_mention(source, found.range.clone(), &found.revision, target)
            .unwrap_err()
            .code
    };
    for symlinked in ["Notes/Alias.md", "Linked/Plan.md"] {
        assert_eq!(link(symlinked, garden), "symlink_escape", "{symlinked}");
        assert_eq!(link("Notes/Plan.md", symlinked), "symlink_escape");
        assert_eq!(
            engine.outgoing_links(symlinked).unwrap_err().code,
            "symlink_escape"
        );
        assert_eq!(
            engine.backlink_details(symlinked).unwrap_err().code,
            "symlink_escape"
        );
        assert_eq!(
            engine.unlinked_mentions(symlinked).unwrap_err().code,
            "symlink_escape"
        );
        assert_eq!(engine.link_text(symlinked, &found.revision), None);
    }
    assert_eq!(fixture.read("Notes/Plan.md"), before);
    // Neither a symlink nor a file in a symlinked folder links or
    // mentions the garden.
    let sources: Vec<String> = engine
        .backlink_details(garden)
        .unwrap()
        .into_iter()
        .map(|backlink| backlink.source)
        .chain(
            engine
                .unlinked_mentions(garden)
                .unwrap()
                .mentions
                .into_iter()
                .map(|mention| mention.source),
        )
        .collect();
    assert!(
        sources
            .iter()
            .all(|source| source != "Notes/Alias.md" && !source.starts_with("Linked/")),
        "{sources:?}"
    );
}

#[test]
fn link_reads_and_linking_refuse_reserved_paths() {
    let garden = "Projects/Garden/Garden.md";
    let fixture = workspace();
    fixture.write(".git/x.md", "The garden.\n");
    let found = mention_of(&fixture, garden, "Notes/Plan.md", "garden");
    let engine = fixture.engine();
    for reserved in [".noura/x.md", ".git/x.md"] {
        let revision = workspace_format::revision(b"The garden.\n");
        assert_eq!(
            engine
                .link_mention(reserved, 4..10, &revision, garden)
                .unwrap_err()
                .code,
            "reserved_path"
        );
        assert_eq!(
            engine
                .link_mention(
                    "Notes/Plan.md",
                    found.range.clone(),
                    &found.revision,
                    reserved
                )
                .unwrap_err()
                .code,
            "reserved_path"
        );
        assert_eq!(
            engine.outgoing_links(reserved).unwrap_err().code,
            "reserved_path"
        );
        assert_eq!(
            engine.backlink_details(reserved).unwrap_err().code,
            "reserved_path"
        );
        assert_eq!(
            engine.unlinked_mentions(reserved).unwrap_err().code,
            "reserved_path"
        );
        assert_eq!(engine.link_text(reserved, &revision), None);
    }
    assert_eq!(fixture.read(".git/x.md"), b"The garden.\n");
}

#[test]
fn a_linked_mention_stays_on_disk_when_the_index_update_after_it_fails() {
    let garden = "Projects/Garden/Garden.md";
    let fixture = workspace();
    let engine = fixture.engine();
    let found = mention_of(&fixture, garden, "Notes/Plan.md", "garden");
    engine.fail_index_updates_for_testing(1);
    let revision = engine
        .link_mention("Notes/Plan.md", found.range, &found.revision, garden)
        .unwrap();
    assert_eq!(
        revision,
        workspace_format::revision(&fixture.read("Notes/Plan.md"))
    );
    assert!(
        String::from_utf8(fixture.read("Notes/Plan.md"))
            .unwrap()
            .contains("The [[Garden|garden]] needs")
    );
    assert!(engine.index_marked_stale_for_testing());

    // The next read walks the workspace and finds the new link.
    let expected = pairs(&[
        (
            "Notes/Plan.md",
            &[
                "[[Garden#Beds|the beds]]",
                "![[Garden]]",
                "[[Garden|garden]]",
            ],
        ),
        (
            "Tasks/Weed.md",
            &["[[Garden]]", "property project", "property related"],
        ),
    ]);
    let found = engine.backlink_details(garden).unwrap();
    assert_eq!(shown(&fixture, &found), expected);
    assert!(!engine.index_marked_stale_for_testing());
    engine.rebuild_index().unwrap();
    let found = engine.backlink_details(garden).unwrap();
    assert_eq!(shown(&fixture, &found), expected);
}

#[test]
fn files_that_share_a_stable_id_each_report_their_links_and_mentions() {
    let garden = "Projects/Garden/Garden.md";
    let copy = |id: &str| {
        format!("---\nid: {id}\ntype: task\nstatus: todo\n---\nSee [[Garden]] and the garden.\n")
    };
    let fixture = Fixture::new(&[
        (garden, &project(GARDEN)),
        ("Tasks/One.md", &copy(TASK)),
        ("Tasks/Two.md", &copy(TASK)),
    ]);
    let engine = fixture.engine();
    let found = engine.backlink_details(garden).unwrap();
    assert_eq!(
        shown(&fixture, &found),
        pairs(&[
            ("Tasks/One.md", &["[[Garden]]"]),
            ("Tasks/Two.md", &["[[Garden]]"]),
        ])
    );
    let found = engine.unlinked_mentions(garden).unwrap();
    assert_eq!(
        mentions(&fixture, &found),
        [
            ("Tasks/One.md".to_owned(), "garden".to_owned()),
            ("Tasks/Two.md".to_owned(), "garden".to_owned()),
        ]
    );
    for source in ["Tasks/One.md", "Tasks/Two.md"] {
        let found = mention_of(&fixture, garden, source, "garden");
        engine
            .link_mention(source, found.range, &found.revision, garden)
            .unwrap();
        assert_eq!(
            String::from_utf8(fixture.read(source)).unwrap(),
            format!(
                "---\nid: {TASK}\ntype: task\nstatus: todo\n---\nSee [[Garden]] and the [[Garden|garden]].\n"
            )
        );
    }
    assert!(
        engine
            .unlinked_mentions(garden)
            .unwrap()
            .mentions
            .is_empty()
    );
}
