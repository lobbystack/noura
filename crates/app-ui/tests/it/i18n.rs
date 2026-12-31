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
    assert!(
        harness
            .query_all_by_label("Lancer à l'ouverture de session")
            .next()
            .is_some()
    );
    assert!(harness.query_all_by_label("Version").next().is_some());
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
            .query_all_by_label("Abrir al iniciar sesión")
            .next()
            .is_some()
    );
    assert!(harness.query_all_by_label("Versión").next().is_some());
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

#[test]
fn visible_notice_updates_language_when_switching_in_settings() {
    let app_data = tempfile::tempdir().unwrap();
    let workspace = tempfile::tempdir().unwrap();
    let folder = workspace.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("Plan.md"), "hello").unwrap();
    let system = FakeSystem::new(Platform::MacOs);
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |_| {});
    settle(&mut harness);

    // Trigger a visible notice by trying to duplicate a non-existent folder/missing item.
    harness.state_mut().app_mut().duplicate("Missing.md");
    harness.run();
    let en_notice = harness.state().app().notice().cloned().expect("a notice");
    assert!(
        en_notice.title.contains("Couldn't duplicate"),
        "{en_notice:?}"
    );

    // Switch to French and verify the visible notice re-translates immediately.
    harness
        .state_mut()
        .app_mut()
        .set_language(LanguageChoice::Fr);
    harness.run();
    let fr_notice = harness.state().app().notice().cloned().expect("a notice");
    assert!(
        fr_notice.title.contains("Impossible de dupliquer"),
        "{fr_notice:?}"
    );
    assert!(
        harness
            .query_all_by_label(&fr_notice.title)
            .next()
            .is_some(),
        "visible toast should render in French: {fr_notice:?}"
    );

    // Switch to Spanish and verify it updates again cleanly.
    harness
        .state_mut()
        .app_mut()
        .set_language(LanguageChoice::Es);
    harness.run();
    let es_notice = harness.state().app().notice().cloned().expect("a notice");
    assert!(
        es_notice.title.contains("No se pudo duplicar"),
        "{es_notice:?}"
    );
    assert!(
        harness
            .query_all_by_label(&es_notice.title)
            .next()
            .is_some(),
        "visible toast should render in Spanish: {es_notice:?}"
    );

    // Switch back to English cleanly.
    harness
        .state_mut()
        .app_mut()
        .set_language(LanguageChoice::En);
    harness.run();
    let back_en = harness.state().app().notice().cloned().expect("a notice");
    assert!(back_en.title.contains("Couldn't duplicate"), "{back_en:?}");
}

#[test]
fn spanish_settings_show_pequeno_and_unclipped_system_language_label() {
    let app_data = tempfile::tempdir().unwrap();
    let workspace = tempfile::tempdir().unwrap();
    let folder = workspace.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    let system = FakeSystem::new(Platform::MacOs);
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |_| {});
    settle(&mut harness);

    harness
        .state_mut()
        .app_mut()
        .set_language(LanguageChoice::Es);
    harness.state_mut().app_mut().run_command(
        command_id::SETTINGS,
        app_core::CommandSource::Menu,
        std::time::Instant::now(),
    );
    harness.run();

    // Open Appearance dropdown and verify the System option reads "Según el sistema".
    harness
        .get_by_role_and_label(Role::ComboBox, "Apariencia")
        .click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Según el sistema")
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label("Predeterminado del sistema")
            .next()
            .is_none()
    );
    harness.key_press(egui::Key::Escape);
    harness.run();

    // Open Editor section and verify Small reads "Pequeño", not "Pequeña".
    harness
        .state_mut()
        .app_mut()
        .select_settings_section(app_core::settings_section::EDITOR);
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "Tamaño del texto")
        .click();
    harness.run();
    assert!(harness.query_by_label("Pequeño").is_some());
    assert!(harness.query_by_label("Pequeña").is_none());
}

#[test]
fn account_signing_in_prompt_matches_web_device_flow_in_each_language() {
    use app_core::account::{AccountAction, AccountBackend, AccountPhase, AccountScreen};
    use std::sync::{Arc, Mutex};

    struct SigningInAccount;
    impl AccountBackend for SigningInAccount {
        fn screen(&self) -> AccountScreen {
            AccountScreen {
                phase: AccountPhase::SigningIn {
                    user_code: "ABCD-EFGH".into(),
                    verification_uri: "https://sync.noura.app/device".into(),
                },
                ..AccountScreen::default()
            }
        }
        fn act(&self, _action: AccountAction) {}
        fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
    }

    let app_data = tempfile::tempdir().unwrap();
    let app = app_core::App::launch(app_data.path());
    app.set_account_backend(Arc::new(SigningInAccount));
    let mut harness = support::settings_window(
        app,
        Some(app_core::settings_section::SYNC_ACCOUNT),
        FakePicker::default(),
    );
    let _ = Mutex::new(());

    for (choice, expected) in [
        (
            LanguageChoice::En,
            "Sign in in your browser and enter this code:",
        ),
        (
            LanguageChoice::Fr,
            "Connectez-vous dans votre navigateur et saisissez ce code :",
        ),
        (
            LanguageChoice::Es,
            "Inicia sesión en tu navegador e ingresa este código:",
        ),
    ] {
        harness.state_mut().app_mut().set_language(choice);
        harness.run();
        assert!(
            harness.query_by_label(expected).is_some(),
            "missing {expected:?} for {choice:?}"
        );
    }
}

#[test]
fn members_screen_never_translates_user_named_folders_or_members() {
    use app_core::members::{
        FolderCandidate, FolderEntry, FolderGrant, Id, MemberEntry, MembersAction, MembersBackend,
        MembersScreen, Role as MemberRole,
    };
    use std::sync::Arc;

    struct CustomNamesMembers;
    impl MembersBackend for CustomNamesMembers {
        fn screen(&self) -> MembersScreen {
            let domain = Id([0x44; 16]);
            let account = Id([0x55; 16]);
            MembersScreen {
                you: Some(MemberRole::Owner),
                members: vec![MemberEntry {
                    account,
                    label: "Editor (55555555), editor, 2 devices".into(),
                    role: MemberRole::Editor,
                    you: false,
                    roles: Vec::new(),
                    removable: false,
                    transferable: false,
                }],
                folders: vec![FolderEntry {
                    domain,
                    label: "Editor".into(),
                    grants: vec![FolderGrant {
                        account,
                        label: "Editor, can read".into(),
                        removable: false,
                        may_hand_off: false,
                    }],
                    candidates: vec![FolderCandidate {
                        account,
                        label: "General".into(),
                        returning: None,
                    }],
                    deletable: false,
                }],
                ..MembersScreen::default()
            }
        }
        fn act(&self, _action: MembersAction) {}
        fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
    }

    let app_data = tempfile::tempdir().unwrap();
    let app = app_core::App::launch(app_data.path());
    app.set_members_backend(Arc::new(CustomNamesMembers));
    let mut harness = support::settings_window(
        app,
        Some(app_core::settings_section::SYNC),
        FakePicker::default(),
    );

    harness
        .state_mut()
        .app_mut()
        .set_language(LanguageChoice::Fr);
    harness.run();
    // User folder "Editor" must stay "Editor" (NOT "Éditeur").
    let folder_group = harness.get_by_role_and_label(Role::Group, "Editor");
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Éditeur")
            .is_none()
    );
    // User member "Editor (55555555)" keeps "Editor" while role/devices translate.
    assert!(
        harness
            .query_all_by_label("Editor (55555555), éditeur, 2 appareils")
            .next()
            .is_some()
    );
    // Grant row splits grantee name and localized access level, keeping "Editor" verbatim.
    assert!(folder_group.query_all_by_label("Lecture").next().is_some());
    assert!(folder_group.query_all_by_label("Éditeur").next().is_none());
    // Candidate named "General" in the Add member menu stays "General" (NOT "Général").
    folder_group.get_by_label("Ajouter un membre").click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "General")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Général")
            .is_none()
    );
    harness.key_press(egui::Key::Escape);
    harness.run();

    // Switch to Spanish and verify the same user names stay untranslated.
    harness
        .state_mut()
        .app_mut()
        .set_language(LanguageChoice::Es);
    harness.run();
    let es_group = harness.get_by_role_and_label(Role::Group, "Editor");
    assert!(
        harness
            .query_all_by_label("Editor (55555555), editor, 2 dispositivos")
            .next()
            .is_some()
    );
    assert!(es_group.query_all_by_label("Puede leer").next().is_some());
    es_group.get_by_label("Agregar miembro").click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "General")
            .is_some()
    );
}

#[test]
fn french_plugins_settings_elides_de_before_orbs() {
    let app_data = tempfile::tempdir().unwrap();
    let app = app_core::App::launch(app_data.path());
    let pins = app_core::DOWNLOADED_PLUGINS
        .iter()
        .map(|(id, _)| app_core::PinnedArchive::of(id, id.as_bytes()))
        .collect();
    let downloads = app_core::PluginDownloads::new("1.0.0", pins, None).unwrap();
    let mut harness = support::settings_window(
        app,
        Some(app_core::settings_section::PLUGINS),
        FakePicker::default(),
    );
    harness
        .state_mut()
        .app_mut()
        .set_plugin_downloads(downloads);
    harness
        .state_mut()
        .app_mut()
        .set_language(LanguageChoice::Fr);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Réglages d'Orbs")
            .is_some(),
        "Orbs settings row should use French elision"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Réglages de Orbs")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Réglages de Projets")
            .is_some()
    );
}
