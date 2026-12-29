//! A workspace whose folder isn't there (docs/workspace-format/sync-v2.md
//! §15): someone moved it, its drive went away, or another folder took its
//! place. Nothing in it counts as deleted, on this device or another. Windows
//! moves no folder while a file in it is open, so these run elsewhere.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use app_core::sync::SyncError;
use app_core::sync::workspace::WorkspaceSync;

use crate::sync_following::heard;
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

/// Another workspace takes the folder's place while Noura runs and watches
/// it, then the folder comes back. Nobody loses a note or gets the other
/// workspace's.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_workspace_that_took_its_place_for_a_while_changes_nothing() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    team.sync.set_second_look(Duration::ZERO);
    team.sync.set_walk_every(Duration::from_millis(100));
    take_away(&team.folder);
    let place = team.folder.dir.path().to_owned();
    std::fs::create_dir(&place).unwrap();
    std::fs::write(place.join("Private.md"), "# Private\n").unwrap();
    let other = tempfile::tempdir().unwrap();
    drop(local_core::WorkspaceEngine::create_with_app_data(&place, other.path()).unwrap());
    let changed = [&[".noura/workspace.yaml", "Private.md"][..], &FILES[..]].concat();
    heard(&team.folder, &changed);
    for _ in 0..3 {
        refused(round(&mut team).await);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    std::fs::rename(&place, other.path().join("Private")).unwrap();
    bring_back(&team.folder);
    heard(&team.folder, &changed);
    for _ in 0..3 {
        round(&mut team).await.expect("a round");
        others(&mut team).await;
        assert!(!team.grantee_folder.path("Private.md").exists());
        everyone_has(&team, &FILES);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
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

/// The folder goes away and comes back with its settings and one file.
fn swap_for_a_part(folder: &Folder) {
    take_away(folder);
    let (from, to) = (away(folder), folder.dir.path());
    std::fs::create_dir(to).unwrap();
    for back in [".noura", "Plan.md"] {
        std::fs::rename(from.join(back), to.join(back)).unwrap();
    }
}

/// The folder goes away and comes back one file after the other, all while
/// a round waits for the server, so nothing ever finds it gone. The few
/// files it lacks wait for a second look.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn back_in_parts_during_one_wait_deletes_nothing() {
    let (server, proxy) = Proxy::in_front().await;
    let mut team = shared(&server).await;
    let mut proxied = within("connecting", team.grantee.connect_through(&proxy.base)).await;
    team.grantee_sync.follow_changes();
    settle(&mut team).await;
    let (arrived, release) = proxy.hold("/pull");
    let from = away(&team.grantee_folder);
    let to = team.grantee_folder.dir.path().to_owned();
    {
        let round = Box::pin(team.grantee_sync.round(&mut proxied, 0));
        let mut round = std::pin::pin!(within("the round", round));
        tokio::select! {
            result = &mut round => panic!("no pull in the round: {result:?}"),
            () = arrived.notified() => {}
        }
        swap_for_a_part(&team.grantee_folder);
        heard(&team.grantee_folder, &["Garden.md", "Notes"]);
        release.notify_one();
        round.await.expect("a round");
    }
    settle(&mut team).await;
    let files = team.folder.files();
    for path in FILES {
        assert!(files.contains_key(path), "{path} is gone for the others");
    }
    for back in ["Garden.md", "Notes"] {
        std::fs::rename(from.join(back), to.join(back)).unwrap();
    }
    settle(&mut team).await;
    everyone_has(&team, &FILES);
    assert_eq!(team.grantee_sync.status().pending, 0);
}

/// The same before a sync that just opened looked at the files.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn back_in_parts_before_the_first_look_deletes_nothing() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    team.sync.lose_saves();
    team.sync = open(&team).expect("the journal opens");
    team.sync.follow_changes();
    swap_for_a_part(&team.folder);
    settle(&mut team).await;
    everyone_has(&team, &FILES);
    let (from, to) = (away(&team.folder), team.folder.dir.path().to_owned());
    for back in ["Garden.md", "Notes"] {
        std::fs::rename(from.join(back), to.join(back)).unwrap();
    }
    settle(&mut team).await;
    everyone_has(&team, &FILES);
    assert_eq!(team.sync.status().pending, 0);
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

/// `count` more notes in the folder `Garden`, on every device.
async fn more_notes(team: &mut Team, count: usize) -> Vec<String> {
    let notes: Vec<String> = (0..count).map(|n| format!("Garden/N{n}.md")).collect();
    for path in &notes {
        team.folder.write(path, format!("# {path}\n").as_bytes());
    }
    heard(&team.folder, &["Garden"]);
    settle(team).await;
    assert_eq!(kept(team, &notes), count);
    notes
}

/// How many of `notes` the grantee has.
fn kept(team: &Team, notes: &[String]) -> usize {
    let there = |path: &&String| team.grantee_folder.path(path).exists();
    notes.iter().filter(there).count()
}

/// A move to another disk copies the folder, then takes the original away
/// file by file.
async fn moved_to_another_disk(settings_first: bool) {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    let notes = more_notes(&mut team, 60).await;
    team.sync.set_walk_every(Duration::from_secs(1));
    let root = team.folder.dir.path().to_owned();
    let remover = std::thread::spawn(move || {
        if settings_first {
            std::fs::remove_dir_all(root.join(".noura")).unwrap();
        }
        for n in 0..60 {
            std::fs::remove_file(root.join(format!("Garden/N{n}.md"))).unwrap();
            std::thread::sleep(Duration::from_millis(30));
        }
        std::fs::remove_dir_all(&root).unwrap();
    });
    while !remover.is_finished() {
        let _ = round(&mut team).await;
    }
    remover.join().unwrap();
    refused(round(&mut team).await);
    others(&mut team).await;
    assert_eq!(kept(&team, &notes), 60);
    everyone_has(&team, &FILES);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_move_to_another_disk_that_takes_the_notes_first_deletes_nothing() {
    moved_to_another_disk(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_move_to_another_disk_that_takes_the_settings_first_deletes_nothing() {
    moved_to_another_disk(true).await;
}

/// The number of files stands still while a large one arrives.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_large_file_on_its_way_back_keeps_the_rest_waiting() {
    use std::io::Write;
    let server = Server::start().await;
    let mut team = shared(&server).await;
    take_away(&team.folder);
    refused(round(&mut team).await);
    let (from, to) = (away(&team.folder), team.folder.dir.path().to_owned());
    std::fs::create_dir(&to).unwrap();
    for back in [".noura", "Plan.md"] {
        std::fs::rename(from.join(back), to.join(back)).unwrap();
    }
    team.sync.set_walk_every(Duration::from_millis(1500));
    let mut film = std::fs::File::create(to.join("Film.mov")).unwrap();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        film.write_all(&[7; 100_000]).unwrap();
        film.sync_all().unwrap();
        round(&mut team).await.expect("a round");
        others(&mut team).await;
        everyone_has(&team, &FILES);
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// A copy can give a file its whole size before its content, as Windows
/// does. The rest still waits until it's there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_large_file_with_its_whole_size_at_once_keeps_the_rest_waiting() {
    use std::io::Write;
    let server = Server::start().await;
    let mut team = shared(&server).await;
    team.folder.write("Film.mov", &[7; 1_000_000]);
    heard(&team.folder, &["Film.mov"]);
    settle(&mut team).await;
    take_away(&team.folder);
    refused(round(&mut team).await);
    let (from, to) = (away(&team.folder), team.folder.dir.path().to_owned());
    std::fs::create_dir(&to).unwrap();
    for back in [".noura", "Plan.md"] {
        std::fs::rename(from.join(back), to.join(back)).unwrap();
    }
    let mut film = std::fs::File::create(to.join("Film.mov")).unwrap();
    film.set_len(1_000_000).unwrap();
    let wait = Duration::from_secs(2);
    team.sync.set_walk_every(wait);
    let started = Instant::now();
    while started.elapsed() < 4 * wait {
        film.write_all(&[7; 1000]).unwrap();
        film.sync_all().unwrap();
        round(&mut team).await.expect("a round");
        others(&mut team).await;
        everyone_has(&team, &FILES);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// A few notes leave for a slow disk, and `.noura` with its many files
/// takes longer than the second look.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_small_workspace_whose_settings_leave_last_deletes_nothing() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    team.sync.set_second_look(Duration::ZERO);
    for path in FILES {
        std::fs::remove_file(team.folder.path(path)).unwrap();
        heard(&team.folder, &[path]);
    }
    for _ in 0..3 {
        round(&mut team).await.expect("a round");
    }
    std::fs::remove_dir_all(team.folder.dir.path()).unwrap();
    refused(round(&mut team).await);
    others(&mut team).await;
    everyone_has(&team, &FILES);
}

/// In a workspace that small, a note you delete in Noura still goes at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_of_two_notes_deleted_in_noura_goes_at_once() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    team.folder.engine.trash_path("Notes/Soup.md").unwrap();
    settle(&mut team).await;
    team.sync.set_second_look(Duration::from_secs(3600));
    team.sync.set_walk_every(Duration::from_secs(3600));
    team.folder.engine.trash_path("Garden.md").unwrap();
    settle(&mut team).await;
    assert!(!team.grantee_folder.path("Garden.md").exists());
    everyone_has(&team, &["Plan.md"]);
}

/// The folder was copied back only in part while Noura was closed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_half_there_at_start_deletes_nothing() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    team.sync.lose_saves();
    swap_for_a_part(&team.folder);
    team.folder.reopen();
    team.sync = open(&team).expect("the journal opens");
    team.sync.follow_changes();
    settle(&mut team).await;
    everyone_has(&team, &FILES);
}

/// Many notes you really delete reach the others once nothing left for a
/// while, also while you type in another note, and in a new one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn many_deleted_notes_arrive_while_you_type_on() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    let notes = more_notes(&mut team, 8).await;
    team.sync.set_walk_every(Duration::from_secs(2));
    std::fs::remove_dir_all(team.folder.path("Garden")).unwrap();
    heard(&team.folder, &["Garden"]);
    let started = Instant::now();
    round(&mut team).await.expect("a round");
    others(&mut team).await;
    assert_eq!(kept(&team, &notes), 8, "they may still come back");
    let (mut typed, mut n) = (String::from("# New\n"), 0);
    while kept(&team, &notes) > 0 {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "typing holds them"
        );
        n += 1;
        typed.push_str("more words\n");
        team.folder.write("New.md", typed.as_bytes());
        team.folder.write("Plan.md", typed.as_bytes());
        team.folder.write(&format!("Log {n}.md"), b"# Log\n");
        heard(&team.folder, &["New.md", "Plan.md", &format!("Log {n}.md")]);
        round(&mut team).await.expect("a round");
        others(&mut team).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(started.elapsed() >= Duration::from_secs(2));
    everyone_has(&team, &FILES);
}

/// What you delete in Noura is sure, so it doesn't wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notes_deleted_in_noura_go_at_once() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    let notes = more_notes(&mut team, 8).await;
    team.sync.set_second_look(Duration::from_secs(3600));
    team.sync.set_walk_every(Duration::from_secs(3600));
    team.folder.engine.trash_path("Garden").unwrap();
    team.folder.engine.trash_path("Garden.md").unwrap();
    settle(&mut team).await;
    assert_eq!(kept(&team, &notes), 0);
    assert!(!team.grantee_folder.path("Garden.md").exists());
}

/// Quitting during the wait loses no delete: the next start finds it again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_delete_that_waits_goes_out_after_a_restart() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    let notes = more_notes(&mut team, 8).await;
    std::fs::remove_dir_all(team.folder.path("Garden")).unwrap();
    heard(&team.folder, &["Garden"]);
    settle(&mut team).await;
    assert_eq!(kept(&team, &notes), 8);

    team.sync.lose_saves();
    team.sync = open(&team).expect("the journal opens");
    team.sync.follow_changes();
    settle(&mut team).await;
    assert_eq!(kept(&team, &notes), 8);
    team.sync.set_walk_every(Duration::from_millis(100));
    tokio::time::sleep(Duration::from_millis(200)).await;
    settle(&mut team).await;
    assert_eq!(kept(&team, &notes), 0);
    everyone_has(&team, &FILES);
}

/// A folder of many notes you rename in another app moves at once, and each
/// note stays the same one for the others.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_renamed_folder_of_many_notes_moves_at_once() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    let notes = more_notes(&mut team, 8).await;
    let before: Vec<_> = notes.iter().map(|path| team.sync.rid_at(path)).collect();
    std::fs::rename(team.folder.path("Garden"), team.folder.path("Yard")).unwrap();
    heard(&team.folder, &["Garden", "Yard"]);
    settle(&mut team).await;
    assert_eq!(kept(&team, &notes), 0);
    let moved: Vec<String> = notes.iter().map(|p| p.replace("Garden", "Yard")).collect();
    assert_eq!(kept(&team, &moved), 8);
    let after: Vec<_> = moved.iter().map(|path| team.sync.rid_at(path)).collect();
    assert_eq!(after, before);
}

/// The synced folder went to another place, and a new workspace took its
/// old one while Noura was closed.
async fn new_workspace_in_its_place(team: &mut Team) {
    team.sync.lose_saves();
    take_away(&team.folder);
    let place = team.folder.dir.path().to_owned();
    std::fs::create_dir(&place).unwrap();
    std::fs::write(place.join("Private.md"), "# Private\n").unwrap();
    let data = team.folder.app_data.path();
    let engine = local_core::WorkspaceEngine::create_with_app_data(&place, data).unwrap();
    team.folder.engine = std::sync::Arc::new(engine);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_workspace_in_the_old_place_shares_nothing() {
    let server = Server::start().await;
    let mut team = shared(&server).await;
    new_workspace_in_its_place(&mut team).await;

    // Neither a start, nor turning sync on, nor a rebuild takes it for the
    // one that synced there.
    let no_sync = "this folder doesn't sync";
    let opened = open(&team).map(|_| ());
    assert_eq!(opened.expect_err("another one").to_string(), no_sync);
    let on = WorkspaceSync::turn_on_again(
        team.folder.engine.clone(),
        team.owner.credentials.clone(),
        team.owner.secrets(),
        &mut team.folder.registry,
    );
    assert_eq!(
        on.map(|_| ()).expect_err("another one").to_string(),
        no_sync
    );
    let engine = team.folder.engine.clone();
    let built =
        WorkspaceSync::rebuild(&mut team.owner.service, engine, &mut team.folder.registry).await;
    assert_eq!(
        built.map(|_| ()).expect_err("another one").to_string(),
        no_sync
    );
    others(&mut team).await;
    assert!(!team.grantee_folder.path("Private.md").exists());

    // The first one syncs again once it's back in its place.
    std::fs::remove_dir_all(team.folder.dir.path()).unwrap();
    bring_back(&team.folder);
    team.folder.reopen();
    team.sync = open(&team).expect("the journal opens");
    settle(&mut team).await;
    everyone_has(&team, &FILES);
}

/// An entry that Noura 0.8.1 wrote doesn't say which workspace it means, so
/// a folder without a journal waits until you connect it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_workspace_waits_for_you_where_an_older_noura_synced() {
    use app_core::sync::registry::{REGISTRY_FILE, Registry};
    let server = Server::start().await;
    let mut team = shared(&server).await;
    let file = team.folder.app_data.path().join(REGISTRY_FILE);
    let mut entries: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let entry = entries["folders"][0].as_object_mut().unwrap();
    assert!(entry.remove("local").is_some());
    std::fs::write(&file, serde_json::to_vec(&entries).unwrap()).unwrap();
    team.folder.registry = Registry::open(team.folder.app_data.path()).unwrap();

    // While its journal is there, it goes on by itself.
    team.sync.lose_saves();
    team.sync = open(&team).expect("the journal opens");
    new_workspace_in_its_place(&mut team).await;
    let error = open(&team).map(|_| ()).expect_err("it may be another one");
    assert_eq!(error.code(), Some("sync_folder_not_connected"));
}
