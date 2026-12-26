//! Review of the lasting file IDs: files that can't be read as they leave,
//! copied workspaces, two at once, and how many questions come.

use app_core::sync::workspace::WorkspaceSync;
use local_core::StandIn;
use sync_protocol::records::Level;

use crate::sync_moves::{Team, rename, team};
use crate::sync_support::{Folder, Server};

const EVERY: [Option<StandIn>; 4] = [
    None,
    Some(StandIn::OnRequest),
    Some(StandIn::Never),
    Some(StandIn::Linux),
];

async fn on(server: &Server, ids: Option<StandIn>, files: &[(&str, &[u8])]) -> Team {
    let mut team = Box::pin(team(server)).await;
    team.folder.engine.stand_in_file_ids(ids);
    team.restrict(Level::Write).await;
    for (path, bytes) in files {
        team.folder.write(path, bytes);
    }
    team.settle().await;
    team
}

fn save_new(folder: &Folder, path: &str, bytes: &[u8]) {
    let temporary = folder.path(".save-tmp");
    std::fs::write(&temporary, bytes).unwrap();
    std::fs::rename(temporary, folder.path(path)).unwrap();
}

fn asked(sync: &WorkspaceSync) -> Vec<String> {
    let held = sync.held().into_iter().map(|(_, path)| path);
    let moves = sync.moves_for_review().iter().map(|m| m.path.clone());
    let mut asked: Vec<String> = held.chain(moves).collect();
    asked.sort();
    asked
}

fn leaks(team: &Team) -> Vec<String> {
    let files = team.outsider_folder.files().into_iter();
    files
        .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains("secret"))
        .map(|(path, _)| path)
        .collect()
}

#[cfg(unix)]
fn readable(folder: &Folder, path: &str, yes: bool) {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::Permissions::from_mode(if yes { 0o644 } else { 0 });
    std::fs::set_permissions(folder.path(path), mode).unwrap();
}

/// An app keeps the file that left to itself while it edits it, as many do
/// on Windows, and Noura looks meanwhile.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_locked_file_that_left_asks_once_it_reads() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for shown in [true, false] {
            for to in ["Boss.md", "Moved.md"] {
                let server = Server::start().await;
                let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
                rename(&team.folder, "Pay/Boss.md", to);
                if shown {
                    team.settle().await;
                    assert_eq!(asked(&team.sync), [to]);
                }
                team.folder.write(to, b"# secret, edited\n");
                readable(&team.folder, to, false);
                team.settle().await;
                let locked = asked(&team.sync);
                readable(&team.folder, to, true);
                team.settle().await;
                let line = format!(
                    "{ids:?} shown {shown} {to}: while locked {locked:?}, then {:?}, leaks {:?}",
                    asked(&team.sync),
                    leaks(&team)
                );
                eprintln!("LOCKED {line}");
                if !leaks(&team).is_empty() {
                    wrong.push(line);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The workspace comes back from a copy that kept no times, so every ID and
/// every time is new, and a restricted note had left it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copied_workspace_hides_no_leak() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for keeps_times in [true, false] {
            let server = Server::start().await;
            let files: [(&str, &[u8]); 3] = [
                ("Pay/Boss.md", b"# secret\n"),
                ("Pay/Stay.md", b"# Stay\n"),
                ("Notes/Open.md", b"# Open\n"),
            ];
            let mut team = on(&server, ids, &files).await;
            rename(&team.folder, "Pay/Boss.md", "Moved.md");
            team.folder.write("Moved.md", b"# secret, edited\n");
            for (path, bytes) in team.folder.files() {
                let at = team.folder.path(&path);
                let time = std::fs::metadata(&at).unwrap().modified().unwrap();
                save_new(&team.folder, &path, &bytes);
                if keeps_times {
                    let file = std::fs::File::options().write(true).open(&at).unwrap();
                    file.set_modified(time).unwrap();
                }
            }
            team.settle().await;
            let line = format!(
                "{ids:?} keeps times {keeps_times}: asks {:?}, leaks {:?}",
                asked(&team.sync),
                leaks(&team)
            );
            eprintln!("COPIED {line}");
            if !leaks(&team).is_empty() {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Two leave at once, one over a public note, from two folders, then again
/// under other names.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_that_leave_at_once_both_ask() {
    for ids in EVERY {
        for forget in [false, true] {
            let server = Server::start().await;
            let files: [(&str, &[u8]); 3] = [
                ("Pay/One.md", b"# secret 1\n"),
                ("Pay/In/Two.md", b"# secret 2\n"),
                ("Open.md", b"# Open\n"),
            ];
            let mut team = on(&server, ids, &files).await;
            if forget {
                team.sync.forget_file_ids();
            }
            rename(&team.folder, "Pay/One.md", "Open.md");
            rename(&team.folder, "Pay/In/Two.md", "Else/Three.md");
            team.folder.write("Open.md", b"# secret 1, edited\n");
            team.folder.write("Else/Three.md", b"# secret 2, edited\n");
            team.settle().await;
            assert_eq!(leaks(&team), [""; 0], "{ids:?} {forget}");
            assert_eq!(asked(&team.sync).len(), 2, "{ids:?} {forget}");
            rename(&team.folder, "Open.md", "A.md");
            rename(&team.folder, "Else/Three.md", "B.md");
            team.folder.write("A.md", b"# secret 1, again\n");
            team.folder.write("B.md", b"# secret 2, again\n");
            team.settle().await;
            assert_eq!(leaks(&team), [""; 0], "{ids:?} {forget}, again");
            assert_eq!(asked(&team.sync).len(), 2, "{ids:?} {forget}, again");
        }
    }
}

/// The first restricted folder, made while nothing read file IDs, and a note
/// leaves it before the next look.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_leaves_the_first_restricted_folder_at_once() {
    for ids in EVERY {
        let server = Server::start().await;
        let mut team = Box::pin(team(&server)).await;
        team.folder.engine.stand_in_file_ids(ids);
        team.folder.write("Pay/Boss.md", b"# secret\n");
        team.folder.write("Open.md", b"# Open\n");
        team.settle().await;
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
        rename(&team.folder, "Pay/Boss.md", "Moved.md");
        team.folder.write("Moved.md", b"# secretly edited\n");
        team.settle().await;
        eprintln!(
            "FIRST {ids:?} asks {:?} leaks {:?}",
            asked(&team.sync),
            leaks(&team)
        );
        assert!(
            !team.outsider_folder.files().contains_key("Moved.md"),
            "{ids:?}"
        );
        assert_eq!(asked(&team.sync), ["Moved.md"], "{ids:?}");
    }
}

/// How many questions one restricted note brings on a drive without IDs.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn count_the_questions_without_file_ids() {
    let server = Server::start().await;
    let count: usize = 600;
    let mut team = on(
        &server,
        Some(StandIn::Never),
        &[("Pay/Boss.md", b"# secret\n")],
    )
    .await;
    for i in 0..count {
        let text = format!("# Note {i}\n");
        team.folder.write(&format!("N/{i}.md"), text.as_bytes());
    }
    for _ in 0..3 {
        team.settle().await;
    }
    assert_eq!(asked(&team.sync), [""; 0]);
    let say = |team: &Team, what: &str| eprintln!("COUNT {what}: {}", asked(&team.sync).len());
    team.folder.write("Pay/Boss.md", b"# secret, edited\n");
    team.settle().await;
    say(&team, "one restricted edit alone");
    for i in 0..10 {
        team.folder.write(&format!("N/{i}.md"), b"# One by one\n");
        team.settle().await;
    }
    say(&team, "ten public edits after it");
    team.folder
        .write("Pay/Boss.md", b"# secret, edited again\n");
    for i in 100..400 {
        let text = format!("# Edited {i}\n");
        team.folder.write(&format!("N/{i}.md"), text.as_bytes());
    }
    team.settle().await;
    say(&team, "a restricted edit and 300 public ones in one look");
    std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
    team.settle().await;
    say(&team, "the restricted note deleted alone");
    team.folder.write("N/500.md", b"# After\n");
    team.settle().await;
    say(&team, "a public edit after that");
    assert_eq!(leaks(&team), [""; 0]);
}
