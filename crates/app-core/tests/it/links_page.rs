//! The Links plugin in a running app: its page follows the note you're
//! looking at, lists the notes that link to it and opens them at the link,
//! reads unlinked mentions only while you show them, links a mention on
//! disk or says why it couldn't, keeps your unsaved typing in the linked
//! note, lists outgoing links, and shows itself in the side panel from the
//! command palette.

use std::time::Instant;

use app_core::{App, CommandSource, OpenAs, SAVE_PAUSE, TabId, ViewKind, command_id};

use crate::support::{
    Fixture,
    links::{self, button, heading, labels, open_row, page_for, page_when, press, rows, text},
    plugins::PluginFolder,
    settle, settle_saves,
    tasks::find,
};

const DIARY: &[u8] = b"The garden grew.\r\n\r\nRain later.\r\n";

fn fixture() -> Fixture {
    Fixture::new(&[
        ("Garden.md", b"Beds need [[Compost]] and [[Trellis]].\n"),
        ("Compost.md", b"Leaves.\n"),
        (
            "Notes/Plan.md",
            b"---\nproject: '[[Garden]]'\n---\nPlant [[Garden]] soon.\n",
        ),
        ("Diary.md", DIARY),
    ])
}

fn tab_of(app: &App, path: &str) -> TabId {
    app.tabs()
        .iter()
        .find(|tab| tab.file().is_some_and(|file| file.relative_path == path))
        .map(app_core::Tab::id)
        .expect("the file has a tab")
}

fn active_path(app: &App) -> Option<String> {
    app.active_tab()
        .and_then(|tab| tab.file())
        .map(|file| file.relative_path.clone())
}

/// The app with the Links plugin on and Garden open, or `None` when the
/// plugin isn't built.
fn garden(fixture: &Fixture, manifest: &str) -> Option<(App, PluginFolder)> {
    let mut app = fixture.app();
    let folder = links::with_links_manifest(&mut app, manifest)?;
    app.open_file("Garden.md", OpenAs::Kept);
    page_for(&mut app, "Garden");
    Some((app, folder))
}

/// Show Unlinked mentions and wait until it lists a file.
fn show_unlinked(app: &mut App) {
    press(app, "unlinked-show");
    page_when(app, "unlinked mentions show", |root| {
        find(root, "unlinked-0").is_some()
    });
}

#[test]
fn the_page_follows_the_note_you_look_at_across_tabs() {
    let fixture = fixture();
    let mut app = fixture.app();
    let Some(_folder) = links::with_links(&mut app) else {
        return;
    };
    let view = links::page(&app);
    assert!(matches!(
        &find(view.root(), "empty").expect("an empty state").kind,
        ViewKind::Empty { title, .. } if title == "No note open"
    ));

    app.open_file("Garden.md", OpenAs::Kept);
    let view = page_for(&mut app, "Garden");
    assert_eq!(
        heading(view.root(), "backlinks"),
        Some(("Backlinks".to_owned(), Some("1".to_owned())))
    );
    // Body links in order, then property links by the property's name.
    assert_eq!(
        rows(view.root(), "backlink-0"),
        [
            ("Plan".to_owned(), Some("2".to_owned())),
            ("Plant [[Garden]] soon.".to_owned(), None),
            ("project".to_owned(), None),
        ]
    );

    app.open_file("Notes/Plan.md", OpenAs::Kept);
    let view = page_for(&mut app, "Plan");
    assert_eq!(labels(view.root(), "outgoing-list"), ["Garden"]);
    assert_eq!(
        text(view.root(), "backlinks-none").as_deref(),
        Some("No backlinks")
    );

    app.activate_tab(tab_of(&app, "Garden.md"));
    page_for(&mut app, "Garden");
}

#[test]
fn opening_a_backlink_selects_the_link_in_its_note() {
    let fixture = fixture();
    let Some((mut app, _folder)) = garden(&fixture, links::MANIFEST) else {
        return;
    };

    open_row(&mut app, "backlink-0", "backlink-0-0");

    assert_eq!(active_path(&app).as_deref(), Some("Notes/Plan.md"));
    let tab = tab_of(&app, "Notes/Plan.md");
    let range = app.take_note_reveal(tab).expect("the note shows the link");
    assert_eq!(&app.note(tab).unwrap().text()[range], "[[Garden]]");
}

#[test]
fn unlinked_mentions_wait_until_you_show_them_and_link_turns_one_into_a_link() {
    let fixture = fixture();
    let Some((mut app, _folder)) = garden(&fixture, links::MANIFEST) else {
        return;
    };
    let view = links::page(&app);
    assert_eq!(
        heading(view.root(), "unlinked"),
        Some(("Unlinked mentions".to_owned(), None))
    );
    assert_eq!(
        button(view.root(), "unlinked-show").as_deref(),
        Some("Show")
    );
    assert!(find(view.root(), "unlinked-0").is_none());

    show_unlinked(&mut app);
    let view = links::page(&app);
    assert_eq!(
        heading(view.root(), "unlinked"),
        Some(("Unlinked mentions".to_owned(), Some("1".to_owned())))
    );
    assert_eq!(labels(view.root(), "unlinked-0"), ["Diary"]);
    assert_eq!(labels(view.root(), "unlinked-0-0"), ["The garden grew."]);
    assert_eq!(
        button(view.root(), "unlinked-0-0-link").as_deref(),
        Some("Link")
    );

    press(&mut app, "unlinked-0-0-link");

    assert_eq!(
        fixture.read("Diary.md"),
        b"The [[Garden|garden]] grew.\r\n\r\nRain later.\r\n"
    );
    let view = page_when(&mut app, "Diary shows among the backlinks", |root| {
        labels(root, "backlink-0").first().map(String::as_str) == Some("Diary")
    });
    assert_eq!(
        text(view.root(), "unlinked-none").as_deref(),
        Some("No unlinked mentions")
    );
}

#[test]
fn a_note_that_changed_since_the_page_read_it_isnt_linked_until_you_try_again() {
    let fixture = fixture();
    let Some((mut app, _folder)) = garden(&fixture, links::MANIFEST) else {
        return;
    };
    show_unlinked(&mut app);
    let changed = b"The garden grew.\r\n\r\nRain later.\r\nSun now.\r\n";
    std::fs::write(fixture.root.join("Diary.md"), changed).unwrap();

    press(&mut app, "unlinked-0-0-link");

    assert_eq!(fixture.read("Diary.md"), changed);
    page_when(&mut app, "the page says the note changed", |root| {
        text(root, "unlinked-0-problem").as_deref() == Some("The note changed. Try again.")
    });

    press(&mut app, "unlinked-0-0-link");
    assert_eq!(
        fixture.read("Diary.md"),
        b"The [[Garden|garden]] grew.\r\n\r\nRain later.\r\nSun now.\r\n"
    );
}

/// Two windows with the Links plugin on: the first shows Garden, with its
/// unlinked mentions on the page, and the second has `Diary.md` open with
/// `typed` in place of `was` and nothing saved yet. Returns both windows,
/// the Diary tab and when the typing happened, or `None` when the plugin
/// isn't built.
fn typed_in_diary(
    fixture: &Fixture,
    was: &str,
    typed: &str,
) -> Option<(App, App, PluginFolder, TabId, Instant)> {
    let Some((mut app, folder)) = garden(fixture, links::MANIFEST) else {
        return None;
    };
    let mut second = app.new_window().expect("a second window opens");
    second.open_file("Diary.md", OpenAs::Kept);
    settle(&mut second);
    let diary = tab_of(&second, "Diary.md");
    let at = Instant::now();
    let text = second.note(diary).unwrap().text().replace(was, typed);
    second.edit_note(diary, 1, &text, at);
    show_unlinked(&mut app);
    assert!(second.note(diary).unwrap().is_unsaved());
    assert_eq!(fixture.read("Diary.md"), DIARY);
    Some((app, second, folder, diary, at))
}

const LINKED: &[u8] = b"The [[Garden|garden]] grew.\r\n\r\nRain later.\r\n";

/// Press Link on Diary's mention in the first window, then let the
/// second window save its typing.
fn link_then_save(fixture: &Fixture, app: &mut App, second: &mut App, at: Instant) {
    press(app, "unlinked-0-0-link");
    assert_eq!(fixture.read("Diary.md"), LINKED);
    settle(second);
    second.save_due_notes(at + SAVE_PAUSE);
    settle_saves(second);
}

#[test]
fn link_in_a_note_with_unsaved_typing_keeps_both_at_the_next_save() {
    let fixture = fixture();
    let Some((mut app, mut second, _folder, diary, at)) =
        typed_in_diary(&fixture, "Rain later.", "Rain at noon.")
    else {
        return;
    };

    link_then_save(&fixture, &mut app, &mut second, at);

    assert_eq!(
        fixture.read("Diary.md"),
        b"The [[Garden|garden]] grew.\r\n\r\nRain at noon.\r\n"
    );
    let session = second.note(diary).unwrap();
    assert!(!session.is_unsaved());
    assert!(session.conflict().is_none());
    assert_eq!(
        session.text(),
        "The [[Garden|garden]] grew.\n\nRain at noon.\n"
    );
}

#[test]
fn link_in_text_you_changed_but_havent_saved_opens_conflict_review() {
    let fixture = fixture();
    let Some((mut app, mut second, _folder, diary, at)) =
        typed_in_diary(&fixture, "The garden grew.", "The garden grew tall.")
    else {
        return;
    };

    link_then_save(&fixture, &mut app, &mut second, at);

    assert_eq!(fixture.read("Diary.md"), LINKED, "Noura writes nothing");
    let session = second.note(diary).unwrap();
    assert_eq!(session.text(), "The garden grew tall.\n\nRain later.\n");
    let conflict = session.conflict().expect("conflict review opens");
    assert_eq!(
        conflict.file_text(),
        "The [[Garden|garden]] grew.\n\nRain later.\n"
    );
}

#[test]
fn outgoing_links_open_their_notes_and_a_missing_one_opens_nothing() {
    let fixture = fixture();
    let Some((mut app, _folder)) = garden(&fixture, links::MANIFEST) else {
        return;
    };
    let view = links::page(&app);
    assert_eq!(
        heading(view.root(), "outgoing"),
        Some(("Outgoing links".to_owned(), Some("2".to_owned())))
    );
    assert_eq!(labels(view.root(), "outgoing-list"), ["Compost"]);
    // A link that leads nowhere is text, outside the list.
    assert_eq!(text(view.root(), "outgoing-1").as_deref(), Some("Trellis"));

    open_row(&mut app, "outgoing-list", "outgoing-1");
    assert_eq!(active_path(&app).as_deref(), Some("Garden.md"));

    open_row(&mut app, "outgoing-list", "outgoing-0");
    assert_eq!(active_path(&app).as_deref(), Some("Compost.md"));
}

#[test]
fn without_link_mentions_link_writes_nothing_and_says_what_to_allow() {
    let manifest = links::MANIFEST.replace("[[capabilities]]\nname = \"link-mentions\"\n", "");
    assert!(!manifest.contains("name = \"link-mentions\""));
    let fixture = fixture();
    let Some((mut app, _folder)) = garden(&fixture, &manifest) else {
        return;
    };
    show_unlinked(&mut app);

    press(&mut app, "unlinked-0-0-link");

    assert_eq!(fixture.read("Diary.md"), DIARY);
    page_when(&mut app, "the page says what to allow", |root| {
        text(root, "unlinked-0-problem").as_deref()
            == Some("Allow Links to change notes in Settings.")
    });
}

#[test]
fn show_backlinks_opens_the_page_in_the_side_panel_beside_your_note() {
    let fixture = fixture();
    let Some((mut app, _folder)) = garden(&fixture, links::MANIFEST) else {
        return;
    };
    assert!(app.run_command(
        command_id::COMMAND_PALETTE,
        CommandSource::Menu,
        Instant::now()
    ));
    app.set_palette_query("show backlinks");
    assert!(app.run_palette_selection(Instant::now()));
    settle(&mut app);

    assert_eq!(
        app.active_side_tab().and_then(app_core::Tab::page_id),
        Some(links::PAGE)
    );
    assert_eq!(active_path(&app).as_deref(), Some("Garden.md"));
    page_for(&mut app, "Garden");
}
