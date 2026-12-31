//! Encrypted device names end-to-end (docs/workspace-format/sync-v2.md §7):
//! pending approval names, offline-device backfill, OS and manual renames,
//! clearing overrides back to OS name, rollback and tampering rejection,
//! recovery kit review names, 404 backward compatibility, duplicate
//! disambiguation, and keeping user-supplied names untranslated in FR/ES.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use app_core::account::live::LiveAccount;
use app_core::account::{
    AccountAction, AccountBackend, AccountPhase, AccountScreen, ApprovalView, DeviceEntry,
    RequestEntry, short_id,
};
use app_core::i18n::Lang;
use app_core::sync::device_names::{
    DEVICE_NAME_OVERRIDE_FILE, disambiguate_active_devices, disambiguate_pending_requests,
    read_local_override,
};
use sync_protocol::codec::{Decode, Encode, Text};
use sync_protocol::messages::{DeviceNamesResponse, ErrorBody};
use sync_protocol::types::Id;

use crate::sync_support::{MemorySecrets, Proxy, Server, first_desktop};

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

fn start_named_account(
    server_base: &str,
    app_data: &std::path::Path,
    secrets: Arc<MemorySecrets>,
    name: Arc<Mutex<Option<String>>>,
) -> LiveAccount {
    let account = LiveAccount::start_with_device_name(
        app_data.to_owned(),
        secrets,
        Arc::new(|_| Ok(())),
        Arc::new(move || name.lock().unwrap().clone()),
    );
    account.act(AccountAction::SetServer(server_base.to_owned()));
    wait_for(&account, "the server address", |s| s.server == server_base);
    account
}

fn sign_in_device(
    runtime: &tokio::runtime::Runtime,
    server: &Server,
    account_id: Id,
    account: &LiveAccount,
) {
    account.act(AccountAction::SignIn);
    let screen = wait_for(account, "sign-in code", |s| {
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
}

fn approve_pending(approver: &LiveAccount, candidate: &LiveAccount, expected_label: &str) {
    approver.refresh_now();
    let screen = wait_for(
        approver,
        "the pending device request",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.requests.is_empty()),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert_eq!(view.requests[0].label(), expected_label);

    approver.act(AccountAction::Approve(0));
    let screen = wait_for(
        approver,
        "the approval in progress",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.approval.is_some()),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert_eq!(view.approval.unwrap().label(), expected_label);

    wait_for(candidate, "candidate approval code", |s| {
        matches!(
            s.phase,
            AccountPhase::WaitingForApproval { code: Some(_), .. }
        )
    });
    candidate.act(AccountAction::ConfirmCode);
    wait_for(approver, "approver approval code", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.approval.as_ref().is_some_and(|a| a.code.is_some())
        )
    });
    approver.act(AccountAction::ConfirmApproval);
    wait_for(
        candidate,
        "candidate joined",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
}

/// Device A publishes its name, approves Device C (which then goes offline),
/// sees Device B's real encrypted name BEFORE approving B, approves B and
/// backfills both A and offline C's names so B sees all three right away.
#[test]
fn pending_approval_and_offline_device_backfill_show_real_names() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start());
    let account_id = runtime.block_on(server.person("ada@example.com"));

    let dir_a = tempfile::tempdir().unwrap();
    let dir_b = tempfile::tempdir().unwrap();
    let dir_c = tempfile::tempdir().unwrap();

    let name_a = Arc::new(Mutex::new(Some("Raph's MacBook Pro".to_owned())));
    let name_b = Arc::new(Mutex::new(Some("Travel iPad".to_owned())));
    let name_c = Arc::new(Mutex::new(Some("Studio Mac".to_owned())));

    let account_a = start_named_account(
        &server.base,
        dir_a.path(),
        Arc::new(MemorySecrets::default()),
        name_a,
    );
    sign_in_device(&runtime, &server, account_id, &account_a);
    let screen_a = wait_for(&account_a, "device A signed in with name", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| d.this_device && d.title() == "Raph's MacBook Pro")
        )
    });
    let AccountPhase::SignedIn(view_a) = screen_a.phase else {
        unreachable!()
    };
    assert_eq!(view_a.devices[0].subtitle_in(Lang::En), Some("This device"));

    // Join Device C, wait for A to see C's real name, then shut C down offline.
    let account_c = start_named_account(
        &server.base,
        dir_c.path(),
        Arc::new(MemorySecrets::default()),
        name_c,
    );
    sign_in_device(&runtime, &server, account_id, &account_c);
    wait_for(&account_c, "C waiting for approval", |s| {
        matches!(s.phase, AccountPhase::WaitingForApproval { .. })
    });
    approve_pending(&account_a, &account_c, "Studio Mac");
    account_a.refresh_now();
    wait_for(&account_a, "A sees Studio Mac", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| d.title() == "Studio Mac")
        )
    });
    account_c.stop();

    // Device B requests approval while C is completely offline.
    let account_b = start_named_account(
        &server.base,
        dir_b.path(),
        Arc::new(MemorySecrets::default()),
        name_b,
    );
    sign_in_device(&runtime, &server, account_id, &account_b);
    wait_for(&account_b, "B waiting for approval", |s| {
        matches!(s.phase, AccountPhase::WaitingForApproval { .. })
    });
    approve_pending(&account_a, &account_b, "Travel iPad");

    // Device B immediately sees A, offline C, and itself by real names, with no hex IDs.
    account_b.refresh_now();
    let screen_b = wait_for(
        &account_b,
        "B sees all three real names",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.devices.len() == 3),
    );
    let AccountPhase::SignedIn(view_b) = screen_b.phase else {
        unreachable!()
    };
    let mut titles: Vec<String> = view_b.devices.iter().map(DeviceEntry::title).collect();
    titles.sort();
    assert_eq!(
        titles,
        vec![
            "Raph's MacBook Pro".to_owned(),
            "Studio Mac".to_owned(),
            "Travel iPad".to_owned(),
        ]
    );
    for device in &view_b.devices {
        assert!(
            !device.title().contains(&short_id(&device.device)),
            "device title must never expose raw hex ID: {}",
            device.title()
        );
    }

    account_a.stop();
    account_b.stop();
    drop(runtime);
}

/// OS rename republishes at revision 2, manual `RenameDevice` persists in app
/// data and publishes at revision 3, a server replay/rollback to revision 1 or
/// tampered ciphertext is rejected, clearing the override reverts to the OS
/// name at revision 4, and sign-out deletes the local override.
#[test]
fn os_rename_manual_override_clear_and_rollback_rejection() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (server, proxy) = runtime.block_on(Proxy::in_front());
    let account_id = runtime.block_on(server.person("lin@example.com"));

    let dir_a = tempfile::tempdir().unwrap();
    let dir_b = tempfile::tempdir().unwrap();

    let os_name_a = Arc::new(Mutex::new(Some("Laptop v1".to_owned())));
    let os_name_b = Arc::new(Mutex::new(Some("Desktop".to_owned())));

    let account_a = start_named_account(
        &proxy.base,
        dir_a.path(),
        Arc::new(MemorySecrets::default()),
        os_name_a.clone(),
    );
    sign_in_device(&runtime, &server, account_id, &account_a);
    wait_for(&account_a, "A signed in", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| d.this_device && d.title() == "Laptop v1")
        )
    });

    let account_b = start_named_account(
        &proxy.base,
        dir_b.path(),
        Arc::new(MemorySecrets::default()),
        os_name_b,
    );
    sign_in_device(&runtime, &server, account_id, &account_b);
    wait_for(&account_b, "B waiting", |s| {
        matches!(s.phase, AccountPhase::WaitingForApproval { .. })
    });
    approve_pending(&account_a, &account_b, "Desktop");

    // Capture the exact revision-1 GET /v2/devices/names response seen by B.
    let captured_rev1: Arc<Mutex<Option<Vec<u8>>>> = Arc::new(Mutex::new(None));
    let capture_slot = captured_rev1.clone();
    proxy.tamper(Box::new(move |path, body| {
        if path == "/v2/devices/names" && capture_slot.lock().unwrap().is_none() {
            *capture_slot.lock().unwrap() = Some(body.clone());
        }
        body
    }));
    account_b.refresh_now();
    wait_for(&account_b, "B sees Laptop v1", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| !d.this_device && d.title() == "Laptop v1")
        )
    });
    proxy.honest();
    let rev1_bytes = captured_rev1
        .lock()
        .unwrap()
        .clone()
        .expect("captured revision 1 response");

    // Step 1: OS rename -> revision 2.
    *os_name_a.lock().unwrap() = Some("Laptop v2".to_owned());
    account_a.refresh_now();
    account_b.refresh_now();
    wait_for(&account_b, "B sees OS rename Laptop v2", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| !d.this_device && d.title() == "Laptop v2")
        )
    });

    // Step 2: Manual RenameDevice override -> stored in app data, published at revision 3.
    account_a.act(AccountAction::RenameDevice("Work Mac".into()));
    wait_for(&account_a, "A sees Work Mac", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| d.this_device && d.title() == "Work Mac")
        )
    });
    assert!(
        dir_a
            .path()
            .join("sync")
            .join(DEVICE_NAME_OVERRIDE_FILE)
            .exists(),
        "override lives in app data"
    );
    assert_eq!(
        read_local_override(dir_a.path()).as_deref(),
        Some("Work Mac")
    );
    account_b.refresh_now();
    wait_for(&account_b, "B sees manual override Work Mac", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| !d.this_device && d.title() == "Work Mac")
        )
    });

    // Step 3: Threat check: server replays revision 1 ("Laptop v1") to B.
    let replay = rev1_bytes.clone();
    proxy.tamper(Box::new(move |path, body| {
        if path == "/v2/devices/names" {
            replay.clone()
        } else {
            body
        }
    }));
    account_b.refresh_now();
    let screen_b = account_b.screen();
    let AccountPhase::SignedIn(view_b) = screen_b.phase else {
        panic!("expected SignedIn after rollback attempt, got {screen_b:?}");
    };
    assert!(
        !view_b
            .devices
            .iter()
            .any(|d| !d.this_device && d.title() == "Laptop v1"),
        "rolled-back revision 1 must be discarded: {:?}",
        view_b.devices
    );
    assert!(
        screen_b.problem.is_none(),
        "discarded device name must not halt sync or raise an error banner"
    );

    // Step 4: Threat check: server tampers with ciphertext bytes.
    let mut forged = DeviceNamesResponse::from_bytes(&rev1_bytes).unwrap();
    for entry in &mut forged.entries.0 {
        if let Some(byte) = entry.record.0.body.ciphertext.0.first_mut() {
            *byte ^= 0xff;
        }
    }
    let forged_bytes = forged.to_bytes();
    proxy.tamper(Box::new(move |path, body| {
        if path == "/v2/devices/names" {
            forged_bytes.clone()
        } else {
            body
        }
    }));
    account_b.refresh_now();
    let screen_b = account_b.screen();
    let AccountPhase::SignedIn(view_b) = screen_b.phase else {
        panic!("expected SignedIn after forged record, got {screen_b:?}");
    };
    assert!(
        view_b
            .devices
            .iter()
            .filter(|d| !d.this_device)
            .all(|d| d.display_name.is_none() && d.title() == "Device"),
        "forged ciphertext falls back to generic Device label: {:?}",
        view_b.devices
    );
    proxy.honest();

    // Step 5: Clearing override reverts to OS name ("Laptop v2") at revision 4.
    account_a.act(AccountAction::RenameDevice("   ".into()));
    wait_for(&account_a, "A reverts to OS name Laptop v2", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| d.this_device && d.title() == "Laptop v2")
        )
    });
    assert_eq!(read_local_override(dir_a.path()), None);
    account_b.refresh_now();
    wait_for(&account_b, "B sees reverted OS name Laptop v2", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| !d.this_device && d.title() == "Laptop v2")
        )
    });

    // Step 6: Set an override again and sign out; verify sign-out wipes it.
    account_a.act(AccountAction::RenameDevice("Temporary Name".into()));
    wait_for(&account_a, "A sees Temporary Name", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| d.this_device && d.title() == "Temporary Name")
        )
    });
    account_a.act(AccountAction::SignOut);
    wait_for(
        &account_a,
        "sign-out confirmation",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.sign_out.is_some()),
    );
    account_a.act(AccountAction::ConfirmSignOut);
    wait_for(&account_a, "A signed out", |s| {
        matches!(s.phase, AccountPhase::SignedOut) && !s.busy
    });
    assert_eq!(
        read_local_override(dir_a.path()),
        None,
        "sign-out wipes local device name override"
    );

    account_a.stop();
    account_b.stop();
    drop(runtime);
}

/// Recovery kit review decrypts active device names through the recovery
/// identity's envelopes before the user confirms which devices to keep.
#[test]
fn recovery_kit_review_shows_real_device_names() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start());
    let account_id = runtime.block_on(server.person("maya@example.com"));

    let dir_a = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let kit_path = outside.path().join("Noura recovery kit.noura-kit");

    let account_a = start_named_account(
        &server.base,
        dir_a.path(),
        Arc::new(MemorySecrets::default()),
        Arc::new(Mutex::new(Some("Raph's MacBook Pro".to_owned()))),
    );
    sign_in_device(&runtime, &server, account_id, &account_a);
    wait_for(&account_a, "A signed in with name", |s| {
        matches!(
            &s.phase,
            AccountPhase::SignedIn(view)
                if view.devices.iter().any(|d| d.this_device && d.title() == "Raph's MacBook Pro")
        )
    });

    account_a.act(AccountAction::ExportKit(kit_path.clone()));
    let screen = wait_for(
        &account_a,
        "kit secret",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.kit.is_some()),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    let secret = view.kit.unwrap().secret.to_string();

    // Recover on Device D and check the review screen.
    let dir_d = tempfile::tempdir().unwrap();
    let account_d = start_named_account(
        &server.base,
        dir_d.path(),
        Arc::new(MemorySecrets::default()),
        Arc::new(Mutex::new(Some("New Mac".to_owned()))),
    );
    account_d.act(AccountAction::Recover {
        path: kit_path,
        secret,
    });
    let screen = wait_for(&account_d, "recovery sign-in code", |s| {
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

    let screen = wait_for(&account_d, "recovery review", |s| {
        matches!(s.phase, AccountPhase::Recovering(_))
    });
    let AccountPhase::Recovering(review) = screen.phase else {
        unreachable!()
    };
    assert_eq!(review.devices.len(), 1);
    assert_eq!(
        review.devices[0].1, "Raph's MacBook Pro",
        "recovery review must display real decrypted device name"
    );

    // Keep Device A and finish recovery; Device D sees both real names.
    let device_a_id = review.devices[0].0;
    account_d.act(AccountAction::ToggleKeep(device_a_id));
    account_d.act(AccountAction::ConfirmRecovery);
    let screen = wait_for(
        &account_d,
        "recovered account",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.devices.len() >= 2 && !s.busy),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    let names: Vec<String> = view
        .devices
        .iter()
        .filter(|d| !d.recovery && !d.removed)
        .map(DeviceEntry::title)
        .collect();
    assert!(
        names.contains(&"Raph's MacBook Pro".to_owned()),
        "{names:?}"
    );
    assert!(names.contains(&"New Mac".to_owned()), "{names:?}");

    account_a.stop();
    account_d.stop();
    drop(runtime);
}

/// Older servers returning 404 on device-name routes and mixed fleets with an
/// older unnamed device work without any error banner.
#[test]
fn older_server_404_and_mixed_fleet_fall_back_gracefully() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (server, proxy) = runtime.block_on(Proxy::in_front());
    let account_id = runtime.block_on(server.person("sam@example.com"));

    let not_found_body = ErrorBody {
        code: Text::new("not_found").unwrap(),
        message: Text::new("route not found").unwrap(),
        retry_after_seconds: None,
        detail: None,
    }
    .to_bytes();
    proxy.forge(Box::new(move |_, path| {
        (path.starts_with("/v2/devices/names") || path.ends_with("/name"))
            .then(|| (404, not_found_body.clone()))
    }));

    let dir_a = tempfile::tempdir().unwrap();
    let account_a = start_named_account(
        &proxy.base,
        dir_a.path(),
        Arc::new(MemorySecrets::default()),
        Arc::new(Mutex::new(Some("Raph's MacBook Pro".to_owned()))),
    );
    sign_in_device(&runtime, &server, account_id, &account_a);
    let screen = wait_for(
        &account_a,
        "A signed in on 404 server",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    assert_eq!(screen.problem, None, "404 must not show an error banner");
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    assert_eq!(view.devices[0].title(), "Raph's MacBook Pro");
    account_a.stop();

    // Mixed fleet on an honest server: older device never published a name.
    let server2 = runtime.block_on(Server::start());
    let old_device = runtime.block_on(first_desktop(&server2, "mix@example.com"));
    let account_id2 = old_device.credentials.account;
    let dir_new = tempfile::tempdir().unwrap();
    let new_account = start_named_account(
        &server2.base,
        dir_new.path(),
        Arc::new(MemorySecrets::default()),
        Arc::new(Mutex::new(Some("Modern Mac".to_owned()))),
    );
    sign_in_device(&runtime, &server2, account_id2, &new_account);
    wait_for(&new_account, "new device waiting", |s| {
        matches!(s.phase, AccountPhase::WaitingForApproval { .. })
    });
    // Approve directly through the older device's SyncService (no name published).
    runtime.block_on(async {
        let mut old = old_device;
        let pending = old.service.pending_devices().await.unwrap();
        assert_eq!(pending.len(), 1);
        let mut offer = old
            .service
            .offer_approval(&pending[0], &mut [])
            .await
            .unwrap();
        wait_for(&new_account, "new device sees code", |s| {
            matches!(
                s.phase,
                AccountPhase::WaitingForApproval { code: Some(_), .. }
            )
        });
        new_account.act(AccountAction::ConfirmCode);
        loop {
            if old
                .service
                .approval_code(&mut offer)
                .await
                .unwrap()
                .is_some()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        old.service.confirm_approval(offer, &mut []).await.unwrap();
    });
    let screen = wait_for(
        &new_account,
        "new device sees mixed fleet",
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if view.devices.len() == 2),
    );
    let AccountPhase::SignedIn(view) = screen.phase else {
        unreachable!()
    };
    let mut titles: Vec<String> = view.devices.iter().map(DeviceEntry::title).collect();
    titles.sort();
    assert_eq!(titles, vec!["Device".to_owned(), "Modern Mac".to_owned()]);
    new_account.stop();
    drop(runtime);
}

/// Duplicate disambiguation numbers colliding named and unnamed devices
/// deterministically, and user-supplied names like "Home" or "Device" are
/// never translated in French or Spanish.
#[test]
fn duplicate_names_and_untranslated_user_names() {
    let a = Id([1; 16]);
    let b = Id([2; 16]);
    let c = Id([3; 16]);
    let d = Id([4; 16]);
    let active = disambiguate_active_devices(&[
        (a, 1, Some("iPhone")),
        (b, 2, Some("iphone")),
        (c, 3, None),
        (d, 4, None),
    ]);
    assert_eq!(
        active,
        BTreeMap::from([(a, None), (b, Some(2)), (c, Some(1)), (d, Some(2))])
    );
    assert_eq!(
        disambiguate_pending_requests(&[
            (a, Some("iPad")),
            (b, Some("IPAD")),
            (c, None),
            (d, None)
        ]),
        vec![None, Some(2), Some(1), Some(2)]
    );

    // A computer named "Home", "Device", or "Owner" stays verbatim in FR and ES.
    for literal_name in ["Home", "Device", "Owner"] {
        let entry = DeviceEntry {
            device: a,
            fingerprint: String::new(),
            display_name: Some(literal_name.to_owned()),
            duplicate_index: None,
            this_device: false,
            recovery: false,
            removed: false,
        };
        let req = RequestEntry {
            device: a,
            fingerprint: String::new(),
            display_name: Some(literal_name.to_owned()),
            duplicate_index: None,
        };
        let appr = ApprovalView {
            device: a,
            fingerprint: String::new(),
            display_name: Some(literal_name.to_owned()),
            duplicate_index: None,
            code: None,
        };
        for lang in [Lang::En, Lang::Fr, Lang::Es] {
            assert_eq!(entry.name_in(lang), literal_name);
            assert_eq!(entry.title_in(lang), literal_name);
            assert_eq!(req.label_in(lang), literal_name);
            assert_eq!(appr.label_in(lang), literal_name);
        }
        // Alert & removed-change sentences keep user-supplied signer names verbatim.
        let alert = format!("{literal_name} added a device to your account.");
        assert_eq!(
            Lang::Fr.message(&alert),
            format!("{literal_name} a ajouté un appareil à votre compte.")
        );
        assert_eq!(
            Lang::Es.message(&alert),
            format!("{literal_name} agregó un dispositivo a tu cuenta.")
        );
    }

    // Unnamed fallbacks DO localize cleanly.
    let unnamed_this = DeviceEntry {
        device: a,
        fingerprint: String::new(),
        display_name: None,
        duplicate_index: None,
        this_device: true,
        recovery: false,
        removed: false,
    };
    assert_eq!(unnamed_this.name_in(Lang::Fr), "Cet ordinateur");
    assert_eq!(unnamed_this.name_in(Lang::Es), "Este equipo");
    assert_eq!(unnamed_this.subtitle_in(Lang::En), None);

    let unnamed_other = DeviceEntry {
        device: b,
        fingerprint: String::new(),
        display_name: None,
        duplicate_index: Some(2),
        this_device: false,
        recovery: false,
        removed: false,
    };
    assert_eq!(unnamed_other.name_in(Lang::Fr), "Appareil (2)");
    assert_eq!(unnamed_other.name_in(Lang::Es), "Dispositivo (2)");

    let unnamed_req = RequestEntry {
        device: c,
        fingerprint: String::new(),
        display_name: None,
        duplicate_index: Some(1),
    };
    assert_eq!(unnamed_req.label_in(Lang::En), "New device (1)");
    assert_eq!(unnamed_req.label_in(Lang::Fr), "Nouvel appareil (1)");
    assert_eq!(unnamed_req.label_in(Lang::Es), "Nuevo dispositivo (1)");
}
