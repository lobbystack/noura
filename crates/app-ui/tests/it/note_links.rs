//! Links in the open note, through the window: a click on a drawn link
//! opens its target under the preview-tab rules, at the heading it names,
//! a click on visible link
//! source places the caret, Cmd-click, Ctrl-click and a middle-click open
//! a new tab, Alt-Enter follows the link at the caret, typing `[[` lists
//! the workspace's files, and a link that leads nowhere offers Create.
//! Tab state comes from `app-core`.

use crate::support;
use std::path::Path;

use app_core::Platform;
use app_ui::theme::Palette;
use editor_egui::palette::contrast_ratio;
use egui::{Color32, Event, Key, Modifiers, PointerButton, Pos2, Shape, Theme, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT as _, Queryable},
};
use support::{
    create_workspace, harness_for, point_at, press_with,
    scenes::{Draw, Stage},
    settle,
};

type Ui = Harness<'static, app_ui::NouraUi>;

/// Puts the caret or a selection in place before a click.
type Setup = fn(&mut Ui);

const PLAN: &str = "See [[Other]] and [the draft](Draft.md).\n";

/// A workspace whose note `Plan` links to `Other` and `Draft`, with
/// `Plan` opened from the tree in a preview tab.
fn opened_plan(app_data: &Path, folder: &Path, platform: Platform) -> Ui {
    create_workspace(app_data, folder);
    std::fs::write(folder.join("Plan.md"), PLAN).unwrap();
    std::fs::write(folder.join("Other.md"), "Other\n").unwrap();
    std::fs::write(folder.join("Draft.md"), "Draft\n").unwrap();
    let mut harness = harness_for(app_data, platform, |_| {});
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run_steps(4);
    assert_eq!(tabs(&harness), [("Plan".to_owned(), true)]);
    harness
}

/// Each tab's title and whether it's the preview, as `app-core` has them.
fn tabs(harness: &Ui) -> Vec<(String, bool)> {
    harness
        .state()
        .app()
        .tabs()
        .iter()
        .map(|tab| (tab.title().to_owned(), tab.is_preview()))
        .collect()
}

fn active(harness: &Ui) -> Option<String> {
    let app = harness.state().app();
    app.active_tab().map(|tab| tab.title().to_owned())
}

/// The open note's text as the editor last reported it.
fn note_text(harness: &Ui) -> String {
    let app = harness.state().app();
    let tab = app.active_tab().expect("a tab is open").id();
    app.note(tab)
        .expect("the tab shows a note")
        .text()
        .to_owned()
}

/// Click `button` at `pos` with `modifiers` held, as a person does: the
/// pointer and the keys get there a few frames before the click. The
/// harness gives each event a frame, so the press and the release come a
/// frame apart.
fn click_at(harness: &mut Ui, pos: Pos2, button: PointerButton, modifiers: Modifiers) {
    click_held(harness, pos, button, modifiers, 0);
}

/// [`click_at`], with the button held down for `frames` more frames.
fn click_held(
    harness: &mut Ui,
    pos: Pos2,
    button: PointerButton,
    modifiers: Modifiers,
    frames: usize,
) {
    harness.event(Event::PointerMoved(pos));
    harness.event(Event::ModifiersChanged(modifiers));
    harness.run_steps(3);
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        });
        if pressed {
            harness.run_steps(1 + frames);
        }
    }
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.run_steps(6);
}

/// Move the caret into the Markdown link's source from the keyboard, so
/// the source shows: to the end of the line, then back past `.` and `)`.
fn caret_in_draft_link(harness: &mut Ui) {
    press_with(harness, Modifiers::NONE, Key::End);
    press_with(harness, Modifiers::NONE, Key::ArrowLeft);
    press_with(harness, Modifiers::NONE, Key::ArrowLeft);
}

/// Move the caret into the wikilink's target from the keyboard, so its
/// source shows: from the start of the line to after `Ot`.
fn caret_in_other_link(harness: &mut Ui) {
    press_with(harness, Modifiers::NONE, Key::Home);
    for _ in 0.."See [[Ot".len() {
        press_with(harness, Modifiers::NONE, Key::ArrowRight);
    }
    assert_eq!(caret(harness), "See [[Ot".len());
}

/// Nothing to place before a click on a drawn link.
fn nothing(_: &mut Ui) {}

/// The `[[` list's options, with whether each is highlighted. None while
/// the list is closed.
fn listed(harness: &Ui) -> Vec<(String, bool)> {
    harness
        .query_all_by_role(Role::ListBoxOption)
        .map(|option| {
            let node = option.accesskit_node();
            (
                node.label().unwrap_or_default(),
                node.is_selected().unwrap_or_default(),
            )
        })
        .collect()
}

/// The caret's offset in the note's characters, as the editor reports it
/// to assistive technology.
fn caret(harness: &Ui) -> usize {
    selection(harness).1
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

#[test]
fn a_click_on_a_drawn_link_opens_its_target_in_the_preview_tab() {
    for (needle, target) in [("Other", "Other"), ("the draft", "Draft")] {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let mut harness = opened_plan(
            app_data.path(),
            &parent.path().join("Garden"),
            Platform::Windows,
        );

        let pos = point_at(&harness, needle, 1);
        click_at(&mut harness, pos, PointerButton::Primary, Modifiers::NONE);

        assert_eq!(tabs(&harness), [(target.to_owned(), true)], "{needle:?}");
    }
}

/// A link to a heading opens its note with the heading selected, as the
/// editor reports it.
#[test]
fn a_click_on_a_link_to_a_heading_selects_the_heading_in_the_opened_note() {
    const OTHER: &str = "# Other\n\nIntro.\n\n## Beds\nSoil.\n";
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("Plan.md"), "See [[Other#Beds]] soon.\n").unwrap();
    std::fs::write(folder.join("Other.md"), OTHER).unwrap();
    let mut harness = harness_for(app_data.path(), Platform::Windows, |_| {});
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run_steps(4);

    let pos = point_at(&harness, "Other", 1);
    click_at(&mut harness, pos, PointerButton::Primary, Modifiers::NONE);

    assert_eq!(tabs(&harness), [("Other".to_owned(), true)]);
    let start = OTHER.find("## Beds").unwrap();
    assert_eq!(selection(&harness), (start, start + "## Beds".len()));
}

#[test]
fn a_click_on_a_labeled_link_in_a_table_cell_opens_its_target() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(
        folder.join("Plan.md"),
        "Intro.\n\n| a | b |\n| - | - |\n| see [[Other\\|the other]] | y |\n",
    )
    .unwrap();
    std::fs::write(folder.join("Other.md"), "Other\n").unwrap();
    let mut harness = harness_for(app_data.path(), Platform::Windows, |_| {});
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run_steps(4);

    let pos = point_at(&harness, "the other", 1);
    click_at(&mut harness, pos, PointerButton::Primary, Modifiers::NONE);

    assert_eq!(tabs(&harness), [("Other".to_owned(), true)]);
}

#[test]
fn a_click_on_visible_link_source_places_the_caret() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened_plan(
        app_data.path(),
        &parent.path().join("Garden"),
        Platform::Windows,
    );
    caret_in_draft_link(&mut harness);

    let pos = point_at(&harness, "Draft.md", 2);
    click_at(&mut harness, pos, PointerButton::Primary, Modifiers::NONE);

    assert_eq!(tabs(&harness), [("Plan".to_owned(), true)]);
    let destination = PLAN.find("Draft.md").unwrap();
    assert!(
        (destination + 2..=destination + 3).contains(&caret(&harness)),
        "the caret went to {}",
        caret(&harness)
    );
}

#[test]
fn a_click_on_link_source_the_caret_or_a_selection_shows_places_the_caret() {
    // Right after `]]`, as a pick from the `[[` list leaves the caret;
    // right after `)`; right before `[[`; and a selection over the links.
    let cases: [(&str, Setup, &str); 4] = [
        (
            "after ]]",
            |harness| {
                press_with(harness, Modifiers::NONE, Key::Home);
                for _ in 0.."See [[Other]]".len() {
                    press_with(harness, Modifiers::NONE, Key::ArrowRight);
                }
                assert_eq!(caret(harness), "See [[Other]]".len());
            },
            "Other",
        ),
        (
            "after )",
            |harness| {
                press_with(harness, Modifiers::NONE, Key::End);
                press_with(harness, Modifiers::NONE, Key::ArrowLeft);
                assert_eq!(caret(harness), PLAN.find(").").unwrap() + 1);
            },
            "Draft.md",
        ),
        (
            "before [[",
            |harness| {
                press_with(harness, Modifiers::NONE, Key::Home);
                for _ in 0.."See ".len() {
                    press_with(harness, Modifiers::NONE, Key::ArrowRight);
                }
                assert_eq!(caret(harness), "See ".len());
            },
            "Other",
        ),
        (
            "selection over the links",
            |harness| {
                press_with(harness, Modifiers::NONE, Key::Home);
                press_with(harness, Modifiers::SHIFT, Key::End);
            },
            "Draft.md",
        ),
    ];
    for (case, place, needle) in cases {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let mut harness = opened_plan(
            app_data.path(),
            &parent.path().join("Garden"),
            Platform::Windows,
        );
        place(&mut harness);

        let pos = point_at(&harness, needle, 2);
        click_at(&mut harness, pos, PointerButton::Primary, Modifiers::NONE);

        assert_eq!(tabs(&harness), [("Plan".to_owned(), true)], "{case}");
        let at = PLAN.find(needle).unwrap();
        assert!(
            (at + 2..=at + 3).contains(&caret(&harness)),
            "{case}: the caret went to {}",
            caret(&harness)
        );
    }
}

#[test]
fn a_link_just_picked_from_the_list_takes_a_plain_click_as_a_caret_move() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened_plan(
        app_data.path(),
        &parent.path().join("Garden"),
        Platform::Windows,
    );
    press_with(&mut harness, Modifiers::NONE, Key::End);
    harness.event(Event::Text(" [[oth".into()));
    harness.run_steps(3);
    press_with(&mut harness, Modifiers::NONE, Key::Enter);
    let text = note_text(&harness);
    assert_eq!(text, "See [[Other]] and [the draft](Draft.md). [[Other]]\n");

    // The edit kept the tab.
    assert_eq!(tabs(&harness), [("Plan".to_owned(), false)]);

    let pos = point_at(&harness, " [[Other]]\n", 4);
    click_at(&mut harness, pos, PointerButton::Primary, Modifiers::NONE);

    assert_eq!(tabs(&harness), [("Plan".to_owned(), false)]);
    let at = text.find(" [[Other]]\n").unwrap() + 4;
    assert!(
        (at..=at + 1).contains(&caret(&harness)),
        "the caret went to {}",
        caret(&harness)
    );
}

#[test]
fn a_ctrl_click_on_macos_opens_nothing() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened_plan(
        app_data.path(),
        &parent.path().join("Garden"),
        Platform::MacOs,
    );
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };

    let pos = point_at(&harness, "the draft", 1);
    click_at(&mut harness, pos, PointerButton::Primary, ctrl);

    assert_eq!(tabs(&harness), [("Plan".to_owned(), true)]);
}

/// A click that opens a link in a new tab.
struct NewTabClick {
    platform: Platform,
    /// What the caret shows before the click.
    place: Setup,
    /// The click lands on this character of the first such text.
    on: (&'static str, usize),
    button: PointerButton,
    modifiers: Modifiers,
    /// The title of the tab the link opens.
    opens: &'static str,
}

#[test]
fn cmd_click_ctrl_click_and_middle_click_open_a_new_tab() {
    let ctrl = Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    };
    let cmd = Modifiers {
        mac_cmd: true,
        command: true,
        ..Modifiers::NONE
    };
    let click = |platform, place: Setup, on, button, modifiers, opens| NewTabClick {
        platform,
        place,
        on,
        button,
        modifiers,
        opens,
    };
    let (primary, middle, none) = (
        PointerButton::Primary,
        PointerButton::Middle,
        Modifiers::NONE,
    );
    let drawn = ("the draft", 1);
    let draft_source = ("Draft.md", 2);
    let other_source = ("Other", 3);
    let cases = [
        // On the drawn link.
        click(Platform::Windows, nothing, drawn, primary, ctrl, "Draft"),
        click(Platform::MacOs, nothing, drawn, primary, cmd, "Draft"),
        click(Platform::Windows, nothing, drawn, middle, none, "Draft"),
        // On a Markdown link's visible source.
        click(
            Platform::Windows,
            caret_in_draft_link,
            draft_source,
            primary,
            ctrl,
            "Draft",
        ),
        click(
            Platform::MacOs,
            caret_in_draft_link,
            draft_source,
            primary,
            cmd,
            "Draft",
        ),
        click(
            Platform::Windows,
            caret_in_draft_link,
            draft_source,
            middle,
            none,
            "Draft",
        ),
        // On a wikilink's visible source.
        click(
            Platform::Linux,
            caret_in_other_link,
            other_source,
            primary,
            ctrl,
            "Other",
        ),
        click(
            Platform::MacOs,
            caret_in_other_link,
            other_source,
            primary,
            cmd,
            "Other",
        ),
        click(
            Platform::Windows,
            caret_in_other_link,
            other_source,
            middle,
            none,
            "Other",
        ),
    ];
    for (index, case) in cases.into_iter().enumerate() {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        let mut harness = opened_plan(app_data.path(), &folder, case.platform);
        (case.place)(&mut harness);
        let pos = point_at(&harness, case.on.0, case.on.1);

        click_at(&mut harness, pos, case.button, case.modifiers);

        let name = format!(
            "case {index}: {:?}, on {:?}, {:?}",
            case.platform, case.on.0, case.button
        );
        assert_eq!(
            tabs(&harness),
            [("Plan".to_owned(), true), (case.opens.to_owned(), false)],
            "{name}"
        );
        assert_eq!(active(&harness).as_deref(), Some(case.opens), "{name}");
    }
}

#[test]
fn a_click_held_for_a_few_frames_acts_as_a_quick_one() {
    let cmd = Modifiers {
        mac_cmd: true,
        command: true,
        ..Modifiers::NONE
    };
    for frames in [1, 2] {
        // A plain click on a drawn link opens it in the preview tab.
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        let mut harness = opened_plan(app_data.path(), &folder, Platform::MacOs);
        let pos = point_at(&harness, "Other", 1);
        click_held(
            &mut harness,
            pos,
            PointerButton::Primary,
            Modifiers::NONE,
            frames,
        );
        assert_eq!(tabs(&harness), [("Other".to_owned(), true)], "{frames}");

        // On visible source, a plain click places the caret and a
        // Cmd-click opens a new tab.
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        let mut harness = opened_plan(app_data.path(), &folder, Platform::MacOs);
        caret_in_draft_link(&mut harness);
        let pos = point_at(&harness, "Draft.md", 2);
        click_held(
            &mut harness,
            pos,
            PointerButton::Primary,
            Modifiers::NONE,
            frames,
        );
        assert_eq!(tabs(&harness), [("Plan".to_owned(), true)], "{frames}");
        let destination = PLAN.find("Draft.md").unwrap();
        assert!(
            (destination + 2..=destination + 3).contains(&caret(&harness)),
            "{frames}: the caret went to {}",
            caret(&harness)
        );
        click_held(&mut harness, pos, PointerButton::Primary, cmd, frames);
        assert_eq!(
            tabs(&harness),
            [("Plan".to_owned(), true), ("Draft".to_owned(), false)],
            "{frames}"
        );
    }
}

#[test]
fn alt_enter_follows_the_link_at_the_caret() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened_plan(
        app_data.path(),
        &parent.path().join("Garden"),
        Platform::Windows,
    );

    // Away from links, it does nothing.
    press_with(&mut harness, Modifiers::NONE, Key::Home);
    press_with(&mut harness, Modifiers::ALT, Key::Enter);
    assert_eq!(tabs(&harness), [("Plan".to_owned(), true)]);
    assert_eq!(note_text(&harness), PLAN);

    caret_in_draft_link(&mut harness);
    press_with(&mut harness, Modifiers::ALT, Key::Enter);
    assert_eq!(tabs(&harness), [("Draft".to_owned(), true)]);
}

#[test]
fn typing_two_brackets_lists_files_and_picking_one_inserts_its_link() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened_plan(
        app_data.path(),
        &parent.path().join("Garden"),
        Platform::Windows,
    );
    press_with(&mut harness, Modifiers::NONE, Key::End);

    harness.event(Event::Text(" [[".into()));
    harness.run_steps(3);
    let listed: Vec<String> = harness
        .get_all_by_role(Role::ListBoxOption)
        .map(|option| option.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(listed, ["Draft", "Other", "Plan"]);

    harness.event(Event::Text("oth".into()));
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::ListBox, "Link suggestions");
    press_with(&mut harness, Modifiers::NONE, Key::Enter);
    assert_eq!(
        note_text(&harness),
        "See [[Other]] and [the draft](Draft.md). [[Other]]\n"
    );
    assert!(harness.query_by_label("Link suggestions").is_none());

    // A click picks too.
    harness.event(Event::Text(" [[dr".into()));
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Draft")
        .click();
    harness.run_steps(4);
    assert_eq!(
        note_text(&harness),
        "See [[Other]] and [the draft](Draft.md). [[Other]] [[Draft]]\n"
    );

    // Escape closes the list and leaves the text.
    harness.event(Event::Text(" [[pl".into()));
    harness.run_steps(3);
    press_with(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(harness.query_by_label("Link suggestions").is_none());
    assert_eq!(
        note_text(&harness),
        "See [[Other]] and [the draft](Draft.md). [[Other]] [[Draft]] [[pl\n"
    );
}

/// Run frames, waiting in real time, until `done` holds.
fn wait_until(harness: &mut Ui, mut done: impl FnMut(&Ui) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !done(harness) {
        assert!(
            std::time::Instant::now() < deadline,
            "the screen never got there"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        harness.step();
    }
    harness.run_steps(3);
}

#[test]
fn typing_a_hash_lists_the_note_s_headings_and_picking_one_inserts_it() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("Plan.md"), "See\n\n## Goals\n").unwrap();
    std::fs::write(folder.join("Other.md"), "# Other\n\n## Beds\n\n## Paths\n").unwrap();
    let mut harness = harness_for(app_data.path(), Platform::Windows, |_| {});
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run_steps(4);
    press_with(&mut harness, Modifiers::NONE, Key::End);

    // Another note's headings show once they're read.
    harness.event(Event::Text(" [[Other#".into()));
    harness.run_steps(3);
    wait_until(&mut harness, |harness| !listed(harness).is_empty());
    assert_eq!(
        listed(&harness),
        [
            ("Other".to_owned(), true),
            ("Beds".to_owned(), false),
            ("Paths".to_owned(), false),
        ]
    );
    harness.event(Event::Text("pa".into()));
    harness.run_steps(3);
    press_with(&mut harness, Modifiers::NONE, Key::Enter);
    assert_eq!(note_text(&harness), "See [[Other#Paths]]\n\n## Goals\n");

    // `[[#` lists the note's own headings.
    harness.event(Event::Text(" [[#".into()));
    harness.run_steps(3);
    assert_eq!(listed(&harness), [("Goals".to_owned(), true)]);
    press_with(&mut harness, Modifiers::NONE, Key::Enter);
    assert_eq!(
        note_text(&harness),
        "See [[Other#Paths]] [[#Goals]]\n\n## Goals\n"
    );
}

#[test]
fn an_alias_shows_beside_its_note_and_picking_it_links_the_note() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("Plan.md"), "See\n").unwrap();
    std::fs::write(
        folder.join("Garden.md"),
        "---\naliases: [Backyard]\n---\n# Garden\n",
    )
    .unwrap();
    let mut harness = harness_for(app_data.path(), Platform::Windows, |_| {});
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run_steps(4);
    press_with(&mut harness, Modifiers::NONE, Key::End);

    harness.event(Event::Text(" [[back".into()));
    harness.run_steps(3);
    wait_until(&mut harness, |harness| !listed(harness).is_empty());
    assert_eq!(
        listed(&harness),
        [("Backyard, alias of Garden".to_owned(), true)]
    );
    press_with(&mut harness, Modifiers::NONE, Key::Enter);

    assert_eq!(note_text(&harness), "See [[Garden|Backyard]]\n");
}

#[test]
fn picking_an_alias_in_a_table_cell_keeps_the_cell_whole() {
    const HEAD: &str = "| a | b |\n| - | - |\n";
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("Plan.md"), format!("{HEAD}| x | y |\n")).unwrap();
    std::fs::write(
        folder.join("Garden.md"),
        "---\naliases: [Backyard]\n---\n# Garden\n",
    )
    .unwrap();
    let mut harness = harness_for(app_data.path(), Platform::Windows, |_| {});
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run_steps(4);

    // The caret goes after `x`, in the first cell of the last row.
    let target = HEAD.len() + "| x".len();
    for _ in 0..30 {
        if caret(&harness) >= target {
            break;
        }
        press_with(&mut harness, Modifiers::NONE, Key::ArrowRight);
    }
    assert_eq!(caret(&harness), target);

    harness.event(Event::Text(" [[back".into()));
    harness.run_steps(3);
    wait_until(&mut harness, |harness| !listed(harness).is_empty());
    press_with(&mut harness, Modifiers::NONE, Key::Enter);

    assert_eq!(
        note_text(&harness),
        format!("{HEAD}| x [[Garden\\|Backyard]] | y |\n")
    );
}

#[test]
fn a_pick_before_display_text_leaves_the_list_closed() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened_plan(
        app_data.path(),
        &parent.path().join("Garden"),
        Platform::Windows,
    );
    press_with(&mut harness, Modifiers::NONE, Key::End);
    harness.event(Event::Text(" [[p|the plan]]".into()));
    harness.run_steps(3);
    for _ in 0.."|the plan]]".len() {
        press_with(&mut harness, Modifiers::NONE, Key::ArrowLeft);
    }
    harness.event(Event::Text("l".into()));
    harness.run_steps(3);
    assert_eq!(listed(&harness), [("Plan".to_owned(), true)]);

    press_with(&mut harness, Modifiers::NONE, Key::Enter);
    assert_eq!(
        note_text(&harness),
        "See [[Other]] and [the draft](Draft.md). [[Plan|the plan]]\n"
    );
    // The caret stays in the link, before `|`, and the list stays closed,
    // so the next Enter starts a new line.
    assert!(harness.query_by_label("Link suggestions").is_none());
    press_with(&mut harness, Modifiers::NONE, Key::Enter);
    assert!(
        note_text(&harness).contains("[[Plan\n"),
        "{:?}",
        note_text(&harness)
    );
}

#[test]
fn the_list_takes_its_keys_only_with_no_modifier_held() {
    let shift_down = (Modifiers::SHIFT, Key::ArrowDown);
    for (modifiers, key) in [
        (Modifiers::ALT, Key::Enter),
        (Modifiers::SHIFT, Key::Enter),
        (Modifiers::SHIFT, Key::Tab),
        shift_down,
    ] {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let mut harness = opened_plan(
            app_data.path(),
            &parent.path().join("Garden"),
            Platform::Windows,
        );
        press_with(&mut harness, Modifiers::NONE, Key::End);
        harness.event(Event::Text(" [[".into()));
        harness.run_steps(3);
        let first = [
            ("Draft".to_owned(), true),
            ("Other".to_owned(), false),
            ("Plan".to_owned(), false),
        ];
        assert_eq!(listed(&harness), first);

        press_with(&mut harness, modifiers, key);

        let case = format!("{modifiers:?} {key:?}");
        assert!(
            !note_text(&harness).contains("[[Draft]]"),
            "{case} picked a file"
        );
        if (modifiers, key) == shift_down {
            assert!(
                !listed(&harness).contains(&("Other".to_owned(), true)),
                "{case} moved the list"
            );
        }
    }

    // Down alone moves through the list.
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened_plan(
        app_data.path(),
        &parent.path().join("Garden"),
        Platform::Windows,
    );
    press_with(&mut harness, Modifiers::NONE, Key::End);
    harness.event(Event::Text(" [[".into()));
    harness.run_steps(3);
    press_with(&mut harness, Modifiers::NONE, Key::ArrowDown);
    assert_eq!(
        listed(&harness),
        [
            ("Draft".to_owned(), false),
            ("Other".to_owned(), true),
            ("Plan".to_owned(), false),
        ]
    );
}

/// A click on a link to a note the workspace doesn't hold says so and
/// writes nothing. The notice's Create button makes the note beside the
/// linking note and opens it.
#[test]
fn a_link_that_leads_nowhere_offers_create_and_create_opens_the_new_note() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::create_dir_all(folder.join("Docs")).unwrap();
    std::fs::write(folder.join("Docs/Plan.md"), "See [[New idea]] soon.\n").unwrap();
    let mut harness = harness_for(app_data.path(), Platform::Windows, |_| {});
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "Docs")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run_steps(4);

    let pos = point_at(&harness, "New idea", 1);
    click_at(&mut harness, pos, PointerButton::Primary, Modifiers::NONE);

    harness.get_by_label("Couldn't open the link");
    harness.get_by_label("\u{201c}New idea\u{201d} isn't in this workspace yet.");
    assert!(!folder.join("Docs/New idea.md").exists());
    harness
        .get_by_role_and_label(Role::Button, "Create")
        .click();
    harness.run_steps(4);

    assert!(folder.join("Docs/New idea.md").exists());
    assert_eq!(active(&harness).as_deref(), Some("New idea"));
    assert!(harness.query_by_label("Couldn't open the link").is_none());
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Create")
            .is_none()
    );
}

/// Every line the last frame drew, with its color.
fn lines(harness: &Ui) -> Vec<([Pos2; 2], Color32)> {
    fn add(shape: &Shape, found: &mut Vec<([Pos2; 2], Color32)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| add(shape, found)),
            Shape::LineSegment { points, stroke } => found.push((*points, stroke.color)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        add(&clipped.shape, &mut found);
    }
    found
}

/// The color of the line drawn under `needle` in the open note.
fn underline(harness: &Ui, needle: &str) -> Color32 {
    let at = point_at(harness, needle, 1);
    lines(harness)
        .into_iter()
        .find(|([from, to], _)| {
            from.y == to.y
                && (from.x..=to.x).contains(&at.x)
                && (at.y..at.y + 14.0).contains(&from.y)
        })
        .unwrap_or_else(|| panic!("no line runs under {needle:?}"))
        .1
}

/// A link to a note you haven't written yet is part of taking notes, so it
/// draws in quiet text. A link that can't make a note stays red.
#[test]
fn a_link_to_a_note_not_written_yet_draws_quietly() {
    for (theme, palette) in [
        (Theme::Light, Palette::light()),
        (Theme::Dark, Palette::dark()),
    ] {
        let stage = Stage::workspace("Garden");
        stage.write("Soil.md", "Clay.\n").write(
            "Plan.md",
            "Read [[Soil]], write [[Spring]] and [watering](Water.md), \
             then see [the map](map.pdf) and [[../Outside]].\n",
        );
        let mut harness = stage.draw(Draw::Window { theme, gpu: false }).harness;
        harness
            .get_by_role_and_label(Role::TreeItem, "Plan")
            .click();
        settle(&mut harness);

        let quiet = palette.muted_foreground;
        assert_eq!(underline(&harness, "Spring"), quiet, "{theme:?}");
        assert_eq!(underline(&harness, "watering"), quiet, "{theme:?}");
        assert!(contrast_ratio(quiet, palette.background).passes_normal_text());
        for broken in ["the map", "../Outside"] {
            let color = underline(&harness, broken);
            assert_eq!(color, palette.destructive, "{broken:?} in {theme:?}");
        }
        let found = underline(&harness, "Soil");
        assert!(![quiet, palette.destructive].contains(&found), "{theme:?}");
    }
}

/// The lines drawn below `needle` in the open note, from the top down:
/// the underlines of the links there, in a note that draws no other line.
fn underlines_below(harness: &Ui, needle: &str) -> Vec<([Pos2; 2], Color32)> {
    let above = point_at(harness, needle, 0);
    let mut found = lines(harness);
    found.retain(|([from, to], _)| {
        from.y == to.y && from.y > above.y + 14.0 && from.x > above.x - 8.0
    });
    found.sort_by(|a, b| a.0[0].y.total_cmp(&b.0[0].y));
    found
}

/// The links in an embedded note lead from that note: `Bread.md` beside it
/// opens, not the one beside the note that shows it, and each draws as it
/// does in the note itself.
#[test]
fn a_link_in_an_embedded_note_opens_and_draws_from_that_note() {
    // The harness draws in the dark theme.
    let palette = Palette::dark();
    let cmd = Modifiers {
        mac_cmd: true,
        command: true,
        ..Modifiers::NONE
    };
    for (modifiers, new_tab) in [(Modifiers::NONE, false), (cmd, true)] {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        create_workspace(app_data.path(), &folder);
        std::fs::create_dir(folder.join("Kitchen")).unwrap();
        for (path, text) in [
            ("Week.md", "Monday\n\n![[Soup]]\n"),
            ("Bread.md", "Rye\n"),
            ("Kitchen/Bread.md", "Sourdough\n"),
            (
                "Kitchen/Soup.md",
                "[bread](Bread.md)\n\n[[Stock]]\n\n[menu](menu.pdf)\n",
            ),
        ] {
            std::fs::write(folder.join(path), text).unwrap();
        }
        let mut harness = harness_for(app_data.path(), Platform::MacOs, |_| {});
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::TreeItem, "Week")
            .click();
        // The three links, once the embed's text is read.
        harness.run_steps(4);
        wait_until(&mut harness, |harness| {
            underlines_below(harness, "Monday").len() == 3
        });
        let links = underlines_below(&harness, "Monday");
        assert_eq!(links[1].1, palette.muted_foreground, "not written yet");
        assert_eq!(links[2].1, palette.destructive, "a missing PDF");
        assert!(![links[1].1, links[2].1].contains(&links[0].1));

        let ([from, to], _) = links[0];
        let on_bread = Pos2::new((from.x + to.x) / 2.0, from.y - 5.0);
        click_at(&mut harness, on_bread, PointerButton::Primary, modifiers);

        let app = harness.state().app();
        let opened: Vec<&str> = app
            .tabs()
            .iter()
            .filter_map(|tab| Some(tab.file()?.relative_path.as_str()))
            .collect();
        match new_tab {
            true => assert_eq!(opened, ["Week.md", "Kitchen/Bread.md"]),
            false => assert_eq!(opened, ["Kitchen/Bread.md"]),
        }
    }
}

/// A link to a section of its own note draws as any other link once the
/// note has that section, and as one that leads nowhere until then.
#[test]
fn a_link_to_a_section_of_its_own_note_draws_as_any_link() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    let links = "[[Plan]]\n\n[[#Beds]]\n\n[tip](#^tip)\n\n[[#Compost]]\n";
    // The embed shows the start of the note, and the sections come later.
    let rest = "Dig. ".repeat(400);
    for (path, text) in [
        (
            "Plan.md",
            format!("Monday\n\n{links}\n## Beds\n\nWater. ^tip\n"),
        ),
        (
            "Long.md",
            format!("{links}\n{rest}\n\n## Beds\n\nWater. ^tip\n"),
        ),
        ("Week.md", "Monday\n\n![[Long]]\n".to_owned()),
    ] {
        std::fs::write(folder.join(path), text).unwrap();
    }
    let mut harness = harness_for(app_data.path(), Platform::MacOs, |_| {});
    settle(&mut harness);
    let broken = Palette::dark().destructive;
    let colors = |harness: &Ui| -> Vec<Color32> {
        let links = underlines_below(harness, "Monday");
        links.into_iter().map(|(_, color)| color).collect()
    };
    for note in ["Week", "Plan"] {
        harness.get_by_role_and_label(Role::TreeItem, note).click();
        harness.run_steps(4);
        wait_until(&mut harness, |harness| {
            colors(harness).get(3) == Some(&broken)
        });
        let found = colors(&harness);
        assert_ne!(found[0], broken, "{note}");
        assert_eq!(found, [found[0], found[0], found[0], broken], "{note}");
    }

    // Writing the heading is enough.
    let start = point_at(&harness, "Monday", 0);
    click_at(&mut harness, start, PointerButton::Primary, Modifiers::NONE);
    press_with(&mut harness, Modifiers::NONE, Key::Home);
    harness.event(Event::Text("# Compost".into()));
    harness.run_steps(2);
    press_with(&mut harness, Modifiers::NONE, Key::Enter);
    assert!(note_text(&harness).starts_with("# Compost\nMonday\n"));
    let found = colors(&harness);
    assert_eq!(found, [found[0]; 4]);
    assert_ne!(found[0], broken);
}
