//! Files that leave a restricted folder, and computers that stopped sending.

use std::collections::BTreeMap;
use std::time::Duration;

use app_core::sync::workspace::WorkspaceSync;
use app_core::sync::workspace::rebuild::HeldChoice;
use sync_protocol::matching::MARKER;
use sync_protocol::records::Level;
use sync_store::{Backend, Retention};

use crate::sync_moves::{Team, rename, team};
use crate::sync_support::{self, Folder, Pair, Proxy, Server, rounds};

const SECRET: &str = "secret";

fn files(folder: &Folder) -> BTreeMap<String, Vec<u8>> {
    let mut files = folder.files();
    files.retain(|path, _| !path.ends_with(MARKER));
    files
}

fn texts(folder: &Folder) -> BTreeMap<String, String> {
    let short = |b: Vec<u8>| String::from_utf8_lossy(&b[..b.len().min(80)]).into_owned();
    files(folder)
        .into_iter()
        .map(|(p, b)| (p, short(b)))
        .collect()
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

/// Prints where everyone stands, and fails when the outsider holds a secret.
fn no_leak(team: &Team, when: &str) {
    let ask: Vec<_> = team.sync.held();
    eprintln!(
        "{when}\n  owner {:?}\n  grantee {:?}\n  outsider {:?}\n  held {ask:?} / {:?} reviews {:?}\n  skipped {:?}",
        texts(&team.folder),
        texts(&team.grantee_folder),
        texts(&team.outsider_folder),
        team.grantee_sync.held(),
        team.sync.moves_for_review(),
        team.sync.status().skipped,
    );
    let seen: Vec<_> = files(&team.outsider_folder)
        .into_iter()
        .filter(|(_, b)| String::from_utf8_lossy(b).contains(SECRET))
        .map(|(p, _)| p)
        .collect();
    assert!(seen.is_empty(), "{when}: the outsider holds {seen:?}");
}

/// Finder's "Replace": the restricted file takes a public file's place.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_moved_out_over_a_public_file_asks_first() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    team.folder.write("Pay/Plan.md", b"# secret plan\n");
    team.settle().await;
    rename(&team.folder, "Pay/Plan.md", "Plan.md");
    team.settle().await;
    no_leak(&team, "replaced");
}

/// An editor that had the note open saves at the place the note left.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_editor_saving_at_the_old_place_asks_first() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.settle().await;
    team.folder
        .write("Plan.md", b"# Plan\nsecret typed after the move\n");
    team.settle().await;
    no_leak(&team, "saved at the old place");
}

/// The same on another member's computer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_members_editor_saving_at_the_old_place_asks_first() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.settle().await;
    team.grantee_folder
        .write("Plan.md", b"# Plan\nsecret typed after the move\n");
    team.settle().await;
    no_leak(&team, "saved at the old place by a member");
}

/// The journal is lost, and the note has another name in the folder now.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_left_copy_of_a_renamed_note_waits_without_a_journal() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.sync.leave_copies_for_testing();
    team.restrict(Level::Write).await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.settle().await;
    assert!(files(&team.folder).contains_key("Plan.md"));
    rename(&team.folder, "Pay/Plan.md", "Pay/Budget.md");
    team.folder.write("Pay/Budget.md", b"# Budget\n");
    team.settle().await;
    team.folder.write("Plan.md", b"# Plan\nsecret\n");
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
    no_leak(&team, "rebuilt");
}

/// A member's rename was signed offline, then the owner's move arrived. The
/// text they write later must not go outside.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn text_written_after_a_move_that_met_a_signed_change_stays_inside() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    team.grantee_folder.write("Plan.md", b"# Plan\nbefore\n");
    team.grantee_sync.capture().expect("signed offline");
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    for _ in 0..2 {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
    team.settle().await;
    no_leak(&team, "met");
    for folder in [&team.folder, &team.grantee_folder] {
        for path in files(folder).into_keys() {
            folder.write(
                &path,
                format!("# {path}\nsecret written later\n").as_bytes(),
            );
        }
    }
    team.settle().await;
    no_leak(&team, "written later");
}

/// Two notes named alike, one restricted and one public. A member deletes
/// the public one while the owner edits it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_public_note_with_a_restricted_namesake_is_no_copy() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    team.folder.write("README.md", b"# Welcome\n");
    team.folder.write("Pay/README.md", b"# About pay\n");
    team.settle().await;
    std::fs::remove_file(team.outsider_folder.path("README.md")).unwrap();
    team.outsider_sync
        .round(&mut team.outsider.service, 0)
        .await
        .expect("a round");
    team.folder.write("README.md", b"# Welcome, edited\n");
    // The pull comes before the edit is read.
    team.sync
        .pull(&mut team.owner.service, 0)
        .await
        .expect("pulled");
    team.settle().await;
    no_leak(&team, "edited and deleted");
    for (rid, path) in team.sync.held() {
        assert!(!team.sync.held_copy_of_moved(&rid), "{path} is no copy");
    }
}

/// You delete a public note and take it back out of the trash.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restored_public_note_with_a_restricted_namesake_syncs() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    team.folder.write("README.md", b"# Welcome\n");
    team.folder.write("Pay/README.md", b"# About pay\n");
    team.settle().await;
    std::fs::remove_file(team.folder.path("README.md")).unwrap();
    team.settle().await;
    team.folder.write("README.md", b"# Welcome\n");
    team.settle().await;
    no_leak(&team, "restored");
    assert!(files(&team.outsider_folder).contains_key("README.md"));
}

/// Two folders with files named alike leave together; each file keeps its
/// own text once you confirm.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn namesakes_that_leave_together_keep_their_text() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    for f in ["a", "b", "c", "d"] {
        team.folder
            .write(&format!("Pay/{f}/README.md"), format!("# {f}\n").as_bytes());
    }
    team.settle().await;
    for f in ["a", "b", "c", "d"] {
        rename(&team.folder, &format!("Pay/{f}"), &format!("Out/{f}"));
        team.folder.write(
            &format!("Out/{f}/README.md"),
            format!("# {f} edited\n").as_bytes(),
        );
    }
    team.settle().await;
    let asked: Vec<_> = team.sync.moves_for_review().iter().map(|m| m.rid).collect();
    assert_eq!(asked.len(), 4);
    for rid in asked {
        team.sync.confirm_move_as_asked(rid);
    }
    team.settle().await;
    no_leak(&team, "confirmed");
    for f in ["a", "b", "c", "d"] {
        let path = format!("Out/{f}/README.md");
        let want = format!("# {f} edited\n");
        for folder in [&team.folder, &team.grantee_folder, &team.outsider_folder] {
            assert_eq!(texts(folder).get(&path), Some(&want));
        }
    }
    assert_eq!(files(&team.folder).len(), 5);
}

/// The real note went away for good, so the left copy is the last one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_left_copy_survives_when_the_real_note_was_deleted() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.sync.leave_copies_for_testing();
    team.restrict(Level::Write).await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.settle().await;
    std::fs::remove_file(team.folder.path("Pay/Plan.md")).unwrap();
    team.settle().await;
    assert!(files(&team.folder).contains_key("Plan.md"));
    reopen(&mut team);
    team.settle().await;
    no_leak(&team, "updated");
    let kept = files(&team.folder).contains_key("Plan.md");
    assert!(kept, "the last copy went to the trash without a question");
}

/// The server took several edits of one note, the answer got lost, and the
/// server dropped the older ones before the laptop came back.
async fn answer_lost_then_pruned(stuck: bool) {
    let retention = Retention {
        retained_bytes: 1,
        ..Retention::default()
    };
    let mut pair: Pair<_> =
        sync_support::pair_of_accounts_on(Server::start_with_retention(4, retention).await).await;
    pair.sync_a.set_checkpoint_wait(Duration::ZERO);
    pair.sync_b.set_checkpoint_wait(Duration::ZERO);
    pair.a.write("Note.md", b"zero\n");
    rounds(&mut pair).await;
    for text in ["one\n", "two\n", "three\n"] {
        pair.a.write("Note.md", text.as_bytes());
        pair.sync_a.capture().expect("signed");
    }
    pair.proxy.lose(Box::new(|_, path| path.ends_with("/ops")));
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect_err("no answer");
    pair.proxy.honest();
    pair.sync_a.lose_saves();
    let open = |pair: &Pair<_>| {
        WorkspaceSync::open(
            pair.a.engine.clone(),
            pair.laptop.credentials.clone(),
            pair.laptop.secrets(),
            &pair.a.registry,
        )
        .expect("opens")
    };
    pair.sync_a = open(&pair);
    if stuck {
        pair.sync_a.seal_taken_again_for_testing();
        pair.sync_a.lose_saves();
        pair.sync_a = open(&pair);
    }
    for i in 0..14 {
        pair.b
            .write(&format!("Away{i}.md"), format!("# {i}\n").as_bytes());
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .expect("a round on the desktop");
        pair.server.store.maintain().await.expect("a pass");
    }
    assert_eq!(pair.b.files()["Note.md"], b"three\n");
    pair.sync_a.set_checkpoint_wait(Duration::ZERO);
    for round in 0..4 {
        let result = pair.sync_a.round(&mut pair.service, 0).await;
        eprintln!(
            "round {round}: {result:?} pending {}",
            pair.sync_a.status().pending
        );
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .expect("a round on the desktop");
        eprintln!(
            "  desktop has {:?}, held {:?}",
            texts(&pair.b).get("Note.md"),
            pair.sync_a.held()
        );
    }
    assert_eq!(texts(&pair.b)["Note.md"], "three\n", "the newer text stays");
    assert_eq!(texts(&pair.a)["Note.md"], "three\n");
    assert_eq!(pair.sync_a.status().pending, 0);
    assert_eq!(pair.sync_a.status().conflicts, 0);
    assert_eq!(pair.sync_a.held(), [], "asks nothing");
    pair.a.write("After.md", b"after\n");
    for _ in 0..2 {
        pair.sync_a
            .round(&mut pair.service, 0)
            .await
            .expect("a round");
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .expect("a round");
    }
    assert!(files(&pair.b).contains_key("After.md"), "it sends again");
}

/// As above, but this computer pulled everything before it got stuck, and
/// only its own later edit of the note is left on the server.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stuck_computer_with_a_part_dropped_sends_no_old_text() {
    let retention = Retention {
        retained_bytes: 1,
        ..Retention::default()
    };
    let mut pair =
        sync_support::pair_of_accounts_on(Server::start_with_retention(4, retention).await).await;
    pair.sync_a.set_checkpoint_wait(Duration::ZERO);
    pair.sync_b.set_checkpoint_wait(Duration::ZERO);
    pair.a.write("Note.md", b"zero\n");
    rounds(&mut pair).await;
    for text in ["one\n", "two\n", "three\n"] {
        pair.a.write("Note.md", text.as_bytes());
        pair.sync_a.capture().expect("signed");
    }
    pair.proxy.lose(Box::new(|_, path| path.ends_with("/ops")));
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect_err("no answer");
    pair.proxy.honest();
    pair.sync_a.seal_taken_again_for_testing();
    pair.sync_a.lose_saves();
    pair.sync_a = WorkspaceSync::open(
        pair.a.engine.clone(),
        pair.laptop.credentials.clone(),
        pair.laptop.secrets(),
        &pair.a.registry,
    )
    .expect("opens");
    for i in 0..14 {
        pair.b
            .write(&format!("Away{i}.md"), format!("# {i}\n").as_bytes());
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .expect("a round on the desktop");
        pair.server.store.maintain().await.expect("a pass");
        // The stuck computer still reads, as 0.7.1 did.
        if i % 2 == 0 {
            let _ = pair.sync_a.pull(&mut pair.service, 0).await;
        }
    }
    pair.b.write("Note.md", b"newer\n");
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("a round");
    for _ in 0..4 {
        let result = pair.sync_a.round(&mut pair.service, 0).await;
        eprintln!("{result:?} pending {}", pair.sync_a.status().pending);
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .expect("a round");
        eprintln!(
            "  held {:?} status {:?}",
            pair.sync_a.held(),
            pair.sync_a.status()
        );
        eprintln!(
            "  laptop {:?} desktop {:?}",
            texts(&pair.a).get("Note.md"),
            texts(&pair.b).get("Note.md")
        );
    }
    assert_eq!(texts(&pair.b)["Note.md"], "newer\n");
    assert_eq!(texts(&pair.a)["Note.md"], "newer\n");
    assert_eq!(pair.sync_a.status().conflicts, 0);
    assert_eq!(pair.sync_a.status().pending, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn edits_the_server_took_and_dropped_go_out_no_second_time() {
    answer_lost_then_pruned(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stuck_computer_whose_records_were_dropped_sends_no_old_text() {
    answer_lost_then_pruned(true).await;
}

/// The other person edited the note while the 0.7.1 computer was stuck.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stuck_computer_sends_nothing_over_a_newer_edit() {
    let mut pair = sync_support::pair_of_accounts_on(Server::start().await).await;
    pair.a.write("Note.md", b"zero\n");
    rounds(&mut pair).await;
    for text in ["one\n", "two\n"] {
        pair.a.write("Note.md", text.as_bytes());
        pair.sync_a.capture().expect("signed");
    }
    pair.proxy.lose(Box::new(|_, path| path.ends_with("/ops")));
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect_err("no answer");
    pair.proxy.honest();
    pair.sync_a.seal_taken_again_for_testing();
    pair.sync_a.lose_saves();
    pair.sync_a = WorkspaceSync::open(
        pair.a.engine.clone(),
        pair.laptop.credentials.clone(),
        pair.laptop.secrets(),
        &pair.a.registry,
    )
    .expect("opens");
    for _ in 0..2 {
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .expect("a round");
    }
    assert_eq!(pair.b.files()["Note.md"], b"two\n");
    pair.b.write("Note.md", b"newer\n");
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("a round");
    rounds(&mut pair).await;
    rounds(&mut pair).await;
    assert_eq!(texts(&pair.b)["Note.md"], "newer\n");
    assert_eq!(texts(&pair.a)["Note.md"], "newer\n");
    assert_eq!(pair.sync_a.status().conflicts, 0);
    assert_eq!(pair.sync_a.status().pending, 0);
}

/// "Sync anyway" by someone who can't write the place the copy sits in.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copy_that_waits_holds_no_other_file_back() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.sync.leave_copies_for_testing();
    team.restrict(Level::Write).await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.settle().await;
    team.folder.write("Plan.md", b"# Plan\nsecret\n");
    reopen(&mut team);
    team.settle().await;
    assert_eq!(team.sync.held().len(), 1);
    // The person clears the copy away and starts a new note in its place.
    std::fs::remove_file(team.folder.path("Plan.md")).unwrap();
    team.settle().await;
    assert_eq!(team.sync.held().len(), 0);
    team.folder.write("Plan.md", b"# A new plan for everyone\n");
    team.settle().await;
    no_leak(&team, "a new note");
    let asks = team.sync.held().len() + team.sync.moves_for_review().len();
    assert!(
        files(&team.outsider_folder).contains_key("Plan.md") || asks == 1,
        "neither synced nor asked"
    );
    let _ = HeldChoice::KeepMine;
}

#[allow(dead_code)]
fn unused<B: Backend>(_: &Pair<B>, _: &Proxy) {}

/// Saves `path` the way many apps do: a new file takes the old one's place.
fn save_new(folder: &Folder, path: &str, bytes: &[u8]) {
    let temporary = folder.path(".save-tmp");
    std::fs::write(&temporary, bytes).unwrap();
    std::fs::rename(temporary, folder.path(path)).unwrap();
}

/// An attachment leaves, and another app saves it at its new place.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_attachment_saved_again_after_it_left_asks_first() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    team.folder.write("Pay/Scan.png", b"\x89PNG secret one");
    team.settle().await;
    rename(&team.folder, "Pay/Scan.png", "Scan.png");
    save_new(&team.folder, "Scan.png", b"\x89PNG secret two");
    team.settle().await;
    no_leak(&team, "attachment");
    assert_eq!(team.sync.moves_for_review().len(), 1);
}

/// The app quits while the question is open, and the file changes meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_that_waits_still_waits_after_a_crash() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    team.folder.write("Pay/Boss.md", b"secret\n");
    team.settle().await;
    rename(&team.folder, "Pay/Boss.md", "Boss.md");
    team.settle().await;
    reopen(&mut team);
    save_new(&team.folder, "Boss.md", b"secret, edited\n");
    team.settle().await;
    no_leak(&team, "edited after a crash");
    reopen(&mut team);
    rename(&team.folder, "Boss.md", "Chief.md");
    team.settle().await;
    no_leak(&team, "renamed after a crash");
}

/// Noura is closed. A file leaves, gets another name and is saved again.
#[ignore = "nothing ties the file to where it was: another name, file ID and bytes"]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_that_left_renamed_and_edited_asks_first() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    team.folder.write("Pay/Boss.md", b"secret\n");
    team.settle().await;
    rename(&team.folder, "Pay/Boss.md", "Chief.md");
    save_new(&team.folder, "Chief.md", b"secret, edited\n");
    team.settle().await;
    no_leak(&team, "renamed and edited");
}

/// Noura can't list the restricted folder for a while, and a public file
/// with a name from it is new.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_public_file_leaves_an_unreadable_folders_file_alone() {
    use std::os::unix::fs::PermissionsExt;
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    team.folder.write("Pay/Deep/README.md", b"# About pay\n");
    team.settle().await;
    let deep = team.folder.path("Pay/Deep");
    let mode = |m| std::fs::set_permissions(&deep, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o000);
    team.folder.write("README.md", b"# Welcome\n");
    team.settle().await;
    let asked: Vec<_> = team.sync.moves_for_review().iter().map(|m| m.rid).collect();
    let held = team.sync.held();
    eprintln!("asked {asked:?} held {held:?}");
    for rid in asked {
        team.sync.confirm_move_as_asked(rid);
    }
    team.settle().await;
    mode(0o755);
    team.settle().await;
    no_leak(&team, "readable again");
    assert_eq!(
        files(&team.grantee_folder)
            .get("Pay/Deep/README.md")
            .map(Vec::as_slice),
        Some(&b"# About pay\n"[..]),
        "the restricted file is gone"
    );
}

/// An edit made while a second download still runs is kept.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_during_a_second_download_is_kept() {
    let mut pair = sync_support::pair().await;
    rounds(&mut pair).await;
    let long: String = (0..3_000).map(|line| format!("line {line}\n")).collect();
    for text in 0..50 {
        pair.a
            .write("Plan.md", format!("# Plan {text}\n{long}").as_bytes());
        pair.sync_a
            .round(&mut pair.service, 0)
            .await
            .expect("a round");
    }
    let (again, mut sync) =
        sync_support::downloaded_folder(&mut pair.service, pair.sync_a.workspace(), "Again").await;
    eprintln!("first page: {:?}", texts(&again));
    again.write("Plan.md", b"# my edit\n");
    again.write("Other.md", b"# other\n");
    let mut last = None;
    for round in 0..12 {
        let done = sync.round(&mut pair.service, 0).await;
        last = Some(done.is_ok());
        eprintln!(
            "{round} {done:?} {:?} held {:?}",
            texts(&again),
            sync.held()
        );
    }
    let kept = texts(&again).into_values().any(|t| t.contains("my edit"));
    assert!(kept, "the edit is gone");
    rounds(&mut pair).await;
    eprintln!(
        "other file arrived: {}",
        files(&pair.b).contains_key("Other.md")
    );
    eprintln!("others {:?} {:?}", texts(&pair.a), texts(&pair.b));
    let newest = texts(&pair.b).into_values().any(|t| t.contains("Plan 49"));
    assert!(
        newest || !sync.held().is_empty() || sync.status().conflicts > 0,
        "the last synced text is gone without a question"
    );
    assert_eq!(last, Some(true), "sync stays stopped");
    assert!(files(&pair.b).contains_key("Other.md"));
}
