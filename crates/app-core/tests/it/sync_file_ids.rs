//! How sync tells files apart when the system reports IDs only on request,
//! gives a deleted file's to a new one, or has none that last.

use app_core::sync::workspace::WorkspaceSync;
use local_core::StandIn;
use sync_protocol::records::Level;

use crate::sync_moves::{Team, rename, team};
use crate::sync_support::{Folder, Server};

const EVERY: [StandIn; 3] = [StandIn::OnRequest, StandIn::Never, StandIn::Linux];

/// A team whose owner's computer reports file IDs as `ids` does, with a
/// restricted folder and `files`.
async fn on(server: &Server, ids: StandIn, files: &[(&str, &[u8])]) -> Team {
    let mut team = Box::pin(team(server)).await;
    team.folder.engine.stand_in_file_ids(Some(ids));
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

/// Gives the file at `path` a set time.
fn at_time(folder: &Folder, path: &str) {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    let mut options = std::fs::File::options();
    let file = options.write(true).open(folder.path(path)).unwrap();
    let times = std::fs::FileTimes::new().set_modified(time);
    file.set_times(times).unwrap();
}

fn asked(sync: &WorkspaceSync) -> Vec<String> {
    let held = sync.held().into_iter().map(|(_, path)| path);
    let moves = sync.moves_for_review().iter().map(|m| m.path.clone());
    let mut asked: Vec<String> = held.chain(moves).collect();
    asked.sort();
    asked
}

fn text(folder: &Folder, path: &str) -> Option<String> {
    let bytes = folder.files().remove(path)?;
    Some(String::from_utf8(bytes).unwrap())
}

#[cfg(unix)]
fn no_secret_left(team: &Team, what: &str) {
    assert_eq!(leaks(team), [""; 0], "{what}: reached the outsider");
}

fn leaks(team: &Team) -> Vec<String> {
    let files = team.outsider_folder.files().into_iter();
    files
        .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains("secret"))
        .map(|(path, _)| path)
        .collect()
}

/// Every way a restricted file can leave in one look with nothing but its
/// place to know it by. `forget` starts from a journal without file IDs.
async fn ways_out(ids: StandIn, forget: bool) {
    type Step = fn(&Folder);
    let ways: [(&str, Step); 6] = [
        ("renamed and edited", |folder| {
            rename(folder, "Pay/Boss.md", "Moved.md");
            folder.write("Moved.md", b"# secret, edited\n");
        }),
        ("the same, and another public note changed", |folder| {
            rename(folder, "Pay/Boss.md", "Moved.md");
            folder.write("Moved.md", b"# secret, edited\n");
            folder.write("Boss.md", b"# Public, edited\n");
        }),
        ("over a public note, and saved inside again", |folder| {
            rename(folder, "Pay/Boss.md", "Boss.md");
            folder.write("Pay/Boss.md", b"# secret, inside\n");
        }),
        ("under another name, and saved inside again", |folder| {
            rename(folder, "Pay/Boss.md", "Moved.md");
            folder.write("Moved.md", b"# secret, edited\n");
            folder.write("Pay/Boss.md", b"# secret, inside\n");
        }),
        ("both replaced", |folder| {
            rename(folder, "Pay/Boss.md", "Notes/Boss.md");
            save_new(folder, "Notes/Boss.md", b"# secret, out\n");
            save_new(folder, "Pay/Boss.md", b"# secret, inside\n");
        }),
        ("in and saved at the old place", |folder| {
            rename(folder, "Plan.md", "Pay/Plan.md");
            folder.write("Plan.md", b"# secret, late\n");
        }),
    ];
    let mut wrong = Vec::new();
    for (what, step) in ways {
        let what = format!("{ids:?}, forgotten {forget}, {what}");
        let server = Server::start().await;
        let files: [(&str, &[u8]); 2] =
            [("Pay/Boss.md", b"# secret\n"), ("Boss.md", b"# Public\n")];
        let mut team = Box::pin(team(&server)).await;
        team.folder.engine.stand_in_file_ids(Some(ids));
        team.restrict(Level::Write).await;
        // Written one after the other, both can have the same time.
        for (path, bytes) in files {
            team.folder.write(path, bytes);
            at_time(&team.folder, path);
        }
        team.settle().await;
        if forget {
            team.sync.forget_file_ids();
        }
        step(&team.folder);
        team.settle().await;
        let waits = asked(&team.sync);
        if waits.is_empty() || !leaks(&team).is_empty() {
            wrong.push(format!("{what}: asks {waits:?}, leaks {:?}", leaks(&team)));
        }
        // One that didn't ask shows with its next edit what sync took it for.
        if waits.is_empty() {
            team.folder.write("Boss.md", b"# secret, later\n");
        }
        // The file that waits gets another name and another edit.
        for path in waits {
            if let Some(name) = path.strip_suffix(".md").filter(|p| !p.contains('/')) {
                let to = format!("{name} again.md");
                rename(&team.folder, &path, &to);
                team.folder.write(&to, b"# secret, and again\n");
            }
        }
        team.settle().await;
        let waits = asked(&team.sync);
        if waits.is_empty() || !leaks(&team).is_empty() {
            let leaks = leaks(&team);
            wrong.push(format!(
                "{what}, then renamed: asks {waits:?}, leaks {leaks:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_leaves_unasked_without_file_ids() {
    Box::pin(ways_out(StandIn::Never, false)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_leaves_unasked_with_file_ids_on_request() {
    Box::pin(ways_out(StandIn::OnRequest, false)).await;
}

/// The first look after an update from a version that kept no file IDs, or
/// ones that don't last.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_leaves_unasked_at_the_first_look_after_an_update() {
    Box::pin(ways_out(StandIn::OnRequest, true)).await;
    Box::pin(ways_out(StandIn::Linux, true)).await;
}

/// That first look uploads nothing and asks nothing, and ordinary work goes
/// on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_journal_without_file_ids_takes_them_quietly() {
    for ids in EVERY {
        let server = Server::start().await;
        let files: [(&str, &[u8]); 4] = [
            ("Pay/Boss.md", b"# secret\n"),
            ("Pay/Twin.md", b"# Twin\n"),
            ("Twin.md", b"# Twin\n"),
            ("Notes/Scan.bin", &[7; 900]),
        ];
        let mut team = on(&server, ids, &files).await;
        for _ in 0..2 {
            team.sync.forget_file_ids();
            assert_eq!(team.sync.capture().expect("a look"), 0, "{ids:?}");
            assert_eq!(asked(&team.sync), [""; 0], "{ids:?}");
        }
        // The first look after the next update sees ordinary work.
        team.sync.forget_file_ids();
        team.folder.write("Plan.md", b"# Plan, edited\n");
        team.folder.write("New.md", b"# New\n");
        rename(&team.folder, "Notes/Scan.bin", "Notes/Moved.bin");
        team.settle().await;
        assert_eq!(asked(&team.sync), [""; 0], "{ids:?}");
        let there = text(&team.outsider_folder, "Plan.md");
        assert_eq!(there.as_deref(), Some("# Plan, edited\n"), "{ids:?}");
        assert!(text(&team.outsider_folder, "New.md").is_some(), "{ids:?}");
        let names = team.outsider_folder.files();
        assert!(names.contains_key("Notes/Moved.bin"), "{ids:?}");
        assert!(!names.contains_key("Notes/Scan.bin"), "{ids:?}");
        // Later looks take one change at a time without a question.
        for path in ["Pay/Boss.md", "Plan.md", "Pay/New.md", "Other.md"] {
            save_new(&team.folder, path, b"# Saved again\n");
            team.settle().await;
        }
        assert_eq!(asked(&team.sync), [""; 0], "{ids:?}");
    }
}

/// A workspace without a restricted folder never asks for a file ID.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ordinary_workspace_asks_for_no_file_ids() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    let engine = team.folder.engine.clone();
    engine.stand_in_file_ids(Some(StandIn::OnRequest));
    let with_ids = || {
        let files = engine.synced_listing().unwrap().files;
        files.iter().filter(|f| f.file_id.is_some()).count()
    };
    team.folder.write("Boss.md", b"# Public\n");
    team.settle().await;
    rename(&team.folder, "Boss.md", "Moved.md");
    team.settle().await;
    assert_eq!(with_ids(), 0);
    team.restrict(Level::Write).await;
    team.settle().await;
    assert!(with_ids() > 0);
}

/// Linux gives the next new file the inode number of a deleted one.
#[cfg(unix)]
mod reused {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    fn number(folder: &Folder, path: &str) -> u64 {
        let file = std::fs::symlink_metadata(folder.path(path)).unwrap();
        file.ino()
    }

    /// The restricted note leaves and both files are replaced, and the one
    /// inside gets the number of the note that left.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_new_file_inside_with_the_old_number_hides_no_leak() {
        let server = Server::start().await;
        let files: [(&str, &[u8]); 1] = [("Pay/Boss.md", b"# secret\n")];
        let mut team = on(&server, StandIn::Linux, &files).await;
        let old = number(&team.folder, "Pay/Boss.md");
        rename(&team.folder, "Pay/Boss.md", "Boss.md");
        save_new(&team.folder, "Boss.md", b"# secret, out\n");
        save_new(&team.folder, "Pay/Boss.md", b"# secret, inside\n");
        let inside = team.folder.path("Pay/Boss.md");
        team.folder.engine.reuse_inode(&inside, old);
        team.settle().await;
        no_secret_left(&team, "a reused number");
        assert_eq!(asked(&team.sync), ["Boss.md"]);
    }

    /// The drive was mounted again, and every file has another number.
    fn renumber(folder: &Folder) {
        for path in folder.files().into_keys() {
            let number = number(folder, &path);
            folder
                .engine
                .reuse_inode(&folder.path(&path), number + 1_000_000);
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn files_that_all_change_numbers_ask_nothing_and_hide_no_leak() {
        let server = Server::start().await;
        let files: [(&str, &[u8]); 3] = [
            ("Pay/Boss.md", b"# secret\n"),
            ("Pay/Open.md", b"# Open\n"),
            ("Notes/Scan.bin", &[7; 900]),
        ];
        let mut team = on(&server, StandIn::Linux, &files).await;
        renumber(&team.folder);
        assert_eq!(team.sync.capture().expect("a look"), 0);
        assert_eq!(asked(&team.sync), [""; 0]);
        // The numbers go back, and this time a restricted note left too.
        rename(&team.folder, "Pay/Boss.md", "Moved.md");
        team.folder.write("Moved.md", b"# secret, edited\n");
        for path in team.folder.files().into_keys() {
            let own = number(&team.folder, &path);
            team.folder
                .engine
                .reuse_inode(&team.folder.path(&path), own);
        }
        team.settle().await;
        no_secret_left(&team, "other numbers");
        assert_eq!(asked(&team.sync), ["Moved.md"]);
    }

    /// You delete a restricted note and write another one elsewhere.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_new_note_with_a_deleted_ones_number_asks_nothing() {
        let server = Server::start().await;
        let files: [(&str, &[u8]); 1] = [("Pay/Boss.md", b"# secret\n")];
        let mut team = on(&server, StandIn::Linux, &files).await;
        let old = number(&team.folder, "Pay/Boss.md");
        std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
        team.folder.write("Shopping.md", b"# Milk\n");
        let new = team.folder.path("Shopping.md");
        team.folder.engine.reuse_inode(&new, old);
        team.settle().await;
        assert_eq!(asked(&team.sync), [""; 0]);
        let milk = Some("# Milk\n".to_owned());
        assert_eq!(text(&team.outsider_folder, "Shopping.md"), milk);
        assert_eq!(text(&team.grantee_folder, "Pay/Boss.md"), None);
    }
}
