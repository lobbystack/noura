//! Deleting a workspace's synced copy and the local deleted state at seam 4:
//! the owner closes the workspace from Settings > Sync, with sync running,
//! paused or turned off; files and the journal stay; non-owners get
//! `forbidden`; failures keep sync running; turning sync on again starts a
//! new workspace and holds old restricted roots.

use crate::sync_support::{
    self, Desktop, Folder, Pair, Proxy, Server, first_desktop, pair_of_accounts_with, pair_on,
};
use app_core::account::live::{ACCOUNT_FILE, LiveAccount};
use app_core::folder_sync::{
    FolderSyncAction, FolderSyncBackend, FolderSyncPhase, FolderSyncScreen,
};
use app_core::sync::device::StoredDevice;
use app_core::sync::registry::Registry;
use app_core::sync::workspace::WorkspaceSync;
use app_core::sync::workspace::restore::Lost;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sync_protocol::codec::{Encode, Text};
use sync_protocol::messages::ErrorBody;
use sync_protocol::records::Role;
use sync_protocol::types::Id;
use sync_store_sqlite::SqliteBackend;

fn wait_folder(
    account: &LiveAccount,
    what: &str,
    done: impl Fn(&FolderSyncScreen) -> bool,
) -> FolderSyncScreen {
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(30));
    loop {
        let screen = FolderSyncBackend::screen(account);
        if done(&screen) {
            return screen;
        }
        assert!(Instant::now() < deadline, "{what} never showed: {screen:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn ready(account: &LiveAccount) -> FolderSyncScreen {
    wait_folder(account, "the running workspace", |screen| {
        screen.phase == FolderSyncPhase::On
            && screen.pending == 0
            && screen.last_success.is_some()
            && !screen.busy
    })
}

fn is_sync_temp(relative: &str) -> bool {
    relative.starts_with(".noura/sync/")
        && relative
            .rsplit('/')
            .next()
            .is_some_and(|name| name.starts_with('.'))
}

fn workspace_files(snapshot: &BTreeMap<String, Vec<u8>>) -> BTreeMap<&str, &[u8]> {
    snapshot
        .iter()
        .filter(|(path, _)| !path.starts_with(".noura/sync/"))
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect()
}

fn journal_paths(snapshot: &BTreeMap<String, Vec<u8>>) -> Vec<&str> {
    snapshot
        .iter()
        .filter(|(path, bytes)| {
            path.starts_with(".noura/sync/") && path.ends_with("/journal.json") && !bytes.is_empty()
        })
        .map(|(path, _)| path.as_str())
        .collect()
}

fn all_files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(next) = stack.pop() {
        for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let relative = path
                    .strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                // The live sync thread keeps the journal's lock file open,
                // which Windows won't let a reader share. The journal's
                // state stays in the snapshot.
                if (relative.starts_with(".noura/sync/") && relative.ends_with("/lock"))
                    || is_sync_temp(&relative)
                {
                    continue;
                }
                found.insert(relative, read_when_free(&path));
            }
        }
    }
    found
}

/// Reads a file the sync thread may still be replacing, which Windows can
/// refuse while the writer's handle is open. The retry covers that race;
/// any other error, or a lock that outlasts it, still fails the test with
/// the path named.
fn read_when_free(path: &Path) -> Vec<u8> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match std::fs::read(path) {
            Ok(bytes) => return bytes,
            Err(error)
                if matches!(error.raw_os_error(), Some(32) | Some(33))
                    && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => panic!("reading {}: {error}", path.display()),
        }
    }
}

fn internal_body() -> Vec<u8> {
    ErrorBody {
        code: Text::new("internal").unwrap(),
        message: Text::new("internal").unwrap(),
        retry_after_seconds: None,
        detail: None,
    }
    .to_bytes()
}

fn delete_path(path: &str) -> bool {
    path.strip_prefix("/v2/workspaces/")
        .is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))
}

/// Starts the live account backend for `device`'s folder `folder`, as the
/// app does, through `base`.
pub(crate) fn start_app(
    device: &Desktop,
    folder: &Folder,
    base: &str,
    original: &str,
) -> LiveAccount {
    let state = folder
        .app_data
        .path()
        .join("sync")
        .join(device.id().to_hex());
    std::fs::create_dir_all(&state).unwrap();
    std::fs::copy(
        device
            .state
            .path()
            .join(app_core::sync::account_heads::KEPT_HEADS_FILE),
        state.join(app_core::sync::account_heads::KEPT_HEADS_FILE),
    )
    .unwrap();
    std::fs::write(
        folder.app_data.path().join(ACCOUNT_FILE),
        serde_json::json!({"server": base}).to_string(),
    )
    .unwrap();
    let secrets = device.secrets.clone();
    let mut stored = StoredDevice::load(&*secrets, original)
        .unwrap()
        .expect("the device");
    stored.server = base.to_owned();
    stored.save(&*secrets).unwrap();
    let account = LiveAccount::start(
        folder.app_data.path().to_owned(),
        secrets,
        Arc::new(|_| Ok(())),
    );
    FolderSyncBackend::attach(&account, Some(folder.engine.clone()));
    account
}

struct OwnerApp {
    server: Server,
    proxy: Proxy,
    a: Folder,
    desktop: Desktop,
    b: Folder,
    sync_b: Option<WorkspaceSync>,
    workspace: Id,
}

struct OwnerSetup {
    account: LiveAccount,
    app: OwnerApp,
}

fn owner_app(pair: Pair<SqliteBackend>) -> OwnerSetup {
    let Pair {
        server,
        proxy,
        laptop,
        service,
        a,
        sync_a,
        desktop,
        b,
        sync_b,
    } = pair;
    let workspace = sync_a.workspace();
    drop(sync_a);
    drop(service);
    let account = start_app(&laptop, &a, &proxy.base, &server.base);
    OwnerSetup {
        account,
        app: OwnerApp {
            server,
            proxy,
            a,
            desktop,
            b,
            sync_b: Some(sync_b),
            workspace,
        },
    }
}

#[test]
fn delete_synced_copy_closes_the_workspace_and_keeps_the_files() {
    use app_core::folder_sync::FolderSyncAction::DeleteSyncedCopy;
    use app_core::sync::invitations::{InvitationBook, InvitationLink, NewInvitation};
    use app_core::sync::shares::{NewShare, ShareBook, snapshot_of};

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (pair, share_url, share_dir, invite_link) = runtime.block_on(async {
        let mut pair = pair_on(Server::start_with_billing().await).await;
        let workspace = pair.sync_a.workspace();
        let share_dir = tempfile::tempdir().unwrap();
        let mut share_book = ShareBook::open(share_dir.path(), pair.laptop.id()).unwrap();
        let (title, markdown) = snapshot_of("Plan", "# Plan\n");
        let created = pair
            .service
            .create_share(
                &mut share_book,
                NewShare {
                    workspace,
                    domain: pair.sync_a.domain(),
                    note: pair.sync_a.rid_at("Plan.md").unwrap(),
                    title: &title,
                    markdown: markdown.as_bytes(),
                    days: 7,
                },
            )
            .await
            .unwrap();
        let (address, _) = created.url.split_once('#').unwrap();
        let (origin, token) = address.split_once("/s/").unwrap();
        let share_url = format!("{origin}/v2/shares/{token}");
        assert_eq!(
            reqwest::get(&share_url).await.unwrap().status().as_u16(),
            200
        );
        let mut book = InvitationBook::open(pair.laptop.state.path(), pair.laptop.id()).unwrap();
        let created = pair
            .service
            .create_invitation(
                &mut book,
                NewInvitation {
                    workspace,
                    role: Role::Editor,
                    workspace_name: "Field notes",
                    inviter_name: "Ana",
                },
            )
            .await
            .unwrap();
        let invite_link = InvitationLink::parse(&created.url).unwrap();
        (pair, share_url, share_dir, invite_link)
    });
    let OwnerSetup { account, mut app } = owner_app(pair);
    let mut ben = runtime.block_on(first_desktop(&app.server, "ben@example.com"));
    ready(&account);
    let before = all_files(app.a.dir.path());
    assert!(!journal_paths(&before).is_empty());
    app.proxy.forget_recorded();
    FolderSyncBackend::act(&account, DeleteSyncedCopy);
    let screen = wait_folder(&account, "the deleted workspace", |screen| {
        screen.phase == FolderSyncPhase::Off && screen.deleted && !screen.busy
    });
    assert_eq!(screen.last_error, None);
    assert!(!screen.can_delete_remote);
    let after_delete = all_files(app.a.dir.path());
    assert_eq!(
        workspace_files(&after_delete),
        workspace_files(&before),
        "workspace files stay"
    );
    assert_eq!(
        journal_paths(&after_delete),
        journal_paths(&before),
        "journal stays"
    );

    let entry = Registry::open(app.a.app_data.path())
        .unwrap()
        .of_folder(app.a.dir.path())
        .unwrap()
        .clone();
    assert!(entry.deleted);
    assert!(!entry.on);
    assert_eq!(entry.workspace, app.workspace);

    let requests = app.proxy.requests();
    assert!(
        requests.iter().any(
            |request| request.method == "DELETE" && request.path.starts_with("/v2/workspaces/")
        ),
        "one DELETE names the workspace"
    );
    assert!(
        !requests
            .iter()
            .any(|request| request.method == "POST" && request.path == "/v2/workspaces"),
        "deleting creates no new workspace"
    );

    runtime.block_on(async {
        let listed = app
            .desktop
            .service
            .client()
            .workspaces()
            .await
            .expect("listed")
            .workspaces
            .0;
        assert!(
            listed
                .iter()
                .all(|workspace| workspace.workspace != app.workspace),
            "the account no longer lists the workspace"
        );
        let account_info = app.desktop.service.client().account().await.unwrap();
        assert!(
            account_info.workspaces.0.is_empty(),
            "the account's open owned workspaces drop it"
        );
        assert_eq!(account_info.owned_workspaces, 1, "the plan allowance stays");
        assert_eq!(
            reqwest::get(&share_url).await.unwrap().status().as_u16(),
            404
        );
        assert!(ben.service.open_invitation(&invite_link).await.is_err());
    });

    let before_b = app.b.files();
    let round = runtime.block_on(async {
        let sync_b = app.sync_b.as_mut().unwrap();
        sync_b.round(&mut app.desktop.service, 0).await
    });
    let round = round.expect("the other device's round");
    assert_eq!(round.applied, 0);
    assert_eq!(
        app.sync_b.as_ref().unwrap().restore_lost(),
        Some(&Lost::Closed)
    );
    assert_eq!(app.b.files(), before_b);

    // A second call finds the workspace already gone and keeps the deleted state.
    FolderSyncBackend::act(&account, DeleteSyncedCopy);
    let screen = wait_folder(&account, "the second delete", |screen| {
        screen.phase == FolderSyncPhase::Off && screen.deleted && !screen.busy
    });
    assert_eq!(screen.last_error, None);
    assert_eq!(all_files(app.a.dir.path()), after_delete);
    assert!(app.proxy.requests().iter().any(|request| {
        request.method == "DELETE" && request.path.starts_with("/v2/workspaces/")
    }));
    drop(share_dir);
    drop(ben);
    drop(account);
    drop(app);
    drop(runtime);
}

#[test]
fn delete_synced_copy_works_from_paused_and_turned_off_sync() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    for turned_off in [false, true] {
        let pair = runtime.block_on(async { pair_on(Server::start().await).await });
        let OwnerSetup { account, mut app } = owner_app(pair);
        ready(&account);
        if turned_off {
            FolderSyncBackend::act(&account, FolderSyncAction::TurnOff);
            let screen = wait_folder(&account, "sync off", |screen| {
                screen.phase == FolderSyncPhase::Off && !screen.busy
            });
            assert!(!screen.deleted);
            assert!(screen.can_delete_remote, "the owner may still delete");
        } else {
            FolderSyncBackend::act(&account, FolderSyncAction::Pause);
            wait_folder(&account, "paused", |screen| {
                screen.phase == FolderSyncPhase::Paused && !screen.busy
            });
        }
        let before = all_files(app.a.dir.path());
        app.proxy.forget_recorded();
        FolderSyncBackend::act(&account, FolderSyncAction::DeleteSyncedCopy);
        let screen = wait_folder(&account, "the deleted workspace", |screen| {
            screen.phase == FolderSyncPhase::Off && screen.deleted && !screen.busy
        });
        assert_eq!(screen.last_error, None);
        assert_eq!(all_files(app.a.dir.path()), before);
        let entry = Registry::open(app.a.app_data.path())
            .unwrap()
            .of_folder(app.a.dir.path())
            .unwrap()
            .clone();
        assert!(entry.deleted);
        assert!(!entry.on);
        assert!(app.proxy.requests().iter().any(|request| {
            request.method == "DELETE" && request.path.starts_with("/v2/workspaces/")
        }));
        assert!(
            !app.proxy
                .requests()
                .iter()
                .any(|request| request.method == "POST" && request.path == "/v2/workspaces"),
            "no new workspace is created"
        );
        let listed = runtime
            .block_on(app.desktop.service.client().workspaces())
            .unwrap()
            .workspaces
            .0;
        assert!(listed.iter().all(|w| w.workspace != app.workspace));
        // A relaunch keeps the deleted Off state and offers no Connect.
        FolderSyncBackend::attach(&account, Some(app.a.engine.clone()));
        let kept = wait_folder(&account, "the deleted state after relaunch", |screen| {
            screen.phase == FolderSyncPhase::Off && screen.deleted && !screen.busy
        });
        assert!(!kept.can_delete_remote);
        assert_eq!(kept.last_error, None);
        drop(account);
        drop(app);
    }
    drop(runtime);
}

#[test]
fn delete_synced_copy_is_owner_only() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async {
        let server = Server::start().await;
        pair_of_accounts_with(server, Role::Editor).await
    });
    let workspace = pair.sync_b.workspace();
    let Pair {
        server,
        proxy,
        laptop: _laptop,
        service,
        a: _a,
        sync_a,
        desktop,
        b,
        sync_b,
    } = pair;
    drop(sync_a);
    drop(service);
    drop(sync_b);
    let account = start_app(&desktop, &b, &proxy.base, &server.base);
    let screen = wait_folder(&account, "the member workspace", |screen| {
        screen.phase == FolderSyncPhase::On
            && screen.pending == 0
            && screen.last_success.is_some()
            && !screen.busy
    });
    assert!(!screen.can_delete_remote, "a member gets no delete control");
    let before_files = all_files(b.dir.path());
    let before_entry = Registry::open(b.app_data.path())
        .unwrap()
        .of_folder(b.dir.path())
        .unwrap()
        .clone();
    FolderSyncBackend::act(&account, FolderSyncAction::DeleteSyncedCopy);
    let screen = wait_folder(&account, "the owner-only refusal", |screen| {
        screen.last_error.is_some() && !screen.busy
    });
    assert_eq!(
        screen.last_error.as_deref(),
        Some("Only the workspace's owner can delete its synced copy.")
    );
    assert_eq!(screen.phase, FolderSyncPhase::On, "sync stays on");
    assert!(!screen.can_delete_remote);
    let after_refusal = all_files(b.dir.path());
    assert_eq!(
        workspace_files(&after_refusal),
        workspace_files(&before_files)
    );
    assert_eq!(journal_paths(&after_refusal), journal_paths(&before_files));
    let entry = Registry::open(b.app_data.path())
        .unwrap()
        .of_folder(b.dir.path())
        .unwrap()
        .clone();
    assert_eq!(entry.deleted, before_entry.deleted);
    assert_eq!(entry.on, before_entry.on);
    assert!(!entry.deleted);
    assert!(entry.on);

    // A stale cached owner in the Off state is refused and hidden.
    let mut registry = Registry::open(b.app_data.path()).unwrap();
    registry
        .update(&entry.server, &entry.account, &entry.workspace, |entry| {
            entry.on = false;
            entry.owner = true;
        })
        .unwrap();
    FolderSyncBackend::attach(&account, Some(b.engine.clone()));
    let screen = wait_folder(&account, "the stale owner screen", |screen| {
        screen.phase == FolderSyncPhase::Off && !screen.busy
    });
    assert!(screen.can_delete_remote);
    FolderSyncBackend::act(&account, FolderSyncAction::DeleteSyncedCopy);
    let screen = wait_folder(&account, "the stale refusal", |screen| {
        screen.last_error.is_some() && !screen.busy
    });
    assert_eq!(
        screen.last_error.as_deref(),
        Some("Only the workspace's owner can delete its synced copy.")
    );
    assert!(
        !screen.can_delete_remote,
        "the stale control hides after the refusal"
    );
    let entry = Registry::open(b.app_data.path())
        .unwrap()
        .of_folder(b.dir.path())
        .unwrap()
        .clone();
    assert!(!entry.owner);
    assert!(!entry.deleted);
    let after_stale = all_files(b.dir.path());
    assert_eq!(
        workspace_files(&after_stale),
        workspace_files(&before_files)
    );
    assert_eq!(journal_paths(&after_stale), journal_paths(&before_files));
    let _ = workspace;
    drop(account);
    drop(server);
    drop(proxy);
    drop(b);
    drop(runtime);
}

#[test]
fn a_failed_delete_keeps_syncing_and_can_be_retried() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async { pair_on(Server::start().await).await });
    let OwnerSetup { account, app } = owner_app(pair);
    ready(&account);
    let before = all_files(app.a.dir.path());

    app.proxy.forge(Box::new(|method, path| {
        (method == "DELETE" && delete_path(path)).then(|| (503, internal_body()))
    }));
    FolderSyncBackend::act(&account, FolderSyncAction::DeleteSyncedCopy);
    let screen = wait_folder(&account, "the failed delete", |screen| {
        screen.last_error.is_some() && !screen.busy
    });
    assert_eq!(
        screen.last_error.as_deref(),
        Some("Can't reach the sync server. Your synced copy wasn't deleted.")
    );
    assert_eq!(screen.phase, FolderSyncPhase::On);
    assert!(screen.can_delete_remote);
    let after_failed = all_files(app.a.dir.path());
    assert_eq!(workspace_files(&after_failed), workspace_files(&before));
    assert_eq!(journal_paths(&after_failed), journal_paths(&before));
    let entry = Registry::open(app.a.app_data.path())
        .unwrap()
        .of_folder(app.a.dir.path())
        .unwrap()
        .clone();
    assert!(!entry.deleted);
    assert!(entry.on);

    // The server commits the close but the response is lost; a retry finds
    // `not_found` and treats it as success.
    app.proxy.honest();
    app.proxy.lose(Box::new(|method, path| {
        method == "DELETE" && delete_path(path)
    }));
    FolderSyncBackend::act(&account, FolderSyncAction::DeleteSyncedCopy);
    let screen = wait_folder(&account, "the lost response", |screen| {
        screen.last_error.is_some() && !screen.busy
    });
    assert_eq!(
        screen.last_error.as_deref(),
        Some("Can't reach the sync server. Your synced copy wasn't deleted.")
    );
    assert_eq!(screen.phase, FolderSyncPhase::On);
    let entry = Registry::open(app.a.app_data.path())
        .unwrap()
        .of_folder(app.a.dir.path())
        .unwrap()
        .clone();
    assert!(!entry.deleted);
    assert!(entry.on);
    let after_lost = all_files(app.a.dir.path());
    assert_eq!(workspace_files(&after_lost), workspace_files(&before));
    assert_eq!(journal_paths(&after_lost), journal_paths(&before));

    app.proxy.honest();
    FolderSyncBackend::act(&account, FolderSyncAction::DeleteSyncedCopy);
    let screen = wait_folder(&account, "the retried delete", |screen| {
        screen.phase == FolderSyncPhase::Off && screen.deleted && !screen.busy
    });
    assert_eq!(screen.last_error, None);
    let entry = Registry::open(app.a.app_data.path())
        .unwrap()
        .of_folder(app.a.dir.path())
        .unwrap()
        .clone();
    assert!(entry.deleted);
    assert!(!entry.on);
    let after_retry = all_files(app.a.dir.path());
    assert_eq!(workspace_files(&after_retry), workspace_files(&before));
    assert_eq!(journal_paths(&after_retry), journal_paths(&before));
    drop(account);
    drop(app);
    drop(runtime);
}

#[test]
fn turning_sync_on_after_delete_starts_a_new_workspace_and_holds_old_roots() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async {
        let mut pair = pair_on(Server::start().await).await;
        pair.a.write("Plan.md", b"# Laptop\n");
        pair.b.write("Plan.md", b"# Desktop\n");
        sync_support::rounds(&mut pair).await;
        assert_eq!(pair.sync_a.status().conflicts, 1);
        pair.sync_a
            .restrict_folder(&mut pair.service, "Pay", &[])
            .await
            .expect("restricted");
        pair.a.write("Pay/March.md", b"# March\n");
        sync_support::rounds(&mut pair).await;
        pair
    });
    let old_workspace = pair.sync_a.workspace();
    let old_replica = pair
        .a
        .registry
        .of_folder(pair.a.dir.path())
        .unwrap()
        .replica;
    let OwnerSetup { account, mut app } = owner_app(pair);
    ready(&account);
    FolderSyncBackend::act(&account, FolderSyncAction::DeleteSyncedCopy);
    let screen = wait_folder(&account, "the deleted workspace", |screen| {
        screen.phase == FolderSyncPhase::Off && screen.deleted && !screen.busy
    });
    assert!(!screen.can_delete_remote);

    FolderSyncBackend::act(&account, FolderSyncAction::TurnOn);
    let screen = wait_folder(&account, "the new workspace", |screen| {
        screen.phase == FolderSyncPhase::On
            && screen.pending == 0
            && screen.archived.iter().any(|entry| entry.path == "Plan.md")
            && screen.last_success.is_some()
            && !screen.busy
    });
    assert_eq!(screen.last_error, None);
    let entry = Registry::open(app.a.app_data.path())
        .unwrap()
        .of_folder(app.a.dir.path())
        .unwrap()
        .clone();
    assert_ne!(entry.workspace, old_workspace);
    assert!(!entry.deleted);
    assert!(entry.on);
    assert_ne!(entry.replica, old_replica);
    let archive = app
        .a
        .path(&format!(".noura/sync/archive/{}", old_replica.to_hex()));
    assert!(archive.exists(), "the old journal's review store moved");
    assert!(
        archive.join("conflicts").exists() || archive.join("held").exists(),
        "the review store moved aside"
    );
    assert!(
        !archive.join(app_core::sync::journal::STATE_FILE).exists(),
        "the old journal state went with the move"
    );
    assert_eq!(app.a.files()["Plan.md"], b"# Laptop\n");
    assert_eq!(app.a.files()["Pay/March.md"], b"# March\n");
    assert!(screen.held_roots.iter().any(|root| root.folder == "Pay"));

    runtime.block_on(async {
        let closed = app.desktop.service.client().policy(old_workspace, 0).await;
        assert!(
            matches!(closed, Err(app_core::sync::SyncError::Refused { ref code, .. }) if code == "not_found"),
            "the old workspace stays closed: {closed:?}"
        );
        let opened = app.desktop.service.client().workspaces().await.unwrap();
        assert!(opened.workspaces.0.iter().all(|w| w.workspace != old_workspace));
        assert!(opened.workspaces.0.iter().any(|w| w.workspace == entry.workspace));
    });
    let (checks, mut check_sync) = runtime.block_on(sync_support::downloaded_folder(
        &mut app.desktop.service,
        entry.workspace,
        "Check",
    ));
    runtime
        .block_on(check_sync.round(&mut app.desktop.service, 0))
        .unwrap();
    assert_eq!(checks.files()["Plan.md"], b"# Laptop\n");
    assert!(
        !checks.files().contains_key("Pay/March.md"),
        "a file under an old restricted marker stays out of the new workspace domain"
    );
    drop(account);
    drop(app);
    drop(runtime);
}

#[test]
fn a_deleted_workspace_leaves_no_live_route_for_devices() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async {
        let server = Server::start().await;
        pair_of_accounts_with(server, Role::Editor).await
    });
    let workspace = pair.sync_a.workspace();
    let OwnerSetup { account, mut app } = owner_app(pair);
    ready(&account);
    let member_files = app.b.files();
    FolderSyncBackend::act(&account, FolderSyncAction::DeleteSyncedCopy);
    wait_folder(&account, "the deleted workspace", |screen| {
        screen.phase == FolderSyncPhase::Off && screen.deleted && !screen.busy
    });
    runtime.block_on(async {
        let service = &mut app.desktop.service;
        let policy = service.client().policy(workspace, 0).await;
        assert!(
            matches!(policy, Err(app_core::sync::SyncError::Refused { ref code, .. }) if code == "not_found")
        );
        let pull = service.client().pull(workspace, Vec::new(), 0).await;
        assert!(
            matches!(pull, Err(app_core::sync::SyncError::Refused { ref code, .. }) if code == "not_found")
        );
        let missing = service.client().missing_blobs(workspace).await;
        assert!(
            matches!(missing, Err(app_core::sync::SyncError::Refused { ref code, .. }) if code == "not_found")
        );
        let client = service.client();
        let live = app_core::sync::realtime::Channel::open(client, workspace).await;
        assert!(
            matches!(live, Err(app_core::sync::SyncError::Refused { ref code, .. }) if code == "not_found")
        );
    });
    let round = runtime.block_on(async {
        let sync_b = app.sync_b.as_mut().unwrap();
        sync_b.round(&mut app.desktop.service, 0).await
    });
    let round = round.expect("the member's round");
    assert_eq!(round.applied, 0);
    assert_eq!(
        app.sync_b.as_ref().unwrap().restore_lost(),
        Some(&Lost::Closed)
    );
    assert_eq!(app.b.files(), member_files);
    assert!(
        all_files(app.b.dir.path())
            .keys()
            .any(|path| path.starts_with(".noura/sync/") && path.ends_with("/journal.json")),
        "the member keeps its journal"
    );
    let screen = FolderSyncScreen::of(&app.sync_b.as_ref().unwrap().status(), false);
    let notice = screen.restore.expect("the owner-closed notice");
    assert_eq!(
        notice.line,
        "The owner closed this workspace. Your files stay on this computer."
    );
    assert!(!notice.set_up_again, "a member gets no owner-only way back");
    assert!(!screen.can_set_up_again);
    assert!(!screen.can_delete_remote);
    drop(account);
    drop(app);
    drop(runtime);
}
