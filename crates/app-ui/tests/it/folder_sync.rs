//! Settings' Sync section through AccessKit (sync-v2.md §15, §16): whether
//! the open workspace syncs, whether sync runs, where it stands
//! in one line and the conflicts with a button for each version, with Pause
//! and Resume.

use crate::support;
use std::sync::{Arc, Mutex};

use app_core::account::{
    AccountAction, AccountBackend, AccountPhase, AccountScreen, PlanView, SignedInView,
};
use app_core::folder_sync::{
    ArchivedEntry, BranchEntry, ConflictEntry, FolderSyncAction, FolderSyncBackend,
    FolderSyncPhase, FolderSyncScreen, HeldChoice, HeldEntry, HeldRootEntry, Id, OpKey,
    StoppedNoteEntry,
};
use app_core::{App, settings_section};
use app_ui::NouraUi;
use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use support::FakePicker;

type Ui = Harness<'static, NouraUi>;

/// A sync backend whose screen the test sets and that records what you do.
#[derive(Default)]
struct FakeSync {
    screen: Mutex<FolderSyncScreen>,
    actions: Mutex<Vec<FolderSyncAction>>,
}

impl FakeSync {
    fn show(&self, screen: FolderSyncScreen) {
        *self.screen.lock().unwrap() = screen;
    }

    fn taken(&self) -> Vec<FolderSyncAction> {
        std::mem::take(&mut *self.actions.lock().unwrap())
    }
}

impl FolderSyncBackend for FakeSync {
    fn screen(&self) -> FolderSyncScreen {
        self.screen.lock().unwrap().clone()
    }

    fn act(&self, action: FolderSyncAction) {
        self.actions.lock().unwrap().push(action);
    }

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}

    fn attach(&self, _engine: Option<Arc<app_core::folder_sync::WorkspaceEngine>>) {}
}

fn harness(app_data: &std::path::Path, sync: Arc<FakeSync>) -> Ui {
    let mut app = App::launch(app_data);
    app.set_folder_sync_backend(sync);
    app.open_settings_at(settings_section::SYNC);
    let ui = NouraUi::new(app, Box::new(FakePicker::default()));
    let mut harness = Harness::builder()
        .with_size([1000.0, 900.0])
        .build_ui_state(|ui, state: &mut NouraUi| state.ui(ui), ui);
    support::idle(&mut harness);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    harness
}

#[test]
fn a_workspace_that_doesnt_sync_offers_to_turn_it_on() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::Off,
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    harness
        .get_by_role_and_label(Role::Button, "Turn on sync")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::TurnOn]);
}

#[test]
fn an_empty_folder_offers_the_accounts_workspaces_beside_a_new_one() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    let workspace = Id([7; 16]);
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::Off,
        on_account: vec![(workspace, "Field notes".into())],
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Turn on sync")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Download Field notes")
        .click();
    support::idle(&mut harness);
    assert_eq!(
        sync.taken(),
        vec![FolderSyncAction::DownloadHere(workspace)]
    );
    harness
        .get_by_role_and_label(Role::Button, "Start a new workspace")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::TurnOn]);
}

#[test]
fn a_server_out_of_reach_says_so_and_asks_for_no_sign_in() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::Unreachable,
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    harness.get_by_label("Can\u{2019}t reach the sync server. Noura keeps trying.");
    assert!(
        harness
            .query_by_label_contains("Sign in to a sync account")
            .is_none()
    );
}

/// An account that is signed out, and what you did.
#[derive(Default)]
struct SignedOut(Mutex<Vec<AccountAction>>);

impl AccountBackend for SignedOut {
    fn screen(&self) -> AccountScreen {
        AccountScreen {
            server: "https://sync.example.com".into(),
            ..AccountScreen::default()
        }
    }

    fn act(&self, action: AccountAction) {
        self.0.lock().unwrap().push(action);
    }

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

#[test]
fn sign_in_on_a_signed_out_computer_opens_the_browser_and_the_account() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::Unavailable,
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync);
    let account = Arc::new(SignedOut::default());
    harness.state().app().set_account_backend(account.clone());
    // People waits until it can be used, so this is the page's one button.
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "People")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Sign in")
        .click();
    support::idle(&mut harness);
    let settings = harness.state().app().settings().unwrap();
    assert_eq!(settings.section, settings_section::SYNC_ACCOUNT);
    assert_eq!(*account.0.lock().unwrap(), [AccountAction::SignIn]);
}

/// When the synced workspaces of these tests last synced.
const LAST_SYNC: u64 = 1_761_314_700;

/// What the Status group says over its buttons.
fn status_lines(harness: &Ui) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Group, "Status")
        .query_all(By::new().role(Role::Label))
        .filter_map(|line| line.accesskit_node().value())
        .filter(|line| line != "Status")
        .collect()
}

/// The line that says when these workspaces last synced.
fn last_synced(harness: &Ui) -> String {
    let app = harness.state().app();
    let line = app.last_synced(&app.folder_sync()).unwrap();
    assert!(
        line.starts_with("Last synced ") && line.contains(" at "),
        "{line}"
    );
    line
}

/// An owner reads the storage in Account, beside the plan. A member, and
/// anyone whose server sells no plans, finds it nowhere else.
#[test]
fn the_storage_shows_here_only_when_account_doesnt_show_it() {
    for (owner, plan, shows) in [
        (true, true, false),
        (true, false, true),
        (false, true, true),
        (false, false, true),
    ] {
        let app_data = tempfile::tempdir().unwrap();
        let sync = Arc::new(FakeSync::default());
        sync.show(FolderSyncScreen {
            phase: FolderSyncPhase::On,
            last_success: Some(LAST_SYNC),
            can_set_up_again: owner,
            usage: Some(app_core::folder_sync::Usage {
                used: 3 << 20,
                history: 0,
                quota: Some(10 << 30),
            }),
            ..FolderSyncScreen::default()
        });
        let account = Arc::new(crate::account::FakeAccount::default());
        account.show(AccountScreen {
            phase: AccountPhase::SignedIn(Box::new(SignedInView {
                plan: plan.then(PlanView::default),
                ..Default::default()
            })),
            ..AccountScreen::default()
        });
        let mut harness = harness(app_data.path(), sync);
        harness.state().app().set_account_backend(account);
        support::idle(&mut harness);
        let shown = status_lines(&harness).contains(&"3.0 MB of 10.0 GB used.".to_owned());
        assert_eq!(shown, shows, "owner: {owner}, plan: {plan}");
    }
}

#[test]
fn a_running_sync_shows_its_status_and_pauses() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    let key = OpKey {
        device: Id([0xab; 16]),
        counter: 3,
    };
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        pending: 2,
        conflicts: vec![ConflictEntry {
            rid: Id([1; 16]),
            path: "Notes/Plan.md".into(),
            branches: vec![
                BranchEntry {
                    name: "This computer".into(),
                    label: "Keep this computer's version".into(),
                    deletes: false,
                    only: vec!["status: doing".into()],
                    key: OpKey {
                        device: Id([0xcd; 16]),
                        counter: 4,
                    },
                },
                BranchEntry {
                    name: "Device abababab".into(),
                    label: "Keep the version from device abababab".into(),
                    deletes: false,
                    only: vec!["status: done".into()],
                    key,
                },
            ],
        }],
        skipped: vec!["Notes/CON: its name doesn't work on every computer".into()],
        last_error: Some("The sync server can't be reached.".into()),
        last_success: Some(LAST_SYNC),
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    assert_eq!(
        status_lines(&harness),
        ["The sync server can't be reached.", &last_synced(&harness)],
        "one line says what's wrong"
    );
    assert!(
        harness.query_by_role(Role::Alert).is_none(),
        "the problem is a plain line in the card, not an alert box"
    );
    harness.get_by_role_and_label(Role::Label, "The sync server can't be reached.");
    assert!(draws_red(&harness, "The sync server can't be reached."));
    let conflict = harness.get_by_role_and_label(Role::Group, "1 conflict");
    let status = harness.get_by_role_and_label(Role::Group, "Status");
    assert!(
        conflict.rect().bottom() <= status.rect().top(),
        "what waits for you comes first"
    );
    harness.get_by_label("Notes/Plan.md has two versions.");
    let of = |label: &str| conflict.get_by_label(label).rect();
    let keep = |label: &str| conflict.get_by_role_and_label(Role::Button, label).rect();
    let (mine, theirs) = (
        keep("Keep this computer's version"),
        keep("Keep the version from device abababab"),
    );
    // Each preview sits beside the button that keeps it, under its name.
    for (name, preview, button) in [
        ("This computer", "status: doing", mine),
        ("Device abababab", "status: done", theirs),
    ] {
        assert!(of(name).bottom() <= of(preview).top());
        assert!(of(preview).right() <= button.left());
    }
    assert!(of("status: doing").bottom() < of("Device abababab").top());
    assert!(mine.bottom() < theirs.top());
    harness.get_by_label("Notes/CON: its name doesn't work on every computer");
    harness
        .get_by_role_and_label(Role::Button, "Keep the version from device abababab")
        .click();
    support::idle(&mut harness);
    assert_eq!(
        sync.taken(),
        vec![FolderSyncAction::Choose {
            rid: Id([1; 16]),
            key
        }]
    );
    harness
        .get_by_role_and_label(Role::Button, "Pause sync")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::Pause]);
}

/// The notice that sync waits for you leads to the page where you answer.
#[test]
fn the_notice_of_a_question_opens_its_page() {
    for (line, page) in [
        (
            "Files wait for you in Settings > Sync before more people can read them.",
            settings_section::SYNC,
        ),
        (
            "A new device waits for approval in Settings > Account.",
            settings_section::SYNC_ACCOUNT,
        ),
    ] {
        let app_data = tempfile::tempdir().unwrap();
        let sync = Arc::new(FakeSync::default());
        sync.show(FolderSyncScreen {
            phase: FolderSyncPhase::On,
            attention: Some(line.into()),
            ..FolderSyncScreen::default()
        });
        let app = App::launch(app_data.path());
        app.set_folder_sync_backend(sync);
        let ui = NouraUi::new(app, Box::new(FakePicker::default()));
        let mut harness = Harness::builder()
            .with_size([1000.0, 900.0])
            .build_ui_state(|ui, state: &mut NouraUi| state.ui(ui), ui);
        support::idle(&mut harness);
        harness.get_by_label("Sync needs you");
        harness
            .get_by_role_and_label(Role::Button, "Review")
            .click();
        support::idle(&mut harness);
        assert!(harness.state().app().notice().is_none());
        let settings = harness.state().app().settings().expect("Settings opens");
        assert_eq!(settings.section, page);
    }
}

#[test]
fn a_paused_sync_says_so_and_resumes() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::Paused,
        pending: 1,
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    assert_eq!(status_lines(&harness), ["Paused"]);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "No conflicts yet")
            .is_none()
    );
    assert!(
        harness.query_by_label("Syncing…").is_none(),
        "sync is paused"
    );
    harness
        .get_by_role_and_label(Role::Button, "Resume sync")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::Resume]);
    harness
        .get_by_role_and_label(Role::Button, "Turn off sync")
        .click();
    support::idle(&mut harness);
    assert!(sync.taken().is_empty(), "it asks first");
    harness
        .get_by_role_and_label(Role::Dialog, "Turn off sync")
        .get_by_role_and_label(Role::Button, "This computer only")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::TurnOff]);
}

#[test]
fn versions_held_after_a_lost_journal_wait_for_a_choice() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        held: vec![HeldEntry {
            rid: Id([2; 16]),
            path: "Plan.md".into(),
            copy: false,
            shown: Default::default(),
        }],
        held_roots: vec![HeldRootEntry {
            folder: "Private".into(),
            files: vec!["Private/Secret.md".into()],
            people: 3,
            restore: None,
        }],
        archived: vec![ArchivedEntry {
            index: 0,
            path: "Old plan.md".into(),
        }],
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    let held = harness.get_by_role_and_label(Role::Group, "Versions to check");
    let status = harness.get_by_role_and_label(Role::Group, "Status");
    assert!(held.rect().bottom() <= status.rect().top());
    harness.get_by_label("Plan.md differs from the synced version:");
    harness
        .get_by_role_and_label(Role::Button, "Keep both")
        .click();
    support::idle(&mut harness);
    assert_eq!(
        sync.taken(),
        vec![FolderSyncAction::KeepHeld {
            rid: Id([2; 16]),
            choice: HeldChoice::KeepBoth,
            shown: Default::default(),
        }]
    );
    harness.get_by_label(
        "Private has a .noura-domain file. Syncing its files shows them to 3 people in this workspace:",
    );
    harness.get_by_label("Private/Secret.md");
    harness
        .get_by_role_and_label(Role::Button, "Sync the files in Private")
        .click();
    support::idle(&mut harness);
    assert_eq!(
        sync.taken(),
        vec![FolderSyncAction::ConfirmFolder("Private".into())]
    );
    for (language, title) in [
        (app_core::LanguageChoice::Fr, "Autres versions"),
        (app_core::LanguageChoice::Es, "Otras versiones"),
        (app_core::LanguageChoice::En, "Other versions"),
    ] {
        harness.state_mut().app_mut().set_language(language);
        support::idle(&mut harness);
        harness.get_by_role_and_label(Role::Group, title);
    }

    // Alone in the section, the earlier sync's version sits in view.
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        archived: vec![ArchivedEntry {
            index: 0,
            path: "Old plan.md".into(),
        }],
        ..FolderSyncScreen::default()
    });
    support::idle(&mut harness);
    harness.get_by_label("Old plan.md");
    harness
        .get_by_role_and_label(Role::Button, "Save copy")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::RestoreArchived(0)]);
}

#[test]
fn a_chat_that_stays_here_syncs_when_you_say_so() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        chats_here: vec![("Chats/Pay--1".into(), "Pay".into())],
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    harness.get_by_role_and_label(Role::Group, "Only on this computer");
    harness.get_by_label("Pay");
    harness
        .get_by_role_and_label(Role::Button, "Sync anyway")
        .click();
    support::idle(&mut harness);
    assert_eq!(
        sync.taken(),
        vec![FolderSyncAction::SyncChat("Chats/Pay--1".into())]
    );
}

#[test]
fn a_copy_from_a_restricted_folder_asks_before_it_syncs() {
    let shown = app_core::folder_sync::Shown::to_for_testing(Id([7; 16]));
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        held: vec![HeldEntry {
            rid: Id([2; 16]),
            path: "Plan.md".into(),
            copy: true,
            shown: shown.clone(),
        }],
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    harness.get_by_label(
        "Plan.md may contain something from a restricted folder. If it syncs, people outside that folder can read it.",
    );
    assert!(harness.query_by_label("Keep both").is_none());
    assert!(harness.query_by_label("Keep local").is_none());
    for (label, choice) in [
        ("Move to Trash", HeldChoice::KeepLive),
        ("Sync anyway", HeldChoice::KeepMine),
    ] {
        harness.get_by_role_and_label(Role::Button, label).click();
        support::idle(&mut harness);
        assert_eq!(
            sync.taken(),
            vec![FolderSyncAction::KeepHeld {
                rid: Id([2; 16]),
                choice,
                shown: shown.clone(),
            }]
        );
    }
}

#[test]
fn a_held_removal_and_unreadable_versions_show() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        removal_hold: true,
        removal_over_limit: true,
        unreadable: vec!["Plan.md: a version from device abababab couldn't be read, so this computer keeps the last version that could.".into()],
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    harness.get_by_role_and_label(
        Role::Alert,
        "A device left your account. Your changes wait until the workspace changes its key.",
    );
    harness.get_by_role_and_label(
        Role::Alert,
        "A device left, but this workspace has 512 devices, its limit. That device reads new changes until someone leaves.",
    );
    harness.get_by_role_and_label(Role::Group, "Versions that couldn\u{2019}t be read");
    harness.get_by_label("Plan.md: a version from device abababab couldn't be read, so this computer keeps the last version that could.");
}

#[test]
fn a_removed_account_says_another_device_removed_it_and_offers_no_pause() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    let line = "Another device removed your account from this workspace. Sync stopped.";
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        ended: Some(line.into()),
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    harness.get_by_role_and_label(Role::Alert, line);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Pause sync")
            .is_none()
    );
}

#[test]
fn a_copied_folder_offers_to_connect() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::NotConnected,
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    harness
        .get_by_role_and_label(Role::Button, "Connect this folder")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::Connect]);
}

#[test]
fn a_note_that_stopped_merging_waits_for_your_choice_and_left_out_edits_show() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    let rid = Id([3; 16]);
    let moved = Id([4; 16]);
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        stopped_notes: vec![
            StoppedNoteEntry {
                rid,
                path: "Plan.md".into(),
                outside: false,
            },
            StoppedNoteEntry {
                rid: moved,
                path: "Pay/Rates.md".into(),
                outside: true,
            },
        ],
        text_reviews: vec![
            "Plan.md: a version from device 1a2b3c4d disagreed with this computer's records, and Noura rebuilt the note.".into(),
        ],
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    harness.get_by_label(
        "A collaborator\u{2019}s edit stopped Plan.md from merging on this computer.",
    );
    harness.get_by_label(
        "A rename took Pay/Rates.md outside its shared folder, so its file stays where it is.",
    );
    harness.get_by_label(
        "Plan.md: a version from device 1a2b3c4d disagreed with this computer's records, and Noura rebuilt the note.",
    );
    harness
        .get_all_by_role_and_label(Role::Button, "Keep good version")
        .next()
        .unwrap()
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::KeepLastGood(rid)]);
}

#[test]
fn a_first_sync_shows_syncing_with_no_conflicts_yet() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    harness.get_by_label("Syncing…");
    assert!(
        harness.query_by_label("Not synced yet").is_none(),
        "the first round is running"
    );
    assert!(
        harness.query_by_label("Up to date").is_none(),
        "no sync round has finished"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "No conflicts yet")
            .is_none()
    );
    assert!(
        harness
            .query_by_label("Every file is in sync across your devices.")
            .is_none(),
        "the first sync has not finished"
    );
}

#[test]
fn a_synced_workspace_says_it_is_up_to_date_and_in_sync() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        last_success: Some(LAST_SYNC),
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    assert_eq!(status_lines(&harness), ["Up to date"]);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "No conflicts")
            .is_none()
    );
    assert!(
        harness
            .query_by_label("Every file is in sync across your devices.")
            .is_none()
    );
    assert!(
        harness.query_by_label("Syncing…").is_none(),
        "nothing is waiting to upload"
    );
}

#[test]
fn synced_changes_uploading_say_syncing_and_hide_the_in_sync_line() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        pending: 2,
        last_success: Some(LAST_SYNC),
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    assert_eq!(status_lines(&harness), ["Syncing…"]);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "No conflicts")
            .is_none()
    );
    assert!(
        harness
            .query_by_label("Every file is in sync across your devices.")
            .is_none(),
        "changes are still waiting to upload"
    );
}

#[test]
fn syncing_flag_with_old_last_success_never_shows_up_to_date() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        syncing: true,
        last_success: Some(LAST_SYNC),
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    assert_eq!(status_lines(&harness), ["Syncing…"]);
    assert!(harness.query_by_label("Up to date").is_none());
}

#[test]
fn syncing_progress_shows_bar_and_transfer_details() {
    use app_core::folder_sync::{SyncProgress, SyncProgressPhase};

    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        syncing: true,
        last_success: Some(LAST_SYNC),
        progress: Some(SyncProgress {
            phase: SyncProgressPhase::Uploading,
            done_files: 3,
            total_files: 12,
            done_bytes: 18 * 1024 * 1024,
            total_bytes: 100 * 1024 * 1024,
            bytes_per_sec: Some(4 * 1024 * 1024),
        }),
        ..FolderSyncScreen::default()
    });
    let ui = harness(app_data.path(), sync.clone());
    assert_eq!(
        status_lines(&ui),
        [
            "Uploading 3 of 12 files",
            "18.0 MB of 100.0 MB \u{00B7} 4.0 MB/s"
        ]
    );
    ui.get_by_role_and_label(Role::ProgressIndicator, "Uploading 3 of 12 files");
    assert!(ui.query_by_label("Up to date").is_none());
    let repaint_delay = ui.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    assert!(
        repaint_delay > std::time::Duration::from_millis(100),
        "determinate progress bar must not request continuous repaints (got {repaint_delay:?})"
    );

    // Checking files has no determinate progress bar or byte line.
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        syncing: true,
        last_success: Some(LAST_SYNC),
        progress: Some(SyncProgress {
            phase: SyncProgressPhase::Checking,
            done_files: 0,
            total_files: 0,
            done_bytes: 0,
            total_bytes: 0,
            bytes_per_sec: None,
        }),
        ..FolderSyncScreen::default()
    });
    let ui = harness(app_data.path(), sync.clone());
    assert_eq!(status_lines(&ui), ["Checking files…"]);
    assert!(ui.query_by_role(Role::ProgressIndicator).is_none());

    // Up to date returns to the single-line layout with no progress bar.
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        last_success: Some(LAST_SYNC),
        ..FolderSyncScreen::default()
    });
    let ui = harness(app_data.path(), sync);
    assert_eq!(status_lines(&ui), ["Up to date"]);
    assert!(ui.query_by_role(Role::ProgressIndicator).is_none());
}

#[test]
fn a_paused_workspace_shows_its_last_sync() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::Paused,
        last_success: Some(LAST_SYNC),
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    assert_eq!(status_lines(&harness), ["Paused", &last_synced(&harness)]);
    assert!(
        harness.query_by_label("Syncing…").is_none(),
        "sync is paused"
    );
}

#[test]
fn a_first_sync_that_failed_waits_for_the_next_try() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    let error = "The sync server can't be reached.";
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        last_error: Some(error.into()),
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    assert!(
        harness.query_by_role(Role::Alert).is_none(),
        "the problem is a plain line in the card, not an alert box"
    );
    harness.get_by_role_and_label(Role::Label, error);
    assert_eq!(status_lines(&harness), [error]);
    assert!(draws_red(&harness, error));
    assert!(
        harness.query_by_label("Syncing…").is_none(),
        "the last round failed"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "No conflicts yet")
            .is_none()
    );
}

#[test]
fn skipped_files_hide_the_in_sync_line() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        last_success: Some(LAST_SYNC),
        skipped: vec![
            "Film.mov: it's larger than this workspace's plan allows for one file".into(),
        ],
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    assert_eq!(status_lines(&harness), ["Up to date"]);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "No conflicts")
            .is_none()
    );
    assert!(
        harness
            .query_by_label("Every file is in sync across your devices.")
            .is_none(),
        "some files are left out of sync"
    );
}

#[test]
fn changes_waiting_for_space_replace_the_uploaded_line() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        waiting_for_space: 2,
        last_success: Some(LAST_SYNC),
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    assert_eq!(
        status_lines(&harness),
        ["2 changes wait for space", &last_synced(&harness)],
        "the change hasn't reached the server"
    );
}

#[test]
fn a_file_deleted_while_away_offers_delete_and_keep() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        deleted_away: vec!["Notes/Old.md".into()],
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    harness.get_by_role_and_label(
        Role::Group,
        "Deleted on another device while this one was away",
    );
    harness.get_by_label("Notes/Old.md");
    harness
        .get_by_role_and_label(Role::Button, "Delete")
        .click();
    support::idle(&mut harness);
    assert_eq!(
        sync.taken(),
        vec![FolderSyncAction::ConfirmDeletedAway("Notes/Old.md".into())]
    );
    harness.get_by_role_and_label(Role::Button, "Keep").click();
    support::idle(&mut harness);
    assert_eq!(
        sync.taken(),
        vec![FolderSyncAction::KeepDeletedAway("Notes/Old.md".into())]
    );
}

const START_OVER_FACTS: &str = "Starting over keeps your files and creates a new workspace. You invite members again, and share links, history and restricted folder choices reset.";

/// A stop after a restore names the way back, and the buttons take it.
#[test]
fn a_restore_notice_offers_the_way_back() {
    use app_core::folder_sync::RestoreNotice;
    let fake = Arc::new(FakeSync::default());
    fake.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        restore: Some(RestoreNotice {
            line: "Sync stopped here.".into(),
            set_up_again: true,
            ..RestoreNotice::default()
        }),
        ..FolderSyncScreen::default()
    });
    let app_data = tempfile::tempdir().expect("a folder");
    let mut harness = harness(app_data.path(), fake.clone());
    assert!(
        harness
            .query_all_by_label("Sync stopped here.")
            .next()
            .is_some()
    );
    assert!(
        harness
            .query_all_by_label(START_OVER_FACTS)
            .next()
            .is_none(),
        "the facts wait for the confirmation"
    );
    harness
        .get_by_role_and_label(Role::Button, "Start over")
        .click();
    support::idle(&mut harness);
    assert!(
        fake.taken().is_empty(),
        "it asks before closing the workspace"
    );
    let dialog = harness.get_by_role_and_label(Role::Dialog, "Start over");
    dialog.get_by_role_and_label(Role::Label, START_OVER_FACTS);
    dialog.get_by_role_and_label(
        Role::Label,
        "Closing the old workspace on the server can't be undone.",
    );
    dialog
        .get_by_role_and_label(Role::Button, "Start over")
        .click();
    support::idle(&mut harness);
    assert_eq!(fake.taken(), vec![FolderSyncAction::SetUpAgain]);
}

/// An owner's running workspace says nothing about starting over unless
/// the server lost part of it.
#[test]
fn an_owner_of_a_running_workspace_sees_no_way_to_start_it_over() {
    let fake = Arc::new(FakeSync::default());
    fake.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        can_set_up_again: true,
        can_delete_remote: true,
        ..FolderSyncScreen::default()
    });
    let app_data = tempfile::tempdir().expect("a folder");
    let harness = harness(app_data.path(), fake);

    for absent in [
        "Delete synced copy",
        "Synced copy",
        "Start over",
        "Set up sync again",
        "Start this workspace over",
        "The server lost part of this workspace.",
        START_OVER_FACTS,
    ] {
        assert!(
            harness.query_all_by_label(absent).next().is_none(),
            "{absent}"
        );
    }
}

#[test]
fn a_member_gets_no_control_to_start_a_workspace_over() {
    let fake = Arc::new(FakeSync::default());
    fake.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        ..FolderSyncScreen::default()
    });
    let app_data = tempfile::tempdir().expect("a folder");
    let harness = harness(app_data.path(), fake);
    for absent in [
        "Start over",
        "Set up sync again",
        "The server lost part of this workspace.",
    ] {
        assert!(
            harness.query_all_by_label(absent).next().is_none(),
            "{absent}"
        );
    }
}

/// Losing part of the workspace offers Start over, with what it keeps and
/// resets.
#[test]
fn a_lost_workspace_offers_start_over_and_says_what_resets() {
    use app_core::folder_sync::lost_notice;
    use app_core::sync::workspace::restore::Lost;

    let fake = Arc::new(FakeSync::default());
    fake.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        restore: Some(lost_notice(&Lost::Policy, true)),
        can_set_up_again: true,
        ..FolderSyncScreen::default()
    });
    let app_data = tempfile::tempdir().expect("a folder");
    let mut harness = harness(app_data.path(), fake);
    harness.get_by_role_and_label(Role::Alert, "The server lost part of this workspace.");
    assert!(
        harness
            .query_all_by_label(START_OVER_FACTS)
            .next()
            .is_none(),
        "the notice doesn't repeat the facts"
    );
    harness
        .get_by_role_and_label(Role::Button, "Start over")
        .click();
    support::idle(&mut harness);
    let dialog = harness.get_by_role_and_label(Role::Dialog, "Start over");
    dialog.get_by_role_and_label(Role::Label, START_OVER_FACTS);
    dialog.get_by_role_and_label(
        Role::Label,
        "Closing the old workspace on the server can't be undone.",
    );
}

/// A restore notice that offers Reset devices offers no Start over.
#[test]
fn a_restore_notice_without_start_over_offers_none() {
    use app_core::folder_sync::lost_notice;
    use app_core::sync::workspace::restore::Lost;

    let fake = Arc::new(FakeSync::default());
    fake.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        restore: Some(lost_notice(&Lost::OwnAccount, true)),
        can_set_up_again: true,
        ..FolderSyncScreen::default()
    });
    let app_data = tempfile::tempdir().expect("a folder");
    let harness = harness(app_data.path(), fake);
    harness.get_by_role_and_label(Role::Button, "Reset devices");
    for absent in ["Start over", "Set up sync again", START_OVER_FACTS] {
        assert!(
            harness.query_all_by_label(absent).next().is_none(),
            "{absent}"
        );
    }
}

#[test]
fn a_folder_whose_account_the_server_lost_offers_a_new_workspace() {
    use app_core::folder_sync::lost_notice;
    use app_core::sync::workspace::restore::Lost;

    let fake = Arc::new(FakeSync::default());
    fake.show(FolderSyncScreen {
        phase: FolderSyncPhase::AccountLost,
        restore: Some(lost_notice(&Lost::Server, false)),
        ..FolderSyncScreen::default()
    });
    let app_data = tempfile::tempdir().expect("a folder");
    let mut harness = harness(app_data.path(), fake.clone());
    harness.get_by_role_and_label(Role::Alert, "This server lost your account.");
    assert!(
        harness
            .query_all_by_label(START_OVER_FACTS)
            .next()
            .is_none(),
        "the notice doesn't repeat the facts"
    );
    harness
        .get_by_role_and_label(Role::Button, "Start over")
        .click();
    support::idle(&mut harness);
    let dialog = harness.get_by_role_and_label(Role::Dialog, "Start over");
    dialog.get_by_role_and_label(Role::Label, START_OVER_FACTS);
    dialog
        .get_by_role_and_label(Role::Button, "Start over")
        .click();
    support::idle(&mut harness);
    assert_eq!(fake.taken(), vec![FolderSyncAction::SetUpAgain]);
}

#[test]
fn a_held_folder_offers_its_marker_back_when_this_computer_can_write_it() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        held_roots: vec![HeldRootEntry {
            folder: "Pay".into(),
            files: vec!["Pay/Rates.md".into()],
            people: 3,
            restore: Some(Id([4; 16])),
        }],
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    harness
        .get_by_role_and_label(Role::Button, "Restore the .noura-domain file in Pay")
        .click();
    support::idle(&mut harness);
    assert_eq!(
        sync.taken(),
        vec![FolderSyncAction::RestoreMarker(Id([4; 16]))]
    );
}

#[test]
fn a_workspace_over_plan_says_where_changes_wait() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        over_plan: Some(app_core::folder_sync::over_plan_line(false).to_owned()),
        skipped: vec![app_core::folder_sync::skipped_line(
            &app_core::sync::workspace::Skipped {
                path: "Film.mov".into(),
                why: app_core::sync::workspace::SkipWhy::AbovePlan,
            },
        )],
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    let line = "This workspace is over its owner's plan. Your changes wait on this computer.";
    assert!(
        harness.query_by_role(Role::Alert).is_none(),
        "the problem is a plain line in the card, not an alert box"
    );
    harness.get_by_role_and_label(Role::Label, line);
    assert!(draws_red(&harness, line));
    harness.get_by_label("Film.mov: it's larger than this workspace's plan allows for one file");
}

#[test]
fn an_owner_turns_sync_off_or_deletes_the_synced_copy_from_one_dialog() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        can_delete_remote: true,
        last_success: Some(LAST_SYNC),
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());

    assert!(
        harness
            .query_all_by_label("Delete synced copy")
            .next()
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Synced copy")
            .is_none()
    );
    assert!(harness.query_by_label("Synced copy").is_none());

    harness
        .get_by_role_and_label(Role::Button, "Turn off sync")
        .click();
    support::idle(&mut harness);
    assert!(sync.taken().is_empty(), "opening the dialog sends nothing");
    let dialog = harness.get_by_role_and_label(Role::Dialog, "Turn off sync");
    dialog.get_by_role_and_label(Role::Label, "Turn off sync?");
    dialog.get_by_role_and_label(Role::Label, "Stops syncing here. The server copy stays.");
    dialog.get_by_role_and_label(
        Role::Label,
        "Stops syncing on every device. Your files stay. This can't be undone.",
    );
    dialog.get_by_role_and_label(Role::Button, "This computer only");
    dialog.get_by_role_and_label(Role::Button, "Delete synced copy");
    dialog.get_by_role_and_label(Role::Button, "Cancel");
    assert_eq!(support::kit::focused(&harness).as_deref(), Some("Cancel"));

    harness
        .get_by_role_and_label(Role::Dialog, "Turn off sync")
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    support::idle(&mut harness);
    assert!(sync.taken().is_empty(), "Cancel sends nothing");
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Turn off sync")
            .is_none()
    );
    assert!(
        harness
            .query_all_by_label("Delete synced copy")
            .next()
            .is_none()
    );

    harness
        .get_by_role_and_label(Role::Button, "Turn off sync")
        .click();
    support::idle(&mut harness);
    harness.get_by_role_and_label(Role::Dialog, "Turn off sync");
    support::press(&mut harness, egui::Key::Escape);
    assert!(sync.taken().is_empty(), "Escape sends nothing");
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Turn off sync")
            .is_none()
    );

    harness
        .get_by_role_and_label(Role::Button, "Turn off sync")
        .click();
    support::idle(&mut harness);
    harness
        .get_by_role_and_label(Role::Dialog, "Turn off sync")
        .get_by_role_and_label(Role::Button, "This computer only")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::TurnOff]);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Turn off sync")
            .is_none()
    );

    harness
        .get_by_role_and_label(Role::Button, "Turn off sync")
        .click();
    support::idle(&mut harness);
    harness
        .get_by_role_and_label(Role::Dialog, "Turn off sync")
        .get_by_role_and_label(Role::Button, "Delete synced copy")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::DeleteSyncedCopy]);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Turn off sync")
            .is_none()
    );
}

#[test]
fn a_member_gets_no_control_to_delete_the_synced_copy() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    assert!(
        harness
            .query_all_by_label("Delete synced copy")
            .next()
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Turn off sync")
        .click();
    support::idle(&mut harness);
    let dialog = harness.get_by_role_and_label(Role::Dialog, "Turn off sync");
    dialog.get_by_role_and_label(Role::Button, "This computer only");
    dialog.get_by_role_and_label(Role::Button, "Cancel");
    assert!(
        dialog
            .query_by_role_and_label(Role::Button, "Delete synced copy")
            .is_none()
    );
    assert!(
        dialog
            .query_by_label("Stops syncing on every device. Your files stay. This can't be undone.")
            .is_none()
    );
    dialog
        .get_by_role_and_label(Role::Button, "This computer only")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::TurnOff]);
}

#[test]
fn a_turned_off_sync_offers_no_way_to_delete_the_server_copy() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::Off,
        can_delete_remote: true,
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    assert!(
        harness
            .query_all_by_label("Delete synced copy")
            .next()
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Synced copy")
            .is_none()
    );
}

#[test]
fn a_deleted_synced_copy_shows_off_and_offers_a_new_workspace() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::Off,
        deleted: true,
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync.clone());
    harness.get_by_label("Synced copy deleted.");
    harness
        .get_by_role_and_label(Role::Button, "Start a new workspace")
        .click();
    support::idle(&mut harness);
    assert_eq!(sync.taken(), vec![FolderSyncAction::TurnOn]);
}

#[test]
fn a_running_delete_says_so_and_disables_the_control() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        can_delete_remote: true,
        busy: true,
        deleting_synced_copy: true,
        ..FolderSyncScreen::default()
    });
    let mut harness = harness(app_data.path(), sync);
    harness.get_by_label("Deleting synced copy…");
    harness
        .get_by_role_and_label(Role::Button, "Turn off sync")
        .click();
    support::idle(&mut harness);
    let dialog = harness.get_by_role_and_label(Role::Dialog, "Turn off sync");
    for label in ["This computer only", "Delete synced copy"] {
        let button = dialog.get_by_role_and_label(Role::Button, label);
        assert!(button.accesskit_node().is_disabled(), "{label}");
    }
    let cancel = dialog.get_by_role_and_label(Role::Button, "Cancel");
    assert!(!cancel.accesskit_node().is_disabled());
}

#[test]
fn a_failed_delete_shows_the_error_and_leaves_sync_on() {
    let app_data = tempfile::tempdir().unwrap();
    let sync = Arc::new(FakeSync::default());
    let error = "Can't reach the sync server. Your synced copy wasn't deleted.";
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        can_delete_remote: true,
        last_error: Some(error.into()),
        ..FolderSyncScreen::default()
    });
    let harness = harness(app_data.path(), sync);
    assert!(
        harness.query_by_role(Role::Alert).is_none(),
        "the problem is a plain line in the card, not an alert box"
    );
    harness.get_by_role_and_label(Role::Label, error);
    assert!(draws_red(&harness, error));
    harness.get_by_role_and_label(Role::Button, "Pause sync");
    assert!(
        harness.query_by_label("Synced copy deleted.").is_none(),
        "a failed delete doesn't show the deleted state"
    );
}

/// A file whose devices disagree asks for your choice on the Files page,
/// where you are, and leads to the versions.
#[test]
fn the_files_page_says_what_sync_needs_from_you() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    support::create_workspace(app_data.path(), &folder);
    let sync = Arc::new(FakeSync::default());
    sync.show(FolderSyncScreen {
        phase: FolderSyncPhase::On,
        conflicts: vec![ConflictEntry {
            rid: Id([1; 16]),
            path: "Tasks/Water.md".into(),
            branches: Vec::new(),
        }],
        ..FolderSyncScreen::default()
    });
    let backend = sync.clone();
    let mut harness = support::harness_on(
        app_data.path(),
        FakePicker::default(),
        support::FakeSystem::new(app_core::Platform::current()),
        move |app| app.set_folder_sync_backend(backend),
    );
    support::settle(&mut harness);
    harness.get_by_role_and_label(Role::ListItem, "Tasks/Water.md has two versions.");
    harness.get_by_role_and_label(Role::Link, "Choose").click();
    harness.run_steps(8);
    assert_eq!(
        harness.state().app().settings().map(|s| s.section.clone()),
        Some(settings_section::SYNC.to_owned())
    );
    harness
        .get_by_role_and_label(Role::Group, "1 conflict")
        .get_by_label("Tasks/Water.md has two versions.");
}

/// Whether the frame draws `text` in the destructive color, as an error
/// line in a Settings card does.
fn draws_red(harness: &Ui, text: &str) -> bool {
    fn add(shape: &egui::Shape, text: &str, red: &[egui::Color32], found: &mut bool) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    add(shape, text, red, found);
                }
            }
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                let is_red = shape.override_text_color.map_or_else(
                    || {
                        shape.galley.job.sections.iter().any(|section| {
                            let color = section.format.color;
                            red.contains(&color)
                                || color == egui::Color32::PLACEHOLDER
                                    && red.contains(&shape.fallback_color)
                        })
                    },
                    |color| red.contains(&color),
                );
                *found |= is_red;
            }
            _ => {}
        }
    }
    let red = [
        app_ui::theme::Palette::light().destructive,
        app_ui::theme::Palette::dark().destructive,
    ];
    let mut found = false;
    for clipped in &harness.output().shapes {
        add(&clipped.shape, text, &red, &mut found);
    }
    found
}
