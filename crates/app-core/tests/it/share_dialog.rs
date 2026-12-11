//! Seam 1: Share Link on a note opens the share dialog. On a computer
//! without a sync account, the dialog says that sharing needs an account
//! and offers nothing else (sync-v2.md §24). Done closes the dialog at
//! once, even while the account is busy.

use crate::{support, sync_support};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use app_core::account::live::LiveAccount;
use app_core::account::{AccountAction, AccountBackend};
use app_core::shares::{NEEDS_ACCOUNT, ShareAction, ShareBackend, ShareScreen};
use app_core::{CommandSource, command_id};
use support::{Fixture, open_from_tree, wait};

#[test]
fn share_link_on_a_signed_out_computer_says_sharing_needs_an_account() {
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n\nTomatoes in May.\n")]);
    let mut app = fixture.app();
    let share = app
        .commands()
        .into_iter()
        .find(|c| c.id == command_id::SHARE_LINK)
        .expect("Share Link is a command");
    assert_eq!(share.label, "Share Link…");

    // With no note open, nothing opens.
    app.run_command(
        command_id::SHARE_LINK,
        CommandSource::Palette,
        Instant::now(),
    );
    assert!(!app.share_screen().open);

    open_from_tree(&mut app, "Plan.md");
    assert!(app.run_command(
        command_id::SHARE_LINK,
        CommandSource::Palette,
        Instant::now()
    ));
    let screen = app.share_screen();
    assert!(screen.open);
    assert_eq!(screen.note, "Plan");
    assert_eq!(screen.unavailable.as_deref(), Some(NEEDS_ACCOUNT));
    assert!(screen.links.is_empty() && screen.copy.is_none());

    app.share_action(ShareAction::Create);
    assert_eq!(
        app.share_screen().unavailable.as_deref(),
        Some(NEEDS_ACCOUNT)
    );
    app.share_action(ShareAction::Close);
    assert!(!app.share_screen().open);
}

/// A backend that records what reaches it.
#[derive(Default)]
struct Recording(Mutex<Vec<ShareAction>>);

impl ShareBackend for Recording {
    fn screen(&self) -> ShareScreen {
        ShareScreen::default()
    }

    fn act(&self, action: ShareAction) {
        self.0.lock().unwrap().push(action);
    }

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

#[test]
fn share_link_hands_the_backend_the_note_it_shares() {
    let fixture = Fixture::new(&[(
        "Garden/Plan.md",
        b"---\nid: note_01k0000000000000000000000p\ntype: note\n---\n\n# Plan\n",
    )]);
    let mut app = fixture.app();
    let backend = Arc::new(Recording::default());
    app.set_share_backend(backend.clone());
    open_from_tree(&mut app, "Garden/Plan.md");
    app.run_command(
        command_id::SHARE_LINK,
        CommandSource::Palette,
        Instant::now(),
    );
    let actions = backend.0.lock().unwrap().clone();
    let [ShareAction::Open { path, name, text }] = actions.as_slice() else {
        panic!("one Open action: {actions:?}");
    };
    assert_eq!(path, "Garden/Plan.md");
    assert_eq!(name, "Plan");
    assert!(text.contains("# Plan"));
}

#[test]
fn share_link_shares_what_the_editor_shows_before_the_save_lands() {
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    let backend = Arc::new(Recording::default());
    app.set_share_backend(backend.clone());
    let tab = open_from_tree(&mut app, "Plan.md");
    // You type, and the save waits for typing to pause an hour from now.
    app.edit_note(
        tab,
        1,
        "Ana # Plan\n",
        Instant::now() + std::time::Duration::from_secs(3600),
    );
    app.save_due_notes(Instant::now());
    app.poll();
    assert_eq!(fixture.read("Plan.md"), b"# Plan\n");

    app.run_command(
        command_id::SHARE_LINK,
        CommandSource::Palette,
        Instant::now(),
    );

    // Create and Update share the text Open carries.
    let actions = backend.0.lock().unwrap().clone();
    let [ShareAction::Open { name, text, .. }] = actions.as_slice() else {
        panic!("one Open action: {actions:?}");
    };
    assert_eq!(
        app_core::sync::shares::snapshot_of(name, text),
        ("Plan".to_owned(), "Ana # Plan\n".to_owned())
    );
    assert_eq!(fixture.read("Plan.md"), b"# Plan\n", "the save waits");
}

/// The share dialog of `account`, open on `Plan.md`.
fn open_plan(account: &LiveAccount) {
    ShareBackend::act(
        account,
        ShareAction::Open {
            path: "Plan.md".into(),
            name: "Plan".into(),
            text: "# Plan\n".into(),
        },
    );
    wait(
        "the dialog",
        || ShareBackend::screen(account),
        |screen| screen.open && !screen.busy,
    );
}

#[test]
fn done_closes_the_share_dialog_at_once_while_the_account_is_busy() {
    let data = tempfile::tempdir().unwrap();
    let account = Arc::new(LiveAccount::start(
        data.path().to_owned(),
        Arc::new(sync_support::MemorySecrets::default()),
        Arc::new(|_| Ok(())),
    ));
    open_plan(&account);
    // Every time the dialog changes, whether it's open.
    let shown = Arc::new(Mutex::new(Vec::new()));
    let watched = Arc::downgrade(&account);
    let record = shown.clone();
    ShareBackend::set_wake(
        &*account,
        Arc::new(move || {
            if let Some(account) = watched.upgrade() {
                record
                    .lock()
                    .unwrap()
                    .push(ShareBackend::screen(&*account).open);
            }
        }),
    );

    // A server that takes the sign-in request and doesn't answer keeps
    // the account's thread busy.
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    AccountBackend::act(&*account, AccountAction::SetServer(base.clone()));
    wait(
        "the address",
        || AccountBackend::screen(&*account),
        |screen| screen.server == base,
    );
    AccountBackend::act(&*account, AccountAction::SignIn);
    let (request, _) = server.accept().unwrap();

    // The window took a link, then you click Done.
    ShareBackend::act(&*account, ShareAction::Copied);
    ShareBackend::act(&*account, ShareAction::Close);
    assert!(!ShareBackend::screen(&*account).open, "Done closes at once");

    // The thread catches up, and only opening the dialog again shows it.
    shown.lock().unwrap().clear();
    drop((request, server));
    open_plan(&account);
    let shown = shown.lock().unwrap().clone();
    assert_eq!(shown.iter().filter(|open| **open).count(), 1, "{shown:?}");
    assert_eq!(shown.last(), Some(&true));
}
