//! Host tests for the mobile bridge: workspace lifecycle, notes,
//! search, settings, plugins, platform callbacks and wakeups.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use mobile_ffi::{
    AppListener, Appearance, ChangeKind, LineWidth, MobileApp, MobileConfig, MobileError,
    PlatformBridge, PlatformKind, PluginAction, PropertyUpdate, SearchRequest, TextSize,
};

#[derive(Default)]
struct FakePlatform {
    calls: Mutex<Vec<String>>,
}

impl FakePlatform {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl PlatformBridge for FakePlatform {
    fn open_url(&self, url: String) {
        self.calls.lock().unwrap().push(format!("open_url:{url}"));
    }

    fn open_auth_url(&self, url: String, callback_scheme: String) {
        self.calls
            .lock()
            .unwrap()
            .push(format!("open_auth_url:{url}:{callback_scheme}"));
    }

    fn copy_text(&self, text: String) {
        self.calls.lock().unwrap().push(format!("copy_text:{text}"));
    }

    fn open_file(&self, path: String) {
        self.calls.lock().unwrap().push(format!("open_file:{path}"));
    }

    fn share_file(&self, path: String) {
        self.calls
            .lock()
            .unwrap()
            .push(format!("share_file:{path}"));
    }
}

struct RecordingListener {
    changes: Mutex<Vec<ChangeKind>>,
    called: AtomicBool,
}

impl AppListener for RecordingListener {
    fn on_change(&self, changes: Vec<ChangeKind>) {
        self.called.store(true, Ordering::SeqCst);
        self.changes.lock().unwrap().extend(changes);
    }
}

struct Paths {
    _root: tempfile::TempDir,
    app_data: PathBuf,
    documents: PathBuf,
    workspace: PathBuf,
}

fn paths() -> Paths {
    let root = tempfile::tempdir().unwrap();
    let app_data = root.path().join("Library/Application Support/Noura");
    let documents = root.path().join("Documents");
    let workspace = documents.join("Garden");
    std::fs::create_dir_all(&documents).unwrap();
    std::fs::create_dir_all(&workspace).unwrap();
    Paths {
        _root: root,
        app_data,
        documents,
        workspace,
    }
}

fn config(paths: &Paths) -> MobileConfig {
    MobileConfig {
        app_data_path: paths.app_data.to_string_lossy().into_owned(),
        documents_path: paths.documents.to_string_lossy().into_owned(),
        platform: PlatformKind::Ios,
        locale: Some("en-US".to_owned()),
        time_zone: Some("UTC".to_owned()),
        tablet: false,
        device_name: None,
    }
}

fn launch(paths: &Paths) -> (Arc<MobileApp>, Arc<FakePlatform>) {
    let platform = Arc::new(FakePlatform::default());
    let app = MobileApp::launch(config(paths), platform.clone()).unwrap();
    (app, platform)
}

fn wait_until(mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if check() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn core_code(error: MobileError) -> String {
    match error {
        MobileError::Core { code, .. } => code,
        other => panic!("expected a core error, got {other:?}"),
    }
}

#[test]
fn launch_reports_empty_initial_state_and_platform_info() {
    let paths = paths();
    let (app, _) = launch(&paths);

    let state = app.initial_state();

    assert_eq!(state.screen, mobile_ffi::ScreenKind::Chooser);
    assert_eq!(state.screen_problem, None);
    assert!(!state.busy);
    assert!(state.current_workspace.is_none());
    assert!(state.recents.is_empty());
    assert_eq!(state.platform.app_data_path, config(&paths).app_data_path);
    assert_eq!(state.platform.documents_path, config(&paths).documents_path);
    assert_eq!(state.platform.platform, PlatformKind::Ios);
    assert_eq!(state.platform.locale.as_deref(), Some("en-US"));
    assert_eq!(state.platform.time_zone.as_deref(), Some("UTC"));
    assert_eq!(state.platform.app_version, app_core::VERSION);
    assert_eq!(state.platform.license, "MIT");
    assert_eq!(state.preferences.appearance, Appearance::MatchSystem);
    assert_eq!(state.preferences.text_size, TextSize::Default);
    assert_eq!(state.preferences.line_width, LineWidth::Default);
    assert_eq!(state.preferences.zoom, 100);
}

#[test]
fn workspace_lifecycle_create_edit_save_search_rename_move_delete() {
    let paths = paths();
    let (app, _) = launch(&paths);

    let listener = Arc::new(RecordingListener {
        changes: Mutex::new(Vec::new()),
        called: AtomicBool::new(false),
    });
    let listener_id = app.subscribe(listener.clone());

    let snapshot = app
        .create_workspace(paths.workspace.to_string_lossy().into_owned())
        .unwrap();
    assert_eq!(snapshot.screen, mobile_ffi::ScreenKind::Workspace);
    let workspace = snapshot.workspace.expect("workspace");
    assert_eq!(workspace.name, "Garden");
    assert_eq!(snapshot.recents.len(), 1);
    assert_eq!(snapshot.recents[0].workspace_id, workspace.id);
    assert!(snapshot.tree.rows.is_empty());

    assert!(
        wait_until(|| listener.called.load(Ordering::SeqCst)),
        "the wakeup listener heard no changes"
    );

    let root = PathBuf::from(&workspace.root);

    // Folders and managed notes.
    let tree = app.create_folder(None, Some("Notes".to_owned())).unwrap();
    assert!(tree.rows.iter().any(|row| row.name == "Notes"));
    assert!(root.join("Notes").is_dir());

    let plan = app
        .create_named_note(String::new(), "Plan".to_owned(), "Hello world\n".to_owned())
        .unwrap();
    assert_eq!(plan.relative_path, "Plan.md");
    assert_eq!(plan.title, "Plan");
    assert!(plan.id.is_some());
    assert!(!plan.revision.is_empty());
    assert_eq!(plan.body, "Hello world\n");

    let idea = app
        .create_named_note(
            "Notes".to_owned(),
            "Idea".to_owned(),
            "A bright idea about rockets\n".to_owned(),
        )
        .unwrap();
    assert_eq!(idea.relative_path, "Notes/Idea.md");
    assert!(root.join("Notes/Idea.md").is_file());

    // File tree and opening a note.
    let tree = app.file_tree();
    assert!(tree.rows.iter().any(|row| row.relative_path == "Plan.md"));
    assert!(
        tree.rows
            .iter()
            .any(|row| row.relative_path == "Notes" && row.kind == mobile_ffi::EntryKind::Folder)
    );

    let opened = app.open_file("Plan.md".to_owned(), true).unwrap();
    assert!(!opened.opened_externally);
    let tab = opened.tab.expect("tab");
    let note = opened.note.expect("note");
    assert_eq!(note.tab_id, tab.id);
    assert_eq!(note.text, "Hello world\n");
    assert_eq!(note.revision, plan.revision);

    // Edit and revision-checked save.
    let edited = app.edit_note(tab.id, "Hello bird\n".to_owned()).unwrap();
    assert!(edited.is_unsaved);
    assert!(!edited.is_saving);

    let saved = app
        .save_note(tab.id, "Hello bird\n".to_owned(), note.revision.clone())
        .unwrap();
    assert!(!saved.is_unsaved);
    assert!(!saved.is_saving);
    assert_eq!(saved.text, "Hello bird\n");
    assert_ne!(saved.revision, note.revision);
    let on_disk = std::fs::read_to_string(root.join("Plan.md")).unwrap();
    assert!(on_disk.contains("Hello bird\n"), "{on_disk}");
    assert!(!on_disk.contains("Hello world"), "{on_disk}");

    // A stale expected revision is refused.
    let stale = app
        .save_note(tab.id, "Stale text".to_owned(), note.revision.clone())
        .unwrap_err();
    assert_eq!(core_code(stale), "revision_conflict");

    // Full-text search through local-core's index.
    let results = app
        .search(SearchRequest {
            text: "rockets".to_owned(),
            object_type: None,
            folder: None,
            tag: None,
            limit: None,
            offset: None,
        })
        .unwrap();
    assert_eq!(results.hits.len(), 1, "{:?}", results.hits);
    assert_eq!(results.hits[0].relative_path, "Notes/Idea.md");
    assert!(results.hits[0].snippet.contains("rockets"));

    // A link resolves from the note that holds it, and only http links
    // leave the app.
    let links = app.note_links("Notes/Idea.md".to_owned()).unwrap();
    assert_eq!(
        links.destination("Idea".to_owned()),
        Some(mobile_ffi::NoteLinkDestination::File {
            relative_path: "Notes/Idea.md".to_owned()
        })
    );
    assert_eq!(links.destination("Nothing here".to_owned()), None);
    assert_eq!(links.destination("javascript:alert(1)".to_owned()), None);
    assert_eq!(
        links.destination("www.example.com".to_owned()),
        Some(mobile_ffi::NoteLinkDestination::Web {
            url: "https://www.example.com".to_owned()
        })
    );

    // Quick Open ranks by name.
    let matches = app.quick_open("Idea".to_owned(), Some(10)).unwrap();
    assert!(
        matches
            .iter()
            .any(|found| found.relative_path == "Notes/Idea.md")
    );

    // Inbox lists recent notes.
    let inbox = app.inbox();
    assert!(!inbox.greeting.is_empty());
    assert!(
        inbox
            .recent
            .iter()
            .any(|recent| recent.relative_path == "Plan.md")
    );

    // Metadata and properties update through Workspace::update_note.
    let details = app.read_note_details("Notes/Idea.md".to_owned()).unwrap();
    let updated = app
        .update_note_details(
            details.id.clone().unwrap(),
            details.revision.clone(),
            None,
            Some("Updated rocket idea\n".to_owned()),
            vec![PropertyUpdate {
                name: "tags".to_owned(),
                value_json: Some("[\"space\"]".to_owned()),
            }],
        )
        .unwrap();
    assert_eq!(updated.body, "Updated rocket idea\n");
    assert_ne!(updated.revision, details.revision);
    assert!(
        updated
            .properties
            .iter()
            .any(|property| property.name == "tags" && property.value_json == "[\"space\"]")
    );
    let stale_update = app
        .update_note_details(
            details.id.unwrap(),
            details.revision,
            None,
            Some("Should not land".to_owned()),
            Vec::new(),
        )
        .unwrap_err();
    assert!(matches!(stale_update, MobileError::Core { .. }));

    // Rename, move and delete.
    let tree = app
        .rename_item("Plan.md".to_owned(), "Journal".to_owned())
        .unwrap();
    assert!(
        tree.rows
            .iter()
            .any(|row| row.relative_path == "Journal.md")
    );
    assert!(!root.join("Plan.md").exists());
    assert!(root.join("Journal.md").is_file());

    let tree = app
        .move_item("Journal.md".to_owned(), "Notes".to_owned())
        .unwrap();
    assert!(
        tree.rows
            .iter()
            .any(|row| row.relative_path == "Notes/Journal.md")
    );
    assert!(root.join("Notes/Journal.md").is_file());

    let deleted = app
        .delete_item("Notes/Journal.md".to_owned(), false)
        .unwrap();
    assert!(deleted.deleted);
    assert!(deleted.needs_confirmation.is_none());
    assert!(!root.join("Notes/Journal.md").exists());

    let folder = app.delete_item("Notes".to_owned(), false).unwrap();
    assert!(!folder.deleted);
    assert!(folder.needs_confirmation.is_some());
    let folder = app.delete_item("Notes".to_owned(), true).unwrap();
    assert!(folder.deleted);
    assert!(!root.join("Notes").exists());

    app.unsubscribe(listener_id);

    // Recents survive a relaunch and the last workspace reopens.
    let workspace_id = workspace.id;
    drop(app);
    let (app, _) = launch(&paths);
    let state = app.wait_for_ready(Some(15_000)).unwrap();
    assert_eq!(state.screen, mobile_ffi::ScreenKind::Workspace);
    assert_eq!(
        state.current_workspace.as_ref().map(|ws| ws.id.as_str()),
        Some(workspace_id.as_str())
    );
    assert_eq!(state.recents.len(), 1);
}

/// Asking sync to save what you typed returns at once and answers once the
/// sync thread has looked at the open workspace.
#[test]
fn asking_sync_to_save_typing_returns_at_once_and_answers() {
    let paths = paths();
    let (app, _) = launch(&paths);
    app.create_workspace(paths.workspace.to_string_lossy().into_owned())
        .unwrap();
    let save = app.save_typing();
    assert!(
        wait_until(|| save.on_disk() == Some(true)),
        "sync never answered the save"
    );
}

#[test]
fn settings_plugins_orbs_and_platform_callbacks() {
    let paths = paths();
    let (app, platform) = launch(&paths);
    app.create_workspace(paths.workspace.to_string_lossy().into_owned())
        .unwrap();
    let root = PathBuf::from(app.file_tree().workspace.expect("workspace").root);
    app.create_named_note(String::new(), "Plan".to_owned(), "Body\n".to_owned())
        .unwrap();

    // Callbacks from app-core and direct input actions.
    app.open_url("https://noura.app/".to_owned()).unwrap();
    assert_eq!(
        platform.calls().last().map(String::as_str),
        Some("open_url:https://noura.app/")
    );
    let rejected = app.open_url("javascript:alert(1)".to_owned()).unwrap_err();
    assert!(matches!(rejected, MobileError::Core { .. }));
    assert_eq!(
        platform.calls().last().map(String::as_str),
        Some("open_url:https://noura.app/")
    );

    app.copy_text("copied".to_owned());
    assert_eq!(
        platform.calls().last().map(String::as_str),
        Some("copy_text:copied")
    );

    app.open_file("Plan.md".to_owned(), true).unwrap();
    assert_eq!(platform.calls().len(), 2);

    let shared = app.share_file("Plan.md".to_owned()).unwrap();
    assert!(Path::new(&shared).is_absolute());
    assert_eq!(
        shared,
        std::fs::canonicalize(root.join("Plan.md"))
            .unwrap()
            .to_string_lossy()
    );
    assert!(
        platform
            .calls()
            .iter()
            .any(|call| call == &format!("share_file:{shared}"))
    );

    let traversal = app.share_file("../escape.md".to_owned()).unwrap_err();
    assert!(matches!(traversal, MobileError::InvalidInput { .. }));
    assert_eq!(platform.calls().len(), 3);

    // A non-tab file opens through the system bridge.
    std::fs::write(root.join("data.xyz"), b"\x00\x01\x02").unwrap();
    app.poll();
    let opened = app.open_file("data.xyz".to_owned(), false).unwrap();
    assert!(opened.opened_externally);
    assert!(
        platform
            .calls()
            .iter()
            .any(|call| call.starts_with("open_file:") && call.ends_with("data.xyz"))
    );

    // Settings: sections, search and preferences.
    let settings = app.open_settings(Some("general".to_owned()));
    assert_eq!(settings.selected_section.as_deref(), Some("general"));
    assert!(
        settings
            .sections
            .iter()
            .any(|section| section.id == "general")
    );
    assert_eq!(settings.version, app_core::VERSION);
    assert!(!settings.about_links.is_empty());
    assert_eq!(
        settings.account.phase,
        mobile_ffi::AccountPhaseKind::SignedOut
    );
    assert!(!settings.account.signed_in);
    assert_eq!(settings.sync.phase, mobile_ffi::SyncPhase::Unavailable);

    let searched = app.set_settings_query("plugins".to_owned());
    assert_eq!(searched.query, "plugins");
    let selected = app.select_settings_section("plugins".to_owned());
    assert_eq!(selected.selected_section.as_deref(), Some("plugins"));
    app.close_settings();

    let prefs = app.set_appearance(Appearance::Dark);
    assert_eq!(prefs.appearance, Appearance::Dark);
    let prefs = app.set_text_size(TextSize::Large);
    assert_eq!(prefs.text_size, TextSize::Large);
    let prefs = app.set_line_width(LineWidth::Narrow);
    assert_eq!(prefs.line_width, LineWidth::Narrow);
    let prefs = app.set_spell_check(false);
    assert!(!prefs.spell_check);
    let prefs = app.zoom_in();
    assert_eq!(prefs.zoom, 110);
    let prefs = app.zoom_out();
    assert_eq!(prefs.zoom, 100);
    let prefs = app.actual_size();
    assert_eq!(prefs.zoom, 100);

    // Plugins: shipped list and plugin actions.
    let shipped = app.shipped_plugins();
    assert_eq!(shipped.len(), app_core::noura_plugins().count());
    assert!(shipped.iter().any(|plugin| plugin.id == "tasks"));
    let plugins = app.plugins();
    for plugin in &plugins {
        let _ = app.act_on_plugin(plugin.id.clone(), PluginAction::Restart);
    }

    // Orbs are a clearly marked empty projection.
    let orbs = app.orbs();
    assert!(!orbs.available);
    assert!(orbs.reason.is_some());
    assert!(orbs.orbs.is_empty());
    assert!(orbs.threads.is_empty());
    assert!(orbs.messages.is_empty());
    assert!(matches!(
        app.send_orb_message("default".to_owned(), "Hello".to_owned()),
        Err(MobileError::Unsupported { .. })
    ));

    // Snapshot combines every projection.
    let snapshot = app.snapshot();
    assert_eq!(snapshot.screen, mobile_ffi::ScreenKind::Workspace);
    assert_eq!(snapshot.platform.platform, PlatformKind::Ios);
    assert_eq!(snapshot.preferences.appearance, Appearance::Dark);
    assert!(!snapshot.orbs.available);
    assert!(snapshot.workspace.is_some());
    assert!(app.flush().is_ok());
}

#[test]
fn a_workspace_asked_for_while_the_last_one_reopens_still_opens() {
    let paths = paths();
    let garden = paths.documents.join("Garden");
    let (app, _platform) = launch(&paths);
    app.create_workspace(garden.to_string_lossy().into_owned())
        .unwrap();
    drop(app);

    let (app, _platform) = launch(&paths);
    let work = paths.documents.join("Work");
    app.create_workspace(work.to_string_lossy().into_owned())
        .unwrap();
    assert_eq!(app.snapshot().workspace.unwrap().name, "Work");
}
