//! Work done offline while someone else restricts its folder, end to end
//! (sync-v2.md §9, §15): a device back online fetches first and looks again
//! at who reads what waits to be sent, so nothing written in the folder
//! reaches people outside it.

use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(windows))]
use app_core::sync::SyncError;
use app_core::sync::workspace::WorkspaceSync;
use app_core::sync::workspace::rebuild::HeldChoice;
use collab_sandbox::SandboxDocument;
use editor_core::text_mode::{CollabDocument, Utf16Splice};
use futures::FutureExt;
use sync_protocol::codec::{Decode, Encode, Text};
use sync_protocol::messages::{ErrorBody, KeyRecord, KeysResponse, PushRequest, RecordRef};
use sync_protocol::records::{Access, Level};
use sync_protocol::types::Id;

#[cfg(not(windows))]
use crate::sync_folder_gone::{bring_back, nothing_at, take_away};
use crate::sync_moves::{Team, rename, team};
use crate::sync_support::{Folder, Proxy, Server};

/// What the offline words hold, wherever they end up.
const WORDS: &str = "written offline";
const ID: &str = "---\nid: note_01hzy3v7q2w4k8m6n0p5r9s1t3\ntype: note\n---\n";

/// How far the restriction got when the device comes back.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Reached {
    /// The folder's marker is on the server, and its files haven't moved.
    Marker,
    /// Its files moved too.
    Moves,
    /// The owner restricted it to themselves and then let the others in,
    /// as the Members screen does.
    LetIn,
}

const REACHED: [Reached; 3] = [Reached::Marker, Reached::Moves, Reached::LetIn];

fn holds_words(folder: &Folder) -> Vec<String> {
    fn walk(root: &Path, at: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(at).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                walk(root, &path, found);
            } else if let Ok(bytes) = std::fs::read(&path)
                && bytes
                    .windows(WORDS.len())
                    .any(|window| window == WORDS.as_bytes())
            {
                let path = path.strip_prefix(root).expect("inside");
                found.push(path.to_string_lossy().into_owned());
            }
        }
    }
    let mut found = Vec::new();
    let root = folder.path("");
    walk(&root, &root, &mut found);
    found
}

fn read(folder: &Folder, path: &str) -> Option<String> {
    let bytes = folder.files().remove(path)?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The files that went out for the whole workspace through `proxy`.
fn sent_to_everyone(proxy: &Proxy, workspace: Id) -> usize {
    let requests = proxy.requests();
    let pushes = requests
        .iter()
        .filter(|r| r.method == "POST" && r.path.ends_with("/ops"));
    pushes
        .flat_map(|r| PushRequest::from_bytes(&r.body).expect("a push").records.0)
        .filter(|record| match record {
            RecordRef::Operation(op) => op.body.domain == workspace && !op.body.delete,
            _ => false,
        })
        .count()
}

/// Restricts `Pay` to the owner and the grantee, and lets the owner's
/// device finish as much of it as `reached` says.
async fn restrict(team: &mut Team, level: Level, reached: Reached) -> Id {
    let account = team.grantee.credentials.account;
    let grantee = Access { account, level };
    let at_once = if reached == Reached::LetIn {
        Vec::new()
    } else {
        vec![grantee.clone()]
    };
    let domain = team
        .sync
        .restrict_folder(&mut team.owner.service, "Pay", &at_once)
        .await
        .expect("restricted");
    if reached != Reached::Marker {
        owner_rounds(team, 2).await;
    }
    if reached == Reached::LetIn {
        let account = team.owner.credentials.account;
        let level = Level::Manage;
        let access = [Access { account, level }, grantee];
        team.sync
            .set_access(&mut team.owner.service, domain, &access)
            .await
            .expect("let in");
        owner_rounds(team, 2).await;
    }
    domain
}

async fn owner_rounds(team: &mut Team, times: usize) {
    for _ in 0..times {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
}

/// Quits the grantee's app and starts it again, still offline.
fn quit_grantee(team: &mut Team) {
    // The old one lets go of the folder.
    team.grantee_sync.lose_saves();
    team.grantee_sync = WorkspaceSync::open(
        team.grantee_folder.engine.clone(),
        team.grantee.credentials.clone(),
        team.grantee.secrets(),
        &team.grantee_folder.registry,
    )
    .expect("the journal opens");
}

fn type_at(document: &mut SandboxDocument, text: &str) {
    document.edit(
        vec![Utf16Splice {
            start: 0,
            removed: 0,
            inserted: text.to_owned(),
        }],
        true,
    );
}

/// Runs the grantee's first round after `offline` through a proxy, checks
/// that it sent nothing for everyone, and lets the team catch up.
async fn come_back(team: &mut Team, proxy: &Proxy, case: &str) {
    let mut service = team.grantee.connect_through(&proxy.base).await;
    proxy.forget_recorded();
    let workspace = team.grantee_sync.domain();
    for _ in 0..3 {
        team.grantee_sync
            .round(&mut service, 0)
            .await
            .unwrap_or_else(|error| panic!("{case}: {error:?}"));
    }
    assert_eq!(sent_to_everyone(proxy, workspace), 0, "{case}: a leak");
    team.settle().await;
    team.settle().await;
    let outside = holds_words(&team.outsider_folder);
    assert!(outside.is_empty(), "{case}: the outsider holds {outside:?}");
}

/// Checks that the words are at `path` for both readers of the folder, with
/// nothing left to send or answer.
fn arrived(team: &Team, path: &str, case: &str) {
    for (who, folder) in [("owner", &team.folder), ("grantee", &team.grantee_folder)] {
        let text = read(folder, path);
        let there = text.as_ref().is_some_and(|text| text.contains(WORDS));
        assert!(
            there,
            "{case}: the {who} has {text:?} there, the words are in {:?}, {:?}",
            holds_words(folder),
            team.grantee_sync.status()
        );
        let notes = folder.files().into_keys();
        let notes = notes.filter(|name| name.ends_with(path)).count();
        assert_eq!(notes, 1, "{case}: one file for the {who}");
    }
    for sync in [&team.sync, &team.grantee_sync] {
        let status = sync.status();
        assert_eq!(
            (status.pending, status.conflicts, status.held),
            (0, 0, 0),
            "{case}"
        );
    }
}

/// What a grantee may do in the folder before it becomes restricted.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Work {
    /// Edits a note everyone had.
    Edit,
    /// The same for a note with a frontmatter ID.
    EditWithId,
    /// Edits a note in a folder inside it.
    EditDeep,
    /// Writes a note of their own.
    New,
    /// The same in a folder that's new too.
    NewDeep,
    /// Adds an attachment that goes up as a blob.
    Attachment,
    /// Replaces an attachment everyone had.
    NewAttachment,
    /// Edits a note outside and moves it in.
    MoveIn,
    /// Renames a note inside the folder and edits it.
    Rename,
}

const WORKS: [Work; 9] = [
    Work::Edit,
    Work::EditWithId,
    Work::EditDeep,
    Work::New,
    Work::NewDeep,
    Work::Attachment,
    Work::NewAttachment,
    Work::MoveIn,
    Work::Rename,
];

/// The files everyone holds at first.
async fn shared_files(team: &mut Team) {
    team.folder.write("Pay/One.md", b"one\n");
    team.folder
        .write("Pay/Known.md", format!("{ID}known\n").as_bytes());
    team.folder.write("Pay/2026/Deep.md", b"deep\n");
    team.folder.write("Pay/Scan.png", &scan("everyone's"));
    team.settle().await;
    let held = team.grantee_folder.files();
    assert!(held.contains_key("Pay/2026/Deep.md"), "{:?}", held.keys());
}

/// An attachment large enough to go up as a blob, which names `words`.
fn scan(words: &str) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend(words.as_bytes());
    bytes.extend((0..400_000_u32).map(|i| (i.wrapping_mul(31) % 251) as u8));
    bytes
}

/// Does `work` in the grantee's folder and signs it, offline. Returns where
/// the words are.
fn work_offline(team: &mut Team, work: Work) -> &'static str {
    let folder = &team.grantee_folder;
    let edited = |first: &str| format!("{first}\n{WORDS}\n").into_bytes();
    let path = match work {
        Work::Edit => {
            folder.write("Pay/One.md", &edited("one"));
            "Pay/One.md"
        }
        Work::EditWithId => {
            folder.write("Pay/Known.md", &edited(&format!("{ID}known")));
            "Pay/Known.md"
        }
        Work::EditDeep => {
            folder.write("Pay/2026/Deep.md", &edited("deep"));
            "Pay/2026/Deep.md"
        }
        Work::New => {
            folder.write("Pay/New.md", &edited("new"));
            "Pay/New.md"
        }
        Work::NewDeep => {
            folder.write("Pay/2027/New.md", &edited("new"));
            "Pay/2027/New.md"
        }
        Work::Attachment | Work::NewAttachment => {
            let name = match work {
                Work::Attachment => "Pay/New.png",
                _ => "Pay/Scan.png",
            };
            folder.write(name, &scan(WORDS));
            name
        }
        Work::MoveIn => {
            folder.write("Plan.md", &edited("# Plan"));
            team.grantee_sync.capture().expect("signed");
            rename(&team.grantee_folder, "Plan.md", "Pay/Plan.md");
            "Pay/Plan.md"
        }
        Work::Rename => {
            rename(folder, "Pay/One.md", "Pay/First.md");
            team.grantee_sync.capture().expect("signed");
            folder.write("Pay/First.md", &edited("one"));
            "Pay/First.md"
        }
    };
    team.grantee_sync.capture().expect("signed");
    assert!(team.grantee_sync.status().pending > 0, "{work:?} waits");
    path
}

fn holds(folder: &Folder, path: &str) -> bool {
    let files = folder.files();
    let held = files.get(path);
    held.is_some_and(|bytes| {
        bytes
            .windows(WORDS.len())
            .any(|window| window == WORDS.as_bytes())
    })
}

/// A member works in a folder offline, and someone restricts it meanwhile.
/// The member may still read it, so the work goes to its readers alone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn work_done_offline_stays_in_a_folder_restricted_meanwhile() {
    every_work(Reached::Moves, false).await;
}

/// The same before the folder's files moved into it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn work_done_offline_stays_in_a_folder_whose_files_havent_moved() {
    every_work(Reached::Marker, false).await;
}

/// The same when the member got access after the others lost theirs.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn work_done_offline_stays_in_a_folder_that_lets_you_in_later() {
    every_work(Reached::LetIn, false).await;
}

/// The same when the app quit before it came back online.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn work_done_before_quitting_stays_in_a_folder_restricted_meanwhile() {
    every_work(Reached::Moves, true).await;
}

/// The same when it quit and the folder's files haven't moved.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn work_done_before_quitting_stays_in_a_folder_whose_files_havent_moved() {
    every_work(Reached::Marker, true).await;
}

async fn every_work(reached: Reached, quits: bool) {
    let mut wrong = Vec::new();
    for work in WORKS {
        let done = AssertUnwindSafe(Box::pin(offline(work, reached, quits)));
        if let Err(why) = done.catch_unwind().await {
            let why = why.downcast_ref::<String>().cloned();
            wrong.push(format!("{work:?}: {}", why.unwrap_or_default()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

async fn offline(work: Work, reached: Reached, quits: bool) {
    let case = format!("{work:?}");
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    shared_files(&mut team).await;
    let path = work_offline(&mut team, work);
    if quits {
        quit_grantee(&mut team);
    }
    restrict(&mut team, Level::Write, reached).await;
    come_back(&mut team, &proxy, &case).await;
    if path.ends_with(".png") {
        for folder in [&team.folder, &team.grantee_folder] {
            assert!(holds(folder, path), "{:?}", folder.files().keys());
        }
        return;
    }
    arrived(&team, path, &case);
}

/// The same for words typed in an open note, which travel as text.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_offline_stay_in_a_folder_restricted_meanwhile() {
    for reached in REACHED {
        for quits in [false, true] {
            for known in [false, true] {
                Box::pin(typed_offline(reached, quits, known)).await;
            }
        }
    }
}

async fn typed_offline(reached: Reached, quits: bool, known: bool) {
    let case = format!("typed, {reached:?}, quits {quits}, known {known}");
    let path = if known { "Pay/Known.md" } else { "Pay/One.md" };
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    shared_files(&mut team).await;
    let (_, document) = team.grantee_sync.open_text(path).expect("opens");
    let mut document = document.expect("the document");
    type_at(&mut document, "first ");
    team.settle().await;
    type_at(&mut document, &format!("{WORDS} "));
    team.grantee_sync.capture().expect("signed");
    assert!(team.grantee_sync.status().pending > 0, "{case}: it waits");
    let open = if quits {
        drop(document);
        quit_grantee(&mut team);
        None
    } else {
        Some(document)
    };
    restrict(&mut team, Level::Write, reached).await;
    come_back(&mut team, &proxy, &case).await;
    arrived(&team, path, &case);
    drop(open);
}

/// Typing goes out twice a second without a round. A folder restricted
/// since the last fetch takes the words all the same.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tick_after_a_restriction_sends_nothing_to_everyone() {
    for reached in REACHED {
        let case = format!("a tick, {reached:?}");
        let (server, proxy) = Proxy::in_front().await;
        let mut team = Box::pin(team(&server)).await;
        shared_files(&mut team).await;
        let mut service = team.grantee.connect_through(&proxy.base).await;
        let (_, document) = team.grantee_sync.open_text("Pay/One.md").expect("opens");
        let mut document = document.expect("the document");
        type_at(&mut document, "first ");
        team.settle().await;
        restrict(&mut team, Level::Write, reached).await;
        type_at(&mut document, &format!("{WORDS} "));
        tokio::time::sleep(std::time::Duration::from_millis(2_100)).await;
        proxy.forget_recorded();
        let workspace = team.grantee_sync.domain();
        team.grantee_sync
            .text_step(&mut service)
            .await
            .expect("a tick");
        assert_eq!(sent_to_everyone(&proxy, workspace), 0, "{case}: a leak");
        come_back(&mut team, &proxy, &case).await;
        arrived(&team, "Pay/One.md", &case);
    }
}

/// Checks that the words stay on the grantee's computer and that Noura asks
/// about them.
fn asks(team: &Team, case: &str) {
    let kept = holds_words(&team.grantee_folder);
    assert!(!kept.is_empty(), "{case}: the words are gone");
    let status = team.grantee_sync.status();
    let reviews = team.grantee_sync.moves_for_review().len();
    assert!(
        status.held + status.conflicts + reviews > 0,
        "{case}: it asks, {status:?}"
    );
}

/// Someone takes a file out of the folder offline, and the folder is
/// restricted meanwhile: it asks before more people read it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_taken_out_offline_waits_for_an_answer() {
    for (from, to) in [
        ("Pay/One.md", "One.md"),
        ("Pay/Known.md", "Known.md"),
        ("Pay/New.md", "New.md"),
    ] {
        for reached in REACHED {
            let case = format!("{from} out, {reached:?}");
            let (server, proxy) = Proxy::in_front().await;
            let mut team = Box::pin(team(&server)).await;
            shared_files(&mut team).await;
            let head = if from == "Pay/Known.md" { ID } else { "" };
            team.grantee_folder
                .write(from, format!("{head}{WORDS}\n").as_bytes());
            team.grantee_sync.capture().expect("signed");
            rename(&team.grantee_folder, from, to);
            team.grantee_sync.capture().expect("signed");
            restrict(&mut team, Level::Write, reached).await;
            come_back(&mut team, &proxy, &case).await;
            assert!(!team.outsider_folder.files().contains_key(to), "{case}");
            asks(&team, &case);
        }
    }
}

/// The person who worked offline can't read the folder any more. Their
/// words stay on their computer and wait for an answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn work_of_someone_who_lost_the_folder_waits_for_an_answer() {
    for typed in [false, true] {
        let case = format!("lost the folder, typed {typed}");
        let (server, proxy) = Proxy::in_front().await;
        let mut team = Box::pin(team(&server)).await;
        shared_files(&mut team).await;
        if typed {
            let (_, document) = team.grantee_sync.open_text("Pay/One.md").expect("opens");
            let mut document = document.expect("the document");
            type_at(&mut document, "first ");
            team.settle().await;
            type_at(&mut document, &format!("{WORDS} "));
        } else {
            team.grantee_folder
                .write("Pay/One.md", format!("one\n{WORDS}\n").as_bytes());
        }
        team.grantee_sync.capture().expect("signed");
        // Nobody but the owner may read it.
        team.sync
            .restrict_folder(&mut team.owner.service, "Pay", &[])
            .await
            .expect("restricted");
        owner_rounds(&mut team, 2).await;
        come_back(&mut team, &proxy, &case).await;
        asks(&team, &case);
    }
}

/// Someone who may only read the folder keeps their words on their
/// computer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn work_of_someone_who_may_only_read_the_folder_stays_with_them() {
    for reached in REACHED {
        let case = format!("a reader, {reached:?}");
        let (server, proxy) = Proxy::in_front().await;
        let mut team = Box::pin(team(&server)).await;
        shared_files(&mut team).await;
        let words = format!("one\n{WORDS}\n");
        team.grantee_folder.write("Pay/One.md", words.as_bytes());
        team.grantee_folder.write("Pay/New.md", words.as_bytes());
        team.grantee_sync.capture().expect("signed");
        restrict(&mut team, Level::Read, reached).await;
        come_back(&mut team, &proxy, &case).await;
        for path in ["Pay/One.md", "Pay/New.md"] {
            assert_eq!(read(&team.grantee_folder, path), Some(words.clone()));
        }
    }
}

/// A folder that is restricted already takes in a file someone edits
/// offline, and a member of the folder loses it with work on its way.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_that_moved_in_takes_an_offline_edit_along() {
    let case = "moved in by the owner";
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    shared_files(&mut team).await;
    let domain = restrict(&mut team, Level::Write, Reached::Moves).await;
    team.settle().await;
    team.grantee_folder
        .write("Plan.md", format!("# Plan\n{WORDS}\n").as_bytes());
    team.grantee_sync.capture().expect("signed");
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    owner_rounds(&mut team, 2).await;
    come_back(&mut team, &proxy, case).await;
    arrived(&team, "Pay/Plan.md", case);

    // The grantee loses the folder with an edit on its way there.
    let case = "taken off the folder";
    let words = format!("# Plan\nmore {WORDS}\n");
    team.grantee_folder.write("Pay/Plan.md", words.as_bytes());
    team.grantee_sync.capture().expect("signed");
    let account = team.owner.credentials.account;
    let level = Level::Manage;
    team.sync
        .set_access(
            &mut team.owner.service,
            domain,
            &[Access { account, level }],
        )
        .await
        .expect("taken off");
    owner_rounds(&mut team, 2).await;
    come_back(&mut team, &proxy, case).await;
    assert_eq!(read(&team.grantee_folder, "Pay/Plan.md"), Some(words));
}

/// The connection drops after the fetch, and the folder is restricted
/// before the device tries again: it fetches again first.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_push_that_failed_after_the_fetch_starts_with_a_fetch() {
    for arrived_there in [false, true] {
        let case = format!("dropped after the fetch, taken {arrived_there}");
        let (server, proxy) = Proxy::in_front().await;
        let mut team = Box::pin(team(&server)).await;
        shared_files(&mut team).await;
        let mut service = team.grantee.connect_through(&proxy.base).await;
        let written = if arrived_there { "sent in time" } else { WORDS };
        team.grantee_folder
            .write("Pay/One.md", format!("one\n{written}\n").as_bytes());
        if arrived_there {
            // The server took it before the restriction, unanswered.
            proxy.lose(Box::new(|_, path| path.ends_with("/ops")));
        } else {
            proxy.forge(Box::new(|_, path| {
                path.ends_with("/ops").then(|| (502, Vec::new()))
            }));
        }
        team.grantee_sync
            .round(&mut service, 0)
            .await
            .expect_err("no answer");
        proxy.honest();
        owner_rounds(&mut team, 1).await;
        team.grantee_folder.write(
            "Pay/One.md",
            format!("one\n{written}\n{WORDS}\n").as_bytes(),
        );
        restrict(&mut team, Level::Write, Reached::Moves).await;
        come_back(&mut team, &proxy, &case).await;
        arrived(&team, "Pay/One.md", &case);
    }
}

/// On a slow drive the checks between a fetch and a push take longer than
/// the fetch stands. Something goes out after each fetch all the same, but
/// not once the workspace's folder went away meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[cfg(not(windows))]
async fn slow_checks_before_a_push_stop_nothing() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    shared_files(&mut team).await;
    restrict(&mut team, Level::Write, Reached::Moves).await;
    team.settle().await;
    team.sync
        .slow_checks(std::time::Duration::from_millis(2100));
    team.folder.write("Later.md", b"later\n");
    team.folder.write("Pay/Later.md", b"later, inside\n");
    let folder = team.folder.dir.path().to_owned();
    let away = team.folder.app_data.path().join("Away");
    let leaves = std::thread::spawn({
        let (folder, away) = (folder.clone(), away.clone());
        move || {
            std::thread::sleep(std::time::Duration::from_millis(1200));
            std::fs::rename(folder, away).unwrap();
        }
    });
    let round = team.sync.round(&mut team.owner.service, 0).await;
    round.expect_err("the folder went away");
    leaves.join().unwrap();
    let round = team.grantee_sync.round(&mut team.grantee.service, 0).await;
    round.expect("a round");
    assert!(!team.grantee_folder.path("Later.md").exists());

    std::fs::rename(&away, &folder).unwrap();
    team.sync.capture().expect("a capture");
    owner_rounds(&mut team, 1).await;
    let round = team.grantee_sync.round(&mut team.grantee.service, 0).await;
    round.expect("a round");
    assert_eq!(team.sync.status().pending, 0);
    for path in ["Later.md", "Pay/Later.md"] {
        assert!(team.grantee_folder.path(path).exists(), "{path}");
    }
}

/// Keeps `reader` from getting its key of any folder but the workspace.
fn withhold_folder_keys(proxy: &Proxy, reader: Id, workspace: Id) {
    proxy.tamper(Box::new(move |path, body| {
        if !path.contains("/keys") {
            return body;
        }
        let Ok(mut response) = KeysResponse::from_bytes(&body) else {
            return body;
        };
        response.entries.0.retain(|entry| {
            !matches!(&entry.record, KeyRecord::Envelope(envelope)
                if envelope.body.recipient == reader && envelope.body.domain != workspace)
        });
        response.to_bytes()
    }));
}

/// A folder whose new key is late holds up nothing outside it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_that_waits_for_its_key_holds_up_nothing_else() {
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    shared_files(&mut team).await;
    let readers = |team: &Team, all: bool| {
        let mut accounts = vec![(team.owner.credentials.account, Level::Manage)];
        accounts.push((team.grantee.credentials.account, Level::Write));
        if all {
            accounts.push((team.outsider.credentials.account, Level::Read));
        }
        let access = accounts.into_iter();
        access
            .map(|(account, level)| Access { account, level })
            .collect::<Vec<_>>()
    };
    let everyone = readers(&team, true);
    let domain = team
        .sync
        .restrict_folder(&mut team.owner.service, "Pay", &everyone[1..])
        .await
        .expect("restricted");
    team.settle().await;
    // The folder loses a reader, so it gets a new key.
    let fewer = readers(&team, false);
    team.sync
        .set_access(&mut team.owner.service, domain, &fewer)
        .await
        .expect("fewer");
    team.folder.write("Pay/One.md", b"under the new key\n");
    owner_rounds(&mut team, 2).await;
    let workspace = team.grantee_sync.domain();
    withhold_folder_keys(&proxy, team.grantee.id(), workspace);
    let mut service = team.grantee.connect_through(&proxy.base).await;
    team.grantee_folder.write("Plan.md", b"# Plan, edited\n");
    for _ in 0..2 {
        // The folder that has no key may say so.
        let _ = team.grantee_sync.round(&mut service, 0).await;
    }
    assert_eq!(
        read(&team.grantee_folder, "Pay/One.md").as_deref(),
        Some("one\n"),
        "the key is late"
    );
    owner_rounds(&mut team, 1).await;
    assert_eq!(
        read(&team.folder, "Plan.md").as_deref(),
        Some("# Plan, edited\n")
    );
}

/// You rename the folder offline and edit a note in it, and someone
/// restricts it meanwhile. The rename comes back out of the outbox, though
/// no file has its old name any more.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_in_a_folder_renamed_offline_stays_with_its_readers() {
    for reached in REACHED {
        let server = Server::start().await;
        let mut team = Box::pin(team(&server)).await;
        shared_files(&mut team).await;
        rename(&team.grantee_folder, "Pay", "Salaries");
        team.grantee_sync.capture().expect("signed");
        let edited = format!("one\n{WORDS}\n");
        team.grantee_folder
            .write("Salaries/One.md", edited.as_bytes());
        team.grantee_folder.write("Salaries/New.md", b"new\n");
        team.grantee_sync.capture().expect("signed");
        restrict(&mut team, Level::Write, reached).await;
        for _ in 0..4 {
            team.grantee_sync
                .round(&mut team.grantee.service, 0)
                .await
                .expect("a round");
            owner_rounds(&mut team, 1).await;
            team.outsider_sync
                .round(&mut team.outsider.service, 0)
                .await
                .expect("a round");
        }
        let outside = holds_words(&team.outsider_folder);
        assert!(outside.is_empty(), "{reached:?}: {outside:?}");
        let mine = holds_words(&team.grantee_folder);
        assert!(!mine.is_empty(), "{reached:?}: the words are gone");
    }
}

/// The key of a folder restricted meanwhile is late, so nothing tells which
/// folder it is. Work goes out as if nobody had restricted one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_restricted_meanwhile_without_its_key_holds_up_nothing() {
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    shared_files(&mut team).await;
    team.grantee_folder.write("Plan.md", b"# Plan, edited\n");
    team.grantee_sync.capture().expect("signed");
    restrict(&mut team, Level::Write, Reached::Marker).await;
    let workspace = team.grantee_sync.domain();
    withhold_folder_keys(&proxy, team.grantee.id(), workspace);
    let mut service = team.grantee.connect_through(&proxy.base).await;
    // The folder that has no key may say so.
    let _ = team.grantee_sync.round(&mut service, 0).await;
    owner_rounds(&mut team, 1).await;
    assert_eq!(
        read(&team.folder, "Plan.md").as_deref(),
        Some("# Plan, edited\n")
    );
}

/// The server takes changes but no fetch comes through: after three rounds
/// what waits goes out all the same. Rounds that reach no server don't count.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fetch_that_keeps_failing_stops_nobody() {
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    shared_files(&mut team).await;
    team.grantee_folder.write("Plan.md", b"# Plan, edited\n");
    team.grantee_sync.capture().expect("signed");
    let mut service = team.grantee.connect_through(&proxy.base).await;
    for (answers, sent) in [
        (true, false),
        (true, false),
        (false, false),
        (false, false),
        (false, false),
        (true, false),
        (true, false),
        (true, true),
    ] {
        proxy.forge(Box::new(move |_, path| {
            let lost = !answers || path.ends_with("/pull");
            lost.then(|| (502, Vec::new()))
        }));
        team.grantee_sync
            .round(&mut service, 0)
            .await
            .expect_err("no fetch");
        let waits = team.grantee_sync.status().pending > 0;
        assert_eq!(waits, !sent, "answers {answers}");
    }
    // The owner is behind the same proxy.
    proxy.forge(Box::new(|_, _| None));
    owner_rounds(&mut team, 1).await;
    assert_eq!(
        read(&team.folder, "Plan.md").as_deref(),
        Some("# Plan, edited\n")
    );
}

/// What came back while the workspace's folder is gone.
#[cfg(not(windows))]
fn finds_no_folder<T: std::fmt::Debug>(result: Result<T, SyncError>, case: &str) {
    let error = result.expect_err(case).to_string();
    let missing = "Noura can't find this workspace's folder.";
    assert_eq!(error, missing, "{case}");
}

/// How many pushes went through `proxy`.
#[cfg(not(windows))]
fn pushes(proxy: &Proxy) -> usize {
    let requests = proxy.requests();
    requests.iter().filter(|r| r.path.ends_with("/ops")).count()
}

/// The workspace's folder goes away while you type, with an edit waiting to
/// be sent, and the notes' folder was restricted meanwhile. However often
/// sync tries, nothing goes out until the workspace's folder is back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[cfg(not(windows))]
async fn nothing_goes_out_while_the_workspaces_folder_is_away() {
    for reached in REACHED {
        let case = format!("away, {reached:?}");
        let (server, proxy) = Proxy::in_front().await;
        let mut team = Box::pin(team(&server)).await;
        shared_files(&mut team).await;
        let mut service = team.grantee.connect_through(&proxy.base).await;
        let (_, document) = team.grantee_sync.open_text("Pay/One.md").expect("opens");
        let mut document = document.expect("the document");
        type_at(&mut document, "first ");
        team.settle().await;
        team.grantee_folder
            .write("Pay/Known.md", format!("{ID}known\n{WORDS}\n").as_bytes());
        team.grantee_sync.capture().expect("signed");
        restrict(&mut team, Level::Write, reached).await;
        take_away(&team.grantee_folder);
        type_at(&mut document, "more ");
        proxy.forget_recorded();
        for _ in 0..5 {
            let pushed = team.grantee_sync.push_everything(&mut service).await;
            assert_eq!(pushes(&proxy), 0, "{case}: a push");
            finds_no_folder(pushed, &case);
            let typed = team.grantee_sync.text_step(&mut service).await;
            assert_eq!(pushes(&proxy), 0, "{case}: a push");
            assert!(typed.is_err(), "{case}: {typed:?}");
        }
        nothing_at(team.grantee_folder.dir.path());
        bring_back(&team.grantee_folder);
        come_back(&mut team, &proxy, &case).await;
        arrived(&team, "Pay/Known.md", &case);
        let typed = read(&team.folder, "Pay/One.md").expect("the note");
        assert!(typed.contains("more "), "{case}: {typed:?}");
    }
}

/// You move an attachment that waits to be sent into a restricted folder,
/// and the workspace's folder goes away before sync looks where the file
/// is.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[cfg(not(windows))]
async fn an_attachment_waits_when_the_workspaces_folder_goes_during_the_fetch() {
    let case = "an attachment";
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    shared_files(&mut team).await;
    restrict(&mut team, Level::Write, Reached::Moves).await;
    team.settle().await;
    let mut service = team.grantee.connect_through(&proxy.base).await;
    team.grantee_folder.write("New.png", &scan(WORDS));
    proxy.forge(Box::new(|_, path| {
        path.ends_with("/ops").then(|| (502, Vec::new()))
    }));
    team.grantee_sync
        .round(&mut service, 0)
        .await
        .expect_err("no answer");
    proxy.honest();
    rename(&team.grantee_folder, "New.png", "Pay/New.png");
    proxy.forget_recorded();
    let (asked, release) = proxy.hold("/pull");
    let pushed = {
        let push = team.grantee_sync.push_everything(&mut service);
        let mut push = std::pin::pin!(push);
        tokio::select! {
            result = &mut push => panic!("no fetch: {result:?}"),
            () = asked.notified() => {}
        }
        take_away(&team.grantee_folder);
        release.notify_one();
        push.await
    };
    assert_eq!(pushes(&proxy), 0, "a push");
    finds_no_folder(pushed, case);
    nothing_at(team.grantee_folder.dir.path());
    bring_back(&team.grantee_folder);
    come_back(&mut team, &proxy, case).await;
    arrived(&team, "Pay/New.png", case);
}

/// A push too large for one request goes out in several. A folder that is
/// restricted while the first one is on its way keeps the others.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_restricted_during_a_long_push_keeps_the_rest() {
    const NOTES: usize = 9;
    let case = "a long push";
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    shared_files(&mut team).await;
    for n in 0..NOTES {
        let mut text = format!("{n} {WORDS}\n");
        text.extend((0..20_000_u32).map(|i| format!("{:08x}\n", i.wrapping_mul(2_654_435_761))));
        let path = format!("Pay/Long {n}.md");
        team.grantee_folder.write(&path, text.as_bytes());
    }
    let mut service = team.grantee.connect_through(&proxy.base).await;
    proxy.forget_recorded();
    let (arrived, release) = proxy.hold("/ops");
    let grantee = Access {
        account: team.grantee.credentials.account,
        level: Level::Write,
    };
    let restricting = async {
        arrived.notified().await;
        team.sync
            .restrict_folder(&mut team.owner.service, "Pay", &[grantee])
            .await
            .expect("restricted");
        tokio::time::sleep(std::time::Duration::from_millis(2_100)).await;
        release.notify_one();
    };
    let round = team.grantee_sync.round(&mut service, 0);
    let (round, ()) = tokio::join!(round, restricting);
    round.expect("a round");
    let workspace = team.grantee_sync.domain();
    let sent = sent_to_everyone(&proxy, workspace);
    assert!(sent < NOTES, "{case}: {sent} went to everyone");
    team.settle().await;
    team.settle().await;
    assert_eq!(sent_to_everyone(&proxy, workspace), sent, "{case}: a leak");
    for folder in [&team.folder, &team.grantee_folder] {
        for n in 0..NOTES {
            assert!(holds(folder, &format!("Pay/Long {n}.md")), "{case}: {n}");
        }
    }
    assert_eq!(team.grantee_sync.status().pending, 0, "{case}");
}

/// The server asks for a pause, and the folder is restricted during it: the
/// device looks again before it sends.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_push_that_waited_for_a_rate_limit_starts_with_a_fetch() {
    let case = "a rate limit";
    let (server, proxy) = Proxy::in_front().await;
    let mut team = Box::pin(team(&server)).await;
    shared_files(&mut team).await;
    let text = format!("one\n{WORDS}\n");
    team.grantee_folder.write("Pay/One.md", text.as_bytes());
    let mut service = team.grantee.connect_through(&proxy.base).await;
    let hit = Arc::new(tokio::sync::Notify::new());
    let refused = hit.clone();
    let first = AtomicBool::new(true);
    proxy.forge(Box::new(move |_, path| {
        let refuses = path.ends_with("/ops") && first.swap(false, Ordering::SeqCst);
        refuses.then(|| {
            refused.notify_one();
            let body = ErrorBody {
                code: Text("rate_limited".into()),
                message: Text("wait".into()),
                retry_after_seconds: Some(4),
                detail: None,
            };
            (429, body.to_bytes())
        })
    }));
    proxy.forget_recorded();
    let account = team.grantee.credentials.account;
    let level = Level::Write;
    let restricting = async {
        hit.notified().await;
        let grants = [Access { account, level }];
        let service = &mut team.owner.service;
        team.sync
            .restrict_folder(service, "Pay", &grants)
            .await
            .expect("restricted");
    };
    let round = team.grantee_sync.round(&mut service, 0);
    let (round, ()) = tokio::join!(round, restricting);
    round.expect("a round");
    // The proxy counts the push it refused, which nobody got.
    let workspace = team.grantee_sync.domain();
    assert_eq!(sent_to_everyone(&proxy, workspace), 1, "{case}: a leak");
    team.outsider_sync
        .round(&mut team.outsider.service, 0)
        .await
        .expect("a round");
    let outside = holds_words(&team.outsider_folder);
    assert!(outside.is_empty(), "{case}: the outsider holds {outside:?}");
    proxy.honest();
    come_back(&mut team, &proxy, case).await;
    arrived(&team, "Pay/One.md", case);
}

/// Someone who can't read a folder wrote a new note in it before they knew.
/// The folder's notes all left, so Noura asks. A new note where other notes
/// stayed goes out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_note_in_a_folder_that_was_restricted_to_others_asks() {
    for quits in [false, true] {
        let server = Server::start().await;
        let mut team = Box::pin(team(&server)).await;
        shared_files(&mut team).await;
        team.folder.write("Notes/Open.md", b"open\n");
        team.settle().await;
        if quits {
            quit_grantee(&mut team);
        }
        let text = format!("{WORDS}\n");
        team.grantee_folder.write("Pay/New.md", text.as_bytes());
        team.grantee_folder.write("Notes/New.md", b"for everyone\n");
        if !quits {
            team.grantee_sync.capture().expect("signed");
        }
        team.sync
            .restrict_folder(&mut team.owner.service, "Pay", &[])
            .await
            .expect("restricted");
        owner_rounds(&mut team, 2).await;
        team.settle().await;
        let outside = holds_words(&team.outsider_folder);
        assert!(outside.is_empty(), "quits {quits}: {outside:?}");
        assert!(read(&team.outsider_folder, "Notes/New.md").is_some());
        assert_eq!(read(&team.grantee_folder, "Pay/New.md"), Some(text));
        let held = team.grantee_sync.held();
        assert_eq!(held.len(), 1, "quits {quits}: {held:?}");

        let rid = held[0].0;
        team.grantee_sync
            .resolve_held(rid, HeldChoice::KeepMine)
            .expect("a yes");
        team.settle().await;
        assert!(!holds_words(&team.outsider_folder).is_empty());
    }
}
