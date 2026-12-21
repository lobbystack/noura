//! Live English, French, and Spanish switching through Settings > General.

use crate::support;
use app_core::{LanguageChoice, Platform, command_id};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use support::{FakePicker, FakeSystem, create_workspace, harness_on, settle};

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
