//! The note screen through AccessKit: a note opens from the tree into the
//! editor with no properties beside it, the name field's
//! keyboard path renames the file, and the prompt about a note that
//! couldn't save offers its three choices.

use crate::support;
use std::time::Instant;

use egui::{Event, Key, Modifiers, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::{FakePicker, create_workspace, harness, settle, wait_until};

type Ui = Harness<'static, app_ui::NouraUi>;

const NOTE: &str = "---\nid: note_01jbcdefghjkmnpqrstvwxyz0a\ntype: note\ncolor: green\n\
                    done: false\ncreated: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n\
                    ---\n# Heading\n\nSome **bold** text.\n";

/// A workspace whose `Docs` folder holds the note `Plan.md`, opened.
fn opened(app_data: &std::path::Path, folder: &std::path::Path) -> Ui {
    opened_with(app_data, folder, &[])
}

/// A workspace whose `Docs` folder holds the note `Plan.md` and `files`,
/// each a name and its text, opened.
fn opened_with(app_data: &std::path::Path, folder: &std::path::Path, files: &[(&str, &str)]) -> Ui {
    create_workspace(app_data, folder);
    std::fs::create_dir_all(folder.join("Docs")).unwrap();
    std::fs::write(folder.join("Docs/Plan.md"), NOTE).unwrap();
    for (name, text) in files {
        std::fs::write(folder.join("Docs").join(name), text).unwrap();
    }
    let mut harness = harness(app_data, FakePicker::default());
    settle(&mut harness);
    harness
}

/// Open `Docs/Plan.md` from the tree.
fn open_plan(harness: &mut Ui) {
    harness
        .get_by_role_and_label(Role::TreeItem, "Docs")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run_steps(4);
}

fn name_field(harness: &Ui) -> egui_kittest::Node<'_> {
    harness.get_by_role_and_label(Role::TextInput, "File name")
}

/// As in the legacy app, a note opens with its name over its text and
/// nothing beside it, its frontmatter kept in the file.
#[test]
fn a_note_opens_from_the_tree_in_the_editor_with_its_name_and_no_properties_beside_it() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));

    open_plan(&mut harness);

    harness.get_by_role_and_label(Role::Document, "Note text");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    assert_eq!(
        name_field(&harness).accesskit_node().value().as_deref(),
        Some("Plan")
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Properties")
            .is_none()
    );
}

#[test]
fn a_markdown_file_without_an_id_opens_without_a_properties_panel() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("Plain.md"), "---\ntags: [a]\n---\nText\n").unwrap();
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);

    harness
        .get_by_role_and_label(Role::TreeItem, "Plain")
        .click();
    harness.run_steps(4);

    harness.get_by_role_and_label(Role::Document, "Note text");
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Properties")
            .is_none()
    );
}

/// Frontmatter with a lone carriage return once made the live preview read
/// every line after it one line off, and a callout there crashed it. Such
/// a file now opens in the live preview and keeps its bytes.
#[test]
fn a_file_with_a_lone_carriage_return_in_its_frontmatter_opens_in_the_preview() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    let bytes = "---\na\rb\n---\n> [!note] A\n";
    std::fs::write(folder.join("Odd.md"), bytes).unwrap();
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);

    harness.get_by_role_and_label(Role::TreeItem, "Odd").click();
    harness.run_steps(4);

    harness.get_by_role_and_label(Role::Document, "Note text");
    assert_eq!(
        std::fs::read_to_string(folder.join("Odd.md")).unwrap(),
        bytes
    );
}

/// A managed note's body can start with a divider or even a block shaped
/// like YAML without Noura reading it as frontmatter or changing its bytes.
#[test]
fn a_managed_note_starting_with_dividers_opens_in_the_preview_and_keeps_its_bytes() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    let prose = "---\nid: note_01jbcdefghjkmnpqrstvwxyz0b\ntype: note\n\
                 created: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n\
                 ---\n---\n\nFirst passage\n\n---\n\nSecond passage\n";
    let yaml_like = "---\nid: note_01jbcdefghjkmnpqrstvwxyz0c\ntype: note\n\
                     created: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n\
                     ---\n---\ntitle: Looks like YAML\n---\n\nBody\n";
    let unmanaged = "---\ntitle: Plan\n---\n\nBody\n";
    let mut harness = opened_with(
        app_data.path(),
        &folder,
        &[
            ("Prose.md", prose),
            ("YamlLike.md", yaml_like),
            ("Unmanaged.md", unmanaged),
        ],
    );

    harness
        .get_by_role_and_label(Role::TreeItem, "Docs")
        .click();
    harness.run_steps(4);
    for (label, file, expected) in [
        ("YamlLike", "Docs/YamlLike.md", yaml_like),
        ("Prose", "Docs/Prose.md", prose),
    ] {
        harness.get_by_role_and_label(Role::TreeItem, label).click();
        harness.run_steps(4);
        harness.get_by_role_and_label(Role::Document, "Note text");
        let app = harness.state().app();
        let tab = app.active_tab().unwrap().id();
        let session = app.note(tab).unwrap();
        assert!(!session.shows_whole_file());
        assert!(!session.shows_source());
        assert_eq!(
            std::fs::read_to_string(folder.join(file)).unwrap(),
            expected
        );
    }

    // In `Prose`, the passage between the two leading `---` dividers parses as
    // normal Markdown rather than frontmatter, so `[[` offers link completions.
    harness.key_press(Key::ArrowDown);
    harness.run_steps(2);
    harness.key_press(Key::ArrowDown);
    harness.run_steps(2);
    harness.event(Event::Text("[[".into()));
    harness.run_steps(4);
    assert!(
        harness
            .query_all_by_role(Role::ListBoxOption)
            .next()
            .is_some(),
        "expected link completions inside prose between leading dividers"
    );
    harness.key_press(Key::Escape);
    harness.run_steps(2);

    // By contrast, an unmanaged Markdown file still parses its leading `---`
    // block as frontmatter, so `[[` inside it stays literal text.
    harness
        .get_by_role_and_label(Role::TreeItem, "Unmanaged")
        .click();
    harness.run_steps(4);
    let app = harness.state().app();
    let tab = app.active_tab().unwrap().id();
    assert!(app.note(tab).unwrap().shows_whole_file());
    harness.key_press(Key::ArrowDown);
    harness.run_steps(2);
    harness.event(Event::Text("[[".into()));
    harness.run_steps(4);
    assert!(
        harness
            .query_all_by_role(Role::ListBoxOption)
            .next()
            .is_none(),
        "expected no link completions inside unmanaged frontmatter"
    );
}

#[test]
fn f2_moves_from_the_text_to_the_name_and_enter_renames_the_file() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    let mut harness = opened(app_data.path(), &folder);
    open_plan(&mut harness);
    assert!(!name_field(&harness).accesskit_node().is_focused());

    harness.key_press(Key::F2);
    harness.run_steps(4);
    assert!(name_field(&harness).accesskit_node().is_focused());
    // The whole name is selected, so typing replaces it.
    harness.event(Event::Text("Roadmap".into()));
    harness.run_steps(4);
    harness.key_press(Key::Enter);
    harness.run_steps(4);

    assert!(!folder.join("Docs/Plan.md").exists());
    assert_eq!(
        std::fs::read_to_string(folder.join("Docs/Roadmap.md")).unwrap(),
        NOTE
    );
    assert_eq!(
        name_field(&harness).accesskit_node().value().as_deref(),
        Some("Roadmap")
    );
    assert!(!name_field(&harness).accesskit_node().is_focused());
    assert!(
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Note text")
            .accesskit_node()
            .is_focused()
    );
    // The Enter that left the field isn't a line break in the text.
    let app = harness.state().app();
    let tab = app.active_tab().unwrap().id();
    assert!(!app.note(tab).unwrap().is_unsaved());
    assert_eq!(
        app.note(tab).unwrap().text(),
        "# Heading\n\nSome **bold** text.\n"
    );
}

/// A note whose text opens with a heading that says its name shows the
/// name once, in that heading: the name field above the text stays away
/// until F2 asks for it, and a rename that makes the two differ keeps it.
#[test]
fn a_heading_that_says_the_name_replaces_the_name_field_until_f2() {
    const BRIEF: &str = "---\nid: note_01jbcdefghjkmnpqrstvwxyz0b\ntype: note\n\
                         created: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n\
                         ---\n# Brief\n\nThe short version.\n";
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    let mut harness = opened_with(app_data.path(), &folder, &[("Brief.md", BRIEF)]);
    harness
        .get_by_role_and_label(Role::TreeItem, "Docs")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(Role::TreeItem, "Brief")
        .click();
    harness.run_steps(4);
    let name_field_shows = |harness: &Ui| {
        harness
            .query_by_role_and_label(Role::TextInput, "File name")
            .is_some()
    };
    assert!(!name_field_shows(&harness));

    // Escape puts it away again.
    harness.key_press(Key::F2);
    harness.run_steps(4);
    assert!(name_field(&harness).accesskit_node().is_focused());
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    assert!(!name_field_shows(&harness));

    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Note text")
        .click();
    harness.run_steps(4);
    harness.key_press(Key::F2);
    harness.run_steps(4);
    harness.event(Event::Text("Summary".into()));
    harness.run_steps(4);
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert_eq!(
        std::fs::read_to_string(folder.join("Docs/Summary.md")).unwrap(),
        BRIEF
    );
    assert_eq!(
        name_field(&harness).accesskit_node().value().as_deref(),
        Some("Summary")
    );
}

#[test]
fn escape_in_the_name_field_keeps_the_old_name() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    let mut harness = opened(app_data.path(), &folder);
    open_plan(&mut harness);

    harness.key_press(Key::F2);
    harness.run_steps(4);
    harness.event(Event::Text("Something else".into()));
    harness.run_steps(4);
    harness.key_press(Key::Escape);
    harness.run_steps(4);

    assert!(folder.join("Docs/Plan.md").exists());
    assert_eq!(
        name_field(&harness).accesskit_node().value().as_deref(),
        Some("Plan")
    );
}

#[test]
fn a_taken_name_says_so_under_the_field() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    let mut harness = opened(app_data.path(), &folder);
    std::fs::write(folder.join("Docs/Taken.md"), "x").unwrap();
    open_plan(&mut harness);

    harness.key_press(Key::F2);
    harness.run_steps(4);
    harness.event(Event::Text("Taken".into()));
    harness.run_steps(4);
    harness.key_press(Key::Enter);
    harness.run_steps(4);

    assert!(folder.join("Docs/Plan.md").exists());
    harness.get_by_label("A file with that name already exists in this folder.");
    for (language, problem) in [
        (
            app_core::LanguageChoice::Fr,
            "Un fichier de ce nom existe déjà dans ce dossier.",
        ),
        (
            app_core::LanguageChoice::Es,
            "Ya existe un archivo con ese nombre en esta carpeta.",
        ),
    ] {
        harness.state_mut().app_mut().set_language(language);
        harness.run_steps(4);
        harness.get_by_label(problem);
    }
}

#[test]
fn typing_in_the_note_saves_it_after_a_pause() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    let mut harness = opened(app_data.path(), &folder);
    open_plan(&mut harness);

    harness.event(Event::Text("Typed. ".into()));
    harness.run_steps(4);

    let path = folder.join("Docs/Plan.md");
    wait_until(&mut harness, |_| {
        std::fs::read_to_string(&path).unwrap() != NOTE
    });
    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written.matches("Typed. ").count(), 1, "{written:?}");
    assert_eq!(written.replace("Typed. ", ""), NOTE);
}

/// Close tab runs before a field could report losing the keyboard, so
/// what the name field holds goes in first.
#[test]
fn closing_the_tab_from_a_field_keeps_what_you_typed_in_it() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    let mut harness = opened(app_data.path(), &folder);
    open_plan(&mut harness);
    let path = folder.join("Docs/Plan.md");
    let written = std::fs::read_to_string(&path).unwrap();
    harness.key_press(Key::F2);
    harness.run_steps(4);
    harness.event(Event::Text("Roadmap".into()));
    harness.run_steps(4);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::W);
    harness.run_steps(4);

    wait_until(&mut harness, |harness| {
        harness.state().app().document().is_none()
    });
    assert!(!path.exists());
    assert_eq!(
        std::fs::read_to_string(folder.join("Docs/Roadmap.md")).unwrap(),
        written
    );
}

/// The field next to a note's text.
#[derive(Debug, Clone, Copy)]
enum Field {
    /// F2, then `Roadmap` over the name `Plan`.
    Name,
}

const FIELDS: [Field; 1] = [Field::Name];

/// Type in `field` of the note the window shows, without leaving it.
fn type_in(harness: &mut Ui, field: Field) {
    match field {
        Field::Name => {
            harness.key_press(Key::F2);
            harness.run_steps(4);
            harness.event(Event::Text("Roadmap".into()));
            harness.run_steps(4);
        }
    }
}

/// Whether what `type_in` typed in `field` reached the file.
fn went_in(folder: &std::path::Path, field: Field) -> bool {
    match field {
        Field::Name => {
            !folder.join("Docs/Plan.md").exists() && folder.join("Docs/Roadmap.md").exists()
        }
    }
}

/// Typing in the name field of the note `Plan`, then `leave`, keeps the
/// typing. When `second_tab` is true, another tab stays open so the tab bar
/// shows close buttons.
fn leaving_keeps_the_typing_with(second_tab: bool, leave: impl Fn(&mut Ui)) {
    for field in FIELDS {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        let mut harness = opened_with(app_data.path(), &folder, &[("Other.md", "Other text\n")]);
        if second_tab {
            harness.state_mut().app_mut().new_tab();
            harness.run_steps(2);
        }
        open_plan(&mut harness);
        type_in(&mut harness, field);
        assert!(!went_in(&folder, field), "{field:?} waits for leaving");

        leave(&mut harness);
        harness.run_steps(4);

        wait_until(&mut harness, |_| went_in(&folder, field));
    }
}

/// Typing in the name field of the note `Plan`, then `leave`, keeps the
/// typing.
fn leaving_keeps_the_typing(leave: impl Fn(&mut Ui)) {
    leaving_keeps_the_typing_with(false, leave);
}

/// The close button reacts to the click before the note draws its fields
/// again, so what a field holds goes in as the click lands.
#[test]
fn the_tab_s_close_button_keeps_what_you_typed_in_a_field() {
    leaving_keeps_the_typing_with(true, |harness| {
        harness
            .get_by_role_and_label(Role::Button, "Close Plan")
            .click();
    });
}

#[test]
fn a_screen_reader_s_click_on_the_close_button_keeps_what_you_typed_in_a_field() {
    leaving_keeps_the_typing_with(true, |harness| {
        harness
            .get_by_role_and_label(Role::Button, "Close Plan")
            .click_accesskit();
    });
}

#[test]
fn a_middle_click_on_the_tab_keeps_what_you_typed_in_a_field() {
    leaving_keeps_the_typing_with(true, |harness| {
        harness
            .get_by_role_and_label(Role::Tab, "Plan (preview)")
            .click_button(egui::PointerButton::Middle);
    });
}

/// A note opened from the tree is a preview, which the next file opened
/// from the tree replaces.
#[test]
fn opening_another_file_in_the_preview_tab_keeps_what_you_typed_in_a_field() {
    leaving_keeps_the_typing(|harness| {
        harness
            .get_by_role_and_label(Role::TreeItem, "Other")
            .click();
    });
}

/// A click inside the field you type in moves the caret and leaves the
/// typing in the field, so Escape still cancels it.
#[test]
fn a_click_in_the_field_you_type_in_keeps_the_typing_there() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    let mut harness = opened(app_data.path(), &folder);
    open_plan(&mut harness);
    type_in(&mut harness, Field::Name);

    name_field(&harness).click();
    harness.run_steps(4);
    assert!(name_field(&harness).accesskit_node().is_focused());
    harness.key_press(Key::Escape);
    harness.run_steps(4);

    assert!(folder.join("Docs/Plan.md").exists());
    assert!(!folder.join("Docs/Roadmap.md").exists());
}

/// A file that isn't UTF-8 text says so, and Try again reads it again.
#[test]
fn try_again_opens_a_file_that_couldn_t_open_before() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("Bytes.md"), b"\xff\xfe not UTF-8").unwrap();
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "Bytes")
        .click();
    harness.run_steps(4);
    harness.get_by_label("Noura can't read this file as text because it isn't UTF-8.");

    std::fs::write(folder.join("Bytes.md"), "Text now\n").unwrap();
    harness
        .get_by_role_and_label(Role::Button, "Try again")
        .click();
    harness.run_steps(4);

    harness.get_by_role_and_label(Role::Document, "Note text");
}

/// The note's selection in its characters, where it starts and where the
/// caret is, as the editor reports it to assistive technology.
fn selection(harness: &Ui) -> (usize, usize) {
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Note text");
    let selection = note
        .accesskit_node()
        .data()
        .text_selection()
        .expect("the note reports its selection");
    let offset = |position: egui::accesskit::TextPosition| {
        let mut before = 0;
        for run in note.children() {
            let run = run.accesskit_node();
            if run.locate().0 == position.node {
                return before + position.character_index;
            }
            before += run.data().character_lengths().len();
        }
        panic!("no text run holds the position");
    };
    (offset(selection.anchor), offset(selection.focus))
}

/// A backlink opens its note at the mention: the editor selects it, in
/// the text after the note's frontmatter, both when the note opens and
/// when its tab is open already.
#[test]
fn a_note_opened_at_a_range_selects_it_in_the_editor() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    let in_file = |needle: &str| {
        let start = NOTE.find(needle).unwrap();
        start..start + needle.len()
    };
    let body = &NOTE[NOTE.find("# Heading").unwrap()..];
    let in_text = |needle: &str| {
        let start = body[..body.find(needle).unwrap()].chars().count();
        (start, start + needle.chars().count())
    };

    harness.state_mut().app_mut().open_file_at(
        "Docs/Plan.md",
        in_file("Some"),
        app_core::OpenAs::Kept,
    );
    harness.run_steps(4);
    assert_eq!(selection(&harness), in_text("Some"));

    harness.state_mut().app_mut().open_file_at(
        "Docs/Plan.md",
        in_file("Heading"),
        app_core::OpenAs::Preview,
    );
    harness.run_steps(4);
    assert_eq!(selection(&harness), in_text("Heading"));
    assert_eq!(harness.state().app().tabs().len(), 1);
}

mod failed_saves {
    use support::read_only;

    use super::*;

    /// The note open with typing that couldn't save, and the prompt that
    /// closing its tab brings up.
    fn prompt(folder: &std::path::Path, harness: &mut Ui) {
        open_plan(harness);
        read_only(&folder.join("Docs"), true);
        harness.event(Event::Text("Typed. ".into()));
        harness.run_steps(4);
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(Role::Alert, "Changes aren\u{2019}t saved")
                .is_some()
        });
        harness.key_press_modifiers(Modifiers::COMMAND, Key::W);
        harness.run_steps(4);
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(
                    Role::AlertDialog,
                    "Couldn\u{2019}t save \u{201c}Plan\u{201d}",
                )
                .is_some()
        });
    }

    #[test]
    fn a_failed_save_shows_why_in_the_note_with_try_again() {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        let mut harness = opened(app_data.path(), &folder);
        open_plan(&mut harness);
        read_only(&folder.join("Docs"), true);

        harness.event(Event::Text("Typed. ".into()));
        harness.run_steps(4);
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Alert, "Changes aren\u{2019}t saved")
                .is_some()
        });

        harness.get_by_label("Noura doesn't have permission to change this file.");
        read_only(&folder.join("Docs"), false);
        harness
            .get_by_role_and_label(Role::Button, "Try again")
            .click();
        harness.run_steps(4);
        let path = folder.join("Docs/Plan.md");
        wait_until(&mut harness, |_| {
            std::fs::read_to_string(&path).unwrap() != NOTE
        });
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Alert, "Changes aren\u{2019}t saved")
                .is_none()
        });
    }

    #[test]
    fn the_prompt_names_the_file_and_escape_keeps_editing() {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        let mut harness = opened(app_data.path(), &folder);
        prompt(&folder, &mut harness);

        harness.get_by_label(
            "Noura doesn't have permission to change this file. Your changes are still in the \
             note.",
        );
        let dialog = harness.get_by_role_and_label(
            Role::AlertDialog,
            "Couldn\u{2019}t save \u{201c}Plan\u{201d}",
        );
        dialog.get_by_role_and_label(Role::Button, "Keep editing");
        dialog.get_by_role_and_label(Role::Button, "Discard changes");
        assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
        assert!(
            dialog
                .get_by_role_and_label(Role::Button, "Try again")
                .accesskit_node()
                .is_focused()
        );
        // Tab moves along the prompt's buttons.
        harness.key_press(Key::Tab);
        harness.run_steps(4);
        let dialog = harness.get_by_role_and_label(
            Role::AlertDialog,
            "Couldn\u{2019}t save \u{201c}Plan\u{201d}",
        );
        assert!(
            !dialog
                .get_by_role_and_label(Role::Button, "Try again")
                .accesskit_node()
                .is_focused()
        );

        harness.key_press(Key::Escape);
        harness.run_steps(4);

        assert!(
            harness
                .query_by_role_and_label(
                    Role::AlertDialog,
                    "Couldn\u{2019}t save \u{201c}Plan\u{201d}"
                )
                .is_none()
        );
        harness.get_by_role_and_label(Role::Document, "Note text");
        read_only(&folder.join("Docs"), false);
        assert_eq!(
            std::fs::read_to_string(folder.join("Docs/Plan.md")).unwrap(),
            NOTE
        );
    }

    #[test]
    fn enter_on_try_again_saves_and_closes_the_tab() {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        let mut harness = opened(app_data.path(), &folder);
        prompt(&folder, &mut harness);
        read_only(&folder.join("Docs"), false);

        harness.key_press(Key::Enter);
        harness.run_steps(4);

        let path = folder.join("Docs/Plan.md");
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Document, "Note text")
                .is_none()
        });
        assert_ne!(std::fs::read_to_string(&path).unwrap(), NOTE);
    }

    /// The title of the prompt on screen, once one shows.
    fn prompt_title(harness: &mut Ui) -> String {
        wait_until(harness, |harness| {
            harness.query_by_role(Role::AlertDialog).is_some()
        });
        harness
            .get_by_role(Role::AlertDialog)
            .accesskit_node()
            .label()
            .unwrap_or_default()
    }

    /// Two notes can't save as you quit. Discard changes on the first
    /// prompt, then Keep editing on the second: the first note stays open
    /// and its editor shows the file's text, so your next edit saves on top
    /// of it and never brings the discarded typing back.
    #[test]
    fn a_discarded_note_that_stays_open_drops_its_typing_from_the_editor() {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        create_workspace(app_data.path(), &folder);
        std::fs::create_dir_all(folder.join("Docs")).unwrap();
        std::fs::write(folder.join("Docs/Plan.md"), NOTE).unwrap();
        std::fs::write(folder.join("Docs/Other.md"), "Other text\n").unwrap();
        let mut harness = harness(app_data.path(), FakePicker::default());
        settle(&mut harness);
        open_plan(&mut harness);
        read_only(&folder.join("Docs"), true);
        harness.event(Event::Text("Typed. ".into()));
        harness.run_steps(4);
        harness
            .get_by_role_and_label(Role::TreeItem, "Other")
            .click();
        harness.run_steps(4);
        harness.event(Event::Text("Typed. ".into()));
        harness.run_steps(4);
        wait_until(&mut harness, |harness| {
            harness.state().app().tabs().len() == 2
                && harness
                    .state()
                    .app()
                    .tabs()
                    .iter()
                    .filter_map(|tab| harness.state().app().note(tab.id()))
                    .all(|note| note.save_problem().is_some())
        });

        assert!(
            harness
                .state_mut()
                .run_menu_command(app_core::command_id::QUIT, Instant::now())
        );
        harness.run_steps(4);
        let first = prompt_title(&mut harness);
        harness
            .get_by_role(Role::AlertDialog)
            .get_by_role_and_label(Role::Button, "Discard changes")
            .click();
        harness.run_steps(4);
        let second = prompt_title(&mut harness);
        assert_ne!(first, second);
        harness
            .get_by_role(Role::AlertDialog)
            .get_by_role_and_label(Role::Button, "Keep editing")
            .click();
        harness.run_steps(4);
        assert!(harness.query_by_role(Role::AlertDialog).is_none());
        assert!(!harness.state().is_quitting());

        // Back to the discarded note, now that its folder takes writes.
        read_only(&folder.join("Docs"), false);
        let (name, original) = if first.contains("Plan") {
            ("Plan.md", NOTE)
        } else {
            ("Other.md", "Other text\n")
        };
        let discarded = harness
            .state()
            .app()
            .tabs()
            .iter()
            .find(|tab| {
                tab.file()
                    .is_some_and(|file| file.relative_path.ends_with(name))
            })
            .unwrap()
            .id();
        harness.state_mut().app_mut().activate_tab(discarded);
        harness.run_steps(4);
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Note text")
            .click();
        harness.run_steps(4);
        harness.event(Event::Text("More. ".into()));
        harness.run_steps(4);

        let path = folder.join("Docs").join(name);
        wait_until(&mut harness, |_| {
            std::fs::read_to_string(&path).unwrap() != original
        });
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("Typed. "), "{written:?}");
        assert_eq!(written.replace("More. ", ""), original, "{written:?}");
    }

    #[test]
    fn discard_changes_closes_the_tab_and_leaves_the_file() {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        let mut harness = opened(app_data.path(), &folder);
        prompt(&folder, &mut harness);

        harness
            .get_by_role_and_label(
                Role::AlertDialog,
                "Couldn\u{2019}t save \u{201c}Plan\u{201d}",
            )
            .get_by_role_and_label(Role::Button, "Discard changes")
            .click();
        harness.run_steps(4);

        assert!(
            harness
                .query_by_role_and_label(Role::Document, "Note text")
                .is_none()
        );
        read_only(&folder.join("Docs"), false);
        assert_eq!(
            std::fs::read_to_string(folder.join("Docs/Plan.md")).unwrap(),
            NOTE
        );
    }
}
