//! Settings through AccessKit: its sections, labels, keyboard paths and
//! what its controls do.

use crate::support;
use std::{
    io,
    sync::{Arc, Mutex},
    time::Instant,
};

use app_core::{ABOUT_LINKS, LoginItem, Platform, VERSION, command_id};
use app_ui::theme::Palette;
use editor_egui::SpellChecker;
use egui::{
    Key, Modifiers, Theme,
    accesskit::{AriaCurrent, Role, Toggled},
};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::{
    FakePicker, FakeSystem, create_workspace, harness_for, harness_on, harness_with, settle,
    wait_until,
};

type Ui = Harness<'static, app_ui::NouraUi>;

/// A login item that keeps its state in memory.
#[derive(Default)]
struct FakeLoginItem(Mutex<bool>);

impl LoginItem for FakeLoginItem {
    fn is_enabled(&self) -> io::Result<bool> {
        Ok(*self.0.lock().unwrap())
    }

    fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        *self.0.lock().unwrap() = enabled;
        Ok(())
    }
}

struct Opened {
    harness: Ui,
    system: Arc<FakeSystem>,
    login: Arc<FakeLoginItem>,
    /// The app data and the workspace's parent folder, which last as long
    /// as the test binds them.
    folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace named Garden, opened at launch, with a fake system and a
/// fake login item.
fn opened() -> Opened {
    opened_with(&[])
}

/// [`opened`], with `files` in the workspace.
fn opened_with(files: &[(&str, &str)]) -> Opened {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    for (name, text) in files {
        std::fs::write(folder.join(name), text).unwrap();
    }
    let system = FakeSystem::new(Platform::MacOs);
    let login = Arc::new(FakeLoginItem::default());
    let item = login.clone();
    let mut harness = harness_on(
        app_data.path(),
        FakePicker::default(),
        system.clone(),
        move |app| app.set_login_item(item),
    );
    settle(&mut harness);
    Opened {
        harness,
        system,
        login,
        folders: (app_data, parent),
    }
}

fn open_settings(harness: &mut Ui) {
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
}

fn dialog(harness: &Ui) -> egui_kittest::Node<'_> {
    harness.get_by_role_and_label(Role::Dialog, "Settings")
}

fn section<'a>(harness: &'a Ui, title: &'a str) -> egui_kittest::Node<'a> {
    harness
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, title)
}

fn choose_section(harness: &mut Ui, title: &str) {
    // A section low in the list may sit below the dialog's edge, so the
    // click goes through AccessKit.
    section(harness, title).click_accesskit();
    harness.run();
}

#[test]
fn the_rail_s_settings_button_opens_settings_with_its_sections_by_group() {
    let Opened {
        mut harness,
        folders: _folders,
        ..
    } = opened();
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_none()
    );

    open_settings(&mut harness);

    let nav = dialog(&harness).get_by_role_and_label(Role::Navigation, "Settings sections");
    let groups: Vec<(String, Vec<String>)> = nav
        .get_all_by_role(Role::Group)
        .map(|group| {
            let sections = group
                .get_all_by_role(Role::Button)
                .filter_map(|button| button.accesskit_node().label())
                .collect();
            (group.accesskit_node().label().unwrap_or_default(), sections)
        })
        .collect();
    assert_eq!(
        groups,
        [
            (
                "This computer".to_owned(),
                vec![
                    "General".to_owned(),
                    "Interface".to_owned(),
                    "Editor".to_owned(),
                    "Keyboard shortcuts".to_owned(),
                    "Account".to_owned()
                ]
            ),
            (
                "Workspace".to_owned(),
                vec![
                    "Workspace".to_owned(),
                    "Plugins".to_owned(),
                    "Sync".to_owned(),
                ]
            ),
            ("App".to_owned(), vec!["About Noura".to_owned()]),
        ]
    );
    // General shows first, and has the keyboard focus.
    let general = section(&harness, "General");
    assert_eq!(
        general.accesskit_node().aria_current(),
        Some(AriaCurrent::Page)
    );
    assert!(general.is_focused());
    assert_eq!(
        section(&harness, "Editor").accesskit_node().aria_current(),
        None
    );

    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_none()
    );
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Settings")
            .is_focused()
    );
}

/// Every interactive node in Settings, as its role and label.
fn controls(harness: &Ui) -> Vec<(Role, Option<String>)> {
    dialog(harness)
        .query_all(egui_kittest::kittest::By::new().predicate(|node| {
            matches!(
                node.role(),
                Role::Button
                    | Role::CheckBox
                    | Role::Switch
                    | Role::RadioButton
                    | Role::TextInput
                    | Role::Link
            )
        }))
        .map(|node| (node.accesskit_node().role(), node.accesskit_node().label()))
        .collect()
}

#[test]
fn every_section_and_control_carries_a_label() {
    let Opened {
        mut harness,
        folders: _folders,
        ..
    } = opened();
    open_settings(&mut harness);

    for title in [
        "General",
        "Interface",
        "Editor",
        "Keyboard shortcuts",
        "Account",
        "Workspace",
        "Plugins",
        "Sync",
        "About Noura",
    ] {
        choose_section(&mut harness, title);
        let controls = controls(&harness);
        assert!(controls.len() > 4, "{title} shows too little: {controls:?}");
        for (role, label) in controls {
            assert!(
                label.is_some_and(|label| !label.trim().is_empty()),
                "a {role:?} in {title} has no label"
            );
        }
    }
}

#[test]
fn settings_works_from_the_keyboard() {
    let Opened {
        mut harness,
        login,
        folders: _folders,
        ..
    } = opened();

    // The rail's button opens Settings with Enter.
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(section(&harness, "General").is_focused());

    // Tab moves down the sections, and Space shows one.
    harness.key_press(Key::Tab);
    harness.run();
    assert!(section(&harness, "Interface").is_focused());
    harness.key_press(Key::Tab);
    harness.run();
    assert!(section(&harness, "Editor").is_focused());
    harness.key_press(Key::Space);
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "Text size")
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Large")
        .click();
    harness.run();
    assert_eq!(
        harness.state().app().preferences().text_size,
        app_core::TextSize::Large
    );

    section(&harness, "General").focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "Appearance")
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Dark")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Switch, "Open at login")
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let preferences = *harness.state().app().preferences();
    assert_eq!(preferences.appearance, app_core::Appearance::Dark);
    assert!(*login.0.lock().unwrap());
}

#[test]
fn the_editor_section_sets_the_line_width_of_every_open_note() {
    let Opened {
        mut harness,
        folders: _folders,
        ..
    } = opened_with(&[("Plan.md", "Plan\n")]);
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run();
    let width = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Note text")
            .rect()
            .width()
    };
    assert!(width(&harness) > 640.0, "{}", width(&harness));

    open_settings(&mut harness);
    choose_section(&mut harness, "Editor");
    dialog(&harness)
        .get_by_role_and_label(Role::ComboBox, "Line width")
        .click();
    harness.run();
    let choices: Vec<String> = harness
        .get_all_by_role(Role::MenuItem)
        .filter_map(|choice| choice.accesskit_node().label())
        .collect();
    assert_eq!(choices, ["Narrow", "Default", "Full width"]);
    harness
        .get_by_role_and_label(Role::MenuItem, "Narrow")
        .click();
    harness.run();
    assert_eq!(
        harness.state().app().preferences().line_width,
        app_core::LineWidth::Narrow
    );

    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(width(&harness), 640.0);
}

/// The window's theme and the background it paints.
fn drawn(harness: &Ui) -> (Theme, egui::Color32) {
    (
        harness.ctx.theme(),
        harness.ctx.global_style().visuals.panel_fill,
    )
}

#[test]
fn appearance_applies_at_once_and_match_system_follows_the_system() {
    let Opened {
        mut harness,
        folders: _folders,
        ..
    } = opened();
    harness.input_mut().system_theme = Some(Theme::Light);
    harness.run();
    open_settings(&mut harness);

    let pick_appearance = |harness: &mut Ui, label: &str| {
        dialog(harness)
            .get_by_role_and_label(Role::ComboBox, "Appearance")
            .click();
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, label)
            .click();
        harness.run();
    };

    pick_appearance(&mut harness, "Dark");
    assert_eq!(drawn(&harness), (Theme::Dark, Palette::dark().background));

    harness.input_mut().system_theme = Some(Theme::Dark);
    pick_appearance(&mut harness, "Light");
    assert_eq!(drawn(&harness), (Theme::Light, Palette::light().background));

    pick_appearance(&mut harness, "Match system");
    assert_eq!(drawn(&harness), (Theme::Dark, Palette::dark().background));
    for system in [Theme::Light, Theme::Dark, Theme::Light] {
        harness.input_mut().system_theme = Some(system);
        harness.run();
        let palette = match system {
            Theme::Light => Palette::light(),
            Theme::Dark => Palette::dark(),
        };
        assert_eq!(drawn(&harness), (system, palette.background));
    }
}

#[test]
fn zoom_commands_scale_the_window() {
    let Opened {
        mut harness,
        folders: _folders,
        ..
    } = opened();
    let run = |harness: &mut Ui, id: &str| {
        harness.state_mut().run_menu_command(id, Instant::now());
        harness.run();
    };

    run(&mut harness, command_id::ZOOM_IN);
    assert_eq!(harness.ctx.zoom_factor(), 1.1);
    run(&mut harness, command_id::ZOOM_OUT);
    run(&mut harness, command_id::ZOOM_OUT);
    assert_eq!(harness.ctx.zoom_factor(), 0.9);
    run(&mut harness, command_id::ZOOM_RESET);
    assert_eq!(harness.ctx.zoom_factor(), 1.0);
}

#[test]
fn about_links_open_in_the_browser_and_diagnostics_reach_the_clipboard() {
    let Opened {
        mut harness,
        system,
        folders: _folders,
        ..
    } = opened();
    open_settings(&mut harness);
    choose_section(&mut harness, "About Noura");
    harness.get_by_label(app_core::VERSION);
    harness.get_by_label("MIT");

    // One card holds a row for each link, as close as rows of a list.
    let rows: Vec<egui::Rect> = ABOUT_LINKS
        .iter()
        .map(|link| harness.get_by_role_and_label(Role::Link, link.title).rect())
        .collect();
    for pair in rows.windows(2) {
        let gap = pair[1].top() - pair[0].bottom();
        assert!((0.0..=10.0).contains(&gap), "{gap} between two links");
        assert!(pair[0].height() <= 40.0, "{pair:?}");
    }
    for link in &ABOUT_LINKS {
        harness
            .get_by_role_and_label(Role::Link, link.title)
            .click();
        harness.run();
    }
    harness
        .get_by_role_and_label(Role::Button, "Copy diagnostics")
        .click();
    harness.run();

    let calls = system.calls();
    let browsed: Vec<String> = ABOUT_LINKS
        .iter()
        .map(|link| format!("browse {}", link.url))
        .collect();
    assert_eq!(calls[..browsed.len()], browsed[..]);
    assert_eq!(calls.len(), browsed.len() + 1);
    assert!(calls[browsed.len()].starts_with("copy Noura "), "{calls:?}");
    harness.get_by_role(Role::Status);
    harness.get_by_label("Diagnostics copied");
}

/// In the smallest window no section reaches past the sheet, and nothing
/// square lies over its round corner.
#[test]
fn the_sheet_holds_every_section_in_the_smallest_window() {
    use app_core::LanguageChoice;
    for language in [LanguageChoice::En, LanguageChoice::Fr, LanguageChoice::Es] {
        let Opened {
            mut harness,
            folders: _folders,
            ..
        } = opened();
        harness.state_mut().app_mut().set_language(language);
        harness.set_size(egui::vec2(640.0, 420.0));
        let app = harness.state_mut().app_mut();
        app.open_settings();
        let sections: Vec<String> = app
            .settings_sections()
            .into_iter()
            .flat_map(|(_, sections)| sections)
            .map(|section| section.id.clone())
            .collect();
        for section in sections {
            harness.state_mut().app_mut().open_settings_at(&section);
            settle(&mut harness);
            let sheet = harness
                .query_all_by_role(Role::Dialog)
                .find(|dialog| dialog.accesskit_node().label().is_some())
                .expect("Settings is open")
                .rect();
            assert!(sheet.width() <= 592.5, "{section}, {language:?}: {sheet:?}");
            let shapes = &harness.output().shapes;
            // The list's own fill is the first thing in the sheet, over the
            // window behind it and the sheet's shadow.
            let list = shapes
                .iter()
                .rposition(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Rect(shape)
                        if (shape.rect.min - sheet.min).length() < 1.0
                            && (shape.rect.bottom() - sheet.bottom()).abs() < 1.0)
                })
                .expect("the list's fill");
            for clipped in &shapes[list + 1..] {
                let seen = clipped
                    .shape
                    .visual_bounding_rect()
                    .intersect(clipped.clip_rect);
                if !seen.is_positive() {
                    continue;
                }
                let past =
                    seen.right() > sheet.right() + 1.0 || seen.bottom() > sheet.bottom() + 1.0;
                assert!(!past, "{section}, {language:?}: {seen:?} leaves {sheet:?}");
                if matches!(clipped.shape, egui::Shape::Mesh(_)) {
                    let corner = sheet.right_bottom() - egui::vec2(1.0, 1.0);
                    assert!(!seen.contains(corner), "{section}, {language:?}: {seen:?}");
                }
            }
        }
    }
}

#[test]
fn about_opens_the_license_list_the_package_ships() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let list = parent.path().join("THIRD_PARTY_LICENSES.html");
    let system = FakeSystem::new(Platform::MacOs);
    let bundled = list.clone();
    let mut harness = harness_on(
        app_data.path(),
        FakePicker::default(),
        system.clone(),
        move |app| app.set_third_party_licenses(bundled),
    );
    settle(&mut harness);
    open_settings(&mut harness);
    choose_section(&mut harness, "About Noura");

    harness
        .get_by_role_and_label(Role::Link, "Third-party licenses")
        .click();
    harness.run();

    assert_eq!(system.calls(), [format!("open file {}", list.display())]);
}

#[test]
fn location_shows_the_folder_and_no_name_field() {
    let Opened {
        mut harness,
        system,
        folders: _folders,
        ..
    } = opened();
    open_settings(&mut harness);
    choose_section(&mut harness, "Workspace");
    let root = harness.state().app().workspace().unwrap().root().to_owned();
    harness.get_by_label(&root);
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Workspace name")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Rename")
            .is_none()
    );
    assert!(
        harness
            .query_by_label("The folder keeps its name.")
            .is_none()
    );

    harness
        .get_by_role_and_label(Role::Button, "Reveal in Finder")
        .click();
    harness.run();
    assert_eq!(system.calls(), [format!("reveal {root}")]);
}

/// A workspace named Garden opened on `platform`. The harness draws
/// without the system's fonts, which hold macOS's shortcut symbols.
fn opened_on(platform: Platform) -> (Ui, (tempfile::TempDir, tempfile::TempDir)) {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let mut harness = harness_for(app_data.path(), platform, |_| {});
    settle(&mut harness);
    (harness, (app_data, parent))
}

#[test]
fn mod_plus_equals_minus_and_0_zoom_and_mod_comma_opens_settings() {
    for platform in [Platform::MacOs, Platform::Windows] {
        let (mut harness, _folders) = opened_on(platform);
        for (key, zoom) in [
            (Key::Plus, 1.1),
            (Key::Equals, 1.25),
            (Key::Minus, 1.1),
            (Key::Num0, 1.0),
        ] {
            harness.key_press_modifiers(Modifiers::COMMAND, key);
            harness.run();
            assert_eq!(harness.ctx.zoom_factor(), zoom, "{platform:?} {key:?}");
            assert_eq!(
                harness.state().app().preferences().zoom_factor(),
                zoom,
                "{platform:?} {key:?}"
            );
        }

        assert!(
            harness
                .query_by_role_and_label(Role::Dialog, "Settings")
                .is_none()
        );
        harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
        harness.run();
        assert!(section(&harness, "General").is_focused(), "{platform:?}");
        harness.key_press(Key::Escape);
        harness.run();
        assert!(
            harness
                .query_by_role_and_label(Role::Dialog, "Settings")
                .is_none(),
            "{platform:?}"
        );
    }
}

#[test]
fn about_from_the_menu_opens_settings_on_its_about_section() {
    let (mut harness, _folders) = opened_on(Platform::Windows);
    let menus = harness.state().menu_bar();
    let help = menus.iter().find(|menu| menu.title == "Help").unwrap();
    assert!(help.items.iter().any(|item| matches!(
        item,
        app_core::MenuItem::Command { id, label, .. }
            if id == command_id::ABOUT && label == "About Noura"
    )));

    assert!(
        harness
            .state_mut()
            .run_menu_command(command_id::ABOUT, Instant::now())
    );
    harness.run();
    assert_eq!(
        section(&harness, "About Noura")
            .accesskit_node()
            .aria_current(),
        Some(AriaCurrent::Page)
    );
    harness.get_by_label(VERSION);
}

#[test]
fn settings_lists_every_shortcut_by_area() {
    let (mut harness, _folders) = opened_on(Platform::Windows);
    harness
        .state_mut()
        .run_menu_command(command_id::KEYBOARD_SHORTCUTS, Instant::now());
    harness.run();
    assert_eq!(
        section(&harness, "Keyboard shortcuts")
            .accesskit_node()
            .aria_current(),
        Some(AriaCurrent::Page)
    );

    let anywhere = dialog(&harness).get_by_role_and_label(Role::List, "Anywhere");
    for (label, keys) in [
        ("Zoom in", "Ctrl++ or Ctrl+="),
        ("Zoom out", "Ctrl+-"),
        ("Actual size", "Ctrl+0"),
        ("Settings…", "Ctrl+,"),
    ] {
        let entry = anywhere.get_by_role_and_label(Role::ListItem, label);
        assert_eq!(
            entry.accesskit_node().description().as_deref(),
            Some(keys),
            "{label}"
        );
    }
    dialog(&harness).get_by_role_and_label(Role::List, "File tree");
    dialog(&harness).get_by_role_and_label(Role::List, "Writing");
}

/// A spell checker that notes each text it's asked about and flags
/// nothing.
#[derive(Default)]
struct RecordingSpellChecker(Mutex<Vec<String>>);

impl SpellChecker for RecordingSpellChecker {
    fn misspelled(&self, text: &str) -> Vec<std::ops::Range<usize>> {
        self.0.lock().unwrap().push(text.to_owned());
        Vec::new()
    }
}

impl RecordingSpellChecker {
    fn asked_about(&self, word: &str) -> bool {
        self.0
            .lock()
            .unwrap()
            .iter()
            .any(|text| text.contains(word))
    }
}

#[test]
fn turning_spell_check_off_stops_checking_the_open_note() {
    let Opened {
        mut harness,
        folders: _folders,
        ..
    } = opened_with(&[("Plan.md", "I recieve it.\n")]);
    let checker = Arc::new(RecordingSpellChecker::default());
    harness
        .state_mut()
        .set_spell_checker(Some(checker.clone() as Arc<dyn SpellChecker>));
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run();
    // The checker runs on a thread of its own.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !checker.asked_about("recieve") && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        checker.asked_about("recieve"),
        "the note's prose is checked"
    );

    open_settings(&mut harness);
    choose_section(&mut harness, "Editor");
    let check = dialog(&harness).get_by_role_and_label(Role::Switch, "Check spelling");
    assert_eq!(check.accesskit_node().toggled(), Some(Toggled::True));
    check.click();
    harness.run();
    assert!(!harness.state().app().preferences().spell_check);
    harness.key_press(Key::Escape);
    harness.run();

    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Note text");
    note.focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Note text")
        .type_text(" Zebras");
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Note text")
            .value()
            .is_some_and(|text| text.contains("Zebras")),
        "the typing reached the note"
    );
    // Had the editor kept its checker, the paragraph it drew would wait on
    // the checker's thread now.
    assert!(
        harness
            .state()
            .wait_for_spelling(std::time::Duration::from_secs(10))
    );
    assert!(!checker.asked_about("Zebras"), "new prose isn't checked");
}

#[test]
fn without_a_system_spell_checker_settings_offers_no_spell_check() {
    let Opened {
        mut harness,
        folders: _folders,
        ..
    } = opened();

    open_settings(&mut harness);
    choose_section(&mut harness, "Editor");

    assert!(
        dialog(&harness)
            .query_by_role_and_label(Role::Switch, "Check spelling")
            .is_none()
    );
}

/// The Orbs page in Settings no longer holds "Ask before the AI
/// changes your workspace": the Access menu in Chat's message box holds
/// it instead.
#[test]
fn ai_has_no_ask_switch() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    if support::plugins::install_shipped(
        app_data.path(),
        parent.path(),
        &[support::plugins::ORBS],
        true,
    )
    .is_none()
    {
        return;
    }
    let mut harness = support::harness_with(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(Platform::current()),
    );
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .open_settings_at("ai-providers");
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Switch, "Ask before the AI changes your workspace")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Switch, "Ask before changes")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(egui::accesskit::Role::Group, "Skills")
            .is_some()
    );
}

/// An account on the paid plan, so Keep Orbs running shows its switch.
struct PaidAccount;

impl app_core::account::AccountBackend for PaidAccount {
    fn screen(&self) -> app_core::account::AccountScreen {
        app_core::account::AccountScreen {
            phase: app_core::account::AccountPhase::SignedIn(Box::new(
                app_core::account::SignedInView {
                    plan: Some(app_core::account::PlanView {
                        plan: "plus_year".into(),
                        used: 0,
                        storage: None,
                        past_due: false,
                        paid: true,
                        over_plan: Vec::new(),
                    }),
                    ..Default::default()
                },
            )),
            ..Default::default()
        }
    }

    fn act(&self, _action: app_core::account::AccountAction) {}

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

fn open_ai_plugin_page(harness: &mut Ui) {
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
    let sections: Vec<String> = dialog(harness)
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .query_all(egui_kittest::kittest::By::new().role(Role::Button))
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert!(!sections.contains(&"Orbs".to_owned()), "{sections:?}");
    harness
        .state_mut()
        .app_mut()
        .open_settings_at(app_core::settings_section::AI);
    harness.run();
    settle(harness);
}

fn group_labels(harness: &Ui, group: &str) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Group, group)
        .query_all(egui_kittest::kittest::By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .collect()
}

/// Once servers run Orbs, Keep Orbs running and Runners sit at the top of
/// the Orbs page, with the Suggestions switch above Stop all Orbs; without the plan,
/// See plans opens Settings > Account.
#[test]
fn orbs_keep_running() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    create_workspace(app_data.path(), &root);
    if support::plugins::install_shipped(
        app_data.path(),
        parent.path(),
        &[support::plugins::ORBS],
        true,
    )
    .is_none()
    {
        return;
    }
    let system = FakeSystem::new(Platform::MacOs);
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |app| {
        app.set_account_backend(Arc::new(PaidAccount));
    });
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .set_orbs_runners(vec!["Home server".into()]);
    settle(&mut harness);
    open_ai_plugin_page(&mut harness);
    // No server runs Orbs yet, so the page doesn't offer it.
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Stop all Orbs")
            .is_some()
    });
    for (role, label) in [
        (Role::Group, "Keep running"),
        (Role::Button, "See plans"),
        (Role::Button, "Add runner"),
    ] {
        assert!(
            harness.query_by_role_and_label(role, label).is_none(),
            "{label} shows"
        );
    }
    harness.state_mut().app_mut().set_runs_orbs_on_servers(true);
    settle(&mut harness);
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Group, "Keep running")
            .is_some()
    });
    let labels = group_labels(&harness, "Keep running");
    for label in [
        "Keep running",
        "Keep Orbs running",
        "Runs on Noura's servers when your computers are off.",
        "Runners",
        "Home server",
    ] {
        assert!(
            labels.iter().any(|shown| shown == label),
            "missing {label}: {labels:?}"
        );
    }
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "See plans")
            .is_none()
    );
    let keep = harness.get_by_role_and_label(Role::Switch, "Keep Orbs running");
    assert_eq!(keep.accesskit_node().toggled(), Some(Toggled::False));
    keep.click_accesskit();
    settle(&mut harness);
    assert!(harness.state().app().orbs_keep_running_on());
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Switch, "Keep Orbs running")
            .accesskit_node()
            .toggled(),
        Some(Toggled::True)
    );

    // Add runner starts the pairing flow: paste the link, check the code
    // matches, then Approve or Cancel.
    harness
        .get_by_role_and_label(Role::Button, "Add runner")
        .click_accesskit();
    settle(&mut harness);
    {
        let add_runner = harness.get_by_role_and_label(Role::Dialog, "Add runner");
        let input =
            add_runner.get_by_role_and_label(Role::TextInput, "Paste the runner\u{2019}s link");
        let approve = add_runner.get_by_role_and_label(Role::Button, "Approve");
        assert!(approve.accesskit_node().is_disabled());
        input.focus();
    }
    settle(&mut harness);
    {
        let add_runner = harness.get_by_role_and_label(Role::Dialog, "Add runner");
        add_runner
            .get_by_role_and_label(Role::TextInput, "Paste the runner\u{2019}s link")
            .type_text("https://runner.example/pair/abc");
    }
    settle(&mut harness);
    let add_runner = harness.get_by_role_and_label(Role::Dialog, "Add runner");
    assert!(
        add_runner
            .query_all(egui_kittest::kittest::By::new().role(Role::Label))
            .filter_map(|label| label.accesskit_node().value())
            .any(|value| value == "Check the code matches"),
        "the pairing flow checks the code"
    );
    assert!(
        !add_runner
            .get_by_role_and_label(Role::Button, "Approve")
            .accesskit_node()
            .is_disabled()
    );
    add_runner
        .get_by_role_and_label(Role::Button, "Cancel")
        .click_accesskit();
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Add runner")
            .is_none()
    );

    // Suggestions sits above Stop all Orbs in the card below Skills.
    let suggestions = harness.get_by_role_and_label(Role::Switch, "Suggestions");
    let stop = harness.get_by_role_and_label(Role::Button, "Stop all Orbs");
    assert!(suggestions.rect().min.y < stop.rect().min.y);
    assert_eq!(suggestions.accesskit_node().toggled(), Some(Toggled::True));
    suggestions.click_accesskit();
    settle(&mut harness);
    assert!(!harness.state().app().ai_suggestions_on());
    drop(harness);

    // Without the paid plan, Keep Orbs running is See plans, which opens
    // Settings > Account.
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    create_workspace(app_data.path(), &root);
    if support::plugins::install_shipped(
        app_data.path(),
        parent.path(),
        &[support::plugins::ORBS],
        true,
    )
    .is_none()
    {
        return;
    }
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(Platform::MacOs),
    );
    settle(&mut harness);
    harness.state_mut().app_mut().set_runs_orbs_on_servers(true);
    open_ai_plugin_page(&mut harness);
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "See plans")
            .is_some()
    });
    assert!(
        harness
            .query_by_role_and_label(Role::Switch, "Keep Orbs running")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "See plans")
        .click_accesskit();
    settle(&mut harness);
    let account = dialog(&harness)
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, "Account");
    assert_eq!(
        account.accesskit_node().aria_current(),
        Some(AriaCurrent::Page)
    );
}

#[test]
fn editor_font_and_interface_settings_update_tree_and_new_note_location() {
    let Opened {
        mut harness,
        folders,
        ..
    } = opened_with(&[("Welcome.md", "Hello")]);
    std::fs::create_dir_all(folders.1.path().join("Garden/Inbox")).unwrap();
    harness.state_mut().app_mut().rescan();
    settle(&mut harness);
    wait_until(&mut harness, |harness| {
        harness
            .state()
            .app()
            .workspace_folders()
            .iter()
            .any(|f| f == "Inbox")
    });

    // Editor font switches between Sans, Serif, and Monospace.
    open_settings(&mut harness);
    choose_section(&mut harness, "Editor");
    dialog(&harness)
        .get_by_role_and_label(Role::ComboBox, "Font")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "Serif")
        .click();
    settle(&mut harness);
    assert_eq!(
        harness.state().app().preferences().editor_font,
        app_core::EditorFont::Serif
    );
    dialog(&harness)
        .get_by_role_and_label(Role::ComboBox, "Font")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "Monospace")
        .click();
    settle(&mut harness);
    assert_eq!(
        harness.state().app().preferences().editor_font,
        app_core::EditorFont::Mono
    );

    // Interface > File extensions toggles .md in the sidebar tree.
    choose_section(&mut harness, "Interface");
    dialog(&harness)
        .get_by_role_and_label(Role::Switch, "File extensions")
        .click();
    settle(&mut harness);
    assert!(harness.state().app().preferences().show_file_extensions);

    // Last remaining New menu action switch is disabled.
    let note_switch = dialog(&harness).get_by_role_and_label(Role::Switch, "Note");
    assert!(note_switch.accesskit_node().is_disabled());

    // Workspace > New notes sets Save in folder.
    choose_section(&mut harness, "Workspace");
    dialog(&harness)
        .get_by_role_and_label(Role::ComboBox, "Save in")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "Inbox")
        .click();
    settle(&mut harness);
    assert_eq!(
        harness.state().app().new_note_location(),
        &app_core::NewNoteLocation::Folder("Inbox".into())
    );

    harness.key_press(Key::Escape);
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Tree, "Files")
        .get_by_role_and_label(Role::TreeItem, "Welcome.md");

    harness.state_mut().app_mut().new_note(None);
    settle(&mut harness);
    let path = harness
        .state()
        .app()
        .active_tab()
        .and_then(|tab| tab.file().map(|file| file.relative_path.clone()));
    assert!(
        path.as_deref().is_some_and(|p| p.starts_with("Inbox/")),
        "expected new note in Inbox/, got {path:?}"
    );
}

#[test]
fn interface_settings_hides_rail_pages_and_filters_new_menu() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    create_workspace(app_data.path(), &root);
    if support::plugins::install_shipped(
        app_data.path(),
        parent.path(),
        &[support::plugins::TASKS],
        true,
    )
    .is_none()
    {
        return;
    }
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(Platform::MacOs),
    );
    settle(&mut harness);
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Link, "Tasks")
            .is_some()
    });

    open_settings(&mut harness);
    choose_section(&mut harness, "Interface");
    dialog(&harness)
        .get_by_role_and_label(Role::Group, "Sidebar rail")
        .get_by_role_and_label(Role::Switch, "Tasks")
        .click();
    settle(&mut harness);
    dialog(&harness)
        .get_by_role_and_label(Role::Group, "New menu")
        .get_by_role_and_label(Role::Switch, "Task")
        .click();
    settle(&mut harness);
    harness.key_press(Key::Escape);
    settle(&mut harness);

    assert!(
        harness
            .get_by_role_and_label(Role::Navigation, "Pages")
            .query_by_role_and_label(Role::Link, "Tasks")
            .is_none()
    );
    assert!(
        harness
            .state()
            .app()
            .all_pages()
            .iter()
            .any(|page| page.title == "Tasks")
    );
    let actions: Vec<String> = harness
        .state()
        .app()
        .create_actions()
        .into_iter()
        .map(|action| action.label)
        .collect();
    assert_eq!(actions, ["Note"]);
}

/// Each menu that picks one choice looks and reads as one: an arrow after
/// the choice, and a list that opens.
#[test]
fn the_menus_for_the_language_and_new_notes_show_that_they_open() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let mut harness = harness_for(app_data.path(), Platform::MacOs, |_| {});
    settle(&mut harness);
    for (section, menu) in [
        (app_core::settings_section::GENERAL, "Language"),
        (app_core::settings_section::INTERFACE, "Language"),
        (app_core::settings_section::WORKSPACE, "Save in"),
    ] {
        harness.state_mut().app_mut().open_settings_at(section);
        settle(&mut harness);
        let Some(found) = harness.query_by_role_and_label(Role::ComboBox, menu) else {
            assert_ne!(menu, "Save in");
            continue;
        };
        assert_eq!(
            found.accesskit_node().has_popup(),
            Some(egui::accesskit::HasPopup::Listbox),
            "{menu}"
        );
    }
}
