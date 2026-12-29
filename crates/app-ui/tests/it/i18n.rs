//! Live English, French, and Spanish switching through Settings > General.

use crate::support;
use std::collections::BTreeMap;

use app_core::{ButtonIcon, LanguageChoice, Platform, PluginView, ViewKind, ViewNode, command_id};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use support::{
    FakePicker, FakeSystem, create_workspace, harness_on,
    kit::Ui,
    scenes::{self, Scene, open_rail_page},
    settle,
};

#[test]
fn language_picker_updates_settings_rail_and_menus_live() {
    let app_data = tempfile::tempdir().unwrap();
    let workspace = tempfile::tempdir().unwrap();
    let folder = workspace.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("Plan.md"), "hello").unwrap();
    let system = FakeSystem::new(Platform::MacOs);
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |_| {});
    settle(&mut harness);

    harness.state_mut().app_mut().run_command(
        command_id::SETTINGS,
        app_core::CommandSource::Menu,
        std::time::Instant::now(),
    );
    harness.run();

    // Starts in English (NoSystem::locale() == Some("en-US")).
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Settings")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Language")
            .is_some()
    );
    assert!(harness.query_all_by_label("Appearance").next().is_some());

    // Switch to French via the Language ComboBox in Settings > General.
    harness
        .get_by_role_and_label(Role::ComboBox, "Language")
        .click();
    harness.run();
    harness.get_by_label("Français").click();
    harness.run();

    assert_eq!(harness.state().app().language_choice(), LanguageChoice::Fr);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Réglages")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Réglages")
            .is_some()
    );
    assert!(harness.query_all_by_label("Général").next().is_some());
    assert!(harness.query_all_by_label("Apparence").next().is_some());
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Langue")
            .is_some()
    );
    assert!(harness.query_all_by_label("Comportement").next().is_some());
    assert!(harness.query_all_by_label("Mises à jour").next().is_some());
    assert!(harness.query_all_by_label("Fichiers").next().is_some());
    let fr_menus: Vec<String> = harness
        .state()
        .menu_bar()
        .into_iter()
        .map(|menu| menu.title)
        .collect();
    assert!(fr_menus.iter().any(|t| t == "Fichier"), "{fr_menus:?}");
    assert!(fr_menus.iter().any(|t| t == "Affichage"), "{fr_menus:?}");

    // Switch to Spanish via the localized ComboBox.
    harness
        .get_by_role_and_label(Role::ComboBox, "Langue")
        .click();
    harness.run();
    harness.get_by_label("Español").click();
    harness.run();

    assert_eq!(harness.state().app().language_choice(), LanguageChoice::Es);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Ajustes")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Ajustes")
            .is_some()
    );
    assert!(harness.query_all_by_label("Apariencia").next().is_some());
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Idioma")
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label("Comportamiento")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label("Actualizaciones")
            .next()
            .is_some()
    );
    assert!(harness.query_all_by_label("Archivos").next().is_some());
    let es_menus: Vec<String> = harness
        .state()
        .menu_bar()
        .into_iter()
        .map(|menu| menu.title)
        .collect();
    assert!(es_menus.iter().any(|t| t == "Archivo"), "{es_menus:?}");
    assert!(es_menus.iter().any(|t| t == "Ver"), "{es_menus:?}");

    // Switch back to English cleanly.
    harness
        .get_by_role_and_label(Role::ComboBox, "Idioma")
        .click();
    harness.run();
    harness.get_by_label("English").click();
    harness.run();

    assert_eq!(harness.state().app().language_choice(), LanguageChoice::En);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Settings")
            .is_some()
    );
    assert!(harness.query_all_by_label("Appearance").next().is_some());
}

/// A button's icon and label.
type Button = (Option<ButtonIcon>, String);

/// The buttons under `node`, by where they show and their ID.
fn buttons(place: &str, node: &ViewNode, found: &mut BTreeMap<String, Button>) {
    if let ViewKind::Button { label } = &node.kind {
        found.insert(format!("{place}: {}", node.id), (node.icon, label.clone()));
    }
    for child in &node.children {
        buttons(place, child, found);
    }
}

/// Every button the plugins draw now, in `language`: on their pages, in
/// the sidebar, in Settings, in the Inbox and beside the open note.
fn all_buttons(harness: &mut Ui, language: LanguageChoice) -> BTreeMap<String, Button> {
    harness.state_mut().app_mut().set_language(language);
    settle(harness);
    let app = harness.state().app();
    let frame = app.plugin_frame();
    let mut views: Vec<(String, PluginView)> = Vec::new();
    let mut add = |place: String, view: Option<&PluginView>| {
        views.extend(view.map(|view| (place, view.clone())));
    };
    for (page, _) in frame.pages() {
        add(format!("page {page}"), frame.page(page));
        add(format!("sidebar {page}"), frame.sidebar(page));
    }
    for plugin in PLUGINS {
        let section = format!("plugin-settings:{plugin}");
        add(format!("settings {plugin}"), frame.settings(&section));
    }
    for (plugin, section) in [("tasks", "due-today"), ("calendar", "next-7-days")] {
        add(
            format!("inbox {section}"),
            frame.inbox_section(plugin, section),
        );
    }
    let panel = app
        .active_tab()
        .and_then(|tab| app.plugin_panel(tab.id()))
        .map(Ok);
    add("panel".to_owned(), panel.as_ref());
    let mut found = BTreeMap::new();
    for (place, view) in views {
        buttons(&place, view.expect("the view draws").root(), &mut found);
    }
    found
}

/// The built-in plugins.
const PLUGINS: [&str; 8] = [
    "calendar",
    "chat",
    "dictation",
    "graph",
    "orbs",
    "projects",
    "tasks",
    "transcription",
];

/// The words an English label starts with when its button has an icon.
const ICON_WORDS: [&str; 6] = ["New ", "Add ", "Previous ", "Next ", "More", "Repeat"];

#[test]
fn plugin_buttons_have_the_same_icons_in_each_language() {
    let Some(Scene { mut harness, .. }) = scenes::build("website-note") else {
        return;
    };
    let mut seen = BTreeMap::new();
    let mut check = |harness: &mut Ui| {
        let english = all_buttons(harness, LanguageChoice::En);
        for (button, (icon, label)) in &english {
            assert!(
                icon.is_some() || !ICON_WORDS.iter().any(|word| label.starts_with(word)),
                "{button}, {label:?}, leaves its icon to its label"
            );
        }
        for language in [LanguageChoice::Fr, LanguageChoice::Es] {
            let translated = all_buttons(harness, language);
            let icons =
                |buttons: &BTreeMap<String, Button>| -> BTreeMap<String, Option<ButtonIcon>> {
                    buttons
                        .iter()
                        .map(|(button, (icon, _))| (button.clone(), *icon))
                        .collect()
                };
            assert_eq!(icons(&translated), icons(&english), "in {language:?}");
        }
        harness
            .state_mut()
            .app_mut()
            .set_language(LanguageChoice::En);
        settle(harness);
        seen.extend(english);
    };
    check(&mut harness);
    // A page draws its details once something in it is chosen.
    open_rail_page(&mut harness, "Tasks", Role::ListBox, "Views");
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Prototype the product grid")
        .click();
    settle(&mut harness);
    check(&mut harness);
    open_rail_page(&mut harness, "Projects", Role::Heading, "Spring launch");
    check(&mut harness);
    for (button, icon) in [
        (
            "page plugin:calendar:calendar: new-event",
            ButtonIcon::Create,
        ),
        (
            "page plugin:calendar:calendar: previous",
            ButtonIcon::Previous,
        ),
        ("page plugin:calendar:calendar: next", ButtonIcon::Next),
        (
            "sidebar plugin:calendar:calendar: new-calendar",
            ButtonIcon::Create,
        ),
        ("sidebar plugin:chat:chat: new-chat", ButtonIcon::Create),
        ("sidebar plugin:orbs:orbs: new-orb", ButtonIcon::Create),
        (
            "page plugin:projects:projects: add-task",
            ButtonIcon::Create,
        ),
        (
            "page plugin:projects:projects: project-actions",
            ButtonIcon::More,
        ),
        ("page plugin:tasks:tasks: new-task", ButtonIcon::Create),
        ("sidebar plugin:tasks:tasks: new-list", ButtonIcon::Create),
    ] {
        let found = seen.get(button).map(|(icon, _)| *icon);
        assert_eq!(found, Some(Some(icon)), "{button} among {:#?}", seen.keys());
    }
    let more = seen
        .values()
        .filter(|(icon, _)| *icon == Some(ButtonIcon::More))
        .count();
    assert!(more >= 1, "a task's details hold More: {seen:#?}");
}
