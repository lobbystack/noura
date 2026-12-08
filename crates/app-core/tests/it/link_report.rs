//! The links around one file, as the Links plugin and AI tools read them:
//! backlinks with their titles, revisions and snippets, outgoing links
//! with what they lead to, and unlinked mentions with theirs.

use crate::support;
use app_core::{App, IncomingLink, LinkingFile, MentioningFile, OutgoingLink, Snippet};
use editor_core::MdDoc;
use editor_core::constructs::ConstructKind;
use editor_core::resolvers::{LinkResolver, LinkState, ResolvedLink};
use support::{Fixture, note};

const GARDEN_ID: &str = "01jbcdefghjkmnpqrstvwxyz0h";

fn snippet(before: &str, highlight: &str, after: &str) -> Option<Snippet> {
    Some(Snippet {
        before: before.to_owned(),
        highlight: highlight.to_owned(),
        after: after.to_owned(),
    })
}

fn revision(fixture: &Fixture, path: &str) -> String {
    let app = fixture.app();
    app.workspace()
        .unwrap()
        .read_item_at(path)
        .unwrap()
        .revision
}

#[test]
fn backlinks_come_with_titles_revisions_and_snippets() {
    let garden = note(GARDEN_ID, "Beds.\n");
    // A CRLF file: ranges and snippets are of its LF text.
    let plan = b"---\nsee: '[[Garden]]'\n---\r\n# Plan\r\n\r\n- Start with [[Garden]].\r\n- Then ![[Garden]] again\r\n";
    let fixture = Fixture::new(&[
        ("Garden.md", &garden),
        ("Notes/Plan.md", plan),
        ("Other.md", b"Nothing here.\n"),
    ]);
    let app = fixture.app();
    let workspace = app.workspace().unwrap();

    let backlinks = workspace.backlinks("Garden.md").unwrap();

    let text = "---\nsee: '[[Garden]]'\n---\n# Plan\n\n- Start with [[Garden]].\n- Then ![[Garden]] again\n";
    let first = text.find("[[Garden]].").unwrap();
    let embed = text.find("![[Garden]]").unwrap();
    assert_eq!(
        backlinks,
        [LinkingFile {
            path: "Notes/Plan.md".to_owned(),
            title: "Plan".to_owned(),
            revision: revision(&fixture, "Notes/Plan.md"),
            links: vec![
                IncomingLink {
                    place: app_core::LinkPlace::Body,
                    range: Some(first..first + "[[Garden]]".len()),
                    snippet: snippet("Start with ", "[[Garden]]", "."),
                },
                IncomingLink {
                    place: app_core::LinkPlace::Body,
                    range: Some(embed..embed + "![[Garden]]".len()),
                    snippet: snippet("Then ", "![[Garden]]", " again"),
                },
                IncomingLink {
                    place: app_core::LinkPlace::Property("see".to_owned()),
                    range: None,
                    snippet: None,
                },
            ],
        }]
    );
}

#[test]
fn a_labeled_link_in_a_table_cell_is_a_backlink() {
    let table = "| Bed | Note |\n| - | - |\n| north | see [[Garden\\|the garden]] |\n";
    let fixture = Fixture::new(&[("Garden.md", b"Beds.\n"), ("Table.md", table.as_bytes())]);
    let app = fixture.app();
    let workspace = app.workspace().unwrap();

    let backlinks = workspace.backlinks("Garden.md").unwrap();

    let link = "[[Garden\\|the garden]]";
    let at = table.find(link).unwrap();
    assert_eq!(backlinks.len(), 1);
    assert_eq!(backlinks[0].path, "Table.md");
    assert_eq!(backlinks[0].links[0].range, Some(at..at + link.len()));
    // The file holds no unlinked mention: the label is part of the link.
    assert!(
        workspace
            .unlinked_mentions("Garden.md")
            .unwrap()
            .files
            .is_empty()
    );
    let outgoing = workspace.outgoing_links("Table.md").unwrap();
    assert_eq!(outgoing[0].target, "Garden");
    assert_eq!(outgoing[0].path.as_deref(), Some("Garden.md"));
}

/// The editor's link lookups, answered by the note's links as the app
/// answers them.
struct EditorLinks(app_core::NoteLinks);

impl LinkResolver for EditorLinks {
    fn resolve_link(&self, url: &str) -> Option<ResolvedLink> {
        self.0.resolve(url).map(ResolvedLink::File)
    }

    fn resolve_wikilink(&self, title: &str) -> Option<String> {
        self.0.resolve(title)
    }

    fn link_state(&self, url: &str) -> LinkState {
        self.wikilink_state(url)
    }

    fn wikilink_state(&self, title: &str) -> LinkState {
        if self.0.leads_somewhere(title) {
            LinkState::Normal
        } else {
            LinkState::Broken {
                message: "missing".into(),
            }
        }
    }
}

/// Where the editor says each wikilink in `text` leads, written in the
/// note at `source`, and whether it draws as a link that leads there.
fn editor_wikilinks(app: &mut App, source: &str, text: &str) -> Vec<(String, bool)> {
    let tab = support::open_from_tree(app, source);
    let mut doc = MdDoc::new(text);
    doc.link_resolver = Box::new(EditorLinks(app.note_links(tab).unwrap()));
    doc.constructs()
        .into_iter()
        .filter(|construct| construct.kind == ConstructKind::WikiLink)
        .map(|construct| {
            let link = construct.link.unwrap();
            (link.target, link.exists)
        })
        .collect()
}

#[test]
fn an_escaped_pipe_outside_a_table_leads_where_the_editor_says() {
    let text = "See [[Garden\\|garden]] here.\n\n| Bed |\n| - |\n| [[Garden\\|the garden]] |\n";
    let fixture = Fixture::new(&[("Garden.md", b"Beds.\n"), ("Plan.md", text.as_bytes())]);
    let mut app = fixture.app();
    {
        let workspace = app.workspace().unwrap();

        // In the paragraph the `|` separates the label, and the `\` before it
        // stays in the target, so the link leads nowhere: no `Garden\` file.
        let outgoing = workspace.outgoing_links("Plan.md").unwrap();
        let parts: Vec<_> = outgoing
            .iter()
            .map(|link| (link.target.as_str(), link.path.as_deref()))
            .collect();
        assert_eq!(parts, [("Garden\\", None), ("Garden", Some("Garden.md"))]);
        let backlinks = workspace.backlinks("Garden.md").unwrap();
        let link = "[[Garden\\|the garden]]";
        let at = text.find(link).unwrap();
        assert_eq!(backlinks.len(), 1);
        let ranges: Vec<_> = backlinks[0]
            .links
            .iter()
            .map(|link| link.range.clone())
            .collect();
        assert_eq!(ranges, [Some(at..at + link.len())]);
        // Neither link holds a mention of Garden.
        assert!(
            workspace
                .unlinked_mentions("Garden.md")
                .unwrap()
                .files
                .is_empty()
        );
    }

    // The editor draws the paragraph's link as broken and the table's as a
    // link to Garden.
    assert_eq!(
        editor_wikilinks(&mut app, "Plan.md", text),
        [
            ("Garden\\|garden".to_owned(), false),
            ("Garden".to_owned(), true)
        ]
    );
}

#[test]
fn outgoing_links_say_where_they_lead() {
    let fixture = Fixture::new(&[
        ("Garden.md", b"Beds.\n"),
        ("Report.pdf", b"%PDF-1.4\n"),
        (
            "Plan.md",
            b"See [[Garden#Beds]], ![[Report.pdf]] and [[Missing|a note]].\n",
        ),
    ]);
    let app = fixture.app();
    let workspace = app.workspace().unwrap();

    let links = workspace.outgoing_links("Plan.md").unwrap();

    let text = "See [[Garden#Beds]], ![[Report.pdf]] and [[Missing|a note]].\n";
    let at = |needle: &str| {
        let start = text.find(needle).unwrap();
        Some(start..start + needle.len())
    };
    assert_eq!(
        links,
        [
            OutgoingLink {
                target: "Garden".to_owned(),
                fragment: Some("Beds".to_owned()),
                path: Some("Garden.md".to_owned()),
                title: "Garden".to_owned(),
                embed: false,
                place: app_core::LinkPlace::Body,
                range: at("[[Garden#Beds]]"),
            },
            OutgoingLink {
                target: "Report.pdf".to_owned(),
                fragment: None,
                path: Some("Report.pdf".to_owned()),
                title: "Report.pdf".to_owned(),
                embed: true,
                place: app_core::LinkPlace::Body,
                range: at("![[Report.pdf]]"),
            },
            OutgoingLink {
                target: "Missing".to_owned(),
                fragment: None,
                path: None,
                title: "Missing".to_owned(),
                embed: false,
                place: app_core::LinkPlace::Body,
                range: at("[[Missing|a note]]"),
            },
        ]
    );
}

#[test]
fn unlinked_mentions_group_by_file_with_snippets() {
    let fixture = Fixture::new(&[
        ("Garden.md", b"---\naliases: [Yard]\n---\nBeds.\n"),
        (
            "Diary.md",
            b"Worked in the garden today.\n\nThe yard needs water.\n",
        ),
        ("Linked.md", b"Already [[Garden]].\n"),
    ]);
    let mut app = fixture.app();
    support::settle(&mut app);
    let workspace = app.workspace().unwrap();

    let mentions = workspace.unlinked_mentions("Garden.md").unwrap();

    let text = "Worked in the garden today.\n\nThe yard needs water.\n";
    let garden = text.find("garden").unwrap();
    let yard = text.find("yard").unwrap();
    assert!(mentions.complete);
    assert_eq!(
        mentions.files,
        [MentioningFile {
            path: "Diary.md".to_owned(),
            title: "Diary".to_owned(),
            revision: revision(&fixture, "Diary.md"),
            mentions: vec![
                app_core::UnlinkedMention {
                    range: garden..garden + 6,
                    text: "garden".to_owned(),
                    snippet: snippet("Worked in the ", "garden", " today."),
                },
                app_core::UnlinkedMention {
                    range: yard..yard + 4,
                    text: "yard".to_owned(),
                    snippet: snippet("The ", "yard", " needs water."),
                },
            ],
        }]
    );
}

#[test]
fn unlinked_mentions_say_when_the_search_stopped_early() {
    let days: Vec<(String, &[u8])> = (0..=local_core::MAX_UNLINKED_MENTION_SOURCES)
        .map(|day| {
            (
                format!("Days/{day:03}.md"),
                b"Weeded the garden.\n".as_slice(),
            )
        })
        .collect();
    let mut files: Vec<(&str, &[u8])> = days
        .iter()
        .map(|(path, text)| (path.as_str(), *text))
        .collect();
    files.push(("Garden.md", b"Beds.\n"));
    let fixture = Fixture::new(&files);
    let mut app = fixture.app();
    support::settle(&mut app);
    let workspace = app.workspace().unwrap();

    let mentions = workspace.unlinked_mentions("Garden.md").unwrap();

    assert!(!mentions.complete);
    assert_eq!(
        mentions.files.len(),
        local_core::MAX_UNLINKED_MENTION_SOURCES
    );
}

#[test]
fn a_missing_file_or_a_path_outside_the_workspace_fails() {
    let fixture = Fixture::new(&[("Garden.md", b"Beds.\n")]);
    let app = fixture.app();
    let workspace = app.workspace().unwrap();

    for path in ["Gone.md", "Folder/Gone.md"] {
        let error = workspace.backlinks(path).unwrap_err();
        assert_eq!(error.code, "file_not_found", "{path}");
        assert_eq!(error.message, format!("{path} isn't in the workspace."));
        assert_eq!(
            workspace.outgoing_links(path).unwrap_err().code,
            "file_not_found"
        );
        assert_eq!(
            workspace.unlinked_mentions(path).unwrap_err().code,
            "file_not_found"
        );
    }
    for path in ["../Garden.md", "/etc/hosts", ".noura/workspace.yaml"] {
        let error = workspace.backlinks(path).unwrap_err();
        assert_ne!(error.code, "file_not_found", "{path}");
    }
}
