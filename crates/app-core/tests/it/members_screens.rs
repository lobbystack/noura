//! The Members section and the invitation screens through the desktop's
//! `LiveAccount` against the real server (seam 1 and seam 4, sync-v2.md
//! §10, §11): an owner invites from Members, the invitee pastes the link,
//! signs up and accepts, both people compare the code, the owner approves,
//! and the new member downloads the workspace.

use crate::{support::wait, sync_support};
use std::sync::Arc;
use std::time::Duration;

use app_core::account::live::LiveAccount;
use app_core::account::{AccountAction, AccountBackend, AccountPhase, InvitationStage};
use app_core::folder_sync::{FolderSyncAction, FolderSyncBackend, FolderSyncPhase};
use app_core::members::{MembersAction, MembersBackend, MembersScreen, Role};
use app_core::sync::invitations::INVITATION_UNUSABLE;
use sync_protocol::types::Id;
use sync_store_sqlite::SqliteBackend;
use sync_support::{Folder, MemorySecrets, Server};

fn account(data: &tempfile::TempDir) -> LiveAccount {
    LiveAccount::start(
        data.path().to_owned(),
        Arc::new(MemorySecrets::default()),
        Arc::new(|_| Ok(())),
    )
}

/// Approves the browser sign-in on `live`'s screen as `account`.
fn approve_sign_in(
    runtime: &tokio::runtime::Runtime,
    server: &Server<SqliteBackend>,
    live: &LiveAccount,
    account: Id,
) {
    let screen = wait(
        "the sign-in code",
        || AccountBackend::screen(live),
        |s| matches!(s.phase, AccountPhase::SigningIn { .. }),
    );
    let AccountPhase::SigningIn { user_code, .. } = screen.phase else {
        unreachable!()
    };
    runtime
        .block_on(server.store.decide_device_grant(account, &user_code, true))
        .unwrap();
}

fn members(live: &LiveAccount) -> MembersScreen {
    MembersBackend::screen(live)
}

#[test]
fn a_person_joins_from_a_pasted_link_through_the_approval() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start());
    let ana_id = runtime.block_on(server.person("ana@example.com"));
    let ben_id = runtime.block_on(server.person("ben@example.com"));

    // Ana syncs a workspace from her desktop.
    let ana_data = tempfile::tempdir().unwrap();
    let ana = account(&ana_data);
    AccountBackend::act(&ana, AccountAction::SetServer(server.base.clone()));
    wait(
        "the address",
        || AccountBackend::screen(&ana),
        |s| s.server == server.base,
    );
    AccountBackend::act(&ana, AccountAction::SignIn);
    approve_sign_in(&runtime, &server, &ana, ana_id);
    wait(
        "Ana's account",
        || AccountBackend::screen(&ana),
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    let folder = Folder::new("Field notes");
    folder.write("Plan.md", b"# Plan\n");
    FolderSyncBackend::attach(&ana, Some(folder.engine.clone()));
    FolderSyncBackend::act(&ana, FolderSyncAction::TurnOn);
    wait(
        "the upload",
        || FolderSyncBackend::screen(&ana),
        |s| s.phase == FolderSyncPhase::On && s.pending == 0 && s.last_success.is_some(),
    );

    MembersBackend::act(&ana, MembersAction::Refresh);
    let screen = wait(
        "the section",
        || members(&ana),
        |s| s.you == Some(Role::Owner),
    );
    assert_eq!(screen.members.len(), 1);
    MembersBackend::act(
        &ana,
        MembersAction::Invite {
            role: Role::Editor,
            your_name: "Ana".into(),
        },
    );
    let link = wait("the link", || members(&ana), |s| s.copy.is_some())
        .copy
        .unwrap()
        .0
        .to_string();
    MembersBackend::act(&ana, MembersAction::Copied);

    // Ben pastes it on a computer with no account. A link whose secret
    // changed opens nothing, and says so plainly.
    let ben_data = tempfile::tempdir().unwrap();
    let ben = account(&ben_data);
    let mut tampered = link.clone();
    let last = tampered.pop().unwrap();
    tampered.push(if last == 'A' { 'B' } else { 'A' });
    AccountBackend::act(&ben, AccountAction::OpenInvitation(tampered));
    let screen = wait(
        "the generic error",
        || AccountBackend::screen(&ben),
        |s| s.problem.is_some(),
    );
    assert_eq!(screen.problem.as_deref(), Some(INVITATION_UNUSABLE));
    assert!(screen.invitation.is_none());

    AccountBackend::act(&ben, AccountAction::OpenInvitation(link));
    let screen = wait(
        "the invitation",
        || AccountBackend::screen(&ben),
        |s| s.invitation.is_some(),
    );
    let view = screen.invitation.unwrap();
    assert_eq!(
        (
            view.workspace.as_str(),
            view.inviter.as_str(),
            view.role.as_str()
        ),
        ("Field notes", "Ana", "editor")
    );
    assert_eq!(view.stage, InvitationStage::Opened);

    // Accepting signs Ben up first, and the request follows by itself.
    AccountBackend::act(&ben, AccountAction::AcceptInvitation);
    approve_sign_in(&runtime, &server, &ben, ben_id);
    wait(
        "the request",
        || AccountBackend::screen(&ben),
        |s| {
            matches!(
                s.invitation.as_ref().map(|i| &i.stage),
                Some(InvitationStage::Waiting { .. })
            )
        },
    );

    // Ana sees the request, offers, and both screens show one code.
    let screen = wait(
        "Ben's request",
        || {
            MembersBackend::act(&ana, MembersAction::Refresh);
            std::thread::sleep(Duration::from_millis(200));
            members(&ana)
        },
        |s| !s.requests.is_empty(),
    );
    assert_eq!(screen.requests.len(), 1);
    assert_eq!(screen.requests[0].returning, None, "Ben never was a member");
    MembersBackend::act(&ana, MembersAction::Approve(screen.requests[0].commit));
    let code = |s: &app_core::account::AccountScreen| match s.invitation.as_ref().map(|i| &i.stage)
    {
        Some(InvitationStage::Waiting { code, .. }) => code.clone(),
        _ => None,
    };
    let shown = wait(
        "Ben's code",
        || AccountBackend::screen(&ben),
        |s| code(s).is_some(),
    );
    let on_ana = wait(
        "Ana's code",
        || members(&ana),
        |s| s.approval.as_ref().is_some_and(|a| a.code.is_some()),
    );
    assert_eq!(on_ana.approval.unwrap().code, code(&shown));
    assert_eq!(on_ana.members.len(), 1, "nothing committed yet");

    AccountBackend::act(&ben, AccountAction::ConfirmInvitationCode);
    MembersBackend::act(&ana, MembersAction::ConfirmApproval);
    let screen = wait(
        "the new member",
        || members(&ana),
        |s| s.approval.is_none() && s.members.len() == 2,
    );
    assert!(screen.requests.is_empty());
    assert!(screen.invitations.is_empty(), "the invitation ended");
    assert!(screen.notice.unwrap().contains("Member added"));

    // Ben chooses a folder, and the workspace downloads into it.
    wait(
        "the join",
        || AccountBackend::screen(&ben),
        |s| {
            matches!(
                s.invitation.as_ref().map(|i| &i.stage),
                Some(InvitationStage::Joined { downloading: false })
            )
        },
    );
    let copy = Folder::new("Copy");
    AccountBackend::act(
        &ben,
        AccountAction::DownloadInvited(copy.engine.root().to_owned()),
    );
    FolderSyncBackend::attach(&ben, Some(copy.engine.clone()));
    wait(
        "the invitation to close",
        || AccountBackend::screen(&ben),
        |s| s.invitation.is_none(),
    );
    wait(
        "the file",
        || copy.files(),
        |files| files.contains_key("Plan.md"),
    );

    // A role change goes through the same backend, and Ana's section
    // lists Ben as a viewer.
    let ben_row = members(&ana)
        .members
        .iter()
        .find(|m| !m.you)
        .expect("Ben")
        .account;
    MembersBackend::act(
        &ana,
        MembersAction::SetRole {
            account: ben_row,
            role: Role::Viewer,
        },
    );
    wait(
        "the role",
        || members(&ana),
        |s| {
            s.members
                .iter()
                .any(|m| m.account == ben_row && m.role == Role::Viewer)
        },
    );
}

#[derive(Default)]
struct Waiting(
    std::sync::Mutex<Option<String>>,
    std::sync::Mutex<std::collections::BTreeSet<String>>,
);

impl FolderSyncBackend for Waiting {
    fn screen(&self) -> app_core::folder_sync::FolderSyncScreen {
        app_core::folder_sync::FolderSyncScreen {
            attention: self.0.lock().unwrap().clone(),
            waiting: self.1.lock().unwrap().clone(),
            ..Default::default()
        }
    }
    fn act(&self, _action: FolderSyncAction) {}
    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
    fn attach(&self, _engine: Option<Arc<app_core::folder_sync::WorkspaceEngine>>) {}
}

/// What waits for you in Members reaches the window once, wherever you
/// are, and comes back only when something new waits.
#[test]
fn the_window_says_once_what_sync_waits_for() {
    let data = tempfile::tempdir().unwrap();
    let mut app = app_core::App::launch(data.path());
    let backend = Arc::new(Waiting::default());
    app.set_folder_sync_backend(backend.clone());
    app.poll();
    assert!(app.notice().is_none());

    *backend.0.lock().unwrap() = Some("Files wait for you.".into());
    app.poll();
    assert_eq!(
        app.notice().map(|n| n.message.as_str()),
        Some("Files wait for you.")
    );
    let notice = app.notice().unwrap();
    assert_eq!(notice.kind, app_core::NoticeKind::Waiting);
    assert_eq!(notice.settings_page, Some(app_core::settings_section::SYNC));
    app.dismiss_notice();
    app.poll();
    assert!(app.notice().is_none(), "it says so once");

    *backend.0.lock().unwrap() = None;
    app.poll();
    *backend.0.lock().unwrap() = Some("Files wait for you.".into());
    app.poll();
    assert!(app.notice().is_some(), "something new waits");

    app.dismiss_notice();
    *backend.0.lock().unwrap() =
        Some("A new device waits for approval in Settings > Account.".into());
    app.poll();
    let page = app.notice().and_then(|notice| notice.settings_page);
    assert_eq!(page, Some(app_core::settings_section::SYNC_ACCOUNT));
}

/// Another notice comes first, and sync's follows once you close it. A second
/// file that waits says so again, in your language.
#[test]
fn a_notice_of_sync_waits_its_turn_and_comes_back_for_another_file() {
    let data = tempfile::tempdir().unwrap();
    let mut app = app_core::App::launch(data.path());
    let backend = Arc::new(Waiting::default());
    app.set_folder_sync_backend(backend.clone());
    let line = "Files wait for you in Settings > Sync before more people can read them.";
    let wait = |file: &str| {
        *backend.0.lock().unwrap() = Some(line.into());
        backend.1.lock().unwrap().insert(file.into());
    };
    app.open_folder(data.path().join("gone"));
    let start = std::time::Instant::now();
    while app.notice().is_none() && start.elapsed() < Duration::from_secs(20) {
        app.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    let other = app.notice().expect("another notice").clone();
    wait("one");
    app.poll();
    assert_eq!(app.notice(), Some(&other), "the open notice stays");
    app.dismiss_notice();
    app.poll();
    assert_eq!(app.notice().map(|n| n.message.as_str()), Some(line));
    app.dismiss_notice();
    app.poll();
    assert!(app.notice().is_none(), "it says so once");
    app.set_language(app_core::LanguageChoice::Fr);
    wait("two");
    app.poll();
    let notice = app.notice().expect("another file waits");
    assert_eq!(notice.title, "La synchronisation a besoin de vous");
    assert!(notice.message.starts_with("Des fichiers vous attendent"));
}

/// Ben's request reaches Ana with her Members section closed, even when her
/// first look for requests fails and sync then has nothing to pull, and
/// when the 10 minutes pass with nobody answering, his device posts a fresh
/// one that Ana can still approve.
/// Accepting an invitation goes on through lost answers. The server takes
/// a second acceptance from the same account as the first, and the device
/// posts the same approval request again, so Ana lists Ben's request once.
#[test]
fn an_invitation_accepted_through_lost_answers_waits_with_one_request() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (server, proxy) = runtime.block_on(sync_support::Proxy::in_front());
    let ana_id = runtime.block_on(server.person("ana@example.com"));
    let ben_id = runtime.block_on(server.person("ben@example.com"));
    let ana_data = tempfile::tempdir().unwrap();
    let ana = LiveAccount::start(
        ana_data.path().to_owned(),
        Arc::new(MemorySecrets::default()),
        Arc::new(|_| Ok(())),
    );
    AccountBackend::act(&ana, AccountAction::SetServer(server.base.clone()));
    wait(
        "the address",
        || AccountBackend::screen(&ana),
        |s| s.server == server.base,
    );
    AccountBackend::act(&ana, AccountAction::SignIn);
    approve_sign_in(&runtime, &server, &ana, ana_id);
    wait(
        "Ana's account",
        || AccountBackend::screen(&ana),
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    let folder = Folder::new("Field notes");
    folder.write("Plan.md", b"# Plan\n");
    FolderSyncBackend::attach(&ana, Some(folder.engine.clone()));
    FolderSyncBackend::act(&ana, FolderSyncAction::TurnOn);
    wait(
        "the upload",
        || FolderSyncBackend::screen(&ana),
        |s| s.phase == FolderSyncPhase::On && s.pending == 0 && s.last_success.is_some(),
    );
    MembersBackend::act(
        &ana,
        MembersAction::Invite {
            role: Role::Editor,
            your_name: "Ana".into(),
        },
    );
    let link = wait("the link", || members(&ana), |s| s.copy.is_some())
        .copy
        .unwrap()
        .0
        .to_string();

    let ben_data = tempfile::tempdir().unwrap();
    let ben = account(&ben_data);
    AccountBackend::act(&ben, AccountAction::OpenInvitation(link));
    wait(
        "the invitation",
        || AccountBackend::screen(&ben),
        |s| s.invitation.is_some(),
    );
    // The server takes Ben's acceptance and his request, and each answer
    // is lost on its way back, once.
    let accepted = Arc::new(AtomicBool::new(false));
    let requested = Arc::new(AtomicBool::new(false));
    let (accepting, requesting) = (accepted.clone(), requested.clone());
    proxy.lose(Box::new(move |method, path| {
        method == "POST"
            && ((path.ends_with("/accept") && !accepting.swap(true, Ordering::SeqCst))
                || (path == "/v2/approval-requests" && !requesting.swap(true, Ordering::SeqCst)))
    }));
    AccountBackend::act(&ben, AccountAction::AcceptInvitation);
    approve_sign_in(&runtime, &server, &ben, ben_id);
    wait(
        "the request",
        || AccountBackend::screen(&ben),
        |s| {
            matches!(
                s.invitation.as_ref().map(|i| &i.stage),
                Some(InvitationStage::Waiting { .. })
            )
        },
    );
    assert!(accepted.load(Ordering::SeqCst) && requested.load(Ordering::SeqCst));
    let screen = wait(
        "the listed request",
        || {
            MembersBackend::act(&ana, MembersAction::Refresh);
            std::thread::sleep(Duration::from_millis(200));
            members(&ana)
        },
        |s| !s.requests.is_empty(),
    );
    assert_eq!(screen.requests.len(), 1, "{:?}", screen.requests);
}

#[test]
fn an_invited_request_reaches_a_closed_section_and_outlives_its_ten_minutes() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    // Every request goes through the proxy, which names the server's origin.
    let (server, proxy) = runtime.block_on(sync_support::Proxy::in_front());
    let ana_id = runtime.block_on(server.person("ana@example.com"));
    let ben_id = runtime.block_on(server.person("ben@example.com"));
    let start = |data: &tempfile::TempDir, secrets: &Arc<MemorySecrets>| {
        LiveAccount::start(
            data.path().to_owned(),
            secrets.clone(),
            Arc::new(|_| Ok(())),
        )
    };

    let ana_data = tempfile::tempdir().unwrap();
    let ana_secrets = Arc::new(MemorySecrets::default());
    let ana = start(&ana_data, &ana_secrets);
    AccountBackend::act(&ana, AccountAction::SetServer(server.base.clone()));
    wait(
        "the address",
        || AccountBackend::screen(&ana),
        |s| s.server == server.base,
    );
    AccountBackend::act(&ana, AccountAction::SignIn);
    approve_sign_in(&runtime, &server, &ana, ana_id);
    wait(
        "Ana's account",
        || AccountBackend::screen(&ana),
        |s| matches!(&s.phase, AccountPhase::SignedIn(view) if !view.devices.is_empty()),
    );
    let folder = Folder::new("Field notes");
    folder.write("Plan.md", b"# Plan\n");
    FolderSyncBackend::attach(&ana, Some(folder.engine.clone()));
    FolderSyncBackend::act(&ana, FolderSyncAction::TurnOn);
    wait(
        "the upload",
        || FolderSyncBackend::screen(&ana),
        |s| s.phase == FolderSyncPhase::On && s.pending == 0 && s.last_success.is_some(),
    );
    MembersBackend::act(
        &ana,
        MembersAction::Invite {
            role: Role::Editor,
            your_name: "Ana".into(),
        },
    );
    let link = wait("the link", || members(&ana), |s| s.copy.is_some())
        .copy
        .unwrap()
        .0
        .to_string();

    let ben_data = tempfile::tempdir().unwrap();
    let ben = account(&ben_data);
    AccountBackend::act(&ben, AccountAction::OpenInvitation(link));
    wait(
        "the invitation",
        || AccountBackend::screen(&ben),
        |s| s.invitation.is_some(),
    );
    AccountBackend::act(&ben, AccountAction::AcceptInvitation);
    approve_sign_in(&runtime, &server, &ben, ben_id);
    wait(
        "the request",
        || AccountBackend::screen(&ben),
        |s| {
            matches!(
                s.invitation.as_ref().map(|i| &i.stage),
                Some(InvitationStage::Waiting { .. })
            )
        },
    );

    // Ana opens the app again and goes nowhere near Members. Her first
    // look for requests fails, and her realtime channel opens and pulls.
    // With nothing more to pull, the next look comes on its own schedule,
    // not with the minute's pull, which the wait below doesn't reach.
    ana.stop();
    let refused = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let refusing = refused.clone();
    proxy.forge(Box::new(move |_, path| {
        (path.ends_with("/pending-devices")
            && !refusing.swap(true, std::sync::atomic::Ordering::SeqCst))
        .then(|| (503, Vec::new()))
    }));
    let before = proxy.requests().len();
    let ana = start(&ana_data, &ana_secrets);
    FolderSyncBackend::attach(&ana, Some(folder.engine.clone()));
    wait(
        "the refused look and the channel's first pull",
        || {
            proxy.requests()[before..]
                .iter()
                .filter_map(|r| r.path.split('?').next().map(str::to_owned))
                .collect::<Vec<_>>()
        },
        |paths| {
            let opened = paths.iter().position(|p| p.ends_with("/realtime"));
            refused.load(std::sync::atomic::Ordering::SeqCst)
                && opened.is_some_and(|i| paths[i..].iter().any(|p| p.ends_with("/pull")))
        },
    );
    wait(
        "the line in the window",
        || FolderSyncBackend::screen(&ana),
        |s| {
            s.attention.as_deref()
                == Some("Someone you invited waits for approval in Settings > Sync.")
        },
    );
    proxy.honest();
    let first = wait(
        "the listed request",
        || {
            MembersBackend::act(&ana, MembersAction::Refresh);
            std::thread::sleep(Duration::from_millis(200));
            members(&ana)
        },
        |s| !s.requests.is_empty(),
    )
    .requests[0]
        .commit;

    // Nobody answers for 10 minutes.
    let posts = || {
        proxy
            .requests()
            .iter()
            .filter(|r| r.method == "POST" && r.path.starts_with("/v2/approval-requests"))
            .count()
    };
    let posted = posts();
    server.store.clock().advance(Duration::from_secs(601));
    ben.move_request_clock(app_core::sync::joining::REQUEST_LIFE);
    let screen = wait(
        "the fresh request",
        || {
            MembersBackend::act(&ana, MembersAction::Refresh);
            std::thread::sleep(Duration::from_millis(200));
            members(&ana)
        },
        |s| s.requests.len() == 1 && s.requests[0].commit != first,
    );
    MembersBackend::act(&ana, MembersAction::Approve(screen.requests[0].commit));
    let code = |s: &app_core::account::AccountScreen| match s.invitation.as_ref().map(|i| &i.stage)
    {
        Some(InvitationStage::Waiting { code, .. }) => code.clone(),
        _ => None,
    };
    let shown = wait(
        "Ben's code",
        || AccountBackend::screen(&ben),
        |s| code(s).is_some(),
    );
    let on_ana = wait(
        "Ana's code",
        || members(&ana),
        |s| s.approval.as_ref().is_some_and(|a| a.code.is_some()),
    );
    assert_eq!(on_ana.approval.unwrap().code, code(&shown));
    AccountBackend::act(&ben, AccountAction::ConfirmInvitationCode);
    MembersBackend::act(&ana, MembersAction::ConfirmApproval);
    wait(
        "the new member",
        || members(&ana),
        |s| s.approval.is_none() && s.members.len() == 2,
    );
    wait(
        "the join",
        || AccountBackend::screen(&ben),
        |s| {
            matches!(
                s.invitation.as_ref().map(|i| &i.stage),
                Some(InvitationStage::Joined { downloading: false })
            )
        },
    );
    // The fresh request counts its life on the clock that judges its
    // lapse, so Ben posted it once and kept it until he joined.
    assert_eq!(posts() - posted, 1);
}
