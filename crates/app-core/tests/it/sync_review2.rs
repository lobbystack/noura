//! The check before a file is sent: what it holds, and what it lets through.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use app_core::sync::workspace::WorkspaceSync;
use app_core::sync::workspace::rebuild::HeldChoice;
use collab_sandbox::SandboxDocument;
use editor_core::text_mode::{CollabDocument, Utf16Splice};
use sync_protocol::matching::MARKER;
use sync_protocol::records::{Access, Level};
use sync_store::Retention;

use crate::sync_moves::{Team, rename, team};
use crate::sync_support::{self, Folder, Server, approve, rounds};

fn files(folder: &Folder) -> BTreeMap<String, Vec<u8>> {
    let mut files = folder.files();
    files.retain(|path, _| !path.ends_with(MARKER));
    files
}

fn texts(folder: &Folder) -> BTreeMap<String, String> {
    let short = |b: Vec<u8>| String::from_utf8_lossy(&b[..b.len().min(60)]).into_owned();
    files(folder)
        .into_iter()
        .map(|(p, b)| (p, short(b)))
        .collect()
}

fn save_new(folder: &Folder, path: &str, bytes: &[u8]) {
    let temporary = folder.path(".save-tmp");
    std::fs::write(&temporary, bytes).unwrap();
    std::fs::create_dir_all(folder.path(path).parent().unwrap()).unwrap();
    std::fs::rename(temporary, folder.path(path)).unwrap();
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

fn asked(sync: &WorkspaceSync) -> Vec<String> {
    let held = sync.held().into_iter().map(|(_, path)| path);
    let moves = sync.moves_for_review().iter().map(|m| m.path.clone());
    held.chain(moves).collect()
}

fn leaks(team: &Team) -> Vec<String> {
    let seen: Vec<String> = files(&team.outsider_folder)
        .into_iter()
        .filter(|(_, b)| String::from_utf8_lossy(b).contains("secret"))
        .map(|(p, _)| p)
        .collect();
    eprintln!(
        "  owner {:?}\n  outsider {:?}\n  owner asks {:?} grantee asks {:?} LEAK {seen:?}",
        texts(&team.folder),
        texts(&team.outsider_folder),
        asked(&team.sync),
        asked(&team.grantee_sync),
    );
    seen
}

async fn restricted(server: &Server, secret: &[(&str, &[u8])]) -> Team {
    let mut team = Box::pin(team(server)).await;
    team.restrict(Level::Write).await;
    for (path, bytes) in secret {
        team.folder.write(path, bytes);
    }
    team.settle().await;
    team
}

/// A public note stopped, a restricted file took its place, and you keep
/// "the last good version" of the stopped one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn keeping_the_last_good_state_sends_no_restricted_text() {
    let server = Server::start().await;
    let mut team = restricted(&server, &[("Pay/Plan.md", b"# secret\n")]).await;
    drop(team.sync.open_text("Plan.md").expect("opens"));
    team.settle().await;
    drop(team.grantee_sync.open_text("Plan.md").expect("opens"));
    team.settle().await;
    let huge = "x".repeat(9 << 20);
    team.grantee_sync
        .sign_hostile_update("Plan.md", |client| item(client, &huge))
        .expect("signed");
    team.settle().await;
    let stopped = team.sync.stopped_notes();
    eprintln!("stopped {stopped:?}");
    assert_eq!(stopped.len(), 1);
    rename(&team.folder, "Pay/Plan.md", "Plan.md");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
    let kept = team.sync.keep_last_good(stopped[0].0);
    eprintln!("kept {kept:?}");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
}

/// A file moves out, and an app that had it open saves it again inside the
/// restricted folder. The mirror of a save at the old place outside.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_that_left_asks_though_an_editor_saved_it_inside_again() {
    let server = Server::start().await;
    let mut team = restricted(&server, &[("Pay/Boss.md", b"# secret\n")]).await;
    rename(&team.folder, "Pay/Boss.md", "Boss.md");
    team.folder.write("Pay/Boss.md", b"# secret, more\n");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
}

/// A restricted file copied over a public one of its name, after an edit
/// sync hasn't read, and then deleted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edited_file_copied_over_a_public_one_asks() {
    let server = Server::start().await;
    let mut team = restricted(&server, &[("Pay/Plan.md", b"# secret\n")]).await;
    team.folder.write("Plan.md", b"# secret, more\n");
    std::fs::remove_file(team.folder.path("Pay/Plan.md")).unwrap();
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
}

/// A file leaves the workspace, changes elsewhere and comes back outside
/// the folder under its own name.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "accepted limit: nothing ties the new file to the one deleted earlier"]
async fn a_file_that_comes_back_edited_under_its_name_asks() {
    let server = Server::start().await;
    let mut team = restricted(&server, &[("Pay/Boss.md", b"# secret\n")]).await;
    std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
    team.settle().await;
    team.folder.write("Boss.md", b"# secret, more\n");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
}

async fn saved_at_the_old_place_as(recorded: &str, saved: &str) {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    team.folder.write(recorded, b"# Public\n");
    team.settle().await;
    rename(&team.folder, recorded, &format!("Pay/{recorded}"));
    team.settle().await;
    team.folder.write(saved, b"# Public\nsecret\n");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_save_at_the_old_place_in_another_unicode_form_asks() {
    saved_at_the_old_place_as("Caf\u{e9}.md", "Cafe\u{301}.md").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_save_at_the_old_place_in_another_case_asks() {
    saved_at_the_old_place_as("Budget.md", "budget.md").await;
}

/// The owner's second computer still had the note open.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_owners_second_computer_asks_too() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    let mut second = approve(
        &server,
        &mut team.owner,
        std::slice::from_mut(team.sync.remote_mut().expect("connected")),
    )
    .await;
    let mut folder = Folder::new("Second");
    let mut sync = WorkspaceSync::download(
        &mut second.service,
        folder.engine.clone(),
        team.sync.workspace(),
        &mut folder.registry,
    )
    .await
    .expect("the download starts");
    sync.round(&mut second.service, 0).await.expect("a round");
    team.restrict(Level::Write).await;
    team.settle().await;
    for _ in 0..2 {
        sync.round(&mut second.service, 0).await.expect("a round");
    }
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.settle().await;
    for _ in 0..2 {
        sync.round(&mut second.service, 0).await.expect("a round");
    }
    eprintln!("second {:?}", texts(&folder));
    folder.write("Plan.md", b"# Plan\nsecret\n");
    for _ in 0..2 {
        sync.round(&mut second.service, 0).await.expect("a round");
    }
    team.settle().await;
    eprintln!("second asks {:?}", asked(&sync));
    assert_eq!(leaks(&team), [""; 0]);
    assert_eq!(asked(&sync), ["Plan.md"]);
}

/// A member read the note in the folder, then lost access. Their editor
/// saves what it held at the place the note left.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_member_taken_off_the_folder_is_asked_too() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    let domain = team.restrict(Level::Write).await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.settle().await;
    team.folder.write("Pay/Plan.md", b"# Plan\nsecret\n");
    team.settle().await;
    let own = Access {
        account: team.owner.credentials.account,
        level: Level::Manage,
    };
    team.sync
        .set_access(&mut team.owner.service, domain, &[own])
        .await
        .expect("taken off");
    team.settle().await;
    eprintln!("grantee {:?}", texts(&team.grantee_folder));
    team.grantee_folder
        .write("Plan.md", b"# Plan\nsecret\nmore\n");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
}

/// Text pasted by hand into a public note is yours to share.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pasted_text_and_a_copy_you_make_ask_nothing() {
    let server = Server::start().await;
    let mut team = restricted(&server, &[("Pay/Boss.md", b"# secret\n")]).await;
    team.folder.write("Plan.md", b"# Plan\n# secret\n");
    team.folder.write("Copy.md", b"# secret\n");
    team.settle().await;
    assert_eq!(asked(&team.sync), [""; 0]);
    assert_eq!(leaks(&team), ["Copy.md", "Plan.md"]);
}

/// Copies a journal but for its lock, which Windows lets nobody read while
/// a sync holds it.
fn copy_journal(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_journal(&entry.path(), &to);
        } else if entry.file_name() != "lock" {
            std::fs::copy(entry.path(), to).unwrap();
        }
    }
}

/// The app quits after it holds a file and before anything about the hold
/// reaches the disk, and the file changes before the next start.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hold_lost_in_a_crash_comes_back() {
    let server = Server::start().await;
    let mut team = restricted(
        &server,
        &[("Pay/Boss.md", b"# secret\n"), ("Boss.md", b"# public\n")],
    )
    .await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.settle().await;
    let journal = team
        .folder
        .path(".noura/sync")
        .join(team.owner.id().to_hex());
    let copy = tempfile::tempdir().unwrap();
    reopen(&mut team);
    copy_journal(&journal, copy.path());
    rename(&team.folder, "Pay/Boss.md", "Boss.md");
    team.folder.write("Plan.md", b"# Plan\nsecret\n");
    team.sync.capture().expect("held");
    let before = asked(&team.sync);
    assert_eq!(before.len(), 2, "{before:?}");
    // The crash: the journal is as before the capture.
    team.sync.lose_saves();
    std::fs::remove_dir_all(&journal).unwrap();
    copy_journal(copy.path(), &journal);
    save_new(&team.folder, "Boss.md", b"# secret, more\n");
    save_new(&team.folder, "Plan.md", b"# Plan\nsecret, more\n");
    team.sync = WorkspaceSync::open(
        team.folder.engine.clone(),
        team.owner.credentials.clone(),
        team.owner.secrets(),
        &team.folder.registry,
    )
    .expect("the journal opens");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
    assert_eq!(asked(&team.sync).len(), 2);
}

const COMMON: [&str; 8] = [
    "README.md",
    "index.md",
    "Untitled.md",
    "Notes/README.md",
    "Notes/index.md",
    "Templates/Meeting.md",
    "Daily/2026-12-24.md",
    "todo.txt",
];

/// The same common names in and out of the restricted folder, through the
/// things people and programs do to public files.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn common_names_ask_nothing() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    for name in COMMON {
        team.folder.write(name, format!("# {name}\n").as_bytes());
        team.folder
            .write(&format!("Pay/{name}"), format!("# Pay {name}\n").as_bytes());
    }
    team.settle().await;
    let mut wrong = Vec::new();
    let mut check = |team: &Team, step: &str| {
        let asks = [
            asked(&team.sync),
            asked(&team.grantee_sync),
            asked(&team.outsider_sync),
        ]
        .concat();
        let missing: Vec<String> = files(&team.folder)
            .into_iter()
            .filter(|(path, bytes)| {
                !path.starts_with("Pay/") && files(&team.outsider_folder).get(path) != Some(bytes)
            })
            .map(|(path, _)| path)
            .collect();
        eprintln!("{step}: asks {asks:?} missing {missing:?}");
        if !asks.is_empty() || !missing.is_empty() {
            wrong.push(format!("{step}: {asks:?} {missing:?}"));
        }
    };
    check(&team, "start");
    for name in COMMON {
        save_new(&team.folder, name, format!("# {name}\nedited\n").as_bytes());
    }
    team.settle().await;
    check(&team, "saved by replacing");
    for name in COMMON {
        std::fs::remove_file(team.folder.path(name)).unwrap();
    }
    team.settle().await;
    check(&team, "deleted");
    for name in COMMON {
        team.folder
            .write(name, format!("# {name}\nnew\n").as_bytes());
    }
    team.settle().await;
    check(&team, "made again");
    // A cloud drive writes every file again with the same bytes.
    for (name, bytes) in files(&team.folder) {
        save_new(&team.folder, &name, &bytes);
    }
    team.settle().await;
    check(&team, "rewritten by a cloud drive");
    // A note from a template, and tomorrow's note.
    let template = files(&team.folder)["Templates/Meeting.md"].clone();
    team.folder.write("Notes/Meeting.md", &template);
    team.folder.write("Daily/2026-12-25.md", b"# Tomorrow\n");
    team.folder
        .write("Pay/Daily/2026-12-25.md", b"# Tomorrow, pay\n");
    team.settle().await;
    check(&team, "a template and a daily note");
    rename(&team.folder, "Notes/README.md", "Archive/README.md");
    team.folder.write("Notes/README.md", b"# Notes, again\n");
    team.settle().await;
    check(&team, "moved among public folders");
    // A restricted one goes away in one look, a public one changes later.
    std::fs::remove_file(team.folder.path("Pay/README.md")).unwrap();
    team.settle().await;
    team.folder.write("README.md", b"# Changed later\n");
    team.settle().await;
    check(&team, "changed after its namesake went");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A git checkout takes a restricted file away and changes public ones of
/// the same name in one go.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a restricted file that goes away in the same look as a change to a public one of its name asks, since a copy over it looks the same"]
async fn a_checkout_asks_nothing() {
    let server = Server::start().await;
    let mut team = restricted(
        &server,
        &[
            ("Pay/README.md", b"# Pay\n"),
            ("README.md", b"# Main\n"),
            ("Pay/Other/index.md", b"# Pay index\n"),
        ],
    )
    .await;
    std::fs::remove_file(team.folder.path("Pay/README.md")).unwrap();
    std::fs::remove_file(team.folder.path("Pay/Other/index.md")).unwrap();
    save_new(&team.folder, "README.md", b"# Branch\n");
    save_new(&team.folder, "docs/index.md", b"# Docs\n");
    team.settle().await;
    leaks(&team);
    assert_eq!(asked(&team.sync), [""; 0]);
}

/// New notes that start alike: one was made in the folder and thrown away.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_note_that_starts_like_a_deleted_one_asks_nothing() {
    let server = Server::start().await;
    let mut team = restricted(&server, &[("Pay/Untitled.md", b"# \n")]).await;
    std::fs::remove_file(team.folder.path("Pay/Untitled.md")).unwrap();
    team.settle().await;
    team.folder.write("Untitled.md", b"# \n");
    team.settle().await;
    leaks(&team);
    assert_eq!(asked(&team.sync), [""; 0]);
}

/// Notes start as `Untitled.md` and then go into the folder, five times.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn count_the_questions_for_notes_that_start_outside() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    let mut asks = 0;
    for i in 0..5 {
        team.folder
            .write("Untitled.md", format!("# Note {i}\n").as_bytes());
        team.settle().await;
        for (rid, _) in team.sync.held() {
            asks += 1;
            team.sync
                .resolve_held(rid, HeldChoice::KeepMine)
                .expect("resolved");
        }
        team.settle().await;
        rename(&team.folder, "Untitled.md", &format!("Pay/Note {i}.md"));
        team.settle().await;
    }
    eprintln!("QUESTIONS for 5 notes: {asks}");
}

/// A workspace of 5,000 notes loses its journal.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn count_the_questions_after_a_lost_journal() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    let count: usize = 5_000;
    let name = |i: usize| {
        format!(
            "Area {}/{}.md",
            i / 50,
            ["README", "index", "Untitled"][i % 3].to_owned() + &(i % 50 / 3).to_string()
        )
    };
    for i in 0..count {
        team.folder
            .write(&name(i), format!("# Public {i}\n").as_bytes());
    }
    for i in 0..200 {
        team.folder.write(
            &format!("Pay/{}", name(i)),
            format!("# Pay {i}\n").as_bytes(),
        );
    }
    let start = Instant::now();
    for _ in 0..40 {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
        if team.sync.status().pending == 0 {
            break;
        }
    }
    eprintln!(
        "SENT in {:?}, asks {}",
        start.elapsed(),
        asked(&team.sync).len()
    );
    let start = Instant::now();
    team.sync.capture().expect("a look");
    eprintln!("ONE LOOK {:?}", start.elapsed());
    // Changed while the journal is gone: ten edits and thirty new files.
    for i in 0..10 {
        team.folder.write(&name(i * 7), b"# edited meanwhile\n");
    }
    for i in 0..30 {
        let new = ["README0.md", "index1.md", "Fresh.md"][i % 3];
        team.folder
            .write(&format!("New {i}/{new}"), format!("# New {i}\n").as_bytes());
    }
    team.sync.lose_saves();
    let journal = team
        .folder
        .path(".noura/sync")
        .join(team.owner.id().to_hex());
    std::fs::remove_dir_all(journal).unwrap();
    let start = Instant::now();
    team.sync = WorkspaceSync::rebuild(
        &mut team.owner.service,
        team.folder.engine.clone(),
        &mut team.folder.registry,
    )
    .await
    .expect("rebuilt");
    for _ in 0..40 {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
    eprintln!("REBUILT in {:?}", start.elapsed());
    let copies = team
        .sync
        .held()
        .iter()
        .filter(|(rid, _)| team.sync.held_copy_of_moved(rid))
        .count();
    eprintln!(
        "QUESTIONS after a lost journal: {} held, {copies} about restricted text",
        team.sync.held().len()
    );
}

/// The answer got lost, the server dropped the records, and you edited the
/// note again before the laptop came back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_after_a_dropped_change_is_never_lost() {
    let retention = Retention {
        retained_bytes: 1,
        ..Retention::default()
    };
    for theirs in [false, true] {
        let mut pair =
            sync_support::pair_of_accounts_on(Server::start_with_retention(4, retention).await)
                .await;
        pair.sync_a.set_checkpoint_wait(Duration::ZERO);
        pair.sync_b.set_checkpoint_wait(Duration::ZERO);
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
        pair.a.write("Note.md", b"mine, later\n");
        pair.a.write("New.md", b"new\n");
        pair.sync_a.capture().expect("signed");
        for i in 0..14 {
            if theirs && i == 3 {
                pair.b.write("Note.md", b"theirs\n");
            }
            pair.b
                .write(&format!("Away{i}.md"), format!("# {i}\n").as_bytes());
            pair.sync_b
                .round(&mut pair.desktop.service, 0)
                .await
                .expect("a round");
            pair.server.store.maintain().await.expect("a pass");
        }
        for _ in 0..4 {
            let done = pair.sync_a.round(&mut pair.service, 0).await;
            eprintln!("{done:?}");
            pair.sync_b
                .round(&mut pair.desktop.service, 0)
                .await
                .expect("a round");
        }
        eprintln!(
            "theirs {theirs}: laptop {:?} desktop {:?} held {:?} conflicts {} pending {}",
            texts(&pair.a).get("Note.md"),
            texts(&pair.b).get("Note.md"),
            pair.sync_a.held(),
            pair.sync_a.status().conflicts,
            pair.sync_a.status().pending
        );
        assert_eq!(texts(&pair.a)["Note.md"], "mine, later\n");
        assert!(files(&pair.b).contains_key("New.md"));
        let known = !pair.sync_a.held().is_empty() || pair.sync_a.status().conflicts > 0;
        assert!(known || texts(&pair.b)["Note.md"] == "mine, later\n");
    }
}

/// An edit during a second download waits, and each answer works.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_file_held_during_a_second_download_takes_each_answer() {
    for (choice, moved) in [
        (HeldChoice::KeepLive, false),
        (HeldChoice::KeepMine, false),
        (HeldChoice::KeepBoth, false),
        (HeldChoice::KeepMine, true),
    ] {
        let mut pair = sync_support::pair().await;
        rounds(&mut pair).await;
        pair.sync_a
            .restrict_folder(&mut pair.service, "Pay", &[])
            .await
            .expect("restricted");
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
            sync_support::downloaded_folder(&mut pair.service, pair.sync_a.workspace(), "Again")
                .await;
        if moved {
            rename(&again, "Plan.md", "Pay/Plan.md");
            again.write("Pay/Plan.md", b"# my edit\n");
        } else {
            again.write("Plan.md", b"# my edit\n");
        }
        for _ in 0..6 {
            let done = sync.round(&mut pair.service, 0).await;
            eprintln!(
                "  {done:?} held {:?} files {:?}",
                sync.held(),
                texts(&again)
            );
        }
        let mine = |folder: &Folder| texts(folder).into_values().any(|t| t.contains("my edit"));
        assert!(mine(&again), "the edit is gone, moved {moved}");
        for (rid, _) in sync.held() {
            sync.resolve_held(rid, choice).expect("resolved");
        }
        for _ in 0..3 {
            sync.round(&mut pair.service, 0).await.expect("goes on");
            pair.sync_b
                .round(&mut pair.desktop.service, 0)
                .await
                .expect("a round");
        }
        eprintln!(
            "{choice:?} moved {moved}: here {:?} there {:?} held {:?} conflicts {}",
            texts(&again),
            texts(&pair.b),
            sync.held(),
            sync.status().conflicts
        );
        assert_eq!(files(&again), files(&pair.b), "{choice:?} moved {moved}");
        if choice != HeldChoice::KeepLive {
            assert!(mine(&pair.b));
        }
        assert_eq!(sync.status().pending, 0);
    }
}

fn varint(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn item(client: u64, text: &str) -> Vec<u8> {
    let mut out = vec![1, 1];
    varint(client, &mut out);
    out.push(0);
    out.push(0x84);
    out.push(0);
    out.push(0);
    varint(text.len() as u64, &mut out);
    out.extend_from_slice(text.as_bytes());
    out.push(0);
    out
}

/// A public note has two versions to choose from. A restricted file takes
/// its place, and you answer the older question first.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn answering_a_conflict_sends_no_restricted_text() {
    let server = Server::start().await;
    let mut team = restricted(&server, &[("Pay/Plan.md", b"# secret\n")]).await;
    team.folder.write("Plan.md", b"# Plan, mine\n");
    team.grantee_folder.write("Plan.md", b"# Plan, theirs\n");
    team.sync.capture().expect("signed");
    team.grantee_sync.capture().expect("signed");
    team.settle().await;
    let conflicts = team.sync.conflicts();
    assert_eq!(conflicts.len(), 1);
    rename(&team.folder, "Pay/Plan.md", "Plan.md");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
    let mine = conflicts[0]
        .branches
        .iter()
        .find(|b| b.on_disk)
        .expect("yours");
    let chosen = team.sync.choose(conflicts[0].rid, mine.key);
    eprintln!("chosen {chosen:?}");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
}

fn type_at(document: &mut SandboxDocument, start: usize, text: &str) {
    document.edit(
        vec![Utf16Splice {
            start,
            removed: 0,
            inserted: text.to_owned(),
        }],
        true,
    );
}

/// A member edits a note in the editor offline while the owner moves it into
/// the folder. Their words go with the note, and the document they typed in
/// ends. What an editor that hasn't heard of it still types there, and
/// closing the note, which writes a snapshot of the whole document, send
/// nothing to the note's old readers.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn typing_on_in_a_note_that_moved_into_the_folder_sends_nothing() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    let (_, document) = team.grantee_sync.open_text("Plan.md").expect("opens");
    let mut document = document.expect("the document");
    for _ in 0..12 {
        type_at(&mut document, 0, "x");
        team.grantee_sync.text_tick(Instant::now()).expect("a tick");
    }
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    for _ in 0..2 {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
    team.settle().await;
    let typed = "x".repeat(12);
    for folder in [&team.folder, &team.grantee_folder] {
        let texts = texts(folder);
        assert!(texts["Pay/Plan.md"].contains(&typed), "{texts:?}");
        assert!(!texts.contains_key("Plan.md"), "{texts:?}");
    }
    assert_eq!(team.grantee_sync.take_left_notes().len(), 1);
    type_at(&mut document, 0, "secret ");
    team.grantee_sync.text_tick(Instant::now()).expect("a tick");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0], "while the note is open");
    let _ = team.grantee_sync.close_text("Plan.md");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0], "after the note closed");
}

/// Two members type in an open note as the owner moves it into the folder,
/// which one of them can't read. The words of the one who can go with the
/// note. The other's stay in the file on their own computer, and wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_as_a_note_moves_into_the_folder_stay_on_disk() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.restrict(Level::Write).await;
    let mut documents = Vec::new();
    for sync in [&mut team.grantee_sync, &mut team.outsider_sync] {
        let (_, document) = sync.open_text("Plan.md").expect("opens");
        documents.push(document.expect("the document"));
        sync.text_tick(Instant::now()).expect("a tick");
    }
    team.settle().await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    for _ in 0..2 {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
    for (document, words) in documents.iter_mut().zip(["mine ", "theirs "]) {
        type_at(document, 0, words);
    }
    team.settle().await;
    for (folder, path, words) in [
        (&team.folder, "Pay/Plan.md", "mine "),
        (&team.grantee_folder, "Pay/Plan.md", "mine "),
        (&team.outsider_folder, "Plan.md", "theirs "),
    ] {
        let texts = texts(folder);
        assert!(
            texts.get(path).is_some_and(|t| t.contains(words)),
            "{texts:?}"
        );
    }
    let outside = texts(&team.outsider_folder);
    assert!(
        !outside.values().any(|t| t.contains("mine ")),
        "{outside:?}"
    );
    // One question, on the other's computer alone.
    let held = team.outsider_sync.held();
    let paths: Vec<&str> = held.iter().map(|(_, path)| path.as_str()).collect();
    assert_eq!(paths, ["Plan.md"], "it asks");
    for sync in [&team.sync, &team.grantee_sync, &team.outsider_sync] {
        assert_eq!(sync.conflicts(), []);
    }
    assert_eq!(team.grantee_sync.status().held, 0);
}

/// A member types on after a removal ended their sync. The editor leaves the
/// document, so the words go to the file rather than stay in memory.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_after_a_removal_leave_the_document() {
    use app_core::sync::members::MemberChange;

    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    let (_, document) = team.grantee_sync.open_text("Plan.md").expect("opens");
    let mut document = document.expect("the document");
    team.settle().await;
    let ben = team.grantee.credentials.account;
    team.sync
        .change_member(&mut team.owner.service, MemberChange::Remove(ben))
        .await
        .expect("removed");
    for _ in 0..3 {
        let _ = team.grantee_sync.round(&mut team.grantee.service, 0).await;
    }
    assert!(team.grantee_sync.status().ended.is_some());
    team.grantee_sync.take_left_notes();
    type_at(&mut document, 0, "mine ");
    // The document takes the edit on its own thread, so this looks again as
    // the app does.
    let mut left = Vec::new();
    for _ in 0..100 {
        let _ = team.grantee_sync.round(&mut team.grantee.service, 0).await;
        left = team.grantee_sync.take_left_notes();
        if !left.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(left.len(), 1);
}

/// After a lost journal a public file has an ordinary question open. A
/// restricted note with an ID takes its place, and you keep both or yours.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ordinary_question_sends_no_restricted_text() {
    let note = b"---\nid: task_01jbcdefghjkmnpqrstvwxyz0a\ntype: task\nstatus: todo\n---\nsecret\n";
    for choice in [HeldChoice::KeepBoth, HeldChoice::KeepMine] {
        let server = Server::start().await;
        let mut team = restricted(&server, &[("Pay/Boss.md", note)]).await;
        team.sync.lose_saves();
        std::fs::remove_dir_all(
            team.folder
                .path(".noura/sync")
                .join(team.owner.id().to_hex()),
        )
        .unwrap();
        team.folder.write("Plan.md", b"# Plan, edited meanwhile\n");
        team.sync = WorkspaceSync::rebuild(
            &mut team.owner.service,
            team.folder.engine.clone(),
            &mut team.folder.registry,
        )
        .await
        .expect("rebuilt");
        team.settle().await;
        let held = team.sync.held();
        assert_eq!(held.len(), 1, "the scenario needs one ordinary question");
        rename(&team.folder, "Pay/Boss.md", "Plan.md");
        let done = team.sync.resolve_held(held[0].0, choice);
        eprintln!("{choice:?}: {done:?}");
        team.settle().await;
        assert_eq!(leaks(&team), [""; 0], "{choice:?}");
        assert!(!asked(&team.sync).is_empty(), "{choice:?} asks nothing");
    }
}

/// Empty and tiny files are alike without coming from each other, also when
/// the journal is lost.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn empty_and_tiny_files_ask_nothing() {
    let server = Server::start().await;
    let mut team = restricted(
        &server,
        &[
            ("Pay/empty.txt", b""),
            ("Pay/tiny.txt", b"\n"),
            ("Pay/kept.txt", b""),
        ],
    )
    .await;
    for path in ["Pay/empty.txt", "Pay/tiny.txt"] {
        std::fs::remove_file(team.folder.path(path)).unwrap();
    }
    team.settle().await;
    team.folder.write("blank.txt", b"");
    team.folder.write("line.txt", b"\n");
    team.settle().await;
    let live = asked(&team.sync);
    std::fs::remove_file(team.folder.path("blank.txt")).unwrap();
    team.settle().await;
    team.sync.lose_saves();
    std::fs::remove_dir_all(
        team.folder
            .path(".noura/sync")
            .join(team.owner.id().to_hex()),
    )
    .unwrap();
    team.folder.write("another.txt", b"");
    team.sync = WorkspaceSync::rebuild(
        &mut team.owner.service,
        team.folder.engine.clone(),
        &mut team.folder.registry,
    )
    .await
    .expect("rebuilt");
    team.settle().await;
    let rebuilt = asked(&team.sync);
    assert_eq!((live, rebuilt), (vec![], vec![]));
}

/// The same bytes stand in both groups. The restricted twin leaves with an
/// edit, and the public one goes on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_twin_that_leaves_with_an_edit_asks() {
    let server = Server::start().await;
    let mut team = restricted(
        &server,
        &[("Pay/Twin.md", b"# Twin\n"), ("Twin.md", b"# Twin\n")],
    )
    .await;
    rename(&team.folder, "Pay/Twin.md", "Moved.md");
    team.folder.write("Moved.md", b"# Twin\nsecret\n");
    team.folder.write("Twin.md", b"# Twin\npublic edit\n");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
    assert_eq!(asked(&team.sync), ["Moved.md"]);
    assert_eq!(
        texts(&team.outsider_folder)["Twin.md"],
        "# Twin\npublic edit\n"
    );
}

/// A record nobody can open sits on a public note. An edit of the note goes
/// out as usual, and a restricted file that takes its place waits.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unreadable_record_neither_asks_nor_hides_a_leak() {
    for own in [false, true] {
        let server = Server::start().await;
        let mut team = restricted(&server, &[("Pay/Boss.md", b"# secret\n")]).await;
        if own {
            let rid = team.sync.rid_at("Plan.md").expect("syncs");
            team.sync.sign_unreadable(rid).expect("signed");
        } else {
            let rid = team.grantee_sync.rid_at("Plan.md").expect("syncs");
            team.grantee_sync.sign_unreadable(rid).expect("signed");
        }
        team.settle().await;
        team.folder.write("Plan.md", b"# Plan, later\n");
        team.settle().await;
        assert_eq!(asked(&team.sync), [""; 0], "own {own}");
        assert_eq!(texts(&team.outsider_folder)["Plan.md"], "# Plan, later\n");
        rename(&team.folder, "Pay/Boss.md", "Plan.md");
        team.settle().await;
        assert_eq!(leaks(&team), [""; 0], "own {own}");
        assert_eq!(asked(&team.sync), ["Plan.md"], "own {own}");
    }
}

/// The question is on screen, the note outside is saved by replacing it, and
/// an app that had it open saves at the old place. Noura looks each time.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_file_saved_again_waits_when_an_app_saves_inside() {
    let server = Server::start().await;
    let mut team = restricted(&server, &[("Pay/Boss.md", b"# secret\n")]).await;
    rename(&team.folder, "Pay/Boss.md", "Boss.md");
    team.settle().await;
    assert_eq!(asked(&team.sync), ["Boss.md"]);
    save_new(&team.folder, "Boss.md", b"# secret, out\n");
    team.settle().await;
    assert_eq!(asked(&team.sync), ["Boss.md"]);
    save_new(&team.folder, "Pay/Boss.md", b"# secret, inside\n");
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
    assert_eq!(asked(&team.sync), ["Boss.md"]);
}

/// Both files are saved by replacing them between two looks, as while Noura
/// is closed, so no file ID says which one left.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn both_files_replaced_between_two_looks_still_ask() {
    for asked_before in [false, true] {
        let server = Server::start().await;
        let mut team = restricted(&server, &[("Pay/Boss.md", b"# secret\n")]).await;
        rename(&team.folder, "Pay/Boss.md", "Boss.md");
        if asked_before {
            team.settle().await;
            assert_eq!(asked(&team.sync), ["Boss.md"]);
        }
        save_new(&team.folder, "Boss.md", b"# secret, out\n");
        save_new(&team.folder, "Pay/Boss.md", b"# secret, inside\n");
        reopen(&mut team);
        team.settle().await;
        assert_eq!(leaks(&team), [""; 0], "asked before {asked_before}");
        assert_eq!(asked(&team.sync), ["Boss.md"]);
        reopen(&mut team);
        team.settle().await;
        assert_eq!(leaks(&team), [""; 0], "asked before {asked_before}");
        assert_eq!(asked(&team.sync), ["Boss.md"]);
    }
}

/// An app saves a restricted note by replacing it while you write new notes
/// elsewhere.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_replaced_restricted_file_asks_nothing_about_new_ones() {
    let server = Server::start().await;
    let mut team = restricted(&server, &[("Pay/Boss.md", b"# secret\n")]).await;
    save_new(&team.folder, "Pay/Boss.md", b"# secret, inside\n");
    save_new(&team.folder, "Shopping.md", b"# Milk\n");
    team.settle().await;
    assert_eq!(asked(&team.sync), [""; 0]);
    assert!(team.outsider_folder.files().contains_key("Shopping.md"));
}

/// Random saves, moves, copies, deletes and answers in and out of a
/// restricted folder: looking a file up in the index gives what reading
/// every object gives.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_index_answers_like_the_scan() {
    let mut left = 0;
    for seed in 1..=6_u64 {
        let server = Server::start().await;
        let mut team = restricted(&server, &[("Pay/Boss.md", b"# secret\n")]).await;
        let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut next = |below: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from(state % below as u64).unwrap()
        };
        let folders = ["", "Pay/", "Pay/In/", "Other/"];
        let names = ["Boss.md", "boss.md", "README.md", "Plan.md", "Data.txt"];
        for step in 0..60 {
            let place = |next: &mut dyn FnMut(usize) -> usize| {
                format!("{}{}", folders[next(4)], names[next(5)])
            };
            let to = place(&mut next);
            let from = place(&mut next);
            let there = team.folder.path(&from).is_file();
            let bytes = match next(4) {
                0 => b"# \n".to_vec(),
                1 => format!(
                    "---\nid: note_01j9z3y7q8r2s4t6v8w0x2y4z{}\ntype: note\n---\n# N\n",
                    next(4) + 2
                )
                .into_bytes(),
                _ => format!("# text {}\n", next(6)).into_bytes(),
            };
            match next(8) {
                0 | 1 => team.folder.write(&to, &bytes),
                2 => save_new(&team.folder, &to, &bytes),
                3 | 4 if there => rename(&team.folder, &from, &to),
                5 if there => {
                    let copied = std::fs::read(team.folder.path(&from)).unwrap();
                    team.folder.write(&to, &copied);
                }
                6 if there => std::fs::remove_file(team.folder.path(&from)).unwrap(),
                7 => {
                    if let Some((rid, _)) = team.sync.held().first().cloned() {
                        let choices = [HeldChoice::KeepMine, HeldChoice::KeepLive];
                        let _ = team.sync.resolve_held(rid, choices[next(2)]);
                    } else if let Some(review) = team.sync.moves_for_review().first() {
                        let rid = review.rid;
                        team.sync.confirm_move_as_asked(rid);
                    }
                }
                _ => {}
            }
            left += team.sync.compare_traces();
            if step % 3 == 0 {
                team.settle().await;
                left += team.sync.compare_traces();
            }
            if step % 20 == 19 {
                reopen(&mut team);
            }
        }
    }
    println!("{left} files had left a restricted folder");
    assert!(left > 100, "the operations hardly touched the rule: {left}");
}

/// The same as above, with a public file of that name where the restricted
/// one went.
#[ignore = "accepted limit: two known files changed in place, as when both are edited"]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_public_file_replaced_between_two_looks_asks() {
    let server = Server::start().await;
    let mut team = restricted(&server, &[("Pay/Plan.md", b"# secret\n")]).await;
    save_new(&team.folder, "Plan.md", b"# secret, out\n");
    save_new(&team.folder, "Pay/Plan.md", b"# secret, inside\n");
    reopen(&mut team);
    team.settle().await;
    assert_eq!(leaks(&team), [""; 0]);
}
