//! Seam 1: Settings, its section list and the actions its sections run.

use crate::support;
use std::{
    io,
    sync::{Arc, Mutex, atomic::Ordering},
};

use app_core::{
    ABOUT_LINKS, App, LICENSE, LoginItem, NoticeKind, OpenAtLogin, SettingsGroup,
    THIRD_PARTY_LICENSES, VERSION, about_link_title_in, i18n::Lang, settings_section,
};
use support::{Call, FakeSystem, Fixture};

/// A login item that keeps its state in memory, records each change it's
/// asked for, and refuses changes when told to.
#[derive(Default)]
struct FakeLoginItem {
    enabled: Mutex<bool>,
    refusal: Mutex<Option<io::ErrorKind>>,
    changes: Mutex<Vec<bool>>,
}

impl FakeLoginItem {
    fn new(enabled: bool) -> Arc<Self> {
        let item = Self::default();
        *item.enabled.lock().unwrap() = enabled;
        Arc::new(item)
    }

    fn refuse(&self, kind: io::ErrorKind) {
        *self.refusal.lock().unwrap() = Some(kind);
    }

    fn enabled(&self) -> bool {
        *self.enabled.lock().unwrap()
    }

    /// Change the state as another app or the system's settings would.
    fn set_outside(&self, enabled: bool) {
        *self.enabled.lock().unwrap() = enabled;
    }

    fn changes(&self) -> Vec<bool> {
        self.changes.lock().unwrap().clone()
    }
}

impl LoginItem for FakeLoginItem {
    fn is_enabled(&self) -> io::Result<bool> {
        Ok(self.enabled())
    }

    fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        self.changes.lock().unwrap().push(enabled);
        if let Some(kind) = *self.refusal.lock().unwrap() {
            return Err(io::Error::new(kind, "the fake system refused"));
        }
        self.set_outside(enabled);
        Ok(())
    }
}

/// The section list as each group's title and its sections' titles.
fn sections(app: &App) -> Vec<(String, Vec<String>)> {
    app.settings_sections()
        .into_iter()
        .map(|(group, sections)| {
            (
                group.title().to_owned(),
                sections
                    .into_iter()
                    .map(|section| section.title.clone())
                    .collect(),
            )
        })
        .collect()
}

fn shown_section(app: &App) -> Option<String> {
    app.settings().map(|settings| settings.section.clone())
}

fn open_at_login(app: &App) -> OpenAtLogin {
    app.settings().unwrap().open_at_login.clone()
}

#[test]
fn settings_lists_its_sections_under_this_computer_workspace_and_app() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    assert_eq!(app.settings(), None);

    app.open_settings();

    assert_eq!(
        sections(&app),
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
    assert_eq!(
        shown_section(&app).as_deref(),
        Some(settings_section::GENERAL)
    );

    app.close_settings();
    assert_eq!(app.settings(), None);
}

#[test]
fn later_areas_add_their_sections_to_a_group_and_settings_shows_them() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    app.register_settings_section("plugins", "Plugins", SettingsGroup::Workspace);
    app.register_settings_section("mcp", "Other AI apps", SettingsGroup::Workspace);

    app.open_settings_at("plugins");

    assert_eq!(
        sections(&app)[1],
        (
            "Workspace".to_owned(),
            vec![
                "Workspace".to_owned(),
                "Plugins".to_owned(),
                "Sync".to_owned(),
                "Other AI apps".to_owned()
            ]
        )
    );
    assert_eq!(shown_section(&app).as_deref(), Some("plugins"));

    app.select_settings_section(settings_section::ABOUT);
    assert_eq!(
        shown_section(&app).as_deref(),
        Some(settings_section::ABOUT)
    );
    // A section nobody registered changes nothing.
    app.select_settings_section("missing");
    assert_eq!(
        shown_section(&app).as_deref(),
        Some(settings_section::ABOUT)
    );
}

/// The page was External tools before 0.8.2, so its old name still finds
/// it, in each language.
#[test]
fn search_finds_other_ai_apps_by_mcp_and_by_its_old_names() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    app.register_settings_section(
        settings_section::AI_TOOLS,
        "Other AI apps",
        SettingsGroup::Workspace,
    );
    app.open_settings();
    for query in [
        "MCP",
        "external tools",
        "Outils externes",
        "herramientas externas",
        "other ai apps",
        "Autres apps IA",
        "Otras apps de IA",
    ] {
        app.set_settings_query(query);
        let found: Vec<&str> = app
            .matching_settings_sections()
            .into_iter()
            .flat_map(|(_, sections)| sections)
            .map(|section| section.id.as_str())
            .collect();
        assert_eq!(found, [settings_section::AI_TOOLS], "{query}");
    }
}

#[test]
fn search_settings_keeps_the_sections_whose_title_or_keywords_match() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    app.open_settings();

    app.set_settings_query("  THEME ");
    let found: Vec<_> = app
        .matching_settings_sections()
        .into_iter()
        .map(|(group, sections)| {
            (
                group,
                sections
                    .into_iter()
                    .map(|section| section.title.clone())
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [(SettingsGroup::ThisComputer, vec!["General".to_owned()])]
    );

    app.set_settings_query("gitignore");
    assert_eq!(app.matching_settings_sections()[0].1[0].title, "Workspace");

    app.set_settings_query("nothing like this");
    assert!(app.matching_settings_sections().is_empty());

    app.set_settings_query("");
    assert_eq!(app.matching_settings_sections(), app.settings_sections());
    app.close_settings();
    app.open_settings();
    assert_eq!(app.settings().unwrap().query, "");
}

#[test]
fn the_workspace_section_reads_the_ignored_files_list_while_it_shows() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    app.open_settings();
    assert_eq!(app.ignored_files(), None);

    app.select_settings_section(settings_section::WORKSPACE);
    assert!(app.ignored_files().is_some());

    app.select_settings_section(settings_section::ABOUT);
    assert_eq!(app.ignored_files(), None);

    app.open_settings_at(settings_section::WORKSPACE);
    assert!(app.ignored_files().is_some());
    app.close_settings();
    assert_eq!(app.ignored_files(), None);
}

#[test]
fn open_at_login_reads_its_state_from_the_system_each_time_settings_opens() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let item = FakeLoginItem::new(true);
    app.set_login_item(item.clone());

    app.open_settings();
    assert_eq!(
        open_at_login(&app),
        OpenAtLogin {
            enabled: Some(true),
            problem: None
        }
    );

    app.close_settings();
    item.set_outside(false);
    app.open_settings();
    assert_eq!(open_at_login(&app).enabled, Some(false));
    assert_eq!(item.changes(), [] as [bool; 0]);
}

#[test]
fn flipping_open_at_login_adds_or_removes_noura_as_a_login_item() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let item = FakeLoginItem::new(false);
    app.set_login_item(item.clone());
    app.open_settings();

    app.set_open_at_login(true);
    assert!(item.enabled());
    assert_eq!(open_at_login(&app).enabled, Some(true));

    app.set_open_at_login(false);
    assert!(!item.enabled());
    assert_eq!(
        open_at_login(&app),
        OpenAtLogin {
            enabled: Some(false),
            problem: None
        }
    );
    assert_eq!(item.changes(), [true, false]);
}

#[test]
fn when_the_system_refuses_the_switch_flips_back_and_says_why() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let item = FakeLoginItem::new(false);
    item.refuse(io::ErrorKind::PermissionDenied);
    app.set_login_item(item.clone());
    app.open_settings();

    app.set_open_at_login(true);

    assert!(!item.enabled());
    let state = open_at_login(&app);
    assert_eq!(state.enabled, Some(false));
    let problem = state.problem.expect("the switch says why");
    assert!(problem.contains("permission"), "{problem}");

    item.refuse(io::ErrorKind::Other);
    app.set_open_at_login(true);
    let state = open_at_login(&app);
    assert_eq!(state.enabled, Some(false));
    assert!(state.problem.is_some());
    assert_eq!(item.changes(), [true, true]);
}

#[test]
fn without_a_login_item_the_switch_is_off_limits_and_says_so() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    app.open_settings();

    let state = open_at_login(&app);
    assert_eq!(state.enabled, None);
    assert!(state.problem.is_some());

    app.set_open_at_login(true);
    assert_eq!(open_at_login(&app).enabled, None);
}

#[test]
fn about_names_the_version_and_license_and_hands_each_link_to_the_browser() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.open_settings_at(settings_section::ABOUT);

    assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
    assert_eq!(LICENSE, "MIT");
    let links: Vec<(&str, &str)> = ABOUT_LINKS
        .iter()
        .map(|link| (link.title, link.url))
        .collect();
    assert_eq!(
        links,
        [
            ("Website", "https://noura.app/"),
            ("Source code", "https://github.com/lobbystack/noura"),
            (
                "Report a problem",
                "mailto:hello@noura.app?subject=Problem%20with%20Noura"
            ),
            ("Privacy policy", "https://noura.app/privacy/"),
            ("Terms and conditions", "https://noura.app/terms/"),
            (
                "Third-party licenses",
                "https://github.com/lobbystack/noura/blob/main/THIRD_PARTY_NOTICES.md"
            ),
        ]
    );

    for link in &ABOUT_LINKS {
        app.open_about_link(link);
    }

    let opened: Vec<Call> = ABOUT_LINKS
        .iter()
        .map(|link| Call::OpenUrl(link.url.to_owned()))
        .collect();
    assert_eq!(system.calls(), opened);
    assert_eq!(app.settings().unwrap().notice, None);
}

#[test]
fn every_about_link_has_a_title_in_french_and_spanish() {
    for link in &ABOUT_LINKS {
        for lang in [Lang::Fr, Lang::Es] {
            assert_ne!(about_link_title_in(link.title, lang), link.title);
        }
    }
}

#[test]
fn a_mail_app_that_won_t_open_leaves_the_address() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.open_settings_at(settings_section::ABOUT);
    system.open_fails.store(true, Ordering::SeqCst);

    let email = ABOUT_LINKS.iter().find(|link| link.email().is_some());
    app.open_about_link(email.unwrap());

    let notice = app.settings().unwrap().notice.clone().unwrap();
    assert_eq!(notice.kind, NoticeKind::Problem);
    assert!(notice.message.contains("hello@noura.app"), "{notice:?}");
}

#[test]
fn the_third_party_licenses_link_opens_the_list_this_package_ships() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.open_settings_at(settings_section::ABOUT);
    assert!(ABOUT_LINKS.contains(&THIRD_PARTY_LICENSES));

    // A build that cargo-packager didn't package has no list of its own,
    // so the link goes to the list online.
    app.open_about_link(&THIRD_PARTY_LICENSES);
    let package = tempfile::tempdir().unwrap();
    let list = package.path().join("THIRD_PARTY_LICENSES.html");
    std::fs::write(&list, "<!doctype html>").unwrap();
    app.set_third_party_licenses(list.clone());
    app.open_about_link(&THIRD_PARTY_LICENSES);
    // The other links still go to the browser.
    app.open_about_link(&ABOUT_LINKS[0]);

    assert_eq!(
        system.calls(),
        [
            Call::OpenUrl(THIRD_PARTY_LICENSES.url.to_owned()),
            Call::OpenFile(list),
            Call::OpenUrl(ABOUT_LINKS[0].url.to_owned()),
        ]
    );
    assert_eq!(app.settings().unwrap().notice, None);
}

/// Every window's About links to the list, including windows opened
/// after the desktop app found it.
#[test]
fn a_new_window_opens_the_same_license_list() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let package = tempfile::tempdir().unwrap();
    let list = package.path().join("THIRD_PARTY_LICENSES.html");
    std::fs::write(&list, "<!doctype html>").unwrap();
    app.set_third_party_licenses(list.clone());

    let mut window = app.new_window().expect("a workspace is open");
    window.open_settings_at(settings_section::ABOUT);
    window.open_about_link(&THIRD_PARTY_LICENSES);

    assert_eq!(system.calls(), [Call::OpenFile(list)]);
}

#[test]
fn a_license_list_that_won_t_open_says_why() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.open_settings_at(settings_section::ABOUT);
    let package = tempfile::tempdir().unwrap();
    let list = package.path().join("THIRD_PARTY_LICENSES.html");
    app.set_third_party_licenses(list.clone());

    app.open_about_link(&THIRD_PARTY_LICENSES);

    assert_eq!(system.calls(), [Call::OpenFile(list)]);
    let notice = app.settings().unwrap().notice.clone().unwrap();
    assert_eq!(notice.kind, NoticeKind::Problem);
    assert_eq!(notice.title, "Couldn't open the license list");
    assert_eq!(notice.message, "Couldn't open the third-party licenses.");
}

#[test]
fn only_web_links_reach_the_browser() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.open_settings_at(settings_section::ABOUT);

    for url in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "noura://open",
        "https://noura.app/ x",
        "",
    ] {
        app.open_link(url);
        let notice = app.settings().unwrap().notice.clone();
        assert_eq!(
            notice.map(|notice| notice.kind),
            Some(NoticeKind::Problem),
            "{url} wasn't refused"
        );
    }
    assert_eq!(system.calls(), []);
}

#[test]
fn plugins_shows_one_plugin_s_details_until_you_go_back_or_leave() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    app.open_settings_at(settings_section::PLUGINS);
    assert_eq!(app.settings().unwrap().plugin_details, None);

    app.show_plugin_details(Some("tasks"));
    assert_eq!(
        app.settings().unwrap().plugin_details.as_deref(),
        Some("tasks")
    );
    app.show_plugin_details(None);
    assert_eq!(app.settings().unwrap().plugin_details, None);

    app.show_plugin_details(Some("tasks"));
    app.select_settings_section(settings_section::ABOUT);
    app.select_settings_section(settings_section::PLUGINS);
    assert_eq!(app.settings().unwrap().plugin_details, None);
}

#[test]
fn interface_and_editor_preferences_persist_and_keep_defaults_safe() {
    let fixture = Fixture::new(&[("Notes/Seed.md", b"seed")]);
    let mut app = fixture.app();

    // Editor font and file extensions persist across app instances.
    app.set_editor_font(app_core::EditorFont::Serif);
    app.set_show_file_extensions(true);
    assert_eq!(app.preferences().editor_font, app_core::EditorFont::Serif);
    assert!(app.preferences().show_file_extensions);

    // Files stays visible in the rail even if hidden is requested.
    app.set_rail_page_visible(app_core::FILES_PAGE, false);
    assert!(app.is_rail_page_visible(app_core::FILES_PAGE));

    // At least one New menu action stays visible.
    let only = app.all_create_actions();
    assert_eq!(only.len(), 1);
    app.set_create_action_visible(&only[0].command_id, false);
    assert!(app.is_create_action_visible(&only[0].command_id));

    // New note location persists and falls back cleanly if the folder disappears.
    app.set_new_note_location(app_core::NewNoteLocation::Folder("Notes".into()));
    app.new_note(None);
    let created = app
        .active_tab()
        .and_then(|tab| tab.file().map(|f| f.relative_path.clone()));
    assert!(
        created.as_deref().is_some_and(|p| p.starts_with("Notes/")),
        "expected note under Notes/, got {created:?}"
    );
    app.set_new_note_location(app_core::NewNoteLocation::Folder("Missing".into()));
    app.new_note(None);
    let fallback = app
        .active_tab()
        .and_then(|tab| tab.file().map(|f| f.relative_path.clone()));
    assert!(
        fallback.as_deref().is_some_and(|p| !p.contains('/')),
        "expected fallback to root, got {fallback:?}"
    );
    app.set_new_note_location(app_core::NewNoteLocation::WorkspaceRoot);

    let reloaded = fixture.app();
    assert_eq!(
        reloaded.preferences().editor_font,
        app_core::EditorFont::Serif
    );
    assert!(reloaded.preferences().show_file_extensions);
}

#[test]
fn ai_provider_cache_invalidates_on_save_remove_key_and_remove_provider() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let v0 = app.ai_version();
    assert!(app.ai_providers().is_empty());
    assert!(!app.chatgpt_status().signed_in);

    let id = app
        .save_ai_provider(app_core::AiProviderInput {
            id: None,
            name: "Anthropic".to_owned(),
            kind: "anthropic".to_owned(),
            model: "claude-sonnet-5-5".to_owned(),
            endpoint: None,
            enabled: true,
            key: Some("sk-ant-test".to_owned()),
            context_window: None,
            shown_models: None,
            hidden_models: None,
        })
        .unwrap();
    let v1 = app.ai_version();
    assert!(v1 > v0, "save_ai_provider should bump ai_version");
    let rows = app.ai_providers();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].has_key);

    app.remove_ai_provider_key(&id).unwrap();
    let v2 = app.ai_version();
    assert!(v2 > v1, "remove_ai_provider_key should bump ai_version");
    assert!(!app.ai_providers()[0].has_key);

    app.remove_ai_provider(&id).unwrap();
    let v3 = app.ai_version();
    assert!(v3 > v2, "remove_ai_provider should bump ai_version");
    assert!(app.ai_providers().is_empty());
}
