//! Opening a note at a place in it, as a link to a heading or a block
//! does: the note's tab opens or shows as `open_file` would, and its
//! editor selects the range once it holds the note's text. Ranges are
//! bytes of the file's whole text; the editor gets them in its own text.

use crate::support;
use app_core::{App, OpenAs, TabId};
use support::{Fixture, open_from_tree};

const PLAN: &str = "one\ntwo\nthree\n";

/// The managed note `Garden.md`, whose editor shows the text after its
/// frontmatter.
fn garden() -> Vec<u8> {
    support::note("01jbcdefghjkmnpqrstvwxyz0a", "# Heading\n\nSome text.\n")
}

fn active(app: &App) -> TabId {
    app.active_tab().expect("a tab is open").id()
}

fn active_path(app: &App) -> Option<String> {
    app.active_tab()
        .and_then(|tab| tab.file())
        .map(|file| file.relative_path.clone())
}

/// Where `needle` is in the file `bytes`.
fn bytes_of(bytes: &[u8], needle: &str) -> std::ops::Range<usize> {
    let text = std::str::from_utf8(bytes).unwrap();
    let start = text.find(needle).expect("the file holds it");
    start..start + needle.len()
}

#[test]
fn a_closed_note_opens_at_the_range_once() {
    let fixture = Fixture::new(&[("Plan.md", PLAN.as_bytes()), ("Inbox.md", b"Inbox\n")]);
    let mut app = fixture.app();
    open_from_tree(&mut app, "Inbox.md");

    for how in [OpenAs::Preview, OpenAs::Kept] {
        app.open_file_at("Plan.md", 4..7, how);

        assert_eq!(active_path(&app).as_deref(), Some("Plan.md"), "{how:?}");
        let tab = active(&app);
        let range = app.take_note_reveal(tab).expect("the note shows the range");
        assert_eq!(&app.note(tab).unwrap().text()[range], "two", "{how:?}");
        assert_eq!(app.take_note_reveal(tab), None, "only once");
        app.close_tab(tab);
    }
}

#[test]
fn a_note_open_in_a_tab_shows_the_range_in_that_tab() {
    let fixture = Fixture::new(&[("Plan.md", PLAN.as_bytes()), ("Inbox.md", b"Inbox\n")]);
    let mut app = fixture.app();
    app.open_file("Plan.md", OpenAs::Kept);
    let plan = active(&app);
    app.open_file("Inbox.md", OpenAs::Kept);
    assert_eq!(app.take_note_reveal(plan), None);

    app.open_file_at("Plan.md", 8..13, OpenAs::Preview);

    assert_eq!(active(&app), plan);
    assert_eq!(app.tabs().len(), 2);
    let range = app.take_note_reveal(plan).unwrap();
    assert_eq!(&app.note(plan).unwrap().text()[range], "three");
}

#[test]
fn a_reveal_in_an_open_note_shows_the_range_and_a_later_one_wins() {
    let fixture = Fixture::new(&[("Plan.md", PLAN.as_bytes())]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Plan.md");

    app.reveal_in_note(tab, 0..3);
    app.reveal_in_note(tab, 4..7);

    let range = app.take_note_reveal(tab).unwrap();
    assert_eq!(&app.note(tab).unwrap().text()[range], "two");
    assert_eq!(app.take_note_reveal(tab), None);
}

#[test]
fn a_managed_note_shows_the_range_in_the_text_after_its_frontmatter() {
    let bytes = garden();
    let fixture = Fixture::new(&[("Garden.md", &bytes)]);
    let mut app = fixture.app();

    app.open_file_at("Garden.md", bytes_of(&bytes, "Heading"), OpenAs::Kept);

    let tab = active(&app);
    let note = app.note(tab).unwrap();
    assert!(!note.shows_whole_file());
    let range = app.take_note_reveal(tab).unwrap();
    assert_eq!(&app.note(tab).unwrap().text()[range], "Heading");
}

#[test]
fn a_range_inside_the_frontmatter_shows_the_start_of_the_text() {
    let bytes = garden();
    let fixture = Fixture::new(&[("Garden.md", &bytes)]);
    let mut app = fixture.app();

    app.open_file_at("Garden.md", bytes_of(&bytes, "color: green"), OpenAs::Kept);
    assert_eq!(app.take_note_reveal(active(&app)), Some(0..0));

    // A range that starts in the frontmatter takes in the text from its
    // start, the blank line after the frontmatter included.
    let start = bytes_of(&bytes, "type: note").start;
    let end = bytes_of(&bytes, "Heading").end;
    app.reveal_in_note(active(&app), start..end);
    let range = app.take_note_reveal(active(&app)).unwrap();
    assert_eq!(
        &app.note(active(&app)).unwrap().text()[range],
        "\n# Heading"
    );
}

#[test]
fn a_markdown_file_without_an_id_shows_the_range_in_its_whole_text() {
    let bytes = b"---\ntags: [a]\n---\nText\n";
    let fixture = Fixture::new(&[("Plain.md", bytes)]);
    let mut app = fixture.app();

    app.open_file_at("Plain.md", bytes_of(bytes, "tags"), OpenAs::Kept);

    let tab = active(&app);
    assert!(app.note(tab).unwrap().shows_whole_file());
    let range = app.take_note_reveal(tab).unwrap();
    assert_eq!(&app.note(tab).unwrap().text()[range], "tags");
}

#[test]
fn a_range_past_the_end_or_inside_a_character_stays_in_the_text() {
    let text = "caf\u{e9}\n";
    let fixture = Fixture::new(&[("Cafe.md", text.as_bytes())]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Cafe.md");

    app.reveal_in_note(tab, 100..200);
    assert_eq!(app.take_note_reveal(tab), Some(text.len()..text.len()));

    // `é` is bytes 3 and 4: the range takes in the whole character.
    app.reveal_in_note(tab, 4..4);
    assert_eq!(app.take_note_reveal(tab), Some(3..5));

    // A range written backward selects nothing past its start.
    app.reveal_in_note(tab, std::ops::Range { start: 3, end: 1 });
    assert_eq!(app.take_note_reveal(tab), Some(3..3));
}

#[test]
fn closing_the_tab_drops_its_reveal() {
    let fixture = Fixture::new(&[("Plan.md", PLAN.as_bytes()), ("Inbox.md", b"Inbox\n")]);
    let mut app = fixture.app();
    open_from_tree(&mut app, "Inbox.md");
    app.open_file_at("Plan.md", 4..7, OpenAs::Kept);
    let closed = active(&app);

    app.close_tab(closed);
    app.open_file("Plan.md", OpenAs::Kept);

    assert_eq!(app.take_note_reveal(closed), None);
    assert_eq!(app.take_note_reveal(active(&app)), None);
}

#[test]
fn a_reveal_waits_for_a_note_that_can_t_be_read_yet() {
    let fixture = Fixture::new(&[("Bytes.md", b"\xff\xfe not UTF-8")]);
    let mut app = fixture.app();

    app.open_file_at("Bytes.md", 5..9, OpenAs::Kept);
    let tab = active(&app);
    assert!(app.note_unreadable(tab).is_some());
    assert_eq!(app.take_note_reveal(tab), None);

    support::write(&fixture.root, "Bytes.md", b"Text now\n");
    app.rescan();

    let range = app.take_note_reveal(tab).expect("the reveal waited");
    assert_eq!(&app.note(tab).unwrap().text()[range], "now\n");
}

#[test]
fn a_file_that_shows_in_no_editor_takes_no_reveal() {
    let fixture = Fixture::new(&[("paper.pdf", b"%PDF")]);
    let mut app = fixture.app();

    app.open_file_at("paper.pdf", 0..4, OpenAs::Kept);

    let tab = active(&app);
    assert_eq!(active_path(&app).as_deref(), Some("paper.pdf"));
    app.reveal_in_note(tab, 0..1);
    assert_eq!(app.take_note_reveal(tab), None);
}

#[test]
fn a_note_in_the_side_panel_reveals_a_range() {
    let fixture = Fixture::new(&[("Plan.md", PLAN.as_bytes()), ("Inbox.md", b"Inbox\n")]);
    let mut app = fixture.app();
    let inbox = open_from_tree(&mut app, "Inbox.md");

    app.open_file_in_side_panel("Plan.md");

    assert_eq!(active(&app), inbox);
    let side = app
        .active_side_tab()
        .expect("the side panel shows the note");
    assert_eq!(side.file().unwrap().relative_path, "Plan.md");
    let tab = side.id();
    app.reveal_in_note(tab, 4..7);
    let range = app.take_note_reveal(tab).unwrap();
    assert_eq!(&app.note(tab).unwrap().text()[range], "two");

    // Closing the side panel's tab drops a reveal still waiting.
    app.reveal_in_note(tab, 0..3);
    app.close_side_tab(tab);
    assert_eq!(app.take_note_reveal(tab), None);
}
