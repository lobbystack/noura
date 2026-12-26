//! Review of the list of file IDs: a note that waits outside its folder, and
//! an app that keeps the old file as a backup when it saves.

use app_core::sync::workspace::WorkspaceSync;
use local_core::StandIn;
use sync_protocol::records::Level;

use crate::sync_moves::{Team, rename, team};
use crate::sync_support::Server;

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

/// Where an app keeps the backup, and what happens to it. Each case takes
/// long on Windows, so there only the most ordinary ones run.
#[cfg(unix)]
const BACKUPS: &[&str] = &["Out.bak", "Out.old.md", ".hidden/Out.md", "../Out.md"];
#[cfg(unix)]
const THEN: &[&str] = &["stays", "deleted", "put back", "saved again"];
#[cfg(windows)]
const BACKUPS: &[&str] = &["Out.bak", "Out.old.md"];
#[cfg(windows)]
const THEN: &[&str] = &["stays", "saved again"];

/// A note waits outside its folder when an app saves it: the old file becomes
/// a backup and a new one takes its place.
async fn a_waiting_note_saved_with_a_backup(ids: Option<StandIn>) {
    let mut wrong = Vec::new();
    for to in ["Out.md", "A.md"] {
        for &backup in BACKUPS {
            for &then in THEN {
                let server = Server::start().await;
                let mut team = on(&server, ids, &[("Pay/A.md", b"# secret 1\n")]).await;
                rename(&team.folder, "Pay/A.md", to);
                team.settle().await;
                let first = asked(&team.sync);
                rename(&team.folder, to, backup);
                team.folder.write(to, b"# secret 2, saved\n");
                team.settle().await;
                let second = asked(&team.sync);
                match then {
                    "deleted" => std::fs::remove_file(team.folder.path(backup)).unwrap(),
                    "put back" => rename(&team.folder, backup, "Pay/A.md"),
                    "saved again" => {
                        rename(&team.folder, to, backup);
                        team.folder.write(to, b"# secret 3, saved\n");
                    }
                    _ => {}
                }
                team.settle().await;
                team.folder.write(to, b"# secret 4, edited\n");
                team.settle().await;
                let line = format!(
                    "{ids:?} {to} backup {backup} {then}: first {first:?}, second {second:?}, \
                     asks {:?}, leaks {:?}",
                    asked(&team.sync),
                    leaks(&team)
                );
                eprintln!("BACKUP {line}");
                if !leaks(&team).is_empty() || !asked(&team.sync).contains(&to.to_owned()) {
                    wrong.push(line);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_note_saved_with_a_backup_goes_on_waiting() {
    Box::pin(a_waiting_note_saved_with_a_backup(None)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_note_saved_with_a_backup_goes_on_waiting_with_ids_on_request() {
    Box::pin(a_waiting_note_saved_with_a_backup(Some(StandIn::OnRequest))).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_note_saved_with_a_backup_goes_on_waiting_without_ids() {
    Box::pin(a_waiting_note_saved_with_a_backup(Some(StandIn::Never))).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_note_saved_with_a_backup_goes_on_waiting_with_linux_ids() {
    Box::pin(a_waiting_note_saved_with_a_backup(Some(StandIn::Linux))).await;
}
