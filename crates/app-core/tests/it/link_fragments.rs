//! Following a link to a heading or a block: `[[Plan#Goals]]`,
//! `[[Plan#Spring#Tasks]]`, `[[Plan#^tip]]` and `[[Plan^tip]]` open the
//! note and its editor selects what the link names, in the text the
//! editor shows. `[[#Goals]]` selects it in the linking note itself. A
//! part that names nothing opens the note at the top.

use std::time::Instant;

use crate::support;
use app_core::{App, OpenAs, TabId};
use support::{Fixture, open_from_tree};

const PLAN: &str = "# Plan\n\
Intro.\n\
\n\
# Summer\n\
## Tasks\n\
Mow.\n\
\n\
# Spring\n\
## Tasks\n\
Sow.\n\
\n\
## Notes\n\
First notes.\n\
\n\
## notes\n\
Second notes.\n\
\n\
- Water at dawn. ^tip\n\
- Weed.\n";

fn files(plan: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("Inbox.md", b"# Inbox\n\nSee [[Plan#Spring]].\n".to_vec()),
        ("Plan.md", plan.to_vec()),
    ]
}

fn fixture(plan: &[u8]) -> Fixture {
    let files = files(plan);
    let borrowed: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (*path, bytes.as_slice()))
        .collect();
    Fixture::new(&borrowed)
}

fn active(app: &App) -> TabId {
    app.active_tab().expect("a tab is open").id()
}

fn active_path(app: &App) -> Option<String> {
    app.active_tab()
        .and_then(|tab| tab.file())
        .map(|file| file.relative_path.clone())
}

/// What the editor of the active note selects now, and where in its
/// text: `None` when it selects nothing.
fn revealed(app: &mut App) -> Option<(String, usize)> {
    let tab = active(app);
    let range = app.take_note_reveal(tab)?;
    let text = app.note(tab).expect("the tab shows a note").text();
    Some((text[range.clone()].to_owned(), range.start))
}

/// Follow `target` from `Inbox.md` and report what the opened note
/// selects.
fn follow(app: &mut App, target: &str) -> Option<(String, usize)> {
    let inbox = open_from_tree(app, "Inbox.md");
    app.follow_note_link(inbox, target, OpenAs::Kept);
    assert_eq!(active_path(app).as_deref(), Some("Plan.md"), "{target:?}");
    revealed(app)
}

/// Where `needle` starts in the note's text, past the `skip` matches
/// before it.
fn at(text: &str, needle: &str, skip: usize) -> usize {
    text.match_indices(needle)
        .nth(skip)
        .unwrap_or_else(|| panic!("{needle:?} is in the text"))
        .0
}

#[test]
fn a_link_to_a_heading_or_a_block_selects_it_in_the_opened_note() {
    let fixture = fixture(PLAN.as_bytes());
    let mut app = fixture.app();

    for (target, shown, skip) in [
        ("Plan#Summer", "# Summer", 0),
        ("Plan#summer", "# Summer", 0),
        ("Plan#Spring#Tasks", "## Tasks", 1),
        ("Plan#Tasks", "## Tasks", 0),
        ("Plan#Spring%20", "# Spring", 0),
        // Of two headings that match, the first wins.
        ("Plan#Notes", "## Notes", 0),
        ("Plan#^tip", "- Water at dawn. ^tip", 0),
        ("Plan^tip", "- Water at dawn. ^tip", 0),
        ("Plan#^TIP|the tip", "- Water at dawn. ^tip", 0),
    ] {
        let found = follow(&mut app, target);
        assert_eq!(
            found,
            Some((shown.to_owned(), at(PLAN, shown, skip))),
            "{target:?}"
        );
        app.close_tab(active(&app));
    }
}

#[test]
fn a_heading_that_names_nothing_opens_the_note_at_the_top_and_shows_a_notice() {
    let fixture = fixture(PLAN.as_bytes());
    let mut app = fixture.app();

    for (target, fragment) in [
        ("Plan#Autumn", "Autumn"),
        ("Plan#Summer#Notes", "Summer#Notes"),
        ("Plan#^nowhere", "^nowhere"),
    ] {
        assert_eq!(follow(&mut app, target), None, "{target:?}");
        let shown = app.notice().expect("a missing section shows a notice");
        assert_eq!(shown.title, "Section not found");
        assert_eq!(
            shown.message,
            format!("\u{201c}{fragment}\u{201d} isn't in this note, so check the link.")
        );
        app.dismiss_notice();
        app.close_tab(active(&app));
    }
}

#[test]
fn a_managed_note_selects_the_heading_in_the_text_after_its_frontmatter() {
    let managed = support::note("01jbcdefghjkmnpqrstvwxyz0a", PLAN);
    let fixture = fixture(&managed);
    let mut app = fixture.app();

    let found = follow(&mut app, "Plan#Spring#Tasks");

    // The editor shows the body alone, after the blank line that follows
    // the frontmatter.
    let body = format!("\n{PLAN}");
    assert_eq!(app.note(active(&app)).unwrap().text(), body);
    assert_eq!(
        found,
        Some(("## Tasks".to_owned(), at(&body, "## Tasks", 1)))
    );
}

#[test]
fn a_crlf_note_selects_the_heading_in_its_lf_text() {
    let crlf = PLAN.replace('\n', "\r\n");
    let fixture = fixture(crlf.as_bytes());
    let mut app = fixture.app();

    let found = follow(&mut app, "Plan#^tip");

    assert_eq!(
        found,
        Some((
            "- Water at dawn. ^tip".to_owned(),
            at(PLAN, "- Water at dawn.", 0)
        ))
    );
}

#[test]
fn a_note_with_unsaved_edits_selects_the_heading_in_the_text_you_see() {
    let managed = support::note("01jbcdefghjkmnpqrstvwxyz0a", PLAN);
    let fixture = fixture(&managed);
    let mut app = fixture.app();
    app.open_file("Plan.md", OpenAs::Kept);
    let plan = active(&app);
    let edited = format!("# Fresh\nNew.\n\n{PLAN}");
    app.edit_note(plan, 1, &edited, Instant::now());
    assert!(app.note(plan).unwrap().is_unsaved());
    app.open_file("Inbox.md", OpenAs::Kept);
    let inbox = active(&app);

    for (target, shown, skip) in [("Plan#Fresh", "# Fresh", 0), ("Plan#Tasks", "## Tasks", 0)] {
        app.follow_note_link(inbox, target, OpenAs::Kept);
        assert_eq!(active(&app), plan, "the open tab shows it");
        assert_eq!(
            revealed(&mut app),
            Some((shown.to_owned(), at(&edited, shown, skip))),
            "{target:?}"
        );
    }
}

#[test]
fn a_link_to_a_heading_of_the_note_itself_selects_it_there() {
    let fixture = fixture(PLAN.as_bytes());
    let mut app = fixture.app();
    let plan = open_from_tree(&mut app, "Plan.md");
    // Text you just typed counts, saved or not.
    let edited = format!("{PLAN}\n# Later\nSee [[#Later]].\n");
    app.edit_note(plan, 1, &edited, Instant::now());

    for (target, shown) in [
        ("#Spring", "# Spring"),
        ("#Later", "# Later"),
        ("#^tip", "- Water at dawn. ^tip"),
        ("#Spring#Tasks", "## Tasks"),
    ] {
        app.follow_note_link(plan, target, OpenAs::Preview);
        assert_eq!(app.tabs().len(), 1, "{target:?}");
        let found = revealed(&mut app).map(|(text, _)| text);
        assert_eq!(found.as_deref(), Some(shown), "{target:?}");
    }

    // A heading the note doesn't hold shows a notice instead of silently
    // doing nothing.
    app.follow_note_link(plan, "#Autumn", OpenAs::Preview);
    assert_eq!(revealed(&mut app), None);
    let shown = app
        .notice()
        .expect("a missing same-note heading shows a notice");
    assert_eq!(shown.title, "Section not found");
    assert_eq!(
        shown.message,
        "\u{201c}Autumn\u{201d} isn't in this note, so check the link."
    );
}

#[test]
fn a_fragment_on_a_file_that_is_no_note_opens_the_file() {
    let fixture = fixture(PLAN.as_bytes());
    let mut app = fixture.app();
    let inbox = open_from_tree(&mut app, "Inbox.md");

    support::write(&fixture.root, "Data.txt", b"# Heading\n");
    app.rescan();
    support::settle(&mut app);
    app.follow_note_link(inbox, "Data.txt#Heading", OpenAs::Kept);
    assert_eq!(active_path(&app).as_deref(), Some("Data.txt"));
    assert_eq!(app.take_note_reveal(active(&app)), None);
}
