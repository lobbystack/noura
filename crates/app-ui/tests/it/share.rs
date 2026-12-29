//! The share dialog through AccessKit (sync-v2.md §24): a signed-out
//! computer says that sharing needs an account; otherwise the dialog
//! creates and copies a link, lists the note's links with Copy, Update and
//! Revoke, and lists the workspace's links, flagging one whose creating
//! device left.

use crate::support;
use std::sync::{Arc, Mutex};

use app_core::App;
use app_core::shares::{
    Digest, LinkText, NEEDS_ACCOUNT, NoteLinkEntry, ShareAction, ShareBackend, ShareScreen,
    WorkspaceLinkEntry,
};
use app_ui::NouraUi;
use egui::{Key, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::FakePicker;

#[derive(Default)]
struct FakeShares {
    screen: Mutex<ShareScreen>,
    actions: Mutex<Vec<ShareAction>>,
}

impl FakeShares {
    fn taken(&self) -> Vec<ShareAction> {
        std::mem::take(&mut *self.actions.lock().unwrap())
    }
}

impl ShareBackend for FakeShares {
    fn screen(&self) -> ShareScreen {
        self.screen.lock().unwrap().clone()
    }

    fn act(&self, action: ShareAction) {
        if action == ShareAction::Copied {
            self.screen.lock().unwrap().copy = None;
        }
        self.actions.lock().unwrap().push(action);
    }

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

fn harness(app_data: &std::path::Path, shares: Arc<FakeShares>) -> Harness<'static, NouraUi> {
    let app = App::launch(app_data);
    app.set_share_backend(shares);
    support::settings_window(app, None, FakePicker::default())
}

#[test]
fn a_signed_out_computer_says_sharing_needs_an_account() {
    let app_data = tempfile::tempdir().unwrap();
    let shares = Arc::new(FakeShares::default());
    *shares.screen.lock().unwrap() = ShareScreen {
        open: true,
        note: "Plan".into(),
        unavailable: Some(NEEDS_ACCOUNT.into()),
        days: 30,
        ..ShareScreen::default()
    };
    let mut harness = harness(app_data.path(), shares.clone());
    harness.get_by_label(NEEDS_ACCOUNT);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Copy link")
            .is_none()
    );
    for (language, why) in [
        (
            app_core::LanguageChoice::Fr,
            "Connectez-vous et activez la synchronisation pour partager.",
        ),
        (
            app_core::LanguageChoice::Es,
            "Inicia sesión y activa la sincronización para compartir.",
        ),
        (app_core::LanguageChoice::En, NEEDS_ACCOUNT),
    ] {
        harness.state_mut().app_mut().set_language(language);
        harness.run();
        harness.get_by_label(why);
    }
    harness.get_by_role_and_label(Role::Button, "Done").click();
    harness.run();
    assert_eq!(shares.taken(), vec![ShareAction::Close]);
}

#[test]
fn the_dialog_creates_copies_and_revokes_links() {
    let app_data = tempfile::tempdir().unwrap();
    let shares = Arc::new(FakeShares::default());
    let own = Digest([1; 32]);
    let orphan = Digest([2; 32]);
    *shares.screen.lock().unwrap() = ShareScreen {
        open: true,
        note: "Plan".into(),
        days: 30,
        links: vec![NoteLinkEntry {
            token_hash: own,
            expires: "2026-11-29 10:00".into(),
            revision: 2,
        }],
        workspace_links: vec![
            WorkspaceLinkEntry {
                token_hash: own,
                label: "Link 01010101 from this computer".into(),
                expires: "2026-11-30 10:00".into(),
                expires_at: 1,
                own: true,
                creator_removed: false,
            },
            WorkspaceLinkEntry {
                token_hash: orphan,
                label: "Link 02020202 from device abcdabcd, which left the workspace".into(),
                expires: "2026-11-02 08:00".into(),
                expires_at: 1,
                own: false,
                creator_removed: true,
            },
        ],
        copy: Some(LinkText(
            "https://sync.example.com/s/token#keys".to_owned().into(),
        )),
        ..ShareScreen::default()
    };
    let mut harness = harness(app_data.path(), shares.clone());
    assert_eq!(
        shares.taken(),
        vec![ShareAction::Copied],
        "the new link is copied once"
    );
    harness.get_by_label("Share \u{201c}Plan\u{201d}");
    let note_expiry = harness
        .query_all_by_label("Expires 2026-11-29 10:00")
        .next()
        .expect("the note's link shows its expiry");
    assert_eq!(
        note_expiry.accesskit_node().description().as_deref(),
        Some("Version 2")
    );
    let workspace_expiry = harness.get_by_label("Expires 2026-11-30 10:00");
    assert_eq!(
        workspace_expiry.accesskit_node().description().as_deref(),
        Some("Link 01010101 from this computer")
    );
    harness.get_by_label("Expires 2026-11-02 08:00");
    assert_eq!(
        harness.get_all_by_label("Created on this computer").count(),
        2
    );
    harness.get_by_label("Created on another device");
    assert!(
        harness.query_by_label_contains("01010101").is_none(),
        "internal ids stay out of visible text"
    );
    let slider = harness.get_by_role_and_label(Role::Slider, "Link expiry");
    assert_eq!(slider.accesskit_node().numeric_value(), Some(30.0));
    slider.focus();
    harness.run();
    harness.key_press(Key::ArrowLeft);
    harness.run();
    assert_eq!(shares.taken(), vec![ShareAction::SetDays(29)]);
    harness
        .get_by_role_and_label(Role::Button, "Copy link")
        .click();
    harness.run();
    assert_eq!(shares.taken(), vec![ShareAction::Create]);
    harness
        .get_by_role_and_label(Role::Button, "Update")
        .click();
    harness.run();
    assert_eq!(shares.taken(), vec![ShareAction::Update(own)]);
    let revokes = harness
        .get_all_by_role_and_label(Role::Button, "Revoke")
        .collect::<Vec<_>>();
    assert_eq!(revokes.len(), 3);
    revokes[2].click();
    harness.run();
    assert!(shares.taken().is_empty(), "revoking asks first");
    let confirm = harness.get_by_role_and_label(Role::Dialog, "Revoke link");
    confirm
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    harness.run();
    assert!(shares.taken().is_empty());
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Revoke link")
            .is_none()
    );
    let revokes = harness
        .get_all_by_role_and_label(Role::Button, "Revoke")
        .collect::<Vec<_>>();
    revokes[2].click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Dialog, "Revoke link")
        .get_by_role_and_label(Role::Button, "Revoke")
        .click();
    harness.run();
    assert_eq!(shares.taken(), vec![ShareAction::Revoke(orphan)]);
}
