//! Settings' Sync account section through AccessKit (sync-v2.md §7, §10,
//! §12): the server address with its HTTPS rule, sign-in, readable device
//! rows with no raw fingerprints, and the approve, remove, export, import
//! and sign-out actions, with the keyboard path through an approval on both
//! devices.

use crate::support;
use std::sync::{Arc, Mutex};

use std::collections::BTreeSet;

use app_core::account::{
    AccountAction, AccountBackend, AccountPhase, AccountScreen, AccountWorkspace, AlertEntry,
    ApprovalView, DeviceEntry, Id, InvitationStage, InvitationView, KitReplacementView, KitView,
    RecoveryView, RequestEntry, SignOutView, SignedInView,
};
use app_core::sync::recovery::KIT_WARNING;
use app_core::{App, settings_section};
use app_ui::NouraUi;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use support::FakePicker;

/// An account backend whose screen the test sets and that records what
/// you do.
#[derive(Default)]
pub struct FakeAccount {
    screen: Mutex<AccountScreen>,
    actions: Mutex<Vec<AccountAction>>,
}

impl FakeAccount {
    pub fn show(&self, screen: AccountScreen) {
        *self.screen.lock().unwrap() = screen;
    }

    fn taken(&self) -> Vec<AccountAction> {
        std::mem::take(&mut *self.actions.lock().unwrap())
    }
}

impl AccountBackend for FakeAccount {
    fn screen(&self) -> AccountScreen {
        self.screen.lock().unwrap().clone()
    }

    fn act(&self, action: AccountAction) {
        self.actions.lock().unwrap().push(action);
    }

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

const LAPTOP: &str =
    "0a1b 2c3d 4e5f 6071 8293 a4b5 c6d7 e8f9 0a1b 2c3d 4e5f 6071 8293 a4b5 c6d7 e8f9";
const PHONE: &str =
    "1111 2222 3333 4444 5555 6666 7777 8888 9999 aaaa bbbb cccc dddd eeee ffff 0000";
const ACCOUNT: &str =
    "abcd abcd abcd abcd abcd abcd abcd abcd abcd abcd abcd abcd abcd abcd abcd abcd";

/// Whether `text` holds a run of at least 64 hexadecimal characters once
/// spaces are removed, as a grouped fingerprint shows.
fn has_hex_run(text: &str, len: usize) -> bool {
    let mut run = 0usize;
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        if c.is_ascii_hexdigit() {
            run += 1;
            if run >= len {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

/// Asserts that no node on the screen shows `fingerprint` or another long
/// hexadecimal string.
fn assert_no_fingerprint(harness: &Harness<'_, NouraUi>, fingerprint: &str) {
    let compact: String = fingerprint
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect::<String>()
        .to_ascii_lowercase();
    for node in harness.query_all_by(|_| true) {
        let node = node.accesskit_node();
        for text in [node.label(), node.value(), node.description()]
            .into_iter()
            .flatten()
        {
            let squashed: String = text
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_ascii_lowercase();
            assert!(
                !squashed.contains(&compact),
                "the screen shows a fingerprint: {text}"
            );
            assert!(
                !has_hex_run(&squashed, 64),
                "the screen shows a 64-hex string: {text}"
            );
        }
    }
}

fn harness(app_data: &std::path::Path, account: Arc<FakeAccount>) -> Harness<'static, NouraUi> {
    harness_with(app_data, account, FakePicker::default())
}

fn harness_with(
    app_data: &std::path::Path,
    account: Arc<FakeAccount>,
    picker: FakePicker,
) -> Harness<'static, NouraUi> {
    let app = App::launch(app_data);
    app.set_account_backend(account);
    support::settings_window(app, Some(settings_section::SYNC_ACCOUNT), picker)
}

fn signed_in(view: SignedInView) -> AccountScreen {
    AccountScreen {
        server: "https://sync.example.com".into(),
        phase: AccountPhase::SignedIn(Box::new(view)),
        ..AccountScreen::default()
    }
}

fn devices() -> Vec<DeviceEntry> {
    vec![
        DeviceEntry {
            device: Id([1; 16]),
            fingerprint: LAPTOP.into(),
            display_name: None,
            duplicate_index: None,
            this_device: true,
            recovery: false,
            removed: false,
        },
        DeviceEntry {
            device: Id([2; 16]),
            fingerprint: PHONE.into(),
            display_name: None,
            duplicate_index: None,
            this_device: false,
            recovery: false,
            removed: false,
        },
    ]
}

/// The Account section of a signed-in computer with another device.
pub(crate) fn with_devices(app_data: &std::path::Path) -> Harness<'static, NouraUi> {
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices(),
        ..SignedInView::default()
    }));
    harness(app_data, account)
}

/// A kit whose head a restore lost leads to Reset devices (§14).
#[test]
fn a_kit_the_server_lost_offers_reset_devices() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        phase: AccountPhase::KitLost,
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    harness.run();
    harness.get_by_role_and_label(Role::Group, "This kit can\u{2019}t recover your account");
    harness
        .get_by_role_and_label(Role::Button, "Reset devices")
        .click();
    harness.run();
    assert!(matches!(
        account.taken().last(),
        Some(AccountAction::StartReset)
    ));
}

#[test]
fn a_stopped_chain_offers_reset_devices_and_a_retry() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        phase: AccountPhase::ChainStopped,
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    harness.run();
    harness.get_by_role_and_label(Role::Group, "Sync stopped for your account");
    harness
        .get_by_role_and_label(Role::Button, "Reset devices")
        .click();
    harness.run();
    assert!(matches!(
        account.taken().last(),
        Some(AccountAction::StartReset)
    ));
    harness
        .get_by_role_and_label(Role::Button, "Try again")
        .click();
    harness.run();
    assert!(matches!(account.taken().last(), Some(AccountAction::Retry)));
}

#[test]
fn the_account_lists_its_workspaces_with_a_download_for_each_it_lacks() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let there = Id([1; 16]);
    let here = Id([2; 16]);
    let view = SignedInView {
        workspaces: vec![
            AccountWorkspace {
                workspace: there,
                name: "Field notes".into(),
                folder: None,
            },
            AccountWorkspace {
                workspace: here,
                name: "Garden".into(),
                folder: Some("/Users/ana/Garden".into()),
            },
        ],
        ..SignedInView::default()
    };
    account.show(AccountScreen {
        phase: AccountPhase::SignedIn(Box::new(view)),
        ..AccountScreen::default()
    });
    let picker = FakePicker::default();
    let empty = tempfile::tempdir().unwrap();
    picker.answer(Some(empty.path()));
    let mut harness = harness_with(app_data.path(), account.clone(), picker);
    harness.get_by_role_and_label(Role::Group, "Your workspaces");
    harness.get_by_label("In /Users/ana/Garden");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Download Garden")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Download Field notes")
        .click_accesskit();
    harness.run_steps(2);
    assert_eq!(
        account.taken().first(),
        Some(&AccountAction::Download {
            workspace: there,
            folder: empty.path().to_owned()
        })
    );
}

#[test]
fn a_listed_download_can_be_cancelled() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let there = Id([1; 16]);
    account.show(AccountScreen {
        phase: AccountPhase::SignedIn(Box::new(SignedInView {
            workspaces: vec![AccountWorkspace {
                workspace: there,
                name: "Field notes".into(),
                folder: None,
            }],
            downloading: Some(there),
            ..SignedInView::default()
        })),
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_label("Downloading\u{2026}");
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click_accesskit();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::CancelDownload]);
}

#[test]
fn a_joined_download_can_be_cancelled() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen {
        invitation: Some(InvitationView {
            workspace: "Field notes".into(),
            inviter: "Ana".into(),
            role: "editor".into(),
            stage: InvitationStage::Joined { downloading: true },
        }),
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click_accesskit();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::CancelDownload]);
}

#[test]
fn a_device_waiting_for_its_server_says_noura_keeps_trying() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        can_retry: true,
        reconnecting: true,
        problem: Some("The sync server can't be reached. Try again in a moment.".into()),
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_label("Noura keeps trying the server.");
    harness
        .get_by_role_and_label(Role::Button, "Try again")
        .click_accesskit();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::Retry]);
}

/// The one main button while signed out, for an account you have or a new
/// one.
const CONTINUE: &str = "Continue in your browser";

/// No address means Noura's own server, so it's folded like it and signing
/// in works.
#[test]
fn an_empty_server_address_signs_in_to_noura_s_own_server() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen::default());
    let mut harness = harness_with(app_data.path(), account.clone(), FakePicker::default());
    assert!(harness.query_by_label("Server address").is_none());
    harness
        .get_by_role_and_label(Role::Button, CONTINUE)
        .click();
    support::idle(&mut harness);
    assert_eq!(account.taken(), vec![AccountAction::SignIn]);
}

/// Without an account backend the app still judges the address you type.
#[test]
fn clearing_the_server_address_is_no_problem() {
    let app_data = tempfile::tempdir().unwrap();
    let app = App::launch(app_data.path());
    app.account_action(AccountAction::SetServer("nonsense".into()));
    assert!(app.account().server_problem.is_some());
    app.account_action(AccountAction::SetServer(" ".into()));
    assert_eq!(app.account().server_problem, None);
}

#[test]
fn signed_out_shows_one_way_in_and_keeps_the_server_and_recovery_closed() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen {
        server: app_core::account::live::DEFAULT_SERVER.into(),
        ..AccountScreen::default()
    });
    let picker = FakePicker::default();
    let mut harness = harness_with(app_data.path(), account.clone(), picker.clone());
    harness.get_by_role_and_label(Role::Group, "Sign in or create an account");
    let closed = |harness: &Harness<'static, NouraUi>, label: &str| {
        harness
            .get_by_role_and_label(Role::Button, label)
            .accesskit_node()
            .data()
            .is_expanded()
            == Some(false)
    };
    assert!(closed(&harness, "Use another server"));
    assert!(closed(&harness, "Recover with a kit"));
    assert!(harness.query_by_label("Server address").is_none());
    assert!(harness.query_by_label("Kit secret").is_none());
    // An invitation is as easy to find as signing in.
    let link = harness.get_by_role_and_label(Role::TextInput, "Invitation link");
    let recovery = harness.get_by_role_and_label(Role::Button, "Recover with a kit");
    assert!(link.rect().bottom() <= recovery.rect().top());

    harness
        .get_by_role_and_label(Role::Button, CONTINUE)
        .click();
    support::idle(&mut harness);
    assert_eq!(account.taken(), vec![AccountAction::SignIn]);

    harness
        .get_by_role_and_label(Role::Button, "Use another server")
        .click();
    support::idle(&mut harness);
    harness.get_by_role_and_label(Role::TextInput, "Server address");

    // The kit comes from the system's file dialog.
    harness
        .get_by_role_and_label(Role::Button, "Recover with a kit")
        .click();
    support::idle(&mut harness);
    let kit = app_data.path().join("Noura recovery kit.noura-kit");
    picker.answer_files(std::slice::from_ref(&kit));
    harness
        .get_by_role_and_label(Role::Button, "Choose kit file")
        .click_accesskit();
    support::idle(&mut harness);
    harness.get_by_label("Noura recovery kit.noura-kit");
    let recover = |harness: &Harness<'static, NouraUi>| {
        harness
            .get_by_role_and_label(Role::Button, "Recover")
            .accesskit_node()
            .is_disabled()
    };
    assert!(recover(&harness), "it waits for the secret");
    let secret = harness.get_by_role_and_label(Role::PasswordInput, "Kit secret");
    secret.focus();
    secret.type_text("correct horse");
    support::idle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Recover")
        .click_accesskit();
    support::idle(&mut harness);
    assert_eq!(
        account.taken(),
        vec![AccountAction::Recover {
            path: kit,
            secret: "correct horse".into()
        }]
    );
    assert!(harness.unnamed_widgets().is_empty());
}

#[test]
fn another_server_stays_in_view_with_what_is_wrong_with_it() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen {
        server: "http://sync.example.com".into(),
        server_problem: Some("The server's address must start with https://.".into()),
        ..AccountScreen::default()
    });
    let harness = harness(app_data.path(), account);
    harness.get_by_role_and_label(Role::TextInput, "Server address");
    harness.get_by_role_and_label(
        Role::Alert,
        "The server's address must start with https://.",
    );
    assert!(
        harness
            .get_by_role_and_label(Role::Button, CONTINUE)
            .accesskit_node()
            .is_disabled(),
        "plain HTTP away from loopback"
    );
}

#[test]
fn a_profile_that_lost_its_old_device_is_asked_to_sign_in_again_over_the_button() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        problem: Some(app_core::account::SIGN_IN_AGAIN.into()),
        ..AccountScreen::default()
    });
    let harness = harness(app_data.path(), account.clone());
    let message = harness.get_by_label(app_core::account::SIGN_IN_AGAIN);
    let button = harness.get_by_role_and_label(Role::Button, CONTINUE);
    let message_bounds = message.accesskit_node().bounding_box().unwrap();
    let button_bounds = button.accesskit_node().bounding_box().unwrap();
    assert!(
        message_bounds.y1 <= button_bounds.y0,
        "Sign in to sync again. sits over the sign-in button"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Alert, app_core::account::SIGN_IN_AGAIN)
            .is_none()
    );
}

#[test]
fn the_account_screen_shows_readable_devices_and_no_fingerprints() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices(),
        ..SignedInView::default()
    }));
    let harness = harness(app_data.path(), account);
    let devices = harness.get_by_role_and_label(Role::Group, "Devices");
    devices.get_by_label("This computer");
    devices.get_by_label("Device");
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Account")
            .is_none(),
        "no account fingerprint group"
    );
    for fingerprint in [LAPTOP, PHONE, ACCOUNT] {
        assert_no_fingerprint(&harness, fingerprint);
    }
}

/// Every device row shows its name on one line. Removed devices and
/// revoked kits leave the list.
#[test]
fn each_device_row_shows_its_name() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let device = |id: u8, recovery: bool, removed: bool| DeviceEntry {
        device: Id([id; 16]),
        fingerprint: PHONE.into(),
        display_name: None,
        duplicate_index: None,
        this_device: id == 1,
        recovery,
        removed,
    };
    account.show(signed_in(SignedInView {
        devices: vec![
            device(1, false, false),
            device(2, false, false),
            device(3, false, false),
            device(4, true, false),
            device(5, false, true),
            device(6, true, true),
        ],
        ..SignedInView::default()
    }));
    let harness = harness(app_data.path(), account);
    let devices = harness.get_by_role_and_label(Role::Group, "Devices");
    let lines: Vec<String> = devices
        .query_all(By::new().role(Role::Label))
        .filter_map(|line| line.accesskit_node().value())
        .collect();
    assert_eq!(
        lines[lines.len() - 4..],
        ["This computer", "Device", "Device", "Recovery kit"]
    );
    assert!(lines.len() <= 5, "{lines:?}");
    for code in [
        "01010101",
        "02020202",
        "Removed device",
        "Revoked recovery kit",
    ] {
        assert!(devices.query_by_label(code).is_none(), "{code}");
        assert!(
            !lines.iter().any(|line| line.contains(code)),
            "{code}: {lines:?}"
        );
    }
}

#[test]
fn the_default_server_card_is_omitted() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let server = app_core::account::live::DEFAULT_SERVER;
    account.show(AccountScreen {
        server: server.into(),
        phase: AccountPhase::SignedIn(Box::new(SignedInView {
            devices: devices(),
            ..SignedInView::default()
        })),
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Server")
            .is_none()
    );
    assert!(harness.query_by_label(server).is_none());

    account.show(signed_in(SignedInView {
        devices: devices(),
        ..SignedInView::default()
    }));
    harness.run();
    harness.get_by_role_and_label(Role::Group, "Server");
    harness.get_by_label("https://sync.example.com");
}

#[test]
fn signed_in_shows_the_account_its_devices_and_their_actions() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices(),
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_label("https://sync.example.com");
    let devices = harness.get_by_role_and_label(Role::Group, "Devices");
    devices.get_by_label("This computer");
    devices.get_by_label("Device");
    harness.get_by_label(KIT_WARNING);
    assert_no_fingerprint(&harness, LAPTOP);
    assert_no_fingerprint(&harness, PHONE);
    assert_no_fingerprint(&harness, ACCOUNT);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Account")
            .is_none(),
        "the account fingerprint group is gone"
    );
    let removes = harness
        .query_all_by_role_and_label(Role::Button, "Remove")
        .count();
    assert_eq!(removes, 1, "only another device has Remove");
    harness
        .get_by_role_and_label(Role::Button, "Remove")
        .click_accesskit();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Sign out")
        .click_accesskit();
    harness.run();
    assert_eq!(
        account.taken(),
        vec![AccountAction::Remove(Id([2; 16])), AccountAction::SignOut]
    );
    assert!(harness.unnamed_widgets().is_empty());
}

#[test]
fn after_a_removal_the_removed_devices_changes_show_with_their_undo() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let kept = "Device 1111 2222 changed a member's role in workspace 0a0b0c0d, and that stays. Your role can undo it.";
    let stuck = "Device 1111 2222 transferred ownership in workspace 0a0b0c0d, and that stays. Your role can't undo it.";
    account.show(signed_in(SignedInView {
        devices: devices(),
        removed_changes: vec![kept.into(), stuck.into()],
        offer_kit: true,
        ..SignedInView::default()
    }));
    let harness = harness(app_data.path(), account);
    harness.get_by_role_and_label(Role::Group, "Changes your removed devices made");
    harness.get_by_label(kept);
    harness.get_by_label(stuck);
    harness.get_by_label("Your devices changed. Export a new kit.");
}

#[test]
fn the_device_list_alerts_and_signs_out_a_device_nobody_approved() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let unknown =
        "A device that nobody approved signed in to your account: Device 02020202.".to_owned();
    let changed = "Device 1111 2222 changed a member's role in workspace 0a0b0c0d at revision 4.";
    account.show(signed_in(SignedInView {
        devices: devices(),
        alerts: vec![
            AlertEntry {
                text: unknown.clone(),
                end_sessions: Some(Id([9; 16])),
                check_again: None,
            },
            AlertEntry {
                text: changed.into(),
                end_sessions: None,
                check_again: None,
            },
        ],
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_role_and_label(Role::Alert, &unknown);
    harness.get_by_role_and_label(Role::Alert, changed);
    assert_no_fingerprint(&harness, PHONE);
    let sign_outs = harness
        .query_all_by_role_and_label(Role::Button, "Sign out")
        .count();
    assert_eq!(
        sign_outs, 2,
        "the unknown card's alert and the Sign out card offer it"
    );
    harness
        .query_all_by_role_and_label(Role::Button, "Sign out")
        .next()
        .unwrap()
        .click_accesskit();
    harness.run();
    assert_eq!(
        account.taken(),
        vec![AccountAction::EndSessions(Id([9; 16]))]
    );
    assert!(harness.unnamed_widgets().is_empty());
}

#[test]
fn the_keyboard_reaches_approve_and_codes_match_on_both_devices() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices()[..1].to_vec(),
        requests: vec![RequestEntry {
            device: Id([2; 16]),
            fingerprint: PHONE.into(),
            display_name: Some("Travel iPad".into()),
            duplicate_index: None,
        }],
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_label("Travel iPad");
    assert!(harness.query_by_label("Device 02020202").is_none());
    assert_no_fingerprint(&harness, PHONE);
    let mut reached = false;
    for _ in 0..40 {
        harness.key_press(Key::Tab);
        harness.run();
        if harness
            .get_by_role_and_label(Role::Button, "Approve")
            .is_focused()
        {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches Approve");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::Approve(0)]);

    // The new device revealed its nonce: both screens show one code.
    account.show(signed_in(SignedInView {
        devices: devices(),
        approval: Some(ApprovalView {
            device: Id([2; 16]),
            fingerprint: PHONE.into(),
            display_name: Some("Travel iPad".into()),
            duplicate_index: None,
            code: Some("0123 4567".into()),
        }),
        ..SignedInView::default()
    }));
    harness.run();
    harness.get_by_label("Approving Travel iPad.");
    harness.get_by_label("0123 4567");
    assert_no_fingerprint(&harness, PHONE);
    let mut reached = false;
    for _ in 0..40 {
        harness.key_press(Key::Tab);
        harness.run();
        if harness
            .get_by_role_and_label(Role::Button, "Codes match")
            .is_focused()
        {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches Codes match");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::ConfirmApproval]);

    // On the new device.
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        phase: AccountPhase::WaitingForApproval {
            fingerprint: PHONE.into(),
            code: Some("0123 4567".into()),
            confirmed: false,
        },
        ..AccountScreen::default()
    });
    harness.run();
    harness.get_by_label("0123 4567");
    assert_no_fingerprint(&harness, PHONE);
    let mut reached = false;
    for _ in 0..40 {
        harness.key_press(Key::Tab);
        harness.run();
        if harness
            .get_by_role_and_label(Role::Button, "Codes match")
            .is_focused()
        {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches Codes match on the new device");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::ConfirmCode]);
}

#[test]
fn the_export_screen_asks_you_to_keep_the_kit_and_secret_apart() {
    let app_data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices(),
        offer_kit: true,
        ..SignedInView::default()
    }));
    let picker = FakePicker::default();
    picker.answer(Some(folder.path()));
    let mut harness = harness_with(app_data.path(), account.clone(), picker);
    harness.get_by_label(KIT_WARNING);
    harness.get_by_label("Your devices changed. Export a new kit.");
    harness
        .get_by_role_and_label(Role::Button, "Export recovery kit")
        .click_accesskit();
    harness.run();
    assert_eq!(
        account.taken(),
        vec![AccountAction::ExportKit(
            folder.path().join("Noura recovery kit.noura-kit")
        )]
    );

    account.show(signed_in(SignedInView {
        devices: devices(),
        kit: Some(KitView {
            path: folder.path().join("Noura recovery kit.noura-kit"),
            secret: zeroize::Zeroizing::new("ABCD EFGH IJKL MNOP QRST UVWX YZ23 4567".into()),
        }),
        ..SignedInView::default()
    }));
    harness.run();
    harness.get_by_label("Write this secret down now. Noura won\u{2019}t show it again:");
    harness.get_by_label("ABCD EFGH IJKL MNOP QRST UVWX YZ23 4567");
    harness
        .get_by_role_and_label(Role::Button, "I wrote it down")
        .click_accesskit();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::DismissKit]);
}

#[test]
fn account_actions_have_no_repeated_group_heading() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices(),
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account.clone());
    for heading in ["Sign out", "Delete account"] {
        assert!(
            harness
                .query_by_role_and_label(Role::Group, heading)
                .is_none(),
            "{heading}"
        );
        harness.get_by_role_and_label(Role::Button, heading);
    }
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    account.show(signed_in(SignedInView {
        devices: devices(),
        sign_out: Some(SignOutView { last_device: false }),
        ..SignedInView::default()
    }));
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Sign out")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Sign out")
        .click_accesskit();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::ConfirmSignOut]);
}

#[test]
fn signing_out_the_last_device_warns_first() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices()[..1].to_vec(),
        sign_out: Some(SignOutView { last_device: true }),
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account.clone());
    assert!(
        harness.query_by_label("Your files stay.").is_none(),
        "the confirmation says no filler"
    );
    harness.get_by_role_and_label(
        Role::Alert,
        "This is your last device. After you sign out, you need your recovery kit or a device reset to read synced data.",
    );
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click_accesskit();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::CancelSignOut]);
}

#[test]
fn deleting_an_account_confirms_first() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices()[..1].to_vec(),
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account.clone());
    harness
        .get_by_role_and_label(Role::Button, "Delete account")
        .click_accesskit();
    harness.run();
    harness.get_by_role_and_label(Role::Dialog, "Delete account");
    harness.get_by_label(
        "This permanently deletes your cloud account and synced copies, while files on this computer stay intact.",
    );
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click_accesskit();
    harness.run();
    assert!(account.taken().is_empty());

    harness
        .get_by_role_and_label(Role::Button, "Delete account")
        .click_accesskit();
    harness.run();
    let dialog = harness.get_by_role_and_label(Role::Dialog, "Delete account");
    let confirm = dialog.get_by_role_and_label(Role::Button, "Delete account");
    confirm.click_accesskit();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::DeleteAccount]);
}

#[test]
fn a_device_that_couldnt_connect_offers_to_try_again() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let problem = "The sync server can't be reached. Try again in a moment.";
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        problem: Some(problem.into()),
        can_retry: true,
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_role_and_label(Role::Alert, problem);
    harness
        .get_by_role_and_label(Role::Button, "Try again")
        .click_accesskit();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, CONTINUE)
        .click_accesskit();
    harness.run();
    assert_eq!(
        account.taken(),
        vec![AccountAction::Retry, AccountAction::SignIn]
    );
    assert!(harness.unnamed_widgets().is_empty());
}

#[test]
fn a_session_that_ended_asks_to_sign_in_again_without_try_again() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let problem = app_core::account::SESSION_ENDED;
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        problem: Some(problem.into()),
        can_retry: true,
        ..AccountScreen::default()
    });
    let harness = harness(app_data.path(), account);
    harness.get_by_role_and_label(Role::Alert, problem);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Try again")
            .is_none()
    );
    assert!(
        harness
            .query_by_label("This computer couldn\u{2019}t connect.")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Connect again")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Button, CONTINUE);
}

#[test]
fn a_removed_computer_signs_in_as_a_new_device() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        phase: AccountPhase::Removed { by: LAPTOP.into() },
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_label("Another of your devices removed this computer. It stopped syncing.");
    assert_no_fingerprint(&harness, LAPTOP);
    harness
        .get_by_role_and_label(Role::Button, "Sign in as a new device")
        .click_accesskit();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::SignIn]);
}

#[test]
fn the_recovery_review_shows_members_unverified_workspaces_and_your_devices() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let change = "Your account: add_device by device 22222222.";
    let members = "Workspace 33333333 has these members: your account, account 55555555.";
    let unverified = "Noura couldn't verify workspace 66666666, so the recovery leaves it out.";
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        phase: AccountPhase::Recovering(RecoveryView {
            changes: vec![change.into()],
            members: vec![members.into()],
            unverified: vec![unverified.into()],
            devices: vec![(Id([2; 16]), "Device 02020202".into())],
            keep: BTreeSet::new(),
        }),
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_label(change);
    harness.get_by_role_and_label(Role::Group, "Workspaces your kit doesn\u{2019}t list");
    harness.get_by_label(members);
    harness.get_by_role_and_label(Role::Alert, unverified);
    assert_no_fingerprint(&harness, PHONE);
    harness
        .get_by_role_and_label(Role::CheckBox, "Keep Device 02020202")
        .click_accesskit();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Recover")
        .click_accesskit();
    harness.run();
    assert_eq!(
        account.taken(),
        vec![
            AccountAction::ToggleKeep(Id([2; 16])),
            AccountAction::ConfirmRecovery
        ]
    );
    assert!(harness.unnamed_widgets().is_empty());
}

#[test]
fn replacing_a_kit_lists_the_devices_it_recovered_with_keep_choices() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let added = "Account 77777777 joined workspace 33333333 after you exported the kit.";
    account.show(signed_in(SignedInView {
        devices: vec![
            DeviceEntry {
                device: Id([1; 16]),
                fingerprint: LAPTOP.into(),
                display_name: Some("Raph's MacBook Pro".into()),
                duplicate_index: None,
                this_device: true,
                recovery: false,
                removed: false,
            },
            DeviceEntry {
                device: Id([2; 16]),
                fingerprint: PHONE.into(),
                display_name: Some("Studio Mac".into()),
                duplicate_index: None,
                this_device: false,
                recovery: false,
                removed: false,
            },
        ],
        added_members: vec![added.into()],
        kit_replacement: Some(KitReplacementView {
            path: app_data.path().join("Noura recovery kit.noura-kit"),
            devices: vec![(Id([2; 16]), "Studio Mac".into())],
            keep: BTreeSet::new(),
        }),
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_role_and_label(Role::Group, "Members added since your kit");
    harness.get_by_label(added);
    harness.get_by_role_and_label(Role::Group, "Replace your recovery kit");
    assert_no_fingerprint(&harness, PHONE);
    harness
        .get_by_role_and_label(Role::CheckBox, "Keep Studio Mac")
        .click_accesskit();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Export new kit")
        .click_accesskit();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Keep current kit")
        .click_accesskit();
    harness.run();
    assert_eq!(
        account.taken(),
        vec![
            AccountAction::ToggleKeep(Id([2; 16])),
            AccountAction::ConfirmExportKit,
            AccountAction::CancelExportKit
        ]
    );
    assert!(harness.unnamed_widgets().is_empty());
}

fn invitation(stage: InvitationStage) -> Option<InvitationView> {
    Some(InvitationView {
        workspace: "Field notes".into(),
        inviter: "Ana".into(),
        role: "editor".into(),
        stage,
    })
}

const LINK: &str = "https://sync.example.com/invite/AAAA#BBBB";

/// The invitee's path through the section: paste the link, read who
/// invited you, sign in and accept, compare the code, choose a folder.
#[test]
fn an_invitee_pastes_a_link_accepts_and_compares_the_code() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let picker = FakePicker::default();
    let folder = tempfile::tempdir().unwrap();
    picker.answer(Some(folder.path()));
    let mut harness = harness_with(app_data.path(), account.clone(), picker);

    harness.get_by_label("Invitation link").focus();
    harness.run();
    harness.get_by_label("Invitation link").type_text(LINK);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Open link")
        .click();
    harness.run();
    assert_eq!(
        account.taken().last(),
        Some(&AccountAction::OpenInvitation(LINK.into()))
    );

    // A wrong secret or a tampered context says one generic thing.
    account.show(AccountScreen {
        problem: Some(app_core::sync::invitations::INVITATION_UNUSABLE.into()),
        ..AccountScreen::default()
    });
    harness.run();
    harness.get_by_role_and_label(
        Role::Alert,
        "This invitation link doesn't work. Ask for a new one.",
    );

    account.show(AccountScreen {
        invitation: invitation(InvitationStage::Opened),
        ..AccountScreen::default()
    });
    harness.run();
    harness.get_by_label("Ana invited you to Field notes as an editor.");
    harness
        .get_by_role_and_label(Role::Button, "Sign in and accept")
        .click();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::AcceptInvitation]);

    account.show(AccountScreen {
        invitation: invitation(InvitationStage::Opened),
        ..signed_in(SignedInView::default())
    });
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Sign in and accept")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Button, "Accept");

    account.show(AccountScreen {
        invitation: invitation(InvitationStage::Waiting {
            fingerprint: LAPTOP.into(),
            code: None,
            confirmed: false,
        }),
        ..signed_in(SignedInView::default())
    });
    harness.run();
    harness.get_by_label("Waiting for Ana to approve this computer.");
    assert_no_fingerprint(&harness, LAPTOP);

    account.show(AccountScreen {
        invitation: invitation(InvitationStage::Waiting {
            fingerprint: LAPTOP.into(),
            code: Some("1234 5678".into()),
            confirmed: false,
        }),
        ..signed_in(SignedInView::default())
    });
    harness.run();
    harness.get_by_label("Compare this code with Ana:");
    harness.get_by_label("1234 5678");
    assert_no_fingerprint(&harness, LAPTOP);
    harness
        .get_by_role_and_label(Role::Button, "Codes match")
        .click();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::ConfirmInvitationCode]);

    account.show(AccountScreen {
        invitation: invitation(InvitationStage::Joined { downloading: false }),
        ..signed_in(SignedInView::default())
    });
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Choose a folder")
        .click();
    for _ in 0..200 {
        harness.step();
        if folder.path().join(".noura").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        account.taken(),
        vec![AccountAction::DownloadInvited(folder.path().to_owned())]
    );
    let names: Vec<_> = std::fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(
        names,
        vec![".noura"],
        "the folder stays empty for the download"
    );
}

/// A computer whose chain a reset retired says so without showing the new
/// fingerprint and offers to come back as a new device.
#[test]
fn a_retired_device_signs_in_again_without_showing_a_fingerprint() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        phase: AccountPhase::Retired {
            fingerprint: ACCOUNT.into(),
        },
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    harness.run();
    assert!(
        harness
            .query_all_by_label("Your account\u{2019}s devices were reset")
            .next()
            .is_some()
    );
    assert_no_fingerprint(&harness, ACCOUNT);
    harness
        .get_by_role_and_label(Role::Button, "Sign in as a new device")
        .click_accesskit();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::SignIn]);
}

/// Reset devices: the code field, then each workspace that has to accept
/// it, and the acceptance on another account's device.
#[test]
fn the_reset_screens_ask_for_the_code_and_show_what_comes_next() {
    use app_core::account::ResetWait;

    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(AccountScreen {
        server: "https://sync.example.com".into(),
        phase: AccountPhase::ResetCode,
        ..AccountScreen::default()
    });
    let mut harness = harness(app_data.path(), account.clone());
    harness.run();
    assert!(harness.query_by_label("Reset devices").is_some());

    account.show(signed_in(SignedInView {
        devices: devices(),
        reset_fingerprint: Some(ACCOUNT.into()),
        reset_waits: vec![ResetWait {
            workspace: "66666666".into(),
            code: Some("1234 5678".into()),
            confirmed: false,
            set_up_again: true,
        }],
        ..SignedInView::default()
    }));
    harness.run();
    assert!(harness.query_by_label("Workspace 66666666").is_some());
    assert_no_fingerprint(&harness, ACCOUNT);
    harness.get_by_label("Codes match").click();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::ConfirmResetWait(0)]);
    harness.get_by_label("Start over").click();
    harness.run();
    assert!(
        account.taken().is_empty(),
        "it asks before starting the workspace over"
    );
    let dialog = harness.get_by_role_and_label(Role::Dialog, "Start over");
    dialog.get_by_role_and_label(
        Role::Label,
        "Starting over keeps your files and creates a new workspace. You invite members again, and share links, history and restricted folder choices reset.",
    );
    dialog.get_by_role_and_label(
        Role::Label,
        "Closing the old workspace on the server can't be undone.",
    );
    dialog.get_by_role_and_label(Role::Button, "Cancel").click();
    harness.run();
    assert!(account.taken().is_empty(), "Cancel sends nothing");
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Start over")
            .is_none()
    );
    harness.get_by_label("Start over").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Dialog, "Start over")
        .get_by_role_and_label(Role::Button, "Start over")
        .click();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::SetUpAfterReset(0)]);

    account.show(signed_in(SignedInView {
        devices: devices(),
        reset_requests: vec![RequestEntry {
            device: Id([2; 16]),
            fingerprint: PHONE.into(),
            display_name: None,
            duplicate_index: None,
        }],
        alerts: vec![AlertEntry {
            text: "The devices of account 11111111 changed.".into(),
            end_sessions: None,
            check_again: Some(Id([9; 16])),
        }],
        ..SignedInView::default()
    }));
    harness.run();
    harness.get_by_label("Check again").click();
    harness.run();
    assert!(
        account
            .taken()
            .iter()
            .any(|action| matches!(action, AccountAction::CheckChainAgain(_)))
    );
    assert!(
        harness
            .query_all_by_label("The devices of account 11111111 changed.")
            .next()
            .is_some()
    );
    harness
        .get_by_role_and_label(Role::Button, "Accept")
        .click();
    harness.run();
    assert!(
        account
            .taken()
            .iter()
            .any(|action| matches!(action, AccountAction::AcceptReset(0)))
    );
}

/// The Plan group shows the plan, its storage, the workspaces over it with
/// Keep synced, and Upgrade, which opens the browser (§20).
#[test]
fn the_plan_group_offers_upgrade_and_keeping_a_workspace_synced() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices(),
        plan: Some(app_core::account::PlanView {
            plan: "free".into(),
            used: 12_300_000,
            storage: Some(100_000_000),
            past_due: false,
            paid: false,
            over_plan: vec![app_core::account::OverPlanEntry {
                workspace: Id([9; 16]),
                name: Some("Garden".into()),
                closes_at: Some(1_803_600_000),
            }],
        }),
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_role_and_label(Role::Group, "Plan");
    harness.get_by_label("Free");
    harness.get_by_label("12.3 MB of 100 MB used");
    harness.get_by_label("Garden is read-only. Its synced copy closes February 26, 2027.");
    assert!(harness.query_by_label("Manage billing").is_none());
    harness
        .get_by_role_and_label(Role::Button, "Keep synced")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Upgrade")
        .click();
    harness.run();
    let taken = account.taken();
    assert!(matches!(
        taken.as_slice(),
        [AccountAction::KeepSynced(id), AccountAction::Upgrade] if *id == Id([9; 16])
    ));
}

/// A paying account gets Manage billing, and a failed payment says so.
#[test]
fn a_paid_plan_offers_manage_billing() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices(),
        plan: Some(app_core::account::PlanView {
            plan: "plus_year".into(),
            used: 2_000_000_000,
            storage: Some(10_000_000_000),
            past_due: true,
            paid: true,
            over_plan: Vec::new(),
        }),
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account.clone());
    harness.get_by_label("Plus, yearly");
    harness.get_by_role_and_label(
        Role::Alert,
        "Your last payment failed. Update your payment method in Manage billing.",
    );
    assert!(harness.query_by_label("Upgrade").is_none());
    harness
        .get_by_role_and_label(Role::Button, "Manage billing")
        .click();
    harness.run();
    assert!(matches!(
        account.taken().last(),
        Some(AccountAction::ManageBilling)
    ));
}

/// A server that sells no plans shows no Plan group.
#[test]
fn without_plans_the_section_shows_no_plan() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: devices(),
        ..SignedInView::default()
    }));
    let harness = harness(app_data.path(), account);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Plan")
            .is_none()
    );
}

/// The account's thread words its lines in English, and the section shows
/// them in your language.
#[test]
fn the_account_reads_in_french_and_spanish() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let unnamed = Id([6; 16]);
    account.show(signed_in(SignedInView {
        devices: devices(),
        workspaces: vec![AccountWorkspace {
            workspace: unnamed,
            name: "Workspace 06060606".into(),
            folder: None,
        }],
        plan: Some(app_core::account::PlanView {
            plan: "free".into(),
            used: 12_300_000,
            storage: Some(100_000_000),
            past_due: false,
            paid: false,
            over_plan: vec![app_core::account::OverPlanEntry {
                workspace: unnamed,
                name: None,
                closes_at: Some(1_803_600_000),
            }],
        }),
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account);
    for (language, lines) in [
        (
            app_core::LanguageChoice::Fr,
            [
                "Espace de travail 06060606",
                "Gratuit",
                "12.3 Mo sur 100 Mo utilisés",
                "Un espace de travail est en lecture seule. Sa copie synchronisée se ferme le 26 février 2027.",
                "Conservez la trousse et son secret séparément.",
            ],
        ),
        (
            app_core::LanguageChoice::Es,
            [
                "Espacio de trabajo 06060606",
                "Gratis",
                "12.3 MB de 100 MB usados",
                "Un espacio de trabajo es de solo lectura. Su copia sincronizada cierra el 26 de febrero de 2027.",
                "Guarda el kit y su secreto por separado.",
            ],
        ),
    ] {
        harness.state_mut().app_mut().set_language(language);
        harness.run();
        for line in lines {
            harness.get_by_label(line);
        }
    }
}

/// The browser sign-in screen shows the code and device URL, opens the
/// browser on demand, copies the link, and names every widget cleanly.
#[test]
fn signing_in_shows_link_with_open_browser_and_copy_link() {
    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    let uri = "https://sync.noura.app/device";
    account.show(AccountScreen {
        server: "https://sync.noura.app".into(),
        phase: AccountPhase::SigningIn {
            user_code: "ABCD-1234".into(),
            verification_uri: uri.into(),
        },
        ..AccountScreen::default()
    });
    let system = support::FakeSystem::new(app_core::Platform::current());
    let app = App::launch_with(app_data.path(), system.clone());
    app.set_account_backend(account.clone());
    let mut harness = support::settings_window(
        app,
        Some(settings_section::SYNC_ACCOUNT),
        FakePicker::default(),
    );

    harness.get_by_role_and_label(Role::Group, "Signing in");
    harness.get_by_label("Sign in in your browser and enter this code:");
    harness.get_by_label("ABCD-1234");
    harness.get_by_label(uri);
    assert!(harness.unnamed_widgets().is_empty());

    harness
        .get_by_role_and_label(Role::Button, "Open browser")
        .click();
    harness.run();
    assert!(
        system
            .calls()
            .iter()
            .any(|call| call == &format!("browse {uri}")),
        "expected Open browser to launch {uri}, got {:?}",
        system.calls()
    );

    harness
        .state_mut()
        .app_mut()
        .set_language(app_core::LanguageChoice::Fr);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Ouvrir le navigateur");
    harness.get_by_role_and_label(Role::Button, "Copier le lien");

    harness
        .state_mut()
        .app_mut()
        .set_language(app_core::LanguageChoice::Es);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Abrir navegador");
    harness.get_by_role_and_label(Role::Button, "Copiar enlace");

    harness
        .state_mut()
        .app_mut()
        .set_language(app_core::LanguageChoice::En);
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Copy link")
        .click();
    harness.step();
    assert!(
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .any(|command| matches!(command, egui::OutputCommand::CopyText(text) if text == uri))
    );
    harness.step();
    harness.get_by_role_and_label(Role::Button, "Copied");
    assert!(harness.unnamed_widgets().is_empty());

    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    harness.run();
    assert_eq!(account.taken(), vec![AccountAction::CancelSignIn]);
}

/// Real encrypted computer names show in Devices, New devices, Approval, and
/// Removal, with a muted "This device" subtitle and inline Rename on the
/// current device, no raw hex IDs, and user-supplied names untouched in FR/ES.
#[test]
fn real_device_names_inline_rename_and_localization() {
    use app_core::account::RemovalView;

    let app_data = tempfile::tempdir().unwrap();
    let account = Arc::new(FakeAccount::default());
    account.show(signed_in(SignedInView {
        devices: vec![
            DeviceEntry {
                device: Id([1; 16]),
                fingerprint: LAPTOP.into(),
                display_name: Some("Home".into()),
                duplicate_index: None,
                this_device: true,
                recovery: false,
                removed: false,
            },
            DeviceEntry {
                device: Id([2; 16]),
                fingerprint: PHONE.into(),
                display_name: Some("Device".into()),
                duplicate_index: None,
                this_device: false,
                recovery: false,
                removed: false,
            },
        ],
        removal: Some(RemovalView {
            target: Id([2; 16]),
            label: "Device".into(),
            with_it: vec![],
            keep: BTreeSet::new(),
        }),
        ..SignedInView::default()
    }));
    let mut harness = harness(app_data.path(), account.clone());
    let devices_group = harness.get_by_role_and_label(Role::Group, "Devices");
    devices_group.get_by_label("Home");
    devices_group.get_by_label("This device");
    devices_group.get_by_label("Device");
    assert!(harness.query_by_label("01010101").is_none());
    assert!(harness.query_by_label("02020202").is_none());
    assert!(harness.unnamed_widgets().is_empty());

    // Switch to French: user-supplied names "Home" and "Device" stay untranslated,
    // while "This device" and "Rename" localize.
    harness
        .state_mut()
        .app_mut()
        .set_language(app_core::LanguageChoice::Fr);
    harness.run();
    let devices_fr = harness.get_by_role_and_label(Role::Group, "Appareils");
    devices_fr.get_by_label("Home");
    devices_fr.get_by_label("Cet appareil");
    devices_fr.get_by_label("Device");
    devices_fr.get_by_role_and_label(Role::Button, "Renommer");
    let remove_fr = harness.get_by_role_and_label(Role::Group, "Retirer un appareil");
    remove_fr.get_by_label("Device");

    // Back to English: click Rename, cancel first, then rename and save.
    harness
        .state_mut()
        .app_mut()
        .set_language(app_core::LanguageChoice::En);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Rename")
        .click_accesskit();
    harness.run();
    harness.get_by_role_and_label(Role::TextInput, "Device name");
    assert!(harness.unnamed_widgets().is_empty());
    let devices_editing = harness.get_by_role_and_label(Role::Group, "Devices");
    devices_editing
        .get_by_role_and_label(Role::Button, "Cancel")
        .click_accesskit();
    harness.run();
    assert!(account.taken().is_empty(), "Cancel sends no action");

    harness
        .get_by_role_and_label(Role::Button, "Rename")
        .click_accesskit();
    harness.run();
    let field = harness.get_by_role_and_label(Role::TextInput, "Device name");
    field.focus();
    field.type_text(" Studio");
    harness.run();
    let devices_editing = harness.get_by_role_and_label(Role::Group, "Devices");
    devices_editing
        .get_by_role_and_label(Role::Button, "Save")
        .click_accesskit();
    harness.run();
    assert_eq!(
        account.taken(),
        vec![AccountAction::RenameDevice("Home Studio".into())]
    );
}
