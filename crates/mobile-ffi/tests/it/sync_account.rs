//! Host tests for Phase 3: the sync account screens, two-device approval,
//! encrypted Sync v2 push/pull with attachments and conflict resolution, and
//! §22 live text collaboration through the mobile bridge.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mobile_ffi::{
    AccountAction, AccountPhaseSnapshot, AccountSnapshot, AppListener, ChangeKind, MobileApp,
    MobileConfig, PlatformBridge, PlatformKind, SyncAction, SyncPhase, SyncSnapshot,
    TextSpliceSnapshot,
};
use sync_protocol::types::Id;
use sync_store::Store;
use sync_store_sqlite::SqliteBackend;

type Outbox = Arc<Mutex<Vec<String>>>;

struct TestOutbox(Outbox);

impl sync_server::MailTransport for TestOutbox {
    fn send<'a>(
        &'a self,
        mail: &'a sync_server::accounts::Mail,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<(), sync_server::accounts::MailError>>
                + Send
                + 'a,
        >,
    > {
        self.0.lock().unwrap().push(mail.text.clone());
        Box::pin(async { Ok(()) })
    }
}

pub(crate) struct TestServer {
    pub(crate) base: String,
    store: Arc<Store<SqliteBackend>>,
    runtime: tokio::runtime::Runtime,
    pub(crate) _dir: tempfile::TempDir,
}

impl TestServer {
    pub(crate) fn start() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        runtime.block_on(sync_server::migrate(&data)).unwrap();
        let store = runtime
            .block_on(sync_server::open_store(&sync_server::Config::new(
                data,
                "127.0.0.1:0".parse().unwrap(),
            )))
            .unwrap();
        let store = Arc::new(store);
        let blobs = sync_server::blobs::DiskStore::open(&dir.path().join("blobs")).unwrap();
        let mail: Outbox = Arc::default();
        let outbox = mail.clone();
        let address = runtime
            .block_on(sync_server::spawn_limited(
                store.clone(),
                "127.0.0.1:0",
                move |origin| {
                    sync_server::Accounts::new(
                        origin,
                        Default::default(),
                        "Noura <noura@localhost>".into(),
                        Box::new(TestOutbox(outbox)),
                        None,
                    )
                },
                Arc::new(blobs),
                sync_server::RateGate::unlimited(),
            ))
            .unwrap();
        Self {
            base: format!("http://localhost:{}", address.port()),
            store,
            runtime,
            _dir: dir,
        }
    }

    pub(crate) fn person(&self, email: &str) -> Id {
        let link = self
            .runtime
            .block_on(self.store.issue_magic_link(email))
            .unwrap();
        self.runtime
            .block_on(self.store.sign_in_with_magic_link(&link))
            .unwrap()
            .unwrap()
            .0
    }

    pub(crate) fn approve_grant(&self, account: Id, user_code: &str) {
        assert!(
            self.runtime
                .block_on(self.store.decide_device_grant(account, user_code, true))
                .unwrap()
        );
    }
}

struct TestPlatform {
    calls: Mutex<Vec<String>>,
}

impl Default for TestPlatform {
    fn default() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
        }
    }
}

impl TestPlatform {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl PlatformBridge for TestPlatform {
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

struct TestListener(Mutex<Vec<ChangeKind>>);

impl AppListener for TestListener {
    fn on_change(&self, changes: Vec<ChangeKind>) {
        self.0.lock().unwrap().extend(changes);
    }
}

pub(crate) struct TestApp {
    pub(crate) app: Arc<MobileApp>,
    platform: Arc<TestPlatform>,
    pub(crate) _root: tempfile::TempDir,
    documents: PathBuf,
}

impl TestApp {
    pub(crate) fn launch() -> Self {
        let root = tempfile::tempdir().unwrap();
        let root_path = root.path().to_owned();
        let app_data = root_path.join("Library/Application Support/Noura");
        let documents = root_path.join("Documents");
        std::fs::create_dir_all(&documents).unwrap();
        let config = MobileConfig {
            app_data_path: app_data.to_string_lossy().into_owned(),
            documents_path: documents.to_string_lossy().into_owned(),
            platform: PlatformKind::Ios,
            locale: Some("en-US".to_owned()),
            time_zone: Some("UTC".to_owned()),
            tablet: false,
            device_name: None,
        };
        let platform = Arc::new(TestPlatform::default());
        let app = MobileApp::launch(config, platform.clone()).unwrap();
        app.wait_for_ready(Some(15_000)).unwrap();
        app.subscribe(Arc::new(TestListener(Mutex::new(Vec::new()))));
        Self {
            app,
            platform,
            _root: root,
            documents,
        }
    }

    pub(crate) fn folder(&self, name: &str) -> PathBuf {
        let folder = self.documents.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    pub(crate) fn workspace_root(&self) -> PathBuf {
        PathBuf::from(self.app.snapshot().workspace.expect("workspace").root)
    }

    /// The list of synced folders as Noura 0.8.1 and earlier wrote it.
    fn forget_which_workspace_synced(&self) {
        let list = self
            ._root
            .path()
            .join("Library/Application Support/Noura")
            .join(app_core::sync::registry::REGISTRY_FILE);
        let mut stored: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&list).unwrap()).unwrap();
        for entry in stored["folders"].as_array_mut().unwrap() {
            entry.as_object_mut().unwrap().remove("local");
        }
        std::fs::write(&list, serde_json::to_vec(&stored).unwrap()).unwrap();
    }

    pub(crate) fn wake(&self) {
        let _ = self.app.background_refresh();
    }
}

pub(crate) fn wait_account(
    app: &MobileApp,
    what: &str,
    mut done: impl FnMut(&AccountSnapshot) -> bool,
) -> AccountSnapshot {
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        let screen = app.account_snapshot();
        if done(&screen) {
            return screen;
        }
        assert!(Instant::now() < deadline, "{what} never showed: {screen:?}");
        let _ = app.background_refresh();
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub(crate) fn wait_sync(
    app: &MobileApp,
    what: &str,
    mut done: impl FnMut(&SyncSnapshot) -> bool,
) -> SyncSnapshot {
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        let screen = app.sync_snapshot();
        if done(&screen) {
            return screen;
        }
        assert!(Instant::now() < deadline, "{what} never showed: {screen:?}");
        let _ = app.background_refresh();
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        if done() {
            return;
        }
        assert!(Instant::now() < deadline, "{what} never happened");
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub(crate) fn set_server(app: &MobileApp, server: &TestServer) {
    app.account_action(AccountAction::SetServer {
        server: server.base.clone(),
    })
    .unwrap();
    wait_account(app, "the server address", |screen| {
        screen.server == server.base && screen.server_problem.is_none()
    });
}

pub(crate) fn begin_sign_in(app: &TestApp, server: &TestServer, account: Id) -> String {
    set_server(&app.app, server);
    app.app.account_action(AccountAction::SignIn).unwrap();
    let screen = wait_account(&app.app, "the sign-in code", |screen| {
        matches!(screen.phase, AccountPhaseSnapshot::SigningIn { .. })
    });
    let AccountPhaseSnapshot::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    assert!(
        app.platform
            .calls()
            .iter()
            .any(|call| call == &format!("open_auth_url:{}/device:noura", server.base)),
        "the browser session opened the device page: {:?}",
        app.platform.calls()
    );
    server.approve_grant(account, &user_code);
    user_code
}

pub(crate) fn signed_in_first_device(app: &TestApp, server: &TestServer, account: Id) {
    begin_sign_in(app, server, account);
    let screen = wait_account(
        &app.app,
        "the signed-in account",
        |screen| matches!(&screen.phase, AccountPhaseSnapshot::SignedIn(view) if !view.devices.is_empty()),
    );
    let AccountPhaseSnapshot::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert_eq!(view.devices.len(), 1, "{:?}", view.devices);
    assert!(view.devices[0].this_device);
    assert_eq!(view.devices[0].fingerprint.len(), 79);
    assert_eq!(view.devices[0].title, "This computer");
}

/// Starts `new` signing in and approves it from `approver`'s device list,
/// confirming the matching code on both devices.
pub(crate) fn approve_second_device(
    approver: &MobileApp,
    new: &TestApp,
    server: &TestServer,
    account: Id,
) {
    begin_sign_in(new, server, account);
    let waiting = wait_account(&new.app, "the new device waiting", |screen| {
        matches!(
            screen.phase,
            AccountPhaseSnapshot::WaitingForApproval { .. }
        )
    });
    let AccountPhaseSnapshot::WaitingForApproval { fingerprint, .. } = waiting.phase else {
        unreachable!()
    };
    assert_eq!(fingerprint.len(), 79);
    let request = wait_account(
        approver,
        "the approval request",
        |screen| matches!(&screen.phase, AccountPhaseSnapshot::SignedIn(view) if !view.requests.is_empty()),
    );
    let AccountPhaseSnapshot::SignedIn(view) = request.phase else {
        unreachable!()
    };
    assert_eq!(view.requests[0].fingerprint, fingerprint);
    approver
        .account_action(AccountAction::Approve { index: 0 })
        .unwrap();
    wait_account(
        approver,
        "the open approval",
        |screen| matches!(&screen.phase, AccountPhaseSnapshot::SignedIn(view) if view.approval.is_some()),
    );
    let new_code = wait_account(&new.app, "the approval code", |screen| {
        matches!(
            &screen.phase,
            AccountPhaseSnapshot::WaitingForApproval { code: Some(_), .. }
        )
    });
    let AccountPhaseSnapshot::WaitingForApproval {
        code: Some(code), ..
    } = new_code.phase
    else {
        unreachable!()
    };
    new.app.account_action(AccountAction::ConfirmCode).unwrap();
    wait_account(&new.app, "the confirmed code", |screen| {
        matches!(
            &screen.phase,
            AccountPhaseSnapshot::WaitingForApproval {
                confirmed: true,
                ..
            }
        )
    });
    let approver_code = wait_account(approver, "the matching approval code", |screen| {
        matches!(
            &screen.phase,
            AccountPhaseSnapshot::SignedIn(view)
                if view.approval.as_ref().and_then(|approval| approval.code.as_ref()) == Some(&code)
        )
    });
    assert!(matches!(
        approver_code.phase,
        AccountPhaseSnapshot::SignedIn(_)
    ));
    approver
        .account_action(AccountAction::ConfirmApproval)
        .unwrap();
    wait_account(approver, "the committed approval", |screen| {
        matches!(
            &screen.phase,
            AccountPhaseSnapshot::SignedIn(view)
                if view.approval.is_none() && view.requests.is_empty()
        )
    });
    let joined = wait_account(
        &new.app,
        "the second device signed in",
        |screen| matches!(&screen.phase, AccountPhaseSnapshot::SignedIn(view) if view.devices.len() == 2),
    );
    let AccountPhaseSnapshot::SignedIn(view) = joined.phase else {
        unreachable!()
    };
    assert!(view.devices.iter().any(|device| device.this_device));
    assert!(view.devices.iter().any(|device| !device.this_device));
}

pub(crate) fn signed_in_pair(server: &TestServer, account: Id) -> (TestApp, TestApp) {
    let first = TestApp::launch();
    signed_in_first_device(&first, server, account);
    let second = TestApp::launch();
    approve_second_device(&first.app, &second, server, account);
    (first, second)
}

pub(crate) fn turn_on_workspace(app: &TestApp, folder: &str) -> SyncSnapshot {
    let path = app.folder(folder);
    app.app
        .create_workspace(path.to_string_lossy().into_owned())
        .unwrap();
    app.app.sync_action(SyncAction::TurnOn).unwrap();
    wait_sync(&app.app, "sync on", |screen| screen.phase == SyncPhase::On);
    wait_sync(&app.app, "an empty upload queue", |screen| {
        screen.pending == 0
    })
}

#[test]
fn account_sign_in_approval_and_sign_out() {
    let server = TestServer::start();
    let account = server.person("ada@example.com");
    let phone = TestApp::launch();

    // Signed out shows the default server; a plain HTTP address away from
    // loopback is refused with a readable problem.
    let signed_out = phone.app.account_snapshot();
    assert!(matches!(signed_out.phase, AccountPhaseSnapshot::SignedOut));
    phone
        .app
        .account_action(AccountAction::SetServer {
            server: "http://sync.example.com".into(),
        })
        .unwrap();
    let bad = wait_account(&phone.app, "the HTTPS rule", |screen| {
        screen.server_problem.is_some()
    });
    assert!(bad.server_problem.unwrap().contains("https://"));

    signed_in_first_device(&phone, &server, account);

    // Signing out asks for confirmation and clears the account.
    phone.app.account_action(AccountAction::SignOut).unwrap();
    let confirming = wait_account(
        &phone.app,
        "the sign-out prompt",
        |screen| matches!(&screen.phase, AccountPhaseSnapshot::SignedIn(view) if view.sign_out.is_some()),
    );
    assert!(!confirming.can_retry);
    phone
        .app
        .account_action(AccountAction::CancelSignOut)
        .unwrap();
    wait_account(
        &phone.app,
        "the cancelled sign-out",
        |screen| matches!(&screen.phase, AccountPhaseSnapshot::SignedIn(view) if view.sign_out.is_none()),
    );
    phone.app.account_action(AccountAction::SignOut).unwrap();
    wait_account(
        &phone.app,
        "the sign-out prompt again",
        |screen| matches!(&screen.phase, AccountPhaseSnapshot::SignedIn(view) if view.sign_out.is_some()),
    );
    phone
        .app
        .account_action(AccountAction::ConfirmSignOut)
        .unwrap();
    wait_account(&phone.app, "the signed-out screen", |screen| {
        matches!(screen.phase, AccountPhaseSnapshot::SignedOut)
    });
}

#[test]
fn two_devices_approve_sync_encrypted_notes_attachments_and_resolve_conflicts() {
    let server = TestServer::start();
    let account = server.person("bea@example.com");
    let (laptop, phone) = signed_in_pair(&server, account);

    let laptop_folder = "Field notes";
    let laptop_ws = turn_on_workspace(&laptop, laptop_folder);
    assert_eq!(laptop_ws.phase, SyncPhase::On);
    let note = laptop
        .app
        .create_named_note(String::new(), "Plan".into(), "Initial plan\n".into())
        .unwrap();
    assert_eq!(note.relative_path, "Plan.md");

    // An attachment (binary bytes) in the synced workspace.
    let attachment = b"PNG-SECRET-PAYLOAD-0123456789";
    let laptop_root = laptop.workspace_root();
    std::fs::write(laptop_root.join("photo.png"), attachment).unwrap();
    laptop.wake();
    assert!(
        laptop
            .app
            .file_tree()
            .rows
            .iter()
            .any(|row| row.relative_path == "photo.png")
    );

    let phone_folder = phone.folder(laptop_folder);
    phone
        .app
        .open_workspace(phone_folder.to_string_lossy().into_owned())
        .unwrap();
    let options = wait_sync(&phone.app, "the account workspace option", |screen| {
        !screen.on_account.is_empty() || screen.phase == SyncPhase::On
    });
    if options.phase != SyncPhase::On {
        let workspace = options.on_account[0].workspace.clone();
        assert_eq!(options.on_account[0].name, laptop_folder);
        phone
            .app
            .sync_action(SyncAction::DownloadHere { workspace })
            .unwrap();
    }
    wait_sync(&phone.app, "sync on after download", |screen| {
        screen.phase == SyncPhase::On
    });

    // The note and attachment arrive on the phone, and the server only ever
    // stored ciphertext.
    let phone_root = PathBuf::from(phone.app.snapshot().workspace.unwrap().root);
    wait_until("the synced files arrive", || {
        let note_ok = std::fs::read_to_string(phone_root.join("Plan.md"))
            .is_ok_and(|text| text.contains("Initial plan"));
        let photo_ok =
            std::fs::read(phone_root.join("photo.png")).is_ok_and(|bytes| bytes == attachment);
        laptop.wake();
        phone.wake();
        note_ok && photo_ok
    });
    wait_until("the upload queue drains", || {
        laptop.wake();
        let a = laptop.app.sync_snapshot();
        let b = phone.app.sync_snapshot();
        a.pending == 0 && b.pending == 0
    });
    let mut stack = vec![server._dir.path().to_owned()];
    let mut saw_plaintext = false;
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(bytes) = std::fs::read(&path)
                && bytes
                    .windows(attachment.len())
                    .any(|window| window == attachment)
            {
                saw_plaintext = true;
            }
        }
    }
    assert!(
        !saw_plaintext,
        "the server stored the attachment in plaintext"
    );

    // Both devices pause, edit Plan.md with different text, and resume:
    // the phone reports a conflict with two branches.
    laptop.app.sync_action(SyncAction::Pause).unwrap();
    phone.app.sync_action(SyncAction::Pause).unwrap();
    wait_sync(&laptop.app, "laptop paused", |screen| {
        screen.phase == SyncPhase::Paused
    });
    wait_sync(&phone.app, "phone paused", |screen| {
        screen.phase == SyncPhase::Paused
    });

    let laptop_text = "---\nid: note_conflict_a\n---\n\n# Plan\n\nLaptop version\n";
    let phone_text = "---\nid: note_conflict_b\n---\n\n# Plan\n\nPhone version\n";
    std::fs::write(laptop_root.join("Plan.md"), laptop_text).unwrap();
    std::fs::write(phone_root.join("Plan.md"), phone_text).unwrap();
    laptop.wake();
    phone.wake();
    std::thread::sleep(Duration::from_millis(300));

    laptop.app.sync_action(SyncAction::Resume).unwrap();
    wait_sync(&laptop.app, "laptop resumed", |screen| {
        screen.phase == SyncPhase::On
    });
    wait_until("the laptop upload finishes", || {
        laptop.wake();
        laptop.app.sync_snapshot().pending == 0
    });

    phone.app.sync_action(SyncAction::Resume).unwrap();
    let conflict = wait_sync(&phone.app, "the conflict", |screen| {
        screen.phase == SyncPhase::On && !screen.conflicts.is_empty()
    });
    let entry = &conflict.conflicts[0];
    assert_eq!(entry.path, "Plan.md");
    assert!(entry.branches.len() >= 2, "{:?}", entry.branches);
    let keep_mine = entry
        .branches
        .iter()
        .find(|branch| branch.label.contains("this computer"))
        .expect("a local branch")
        .clone();
    phone
        .app
        .sync_action(SyncAction::Choose {
            rid: entry.rid.clone(),
            device: keep_mine.device.clone(),
            counter: keep_mine.counter,
        })
        .unwrap();
    wait_sync(&phone.app, "the resolved conflict", |screen| {
        screen.conflicts.is_empty()
    });
    wait_until("the phone keeps its version", || {
        phone.wake();
        std::fs::read_to_string(phone_root.join("Plan.md")).is_ok_and(|text| text == phone_text)
    });
    wait_until("the laptop receives the chosen version", || {
        laptop.wake();
        phone.wake();
        std::fs::read_to_string(laptop_root.join("Plan.md")).is_ok_and(|text| text == phone_text)
    });
}

fn apply_splices(text: &str, splices: &[TextSpliceSnapshot]) -> String {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    for splice in splices {
        let start = splice.start as usize;
        let removed = splice.removed as usize;
        let inserted: Vec<u16> = splice.inserted.encode_utf16().collect();
        let end = (start + removed).min(units.len());
        units.splice(start..end, inserted);
    }
    String::from_utf16_lossy(&units)
}

#[test]
fn live_text_collaboration_between_two_devices() {
    let server = TestServer::start();
    let account = server.person("cleo@example.com");
    let (laptop, phone) = signed_in_pair(&server, account);

    let folder = "Field notes";
    let laptop_folder = laptop.folder(folder);
    laptop
        .app
        .create_workspace(laptop_folder.to_string_lossy().into_owned())
        .unwrap();
    laptop
        .app
        .create_named_note(String::new(), "Plan".into(), "Start\n".into())
        .unwrap();
    laptop.wake();
    laptop.app.sync_action(SyncAction::TurnOn).unwrap();
    wait_sync(&laptop.app, "sync on", |screen| {
        screen.phase == SyncPhase::On
    });
    wait_sync(&laptop.app, "upload queue empty", |screen| {
        screen.pending == 0
    });

    let phone_folder = phone.folder(folder);
    phone
        .app
        .open_workspace(phone_folder.to_string_lossy().into_owned())
        .unwrap();
    let options = wait_sync(&phone.app, "the workspace offer", |screen| {
        !screen.on_account.is_empty() || screen.phase == SyncPhase::On
    });
    if options.phase != SyncPhase::On {
        let workspace = options.on_account[0].workspace.clone();
        phone
            .app
            .sync_action(SyncAction::DownloadHere { workspace })
            .unwrap();
    }
    wait_sync(&phone.app, "phone sync on", |screen| {
        screen.phase == SyncPhase::On
    });
    let phone_root = PathBuf::from(phone.app.snapshot().workspace.unwrap().root);
    wait_until("Plan.md arrives on the phone", || {
        phone.wake();
        laptop.wake();
        phone_root.join("Plan.md").is_file()
    });

    // Laptop opens the note, edits it, and enters text mode on the sandbox.
    let laptop_open = laptop.app.open_file("Plan.md".into(), true).unwrap();
    let laptop_tab = laptop_open.tab.expect("laptop tab").id;
    let laptop_shown = "Start from laptop\n".to_owned();
    laptop
        .app
        .edit_note(laptop_tab, laptop_shown.clone())
        .unwrap();
    let laptop_doc = wait_until_doc(&laptop.app, laptop_tab, &laptop_shown);
    assert!(!laptop_doc.rid().is_empty());

    // The edit reaches the phone's file.
    wait_until("the laptop's edit syncs", || {
        laptop.wake();
        phone.wake();
        std::fs::read_to_string(phone_root.join("Plan.md"))
            .is_ok_and(|text| text.contains("Start from laptop"))
    });
    wait_until("laptop note reports text mode", || {
        laptop.wake();
        laptop
            .app
            .note(tab_id_of(&laptop.app, "Plan.md").unwrap())
            .is_some_and(|note| note.is_text_mode)
    });

    // Phone opens the synced note and joins the same live document.
    let phone_open = phone.app.open_file("Plan.md".into(), true).unwrap();
    let phone_tab = phone_open.tab.expect("phone tab").id;
    let phone_note = phone.app.note(phone_tab).unwrap();
    assert!(
        phone_note.text.contains("Start from laptop"),
        "{}",
        phone_note.text
    );
    let phone_shown = format!("{}Phone says hi\n", phone_note.text);
    phone.app.edit_note(phone_tab, phone_shown.clone()).unwrap();
    let phone_doc = wait_until_doc(&phone.app, phone_tab, &phone_shown);

    // Laptop polls its document and sees the phone's edit arrive.
    let mut laptop_text = laptop_shown.clone();
    wait_until("the laptop receives the phone's edit", || {
        laptop.wake();
        phone.wake();
        let splices = laptop_doc.poll();
        if !splices.is_empty() {
            laptop_text = apply_splices(&laptop_text, &splices);
            laptop
                .app
                .edit_note(laptop_tab, laptop_text.clone())
                .unwrap();
        }
        laptop_text == phone_shown
    });

    // Laptop types again through its document; the phone polls it and both
    // notes' files converge.
    laptop_doc.edit(
        laptop_text.encode_utf16().count() as u32,
        0,
        "Laptop again\n".into(),
    );
    laptop_text.push_str("Laptop again\n");
    laptop
        .app
        .edit_note(laptop_tab, laptop_text.clone())
        .unwrap();
    let mut phone_text = phone_shown.clone();
    wait_until("the phone receives the laptop's next edit", || {
        laptop.wake();
        phone.wake();
        let splices = phone_doc.poll();
        if !splices.is_empty() {
            phone_text = apply_splices(&phone_text, &splices);
            phone.app.edit_note(phone_tab, phone_text.clone()).unwrap();
        }
        phone_text == laptop_text
    });
    let laptop_root = laptop.workspace_root();
    wait_until("the merged file reaches disk on both devices", || {
        laptop.wake();
        phone.wake();
        let laptop_ok = std::fs::read_to_string(laptop_root.join("Plan.md"))
            .is_ok_and(|text| text.contains("Phone says hi") && text.contains("Laptop again"));
        let phone_ok = std::fs::read_to_string(phone_root.join("Plan.md"))
            .is_ok_and(|text| text.contains("Phone says hi") && text.contains("Laptop again"));
        laptop_ok && phone_ok
    });

    // Presence: the phone's selection reaches the laptop over the encrypted
    // realtime presence channel and appears among its collaborators'
    // cursors in the note.
    phone.app.set_note_selection(phone_tab, 0, 5, true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        laptop.wake();
        phone.wake();
        let cursors = laptop.app.note_cursors(laptop_tab).unwrap();
        if let Some(cursor) = cursors.iter().find(|cursor| {
            cursor.active
                && cursor
                    .selections
                    .iter()
                    .any(|range| range.anchor == 0 && range.head == 5)
        }) {
            assert_eq!(cursor.selections.len(), 1);
            assert!(cursor.color < 8);
            assert_eq!(cursor.device.len(), 32);
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the laptop never showed the phone's cursor: {cursors:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}
fn wait_until_doc(app: &MobileApp, tab: u64, shown: &str) -> Arc<mobile_ffi::MobileTextDocument> {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match app.take_note_document(tab, shown.to_owned()) {
            Ok(Some(document)) => return document,
            Ok(None) => {}
            Err(error) => panic!("take_note_document failed: {error:?}"),
        }
        assert!(
            Instant::now() < deadline,
            "the note never entered text mode"
        );
        let _ = app.background_refresh();
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn tab_id_of(app: &MobileApp, path: &str) -> Option<u64> {
    app.tabs()
        .into_iter()
        .find(|tab| tab.relative_path.as_deref() == Some(path))
        .map(|tab| tab.id)
}

#[test]
fn delete_synced_copy_removes_remote_copy_and_keeps_local_files() {
    let server = TestServer::start();
    let account = server.person("owner@example.com");
    let phone = TestApp::launch();
    signed_in_first_device(&phone, &server, account);

    let initial = turn_on_workspace(&phone, "Garden");
    assert!(initial.can_delete_remote);
    assert!(!initial.deleted);

    let root = phone.workspace_root();
    let created = phone
        .app
        .create_named_note(String::new(), "KeepMe".into(), "Local note body".into())
        .unwrap();
    wait_sync(&phone.app, "note uploaded", |screen| {
        screen.phase == SyncPhase::On && screen.pending == 0 && screen.last_success.is_some()
    });

    phone.app.sync_action(SyncAction::DeleteSyncedCopy).unwrap();
    let deleted = wait_sync(&phone.app, "synced copy deleted", |screen| {
        screen.phase == SyncPhase::Off && screen.deleted
    });
    assert!(!deleted.can_delete_remote);
    assert!(!deleted.deleting_synced_copy);

    let note_path = root.join(created.relative_path);
    let content = std::fs::read_to_string(&note_path).expect("local file remains on disk");
    assert!(content.contains("Local note body"), "{content}");
}

/// Someone deletes the open workspace in Files, then a new folder or another
/// workspace takes its place, which they choose. It never syncs by itself,
/// also where Noura 0.8.1 or earlier synced, which didn't note which
/// workspace a folder held.
#[test]
fn a_new_workspace_where_a_synced_one_was_shares_nothing() {
    let server = TestServer::start();
    let account = server.person("ada@example.com");
    let phone = TestApp::launch();
    signed_in_first_device(&phone, &server, account);
    for (name, noted, moved_in) in [
        ("Garden", true, false),
        ("Yard", false, false),
        ("Plot", false, true),
    ] {
        turn_on_workspace(&phone, name);
        let first = phone.app.snapshot().workspace.unwrap();
        phone
            .app
            .create_named_note(String::new(), "Plan".into(), "Old words\n".into())
            .unwrap();
        wait_sync(&phone.app, "the note uploaded", |screen| {
            screen.pending == 0 && screen.last_success.is_some()
        });

        let root = PathBuf::from(&first.root);
        // In one step, since sync may be writing in `.noura`.
        let trash = tempfile::tempdir().unwrap();
        std::fs::rename(&root, trash.path().join(name)).unwrap();
        assert!(!phone.app.is_workspace_there());
        if !noted {
            phone.forget_which_workspace_synced();
        }
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("Private.md"), "# Private\n").unwrap();
        if moved_in {
            let elsewhere = tempfile::tempdir().unwrap();
            app_core::WorkspaceService::new(elsewhere.path())
                .create(&root)
                .unwrap();
            // Sync looks at the folder a few times before you do.
            let until = Instant::now() + Duration::from_secs(3);
            while Instant::now() < until {
                phone.wake();
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        assert!(!phone.app.is_workspace_there());
        let chosen = phone
            .app
            .open_chosen_folder(root.to_string_lossy().into_owned())
            .unwrap();

        let second = chosen.workspace.unwrap();
        assert_ne!(second.id, first.id, "{name}: a new workspace");
        assert!(phone.app.is_workspace_there());
        assert!(!root.join("Plan.md").exists(), "{name}: no old note");
        // The section shows the first one until sync has let go of it.
        let rests = |phase: &SyncPhase| matches!(phase, SyncPhase::Off | SyncPhase::NotConnected);
        wait_sync(&phone.app, "sync at rest", |screen| rests(&screen.phase));
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until {
            let screen = phone.app.sync_snapshot();
            assert!(rests(&screen.phase), "{name}: {screen:?}");
            phone.wake();
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!root.join("Plan.md").exists(), "{name}: nothing came down");
    }
}
