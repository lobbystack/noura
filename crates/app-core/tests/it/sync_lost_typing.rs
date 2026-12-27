//! Words you typed stay yours when something else changes the note at the
//! same moment (sync-v2.md §9, §16, §22): a folder being restricted, or an
//! answer to a conflict that another answer settled.

use std::sync::Arc;
use std::time::{Duration, Instant};

use app_core::account::live::LiveAccount;
use app_core::folder_sync::{FolderSyncAction, FolderSyncBackend, FolderSyncPhase};
use app_core::sync::SyncService;
use app_core::sync::realtime::Channel;
use app_core::sync::workspace::WorkspaceSync;
use app_core::sync::workspace::rebuild::HeldChoice;
use app_core::sync::workspace::text::Entered;
use app_core::text_bridge::TextBridge;
use app_core::{App, NoSystem, Screen, TabId};
use collab_sandbox::SandboxDocument;
use editor_core::text_mode::{CollabDocument, Utf16Splice};
use sync_protocol::messages::{EntryRecord, Frame};
use sync_protocol::records::{Access, Level};
use sync_protocol::types::Id;
use sync_store_sqlite::SqliteBackend;

use crate::support::{open_from_tree, wait_until};
use crate::sync_delete::start_app;
use crate::sync_moves::{Team, rename, team};
use crate::sync_support::{Desktop, Folder, Pair, Proxy, Server, pair, reconnect, rounds};

const OPEN: &str = "Pay/Open.md";
const ID: &str = "---\nid: note_01hzy3v7q2w4k8m6n0p5r9s1t3\ntype: note\n---\n";

/// How far the grantee's last words got when the move was signed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Typed {
    /// The server has them, and the owner's device doesn't.
    Sent,
    /// They wait in the grantee's outbox.
    Signed,
    /// Only the open document holds them.
    InTheEditor,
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

fn read(folder: &Folder, path: &str) -> Option<String> {
    let bytes = folder.files().remove(path)?;
    Some(String::from_utf8(bytes).expect("UTF-8"))
}

async fn owner_rounds(team: &mut Team, times: usize) {
    for _ in 0..times {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
}

/// The grantee types in a note of `Pay` while the owner restricts the
/// folder. `head` is the note's frontmatter.
async fn typing_while_restricted(typed: Typed, head: &str, ana_edits: bool) {
    let case = format!(
        "{typed:?}, ID {}, owner edits {ana_edits}",
        !head.is_empty()
    );
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.folder.write(OPEN, format!("{head}one\n").as_bytes());
    team.settle().await;
    let (entered, document) = team.grantee_sync.open_text(OPEN).expect("the note opens");
    assert_eq!(entered, Entered::Yes);
    let mut document = document.expect("the document");
    type_at(&mut document, 0, "two ");
    team.settle().await;
    assert_eq!(read(&team.folder, OPEN), Some(format!("{head}two one\n")));

    // The owner signs the move before the last words reach that device.
    let account = team.grantee.credentials.account;
    let level = Level::Write;
    team.sync
        .restrict_folder(&mut team.owner.service, "Pay", &[Access { account, level }])
        .await
        .expect("restricted");
    let rid = team.grantee_sync.rid_at(OPEN).expect("mapped");
    type_at(&mut document, 0, "three ");
    match typed {
        Typed::Sent => {
            team.sync.capture().expect("signed");
            team.grantee_sync
                .text_step(&mut team.grantee.service)
                .await
                .expect("sent");
        }
        Typed::Signed => {
            team.grantee_sync
                .send_text_for_testing(rid)
                .expect("signed");
        }
        Typed::InTheEditor => {}
    }
    owner_rounds(&mut team, 2).await;
    if ana_edits {
        team.folder
            .write(OPEN, format!("{head}two one\nowner\n").as_bytes());
        owner_rounds(&mut team, 1).await;
    }
    for _ in 0..2 {
        team.settle().await;
    }
    let left = team.grantee_sync.take_left_notes();
    let shown: Vec<Option<String>> = [&team.folder, &team.grantee_folder]
        .iter()
        .map(|folder| read(folder, OPEN))
        .collect();
    let states = (
        team.grantee_sync.conflicts().len(),
        team.grantee_sync.held(),
    );
    if ana_edits {
        // Two versions, or both texts in one: never a silent loss.
        let one = shown.iter().flatten().any(|text| text.contains("three"));
        assert!(one, "{case}: {shown:?} {states:?} {left:?}");
        let conflict = team.sync.conflicts().len() == 1;
        let both = shown
            .iter()
            .flatten()
            .all(|text| text.contains("three") && text.contains("owner"));
        assert!(conflict || both, "{case}: {shown:?} {states:?}");
    } else {
        let whole = Some(format!("{head}three two one\n"));
        assert_eq!(shown, [whole.clone(), whole], "{case}: {states:?} {left:?}");
        assert_eq!(states.0, 0, "{case}");
        assert!(states.1.is_empty(), "{case}: {states:?}");
        for sync in [&team.sync, &team.grantee_sync] {
            assert_eq!(sync.status().pending, 0, "{case}");
        }
    }
    let outside: Vec<String> = team.outsider_folder.files().into_keys().collect();
    assert_eq!(outside, ["Plan.md"], "{case}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_while_a_folder_is_restricted_stay_in_the_note() {
    for typed in [Typed::Sent, Typed::Signed, Typed::InTheEditor] {
        for head in ["", ID] {
            Box::pin(typing_while_restricted(typed, head, false)).await;
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_beside_the_owners_edit_of_a_moved_note_arent_lost() {
    for typed in [Typed::Sent, Typed::Signed, Typed::InTheEditor] {
        for head in ["", ID] {
            Box::pin(typing_while_restricted(typed, head, true)).await;
        }
    }
}

/// Someone who can't read the folder types in its note as the owner
/// restricts it. Their words stay in the file where they typed them, and
/// wait for an answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_by_someone_who_loses_the_folder_stay_in_their_file() {
    for typed in [Typed::Sent, Typed::Signed, Typed::InTheEditor] {
        for head in ["", ID] {
            let case = format!("{typed:?}, ID {}", !head.is_empty());
            let server = Server::start().await;
            let mut team = Box::pin(team(&server)).await;
            team.folder.write(OPEN, format!("{head}one\n").as_bytes());
            team.settle().await;
            let (_, document) = team.outsider_sync.open_text(OPEN).expect("the note opens");
            let mut document = document.expect("the document");
            type_at(&mut document, 0, "two ");
            team.settle().await;
            let account = team.grantee.credentials.account;
            let level = Level::Write;
            team.sync
                .restrict_folder(&mut team.owner.service, "Pay", &[Access { account, level }])
                .await
                .expect("restricted");
            let rid = team.outsider_sync.rid_at(OPEN).expect("mapped");
            type_at(&mut document, 0, "three ");
            match typed {
                Typed::Sent => {
                    team.sync.capture().expect("signed");
                    team.outsider_sync
                        .text_step(&mut team.outsider.service)
                        .await
                        .expect("sent");
                }
                Typed::Signed => {
                    team.outsider_sync
                        .send_text_for_testing(rid)
                        .expect("signed");
                }
                Typed::InTheEditor => {}
            }
            owner_rounds(&mut team, 2).await;
            for _ in 0..2 {
                team.settle().await;
            }
            let kept: Vec<String> = team
                .outsider_folder
                .files()
                .into_iter()
                .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains("three"))
                .map(|(path, _)| path)
                .collect();
            assert_eq!(kept.len(), 1, "{case}: {:?}", team.outsider_folder.files());
            let status = team.outsider_sync.status();
            assert!(status.held + status.conflicts > 0, "{case}: it asks");
        }
    }
}

/// The owner moves a restricted note out, with the answer that asks for.
/// Words the grantee typed meanwhile wait: nobody outside reads them unasked.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_while_a_note_moves_out_wait_for_your_answer() {
    for typed in [Typed::Sent, Typed::Signed, Typed::InTheEditor] {
        for head in ["", ID] {
            let case = format!("{typed:?}, ID {}", !head.is_empty());
            let server = Server::start().await;
            let mut team = Box::pin(team(&server)).await;
            team.restrict(Level::Write).await;
            team.folder.write(OPEN, format!("{head}one\n").as_bytes());
            team.settle().await;
            let (_, document) = team.grantee_sync.open_text(OPEN).expect("the note opens");
            let mut document = document.expect("the document");
            type_at(&mut document, 0, "two ");
            team.settle().await;

            rename(&team.folder, OPEN, "Open.md");
            owner_rounds(&mut team, 1).await;
            let asked = team.sync.moves_for_review().to_vec();
            assert_eq!(asked.len(), 1, "{case}");
            team.sync.confirm_move(asked[0].rid);
            team.sync.capture().expect("signed");
            let rid = team.grantee_sync.rid_at(OPEN).expect("mapped");
            type_at(&mut document, 0, "three ");
            match typed {
                Typed::Sent => {
                    team.grantee_sync
                        .text_step(&mut team.grantee.service)
                        .await
                        .expect("sent");
                }
                Typed::Signed => {
                    team.grantee_sync
                        .send_text_for_testing(rid)
                        .expect("signed");
                }
                Typed::InTheEditor => {}
            }
            for _ in 0..2 {
                team.settle().await;
            }
            for (path, bytes) in team.outsider_folder.files() {
                let text = String::from_utf8(bytes).unwrap();
                assert!(!text.contains("three"), "{case}: {path} went out");
            }
            let kept: Vec<String> = team
                .grantee_folder
                .files()
                .into_iter()
                .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains("three"))
                .map(|(path, _)| path)
                .collect();
            assert_eq!(kept.len(), 1, "{case}: {:?}", team.grantee_folder.files());
            let status = team.grantee_sync.status();
            assert!(
                status.held + status.conflicts + team.grantee_sync.moves_for_review().len() > 0,
                "{case}: it asks"
            );
        }
    }
}

/// A conflict and a version that never synced wait for the same note, and
/// you answer them one at a time. The version comes first, and a conflict
/// your answer leaves open comes back.
async fn one_question_at_a_time(choice: HeldChoice) {
    let mut pair = pair().await;
    pair.a.write("Ideas.md", b"# Ideas\n");
    rounds(&mut pair).await;
    pair.a.write("Ideas.md", b"# Ideas\nana\n");
    pair.b.write("Ideas.md", b"# Ideas\nben\n");
    pair.sync_a.capture().expect("signed");
    pair.sync_b.capture().expect("signed");
    rounds(&mut pair).await;
    let Pair {
        server: _server,
        proxy: _proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        mut b,
        sync_b,
    } = pair;
    drop(sync_b);
    let journal = b.path(".noura/sync").join(desktop.id().to_hex());
    std::fs::remove_dir_all(journal).unwrap();
    b.write("Ideas.md", b"# Ideas\nnewest\n");
    b.reopen();
    let mut sync_b =
        WorkspaceSync::rebuild(&mut desktop.service, b.engine.clone(), &mut b.registry)
            .await
            .expect("the folder syncs again");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    let conflict = sync_a.conflicts().pop().expect("a conflict");
    let rid = conflict.rid;
    let (held, _) = sync_b.held().pop().expect("a held version");
    assert_eq!(held, rid);
    let whole = |folder: &Folder| read(folder, "Ideas.md").expect("the note");

    assert_eq!(sync_b.conflicts(), [], "one question at a time");
    for branch in &conflict.branches {
        assert!(sync_b.choose(rid, branch.key).is_err(), "it isn't asked");
        assert_eq!(whole(&b), "# Ideas\nnewest\n");
    }

    sync_b.resolve_held(rid, choice).expect("your answer");
    let newest: Vec<String> = b
        .files()
        .into_iter()
        .filter(|(_, bytes)| bytes == b"# Ideas\nnewest\n")
        .map(|(path, _)| path)
        .collect();
    if choice == HeldChoice::KeepMine {
        assert_eq!(sync_b.conflicts(), [], "one answer settles both");
        for branch in &conflict.branches {
            assert!(sync_b.choose(rid, branch.key).is_err(), "it's settled");
        }
        assert_eq!(newest, ["Ideas.md"]);
    } else {
        assert_eq!(newest.len(), usize::from(choice == HeldChoice::KeepBoth));
        let back = sync_b.conflicts().pop().expect("the conflict is back");
        assert_eq!(back.branches.len(), 2);
        sync_b
            .choose(rid, back.branches[1].key)
            .expect("the second answer");
        assert_eq!(sync_b.conflicts(), []);
    }
    let settled = whole(&b);
    for _ in 0..3 {
        sync_b
            .round(&mut desktop.service, 0)
            .await
            .expect("a round");
        sync_a.round(&mut service, 0).await.expect("a round");
    }
    assert_eq!(a.files(), b.files());
    assert_eq!(whole(&a), settled);
    assert_eq!(sync_a.conflicts(), []);
    assert_eq!(sync_b.conflicts(), []);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conflict_waits_until_you_answer_for_your_version() {
    for choice in [
        HeldChoice::KeepMine,
        HeldChoice::KeepLive,
        HeldChoice::KeepBoth,
    ] {
        Box::pin(one_question_at_a_time(choice)).await;
    }
}

/// Where a note goes, as seen by who reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// Into the restricted folder, which the outsider can't read.
    Into,
    /// Out of it, to where everyone reads.
    Out,
    /// To another restricted folder with the same readers.
    Across,
}

impl Way {
    fn paths(self) -> (&'static str, &'static str) {
        match self {
            Self::Into => ("Plan.md", OPEN),
            Self::Out => (OPEN, "Open.md"),
            Self::Across => (OPEN, "Team/Open.md"),
        }
    }
}

/// A team whose grantee typed in an open note, which the owner then moved.
/// Only the delete half of the move reached the grantee. With `unseen`, one
/// of the grantee's words was on the server before the move, and the owner
/// hadn't pulled it. Returns the frame with the other half too.
async fn half_moved(
    server: &Server<SqliteBackend>,
    way: Way,
    unseen: bool,
) -> (Team, SandboxDocument, Frame) {
    let (from, to) = way.paths();
    let mut team = Box::pin(team(server)).await;
    team.restrict(Level::Write).await;
    if way == Way::Across {
        let account = team.grantee.credentials.account;
        let level = Level::Write;
        team.sync
            .restrict_folder(
                &mut team.owner.service,
                "Team",
                &[Access { account, level }],
            )
            .await
            .expect("restricted");
    }
    if way != Way::Into {
        team.folder.write(from, b"# Plan\n");
    }
    team.settle().await;
    let rid = team.sync.rid_at(from).expect("the note");
    let source = team.sync.object_domain(&rid);
    let (_, document) = team.grantee_sync.open_text(from).expect("the note opens");
    let mut document = document.expect("the document");
    type_at(&mut document, 0, "live ");
    team.settle().await;
    if unseen {
        type_at(&mut document, 0, "soon ");
        let deadline = Instant::now() + Duration::from_secs(10);
        while team
            .grantee_sync
            .text_step(&mut team.grantee.service)
            .await
            .expect("a step")
            == 0
        {
            assert!(Instant::now() < deadline, "the word goes out");
        }
        // The next frame follows straight on from this device's record.
        team.grantee_sync
            .round(&mut team.grantee.service, 0)
            .await
            .expect("a round");
        assert_eq!(team.grantee_sync.status().pending, 0);
    }
    let own = team.grantee_sync.device();
    let service = &mut team.grantee.service;
    let mut channel = Channel::open(service.client(), team.grantee_sync.workspace())
        .await
        .expect("the channel opens");

    rename(&team.folder, from, to);
    if way == Way::Out {
        team.sync.capture().expect("a look");
        let asked = team.sync.moves_for_review().to_vec();
        assert_eq!(asked.len(), 1, "the owner is asked");
        team.sync.confirm_move(asked[0].rid);
    }
    owner_rounds(&mut team, 1).await;
    let moved = team.sync.rid_at(to).expect("moved");
    let target = team.sync.object_domain(&moved);
    // The frame of the note's new place is still on its way.
    let service = &mut team.grantee.service;
    let mut other_half = None;
    let mut left = false;
    while !left || other_half.is_none() {
        let frame = tokio::time::timeout(Duration::from_secs(10), channel.next());
        let frame = frame.await.expect("a frame arrives").expect("open");
        let mut theirs = false;
        if let Frame::Records {
            domain, entries, ..
        } = &frame
        {
            let is = |place: Option<Id>, other: Option<Id>| match place {
                Some(place) => *domain == place,
                None => Some(*domain) != other,
            };
            if is(target, source) {
                other_half = Some(frame);
                continue;
            }
            theirs = is(source, target)
                && entries.iter().any(|entry| {
                    matches!(&entry.record, EntryRecord::Operation(op) if op.body.device != own)
                });
        }
        let handled = team.grantee_sync.on_frame(service, &frame).await;
        handled.expect("handled");
        left |= theirs;
    }
    assert_eq!(team.grantee_sync.rid_at(to), None, "half a move");
    (team, document, other_half.expect("the other half"))
}

/// Types on for a moment, and checks that none of it goes out and that the
/// file has it.
async fn type_between_the_halves(team: &mut Team, document: &mut SandboxDocument, path: &str) {
    type_at(document, 0, "late ");
    for _ in 0..20 {
        let service = &mut team.grantee.service;
        let sent = team.grantee_sync.text_step(service).await.expect("a step");
        assert_eq!(sent, 0, "the old readers get nothing");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let text = read(&team.grantee_folder, path).expect("the note");
    assert!(text.starts_with("late "), "a quit loses nothing: {text:?}");
}

fn outsiders_read(team: &Team, words: &str) -> bool {
    let files = team.outsider_folder.files();
    files
        .values()
        .any(|bytes| String::from_utf8_lossy(bytes).contains(words))
}

/// How the grantee edits the note between the halves of its move.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Late {
    Typed,
    /// Typed, and then the app ends.
    TypedThenQuit,
    /// Saved from another app.
    Saved,
}

/// Only the delete half of a move reached the grantee, who edits the note.
/// The old readers get none of it. The words go with the note, unless more
/// people read its new place: then they wait there for one answer.
async fn edited_between_the_halves(way: Way) {
    let (from, to) = way.paths();
    for late in [Late::Typed, Late::TypedThenQuit, Late::Saved] {
        // Without a look at the folder in between, the device knows the new
        // file by nothing but its path.
        for (unseen, looks) in [(false, false), (false, true), (true, false), (true, true)] {
            let case = format!("{way:?}, {late:?}, unseen {unseen}, looks {looks}");
            let server = Server::start().await;
            let (mut team, mut document, other_half) =
                Box::pin(half_moved(&server, way, unseen)).await;
            if late == Late::Saved {
                let text = read(&team.grantee_folder, from).expect("the note");
                let text = format!("late {text}");
                // The other app replaces the file, as most do.
                team.grantee_folder.write("saving.tmp", text.as_bytes());
                rename(&team.grantee_folder, "saving.tmp", from);
            } else {
                type_between_the_halves(&mut team, &mut document, from).await;
            }
            if late == Late::TypedThenQuit {
                drop(document);
                team.grantee_sync.lose_saves();
                team.grantee_sync = WorkspaceSync::open(
                    team.grantee_folder.engine.clone(),
                    team.grantee.credentials.clone(),
                    team.grantee.secrets(),
                    &team.grantee_folder.registry,
                )
                .expect("the journal opens");
            }
            if looks {
                assert_eq!(team.grantee_sync.capture().expect("a look"), 0, "{case}");
            } else {
                let service = &mut team.grantee.service;
                let handled = team.grantee_sync.on_frame(service, &other_half).await;
                handled.expect("handled");
            }
            for _ in 0..3 {
                team.settle().await;
                for words in ["late", "soon"] {
                    let read = outsiders_read(&team, words);
                    assert!(!read, "{case}: the outsider reads {words:?}");
                }
            }
            let soon = if unseen { "soon " } else { "" };
            let whole = Some(format!("late {soon}live # Plan\n"));
            assert_eq!(read(&team.grantee_folder, to), whole, "{case}");
            assert_eq!(read(&team.grantee_folder, from), None, "{case}");
            let sync = &team.grantee_sync;
            let status = sync.status();
            let asks = status.held + status.conflicts + sync.moves_for_review().len();
            if way == Way::Out {
                assert_eq!((status.held, asks), (1, 1), "{case}: one question");
                let mover = read(&team.folder, to);
                assert_eq!(mover.as_deref(), Some("live # Plan\n"), "{case}");
                // One answer settles it: they go out, or the synced version
                // comes back.
                let (choice, after) = if unseen {
                    (HeldChoice::KeepMine, whole.as_deref())
                } else {
                    (HeldChoice::KeepLive, Some("live # Plan\n"))
                };
                let (rid, _) = team.grantee_sync.held()[0].clone();
                team.grantee_sync
                    .resolve_held(rid, choice)
                    .expect("your answer");
                team.settle().await;
                for folder in [&team.folder, &team.grantee_folder, &team.outsider_folder] {
                    assert_eq!(read(folder, to).as_deref(), after, "{case}, {choice:?}");
                }
                let status = team.grantee_sync.status();
                assert_eq!(status.held + status.conflicts, 0, "{case}, {choice:?}");
            } else {
                assert_eq!(asks, 0, "{case}: no question");
                assert_eq!(read(&team.folder, to), whole, "{case}");
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_between_the_halves_of_a_move_stay_from_the_old_readers() {
    edited_between_the_halves(Way::Into).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_between_the_halves_of_a_move_to_more_people_wait() {
    edited_between_the_halves(Way::Out).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_between_the_halves_of_a_move_to_the_same_people_go_along() {
    edited_between_the_halves(Way::Across).await;
}

/// The other half of the move never comes, as when the grantee lost the
/// folder meanwhile. The wait ends with the next whole pull: words typed
/// since stay in the file and ask, and nobody else gets them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_move_whose_other_half_never_comes_asks_about_your_words() {
    for (unseen, typed) in [(false, true), (true, true), (true, false), (false, false)] {
        let case = format!("unseen {unseen}, typed {typed}");
        let server = Server::start().await;
        let (mut team, mut document, _) = Box::pin(half_moved(&server, Way::Into, unseen)).await;
        if typed {
            type_between_the_halves(&mut team, &mut document, "Plan.md").await;
        }
        let moved = team.sync.rid_at(OPEN).expect("moved");
        let domain = team.sync.object_domain(&moved).expect("restricted");
        team.sync
            .set_access(&mut team.owner.service, domain, &[])
            .await
            .expect("the grantee loses the folder");
        for _ in 0..3 {
            team.settle().await;
        }
        assert!(!outsiders_read(&team, "late"), "{case}");
        assert_eq!(read(&team.grantee_folder, OPEN), None, "{case}");
        let kept = read(&team.grantee_folder, "Plan.md");
        let late = if typed { "late " } else { "" };
        let soon = if unseen { "soon " } else { "" };
        let status = team.grantee_sync.status();
        let asks = status.held + status.conflicts;
        if typed || unseen {
            assert_eq!(kept, Some(format!("{late}{soon}live # Plan\n")), "{case}");
            assert_eq!(asks, 1, "{case}: one question");
        } else {
            assert_eq!((kept, asks), (None, 0), "{case}");
        }
    }
}

/// A window on the desktop's folder, with the note open and the app's own
/// sync thread behind it.
struct Window {
    app: App,
    account: Arc<LiveAccount>,
    tab: TabId,
    note: String,
    document: Option<Box<dyn CollabDocument>>,
    text: String,
    version: usize,
    /// Whether another tab shows, so the editor takes nothing in.
    hidden: bool,
}

impl Window {
    fn open(account: LiveAccount, folder: &Folder, note: &str) -> Self {
        let account = Arc::new(account);
        let mut app = App::launch_with(folder.app_data.path(), Arc::new(NoSystem));
        app.set_folder_sync_backend(account.clone());
        app.open_folder(folder.dir.path().to_path_buf());
        wait_until(&mut app, "the workspace opens", |app| {
            !app.is_busy() && app.screen() == &Screen::Workspace
        });
        let tab = open_from_tree(&mut app, note);
        wait_until(&mut app, "the note opens", |app| app.note(tab).is_some());
        let text = app.note(tab).expect("the note").text().to_owned();
        Self {
            app,
            account,
            tab,
            note: note.to_owned(),
            document: None,
            text,
            version: 0,
            hidden: false,
        }
    }

    /// What the editor does each frame.
    fn frame(&mut self) {
        self.app.poll();
        // A folder that gets restricted replaces its notes' files. When
        // Noura lists the files in between, the tab closes, and you open
        // the note again.
        if self.app.note(self.tab).is_none() {
            self.tab = open_from_tree(&mut self.app, &self.note);
            wait_until(&mut self.app, "the note opens again", |app| {
                app.active_tab()
                    .is_some_and(|tab| app.note(tab.id()).is_some())
            });
            let note = self.app.note(self.tab).expect("the note");
            self.text = note.text().to_owned();
            self.document = None;
        }
        if self.hidden {
            self.app.save_due_notes(Instant::now());
            return;
        }
        if let Some(document) = self.document.as_mut() {
            let (text, version) = (&mut self.text, &mut self.version);
            let left = self.app.take_note_left(self.tab, || {
                for splice in document.poll() {
                    let end = splice.start + splice.removed;
                    text.replace_range(splice.start..end, &splice.inserted);
                    *version += 1;
                }
                (*version, text.clone())
            });
            if left {
                self.document = None;
            }
        }
        if self.document.is_none() {
            if let Some(text) = self.app.take_note_reset(self.tab) {
                self.text = text;
            }
            self.document = self.app.take_note_document(self.tab, &self.text);
        }
        let splices = self
            .document
            .as_mut()
            .map(|document| document.poll())
            .unwrap_or_default();
        for splice in splices {
            let end = splice.start + splice.removed;
            self.text.replace_range(splice.start..end, &splice.inserted);
            self.report();
        }
        self.app.save_due_notes(Instant::now());
    }

    fn report(&mut self) {
        self.version += 1;
        self.app
            .edit_note(self.tab, self.version, &self.text, Instant::now());
    }

    fn type_words(&mut self, words: &str) {
        self.frame();
        self.text.insert_str(0, words);
        if let Some(document) = self.document.as_mut() {
            document.edit(
                vec![Utf16Splice {
                    start: 0,
                    removed: 0,
                    inserted: words.to_owned(),
                }],
                true,
            );
        }
        self.report();
    }

    #[track_caller]
    fn wait(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + app_core::patience(Duration::from_secs(90));
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "{what}: live {}, text {:?}, {:?}",
                self.document.is_some(),
                self.text,
                FolderSyncBackend::screen(&*self.account),
            );
            self.frame();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Draws for a few seconds, so whatever is on its way arrives.
    fn rest(&mut self) {
        let until = Instant::now() + Duration::from_secs(4);
        while Instant::now() < until {
            self.frame();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Types until the note lives in its document.
    fn go_live(&mut self) {
        self.type_words("live ");
        self.wait("the note goes live", |w| w.document.is_some());
    }
}

const NOTE: &str = "Plan.md";

/// The desktop as a window, and the laptop, which stays a bare client.
struct Desk {
    note: &'static str,
    window: Option<Window>,
    laptop: Laptop,
    runtime: tokio::runtime::Runtime,
}

struct Laptop {
    service: SyncService,
    sync: WorkspaceSync,
    a: Folder,
    b: Folder,
    desktop: Desktop,
    proxy: Proxy,
    _laptop: Desktop,
    _server: Server<SqliteBackend>,
}

impl Desk {
    fn new() -> Self {
        Self::on(NOTE)
    }

    /// The desk with `note` open.
    fn on(note: &'static str) -> Self {
        let runtime = tokio::runtime::Runtime::new().expect("a runtime");
        let pair = runtime.block_on(async {
            let mut pair = pair().await;
            pair.a.write(note, b"# Plan\n");
            rounds(&mut pair).await;
            pair
        });
        let Pair {
            server,
            proxy,
            laptop,
            service,
            a,
            sync_a,
            desktop,
            b,
            sync_b,
        } = pair;
        drop(sync_b);
        let account = start_app(&desktop, &b, &proxy.base, &server.base);
        let mut window = Window::open(account, &b, note);
        window.wait("sync runs", |w| {
            let screen = FolderSyncBackend::screen(&*w.account);
            screen.phase == FolderSyncPhase::On && screen.last_success.is_some()
        });
        window.go_live();
        Self {
            note,
            window: Some(window),
            laptop: Laptop {
                service,
                sync: sync_a,
                a,
                b,
                desktop,
                proxy,
                _laptop: laptop,
                _server: server,
            },
            runtime,
        }
    }

    fn window(&mut self) -> &mut Window {
        self.window.as_mut().expect("the window")
    }

    /// The laptop deletes the synced copy.
    fn close_workspace(&mut self) {
        let laptop = &mut self.laptop;
        let workspace = laptop.sync.workspace();
        self.runtime
            .block_on(laptop.service.client().close_workspace(workspace))
            .expect("closed");
    }

    /// Quits the app, and starts it again on the same folder.
    fn restart(&mut self) {
        self.window = None;
        let folder = &self.laptop.b;
        let account = LiveAccount::start(
            folder.app_data.path().to_owned(),
            self.laptop.desktop.secrets.clone(),
            Arc::new(|_| Ok(())),
        );
        self.window = Some(Window::open(account, folder, self.note));
    }

    /// Waits until the desktop's file holds `words`.
    #[track_caller]
    fn wait_for_words(&mut self, words: &str) {
        let path = self.laptop.b.path(self.note);
        self.window().wait(&format!("{words:?} in the file"), |_| {
            std::fs::read_to_string(&path).is_ok_and(|text| text.contains(words))
        });
    }
}

/// The laptop deletes the synced copy while you type in a live note. Your
/// words go to the file, now and after a restart.
#[test]
fn words_typed_after_the_synced_copy_is_deleted_reach_the_file() {
    let mut desk = Desk::new();
    desk.window().type_words("before ");
    desk.close_workspace();
    desk.window().type_words("during ");
    desk.wait_for_words("during before ");
    desk.window().wait("the stop shows", |w| {
        FolderSyncBackend::screen(&*w.account).restore.is_some()
    });
    desk.window().rest();
    desk.window().type_words("after ");
    desk.wait_for_words("after during before ");

    desk.restart();
    desk.window().rest();
    desk.window().type_words("again ");
    desk.wait_for_words("again after during before ");
    desk.window().type_words("more ");
    desk.wait_for_words("more again after during before ");
}

/// The same with no live connection: the editor leaves the document, so what
/// you type goes to the file. After a restart no document opens at all.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_live_note_leaves_its_document_once_the_synced_copy_is_deleted() {
    let mut pair = pair().await;
    let (_, document) = pair.sync_b.open_text(NOTE).expect("the note opens");
    let mut document = document.expect("the document");
    type_at(&mut document, 0, "live ");
    rounds(&mut pair).await;
    let workspace = pair.sync_a.workspace();
    pair.service
        .client()
        .close_workspace(workspace)
        .await
        .expect("closed");
    let _ = pair.sync_b.round(&mut pair.desktop.service, 0).await;
    assert!(pair.sync_b.restore_lost().is_some(), "the stop is known");
    pair.sync_b.take_left_notes();
    type_at(&mut document, 0, "after ");
    // The document takes the words on a thread of its own.
    let mut left = Vec::new();
    for _ in 0..100 {
        let _ = pair.sync_b.round(&mut pair.desktop.service, 0).await;
        left.extend(pair.sync_b.take_left_notes());
        if !left.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(left.len(), 1);

    let Pair {
        mut desktop,
        b,
        sync_b,
        ..
    } = pair;
    drop(sync_b);
    let mut sync_b = WorkspaceSync::open(
        b.engine.clone(),
        desktop.credentials.clone(),
        desktop.secrets(),
        &b.registry,
    )
    .expect("the journal opens");
    // No document takes the words, so the window saves them to the file.
    assert!(!matches!(sync_b.open_text(NOTE), Ok((_, Some(_)))));
    let _ = sync_b.round(&mut desktop.service, 0).await;
    assert!(!matches!(sync_b.open_text(NOTE), Ok((_, Some(_)))));
}

/// You set sync up again right after typing in a live note. The words come
/// along.
#[test]
fn words_typed_before_sync_is_set_up_again_come_along() {
    let mut desk = Desk::new();
    desk.close_workspace();
    desk.window().type_words("before ");
    let account = desk.window().account.clone();
    account.act(FolderSyncAction::SetUpAgain);
    desk.wait_for_words("before ");
    desk.window().type_words("after ");
    desk.wait_for_words("after before ");
}

/// The server is away for a few seconds. The note stays live, and the words
/// typed meanwhile sync once it's back.
#[test]
fn a_live_note_stays_live_while_the_server_is_away() {
    let mut desk = Desk::new();
    desk.laptop
        .proxy
        .forge(Box::new(|_, _| Some((503, Vec::new()))));
    desk.window().type_words("away ");
    let until = Instant::now() + Duration::from_secs(6);
    while Instant::now() < until {
        desk.window().frame();
        assert!(desk.window().document.is_some(), "the note stays live");
        std::thread::sleep(Duration::from_millis(5));
    }
    desk.laptop.proxy.honest();
    desk.window().type_words("back ");
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(90));
    loop {
        desk.window().frame();
        let laptop = &mut desk.laptop;
        desk.runtime
            .block_on(laptop.sync.round(&mut laptop.service, 0))
            .expect("a round");
        let text = read(&laptop.a, NOTE).expect("the note");
        if text.contains("back away live ") {
            break;
        }
        assert!(Instant::now() < deadline, "{text:?}");
    }
    assert!(desk.window().document.is_some());
    assert_eq!(desk.laptop.sync.conflicts().len(), 0);
    let screen = FolderSyncBackend::screen(&*desk.window().account);
    assert!(screen.conflicts.is_empty(), "{screen:?}");
}

/// The server came back from a backup, and stops answering while the
/// desktop compares. Words typed meanwhile stay, make no conflict, and the
/// note goes live again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_during_a_comparison_after_a_restore_make_no_conflict() {
    let mut pair = pair().await;
    rounds(&mut pair).await;
    let bridge = TextBridge::default();
    bridge.open(NOTE);
    bridge.serve(&mut pair.sync_b);
    let mut document = bridge
        .take_document(NOTE, "# Plan\n", "# Plan\n")
        .expect("the document")
        .catch_up("# Plan\n", "# Plan\n");
    document.edit(
        vec![Utf16Splice {
            start: 0,
            removed: 0,
            inserted: "one ".into(),
        }],
        true,
    );
    rounds(&mut pair).await;
    let copy = pair.server.backup("before.sqlite3").await;
    let restored = pair.server.put_back(&copy, true).await;
    reconnect(&mut pair, &restored.base).await;
    pair.proxy.forge(Box::new(|_, path| {
        path.contains("/pull").then(|| (503, Vec::new()))
    }));
    let first = pair.sync_b.round(&mut pair.desktop.service, 0).await;
    assert!(first.is_err(), "the comparison waits");
    document.edit(
        vec![Utf16Splice {
            start: 0,
            removed: 0,
            inserted: "two ".into(),
        }],
        true,
    );
    let _ = pair.sync_b.round(&mut pair.desktop.service, 0).await;
    // The window's part: the words save to the file.
    let left = pair.sync_b.take_left_notes();
    let went = !left.is_empty();
    if went {
        assert_eq!(left[0].body, "one # Plan\n");
        pair.b.write(NOTE, b"two one # Plan\n");
    }
    let _ = pair.sync_b.round(&mut pair.desktop.service, 0).await;
    pair.proxy.honest();
    for _ in 0..3 {
        rounds(&mut pair).await;
    }
    for folder in [&pair.a, &pair.b] {
        let text = read(folder, NOTE);
        assert_eq!(text.as_deref(), Some("two one # Plan\n"), "left {went}");
    }
    for sync in [&pair.sync_a, &pair.sync_b] {
        assert!(sync.conflicts().is_empty(), "left {went}");
        assert!(sync.held().is_empty(), "left {went}");
    }
    let (entered, _) = pair.sync_b.open_text(NOTE).expect("the note opens");
    assert_eq!(entered, Entered::Yes, "left {went}");
}

/// Runs the laptop's rounds until its copy of the note holds `words`.
#[track_caller]
fn laptop_reads(desk: &mut Desk, words: &str) -> String {
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(90));
    loop {
        desk.window().frame();
        let laptop = &mut desk.laptop;
        desk.runtime
            .block_on(laptop.sync.round(&mut laptop.service, 0))
            .expect("a round");
        let text = read(&laptop.a, desk.note).expect("the note");
        if text.contains(words) {
            return text;
        }
        assert!(
            Instant::now() < deadline,
            "{text:?}, the desktop: {:?}",
            FolderSyncBackend::screen(&*desk.window().account),
        );
    }
}

/// Another tab shows while the laptop edits the note, and then the note
/// leaves its document. Back in its tab, it shows and saves both texts.
fn back_in_a_tab_that_left_its_document(restricts: bool, typed: bool) {
    let case = format!("restricts {restricts}, typed {typed}");
    let mut desk = Desk::on(OPEN);
    laptop_reads(&mut desk, "live ");
    if typed {
        desk.window().type_words("mine ");
    }
    desk.window().hidden = true;
    let text = read(&desk.laptop.a, OPEN).expect("the note");
    desk.laptop
        .a
        .write(OPEN, format!("{text}theirs\n").as_bytes());
    laptop_reads(&mut desk, if typed { "mine " } else { "theirs" });
    desk.wait_for_words("theirs");
    if restricts {
        let laptop = &mut desk.laptop;
        desk.runtime
            .block_on(laptop.sync.restrict_folder(&mut laptop.service, "Pay", &[]))
            .expect("restricted");
        for _ in 0..3 {
            laptop_reads(&mut desk, "theirs");
        }
    } else {
        let account = desk.window().account.clone();
        account.act(FolderSyncAction::TurnOff);
        desk.window().wait("sync is off", |w| {
            FolderSyncBackend::screen(&*w.account).phase == FolderSyncPhase::Off
        });
    }
    desk.window().rest();

    desk.window().hidden = false;
    desk.window().rest();
    let whole = format!("{}live # Plan\ntheirs\n", if typed { "mine " } else { "" });
    assert_eq!(desk.window().text, whole, "{case}: the tab");
    let file = |desk: &Desk| read(&desk.laptop.b, OPEN);
    assert_eq!(file(&desk), Some(whole.clone()), "{case}: the file");
    desk.window().type_words("later ");
    desk.wait_for_words("later ");
    assert_eq!(file(&desk), Some(format!("later {whole}")), "{case}");
    if restricts {
        let there = laptop_reads(&mut desk, "later ");
        assert_eq!(there, format!("later {whole}"), "{case}: the laptop");
        assert_eq!(desk.laptop.sync.conflicts(), [], "{case}");
    }
}

#[test]
fn a_tab_in_the_background_keeps_newer_words_when_its_folder_is_restricted() {
    for typed in [false, true] {
        back_in_a_tab_that_left_its_document(true, typed);
    }
}

#[test]
fn a_tab_in_the_background_keeps_newer_words_when_sync_is_turned_off() {
    for typed in [false, true] {
        back_in_a_tab_that_left_its_document(false, typed);
    }
}

/// A window whose sync thread the test plays.
#[derive(Default)]
struct Played(Arc<TextBridge>);

impl FolderSyncBackend for Played {
    fn screen(&self) -> app_core::folder_sync::FolderSyncScreen {
        app_core::folder_sync::FolderSyncScreen::default()
    }

    fn act(&self, _action: FolderSyncAction) {}

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}

    fn attach(&self, _engine: Option<Arc<app_core::folder_sync::WorkspaceEngine>>) {}

    fn text_bridge(&self) -> Option<Arc<TextBridge>> {
        Some(self.0.clone())
    }
}

/// The desktop's window on a note it typed in before, with a sync thread the
/// test plays. You type "one ", which a save writes, and then "two ". The
/// laptop changed the same line meanwhile, and that arrives before the
/// note's document opens.
struct Slow {
    app: App,
    tab: TabId,
    bridge: Arc<TextBridge>,
    pair: Pair<SqliteBackend>,
    runtime: tokio::runtime::Runtime,
}

impl Slow {
    fn new() -> Self {
        let runtime = tokio::runtime::Runtime::new().expect("a runtime");
        let mut pair = runtime.block_on(async {
            let mut pair = pair().await;
            pair.a.write(NOTE, b"# Plan\n");
            rounds(&mut pair).await;
            let (_, document) = pair.sync_b.open_text(NOTE).expect("the note opens");
            type_at(&mut document.expect("the document"), 0, "live ");
            rounds(&mut pair).await;
            pair.sync_b.close_text(NOTE).expect("closed");
            rounds(&mut pair).await;
            pair
        });

        let played = Arc::new(Played::default());
        let bridge = played.0.clone();
        bridge.set_served(true);
        let mut app = App::launch_with(pair.b.app_data.path(), Arc::new(NoSystem));
        app.set_folder_sync_backend(played);
        app.open_folder(pair.b.dir.path().to_path_buf());
        wait_until(&mut app, "the workspace opens", |app| {
            !app.is_busy() && app.screen() == &Screen::Workspace
        });
        let tab = open_from_tree(&mut app, NOTE);
        wait_until(&mut app, "the note opens", |app| app.note(tab).is_some());

        app.edit_note(tab, 1, "one live # Plan\n", Instant::now());
        app.save_note_now(tab);
        wait_until(&mut app, "the first words save", |app| {
            !app.has_unsaved_notes()
        });
        app.edit_note(tab, 2, "two one live # Plan\n", Instant::now());
        pair.a.write(NOTE, b"live # Plan theirs\n");
        runtime.block_on(rounds(&mut pair));
        let file = read(&pair.b, NOTE);
        assert_eq!(file.as_deref(), Some("one live # Plan theirs\n"));
        bridge.serve(&mut pair.sync_b);
        Self {
            app,
            tab,
            bridge,
            pair,
            runtime,
        }
    }
}

/// The window takes the document though the file it loaded is an older
/// one, and what you typed since goes out.
#[test]
fn words_typed_before_the_document_opens_reach_the_file() {
    let mut slow = Slow::new();
    let _document = slow
        .app
        .take_note_document(slow.tab, "two one live # Plan\n")
        .expect("the document");
    slow.bridge.serve(&mut slow.pair.sync_b);
    slow.runtime.block_on(rounds(&mut slow.pair));
    for folder in [&slow.pair.a, &slow.pair.b] {
        let text = read(folder, NOTE);
        assert_eq!(text.as_deref(), Some("two one live # Plan theirs\n"));
    }
}

/// A tab in the background never takes its document. Closing it then asks
/// about the words that couldn't save, rather than wait for good.
#[test]
fn a_document_nobody_takes_keeps_no_tab_from_closing() {
    let mut slow = Slow::new();
    let tab = slow.tab;
    slow.app.close_tab(tab);
    wait_until(&mut slow.app, "the app asks", |app| {
        app.unsaved_prompt().is_some()
    });
    let note = slow.app.note(tab).expect("the note stays open");
    assert_eq!(note.text(), "two one live # Plan\n");
    assert!(note.conflict().is_some(), "it shows both versions");
}
