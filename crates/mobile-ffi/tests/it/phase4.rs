//! Host tests for Phase 4: plugin view trees (pages, settings, Inbox
//! sections, sidebar, virtual list rows, host nodes and events), attachments,
//! Orbs Home/list, plus Phase 3 helpers for members and background refresh.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::sync_account;
use mobile_ffi::{
    AccessLevelSnapshot, MobileApp, MobileConfig, PlatformBridge, PlatformKind, PluginAction,
    PluginEventSnapshot, PluginHostKindSnapshot, PluginNodeKindSnapshot, PluginNodeSnapshot,
    PluginPlaceSnapshot, PluginViewSnapshot,
};

struct NoPlatform;

impl PlatformBridge for NoPlatform {
    fn open_url(&self, _url: String) {}
    fn open_auth_url(&self, _url: String, _callback_scheme: String) {}
    fn copy_text(&self, _text: String) {}
    fn open_file(&self, _path: String) {}
    fn share_file(&self, _path: String) {}
}

struct TestApp {
    app: Arc<MobileApp>,
    root: tempfile::TempDir,
    documents: PathBuf,
}

impl TestApp {
    fn launch() -> Self {
        let root = tempfile::tempdir().unwrap();
        let root_path = root.path().to_owned();
        let app_data = root_path.join("appdata");
        let documents = root_path.join("Documents");
        std::fs::create_dir_all(&documents).unwrap();
        let config = MobileConfig {
            app_data_path: app_data.to_string_lossy().into_owned(),
            documents_path: documents.to_string_lossy().into_owned(),
            platform: PlatformKind::Ios,
            locale: Some("en-US".into()),
            time_zone: Some("UTC".into()),
            tablet: false,
            device_name: None,
        };
        let app = MobileApp::launch(config, Arc::new(NoPlatform)).unwrap();
        app.wait_for_ready(Some(15_000)).unwrap();
        Self {
            app,
            root,
            documents,
        }
    }

    fn workspace(&self, name: &str) -> PathBuf {
        let folder = self.documents.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        self.app
            .create_workspace(folder.to_string_lossy().into_owned())
            .unwrap();
        folder
    }
}

fn built_plugin(name: &str) -> Option<Vec<u8>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/wasm32-wasip2/debug")
        .join(name);
    std::fs::read(&path).ok()
}

fn write_plugin(folder: &Path, id: &str, entry: &str, capabilities: &[&str], component: &[u8]) {
    let dir = folder.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let mut manifest = format!(
        "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\ninterface-version = \"0.1.1\"\n\
         entry = \"{entry}\"\nplatforms = [\"desktop\", \"mobile\"]\n"
    );
    for capability in capabilities {
        manifest.push_str(&format!("\n[[capabilities]]\nname = \"{capability}\"\n"));
    }
    std::fs::write(dir.join("plugin.toml"), manifest).unwrap();
    std::fs::write(dir.join(entry), component).unwrap();
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if done() {
            return;
        }
        assert!(Instant::now() < deadline, "{what} never happened");
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn find_node<'a>(node: &'a PluginNodeSnapshot, id: &str) -> Option<&'a PluginNodeSnapshot> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_node(child, id))
}

fn has_text(node: &PluginNodeSnapshot, text: &str) -> bool {
    matches!(&node.kind, PluginNodeKindSnapshot::Text { text: value } if value.contains(text))
        || node.children.iter().any(|child| has_text(child, text))
}

fn wait_members(
    app: &MobileApp,
    what: &str,
    mut done: impl FnMut(&mobile_ffi::MembersSnapshot) -> bool,
) -> mobile_ffi::MembersSnapshot {
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        let screen = app.members_snapshot();
        if done(&screen) {
            return screen;
        }
        assert!(Instant::now() < deadline, "{what} never showed: {screen:?}");
        let _ = app.background_refresh();
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn root(view: &PluginViewSnapshot) -> &PluginNodeSnapshot {
    view.root.as_ref().expect("a view root")
}

#[test]
fn plugin_pages_views_events_rows_and_host_nodes_cross_the_bridge() {
    let (Some(probe), Some(kit)) = (
        built_plugin("probe_plugin.wasm"),
        built_plugin("kit_plugin.wasm"),
    ) else {
        eprintln!("skipping mobile plugin test: run crates/plugin-sdk/build-plugins.sh");
        return;
    };
    let app = TestApp::launch();
    app.workspace("Garden");
    let plugins = app.root.path().join("plugins");
    write_plugin(
        &plugins,
        "probe",
        "probe_plugin.wasm",
        &["workspace-read", "views", "inbox-sections", "settings"],
        &probe,
    );
    write_plugin(
        &plugins,
        "kit",
        "kit_plugin.wasm",
        &["workspace-read", "views"],
        &kit,
    );
    // `set_shipped_plugins` installs each plugin folder in the bundled folder
    // with its capabilities approved, as the app does for its shipped plugins.
    app.app
        .set_shipped_plugins(plugins.to_string_lossy().into_owned());
    assert!(
        app.app
            .act_on_plugin("probe".into(), PluginAction::SetEnabled { enabled: true })
            .unwrap()
    );
    assert!(
        app.app
            .act_on_plugin("kit".into(), PluginAction::SetEnabled { enabled: true })
            .unwrap()
    );
    wait_until("the plugin pages draw", || {
        let pages = app.app.plugin_pages();
        pages
            .iter()
            .any(|page| page.page_id == "plugin:probe:hello")
            && pages.iter().any(|page| page.page_id == "plugin:kit:host")
    });

    let pages = app.app.plugin_pages();
    let probe_page = pages
        .iter()
        .find(|page| page.page_id == "plugin:probe:hello")
        .expect("probe page");
    assert_eq!(probe_page.title, "Probe");
    assert_eq!(probe_page.plugin_id, "probe");

    // Page view and sidebar view.
    let view = app
        .app
        .plugin_page_view("plugin:probe:hello".into())
        .expect("view");
    assert!(view.error.is_none(), "{:?}", view.error);
    assert!(has_text(root(&view), "Probe is running."));
    let sidebar = app
        .app
        .plugin_sidebar_view("plugin:probe:hello".into())
        .expect("sidebar");
    assert!(has_text(root(&sidebar), "Sidebar of hello."));

    // Inbox section view.
    let sections = app.app.plugin_inbox_sections();
    let section = sections
        .iter()
        .find(|section| section.plugin_id == "probe" && section.section_id == "probe")
        .expect("inbox section");
    assert_eq!(section.title, "Probe section");
    assert!(has_text(root(&section.view), "Section probe is running."));

    // Settings page view and a press event that redraws it.
    let settings_pages = app.app.plugin_settings_pages();
    let settings = settings_pages
        .iter()
        .find(|page| page.plugin_id == "probe")
        .expect("probe settings page");
    assert_eq!(settings.section_id, "plugin-settings:probe");
    let before = app
        .app
        .plugin_settings_view(settings.section_id.clone())
        .expect("settings view");
    assert!(has_text(root(&before), "Pressed 0 times"));
    app.app
        .send_plugin_event(
            PluginPlaceSnapshot::Settings {
                section_id: settings.section_id.clone(),
            },
            PluginEventSnapshot::Pressed {
                node: "count".into(),
            },
            None,
        )
        .unwrap();
    wait_until("the settings page updates", || {
        app.app
            .plugin_settings_view(settings.section_id.clone())
            .is_some_and(|view| has_text(root(&view), "Pressed 1 times"))
    });

    // Kit's host page projects every host node kind.
    let host = app
        .app
        .plugin_page_view("plugin:kit:host".into())
        .expect("host view");
    let root_node = root(&host);
    let mut hosts = Vec::new();
    fn collect_hosts(node: &PluginNodeSnapshot, hosts: &mut Vec<PluginHostKindSnapshot>) {
        if let PluginNodeKindSnapshot::Host { kind } = &node.kind {
            hosts.push(kind.clone());
        }
        for child in &node.children {
            collect_hosts(child, hosts);
        }
    }
    collect_hosts(root_node, &mut hosts);
    assert!(
        hosts
            .iter()
            .any(|host| matches!(host, PluginHostKindSnapshot::Waiting))
    );
    assert!(
        hosts
            .iter()
            .any(|host| matches!(host, PluginHostKindSnapshot::ComposerLocation))
    );
    assert!(hosts.iter().any(|host| matches!(
        host,
        PluginHostKindSnapshot::OrbCapabilities { orb_id } if orb_id == "orb_00000000000000000000000000"
    )));
    assert!(
        hosts
            .iter()
            .any(|host| matches!(host, PluginHostKindSnapshot::BrowserPane { .. }))
    );
    assert!(
        hosts
            .iter()
            .any(|host| matches!(host, PluginHostKindSnapshot::RunLocation { .. }))
    );

    // Kit's virtual list rows arrive through the bridge.
    wait_until("the kit seeds page draws", || {
        app.app
            .plugin_page_view("plugin:kit:seeds".into())
            .is_some_and(|view| {
                view.root
                    .as_ref()
                    .is_some_and(|root| find_node(root, "seeds").is_some())
            })
    });
    wait_until("the virtual list rows arrive", || {
        let snapshot = app
            .app
            .plugin_rows("plugin:kit:seeds".into(), "seeds".into(), 0, 3);
        snapshot.error.is_none()
            && snapshot.rows.len() == 3
            && snapshot.rows.iter().all(Option::is_some)
            && snapshot.rows[0]
                .as_ref()
                .is_some_and(|row| row.label.contains("Seed 1"))
    });
    let rows = app
        .app
        .plugin_rows("plugin:kit:seeds".into(), "seeds".into(), 0, 2);
    assert_eq!(rows.rows.len(), 2);
    let first = rows.rows[0].as_ref().expect("first row");
    assert!(first.label.contains("Seed 1"), "{}", first.label);
}

#[test]
fn attachments_round_trip_through_the_workspace_engine() {
    let app = TestApp::launch();
    let root = app.workspace("Garden");
    let bytes = vec![0x89, b'P', b'N', b'G', 1, 2, 3, 4];
    let tree = app
        .app
        .create_attachment(String::new(), "photo.png".into(), bytes.clone())
        .unwrap();
    assert!(tree.rows.iter().any(|row| row.relative_path == "photo.png"));
    let read = app.app.read_attachment("photo.png".into()).unwrap();
    assert_eq!(read, bytes);
    assert_eq!(std::fs::read(root.join("photo.png")).unwrap(), bytes);

    // Nested folder attachment and traversal refusal.
    app.app.create_folder(None, Some("Files".into())).unwrap();
    let tree = app
        .app
        .create_attachment("Files".into(), "note.pdf".into(), b"%PDF-1.4".to_vec())
        .unwrap();
    assert!(tree.rows.iter().any(|row| row.relative_path == "Files"));
    assert_eq!(
        app.app.read_attachment("Files/note.pdf".into()).unwrap(),
        b"%PDF-1.4"
    );
    assert!(
        app.app
            .create_attachment("..".into(), "escape.txt".into(), vec![])
            .is_err()
    );
    assert!(app.app.read_attachment("../escape".into()).is_err());
    assert!(
        app.app
            .create_attachment(String::new(), "photo.png".into(), vec![])
            .is_err()
    );
}

#[test]
fn orbs_home_and_list_project_workspace_orbs() {
    let app = TestApp::launch();
    app.workspace("Garden");
    let home = app.app.orbs_home().unwrap();
    assert!(home.places.iter().any(|place| place.id == "this-device"));
    assert!(!home.composer_place.name.is_empty());
    let orbs = app.app.orbs_list().unwrap();
    // Chat's own Orb isn't one of yours.
    assert!(orbs.is_empty());
    let orb = app.app.create_orb("Gardener".into()).unwrap();
    assert_eq!(orb.title, "Gardener");
    let runs = app.app.orb_runs(orb.id.clone(), Some(10)).unwrap();
    assert!(runs.is_empty());
    assert!(app.app.send_to_orb(orb.id.clone(), "  ".into()).is_err());
    assert!(app.app.read_run_view("missing".into()).is_err());
    let capabilities = app.app.orb_capabilities(orb.id.clone()).unwrap();
    assert_eq!(capabilities.orb_id, orb.id);
    assert!(!capabilities.default);
    assert!(
        capabilities
            .runs_on
            .iter()
            .any(|place| place.id == "this-device")
    );
    let choices = app.app.ai_provider_choices();
    assert!(!choices.is_empty());
    assert!(
        app.app
            .connect_ai_provider("missing".into(), "key".into())
            .is_err()
    );
    assert!(
        app.app
            .ai_provider_choices()
            .iter()
            .all(|choice| !choice.id.is_empty())
    );
}

#[test]
fn members_and_recovery_kit_actions_reach_the_live_account() {
    let server = sync_account::TestServer::start();
    let account = server.person("mem@example.com");
    let first = {
        let app = sync_account::TestApp::launch();
        sync_account::set_server(&app.app, &server);
        sync_account::signed_in_first_device(&app, &server, account);
        app
    };
    let folder = first.folder("Field notes");
    first
        .app
        .create_workspace(folder.to_string_lossy().into_owned())
        .unwrap();
    let root = PathBuf::from(first.app.snapshot().workspace.expect("workspace").root);
    std::fs::write(root.join("Plan.md"), "# Plan\n").unwrap();
    first.wake();
    first
        .app
        .sync_action(mobile_ffi::SyncAction::TurnOn)
        .unwrap();
    sync_account::wait_sync(&first.app, "sync on", |screen| {
        screen.phase == mobile_ffi::SyncPhase::On
    });

    // The owner sees themselves and can invite.
    let members = wait_members(&first.app, "the members list", |members| {
        members.members.iter().any(|member| member.you)
    });
    assert_eq!(members.you.as_deref(), Some("owner"));
    assert_eq!(members.members.len(), 1);
    assert!(!members.invite_roles.is_empty());
    first
        .app
        .members_action(mobile_ffi::MembersAction::Invite {
            role: "editor".into(),
            your_name: "Mem".into(),
        })
        .unwrap();
    let invited = wait_members(&first.app, "the invitation link", |members| {
        members.copy_link.is_some()
    });
    let link = invited.copy_link.unwrap();
    assert!(
        link.starts_with("noura://") || link.contains("invite"),
        "{link}"
    );
    assert_eq!(invited.invitations.len(), 1);
    let invitation = invited.invitations[0].invitation.clone();
    first
        .app
        .members_action(mobile_ffi::MembersAction::Copied)
        .unwrap();
    first
        .app
        .members_action(mobile_ffi::MembersAction::Revoke { invitation })
        .unwrap();
    wait_members(&first.app, "the revoked invitation", |members| {
        members.invitations.is_empty()
    });

    // Recovery kit export shows its secret once and can be dismissed.
    let outside = tempfile::tempdir().unwrap();
    let kit_path = outside.path().join("Noura recovery kit.noura-kit");
    first
        .app
        .account_action(mobile_ffi::AccountAction::ExportKit {
            path: kit_path.to_string_lossy().into_owned(),
        })
        .unwrap();
    let exported = sync_account::wait_account(
        &first.app,
        "the kit",
        |account| matches!(&account.phase, mobile_ffi::AccountPhaseSnapshot::SignedIn(view) if view.kit.is_some()),
    );
    let mobile_ffi::AccountPhaseSnapshot::SignedIn(view) = exported.phase else {
        unreachable!()
    };
    let kit = view.kit.unwrap();
    assert!(!kit.secret.is_empty());
    assert!(Path::new(&kit.path).is_file());
    first
        .app
        .account_action(mobile_ffi::AccountAction::DismissKit)
        .unwrap();
    sync_account::wait_account(
        &first.app,
        "the kit dismissed",
        |account| matches!(&account.phase, mobile_ffi::AccountPhaseSnapshot::SignedIn(view) if view.kit.is_none()),
    );
}

#[test]
fn background_refresh_reconciles_external_file_changes() {
    let app = TestApp::launch();
    let root = app.workspace("Garden");
    std::fs::write(root.join("External.md"), "# Added by another app\n").unwrap();
    assert!(
        !app.app
            .file_tree()
            .rows
            .iter()
            .any(|row| row.relative_path == "External.md"),
        "the tree hasn't listed the new file yet"
    );
    let snapshot = app.app.background_refresh();
    assert!(
        snapshot
            .tree
            .rows
            .iter()
            .any(|row| row.relative_path == "External.md"),
        "background refresh reconciles the workspace folder"
    );
}

#[test]
fn plugins_and_shipped_plugins_expose_platform_availability() {
    use mobile_ffi::PluginPlatformSnapshot;
    let app = TestApp::launch();
    app.workspace("Garden");

    let shipped = app.app.shipped_plugins();
    let tasks = shipped.iter().find(|p| p.id == "tasks").expect("tasks");
    assert_eq!(
        tasks.platforms,
        [
            PluginPlatformSnapshot::Desktop,
            PluginPlatformSnapshot::Mobile
        ]
    );
    let dictation = shipped
        .iter()
        .find(|p| p.id == "dictation")
        .expect("dictation");
    assert_eq!(dictation.platforms, [PluginPlatformSnapshot::Desktop]);
    let transcription = shipped
        .iter()
        .find(|p| p.id == "transcription")
        .expect("transcription");
    assert_eq!(transcription.platforms, [PluginPlatformSnapshot::Desktop]);

    let Some(probe) = built_plugin("probe_plugin.wasm") else {
        return;
    };
    let plugins = app.root.path().join("plugins");
    write_plugin(&plugins, "probe", "probe_plugin.wasm", &["views"], &probe);
    app.app
        .set_shipped_plugins(plugins.to_string_lossy().into_owned());
    // Noura prepares the plugins inside the app in the background.
    wait_until("the probe installs", || {
        let rows = app.app.plugins();
        rows.iter().any(|row| row.id == "probe" && row.installed)
    });
    let rows = app.app.plugins();
    let probe_row = rows.iter().find(|p| p.id == "probe").expect("probe row");
    assert_eq!(
        probe_row.platforms,
        [
            PluginPlatformSnapshot::Desktop,
            PluginPlatformSnapshot::Mobile
        ]
    );
}

#[test]
fn a_plugin_only_a_computer_has_is_listed_and_kept() {
    let app = TestApp::launch();
    let folder = app.workspace("Garden");
    let manifest = folder.join(".noura/workspace.yaml");
    let read = || std::fs::read_to_string(&manifest).unwrap();
    let text = read().replacen("- calendar\n", "- calendar\n- mind-map\n", 1);
    assert!(text.contains("mind-map"), "{text}");
    app.workspace("Shed");
    std::fs::write(&manifest, text).unwrap();
    app.app
        .open_workspace(folder.to_string_lossy().into_owned())
        .unwrap();

    let shown = || {
        app.app.background_refresh();
        app.app
            .plugins()
            .into_iter()
            .find(|row| row.id == "mind-map")
    };
    wait_until("the plugin's row", || shown().is_some());
    let row = shown().unwrap();
    assert!(!row.shipped && !row.installed && !row.running && row.enabled);
    assert!(row.platforms.is_empty());

    // Turning another plugin off leaves it in the workspace.
    app.app
        .act_on_plugin("tasks".into(), PluginAction::SetEnabled { enabled: false })
        .unwrap();
    wait_until("Tasks out of the manifest", || !read().contains("- tasks"));
    assert!(read().contains("- mind-map"), "{}", read());
}

#[test]
fn chat_access_and_attachments_cross_the_bridge() {
    const CHAT: &str = "orb_00000000000000000000000000";
    let app = TestApp::launch();
    let folder = app.workspace("Garden");
    for level in [
        AccessLevelSnapshot::Auto,
        AccessLevelSnapshot::Full,
        AccessLevelSnapshot::Ask,
    ] {
        app.app.choose_access(CHAT.into(), level).unwrap();
        assert_eq!(app.app.orb_capabilities(CHAT.into()).unwrap().access, level);
    }

    // Only a message box a plugin drew takes files.
    assert_eq!(
        app.app.composer_attaches_to("chat".into(), "chats".into()),
        None
    );
    let to = CHAT.to_owned();
    let file = app
        .app
        .attach_to_chat(
            "chat".into(),
            to.clone(),
            "seeds.txt".into(),
            b"Basil".to_vec(),
        )
        .unwrap();
    assert_eq!((file.name.as_str(), file.is_image), ("seeds.txt", false));
    assert_eq!(app.app.chat_attachments("chat".into(), to.clone()).len(), 1);
    // Nothing reaches the workspace before you send.
    assert!(!folder.join("Attachments/seeds.txt").exists());
    app.app.remove_chat_attachment("chat".into(), file.id);
    assert!(app.app.chat_attachments("chat".into(), to).is_empty());
}
