//! A workspace whose folder isn't there (docs/workspace-format/sync-v2.md
//! §15): someone moved it, its drive went away, or another folder took its
//! place. Nothing in it counts as deleted, on this device or another. Windows
//! moves no folder while a file in it is open, so these run elsewhere.

use std::path::{Path, PathBuf};
use std::time::Duration;

use app_core::sync::SyncError;
use app_core::sync::workspace::WorkspaceSync;

use crate::sync_moves::{Team, team};
use crate::sync_support::{Folder, Proxy, Server};

const FILES: [&str; 3] = ["Plan.md", "Garden.md", "Notes/Soup.md"];

/// A workspace three people share, with [`FILES`] on every device. The owner
/// follows changes as the app does.
async fn shared(server: &Server) -> Team {
    let mut team = within("the team", Box::pin(team(server))).await;
    for path in &FILES[1..] {
        team.folder.write(path, format!("# {path}\n").as_bytes());
    }
    team.sync.follow_changes();
    settle(&mut team).await;
    everyone_has(&team, &FILES);
    team
}

/// Every file is on the grantee's device and mapped on the owner's.
fn everyone_has(team: &Team, files: &[&str]) {
    for path in files {
        assert!(team.grantee_folder.path(path).exists(), "{path}");
        assert!(team.sync.rid_at(path).is_some(), "{path}");
    }
}

/// Where the owner's folder waits while it's away.
fn away(folder: &Folder) -> PathBuf {
    folder.app_data.path().join("Away")
}

pub fn take_away(folder: &Folder) {
    std::fs::rename(folder.dir.path(), away(folder)).unwrap();
}

pub fn bring_back(folder: &Folder) {
    std::fs::rename(away(folder), folder.dir.path()).unwrap();
}

/// What `wait` gives, unless it takes longer than anything here should.
async fn within<T>(what: &str, wait: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(60), wait)
        .await
        .unwrap_or_else(|_| panic!("{what} took over a minute"))
}

async fn round(team: &mut Team) -> Result<(), SyncError> {
    let round = Box::pin(team.sync.round(&mut team.owner.service, 0));
    within("the owner's round", round).await.map(drop)
}

async fn settle(team: &mut Team) {
    within("settling", Box::pin(team.settle())).await;
}

async fn others(team: &mut Team) {
    let round = Box::pin(team.grantee_sync.round(&mut team.grantee.service, 0));
    within("the grantee's round", round).await.expect("a round");
}

/// Nothing made the folder again.
pub fn nothing_at(place: &Path) {
    let (mut found, mut folders) = (Vec::new(), vec![place.to_owned()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            found.push(entry.path());
            folders.push(entry.path());
        }
    }
    assert!(!place.exists(), "it holds {found:?}");
}

fn refused(result: Result<(), SyncError>) {
    assert_eq!(
        result.expect_err("the folder is gone").to_string(),
        "Noura can't find this workspace's folder."
    );
}

fn open(team: &Team) -> Result<WorkspaceSync, SyncError> {
    WorkspaceSync::open(
        team.folder.engine.clone(),
        team.owner.credentials.clone(),
        team.owner.secrets(),
        &team.folder.registry,
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gone_at_start_and_back_deletes_nothing() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    team.sync.lose_saves();
    take_away(&team.folder);

    // The app opens no such folder. A sync that opens anyway sends nothing.
    assert!(
        local_core::WorkspaceEngine::open_with_app_data(
            team.folder.dir.path(),
            team.folder.app_data.path()
        )
        .is_err()
    );
    if let Ok(sync) = open(&team) {
        team.sync = sync;
        refused(round(&mut team).await);
    }
    others(&mut team).await;
    nothing_at(team.folder.dir.path());

    bring_back(&team.folder);
    team.sync = open(&team).expect("the journal opens");
    settle(&mut team).await;
    everyone_has(&team, &FILES);
    assert_eq!(team.sync.status().pending, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gone_while_the_app_runs_deletes_nothing_and_makes_no_new_folder() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    take_away(&team.folder);
    refused(round(&mut team).await);
    assert!(team.sync.capture().is_err());

    // What others write meanwhile waits, and nothing lands where the folder
    // was.
    team.grantee_folder.write("Plan.md", b"# Plan, edited\n");
    others(&mut team).await;
    refused(round(&mut team).await);
    nothing_at(team.folder.dir.path());
    everyone_has(&team, &FILES);

    // Back again, it goes on.
    bring_back(&team.folder);
    team.sync.set_walk_every(Duration::ZERO);
    settle(&mut team).await;
    assert_eq!(
        std::fs::read(team.folder.path("Plan.md")).unwrap(),
        b"# Plan, edited\n"
    );
    everyone_has(&team, &FILES);

    // And a file you delete afterwards is deleted.
    std::fs::remove_file(team.folder.path("Garden.md")).unwrap();
    settle(&mut team).await;
    assert!(!team.grantee_folder.path("Garden.md").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_folder_in_its_place_is_left_alone() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    take_away(&team.folder);

    // An ordinary folder, then another workspace.
    let place = team.folder.dir.path().to_owned();
    std::fs::create_dir(&place).unwrap();
    std::fs::write(place.join("Private.md"), "# Private\n").unwrap();
    refused(round(&mut team).await);
    let other = tempfile::tempdir().unwrap();
    let engine = local_core::WorkspaceEngine::create_with_app_data(&place, other.path()).unwrap();
    assert_ne!(engine.manifest().id, team.folder.engine.manifest().id);
    drop(engine);
    refused(round(&mut team).await);

    others(&mut team).await;
    everyone_has(&team, &FILES);
    assert!(!team.grantee_folder.path("Private.md").exists());
    assert!(!place.join("Plan.md").exists());
}

/// The folder goes while the owner's round waits for the answer to a
/// request whose path ends with `during`.
async fn gone_during(during: &str) {
    let (server, proxy) = Proxy::in_front().await;
    let mut team = shared(&server).await;
    let mut proxied = within("connecting", team.owner.connect_through(&proxy.base)).await;
    team.grantee_folder.write("Plan.md", b"# Plan, edited\n");
    team.grantee_folder.write("New/Bread.md", b"# Bread\n");
    others(&mut team).await;
    team.folder.write("Garden.md", b"# Garden, edited\n");
    // The system may tell of the edit only later.
    team.sync.set_walk_every(Duration::ZERO);

    let (arrived, release) = proxy.hold(during);
    let place = team.folder.dir.path().to_owned();
    let gone = away(&team.folder);
    let result = {
        let round = within("the round", Box::pin(team.sync.round(&mut proxied, 0)));
        let mut round = std::pin::pin!(round);
        tokio::select! {
            result = &mut round => panic!("no {during} in the round: {result:?}"),
            () = arrived.notified() => {}
        }
        std::fs::rename(&place, &gone).unwrap();
        release.notify_one();
        round.await.map(drop)
    };
    // A round may notice only at its next file.
    if let Err(error) = result {
        assert_eq!(
            error.to_string(),
            "Noura can't find this workspace's folder.",
            "{during}"
        );
    }
    nothing_at(&place);
    refused(round(&mut team).await);
    others(&mut team).await;
    everyone_has(&team, &FILES);

    bring_back(&team.folder);
    team.sync.set_walk_every(Duration::ZERO);
    settle(&mut team).await;
    everyone_has(&team, &FILES);
    for (path, text) in [
        ("Plan.md", "# Plan, edited\n"),
        ("Garden.md", "# Garden, edited\n"),
        ("New/Bread.md", "# Bread\n"),
    ] {
        for folder in [&team.folder, &team.grantee_folder] {
            let found = std::fs::read_to_string(folder.path(path)).unwrap();
            assert_eq!(found, text, "{path}, {during}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gone_during_a_push_deletes_nothing() {
    gone_during("/ops").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gone_during_a_pull_makes_no_new_folder() {
    gone_during("/pull").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn back_with_some_files_missing_waits_for_the_rest() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    take_away(&team.folder);
    refused(round(&mut team).await);

    // It comes back one file after the other, its settings first.
    let (from, to) = (away(&team.folder), team.folder.dir.path().to_owned());
    std::fs::create_dir(&to).unwrap();
    std::fs::rename(from.join(".noura"), to.join(".noura")).unwrap();
    settle(&mut team).await;
    everyone_has(&team, &FILES);
    std::fs::rename(from.join("Plan.md"), to.join("Plan.md")).unwrap();
    settle(&mut team).await;
    everyone_has(&team, &FILES);
    std::fs::rename(from.join("Notes"), to.join("Notes")).unwrap();
    settle(&mut team).await;
    everyone_has(&team, &FILES);

    // The one that never comes back counts as deleted once the rest is
    // settled.
    team.sync.set_walk_every(Duration::ZERO);
    settle(&mut team).await;
    assert!(!team.grantee_folder.path("Garden.md").exists());
    everyone_has(&team, &["Plan.md", "Notes/Soup.md"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_only_in_the_cloud_is_not_deleted() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    // How a cloud service leaves a file it hasn't downloaded.
    for path in ["Garden.md", "Notes/Soup.md"] {
        let file = team.folder.path(path);
        let name = file.file_name().unwrap().to_str().unwrap();
        std::fs::rename(&file, file.with_file_name(format!(".{name}.icloud"))).unwrap();
    }
    team.sync.set_walk_every(Duration::ZERO);
    settle(&mut team).await;
    everyone_has(&team, &FILES);
    assert_eq!(team.sync.status().pending, 0);

    // And a whole folder, with one stand-in for all of it.
    let notes = team.folder.path("Notes");
    std::fs::remove_dir_all(&notes).unwrap();
    team.folder.write(".Notes.icloud", b"");
    settle(&mut team).await;
    everyone_has(&team, &FILES);
    assert_eq!(team.sync.status().pending, 0);
}
