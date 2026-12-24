//! Files that change the group of people who read them, end to end
//! (sync-v2.md §9): whatever the order, a move leaves no copy at the old
//! place, and a copy that Noura 0.7.1 left never uploads on its own.

use std::collections::BTreeMap;

use app_core::sync::workspace::WorkspaceSync;
use app_core::sync::workspace::rebuild::HeldChoice;
use sync_protocol::matching::MARKER;
use sync_protocol::records::Level;
use sync_store::Backend;

use crate::sync_moves::{Team, rename, team};
use crate::sync_support::{Folder, Proxy, Server};

/// How the mover's app goes through the move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    Online,
    /// Signed with no connection, quit, and sent later.
    Offline,
    /// The server took the move and its answer never arrived.
    AnswerLost,
    /// The same, and the app quit before it tried again.
    AnswerLostAndQuit,
    /// The app quit right after the server answered.
    QuitAfterwards,
}

const ORDERS: [Order; 5] = [
    Order::Online,
    Order::Offline,
    Order::AnswerLost,
    Order::AnswerLostAndQuit,
    Order::QuitAfterwards,
];

/// The files a person sees, less the markers.
fn files(folder: &Folder) -> BTreeMap<String, Vec<u8>> {
    let mut files = folder.files();
    files.retain(|path, _| !path.ends_with(MARKER));
    files
}

fn reopen(team: &mut Team) {
    team.sync.lose_saves();
    team.sync = WorkspaceSync::open(
        team.folder.engine.clone(),
        team.owner.credentials.clone(),
        team.owner.secrets(),
        &team.folder.registry,
    )
    .expect("the journal opens");
}

/// A Markdown file with a frontmatter ID.
fn managed(id: &str, body: &str) -> Vec<u8> {
    format!("---\nid: {id}\ntype: note\n---\n{body}\n").into_bytes()
}

fn large() -> Vec<u8> {
    (0..700_000u32).flat_map(u32::to_le_bytes).collect()
}

/// Takes the change on the owner's disk through `order`, then lets
/// everyone catch up.
async fn carry(team: &mut Team, proxy: &Proxy, order: Order) {
    let mut service = team.owner.connect_through(&proxy.base).await;
    match order {
        Order::Online => {}
        Order::Offline => {
            team.sync.capture().expect("signed");
            reopen(team);
            team.sync.capture().expect("nothing more");
        }
        Order::AnswerLost | Order::AnswerLostAndQuit => {
            proxy.lose(Box::new(|_, path| path.ends_with("/ops")));
            team.sync
                .round(&mut service, 0)
                .await
                .expect_err("no answer");
            proxy.honest();
            if order == Order::AnswerLostAndQuit {
                reopen(team);
            }
        }
        Order::QuitAfterwards => {
            team.sync.round(&mut service, 0).await.expect("a round");
            reopen(team);
        }
    }
    team.settle().await;
}

/// Checks that the owner and the grantee hold `everything`, the outsider
/// what `outside` picks of it, and that nothing waits.
fn check(team: &Team, what: &str, everything: &BTreeMap<String, Vec<u8>>, inside: &str) {
    let names = |files: &BTreeMap<String, Vec<u8>>| files.keys().cloned().collect::<Vec<_>>();
    let public: BTreeMap<_, _> = everything
        .iter()
        .filter(|(path, _)| !path.starts_with(inside))
        .map(|(path, bytes)| (path.clone(), bytes.clone()))
        .collect();
    for (who, folder, expected) in [
        ("mover", &team.folder, everything),
        ("grantee", &team.grantee_folder, everything),
        ("outsider", &team.outsider_folder, &public),
    ] {
        let held = files(folder);
        assert_eq!(names(&held), names(expected), "{what}: the {who}'s files");
        assert!(held == *expected, "{what}: the {who}'s bytes");
    }
    for sync in [&team.sync, &team.grantee_sync, &team.outsider_sync] {
        let status = sync.status();
        assert_eq!(
            (status.pending, status.conflicts, status.held),
            (0, 0, 0),
            "{what}"
        );
    }
}

fn write(team: &Team, everything: &mut BTreeMap<String, Vec<u8>>, path: &str, bytes: Vec<u8>) {
    team.folder.write(path, &bytes);
    everything.insert(path.to_owned(), bytes);
}

fn moved(everything: &mut BTreeMap<String, Vec<u8>>, from: &str, to: &str) {
    *everything = std::mem::take(everything)
        .into_iter()
        .map(|(path, bytes)| match path.strip_prefix(from) {
            Some(rest) => (format!("{to}{rest}"), bytes),
            None => (path, bytes),
        })
        .collect();
}

async fn some_files(team: &mut Team, everything: &mut BTreeMap<String, Vec<u8>>, folder: &str) {
    write(
        team,
        everything,
        &format!("{folder}/Plain.md"),
        b"# Plain\n".to_vec(),
    );
    write(
        team,
        everything,
        &format!("{folder}/Known.md"),
        managed("note_01hzy3v7q2w4k8m6n0p5r9s1t3", "# Known"),
    );
    write(
        team,
        everything,
        &format!("{folder}/Deep/er/Live.md"),
        b"# Live\n".to_vec(),
    );
    write(
        team,
        everything,
        &format!("{folder}/Deep/small.bin"),
        vec![7; 900],
    );
    write(
        team,
        everything,
        &format!("{folder}/Deep/large.bin"),
        large(),
    );
    team.settle().await;
    // A note someone has open travels as text.
    let live = format!("{folder}/Deep/er/Live.md");
    drop(team.sync.open_text(&live).expect("opens"));
    team.settle().await;
    drop(team.grantee_sync.open_text(&live).expect("opens"));
    team.settle().await;
    assert!(
        team.sync
            .in_text_mode(&team.sync.text_rid(&live).expect("text mode"))
    );
}

async fn a_folder_moves_into_a_restricted_one(order: Order) {
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    let mut all = files(&team.folder);
    team.restrict(Level::Write).await;
    some_files(&mut team, &mut all, "Work").await;
    check(&team, "before", &all, "Pay/");

    std::fs::create_dir_all(team.folder.path("Pay/In")).unwrap();
    rename(&team.folder, "Work", "Pay/In/Work");
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    moved(&mut all, "Work/", "Pay/In/Work/");
    moved(&mut all, "Plan.md", "Pay/Plan.md");
    carry(&mut team, &proxy, order).await;
    let what = format!("{order:?}");
    check(&team, &what, &all, "Pay/");

    write(
        &team,
        &mut all,
        "Pay/Plan.md",
        b"# Plan\nedited since\n".to_vec(),
    );
    write(
        &team,
        &mut all,
        "Pay/In/Work/Plain.md",
        b"# Plain\nedited since\n".to_vec(),
    );
    write(&team, &mut all, "Open.md", b"# Open\n".to_vec());
    team.settle().await;
    check(&team, &format!("{what}, edited"), &all, "Pay/");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_that_moves_into_a_restricted_one_leaves_no_copy() {
    for order in ORDERS {
        Box::pin(a_folder_moves_into_a_restricted_one(order)).await;
    }
}

/// Restricting asks the server, so the orders that matter come after.
async fn a_full_folder_becomes_restricted(order: Order) {
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    let mut all = files(&team.folder);
    some_files(&mut team, &mut all, "Pay").await;
    let account = team.grantee.credentials.account;
    team.sync
        .restrict_folder(
            &mut team.owner.service,
            "Pay",
            &[sync_protocol::records::Access {
                account,
                level: Level::Write,
            }],
        )
        .await
        .expect("restricted");
    carry(&mut team, &proxy, order).await;
    let what = format!("{order:?}");
    check(&team, &what, &all, "Pay/");
    write(
        &team,
        &mut all,
        "Pay/Plain.md",
        b"# Plain\nedited since\n".to_vec(),
    );
    team.settle().await;
    check(&team, &format!("{what}, edited"), &all, "Pay/");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_that_holds_files_leaves_no_copy_when_restricted() {
    for order in ORDERS {
        Box::pin(a_full_folder_becomes_restricted(order)).await;
    }
}

/// A team whose owner's computer holds what 0.7.1 left behind: a copy of a
/// note at its old place, and one under `Pay (shared)`.
async fn with_left_copies<B: Backend>(server: &Server<B>) -> Team {
    let mut team = Box::pin(team(server)).await;
    team.sync.leave_copies_for_testing();
    team.folder.write("Pay/Old.md", b"# Old\n");
    team.folder.write("Pay/Scan.bin", &large());
    team.settle().await;
    team.restrict(Level::Write).await;
    team.settle().await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.settle().await;
    let here = files(&team.folder);
    for copy in ["Plan.md", "Pay (shared)/Old.md", "Pay (shared)/Scan.bin"] {
        assert!(
            here.contains_key(copy),
            "0.7.1 left {copy}: {:?}",
            here.keys()
        );
    }
    assert!(files(&team.outsider_folder).is_empty());
    team
}

fn trashed(team: &Team) -> usize {
    fn count(folder: &std::path::Path) -> usize {
        std::fs::read_dir(folder).map_or(0, |entries| {
            entries
                .flatten()
                .map(|e| {
                    if e.path().is_dir() {
                        count(&e.path())
                    } else {
                        1
                    }
                })
                .sum()
        })
    }
    count(&team.folder.path(".noura/trash"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_left_copy_that_holds_a_synced_version_goes_to_the_trash() {
    let server = Server::start().await;
    let mut team = Box::pin(with_left_copies(&server)).await;
    let before = trashed(&team);
    // The real note changed since; the copy still holds what synced once.
    team.folder.write("Pay/Plan.md", b"# Plan\nedited since\n");
    reopen(&mut team);
    // Offline too.
    team.sync.capture().expect("a capture");
    let mut all = files(&team.folder);
    assert_eq!(all.len(), 3, "{:?}", all.keys());
    assert_eq!(trashed(&team), before + 3, "all three can come back");
    team.settle().await;
    all.insert("Pay/Plan.md".into(), b"# Plan\nedited since\n".to_vec());
    check(&team, "after the update", &all, "Pay/");
}

/// Copies edited before the new version ever ran.
async fn edited_copies(server: &Server) -> Team {
    let mut team = Box::pin(with_left_copies(server)).await;
    team.folder.write("Plan.md", b"# Plan\nprivate\n");
    team.folder
        .write("Pay (shared)/Old.md", b"# Old\nprivate\n");
    team.folder.write("Pay (shared)/Scan.bin", &[1; 400_000]);
    reopen(&mut team);
    team
}

fn held(team: &Team) -> Vec<String> {
    let mut held: Vec<String> = team
        .sync
        .held()
        .into_iter()
        .map(|(rid, path)| {
            assert!(team.sync.held_copy_of_moved(&rid));
            path
        })
        .collect();
    held.sort();
    held
}

fn nothing_reached_others(team: &Team) {
    assert!(files(&team.outsider_folder).is_empty());
    let granted = files(&team.grantee_folder);
    assert_eq!(granted.len(), 3, "{:?}", granted.keys());
}

const COPIES: [&str; 3] = ["Pay (shared)/Old.md", "Pay (shared)/Scan.bin", "Plan.md"];

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_left_copy_that_differs_waits_for_you_and_never_uploads() {
    let server = Server::start().await;
    let mut team = Box::pin(edited_copies(&server)).await;
    team.sync.capture().expect("offline");
    assert_eq!(held(&team), COPIES);
    team.settle().await;
    nothing_reached_others(&team);

    // More edits, the same bytes again and a restart change nothing.
    team.folder.write("Plan.md", b"# Plan\nprivate, and more\n");
    team.settle().await;
    reopen(&mut team);
    team.settle().await;
    team.folder.write("Plan.md", b"# Plan\n");
    team.settle().await;
    assert_eq!(held(&team), COPIES);
    nothing_reached_others(&team);
    assert_eq!(
        files(&team.folder)["Pay (shared)/Old.md"],
        b"# Old\nprivate\n",
        "and the copy stays"
    );

    // The copy renamed, alone or with its folder, is still that copy.
    rename(&team.folder, "Plan.md", "Notes/Renamed.md");
    rename(&team.folder, "Pay (shared)", "Elsewhere");
    team.settle().await;
    team.folder
        .write("Notes/Renamed.md", b"# Plan\nprivate again\n");
    team.settle().await;
    assert_eq!(
        held(&team),
        ["Elsewhere/Old.md", "Elsewhere/Scan.bin", "Notes/Renamed.md"]
    );
    nothing_reached_others(&team);

    // The real note goes on syncing beside it.
    team.folder.write("Pay/Plan.md", b"# Plan\nthe real one\n");
    team.settle().await;
    assert_eq!(
        files(&team.grantee_folder)["Pay/Plan.md"],
        b"# Plan\nthe real one\n"
    );
    nothing_reached_others(&team);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn you_choose_what_a_left_copy_becomes() {
    let server = Server::start().await;
    let mut team = Box::pin(edited_copies(&server)).await;
    team.settle().await;
    let of = |team: &Team, path: &str| {
        let held = team.sync.held().into_iter();
        held.clone().find(|(_, p)| p == path).expect("held").0
    };
    let before = trashed(&team);
    let old = of(&team, "Pay (shared)/Old.md");
    team.sync
        .resolve_held(old, HeldChoice::KeepBoth)
        .expect_err("a copy has no second version");
    team.sync
        .resolve_held(old, HeldChoice::KeepLive)
        .expect("to the trash");
    assert_eq!(trashed(&team), before + 1);
    let plan = of(&team, "Plan.md");
    team.sync
        .resolve_held(plan, HeldChoice::KeepMine)
        .expect("synced");
    // The last one goes away without Noura.
    std::fs::remove_file(team.folder.path("Pay (shared)/Scan.bin")).unwrap();
    team.settle().await;
    assert_eq!(held(&team), Vec::<String>::new());
    let mut all = files(&team.folder);
    assert_eq!(all.len(), 4, "{:?}", all.keys());
    check(&team, "chosen", &all, "Pay/");
    assert_eq!(
        files(&team.outsider_folder)["Plan.md"],
        b"# Plan\nprivate\n"
    );

    // From here it's a file like any other.
    write(
        &team,
        &mut all,
        "Plan.md",
        b"# Plan\nfor everyone\n".to_vec(),
    );
    team.settle().await;
    reopen(&mut team);
    team.settle().await;
    check(&team, "a file of its own", &all, "Pay/");
}

/// The mover's journal is gone, so nothing says which file is a copy.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_journal_what_looks_like_a_copy_waits_for_you() {
    let server = Server::start().await;
    let mut team = Box::pin(with_left_copies(&server)).await;
    team.folder.write("Pay/Plan.md", b"# Plan\nedited since\n");
    team.settle().await;
    team.folder
        .write("Pay (shared)/Old.md", b"# Old\nprivate\n");
    team.folder.write("New.md", b"# New\n");
    team.sync.lose_saves();
    let journal = team
        .folder
        .path(".noura/sync")
        .join(team.owner.id().to_hex());
    std::fs::remove_dir_all(journal).unwrap();
    team.sync = WorkspaceSync::rebuild(
        &mut team.owner.service,
        team.folder.engine.clone(),
        &mut team.folder.registry,
    )
    .await
    .expect("rebuilt");
    team.settle().await;
    reopen(&mut team);
    team.settle().await;
    assert_eq!(held(&team), COPIES);
    assert_eq!(
        files(&team.outsider_folder).into_keys().collect::<Vec<_>>(),
        ["New.md"],
        "a new file still syncs"
    );
    for (rid, _) in team.sync.held() {
        team.sync
            .resolve_held(rid, HeldChoice::KeepLive)
            .expect("to the trash");
    }
    team.settle().await;
    let all = files(&team.folder);
    check(&team, "resolved", &all, "Pay/");
}

/// A note back from the trash at the place it left asks before it reaches
/// people who can't read where it moved to.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_moved_file_that_comes_back_waits_for_you() {
    let server = Server::start().await;
    let mut team = Box::pin(with_left_copies(&server)).await;
    reopen(&mut team);
    team.settle().await;
    assert!(!files(&team.folder).contains_key("Plan.md"), "in the trash");
    team.folder.write("Plan.md", b"# Plan\n");
    team.settle().await;
    team.folder.write("Plan.md", b"# Plan\nprivate\n");
    team.settle().await;
    assert_eq!(held(&team), ["Plan.md"]);
    nothing_reached_others(&team);
}

/// 0.7.1 also left a copy of a note that was open when its folder became
/// restricted, and went on sending what it held as text.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_left_copy_of_an_open_note_never_sends_text() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.sync.leave_copies_for_testing();
    team.folder.write("Pay/Live.md", b"# Live\n");
    team.settle().await;
    drop(team.sync.open_text("Pay/Live.md").expect("opens"));
    team.settle().await;
    team.restrict(Level::Write).await;
    team.settle().await;
    let copy = "Pay (shared)/Live.md";
    assert!(files(&team.folder).contains_key(copy), "0.7.1 left it");
    team.folder.write(copy, b"# Live\nprivate\n");
    reopen(&mut team);
    // The editor opens the note before the first capture.
    assert!(team.sync.open_text(copy).expect("asked").1.is_none());
    team.settle().await;
    assert!(team.sync.open_text(copy).expect("asked").1.is_none());
    assert_eq!(held(&team), [copy]);
    assert_eq!(
        files(&team.outsider_folder).into_keys().collect::<Vec<_>>(),
        ["Plan.md"]
    );
}

/// On another member's device, which held the note open as text, the copy
/// waits the same way.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_left_copy_on_another_members_device_waits_too() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.grantee_sync.leave_copies_for_testing();
    team.folder.write("Pay/Live.md", b"# Live\n");
    team.settle().await;
    drop(team.sync.open_text("Pay/Live.md").expect("opens"));
    team.settle().await;
    drop(team.grantee_sync.open_text("Pay/Live.md").expect("opens"));
    team.settle().await;
    team.restrict(Level::Write).await;
    team.settle().await;
    let copy = "Pay (shared)/Live.md";
    assert!(!files(&team.folder).contains_key(copy));
    assert!(
        files(&team.grantee_folder).contains_key(copy),
        "0.7.1 left it: {:?}",
        files(&team.grantee_folder).keys()
    );
    team.grantee_folder.write(copy, b"# Live\nprivate\n");
    team.grantee_sync.lose_saves();
    team.grantee_sync = WorkspaceSync::open(
        team.grantee_folder.engine.clone(),
        team.grantee.credentials.clone(),
        team.grantee.secrets(),
        &team.grantee_folder.registry,
    )
    .expect("the journal opens");
    team.settle().await;
    let waits = team.grantee_sync.held();
    assert_eq!(waits.len(), 1);
    assert_eq!(waits[0].1, copy);
    assert!(team.grantee_sync.held_copy_of_moved(&waits[0].0));
    assert_eq!(
        files(&team.outsider_folder).into_keys().collect::<Vec<_>>(),
        ["Plan.md"]
    );
    assert_eq!(files(&team.folder).len(), 2);
}

/// Each way a file that sits in a restricted folder could end up in front
/// of people outside it.
#[derive(Clone, Copy, Debug)]
enum Way {
    MoveOut,
    MoveOutAndEdit,
    CopyOutThenDelete,
    DeleteThenPutElsewhere,
    MoveInAndUndo,
    MoveInAndUndoBeforeSync,
    RenameFolder,
    RenameFolderAndEdit,
    MoveParent,
    MoveParentIntoRestricted,
    MoveFilesThenMarker,
    TrashAndRestoreFolder,
    TrashAndRestoreAfterRename,
    Unrestrict,
    LoseAccess,
    Conflict,
    ReplaceFolderByCopy,
}

const WAYS: [Way; 17] = [
    Way::MoveOut,
    Way::MoveOutAndEdit,
    Way::CopyOutThenDelete,
    Way::DeleteThenPutElsewhere,
    Way::MoveInAndUndo,
    Way::MoveInAndUndoBeforeSync,
    Way::RenameFolder,
    Way::RenameFolderAndEdit,
    Way::MoveParent,
    Way::MoveParentIntoRestricted,
    Way::MoveFilesThenMarker,
    Way::TrashAndRestoreFolder,
    Way::TrashAndRestoreAfterRename,
    Way::Unrestrict,
    Way::LoseAccess,
    Way::Conflict,
    Way::ReplaceFolderByCopy,
];

fn copy_folder(folder: &Folder, from: &str, to: &str) {
    for (path, bytes) in folder.files() {
        if let Some(rest) = path.strip_prefix(&format!("{from}/")) {
            folder.write(&format!("{to}/{rest}"), &bytes);
        }
    }
}

/// Saves the way most editors do: a new file takes the old one's place.
fn save(folder: &Folder, path: &str, bytes: &[u8]) {
    folder.write("../saving", bytes);
    std::fs::rename(folder.path("../saving"), folder.path(path)).unwrap();
}

const SECRET: &str = "secret";

async fn go(way: Way) -> Result<(), String> {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    std::fs::create_dir_all(team.folder.path("Team/Pay")).unwrap();
    let account = team.grantee.credentials.account;
    let access = [sync_protocol::records::Access {
        account,
        level: Level::Write,
    }];
    let domain = team
        .sync
        .restrict_folder(&mut team.owner.service, "Team/Pay", &access)
        .await
        .expect("restricted");
    team.settle().await;
    let known = managed("note_01hzy3v7q2w4k8m6n0p5r9s1t3", "# secret known");
    team.folder.write("Team/Pay/Plain.md", b"# secret plain\n");
    team.folder.write("Team/Pay/Known.md", &known);
    team.folder.write("Team/Pay/Live.md", b"# secret live\n");
    team.folder.write("Team/Pay/Scan.bin", b"secret scan");
    team.settle().await;
    drop(team.sync.open_text("Team/Pay/Live.md").expect("opens"));
    team.settle().await;
    let names = ["Plain.md", "Known.md", "Live.md", "Scan.bin"];
    let edit = |folder: &Folder, at: &str| {
        folder.write(&format!("{at}/Plain.md"), b"# secret plain, edited\n");
        save(folder, &format!("{at}/Live.md"), b"# secret live, edited\n");
    };
    // Nothing leaves without a question; these name the files that ask.
    let mut asks = 0;
    match way {
        Way::MoveOut | Way::MoveOutAndEdit => {
            for name in names {
                rename(
                    &team.folder,
                    &format!("Team/Pay/{name}"),
                    &format!("Out/{name}"),
                );
            }
            if matches!(way, Way::MoveOutAndEdit) {
                edit(&team.folder, "Out");
            }
            asks = 4;
        }
        Way::CopyOutThenDelete => {
            for name in names {
                let bytes = std::fs::read(team.folder.path(&format!("Team/Pay/{name}"))).unwrap();
                team.folder.write(&format!("Out/{name}"), &bytes);
                std::fs::remove_file(team.folder.path(&format!("Team/Pay/{name}"))).unwrap();
            }
            asks = 4;
        }
        Way::DeleteThenPutElsewhere => {
            let mut kept = Vec::new();
            for name in names {
                let path = team.folder.path(&format!("Team/Pay/{name}"));
                kept.push((name, std::fs::read(&path).unwrap()));
                std::fs::remove_file(path).unwrap();
            }
            team.settle().await;
            for (name, bytes) in kept {
                team.folder.write(&format!("Out/{name}"), &bytes);
            }
            asks = 4;
        }
        Way::MoveInAndUndo | Way::MoveInAndUndoBeforeSync => {
            rename(&team.folder, "Plan.md", "Team/Pay/Plan.md");
            if matches!(way, Way::MoveInAndUndo) {
                team.settle().await;
                team.folder.write("Team/Pay/Plan.md", b"# secret plan\n");
                team.settle().await;
                asks = 1;
            }
            rename(&team.folder, "Team/Pay/Plan.md", "Plan.md");
        }
        Way::RenameFolder => rename(&team.folder, "Team/Pay", "Team/Salary"),
        Way::RenameFolderAndEdit => {
            rename(&team.folder, "Team/Pay", "Team/Salary");
            edit(&team.folder, "Team/Salary");
        }
        Way::MoveParent => rename(&team.folder, "Team", "Archive/Team"),
        Way::MoveParentIntoRestricted => {
            std::fs::create_dir_all(team.folder.path("Vault")).unwrap();
            team.sync
                .restrict_folder(&mut team.owner.service, "Vault", &[])
                .await
                .expect("restricted");
            team.settle().await;
            rename(&team.folder, "Team", "Vault/Team");
        }
        Way::MoveFilesThenMarker => {
            for name in names {
                rename(
                    &team.folder,
                    &format!("Team/Pay/{name}"),
                    &format!("Team/New/{name}"),
                );
            }
            team.settle().await;
            let (from, to) = (format!("Team/Pay/{MARKER}"), format!("Team/New/{MARKER}"));
            rename(&team.folder, &from, &to);
        }
        Way::TrashAndRestoreFolder => {
            rename(&team.folder, "Team/Pay", "../away");
            team.settle().await;
            // The marker is back already, as sync writes it again.
            for name in names {
                rename(
                    &team.folder,
                    &format!("../away/{name}"),
                    &format!("Team/Pay/{name}"),
                );
            }
        }
        Way::TrashAndRestoreAfterRename => {
            rename(&team.folder, "Team/Pay/Plain.md", "../Plain.md");
            team.settle().await;
            rename(&team.folder, "Team/Pay", "Team/Salary");
            team.settle().await;
            rename(&team.folder, "../Plain.md", "Team/Pay/Plain.md");
            asks = 1;
        }
        Way::Unrestrict => {
            team.sync
                .delete_domain(&mut team.owner.service, domain)
                .await
                .expect("deleted");
        }
        Way::LoseAccess => {
            let own = sync_protocol::records::Access {
                account: team.owner.credentials.account,
                level: Level::Manage,
            };
            team.sync
                .set_access(&mut team.owner.service, domain, &[own])
                .await
                .expect("taken off");
            team.settle().await;
            edit(&team.grantee_folder, "Team/Pay");
            team.grantee_folder
                .write("Team/Pay/New.md", b"secret new\n");
            team.settle().await;
            rename(&team.grantee_folder, "Team/Pay/Plain.md", "Out/Plain.md");
            rename(&team.grantee_folder, "Team/Pay/Known.md", "Out/Known.md");
        }
        Way::Conflict => {
            team.folder.write("Team/Pay/Plain.md", b"# secret mine\n");
            team.grantee_folder
                .write("Team/Pay/Plain.md", b"# secret theirs\n");
            team.sync.capture().expect("signed");
            team.grantee_sync.capture().expect("signed");
            team.settle().await;
            assert_eq!(team.sync.conflicts().len(), 1);
        }
        Way::ReplaceFolderByCopy => {
            copy_folder(&team.folder, "Team/Pay", "Team/Salary");
            std::fs::remove_dir_all(team.folder.path("Team/Pay")).unwrap();
        }
    }
    let leaked = |team: &Team, when: &str| {
        let out = files(&team.outsider_folder);
        let seen: Vec<_> = out
            .iter()
            .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains(SECRET))
            .map(|(path, _)| path.clone())
            .collect();
        if seen.is_empty() {
            Ok(())
        } else {
            Err(format!("{when}: the outsider holds {seen:?}"))
        }
    };
    team.settle().await;
    leaked(&team, "after")?;
    reopen(&mut team);
    team.settle().await;
    leaked(&team, "restarted")?;
    // Whatever waits still waits after an edit.
    for folder in [&team.folder, &team.grantee_folder] {
        for (path, mut bytes) in files(folder) {
            if String::from_utf8_lossy(&bytes).contains(SECRET) && path.ends_with(".md") {
                bytes.extend(b"more\n");
                save(folder, &path, &bytes);
            }
        }
    }
    team.sync.capture().expect("offline");
    team.settle().await;
    leaked(&team, "edited")?;
    // And after another name and another edit.
    for folder in [&team.folder, &team.grantee_folder] {
        for path in files(folder).into_keys().filter(|p| p.starts_with("Out/")) {
            rename(folder, &path, &path.replace("Out/", "Other/new "));
        }
    }
    team.settle().await;
    for folder in [&team.folder, &team.grantee_folder] {
        for (path, mut bytes) in files(folder) {
            if path.starts_with("Other/") {
                bytes.extend(b"again\n");
                save(folder, &path, &bytes);
            }
        }
    }
    team.settle().await;
    leaked(&team, "renamed and edited")?;
    let asked = team.sync.status().held + team.sync.moves_for_review().len();
    if asked < asks {
        return Err(format!("{asked} of {asks} ask"));
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_in_a_restricted_folder_reaches_others_unasked() {
    let mut wrong = Vec::new();
    for way in WAYS {
        if let Err(why) = Box::pin(go(way)).await {
            wrong.push(format!("{way:?}: {why}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A copy shares its frontmatter ID with the note it came from, and it
/// doesn't keep that note from syncing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_left_copy_with_an_id_leaves_the_real_note_alone() {
    let id = "note_01hzy3v7q2w4k8m6n0p5r9s1t3";
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.sync.leave_copies_for_testing();
    team.restrict(Level::Write).await;
    team.folder.write("Known.md", &managed(id, "# Known"));
    team.settle().await;
    rename(&team.folder, "Known.md", "Pay/Known.md");
    team.settle().await;
    assert!(
        files(&team.folder).contains_key("Known.md"),
        "0.7.1 left it"
    );
    team.folder.write("Known.md", &managed(id, "# private"));
    reopen(&mut team);
    let real = managed(id, "# Known, edited since");
    team.folder.write("Pay/Known.md", &real);
    team.settle().await;
    assert_eq!(held(&team), ["Known.md"]);
    assert_eq!(files(&team.grantee_folder)["Pay/Known.md"], real);
    let outside = files(&team.outsider_folder);
    assert_eq!(outside.keys().collect::<Vec<_>>(), ["Plan.md"]);

    let rid = team.sync.held()[0].0;
    team.sync
        .resolve_held(rid, HeldChoice::KeepMine)
        .expect("synced");
    team.settle().await;
    let all = files(&team.folder);
    check(&team, "synced anyway", &all, "Pay/");
    let copy = String::from_utf8(all["Known.md"].clone()).unwrap();
    assert!(copy.contains("# private") && !copy.contains(id), "{copy}");
}

/// A member's edit that sync hasn't read when the note moves away goes with
/// the note, and people outside the folder never see it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_members_unsent_edit_goes_with_the_note_that_moved() {
    let id = "note_01hzy3v7q2w4k8m6n0p5r9s1t3";
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    team.folder.write("Known.md", &managed(id, "# Known"));
    team.settle().await;
    for name in ["Plan.md", "Known.md"] {
        rename(&team.folder, name, &format!("Pay/{name}"));
    }
    for _ in 0..3 {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
    // The move reaches the member while the files already hold an edit.
    let known = managed(id, "# Known\nwritten meanwhile");
    team.grantee_folder
        .write("Plan.md", b"# Plan\nwritten meanwhile\n");
    save(&team.grantee_folder, "Known.md", &known);
    team.grantee_sync
        .pull(&mut team.grantee.service, 0)
        .await
        .expect("pulled");
    team.settle().await;
    let all = files(&team.folder);
    assert_eq!(all.len(), 2, "{:?}", all.keys());
    assert_eq!(all["Pay/Plan.md"], b"# Plan\nwritten meanwhile\n");
    assert_eq!(all["Pay/Known.md"], known);
    check(&team, "together", &all, "Pay/");
}
