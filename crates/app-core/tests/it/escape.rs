//! Escape closes or cancels what covers the window, top first.

use crate::support;
use std::time::Instant;

use app_core::{App, ConflictChoice, Layer, Overlay, SAVE_PAUSE, SearchScope, TabId};
use support::{Fixture, note, open_from_tree, settle_saves};

const A: &str = "01jbcdefghjkmnpqrstvwxyz0a";

#[test]
fn escape_with_nothing_covering_the_window_takes_nothing() {
    let fixture = Fixture::new(&[("Plan.md", b"x")]);
    let mut app = fixture.app();
    open_from_tree(&mut app, "Plan.md");

    assert_eq!(app.layers(), []);
    assert_eq!(app.escape(), None);
    assert!(app.active_tab().is_some(), "the open file stays");
}

#[test]
fn escape_closes_search_over_settings_then_settings() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    app.open_settings();
    app.open_palette(SearchScope::All);
    assert_eq!(app.layers(), [Layer::Palette, Layer::Settings]);
    assert_eq!(app.overlay(), Some(Overlay::Palette));

    assert_eq!(app.escape(), Some(Layer::Palette));
    assert!(app.palette().is_none());
    assert!(app.settings().is_some(), "Settings stays under search");
    assert_eq!(app.overlay(), Some(Overlay::Settings));

    assert_eq!(app.escape(), Some(Layer::Settings));
    assert!(app.settings().is_none());
    assert_eq!(app.escape(), None);
}

#[test]
fn escape_closes_what_covers_a_rename_before_it_cancels_the_rename() {
    let fixture = Fixture::new(&[("Plan.md", b"x")]);
    let mut app = fixture.app();
    let before = fixture.snapshot();
    app.start_rename("Plan.md");
    app.open_settings();
    assert_eq!(app.layers(), [Layer::Settings, Layer::Rename]);

    assert_eq!(app.escape(), Some(Layer::Settings));
    assert!(app.renaming().is_some(), "the rename waits under Settings");

    // A rename covers nothing, so keys and menu items still reach the
    // window.
    assert_eq!(app.overlay(), None);
    assert_eq!(app.escape(), Some(Layer::Rename));
    assert!(app.renaming().is_none());
    assert_eq!(fixture.snapshot(), before, "the old name stays");
    assert_eq!(app.escape(), None);
}

#[test]
fn a_drag_in_the_tree_takes_escape_before_anything_else() {
    let fixture = Fixture::new(&[("Docs/Plan.md", b"x"), ("Readme.md", b"r")]);
    let mut app = fixture.app();
    let row = app.tree().unwrap().find_row("Readme.md").unwrap();
    app.start_tree_drag(row);
    app.open_palette(SearchScope::All);
    assert_eq!(app.layers(), [Layer::TreeDrag, Layer::Palette]);

    assert_eq!(app.escape(), Some(Layer::TreeDrag));
    assert!(app.tree().unwrap().dragging().is_none());
    assert!(app.palette().is_some(), "search stays open");
}

#[test]
fn escape_answers_the_trash_question_as_cancel_does() {
    let fixture = Fixture::new(&[("Folder/C.md", b"c")]);
    let mut app = fixture.app();
    app.request_trash("Folder");
    assert_eq!(app.layers(), [Layer::Trash]);
    assert_eq!(app.overlay(), Some(Overlay::Dialog));

    assert_eq!(app.escape(), Some(Layer::Trash));
    assert!(app.pending_trash().is_none());
    assert!(fixture.exists("Folder/C.md"));
    assert_eq!(app.overlay(), None);
}

/// `Plan.md` open with "one" typed over by you and by another app, which
/// opens the conflict review.
fn in_conflict(fixture: &Fixture) -> (App, TabId) {
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Plan.md");
    let at = Instant::now();
    let text = app.note(tab).unwrap().text().replace("one", "one, mine");
    app.edit_note(tab, 1, &text, at);
    support::write(&fixture.root, "Plan.md", &note(A, "one, theirs\ntwo\n"));
    app.rescan();
    app.save_due_notes(at + SAVE_PAUSE);
    settle_saves(&mut app);
    (app, tab)
}

#[test]
fn escape_takes_back_a_chosen_version_then_closes_the_conflict_review() {
    let fixture = Fixture::new(&[("Plan.md", &note(A, "one\ntwo\n"))]);
    let (mut app, tab) = in_conflict(&fixture);
    let reviewing = |app: &App| {
        let conflict = app.note(tab).unwrap().conflict().unwrap();
        (conflict.is_reviewing(), conflict.confirming())
    };
    app.choose_version(tab, ConflictChoice::Mine);
    assert_eq!(app.layers(), [Layer::ConflictReview(tab)]);
    assert_eq!(app.overlay(), Some(Overlay::Dialog));

    assert_eq!(app.escape(), Some(Layer::ConflictReview(tab)));
    assert_eq!(reviewing(&app), (true, None), "the review stays");

    assert_eq!(app.escape(), Some(Layer::ConflictReview(tab)));
    assert_eq!(reviewing(&app), (false, None), "you keep editing");
    assert_eq!(app.escape(), None);
}
