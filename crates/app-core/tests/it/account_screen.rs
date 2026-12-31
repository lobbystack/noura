//! The desktop's account backend against the real server (seam 1 and
//! seam 4): you type the server address, sign in through the browser,
//! and the screens show the account's fingerprint and this device; you
//! export a kit, whose secret shows once, and the last device's sign-out
//! warns before it leaves the credential store empty.

use crate::support;
use crate::sync_support;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use app_core::account::live::{LiveAccount, UNVERIFIED_REMOVAL};
use app_core::account::{AccountAction, AccountBackend, AccountPhase, AccountScreen};
use app_core::sync::device::StoredDevice;
use app_core::sync::{KeptHeads, SyncService};
use sync_protocol::types::{from_base64url, to_base64url, to_hex};
use sync_store::{Backend as _, WriteTxn as _};
use sync_support::{
    Desktop, MemorySecrets, Pair, Proxy, Server, first_desktop, new_desktop, pair_of_accounts_on,
    pair_on, reset_devices,
};

fn wait_for(
    account: &LiveAccount,
    what: &str,
    done: impl Fn(&AccountScreen) -> bool,
) -> AccountScreen {
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(30));
    loop {
        let screen = account.screen();
        if done(&screen) {
            return screen;
        }
        assert!(Instant::now() < deadline, "{what} never showed: {screen:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_account_screens_sign_in_export_a_kit_and_sign_out() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start());
    let account_id = runtime.block_on(server.person("ada@example.com"));
    let app_data = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecrets::default());
    let opened = Arc::new(Mutex::new(Vec::new()));
    let record = opened.clone();
    let account = LiveAccount::start(
        app_data.path().to_owned(),
        secrets.clone(),
        Arc::new(move |url| {
            record.lock().unwrap().push(url.to_owned());
            Ok(())
        }),
    );

    account.act(AccountAction::SetServer("http://sync.example.com".into()));
    let screen = wait_for(&account, "the HTTPS rule", |s| s.server_problem.is_some());
    assert!(screen.server_problem.unwrap().contains("https://"));
    account.act(AccountAction::SetServer(server.base.clone()));
    wait_for(&account, "a loopback address", |s| {
        s.server == server.base && s.server_problem.is_none()
    });

    account.act(AccountAction::SignIn);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn {
        user_code,
        verification_uri,
    } = screen.phase
    else {
        unreachable!()
    };
    assert_eq!(verification_uri, format!("{}/device", server.base));
    assert_eq!(
        *opened.lock().unwrap(),
        vec![format!("{}/device", server.base)]
    );
    assert!(
        runtime
            .block_on(
                server
                    .store
                    .decide_device_grant(account_id, &user_code, true)
            )
            .unwrap()
    );
    let screen = wait_for(
        &account,
        "the signed-in account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert_eq!(view.devices.len(), 1);
    assert!(view.devices[0].this_device);
    assert_eq!(view.devices[0].fingerprint.len(), 79);
    assert!(
        std::fs::read_to_string(app_data.path().join("sync-account.json"))
            .unwrap()
            .contains(&server.base),
        "the address stays for the next launch"
    );

    let outside = tempfile::tempdir().unwrap();
    let kit = outside.path().join("Noura recovery kit.noura-kit");
    account.act(AccountAction::ExportKit(kit.clone()));
    let screen = wait_for(
        &account,
        "the kit's secret",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.kit.is_some()),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    let shown = view.kit.unwrap();
    assert_eq!(shown.path, kit);
    assert_eq!(shown.secret.len(), 39);
    account.act(AccountAction::DismissKit);
    wait_for(
        &account,
        "the secret gone",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.kit.is_none()),
    );

    account.act(AccountAction::SignOut);
    let screen = wait_for(
        &account,
        "the sign-out warning",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.sign_out.is_some()),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert!(view.sign_out.unwrap().last_device, "the last device warns");
    account.act(AccountAction::ConfirmSignOut);
    wait_for(&account, "signed out", |s| {
        matches!(s.phase, AccountPhase::SignedOut) && !s.busy
    });
    assert!(
        StoredDevice::load(&*secrets, &server.base)
            .unwrap()
            .is_none(),
        "the keys and session token left the credential store"
    );
    drop(runtime);
}

/// The files under `folder` whose bytes hold `needle`.
fn files_holding(folder: &std::path::Path, needle: &[u8], found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_holding(&path, needle, found);
        } else if std::fs::read(&path)
            .unwrap_or_default()
            .windows(needle.len())
            .any(|window| window == needle)
        {
            found.push(path);
        }
    }
}

fn holds(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// Seam 1 (§7): signing in, using a synced workspace and exporting a kit
/// leave the device's session token and both seeds, in every encoding the
/// app handles them in, and the kit's secret, out of the workspace folder
/// and its index, the app data folder, every log line and the diagnostics
/// report.
#[test]
fn the_device_secrets_reach_no_workspace_file_index_log_or_diagnostics() {
    // Every thread logs here, the app's own included.
    let log = support::logs::Capture::all();

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start());
    let account_id = runtime.block_on(server.person("ada@example.com"));
    let fixture = support::Fixture::new(&[("Note.md", b"# Note\n")]);
    let system = support::FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let mut indexes = Vec::new();
    files_holding(
        &fixture.app_data.path().join("workspaces"),
        b"SQLite format 3",
        &mut indexes,
    );
    assert!(
        indexes.iter().any(|path| path.ends_with("index.sqlite")),
        "the workspace's index is in the app data folder: {indexes:?}"
    );
    let secrets = Arc::new(MemorySecrets::default());
    let account = Arc::new(LiveAccount::start(
        fixture.app_data.path().to_owned(),
        secrets.clone(),
        Arc::new(|_| Ok(())),
    ));
    app.set_account_backend(account.clone());
    app.account_action(AccountAction::SetServer(server.base.clone()));
    wait_for(&account, "the address", |s| s.server == server.base);
    app.account_action(AccountAction::SignIn);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    wait_for(
        &account,
        "the signed-in account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );

    // The device syncs a folder in the app data folder up as a new
    // workspace, so its journal is among the files checked below.
    let credentials = StoredDevice::load(&*secrets, &server.base)
        .unwrap()
        .unwrap()
        .credentials()
        .unwrap()
        .unwrap();
    runtime.block_on(async {
        let own = Arc::new(MemorySecrets::default());
        let heads = KeptHeads::open(
            &fixture.app_data.path().join("sync-test-service"),
            account_id,
            credentials.keys.device(),
            &*own,
        )
        .unwrap();
        let mut service = SyncService::connect(&server.base, credentials.clone(), heads, own)
            .await
            .unwrap();
        let folder = fixture.app_data.path().join("sync-test-folder");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Note.md"), b"# Note\n").unwrap();
        let engine = Arc::new(
            local_core::WorkspaceEngine::create_with_app_data(&folder, fixture.app_data.path())
                .unwrap(),
        );
        let mut registry =
            app_core::sync::registry::Registry::open(&fixture.app_data.path().join("sync-test"))
                .unwrap();
        let mut sync = app_core::sync::workspace::WorkspaceSync::turn_on(
            &mut service,
            engine,
            "Garden",
            &mut registry,
        )
        .await
        .unwrap();
        sync.round(&mut service, 0).await.unwrap();
        assert_eq!(sync.status().pending, 0, "the note went up");
    });

    // A kit export, then a failed one that the backend logs.
    let outside = tempfile::tempdir().unwrap();
    let kit = outside.path().join("Noura recovery kit.noura-kit");
    app.account_action(AccountAction::ExportKit(kit.clone()));
    let screen = wait_for(
        &account,
        "the kit's secret",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.kit.is_some()),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    let kit_secret = view.kit.unwrap().secret.to_string();
    app.account_action(AccountAction::DismissKit);
    app.account_action(AccountAction::ExportKit(kit.clone()));
    wait_for(&account, "the refused export", |s| s.problem.is_some());

    app.copy_diagnostics();
    let report = system
        .calls()
        .into_iter()
        .find_map(|call| match call {
            support::Call::Copy(text) => Some(text),
            _ => None,
        })
        .expect("the diagnostics report");
    drop(app);

    let token = credentials.session_token.clone();
    let raw_token: [u8; 32] = from_base64url(&token).unwrap();
    let signing = *credentials.keys.signing().seed().expose();
    let hpke = *credentials.keys.hpke_seed().expose();
    let mut needles: Vec<(&str, Vec<u8>)> = vec![
        ("the token", token.as_bytes().to_vec()),
        ("the token's bytes", raw_token.to_vec()),
        ("the token in hex", to_hex(&raw_token).into_bytes()),
        ("the kit secret", kit_secret.as_bytes().to_vec()),
        (
            "the kit secret without spaces",
            kit_secret.replace(' ', "").into_bytes(),
        ),
    ];
    // The kit's recovery identity, and the kit file itself.
    let payload = app_core::sync::recovery::open_kit(&kit, &kit_secret).unwrap();
    let kit_signing = *payload.signing_seed.expose();
    let kit_hpke = *payload.hpke_secret.expose();
    let kit_bytes = std::fs::read(&kit).unwrap();
    needles.push(("the kit file", kit_bytes.clone()));
    needles.push((
        "the kit file's last 64 bytes",
        kit_bytes[kit_bytes.len() - 64..].to_vec(),
    ));
    for (name, seed) in [
        ("the signing seed", signing),
        ("the X-Wing seed", hpke),
        ("the kit's signing seed", kit_signing),
        ("the kit's X-Wing secret", kit_hpke),
    ] {
        needles.push((name, seed.to_vec()));
        needles.push((name, to_hex(&seed).into_bytes()));
        needles.push((name, to_base64url(&seed).into_bytes()));
    }
    let captured = log.bytes();
    assert!(!captured.is_empty(), "the backend logged its failed export");
    for (name, needle) in &needles {
        let mut found = Vec::new();
        for folder in [fixture.root.as_path(), fixture.app_data.path()] {
            files_holding(folder, needle, &mut found);
        }
        assert_eq!(
            found,
            Vec::<std::path::PathBuf>::new(),
            "{name} reached a file"
        );
        assert!(!holds(&captured, needle), "{name} reached the log");
        assert!(
            !holds(report.as_bytes(), needle),
            "{name} reached the diagnostics"
        );
    }
    drop(runtime);
}

/// A restore lost the device's session (§7, §14): on the next launch the
/// screen says so and offers to try again, and signing in again keeps the
/// same device.
#[test]
fn a_lost_session_offers_to_try_again_and_signing_in_keeps_the_device() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start());
    let account_id = runtime.block_on(server.person("cy@example.com"));
    let app_data = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecrets::default());
    let sign_in = |account: &LiveAccount| {
        account.act(AccountAction::SignIn);
        let screen = wait_for(account, "the sign-in code", |s| {
            matches!(s.phase, AccountPhase::SigningIn { .. })
        });
        let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
            unreachable!()
        };
        runtime
            .block_on(
                server
                    .store
                    .decide_device_grant(account_id, &user_code, true),
            )
            .unwrap();
        let screen = wait_for(
            account,
            "the signed-in account",
            |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
        );
        let AccountPhase::SignedIn(view) = screen.phase else {
            unreachable!()
        };
        view.devices
    };
    let account = LiveAccount::start(
        app_data.path().to_owned(),
        secrets.clone(),
        Arc::new(|_| Ok(())),
    );
    account.act(AccountAction::SetServer(server.base.clone()));
    wait_for(&account, "the address", |s| s.server == server.base);
    let before = sign_in(&account);
    account.stop();

    let device = StoredDevice::load(&*secrets, &server.base)
        .unwrap()
        .unwrap()
        .card()
        .unwrap()
        .device;
    runtime
        .block_on(server.store.backend().write(Box::new(
            move |txn: &mut sync_store_sqlite::SqliteTxn| {
                Box::pin(async move {
                    txn.delete_device_sessions(account_id, device)
                        .await
                        .map(|_| ())
                })
            },
        )))
        .unwrap();

    let account = LiveAccount::start(
        app_data.path().to_owned(),
        secrets.clone(),
        Arc::new(|_| Ok(())),
    );
    let screen = wait_for(&account, "the offer to try again", |s| s.can_retry);
    assert!(
        screen
            .problem
            .as_deref()
            .unwrap_or_default()
            .contains("session"),
        "{screen:?}"
    );
    assert!(matches!(screen.phase, AccountPhase::SignedOut));
    account.act(AccountAction::Retry);
    wait_for(&account, "the retry", |s| s.can_retry && !s.busy);

    let after = sign_in(&account);
    assert_eq!(after.len(), 1, "no new card");
    assert_eq!(after[0].fingerprint, before[0].fingerprint);
    assert!(after[0].this_device);
    drop(account);
    drop(runtime);
}

/// A server that answers `device_removed` when no link removed this
/// computer (§7): the account stays, sync stops with the failed check, and
/// the screen never says that another device removed it, whether the
/// answer names a link that removes nobody or names none. Once the server
/// answers honestly again, the device connects as before.
#[test]
fn a_forged_device_removed_answer_keeps_the_account() {
    use sync_protocol::codec::{Bytes, Encode as _, Text};
    use sync_protocol::messages::{DeviceRemovedDetail, ErrorBody, server_error_status};

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (server, proxy) = runtime.block_on(Proxy::in_front());
    let account_id = runtime.block_on(server.person("di@example.com"));
    let app_data = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecrets::default());
    let start = || {
        LiveAccount::start(
            app_data.path().to_owned(),
            secrets.clone(),
            Arc::new(|_| Ok(())),
        )
    };
    let account = start();
    account.act(AccountAction::SetServer(proxy.base.clone()));
    wait_for(&account, "the address", |s| s.server == proxy.base);
    account.act(AccountAction::SignIn);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    wait_for(
        &account,
        "the signed-in account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    let genesis = StoredDevice::load(&*secrets, &proxy.base)
        .unwrap()
        .unwrap()
        .credentials()
        .unwrap()
        .unwrap()
        .reference_head
        .genesis;
    // Every route but the chain reads, which a removed session keeps,
    // answers device_removed.
    let forge = |detail: Option<Vec<u8>>| -> sync_support::Forge {
        let body = ErrorBody {
            code: Text::new("device_removed").unwrap(),
            message: Text::new("a device removed this device").unwrap(),
            retry_after_seconds: None,
            detail: detail.map(Bytes),
        }
        .to_bytes();
        let status = server_error_status("device_removed").unwrap();
        Box::new(move |_, path| {
            (path != "/v2/accounts/chains" && path != "/v2/limits").then(|| (status, body.clone()))
        })
    };

    // The backend's next refresh meets an answer naming the genesis link,
    // which removes nobody.
    proxy.forge(forge(Some(
        DeviceRemovedDetail { genesis, seqno: 1 }.to_bytes(),
    )));
    let screen = wait_for(&account, "the failed check", |s| {
        s.problem.as_deref() == Some(UNVERIFIED_REMOVAL)
    });
    assert!(
        matches!(screen.phase, AccountPhase::SignedIn(_)),
        "{screen:?}"
    );
    account.stop();

    // On the next launch, an answer that names no link.
    proxy.forge(forge(None));
    let account = start();
    let screen = wait_for(&account, "the offer to try again", |s| s.can_retry);
    assert_eq!(screen.problem.as_deref(), Some(UNVERIFIED_REMOVAL));
    assert!(
        !matches!(screen.phase, AccountPhase::Removed { .. }),
        "{screen:?}"
    );
    assert!(
        StoredDevice::load(&*secrets, &proxy.base)
            .unwrap()
            .is_some(),
        "the device keeps its keys"
    );
    proxy.honest();
    account.act(AccountAction::Retry);
    wait_for(
        &account,
        "the account again",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    drop(account);
    drop(runtime);
}

/// Recovering through the account backend (§12): the review shows the
/// changes since the kit, the members of the workspace the kit doesn't
/// list and the devices the recovery removes, then the account signs in on
/// this computer and offers a new kit.
#[test]
fn the_recovery_review_shows_unlisted_workspaces_with_their_members() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start());
    let outside = tempfile::tempdir().unwrap();
    let kit = outside.path().join("Noura recovery kit.noura-kit");
    let (laptop, secret, later) = runtime.block_on(async {
        let mut laptop = first_desktop(&server, "dee@example.com").await;
        let mut workspace = laptop.service.create_workspace("Notes").await.unwrap();
        let export = laptop
            .service
            .export_kit(&kit, &[], std::slice::from_mut(&mut workspace))
            .await
            .unwrap();
        let later = laptop.service.create_workspace("Later").await.unwrap();
        (laptop, export.secret.to_string(), later.workspace)
    });
    let account_id = laptop.credentials.account;

    let app_data = tempfile::tempdir().unwrap();
    let account = LiveAccount::start(
        app_data.path().to_owned(),
        Arc::new(MemorySecrets::default()),
        Arc::new(|_| Ok(())),
    );
    account.act(AccountAction::SetServer(server.base.clone()));
    wait_for(&account, "the address", |s| s.server == server.base);
    account.act(AccountAction::Recover {
        path: kit.clone(),
        secret: secret.to_lowercase(),
    });
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    // The backend keeps answering while the code waits.
    account.act(AccountAction::SetServer(
        "https://elsewhere.example.com".into(),
    ));
    wait_for(&account, "an answer while the code waits", |s| {
        s.server == "https://elsewhere.example.com"
            && matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    account.act(AccountAction::SetServer(server.base.clone()));
    wait_for(&account, "the address again", |s| s.server == server.base);
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    let screen = wait_for(&account, "the review", |s| {
        matches!(s.phase, AccountPhase::Recovering(_))
    });
    let AccountPhase::Recovering(review) = screen.phase else {
        unreachable!()
    };
    let short: String = later.to_hex().chars().take(8).collect();
    assert_eq!(
        review.members,
        vec![format!(
            "Workspace {short} has these members: your account."
        )]
    );
    assert!(review.unverified.is_empty(), "{review:?}");
    assert!(
        review
            .changes
            .iter()
            .any(|c| c.contains(&format!("in workspace {short}"))),
        "{review:?}"
    );
    assert_eq!(review.devices.len(), 1);
    assert_eq!(review.devices[0].1, "Device");

    account.act(AccountAction::ConfirmRecovery);
    let screen = wait_for(
        &account,
        "the recovered account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty() && !s.busy),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert!(view.offer_kit, "the app asks for a new kit");
    assert!(view.added_members.is_empty(), "nobody joined after the kit");
    assert!(view.devices.iter().any(|d| d.this_device && !d.removed));
    drop(account);
    drop(laptop);
    drop(runtime);
}

/// A network failure during the signed-in account's periodic refresh
/// leaves a problem for you to read, and the next refresh that reaches the
/// server clears it without any action.
#[test]
fn a_transient_network_problem_clears_on_the_next_refresh() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (server, proxy) = runtime.block_on(Proxy::in_front());
    let account_id = runtime.block_on(server.person("ivy@example.com"));
    let (account, user_code, _app_data) = signing_in(&proxy);
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    wait_for(
        &account,
        "the signed-in account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );

    proxy.forge(Box::new(|_, path| {
        (path == "/v2/devices").then(|| (502, b"bad gateway".to_vec()))
    }));
    account.refresh_now();
    let screen = wait_for(&account, "the network problem", |s| {
        s.problem
            .as_deref()
            .is_some_and(|p| p.contains("can't be reached"))
    });
    assert!(
        matches!(&screen.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
        "the account stays shown: {screen:?}"
    );

    proxy.honest();
    account.refresh_now();
    let screen = wait_for(&account, "the problem to clear", |s| s.problem.is_none());
    assert!(
        matches!(&screen.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
        "{screen:?}"
    );
    drop(account);
    drop(runtime);
}

/// A server that can't be reached for a while leaves the browser sign-in
/// waiting, and it signs in once the server answers again; a confirmed
/// approval that fails to commit leaves the screen, since confirming
/// spent its offer (§7, §10).
#[test]
fn a_sign_in_outlasts_an_unreachable_server_and_a_failed_approval_leaves_the_screen() {
    use sync_protocol::codec::{Encode as _, Text};
    use sync_protocol::messages::{ErrorBody, server_error_status};

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (server, proxy) = runtime.block_on(Proxy::in_front());
    let account_id = runtime.block_on(server.person("flo@example.com"));
    let app_data = tempfile::tempdir().unwrap();
    let account = LiveAccount::start(
        app_data.path().to_owned(),
        Arc::new(MemorySecrets::default()),
        Arc::new(|_| Ok(())),
    );
    account.act(AccountAction::SetServer(proxy.base.clone()));
    wait_for(&account, "the address", |s| s.server == proxy.base);
    account.act(AccountAction::SignIn);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    // A gateway that answers outside the protocol.
    proxy.forge(Box::new(|_, path| {
        (path == "/v2/device/token").then(|| (502, b"bad gateway".to_vec()))
    }));
    let screen = wait_for(&account, "the unreachable server", |s| {
        s.problem
            .as_deref()
            .is_some_and(|p| p.contains("can't be reached"))
    });
    assert!(
        matches!(screen.phase, AccountPhase::SigningIn { .. }),
        "{screen:?}"
    );
    proxy.honest();
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    let screen = wait_for(
        &account,
        "the signed-in account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    assert_eq!(screen.problem, None, "the problem went with the outage");

    let mut phone = runtime.block_on(new_desktop(&server, account_id, &server.base));
    wait_for(
        &account,
        "the request",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.requests.len() == 1),
    );
    account.act(AccountAction::Approve(0));
    wait_for(
        &account,
        "the open approval",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.approval.is_some()),
    );
    runtime.block_on(phone.candidate.poll()).unwrap();
    wait_for(&account, "the approval code", |s| {
        matches!(&s.phase, AccountPhase::SignedIn(view)
            if view.approval.as_ref().is_some_and(|a| a.code.is_some()))
    });
    let body = ErrorBody {
        code: Text::new("internal").unwrap(),
        message: Text::new("the database failed").unwrap(),
        retry_after_seconds: None,
        detail: None,
    }
    .to_bytes();
    let status = server_error_status("internal").unwrap();
    proxy.forge(Box::new(move |method, path| {
        (method == "POST" && path == "/v2/accounts/chain").then(|| (status, body.clone()))
    }));
    account.act(AccountAction::ConfirmApproval);
    let screen = wait_for(&account, "the failed approval", |s| s.problem.is_some());
    assert!(
        matches!(&screen.phase, AccountPhase::SignedIn(view) if view.approval.is_none()),
        "{screen:?}"
    );
    proxy.honest();
    drop(account);
    drop(runtime);
}

/// An approval nobody confirms within 10 minutes ends on the approving
/// device too, which then takes the next request (§10).
#[test]
fn an_approval_that_expires_ends_and_the_next_request_can_be_approved() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start());
    let account_id = runtime.block_on(server.person("eve@example.com"));
    let app_data = tempfile::tempdir().unwrap();
    let account = LiveAccount::start(
        app_data.path().to_owned(),
        Arc::new(MemorySecrets::default()),
        Arc::new(|_| Ok(())),
    );
    account.act(AccountAction::SetServer(server.base.clone()));
    wait_for(&account, "the address", |s| s.server == server.base);
    account.act(AccountAction::SignIn);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    wait_for(
        &account,
        "the signed-in account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    let requested = |s: &AccountScreen| matches!(&s.phase, AccountPhase::SignedIn(view) if view.requests.len() == 1 && view.approval.is_none());
    let _first = runtime.block_on(new_desktop(&server, account_id, &server.base));
    wait_for(&account, "the first request", requested);
    account.act(AccountAction::Approve(0));
    wait_for(
        &account,
        "the open approval",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.approval.is_some()),
    );

    server.store.clock().advance(Duration::from_secs(601));
    let screen = wait_for(&account, "the ended approval", |s| {
        s.problem.is_some()
            && matches!(&s.phase, AccountPhase::SignedIn(view) if view.approval.is_none())
    });
    assert!(
        screen.problem.unwrap().contains("10 minutes"),
        "the approval says why it stopped"
    );

    let second = runtime.block_on(new_desktop(&server, account_id, &server.base));
    let shown = app_core::account::fingerprint(&second.candidate.fingerprint());
    wait_for(&account, "the second request", |s| {
        matches!(&s.phase, AccountPhase::SignedIn(view)
            if view.requests.len() == 1 && view.requests[0].fingerprint == shown)
    });
    account.act(AccountAction::Approve(0));
    let screen = wait_for(
        &account,
        "the second approval",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.approval.is_some()),
    );
    assert_eq!(screen.problem, None, "the device took the new request");
    drop(account);
    drop(runtime);
}

/// While a synced workspace's pull waits up to 25 seconds for new records
/// (§15), what you do in the Workspace sync section still takes effect at
/// once: the message ends the wait.
#[test]
fn a_waiting_pull_doesnt_hold_up_what_you_do() {
    use app_core::folder_sync::{FolderSyncAction, FolderSyncBackend, FolderSyncPhase};

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start());
    let account_id = runtime.block_on(server.person("di@example.com"));
    let app_data = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecrets::default());
    let account = LiveAccount::start(
        app_data.path().to_owned(),
        secrets.clone(),
        Arc::new(|_| Ok(())),
    );
    AccountBackend::act(&account, AccountAction::SetServer(server.base.clone()));
    wait_for(&account, "the address", |s| s.server == server.base);
    AccountBackend::act(&account, AccountAction::SignIn);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    wait_for(
        &account,
        "the signed-in account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );

    let folder = sync_support::Folder::new("Garden");
    folder.write("Note.md", b"# Note\n");
    FolderSyncBackend::attach(&account, Some(folder.engine.clone()));
    let wait_folder =
        |what: &str, done: &dyn Fn(&app_core::folder_sync::FolderSyncScreen) -> bool| {
            let started = Instant::now();
            loop {
                let screen = FolderSyncBackend::screen(&account);
                if done(&screen) {
                    return started.elapsed();
                }
                assert!(
                    started.elapsed() < app_core::patience(Duration::from_secs(30)),
                    "{what} never showed: {screen:?}"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
        };
    FolderSyncBackend::act(&account, FolderSyncAction::TurnOn);
    wait_folder("sync on", &|s| {
        s.phase == FolderSyncPhase::On && s.pending == 0 && !s.busy
    });
    // The next rounds' pulls wait for the server, which has nothing new.
    std::thread::sleep(Duration::from_secs(5));
    FolderSyncBackend::act(&account, FolderSyncAction::Pause);
    let took = wait_folder("the pause", &|s| s.phase == FolderSyncPhase::Paused);
    assert!(
        took < app_core::patience(Duration::from_secs(5)),
        "the pause waited for the pull: {took:?}"
    );
    drop(account);
    drop(runtime);
}

/// Reset devices through the real backend: a wrong code stays put, the
/// right one starts a new chain and shows the new fingerprint.
/// A recovery with a kit whose account head a restore lost offers Reset
/// devices, through the real backend (§14).
#[test]
fn a_kit_the_server_lost_offers_reset_devices() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let path = outside.path().join("kit");
    let (server, proxy) = runtime.block_on(Proxy::in_front());
    let (restored, account_id, secret) = runtime.block_on(async {
        let mut laptop = first_desktop(&server, "dee@example.com").await;
        let mut workspace = laptop.service.create_workspace("Notes").await.unwrap();
        let copy = server.backup("before.sqlite3").await;
        let export = laptop
            .service
            .export_kit(&path, &[], std::slice::from_mut(&mut workspace))
            .await
            .unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
        (
            server.restore_behind(&copy, &proxy).await,
            laptop.credentials.account,
            export.secret.to_string(),
        )
    });

    let app_data = tempfile::tempdir().unwrap();
    let account = LiveAccount::start(
        app_data.path().to_owned(),
        Arc::new(MemorySecrets::default()),
        Arc::new(|_| Ok(())),
    );
    account.act(AccountAction::SetServer(proxy.base.clone()));
    wait_for(&account, "the address", |s| s.server == proxy.base);
    let grant = |account: &LiveAccount| {
        let screen = wait_for(account, "the sign-in code", |s| {
            matches!(s.phase, AccountPhase::SigningIn { .. })
        });
        let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
            unreachable!()
        };
        runtime
            .block_on(
                restored
                    .store
                    .decide_device_grant(account_id, &user_code, true),
            )
            .unwrap();
    };
    account.act(AccountAction::Recover { path, secret });
    grant(&account);
    wait_for(&account, "the way back", |s| {
        matches!(s.phase, AccountPhase::KitLost)
    });
    account.act(AccountAction::StartReset);
    grant(&account);
    wait_for(&account, "the code field", |s| {
        matches!(s.phase, AccountPhase::ResetCode)
    });
}

#[test]
fn reset_devices_starts_a_new_chain_from_the_emailed_code() {
    use app_core::sync::device::{Joined, join};

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start());
    let account_id = runtime.block_on(server.person("ada@example.com"));
    // Another device, gone now, started the chain.
    runtime.block_on(async {
        let signed_in = server.sign_in(account_id, &server.base).await;
        let secrets = MemorySecrets::default();
        assert!(matches!(
            join(&signed_in, &secrets).await.expect("joined"),
            Joined::First(_)
        ));
    });
    let app_data = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecrets::default());
    let opened = Arc::new(Mutex::new(Vec::new()));
    let record = opened.clone();
    let account = LiveAccount::start(
        app_data.path().to_owned(),
        secrets.clone(),
        Arc::new(move |url| {
            record.lock().unwrap().push(url.to_owned());
            Ok(())
        }),
    );
    account.act(AccountAction::SetServer(server.base.clone()));
    wait_for(&account, "the address", |s| s.server == server.base);
    account.act(AccountAction::StartReset);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    assert!(
        runtime
            .block_on(
                server
                    .store
                    .decide_device_grant(account_id, &user_code, true)
            )
            .unwrap()
    );
    wait_for(&account, "the code field", |s| {
        matches!(s.phase, AccountPhase::ResetCode)
    });
    let code = server
        .mail
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|text: &String| text.split_whitespace().nth(5).map(str::to_owned))
        .expect("the code's mail");
    account.act(AccountAction::ConfirmReset("WRONGONE".into()));
    let screen = wait_for(&account, "the refusal", |s| s.problem.is_some());
    assert!(matches!(screen.phase, AccountPhase::ResetCode));
    account.act(AccountAction::ConfirmReset(
        code.trim_end_matches('.').to_owned(),
    ));
    let screen = wait_for(
        &account,
        "the new chain",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.reset_fingerprint.is_some()),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert!(view.offer_kit);
}

/// The owner's computer of `pair` as the app runs it: the account backend
/// over the device, its kept heads and its folder's journal. The owner's
/// sync and service end here.
fn owner_app(pair: Pair<sync_store_sqlite::SqliteBackend>) -> (LiveAccount, OwnerApp) {
    let base = pair.server.base.clone();
    owner_app_at(pair, &base)
}

/// [`owner_app`], with the app talking to `base`.
fn owner_app_at(
    pair: Pair<sync_store_sqlite::SqliteBackend>,
    base: &str,
) -> (LiveAccount, OwnerApp) {
    let (account, app) = start_owner_app(pair, base);
    wait_for(
        &account,
        "the signed-in account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    (account, app)
}

/// [`owner_app_at`], before the account connects.
fn start_owner_app(
    pair: Pair<sync_store_sqlite::SqliteBackend>,
    base: &str,
) -> (LiveAccount, OwnerApp) {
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
    let state = a.app_data.path().join("sync").join(laptop.id().to_hex());
    std::fs::create_dir_all(&state).unwrap();
    std::fs::copy(
        laptop
            .state
            .path()
            .join(app_core::sync::account_heads::KEPT_HEADS_FILE),
        state.join(app_core::sync::account_heads::KEPT_HEADS_FILE),
    )
    .unwrap();
    std::fs::write(
        a.app_data
            .path()
            .join(app_core::account::live::ACCOUNT_FILE),
        serde_json::json!({"server": base}).to_string(),
    )
    .unwrap();
    let secrets = laptop.secrets.clone();
    let mut stored = StoredDevice::load(&*secrets, &server.base)
        .unwrap()
        .expect("the laptop's device");
    stored.server = base.to_owned();
    stored.save(&*secrets).unwrap();
    let account = LiveAccount::start(a.app_data.path().to_owned(), secrets, Arc::new(|_| Ok(())));
    app_core::folder_sync::FolderSyncBackend::attach(&account, Some(a.engine.clone()));
    (
        account,
        OwnerApp {
            server,
            proxy,
            laptop,
            a,
            desktop,
            b,
            sync_b,
            workspace,
        },
    )
}

struct OwnerApp {
    server: Server,
    proxy: Proxy,
    laptop: Desktop,
    a: sync_support::Folder,
    desktop: Desktop,
    b: sync_support::Folder,
    sync_b: app_core::sync::workspace::WorkspaceSync,
    workspace: sync_protocol::types::Id,
}

/// The Plan group shows only on a server that sells plans. A server
/// older than plans answers `GET /v2/account` with `not_found`, as its
/// fallback route does: the account screen then shows no Plan group and
/// no problem, and the app logs nothing about it above debug, since an
/// app released before its server must keep working with it.
#[test]
fn an_older_server_shows_no_plan_and_no_problem() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair =
        runtime.block_on(async { pair_of_accounts_on(Server::start_with_billing().await).await });
    let base = pair.proxy.base.clone();
    let (account, app) = owner_app_at(pair, &base);
    let screen = wait_for(
        &account,
        "the plan",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.plan.is_some()),
    );
    let AccountPhase::SignedIn(view) = &screen.phase else {
        unreachable!()
    };
    assert_eq!(
        view.plan.as_ref().map(|plan| plan.plan.as_str()),
        Some("free")
    );

    let log = support::logs::Capture::of(
        "app_core=info"
            .parse::<tracing_subscriber::filter::Targets>()
            .expect("targets"),
    );
    app.proxy.forge(Box::new(|method, path| {
        (method == "GET" && path == "/v2/account").then(|| (404, sync_support::not_found_body()))
    }));
    // The account refreshes on a tick between pulls. A message ends a
    // pull's wait, and a pause longer than a tick lets the tick come.
    let started = Instant::now();
    let screen = loop {
        let screen = AccountBackend::screen(&account);
        if matches!(&screen.phase, AccountPhase::SignedIn(view) if view.plan.is_none()) {
            break screen;
        }
        assert!(
            started.elapsed() < Duration::from_secs(45),
            "the plan never went: {screen:?}"
        );
        app_core::folder_sync::FolderSyncBackend::act(
            &account,
            app_core::folder_sync::FolderSyncAction::DismissRestore,
        );
        std::thread::sleep(Duration::from_secs(3));
    };
    assert_eq!(screen.problem, None);
    assert!(
        matches!(&screen.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
        "the rest of the account still shows: {screen:?}"
    );
    let logged = log.text();
    assert!(
        !logged.contains("not_found") && !logged.contains("/v2/account"),
        "{logged}"
    );
    drop(account);
    drop(app);
    drop(runtime);
}

/// A member resets and nobody asked this device to accept it yet: the
/// account screens show the changed devices so an owner or admin can
/// accept the reset after comparing the code.
#[test]
fn the_account_backend_shows_a_members_reset_without_a_request() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async { pair_of_accounts_on(Server::start().await).await });
    let member = pair.desktop.credentials.account;
    let (account, app) = owner_app(pair);
    let (_new, _done) = runtime.block_on(reset_devices(
        &app.server,
        member,
        Arc::new(MemorySecrets::default()),
    ));
    // The device list comes up between pulls, and a message ends a pull's
    // wait.
    let started = Instant::now();
    loop {
        let screen = AccountBackend::screen(&account);
        let shows = matches!(&screen.phase, AccountPhase::SignedIn(view) if view
            .alerts
            .iter()
            .any(|a| a.text.contains("changed") && a.text.contains("accepts the reset")));
        if shows {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(45),
            "the alert never showed: {screen:?}"
        );
        app_core::folder_sync::FolderSyncBackend::act(
            &account,
            app_core::folder_sync::FolderSyncAction::DismissRestore,
        );
        std::thread::sleep(Duration::from_secs(3));
    }
    drop(account);
    drop(app);
    drop(runtime);
}

/// The whole path of a lost secret in the app: the server at the same
/// address is a fresh one, sync stops at `unauthorized`, signing in gives
/// a new account and new keys, the section says the server lost the account,
/// and Set up sync again turns the folder on as a new workspace (§14).
#[test]
fn the_app_turns_a_folder_on_after_the_server_lost_its_secret() {
    use app_core::folder_sync::{FolderSyncAction, FolderSyncBackend, FolderSyncPhase};
    use app_core::sync::device::StoredDevice;

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async { pair_of_accounts_on(Server::start().await).await });
    let base = pair.proxy.base.clone();
    let old_account = pair.laptop.credentials.account;
    let (account, app) = owner_app_at(pair, &base);
    let files = app.a.files();
    let fresh = runtime.block_on(Server::fresh_behind(&app.proxy));
    let new_account = runtime.block_on(fresh.person("ana@example.com"));
    assert_ne!(new_account, old_account);

    // The lost session ends first, or the code goes away with it.
    wait_for(&account, "the offer to sign in", |s| {
        matches!(s.phase, AccountPhase::SignedOut)
            && s.problem.as_deref().is_some_and(|p| p.contains("session"))
    });
    AccountBackend::act(&account, AccountAction::SignIn);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    assert!(
        runtime
            .block_on(
                fresh
                    .store
                    .decide_device_grant(new_account, &user_code, true)
            )
            .unwrap()
    );
    let started = Instant::now();
    let screen = loop {
        let screen = FolderSyncBackend::screen(&account);
        if screen.phase == FolderSyncPhase::AccountLost {
            break screen;
        }
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the stop never showed: {screen:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    let notice = screen.restore.expect("a notice");
    assert!(notice.set_up_again);
    assert!(notice.line.contains("lost your account"), "{}", notice.line);
    let stored = StoredDevice::load(&*app.laptop.secrets, &base)
        .unwrap()
        .expect("the new device");
    assert_eq!(stored.account, new_account);

    FolderSyncBackend::act(&account, FolderSyncAction::SetUpAgain);
    let started = Instant::now();
    loop {
        let screen = FolderSyncBackend::screen(&account);
        if screen.phase == FolderSyncPhase::On && screen.pending == 0 && !screen.busy {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the folder never synced: {screen:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(app.a.files(), files);
    drop(account);
    drop(app);
    drop(fresh);
    drop(runtime);
}

/// The live path of an `accept_reset` (§7, §10): a member's reset request
/// shows on the owner's screen with the alert, Accept shows the approval
/// code once the other device answers, and Codes match commits the change,
/// which the reset device verifies.
#[test]
fn the_account_backend_accepts_a_members_reset() {
    use app_core::sync::approval::CandidateStep;

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async { pair_of_accounts_on(Server::start().await).await });
    let member_account = pair.desktop.credentials.account;
    let (account, app) = owner_app(pair);

    let secrets = Arc::new(MemorySecrets::default());
    let (mut member, _) = runtime.block_on(reset_devices(&app.server, member_account, secrets));
    let mut candidate = runtime
        .block_on(member.service.request_reset_approval(app.workspace))
        .expect("the request");

    // The device list comes up between pulls, and a message ends a pull's
    // wait.
    let started = Instant::now();
    let screen = loop {
        let screen = AccountBackend::screen(&account);
        if matches!(&screen.phase, AccountPhase::SignedIn(view) if view.reset_requests.len() == 1) {
            break screen;
        }
        assert!(
            started.elapsed() < Duration::from_secs(45),
            "the request never showed: {screen:?}"
        );
        app_core::folder_sync::FolderSyncBackend::act(
            &account,
            app_core::folder_sync::FolderSyncAction::DismissRestore,
        );
        std::thread::sleep(Duration::from_secs(3));
    };
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert!(
        view.alerts.iter().any(|a| a.text.contains("changed")),
        "{:?}",
        view.alerts
    );
    AccountBackend::act(&account, AccountAction::AcceptReset(0));
    wait_for(
        &account,
        "the acceptance",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.reset_approval.is_some()),
    );
    let CandidateStep::Code(shown) = runtime
        .block_on(member.service.poll_invited(&mut candidate))
        .expect("polled")
    else {
        panic!("a code");
    };
    wait_for(&account, "the code", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.reset_approval.as_ref().and_then(|a| a.code.as_ref()) == Some(&shown)
        )
    });
    candidate.confirm();
    AccountBackend::act(&account, AccountAction::ConfirmAcceptReset);
    wait_for(
        &account,
        "the commit",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.reset_approval.is_none()),
    );
    let started = Instant::now();
    while !runtime
        .block_on(member.service.join_invited(&candidate))
        .unwrap_or(false)
    {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "never accepted"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(account);
    drop(app);
    drop(runtime);
}

/// A lost link of your own chain stops every workspace, so a restart can't
/// lean on a folder for the way back: the screens offer Reset devices with
/// none open (§14).
#[test]
fn a_restart_after_a_lost_link_of_your_chain_offers_reset_devices() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut pair = runtime.block_on(async { pair_of_accounts_on(Server::start().await).await });
    let copy = runtime.block_on(pair.server.backup("before.sqlite3"));
    let _third = runtime.block_on(sync_support::approve(
        &pair.server,
        &mut pair.laptop,
        std::slice::from_mut(pair.sync_a.remote_mut().unwrap()),
    ));
    let base = pair.proxy.base.clone();
    let (account, app) = owner_app_at(pair, &base);
    drop(account);
    let restored = runtime.block_on(app.server.put_back(&copy, true));
    app.proxy.retarget(&restored.base);

    let account = LiveAccount::start(
        app.a.app_data.path().to_owned(),
        app.laptop.secrets.clone(),
        Arc::new(|_| Ok(())),
    );
    wait_for(&account, "the way back", |s| {
        matches!(s.phase, AccountPhase::ChainStopped)
    });
    // The server's device page names its own address, not the proxy's.
    AccountBackend::act(&account, AccountAction::SetServer(restored.base.clone()));
    AccountBackend::act(&account, AccountAction::StartReset);
    wait_for(&account, "the sign-in", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    drop(account);
    drop(app);
    drop(restored);
    drop(runtime);
}

/// An offer that lapses ends the acceptance on the accepting device, and
/// nothing behind it in the poll waits for you to cancel.
#[test]
fn an_expired_reset_acceptance_ends_on_its_own() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async { pair_of_accounts_on(Server::start().await).await });
    let member_account = pair.desktop.credentials.account;
    let base = pair.proxy.base.clone();
    let (account, app) = owner_app_at(pair, &base);
    let (mut member, _) = runtime.block_on(reset_devices(
        &app.server,
        member_account,
        Arc::new(MemorySecrets::default()),
    ));
    runtime
        .block_on(member.service.request_reset_approval(app.workspace))
        .expect("the request");
    let started = Instant::now();
    loop {
        let screen = AccountBackend::screen(&account);
        if matches!(&screen.phase, AccountPhase::SignedIn(view) if view.reset_requests.len() == 1) {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(45),
            "the request never showed: {screen:?}"
        );
        app_core::folder_sync::FolderSyncBackend::act(
            &account,
            app_core::folder_sync::FolderSyncAction::DismissRestore,
        );
        std::thread::sleep(Duration::from_secs(3));
    }
    AccountBackend::act(&account, AccountAction::AcceptReset(0));
    wait_for(
        &account,
        "the acceptance",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.reset_approval.is_some()),
    );
    app.proxy.forge(Box::new(|_, path| {
        path.ends_with("/reveal").then(|| {
            let body = sync_protocol::messages::ErrorBody {
                code: sync_protocol::codec::Text::new("offer_expired").unwrap(),
                message: sync_protocol::codec::Text::new("the offer expired").unwrap(),
                retry_after_seconds: None,
                detail: None,
            };
            (410, sync_protocol::codec::Encode::to_bytes(&body))
        })
    }));
    wait_for(
        &account,
        "the end of the acceptance",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.reset_approval.is_none()),
    );
    drop(account);
    drop(app);
    drop(runtime);
}

/// A restore stops the workspace for a member's chain. The account backend
/// keeps out of it: a relaunch judges no chain there, so the stop stays one
/// that an `accept_reset` ends (§14).
#[test]
fn a_stopped_workspace_stays_out_of_the_account_backend() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut pair = runtime.block_on(async { pair_of_accounts_on(Server::start().await).await });
    let member = pair.desktop.credentials.account;
    let copy = runtime.block_on(pair.server.backup("before.sqlite3"));
    let _third = runtime.block_on(sync_support::approve(
        &pair.server,
        &mut pair.desktop,
        &mut [],
    ));
    let genesis = pair.desktop.credentials.reference_head.genesis;
    runtime
        .block_on(pair.service.follow_account(member, genesis))
        .expect("the owner keeps the head");
    let base = pair.proxy.base.clone();
    let (account, app) = owner_app_at(pair, &base);
    let restored = runtime.block_on(app.server.put_back(&copy, true));
    app.proxy.retarget(&restored.base);

    wait_for_folder(&account, "the stop", |s| s.restore.is_some());
    // A relaunch opens the workspaces before any folder.
    account.stop();
    let account = LiveAccount::start(
        app.a.app_data.path().to_owned(),
        app.laptop.secrets.clone(),
        Arc::new(|_| Ok(())),
    );
    wait_for(
        &account,
        "the account after the relaunch",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    drop(account);
    let device = app.laptop.id();
    let state = app.a.app_data.path().join("sync").join(device.to_hex());
    let heads = KeptHeads::open(
        &state,
        app.laptop.credentials.account,
        device,
        &*app.laptop.secrets,
    )
    .expect("the heads open");
    assert_eq!(heads.stopped([member]), None, "no lasting refusal");
    drop(app);
    drop(restored);
    drop(runtime);
}

/// A server restore landing mid-`open_workspace` (after `own_chain` read the
/// old generation and before `policy_changes` reads the new one) reports
/// `sync_restore_generation` instead of judging a member's shortened chain
/// as `sync_account_forked` (§14).
#[test]
fn a_restore_mid_policy_verification_records_no_fork_refusal() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut pair = runtime.block_on(async { pair_of_accounts_on(Server::start().await).await });
    let workspace = pair.sync_a.workspace();
    let member = pair.desktop.credentials.account;
    let copy = runtime.block_on(pair.server.backup("before.sqlite3"));
    let _third = runtime.block_on(sync_support::approve(
        &pair.server,
        &mut pair.desktop,
        &mut [],
    ));
    let genesis = pair.desktop.credentials.reference_head.genesis;
    runtime
        .block_on(pair.service.follow_account(member, genesis))
        .expect("the owner keeps the head");
    let restored = runtime.block_on(pair.server.put_back(&copy, true));

    // Hold the initial `own_chain` request so it still completes against the
    // pre-restore server while the very next request (`policy_changes`) hits
    // the restored server with the higher restore generation.
    let (arrived, release) = pair.proxy.hold("/accounts/chains");
    let result = runtime.block_on(async {
        let switch = async {
            arrived.notified().await;
            pair.proxy.retarget(&restored.base);
            release.notify_one();
        };
        let (result, ()) = tokio::join!(pair.service.open_workspace(workspace), switch);
        result
    });
    let outcome = result.map(|_| ());
    assert!(
        matches!(
            outcome,
            Err(app_core::sync::SyncError::Check("sync_restore_generation"))
        ),
        "expected sync_restore_generation, got {outcome:?}"
    );
    assert_eq!(
        pair.service.kept_heads().stopped([member]),
        None,
        "a restore mid-verification must not record a lasting refusal"
    );
    // Even once the client already knows the newer restore generation,
    // opening the held workspace must still report sync_restore_generation
    // rather than recording sync_account_forked.
    let again = runtime
        .block_on(pair.service.open_workspace(workspace))
        .map(|_| ());
    assert!(
        matches!(
            again,
            Err(app_core::sync::SyncError::Check("sync_restore_generation"))
        ),
        "expected sync_restore_generation on held workspace, got {again:?}"
    );
    assert_eq!(
        pair.service.kept_heads().stopped([member]),
        None,
        "a held workspace must never record a lasting refusal"
    );
    drop(restored);
    drop(pair);
    drop(runtime);
}

/// A computer on the retired chain (§7 step 3): the next read shows that
/// the account's devices were reset with the new fingerprint, it signs in
/// as a new device, the reset device approves it, and it signs in again
/// with new keys.
#[test]
fn a_retired_computer_comes_back_through_the_new_chain() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async { pair_of_accounts_on(Server::start().await).await });
    let (account, app) = owner_app(pair);
    let owner = app.laptop.credentials.account;
    let old = app.laptop.id();

    let (mut card, done) = runtime.block_on(reset_devices(
        &app.server,
        owner,
        Arc::new(MemorySecrets::default()),
    ));
    let screen = wait_for(&account, "the retired screen", |s| {
        matches!(s.phase, AccountPhase::Retired { .. })
    });
    let AccountPhase::Retired { fingerprint } = screen.phase else {
        unreachable!()
    };
    assert!(!fingerprint.is_empty());
    drop(done);

    AccountBackend::act(&account, AccountAction::SignIn);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    runtime
        .block_on(
            app.server
                .store
                .decide_device_grant(owner, &user_code, true),
        )
        .unwrap();
    let waiting = wait_for(&account, "the approval", |s| {
        matches!(s.phase, AccountPhase::WaitingForApproval { .. })
    });
    let AccountPhase::WaitingForApproval { fingerprint, .. } = waiting.phase else {
        unreachable!()
    };
    // The request lapses with nobody looking, and the device posts a fresh
    // one by itself.
    let first = runtime
        .block_on(card.service.pending_devices())
        .expect("listed")[0]
        .commit;
    app.server.store.clock().advance(Duration::from_secs(601));
    assert!(
        runtime
            .block_on(card.service.pending_devices())
            .expect("listed")
            .is_empty(),
        "the server dropped it"
    );
    account.move_request_clock(app_core::sync::joining::REQUEST_LIFE);
    let deadline = Instant::now() + Duration::from_secs(20);
    let pending = loop {
        let pending = runtime
            .block_on(card.service.pending_devices())
            .expect("listed");
        if !pending.is_empty() {
            break pending;
        }
        assert!(Instant::now() < deadline, "no fresh request");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(pending.len(), 1);
    assert_ne!(pending[0].commit, first);
    let mut offer = runtime
        .block_on(card.service.offer_approval(&pending[0], &mut []))
        .expect("offered");
    let shown = wait_for(&account, "the code", |s| {
        matches!(
            &s.phase,
            AccountPhase::WaitingForApproval { code: Some(_), .. }
        )
    });
    let AccountPhase::WaitingForApproval {
        code: Some(shown), ..
    } = shown.phase
    else {
        unreachable!()
    };
    assert_eq!(
        runtime
            .block_on(card.service.approval_code(&mut offer))
            .expect("read"),
        Some(shown)
    );
    AccountBackend::act(&account, AccountAction::ConfirmCode);
    wait_for(&account, "the confirmation", |s| {
        matches!(
            s.phase,
            AccountPhase::WaitingForApproval {
                confirmed: true,
                ..
            }
        )
    });
    runtime
        .block_on(card.service.confirm_approval(offer, &mut []))
        .expect("committed");
    let screen = wait_for(&account, "the new device", |s| {
        matches!(s.phase, AccountPhase::SignedIn(_))
    });
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    let this = view
        .devices
        .iter()
        .find(|d| d.this_device)
        .expect("this device");
    assert_ne!(this.device, old);
    assert_eq!(this.fingerprint, fingerprint);
    drop(account);
    drop(app);
    drop(runtime);
}

/// A reset owner with no other owner or admin (§14): the reset screen
/// offers Set up sync again for the folder, and the action starts a new
/// workspace from it; the member finds the old one closed.
/// The reset's new device signed in with a grant it can't have again, so
/// a server it couldn't reach while it enrolls its keys or asks for the
/// emailed code leaves the reset for the next poll instead of ending it.
#[test]
fn a_lost_answer_while_a_reset_sets_up_its_device_keeps_the_reset() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (server, front) = runtime.block_on(Proxy::in_front_mailing());
    let pair = runtime.block_on(pair_of_accounts_on(server));
    let (account, app) = owner_app(pair);
    let owner = app.laptop.credentials.account;

    AccountBackend::act(&account, AccountAction::StartReset);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    // The server takes the card and sends the code, and each answer is
    // lost on its way back, once.
    let enrolled = Arc::new(AtomicBool::new(false));
    let coded = Arc::new(AtomicBool::new(false));
    let (enrolling, coding) = (enrolled.clone(), coded.clone());
    front.lose(Box::new(move |method, path| {
        method == "POST"
            && ((path == "/v2/devices" && !enrolling.swap(true, Ordering::SeqCst))
                || (path == "/v2/account/reset-code" && !coding.swap(true, Ordering::SeqCst)))
    }));
    runtime
        .block_on(
            app.server
                .store
                .decide_device_grant(owner, &user_code, true),
        )
        .unwrap();
    wait_for(&account, "the code field", |s| {
        matches!(s.phase, AccountPhase::ResetCode)
    });
    assert!(enrolled.load(Ordering::SeqCst) && coded.load(Ordering::SeqCst));

    let code = app
        .server
        .mail
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|text: &String| text.split_whitespace().nth(5).map(str::to_owned))
        .expect("the code's mail");
    AccountBackend::act(
        &account,
        AccountAction::ConfirmReset(code.trim_end_matches('.').to_owned()),
    );
    wait_for(
        &account,
        "the reset account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.reset_fingerprint.is_some()),
    );
    drop(account);
    drop(app);
    drop(runtime);
}

/// A device that starts signing in through `proxy`, with the code it
/// shows, and its app data.
fn signing_in(proxy: &Proxy) -> (LiveAccount, String, tempfile::TempDir) {
    let app_data = tempfile::tempdir().unwrap();
    let account = LiveAccount::start(
        app_data.path().to_owned(),
        Arc::new(MemorySecrets::default()),
        Arc::new(|_| Ok(())),
    );
    account.act(AccountAction::SetServer(proxy.base.clone()));
    wait_for(&account, "the address", |s| s.server == proxy.base);
    account.act(AccountAction::SignIn);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    (account, user_code, app_data)
}

/// Loses the first answer to `method` on `path`, once, and says whether
/// it did.
fn lose_once(
    proxy: &Proxy,
    method: &'static str,
    path: &'static str,
) -> Arc<std::sync::atomic::AtomicBool> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let lost = Arc::new(AtomicBool::new(false));
    let losing = lost.clone();
    proxy.lose(Box::new(move |m, p| {
        m == method && p == path && !losing.swap(true, Ordering::SeqCst)
    }));
    lost
}

/// The sign-in's grant can't be had again. A first device whose genesis
/// reached the server, and whose answer was lost, finishes as the first
/// device at the next poll.
#[test]
fn a_first_device_that_loses_its_genesis_answer_still_signs_in() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (server, proxy) = runtime.block_on(Proxy::in_front());
    let account_id = runtime.block_on(server.person("gil@example.com"));
    let (account, user_code, _app_data) = signing_in(&proxy);
    let lost = lose_once(&proxy, "POST", "/v2/accounts/chain");
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    let screen = wait_for(
        &account,
        "the signed-in account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    assert!(lost.load(std::sync::atomic::Ordering::SeqCst));
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert_eq!(view.devices.len(), 1, "{:?}", view.devices);
}

/// A second device whose approval request reached the server, and whose
/// answer was lost, waits for its code at the next poll, with the same
/// request: the approving device lists it once.
#[test]
fn a_device_that_loses_its_request_answer_waits_with_one_request() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (server, proxy) = runtime.block_on(Proxy::in_front());
    let account_id = runtime.block_on(server.person("hal@example.com"));
    let (first, user_code, _first_data) = signing_in(&proxy);
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    wait_for(
        &first,
        "the first device",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );

    let (second, user_code, _second_data) = signing_in(&proxy);
    let lost = lose_once(&proxy, "POST", "/v2/approval-requests");
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    wait_for(&second, "the wait for approval", |s| {
        matches!(s.phase, AccountPhase::WaitingForApproval { .. })
    });
    assert!(lost.load(std::sync::atomic::Ordering::SeqCst));
    first.refresh_now();
    let screen = wait_for(
        &first,
        "the request",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.requests.is_empty()),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert_eq!(view.requests.len(), 1, "{:?}", view.requests);
}

/// A recovery whose sign-in's grant can't be had again: answers lost to
/// its card's enrollment and to its proof leave the recovery for the next
/// poll, which enrolls the same card, instead of signing out.
#[test]
fn a_recovery_that_loses_answers_still_shows_its_review() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (server, proxy) = runtime.block_on(Proxy::in_front());
    let outside = tempfile::tempdir().unwrap();
    let kit = outside.path().join("Noura recovery kit.noura-kit");
    let (laptop, secret) = runtime.block_on(async {
        let mut laptop = first_desktop(&server, "ida@example.com").await;
        let mut workspace = laptop.service.create_workspace("Notes").await.unwrap();
        let export = laptop
            .service
            .export_kit(&kit, &[], std::slice::from_mut(&mut workspace))
            .await
            .unwrap();
        (laptop, export.secret.to_string())
    });
    let account_id = laptop.credentials.account;

    let app_data = tempfile::tempdir().unwrap();
    let account = LiveAccount::start(
        app_data.path().to_owned(),
        Arc::new(MemorySecrets::default()),
        Arc::new(|_| Ok(())),
    );
    account.act(AccountAction::SetServer(proxy.base.clone()));
    wait_for(&account, "the address", |s| s.server == proxy.base);
    account.act(AccountAction::Recover {
        path: kit.clone(),
        secret: secret.to_lowercase(),
    });
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    let enrolled = Arc::new(AtomicBool::new(false));
    let proved = Arc::new(AtomicBool::new(false));
    let (enrolling, proving) = (enrolled.clone(), proved.clone());
    proxy.lose(Box::new(move |method, path| {
        method == "POST"
            && ((path == "/v2/devices" && !enrolling.swap(true, Ordering::SeqCst))
                || (path == "/v2/recovery" && !proving.swap(true, Ordering::SeqCst)))
    }));
    runtime
        .block_on(
            server
                .store
                .decide_device_grant(account_id, &user_code, true),
        )
        .unwrap();
    wait_for(&account, "the review", |s| {
        matches!(s.phase, AccountPhase::Recovering(_))
    });
    assert!(enrolled.load(Ordering::SeqCst) && proved.load(Ordering::SeqCst));
    drop(account);
    drop(laptop);
    drop(runtime);
}

#[test]
fn the_account_backend_sets_up_sync_again_after_a_reset() {
    use app_core::folder_sync::{FolderSyncBackend, FolderSyncPhase};
    use app_core::sync::members::MemberChange;

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut pair = runtime.block_on(async { pair_of_accounts_on(Server::start().await).await });
    let member = pair.desktop.credentials.account;
    runtime.block_on(async {
        pair.sync_a
            .change_member(
                &mut pair.service,
                MemberChange::SetRole {
                    account: member,
                    role: sync_protocol::records::Role::Editor,
                },
            )
            .await
            .expect("no other admin");
    });
    let (account, mut app) = owner_app(pair);
    let owner = app.laptop.credentials.account;
    let files = app.a.files();

    AccountBackend::act(&account, AccountAction::StartReset);
    let screen = wait_for(&account, "the sign-in code", |s| {
        matches!(s.phase, AccountPhase::SigningIn { .. })
    });
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    // The account's periodic refresh leaves the reset's screens alone.
    account.refresh_now();
    assert!(
        matches!(
            AccountBackend::screen(&account).phase,
            AccountPhase::SigningIn { .. }
        ),
        "{:?}",
        AccountBackend::screen(&account)
    );
    runtime
        .block_on(
            app.server
                .store
                .decide_device_grant(owner, &user_code, true),
        )
        .unwrap();
    wait_for(&account, "the code field", |s| {
        matches!(s.phase, AccountPhase::ResetCode)
    });
    account.refresh_now();
    assert!(
        matches!(
            AccountBackend::screen(&account).phase,
            AccountPhase::ResetCode
        ),
        "{:?}",
        AccountBackend::screen(&account)
    );
    let code = app
        .server
        .mail
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|text: &String| text.split_whitespace().nth(5).map(str::to_owned))
        .expect("the code's mail");
    AccountBackend::act(
        &account,
        AccountAction::ConfirmReset(code.trim_end_matches('.').to_owned()),
    );
    let screen = wait_for(
        &account,
        "the workspace that waits",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.reset_waits.is_empty()),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert!(view.reset_waits[0].set_up_again);

    // A restart leaves nothing in memory: the wait comes back from the
    // server, and with it what this folder offers (§7, §14).
    account.stop();
    let account = LiveAccount::start(
        app.a.app_data.path().to_owned(),
        app.laptop.secrets.clone(),
        Arc::new(|_| Ok(())),
    );
    FolderSyncBackend::attach(&account, Some(app.a.engine.clone()));
    wait_for(
        &account,
        "the wait after the restart",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.reset_waits.first().is_some_and(|w| w.set_up_again)),
    );

    AccountBackend::act(&account, AccountAction::SetUpAfterReset(0));
    wait_for(
        &account,
        "the wait's end",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.reset_waits.is_empty()),
    );
    let started = Instant::now();
    loop {
        let screen = FolderSyncBackend::screen(&account);
        if screen.phase == FolderSyncPhase::On && screen.pending == 0 && !screen.busy {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the folder never synced: {screen:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(app.a.files(), files);

    runtime.block_on(async {
        app.sync_b
            .round(&mut app.desktop.service, 0)
            .await
            .expect("a stopped round");
    });
    assert_eq!(
        app.sync_b.restore_lost(),
        Some(&app_core::sync::workspace::restore::Lost::Closed)
    );
    assert_eq!(app.b.files(), files);
    drop(account);
    drop(app);
    drop(runtime);
}

fn wait_for_folder(
    account: &LiveAccount,
    what: &str,
    done: impl Fn(&app_core::folder_sync::FolderSyncScreen) -> bool,
) -> app_core::folder_sync::FolderSyncScreen {
    use app_core::folder_sync::FolderSyncBackend;
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(60));
    loop {
        let screen = FolderSyncBackend::screen(account);
        if done(&screen) {
            return screen;
        }
        assert!(Instant::now() < deadline, "{what} never showed: {screen:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// After a sign-out the folder holds no sync of the old session, so
/// Settings stops saying sync is on.
#[test]
fn a_sign_out_lets_go_of_the_folders_sync() {
    use app_core::folder_sync::FolderSyncPhase;
    use local_core::SyncCredentials;
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(sync_support::pair());
    let (account, app) = owner_app(pair);
    wait_for_folder(&account, "sync on", |s| s.phase == FolderSyncPhase::On);
    let secrets = app.laptop.secrets.clone();
    let items = app_core::sync::marks::items(&app.laptop.id(), [app.workspace]);
    let held = |item: &String| {
        secrets
            .read_optional(item)
            .unwrap()
            .is_some_and(|value| !value.is_empty())
    };
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(held), "the folder keeps its keys");
    AccountBackend::act(&account, AccountAction::SignOut);
    wait_for(
        &account,
        "the sign-out's warning",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.sign_out.is_some()),
    );
    AccountBackend::act(&account, AccountAction::ConfirmSignOut);
    wait_for(&account, "the sign-out", |s| {
        matches!(s.phase, AccountPhase::SignedOut)
    });
    wait_for_folder(&account, "the folder let go", |s| {
        s.phase == FolderSyncPhase::Unavailable
    });
    assert!(!items.iter().any(held), "the sign-out deletes them");
    account.stop();
}

/// The synced folder goes away while the app runs, and a copy of it comes
/// back, one file after the other. No file counts as deleted, on either
/// computer, and sync goes on without a restart.
#[cfg(not(windows))]
#[test]
fn a_synced_folder_that_goes_away_and_comes_back_loses_nothing() {
    use app_core::folder_sync::FolderSyncPhase;
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut pair = runtime.block_on(sync_support::pair());
    pair.a.write("Garden.md", b"# Garden\n");
    pair.a.write("Plan.md", b"# Plan\n");
    runtime.block_on(sync_support::rounds(&mut pair));
    let (account, mut app) = owner_app(pair);
    wait_for_folder(&account, "sync on", |s| {
        s.phase == FolderSyncPhase::On && s.pending == 0 && !s.busy
    });

    let place = app.a.dir.path().to_owned();
    let away = app.a.app_data.path().join("Away");
    std::fs::rename(&place, &away).unwrap();
    app.b.write("Bread.md", b"# Bread\n");
    let mut other_round = || {
        let round = app.sync_b.round(&mut app.desktop.service, 0);
        runtime.block_on(round).expect("a round");
    };
    other_round();
    wait_for_folder(&account, "that the folder is gone", |s| {
        s.last_error.as_deref() == Some("Noura can't find this workspace's folder.")
    });
    assert!(!place.exists(), "nothing makes it again");

    // The copy has files of its own, and one of them takes longer.
    let copied = std::process::Command::new("cp")
        .args(["-R", away.to_str().unwrap(), place.to_str().unwrap()])
        .status();
    assert!(copied.unwrap().success());
    std::fs::remove_file(place.join("Garden.md")).unwrap();
    wait_for_folder(&account, "sync again", |s| {
        s.last_error.is_none() && place.join("Bread.md").exists()
    });
    other_round();
    assert!(app.b.path("Garden.md").exists(), "it may still arrive");
    std::fs::copy(away.join("Garden.md"), place.join("Garden.md")).unwrap();
    std::fs::write(place.join("Plan.md"), "# Plan, edited\n").unwrap();
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(90));
    while std::fs::read(app.b.path("Plan.md")).unwrap() != b"# Plan, edited\n" {
        assert!(Instant::now() < deadline, "the edit never arrived");
        std::thread::sleep(Duration::from_millis(500));
        other_round();
    }
    assert!(app.b.path("Garden.md").exists());
    assert!(place.join("Garden.md").exists());
    drop(account);
    drop(runtime);
}

/// Makes the only synced folder's entry as Noura 0.8.1 wrote it, without the
/// workspace it holds.
#[cfg(not(windows))]
fn as_an_older_noura_noted(data: &std::path::Path) {
    let list = data.join(app_core::sync::registry::REGISTRY_FILE);
    let mut stored: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&list).unwrap()).unwrap();
    let entry = stored["folders"][0].as_object_mut().unwrap();
    assert!(entry.remove("local").is_some());
    std::fs::write(&list, serde_json::to_vec(&stored).unwrap()).unwrap();
}

/// A new workspace with a private note at `place`.
#[cfg(not(windows))]
fn new_workspace_at(
    place: &std::path::Path,
    data: &std::path::Path,
) -> local_core::WorkspaceEngine {
    std::fs::create_dir(place).unwrap();
    std::fs::write(place.join("Private.md"), "# Private\n").unwrap();
    local_core::WorkspaceEngine::create_with_app_data(place, data).unwrap()
}

/// Lets sync run for a while, or until it notes a workspace on its entry.
#[cfg(not(windows))]
fn rounds_that_may_note(data: &std::path::Path) {
    use app_core::sync::registry::Registry;
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until && Registry::open(data).unwrap().folders()[0].local.is_none() {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// While Noura runs, a new workspace takes the place of a folder that Noura
/// 0.8.1 synced, and opens. The server gets none of its files, and nothing
/// comes down into it.
#[cfg(not(windows))]
#[test]
fn a_new_workspace_where_an_older_noura_synced_stays_here() {
    use app_core::folder_sync::{FolderSyncBackend, FolderSyncPhase};
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut pair = runtime.block_on(sync_support::pair());
    pair.a.write("Plan.md", b"# Plan\n");
    runtime.block_on(sync_support::rounds(&mut pair));
    let (account, mut app) = owner_app(pair);
    wait_for_folder(&account, "sync on", |s| {
        s.phase == FolderSyncPhase::On && s.pending == 0 && !s.busy
    });
    let shared = app.b.files();
    let (place, data) = (app.a.dir.path(), app.a.app_data.path());
    std::fs::rename(place, data.join("Away")).unwrap();
    wait_for_folder(&account, "that the folder is gone", |s| {
        s.last_error.as_deref() == Some("Noura can't find this workspace's folder.")
    });
    as_an_older_noura_noted(data);
    let new = new_workspace_at(place, data);
    rounds_that_may_note(data);

    FolderSyncBackend::attach(&account, Some(Arc::new(new)));
    let until = Instant::now() + Duration::from_secs(8);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(500));
        let round = app.sync_b.round(&mut app.desktop.service, 0);
        runtime.block_on(round).expect("a round");
        assert_eq!(app.b.files(), shared, "the other computer's files");
    }
    assert!(!place.join("Plan.md").exists(), "nothing comes down");
    let phase = FolderSyncBackend::screen(&account).phase;
    assert!(
        matches!(phase, FolderSyncPhase::Off | FolderSyncPhase::NotConnected),
        "{phase:?}"
    );
    drop(account);
    drop(runtime);
}

/// Noura starts with a new workspace in the place of a folder that Noura
/// 0.8.1 synced, and the folder comes back while Noura runs. After a restart
/// it syncs on by itself.
#[cfg(not(windows))]
#[test]
fn a_folder_an_older_noura_synced_syncs_on_once_its_back() {
    use app_core::folder_sync::{FolderSyncBackend, FolderSyncPhase};
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut pair = runtime.block_on(sync_support::pair());
    pair.a.write("Plan.md", b"# Plan\n");
    runtime.block_on(sync_support::rounds(&mut pair));
    let (account, mut app) = owner_app(pair);
    wait_for_folder(&account, "sync on", |s| {
        s.phase == FolderSyncPhase::On && s.pending == 0 && !s.busy
    });
    // Noura isn't running.
    FolderSyncBackend::attach(&account, None);
    wait_for_folder(&account, "the folder let go", |s| {
        s.phase == FolderSyncPhase::Unavailable
    });
    let (place, data) = (app.a.dir.path(), app.a.app_data.path());
    as_an_older_noura_noted(data);
    std::fs::rename(place, data.join("Away")).unwrap();
    let new = new_workspace_at(place, data);
    FolderSyncBackend::attach(&account, Some(Arc::new(new)));
    wait_for_folder(&account, "that it waits for you", |s| {
        s.phase == FolderSyncPhase::NotConnected
    });

    std::fs::rename(place, data.join("New")).unwrap();
    std::fs::rename(data.join("Away"), place).unwrap();
    wait_for_folder(&account, "sync on the folder's journal", |s| {
        s.phase == FolderSyncPhase::On
    });
    rounds_that_may_note(data);

    // A restart opens the workspace that is there.
    let back = local_core::WorkspaceEngine::open_with_app_data(place, data).unwrap();
    std::fs::write(place.join("Plan.md"), "# Plan, edited\n").unwrap();
    FolderSyncBackend::attach(&account, Some(Arc::new(back)));
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(30));
    while std::fs::read(app.b.path("Plan.md")).unwrap() != b"# Plan, edited\n" {
        let screen = FolderSyncBackend::screen(&account);
        assert!(Instant::now() < deadline, "it stopped syncing: {screen:?}");
        std::thread::sleep(Duration::from_millis(500));
        let round = app.sync_b.round(&mut app.desktop.service, 0);
        runtime.block_on(round).expect("a round");
    }
    assert!(!app.b.path("Private.md").exists());
    drop(account);
    drop(runtime);
}

/// The folder of a workspace that syncs moves to a slow disk: a copy, then
/// the original goes file by file. The others keep every note. Before that,
/// one note you delete in another app reaches them after a few seconds.
#[cfg(not(windows))]
#[test]
fn a_synced_folder_that_moves_to_a_slow_disk_loses_nothing() {
    use app_core::folder_sync::FolderSyncPhase;
    const NOTES: usize = 300;
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut pair = runtime.block_on(sync_support::pair());
    for note in 0..NOTES {
        let (folder, text) = (note / 30, format!("# {note}\n"));
        pair.a
            .write(&format!("F{folder}/N{note}.md"), text.as_bytes());
    }
    pair.a.write("Garden.md", b"# Garden\n");
    let started = Instant::now();
    while pair.b.files().len() < NOTES + 2 {
        runtime.block_on(sync_support::rounds(&mut pair));
        assert!(started.elapsed() < app_core::patience(Duration::from_secs(120)));
    }
    let (account, mut app) = owner_app(pair);
    wait_for_folder(&account, "sync on", |s| {
        s.phase == FolderSyncPhase::On && s.pending == 0 && !s.busy
    });
    // The window's watcher.
    let engine = app.a.engine.clone();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stopped = stop.clone();
    let watcher = std::thread::spawn(move || {
        while !stopped.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = engine.poll_watcher(Duration::from_millis(100));
        }
    });
    let arrives = |app: &mut OwnerApp, path: &str, there: bool| {
        let started = Instant::now();
        while app.b.path(path).exists() != there {
            let waited = started.elapsed();
            assert!(waited < app_core::patience(Duration::from_secs(40)));
            std::thread::sleep(Duration::from_millis(500));
            let round = app.sync_b.round(&mut app.desktop.service, 0);
            runtime.block_on(round).expect("a round");
        }
    };
    // Once this one arrives, sync had its first look, where a missing file
    // waits a minute.
    std::fs::write(app.a.path("Bread.md"), "# Bread\n").unwrap();
    arrives(&mut app, "Bread.md", true);
    std::fs::remove_file(app.a.path("Garden.md")).unwrap();
    arrives(&mut app, "Garden.md", false);

    // With the settings gone, sync knows that the folder is away, so they
    // go last.
    fn slowly(folder: &std::path::Path) {
        // Sync may clean up in `.noura` meanwhile.
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name() == ".noura");
        for entry in entries {
            if entry.path().is_dir() {
                slowly(&entry.path());
            } else {
                let removed = std::fs::remove_file(entry.path());
                assert!(removed.is_ok() || !entry.path().exists());
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        // It may write there too.
        if std::fs::remove_dir(folder).is_err() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
    slowly(app.a.dir.path());
    std::thread::sleep(Duration::from_secs(8));
    for _ in 0..3 {
        let round = app.sync_b.round(&mut app.desktop.service, 0);
        runtime.block_on(round).expect("a round");
    }
    let left = app.b.files().len();
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    watcher.join().unwrap();
    drop(account);
    drop(runtime);
    assert_eq!(left, NOTES + 2);
}

/// Deleting the account removes it from the server, clears local credentials
/// and synced-folder registry bindings, and leaves Markdown files untouched.
#[test]
fn deleting_an_account_clears_credentials_detaches_sync_and_keeps_local_files() {
    use app_core::folder_sync::FolderSyncPhase;
    use app_core::sync::registry::Registry;
    use local_core::SyncCredentials;

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(sync_support::pair());
    let base = pair.proxy.base.clone();
    let (account, app) = owner_app_at(pair, &base);
    wait_for_folder(&account, "sync on", |s| s.phase == FolderSyncPhase::On);

    let note_path = app.a.engine.root().join("keep-me.md");
    let note_bytes = b"# Keep me\n\nLocal notes stay on disk.\n";
    std::fs::write(&note_path, note_bytes).unwrap();

    let secrets = app.laptop.secrets.clone();
    let mark_items = app_core::sync::marks::items(&app.laptop.id(), [app.workspace]);
    let device_items = app_core::sync::account_heads::device_items(&app.laptop.id());
    let held = |item: &String| {
        secrets
            .read_optional(item)
            .unwrap()
            .is_some_and(|value| !value.is_empty())
    };
    assert!(StoredDevice::load(&*secrets, &base).unwrap().is_some());
    assert!(
        Registry::open(app.a.app_data.path())
            .unwrap()
            .of_workspace(&base, &app.laptop.credentials.account, &app.workspace)
            .is_some()
    );

    AccountBackend::act(&account, AccountAction::DeleteAccount);
    wait_for(&account, "signed out after delete", |s| {
        matches!(s.phase, AccountPhase::SignedOut) && !s.busy && s.problem.is_none()
    });
    wait_for_folder(&account, "the folder detached", |s| {
        s.phase == FolderSyncPhase::Unavailable
    });

    assert!(
        StoredDevice::load(&*secrets, &base).unwrap().is_none(),
        "device credentials cleared"
    );
    assert!(!mark_items.iter().any(held), "mark items cleared");
    assert!(!device_items.iter().any(held), "device items cleared");
    assert!(
        Registry::open(app.a.app_data.path())
            .unwrap()
            .of_workspace(&base, &app.laptop.credentials.account, &app.workspace)
            .is_none(),
        "registry binding detached"
    );
    assert_eq!(
        std::fs::read(&note_path).unwrap(),
        note_bytes,
        "local Markdown file stays byte-for-byte untouched"
    );
    account.stop();
}

/// A device of the account removes this computer: its folder stops
/// showing sync as on right away.
#[test]
fn a_removal_lets_go_of_the_folders_sync() {
    use app_core::folder_sync::FolderSyncPhase;
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(sync_support::pair());
    let (account, mut app) = owner_app(pair);
    wait_for_folder(&account, "sync on", |s| s.phase == FolderSyncPhase::On);
    let laptop = app.laptop.id();
    runtime.block_on(async {
        let remote = app.sync_b.remote_mut().expect("connected");
        app.desktop
            .service
            .remove_device(laptop, &[], std::slice::from_mut(remote))
            .await
            .expect("the laptop leaves");
    });
    wait_for(&account, "the removal", |s| {
        matches!(s.phase, AccountPhase::Removed { .. })
    });
    wait_for_folder(&account, "the folder let go", |s| {
        s.phase == FolderSyncPhase::Unavailable
    });
    account.stop();
}

/// A server restore loses this computer's session while the app runs: the
/// screens go to signed out with the way back, and a new sign-in syncs.
#[test]
fn a_session_lost_while_running_offers_to_sign_in_again() {
    use app_core::folder_sync::FolderSyncPhase;
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(sync_support::pair());
    let (account, app) = owner_app(pair);
    wait_for_folder(&account, "sync on", |s| s.phase == FolderSyncPhase::On);
    let (account_id, device) = (app.laptop.credentials.account, app.laptop.id());
    runtime
        .block_on(app.server.store.backend().write(Box::new(
            move |txn: &mut sync_store_sqlite::SqliteTxn| {
                Box::pin(async move {
                    txn.delete_device_sessions(account_id, device)
                        .await
                        .map(|_| ())
                })
            },
        )))
        .unwrap();
    let screen = wait_for(&account, "the offer to sign in", |s| {
        matches!(s.phase, AccountPhase::SignedOut)
            && s.problem.as_deref().is_some_and(|p| p.contains("session"))
    });
    assert!(
        !screen.can_retry,
        "a session that ended asks to sign in again, not to retry: {screen:?}"
    );
    assert!(!screen.offline, "a session the server ended is signed out");
    wait_for_folder(&account, "the folder let go", |s| {
        s.phase == FolderSyncPhase::Unavailable
    });
    account.stop();
}

/// Noura starts before the network: the screens say so and offer no false
/// sign-in, and once the server answers the session syncs by itself.
#[test]
fn a_start_without_a_network_connects_once_the_server_answers() {
    use app_core::folder_sync::FolderSyncPhase;
    use app_core::members::{MembersAction, MembersBackend, UNREACHABLE};
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(sync_support::pair());
    let upstream = pair.server.base.rsplit(':').next().unwrap().to_owned();
    let spare = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = spare.local_addr().unwrap().port();
    drop(spare);
    let (account, _app) = start_owner_app(pair, &format!("http://localhost:{port}"));

    let screen = wait_for(&account, "the failed connect", |s| s.reconnecting);
    assert!(screen.can_retry, "{screen:?}");
    assert!(
        matches!(screen.phase, AccountPhase::SignedOut),
        "{screen:?}"
    );
    assert!(screen.offline, "the account is still this computer's");
    wait_for_folder(&account, "the unreachable line", |s| {
        s.phase == FolderSyncPhase::Unreachable
    });
    MembersBackend::act(&account, MembersAction::Refresh);
    let deadline = Instant::now() + Duration::from_secs(10);
    while MembersBackend::screen(&account).unavailable.as_deref() != Some(UNREACHABLE) {
        assert!(Instant::now() < deadline, "the Members line never showed");
        std::thread::sleep(Duration::from_millis(50));
    }

    // The network comes back: a port forward to the server opens.
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
            .await
            .unwrap();
        loop {
            let (mut inbound, _) = listener.accept().await.unwrap();
            let target = format!("127.0.0.1:{upstream}");
            tokio::spawn(async move {
                if let Ok(mut outbound) = tokio::net::TcpStream::connect(target).await {
                    let _ = tokio::io::copy_bidirectional(&mut inbound, &mut outbound).await;
                }
            });
        }
    });
    let screen = wait_for(
        &account,
        "the account by itself",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    assert!(!screen.reconnecting);
    assert!(!screen.offline);
    // The last failed try's message goes with the next round.
    wait_for(&account, "the message goes", |s| s.problem.is_none());
    wait_for_folder(&account, "sync on", |s| s.phase == FolderSyncPhase::On);
    account.stop();
}

/// The desktop of `pair` as a second computer runs it: its device, in an
/// app with data of its own, so no folder here keeps the workspace yet.
fn second_computer(desktop: &Desktop, base: &str, app_data: &std::path::Path) -> LiveAccount {
    let state = app_data.join("sync").join(desktop.id().to_hex());
    std::fs::create_dir_all(&state).unwrap();
    std::fs::copy(
        desktop
            .state
            .path()
            .join(app_core::sync::account_heads::KEPT_HEADS_FILE),
        state.join(app_core::sync::account_heads::KEPT_HEADS_FILE),
    )
    .unwrap();
    std::fs::write(
        app_data.join(app_core::account::live::ACCOUNT_FILE),
        serde_json::json!({"server": base}).to_string(),
    )
    .unwrap();
    LiveAccount::start(
        app_data.to_owned(),
        desktop.secrets.clone(),
        Arc::new(|_| Ok(())),
    )
}

fn workspace_rows(screen: &AccountScreen) -> Vec<app_core::account::AccountWorkspace> {
    match &screen.phase {
        AccountPhase::SignedIn(view) => view.workspaces.clone(),
        _ => Vec::new(),
    }
}

/// A second computer signs in and finds the workspace on the account
/// screen: it downloads into an empty folder, and the server keeps one
/// workspace.
#[test]
fn a_second_computer_downloads_from_the_account_screen() {
    use app_core::folder_sync::{FolderSyncBackend, FolderSyncPhase};
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(sync_support::pair());
    let workspace = pair.sync_a.workspace();
    let app_data = tempfile::tempdir().unwrap();
    let account = second_computer(&pair.desktop, &pair.server.base, app_data.path());
    let screen = wait_for(&account, "the workspace's row", |s| {
        !workspace_rows(s).is_empty()
    });
    let rows = workspace_rows(&screen);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].name, "Field notes");
    assert_eq!(rows[0].workspace, workspace);
    assert_eq!(rows[0].folder, None);

    let folder = sync_support::Folder::new("Anything");
    AccountBackend::act(
        &account,
        AccountAction::Download {
            workspace,
            folder: folder.engine.root().to_owned(),
        },
    );
    wait_for(&account, "the download", |s| s.download_pending());
    FolderSyncBackend::attach(&account, Some(folder.engine.clone()));
    wait_for(&account, "the download's end", |s| !s.download_pending());
    wait_for_folder(&account, "sync on", |s| s.phase == FolderSyncPhase::On);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !folder.files().contains_key("Plan.md") {
        assert!(Instant::now() < deadline, "the file never arrived");
        std::thread::sleep(Duration::from_millis(50));
    }
    wait_for(&account, "the folder on the row", |s| {
        workspace_rows(s).iter().any(|row| row.folder.is_some())
    });
    account.stop();
}

/// Turn on sync finds the workspace the account already has: an empty
/// folder of that name downloads it, a folder with files stops and says
/// so, and an empty folder of another name offers it beside a new one.
#[test]
fn turn_on_sync_makes_no_duplicate_of_a_workspace_the_account_has() {
    use app_core::folder_sync::{FolderSyncAction, FolderSyncBackend, FolderSyncPhase};
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut pair = runtime.block_on(sync_support::pair());
    let workspace = pair.sync_a.workspace();
    let app_data = tempfile::tempdir().unwrap();
    let account = second_computer(&pair.desktop, &pair.server.base, app_data.path());
    wait_for(&account, "the workspace's row", |s| {
        !workspace_rows(s).is_empty()
    });

    // Its files make this another workspace, or a copy: you decide.
    let full = sync_support::Folder::new("field notes");
    full.write("Other.md", b"# Other\n");
    FolderSyncBackend::attach(&account, Some(full.engine.clone()));
    wait_for_folder(&account, "the off screen", |s| {
        s.phase == FolderSyncPhase::Off
    });
    FolderSyncBackend::act(&account, FolderSyncAction::TurnOn);
    let screen = wait_for_folder(&account, "the refusal", |s| s.last_error.is_some());
    assert!(
        screen
            .last_error
            .unwrap()
            .contains("already has a workspace named Field notes"),
    );

    // Another name in an empty folder: the choice waits for you.
    let other = sync_support::Folder::new("Something else");
    FolderSyncBackend::attach(&account, Some(other.engine.clone()));
    let screen = wait_for_folder(&account, "the offer", |s| !s.on_account.is_empty());
    assert_eq!(
        screen.on_account,
        vec![(workspace, "Field notes".to_owned())]
    );
    assert_eq!(screen.phase, FolderSyncPhase::Off);

    // The same name in an empty folder is that workspace.
    let empty = sync_support::Folder::new("Field notes");
    FolderSyncBackend::attach(&account, Some(empty.engine.clone()));
    wait_for_folder(&account, "the off screen", |s| {
        s.phase == FolderSyncPhase::Off
    });
    FolderSyncBackend::act(&account, FolderSyncAction::TurnOn);
    wait_for_folder(&account, "sync on", |s| s.phase == FolderSyncPhase::On);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !empty.files().contains_key("Plan.md") {
        assert!(Instant::now() < deadline, "the file never arrived");
        std::thread::sleep(Duration::from_millis(50));
    }
    let listed = runtime
        .block_on(pair.desktop.service.client().workspaces())
        .unwrap();
    assert_eq!(listed.workspaces.0.len(), 1, "one workspace on the server");
    account.stop();
}

/// Waits until the folder's changes went out once it's back within the
/// plan, ending the folder's pull wait every few seconds as your actions
/// do, and returns how long that took.
fn sent_after(account: &LiveAccount, from: Instant) -> Duration {
    use app_core::folder_sync::{FolderSyncAction, FolderSyncBackend};
    loop {
        let screen = FolderSyncBackend::screen(account);
        if screen.pending == 0 && screen.over_plan.is_none() {
            return from.elapsed();
        }
        assert!(
            from.elapsed() < Duration::from_secs(90),
            "the changes never went: {screen:?}"
        );
        // An action interrupts the running round, so a round needs the
        // time between two.
        FolderSyncBackend::act(account, FolderSyncAction::DismissRestore);
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// The owner's computer of a workspace over plan, with a change that
/// waits there: the push the server refused started the minute after which
/// the device tries again on its own (§20).
fn over_plan_with_a_change() -> (tokio::runtime::Runtime, LiveAccount, OwnerApp) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async { pair_on(Server::start_with_billing().await).await });
    let base = pair.proxy.base.clone();
    let (account, app) = owner_app_at(pair, &base);
    runtime.block_on(sync_support::set_over_plan(
        &app.server,
        app.workspace,
        true,
    ));
    app.a.write("Later.md", b"# Later\n");
    crate::sync_following::heard(&app.a, &["Later.md"]);
    wait_for_folder(&account, "the change waiting over plan", |s| {
        s.over_plan.is_some() && s.pending > 0
    });
    (runtime, account, app)
}

/// Keeping a workspace synced from the Plan section sends the changes that
/// waited at once, rather than at the device's next check a minute on.
#[test]
fn keeping_a_workspace_synced_sends_its_changes_at_once() {
    let (runtime, account, app) = over_plan_with_a_change();
    let from = Instant::now();
    AccountBackend::act(&account, AccountAction::KeepSynced(app.workspace));
    let took = sent_after(&account, from);
    assert!(took < Duration::from_secs(40), "it took {took:?}");
    let mut sync_b = app.sync_b;
    let mut desktop = app.desktop;
    runtime.block_on(async {
        sync_b
            .round(&mut desktop.service, 0)
            .await
            .expect("a round");
    });
    assert!(app.b.path("Later.md").exists(), "it went out");
    drop(account);
    drop(runtime);
}

/// An answer to a conflict goes out at once, rather than at the device's
/// next check a minute on.
#[test]
fn an_answer_to_a_conflict_goes_out_at_once() {
    use app_core::folder_sync::{FolderSyncAction, FolderSyncBackend, FolderSyncPhase};
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = runtime.block_on(async {
        let mut pair = pair_on(Server::start().await).await;
        pair.a.write("Plan.md", b"# Plan\nlaptop\n");
        pair.b.write("Plan.md", b"# Plan\ndesktop\n");
        pair.sync_a.capture().expect("signed");
        pair.sync_b.capture().expect("signed");
        sync_support::rounds(&mut pair).await;
        pair
    });
    let (account, app) = owner_app(pair);
    let screen = wait_for_folder(&account, "the conflict", |s| {
        s.phase == FolderSyncPhase::On && s.conflicts.len() == 1 && !s.busy
    });
    // The device waits on its channel, with nothing else to do.
    std::thread::sleep(Duration::from_secs(8));
    let conflict = &screen.conflicts[0];
    let mine = conflict
        .branches
        .iter()
        .find(|branch| branch.label == "Keep this computer's version")
        .expect("the laptop's own version");
    let from = Instant::now();
    FolderSyncBackend::act(
        &account,
        FolderSyncAction::Choose {
            rid: conflict.rid,
            key: mine.key,
        },
    );
    let mut sync_b = app.sync_b;
    let mut desktop = app.desktop;
    while !sync_b.conflicts().is_empty() {
        assert!(
            from.elapsed() < app_core::patience(Duration::from_secs(25)),
            "the answer waited for the minute's check"
        );
        runtime.block_on(async {
            sync_b
                .round(&mut desktop.service, 0)
                .await
                .expect("a round");
        });
        std::thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(app.b.files()["Plan.md"], b"# Plan\nlaptop\n");
    drop(account);
    drop(runtime);
}

/// An upgrade made in the browser reaches the app at its next account
/// refresh, and the changes that waited go out at once.
#[test]
fn an_upgrade_sends_the_changes_that_waited_at_once() {
    let (runtime, account, app) = over_plan_with_a_change();
    let from = Instant::now();
    runtime.block_on(sync_support::set_over_plan(
        &app.server,
        app.workspace,
        false,
    ));
    let took = sent_after(&account, from);
    assert!(took < Duration::from_secs(40), "it took {took:?}");
    drop(account);
    drop(app);
    drop(runtime);
}

/// Kept account heads that a restored backup of the application data
/// rolled back don't stop sync: the account rebuilds them from the
/// workspaces' logs as it connects, and the folder syncs on (§15).
#[test]
fn the_account_rebuilds_rolled_back_kept_heads_and_syncs_on() {
    use app_core::folder_sync::{FolderSyncAction, FolderSyncBackend, FolderSyncPhase};
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut pair = runtime.block_on(async { pair_of_accounts_on(Server::start().await).await });
    let file = pair
        .laptop
        .state
        .path()
        .join(app_core::sync::account_heads::KEPT_HEADS_FILE);
    let earlier = std::fs::read(&file).unwrap();
    // A second device of the owner's account moves its head on, in the file
    // and in the credential store.
    let _phone = runtime.block_on(sync_support::approve(
        &pair.server,
        &mut pair.laptop,
        std::slice::from_mut(pair.sync_a.remote_mut().unwrap()),
    ));
    runtime.block_on(sync_support::rounds(&mut pair));
    std::fs::write(&file, &earlier).unwrap();

    let base = pair.proxy.base.clone();
    let (account, app) = owner_app_at(pair, &base);
    wait_for_folder(&account, "sync on", |s| s.phase == FolderSyncPhase::On);
    app.a.write("After.md", b"# After the rollback\n");
    crate::sync_following::heard(&app.a, &["After.md"]);
    let mut sync_b = app.sync_b;
    let mut desktop = app.desktop;
    let deadline = Instant::now() + Duration::from_secs(60);
    while !app.b.path("After.md").exists() {
        assert!(Instant::now() < deadline, "the file never arrived");
        FolderSyncBackend::act(&account, FolderSyncAction::DismissRestore);
        std::thread::sleep(Duration::from_secs(3));
        runtime.block_on(async {
            sync_b
                .round(&mut desktop.service, 0)
                .await
                .expect("a round");
        });
    }
    assert_eq!(AccountBackend::screen(&account).problem, None);
    drop(account);
    drop(runtime);
}
