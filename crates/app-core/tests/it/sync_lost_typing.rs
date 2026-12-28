//! Words you typed stay yours when something else changes the note at the
//! same moment (sync-v2.md §9, §16, §22): a folder being restricted, or an
//! answer to a conflict that another answer settled.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use app_core::account::live::LiveAccount;
use app_core::folder_sync::{FolderSyncAction, FolderSyncBackend, FolderSyncPhase};
use app_core::sync::SyncService;
use app_core::sync::realtime::Channel;
use app_core::sync::workspace::rebuild::HeldChoice;
use app_core::sync::workspace::text::Entered;
use app_core::sync::workspace::{SkipWhy, WorkspaceSync};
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
            team.sync.confirm_move_as_asked(asked[0].rid);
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
        team.sync.confirm_move_as_asked(asked[0].rid);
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
pub(crate) struct Window {
    pub(crate) app: App,
    pub(crate) account: Arc<LiveAccount>,
    tab: TabId,
    pub(crate) document: Option<Box<dyn CollabDocument>>,
    pub(crate) text: String,
    version: usize,
    /// Whether another tab shows, so the editor takes nothing in.
    hidden: bool,
}

impl Window {
    fn open(account: LiveAccount, folder: &Folder, note: &str) -> Self {
        Self::open_at(account, folder.app_data.path(), folder.dir.path(), note)
    }

    pub(crate) fn open_at(
        account: LiveAccount,
        app_data: &Path,
        folder: &Path,
        note: &str,
    ) -> Self {
        let account = Arc::new(account);
        let mut app = App::launch_with(app_data, Arc::new(NoSystem));
        app.set_folder_sync_backend(account.clone());
        // The workspace that was open last opens first.
        wait_until(&mut app, "Noura starts", |app| !app.is_busy());
        app.open_folder(folder.to_path_buf());
        let there = folder.canonicalize().unwrap();
        wait_until(&mut app, "the workspace opens", |app| {
            let root = app.workspace().map(|open| Path::new(open.root()));
            !app.is_busy()
                && app.screen() == &Screen::Workspace
                && root.is_some_and(|root| root.canonicalize().is_ok_and(|root| root == there))
        });
        let tab = open_from_tree(&mut app, note);
        wait_until(&mut app, "the note opens", |app| app.note(tab).is_some());
        let text = app.note(tab).expect("the note").text().to_owned();
        Self {
            app,
            account,
            tab,
            document: None,
            text,
            version: 0,
            hidden: false,
        }
    }

    /// What the editor does each frame.
    pub(crate) fn frame(&mut self) {
        self.app.poll();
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

    pub(crate) fn type_words(&mut self, words: &str) {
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
    pub(crate) fn wait(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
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
    pub(crate) fn go_live(&mut self) {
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
    // Before the laptop has the note's document, its edit would conflict.
    let rid = desk.laptop.sync.rid_at(OPEN).expect("the note");
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(90));
    while !desk.laptop.sync.in_text_mode(&rid) {
        assert!(Instant::now() < deadline, "the laptop gets the document");
        laptop_reads(&mut desk, "live ");
    }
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
struct Played(
    Arc<TextBridge>,
    std::sync::Mutex<Option<Arc<app_core::folder_sync::WorkspaceEngine>>>,
);

impl FolderSyncBackend for Played {
    fn screen(&self) -> app_core::folder_sync::FolderSyncScreen {
        app_core::folder_sync::FolderSyncScreen::default()
    }

    fn act(&self, _action: FolderSyncAction) {}

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}

    fn attach(&self, engine: Option<Arc<app_core::folder_sync::WorkspaceEngine>>) {
        *self.1.lock().unwrap() = engine;
    }

    fn text_bridge(&self) -> Option<Arc<TextBridge>> {
        Some(self.0.clone())
    }
}

/// The desktop's window on a note it typed in before, with a sync thread the
/// test plays.
struct Slow {
    /// The frontmatter of the note's file.
    head: &'static str,
    app: App,
    tab: TabId,
    bridge: Arc<TextBridge>,
    pair: Pair<SqliteBackend>,
    runtime: tokio::runtime::Runtime,
}

impl Slow {
    /// The note holds "live # Plan" under `head`.
    fn open(head: &'static str) -> Self {
        let runtime = tokio::runtime::Runtime::new().expect("a runtime");
        let pair = runtime.block_on(async {
            let mut pair = pair().await;
            pair.a.write(NOTE, format!("{head}# Plan\n").as_bytes());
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

        Self {
            head,
            app,
            tab,
            bridge,
            pair,
            runtime,
        }
    }

    /// You type "one ", which a save writes, and then "two ". The laptop
    /// changed the same line meanwhile, and that arrives before the note's
    /// document opens.
    fn new(head: &'static str) -> Self {
        let mut slow = Self::open(head);
        slow.save(1, "one live # Plan\n");
        slow.edit(2, MINE);
        slow.laptop_writes("live # Plan theirs\n");
        assert_eq!(slow.file(), "one live # Plan theirs\n");
        slow.serve();
        slow
    }

    fn edit(&mut self, version: usize, text: &str) {
        self.app.edit_note(self.tab, version, text, Instant::now());
    }

    fn save(&mut self, version: usize, text: &str) {
        self.edit(version, text);
        self.app.save_note_now(self.tab);
        wait_until(&mut self.app, "the words save", |app| {
            !app.has_unsaved_notes()
        });
    }

    fn laptop_writes(&mut self, text: &str) {
        let head = self.head;
        self.pair.a.write(NOTE, format!("{head}{text}").as_bytes());
        self.rounds();
    }

    fn rounds(&mut self) {
        self.runtime.block_on(rounds(&mut self.pair));
    }

    fn serve(&mut self) {
        self.bridge.serve(&mut self.pair.sync_b);
    }

    /// The versions of the note in the desktop's history folder.
    fn versions_kept(&self) -> Vec<String> {
        let mut folders = vec![self.pair.b.dir.path().join(".noura/history")];
        let mut kept = Vec::new();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    folders.push(entry.path());
                } else {
                    kept.push(std::fs::read_to_string(entry.path()).expect("text"));
                }
            }
        }
        kept
    }

    /// What the desktop's file holds under its frontmatter.
    fn file(&self) -> String {
        let file = read(&self.pair.b, NOTE).expect("the note");
        file.strip_prefix(self.head).expect("the head").to_owned()
    }

    /// The window takes the document, `shown` in its editor, and both
    /// computers end up with `text`.
    fn takes_it(&mut self, shown: &str, text: &str) {
        let _document = self
            .app
            .take_note_document(self.tab, shown)
            .expect("the document");
        self.serve();
        self.rounds();
        for folder in [&self.pair.a, &self.pair.b] {
            let whole = format!("{}{text}", self.head);
            assert_eq!(read(folder, NOTE), Some(whole));
        }
    }

    /// Ten seconds go by in the background, and the autosave asks which
    /// version to keep.
    fn wait_for_question(&mut self) {
        let deadline = Instant::now() + app_core::patience(Duration::from_secs(60));
        while self
            .app
            .note(self.tab)
            .expect("the note")
            .conflict()
            .is_none()
        {
            assert!(Instant::now() < deadline, "the autosave asks");
            self.app.save_due_notes(Instant::now());
            self.app.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// What the window shows after [`Slow::new`].
const MINE: &str = "two one live # Plan\n";

/// The window takes the document though the file it loaded is an older
/// one, and what you typed since goes out. The frontmatter stays.
#[test]
fn words_typed_before_the_document_opens_reach_the_file() {
    for head in ["", ID] {
        Slow::new(head).takes_it(MINE, "two one live # Plan theirs\n");
    }
}

/// The document opens before your save lands and the laptop's change
/// replaces that file.
#[test]
fn a_save_after_the_document_opened_keeps_no_window_out() {
    let mut slow = Slow::open("");
    slow.edit(1, "one live # Plan\n");
    slow.serve();
    slow.save(1, "one live # Plan\n");
    slow.edit(2, MINE);
    slow.laptop_writes("live # Plan theirs\n");
    slow.serve();
    slow.takes_it(MINE, "two one live # Plan theirs\n");
}

/// You take the laptop's change out again while the document opens on it.
/// The window waits until the document knows, or the change would come back
/// next to what you type.
#[test]
fn a_document_waits_for_a_save_that_brings_an_older_text_back() {
    let mut slow = Slow::open("");
    slow.laptop_writes("live # Plan theirs\n");
    let tab = slow.tab;
    wait_until(&mut slow.app, "the change shows", |app| {
        app.note(tab)
            .is_some_and(|note| note.text() == "live # Plan theirs\n")
    });
    slow.edit(1, "live # Plan\n");
    slow.serve();
    slow.save(1, "live # Plan\n");
    let typed = "live # Plan mine\n";
    slow.edit(2, typed);
    assert!(slow.app.take_note_document(tab, typed).is_none());
    // It looks at the file again only once that changed.
    let before = slow.app.work_counts_for_testing();
    for _ in 0..10 {
        assert!(slow.app.take_note_document(tab, typed).is_none());
    }
    let cost = slow.app.work_counts_for_testing().since(before);
    assert_eq!(cost.notes_read, 0);
    slow.rounds();
    slow.serve();
    slow.takes_it(typed, typed);
}

/// You come back to a window that asked about two versions while it was
/// away. Its document merges them, so there's nothing left to ask.
#[test]
fn a_document_taken_late_answers_the_question() {
    let mut slow = Slow::new("");
    slow.wait_for_question();
    slow.takes_it(MINE, "two one live # Plan theirs\n");
    let note = slow.app.note(slow.tab).expect("the note");
    assert!(note.conflict().is_none());
    assert!(!slow.app.has_unsaved_notes());
    // The history has both versions the question was about.
    let mut kept = slow.versions_kept();
    kept.sort();
    assert_eq!(kept, ["one live # Plan theirs\n", MINE]);
}

/// The document arrives while you compare the versions. The comparison stays
/// open, and the document takes over once you go on typing.
#[test]
fn a_document_waits_while_you_compare_the_versions() {
    let mut slow = Slow::open("");
    slow.save(1, "one live # Plan\n");
    slow.edit(2, MINE);
    slow.laptop_writes("live # Plan theirs\n");
    slow.bridge.set_served(false);
    slow.wait_for_question();
    assert!(slow.app.take_note_document(slow.tab, MINE).is_none());
    slow.bridge.set_served(true);
    slow.serve();
    assert!(slow.app.take_note_document(slow.tab, MINE).is_none());
    let conflict = |slow: &Slow| slow.app.note(slow.tab).and_then(|n| n.conflict().cloned());
    assert!(conflict(&slow).is_some_and(|conflict| conflict.is_reviewing()));
    slow.app.close_conflict_review(slow.tab);
    slow.takes_it(MINE, "two one live # Plan theirs\n");
    assert!(conflict(&slow).is_none());
}

/// Once you picked a version, the document leaves the question to you.
#[test]
fn a_document_waits_for_an_answer_you_are_giving() {
    let mut slow = Slow::new("");
    slow.wait_for_question();
    slow.app
        .choose_version(slow.tab, app_core::ConflictChoice::Mine);
    assert!(slow.app.take_note_document(slow.tab, MINE).is_none());
    let note = slow.app.note(slow.tab).expect("the note");
    assert!(note.conflict().is_some());
}

/// Two windows show the note, and the other one takes the document. The
/// window you typed in keeps your words and asks.
#[test]
fn words_stay_when_another_window_takes_the_document() {
    let mut slow = Slow::new("");
    let mut other = slow.app.new_window().expect("a window");
    let tab = open_from_tree(&mut other, NOTE);
    let theirs = "one live # Plan theirs\n";
    wait_until(&mut other, "the note opens", |app| {
        app.note(tab).is_some_and(|note| note.text() == theirs)
    });
    let mut document = other.take_note_document(tab, theirs).expect("the document");
    assert!(slow.app.take_note_document(slow.tab, MINE).is_none());
    document.edit(
        vec![Utf16Splice {
            start: 0,
            removed: 0,
            inserted: "other ".into(),
        }],
        true,
    );
    slow.serve();
    slow.rounds();
    assert_eq!(slow.file(), "other one live # Plan theirs\n");
    slow.wait_for_question();
    assert_eq!(slow.app.note(slow.tab).expect("the note").text(), MINE);
    assert_eq!(slow.file(), "other one live # Plan theirs\n");
}

/// Two windows show the note, and the one you typed in takes the document.
/// The other one shows what it merged.
#[test]
fn another_window_shows_what_the_document_merged() {
    let mut slow = Slow::new("");
    let mut other = slow.app.new_window().expect("a window");
    let tab = open_from_tree(&mut other, NOTE);
    wait_until(&mut other, "the note opens", |app| app.note(tab).is_some());
    slow.takes_it(MINE, "two one live # Plan theirs\n");
    wait_until(&mut other, "the words show", |app| {
        app.note(tab)
            .is_some_and(|note| note.text() == "two one live # Plan theirs\n")
    });
    assert!(!other.has_unsaved_notes());
}

/// A tab in the background never takes its document. Closing it then asks
/// about the words that couldn't save, rather than wait for good.
#[test]
fn a_document_nobody_takes_keeps_no_tab_from_closing() {
    let mut slow = Slow::new("");
    let tab = slow.tab;
    slow.app.close_tab(tab);
    wait_until(&mut slow.app, "the app asks", |app| {
        app.unsaved_prompt().is_some()
    });
    let note = slow.app.note(tab).expect("the note stays open");
    assert_eq!(note.text(), "two one live # Plan\n");
    assert!(note.conflict().is_some(), "it shows both versions");
}

/// Where a note waits while the restricted one takes its place.
const ASIDE: &str = "Pay (shared)/Open.md";

/// The laptop restricts the folder of a note you type in. Here the old
/// note steps aside while the restricted one takes its place, and then goes.
/// Its tab stays, and what you `typed` in between reaches the file.
fn restricted_under_a_tab(head: &str, typed: bool) {
    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    let pair = runtime.block_on(async {
        let mut pair = pair().await;
        pair.a.write(OPEN, format!("{head}# Plan\n").as_bytes());
        rounds(&mut pair).await;
        pair
    });
    let played = Arc::new(Played::default());
    let bridge = played.0.clone();
    bridge.set_served(true);
    let mut app = App::launch_with(pair.b.app_data.path(), Arc::new(NoSystem));
    app.set_folder_sync_backend(played.clone());
    app.open_folder(pair.b.dir.path().to_path_buf());
    wait_until(&mut app, "the workspace opens", |app| {
        !app.is_busy() && app.screen() == &Screen::Workspace
    });
    let tab = open_from_tree(&mut app, OPEN);
    wait_until(&mut app, "the note opens", |app| app.note(tab).is_some());
    let engine = played.1.lock().unwrap().clone().expect("the app's engine");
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
    let sync_b = WorkspaceSync::open(
        engine,
        desktop.credentials.clone(),
        desktop.secrets(),
        &b.registry,
    )
    .expect("the journal opens");
    let mut pair = Pair {
        server,
        proxy,
        laptop,
        service,
        a,
        sync_a,
        desktop,
        b,
        sync_b,
    };
    runtime.block_on(rounds(&mut pair));
    app.edit_note(tab, 1, "live # Plan\n", Instant::now());
    bridge.serve(&mut pair.sync_b);
    let mut document = app
        .take_note_document(tab, "live # Plan\n")
        .expect("the document");
    runtime.block_on(rounds(&mut pair));

    let laptop = &mut pair.service;
    runtime
        .block_on(pair.sync_a.restrict_folder(laptop, "Pay", &[]))
        .expect("restricted");
    // This computer knows the folder before its note arrives there.
    let desktop = &mut pair.desktop.service;
    runtime
        .block_on(pair.sync_b.round(desktop, 0))
        .expect("a round");
    let app = std::rc::Rc::new(std::cell::RefCell::new(app));
    let between = app.clone();
    let stepped = std::rc::Rc::new(std::cell::Cell::new(false));
    let steps = stepped.clone();
    let whole = if typed {
        "later live # Plan\n"
    } else {
        "live # Plan\n"
    };
    WorkspaceSync::after_next_aside(move || {
        let app = &mut *between.borrow_mut();
        wait_until(app, "the tab steps aside", |app| {
            app.note(tab).expect("the note").relative_path() == ASIDE
        });
        steps.set(true);
        if !typed {
            return;
        }
        document.edit(
            vec![Utf16Splice {
                start: 0,
                removed: 0,
                inserted: "later ".into(),
            }],
            true,
        );
        app.edit_note(tab, 2, whole, Instant::now());
    });
    for _ in 0..4 {
        runtime.block_on(rounds(&mut pair));
    }
    assert!(stepped.get(), "the old note stepped aside");
    let app = &mut *app.borrow_mut();
    wait_until(app, "the tab comes back", |app| {
        let note = app.note(tab).expect("the tab stays");
        note.relative_path() == OPEN
    });
    bridge.serve(&mut pair.sync_b);
    app.take_note_left(tab, || (2, whole.into()));
    app.save_note_now(tab);
    wait_until(app, "the words save", |app| !app.has_unsaved_notes());
    runtime.block_on(rounds(&mut pair));
    for folder in [&pair.a, &pair.b] {
        assert_eq!(read(folder, OPEN), Some(format!("{head}{whole}")));
    }
}

#[test]
fn a_tab_stays_while_its_folder_is_restricted() {
    for head in ["", ID] {
        restricted_under_a_tab(head, false);
    }
}

#[test]
fn words_typed_while_the_folder_is_restricted_stay_in_the_tab() {
    for head in ["", ID] {
        restricted_under_a_tab(head, true);
    }
}

/// What the colleague's note holds under its frontmatter.
const SHARED: &str = "# Plan\n\nFriday\n";

/// A colleague's window on a note in a folder that the owner and the
/// colleague read, with a sync thread the test plays. Someone outside the
/// folder reads the rest of the workspace.
struct Colleague {
    head: &'static str,
    app: App,
    tab: TabId,
    bridge: Arc<TextBridge>,
    engine: Arc<local_core::WorkspaceEngine>,
    team: Team,
    runtime: tokio::runtime::Runtime,
    _server: Server<SqliteBackend>,
}

impl Colleague {
    fn new(head: &'static str) -> Self {
        let mut desk = Self::before_restricting(head);
        desk.restrict();
        desk
    }

    /// The owner restricts the folder to the two of them.
    fn restrict(&mut self) {
        let restricted = self.team.restrict(Level::Write);
        self.runtime.block_on(restricted);
        self.settle();
        let tab = self.tab;
        wait_until(&mut self.app, "the window keeps up", |app| {
            app.note(tab)
                .is_some_and(|note| note.relative_path() == OPEN)
        });
    }

    /// The same, while everyone still reads the folder.
    fn before_restricting(head: &'static str) -> Self {
        let runtime = tokio::runtime::Runtime::new().expect("a runtime");
        let (server, mut team) = runtime.block_on(async {
            let server = Server::start().await;
            let mut team = Box::pin(team(&server)).await;
            team.folder
                .write(OPEN, format!("{head}{SHARED}").as_bytes());
            team.settle().await;
            (server, team)
        });
        let played = Arc::new(Played::default());
        let bridge = played.0.clone();
        bridge.set_served(true);
        let folder = &team.grantee_folder;
        let mut app = App::launch_with(folder.app_data.path(), Arc::new(NoSystem));
        app.set_folder_sync_backend(played.clone());
        app.open_folder(folder.dir.path().to_path_buf());
        wait_until(&mut app, "the workspace opens", |app| {
            !app.is_busy() && app.screen() == &Screen::Workspace
        });
        let tab = open_from_tree(&mut app, OPEN);
        wait_until(&mut app, "the note opens", |app| app.note(tab).is_some());
        let engine = played.1.lock().unwrap().clone().expect("the app's engine");
        team = team.grantee_on(engine.clone());
        runtime.block_on(team.settle());
        Self {
            head,
            app,
            tab,
            bridge,
            engine,
            team,
            runtime,
            _server: server,
        }
    }

    fn settle(&mut self) {
        self.runtime.block_on(self.team.settle());
    }

    /// The owner moves the note to the workspace, for everyone, and says
    /// yes to that. With `edits`, the owner's last words come along.
    fn owner_shares_it(&mut self, edits: bool) {
        let team = &mut self.team;
        if edits {
            let text = format!("{}{SHARED}owner\n", self.head);
            team.folder.write(OPEN, text.as_bytes());
        }
        rename(&team.folder, OPEN, "Open.md");
        self.runtime.block_on(owner_rounds(team, 1));
        let asked = team.sync.moves_for_review().to_vec();
        assert_eq!(asked.len(), 1, "the owner is asked");
        team.sync.confirm_move_as_asked(asked[0].rid);
        team.sync.capture().expect("signed");
        self.settle();
        let shared = read(&self.team.outsider_folder, "Open.md");
        assert!(shared.is_some(), "the move arrives");
    }

    /// You type `words` while the owner moves the note to where everyone
    /// reads, and the tab goes along with them.
    fn follows_with(&mut self, words: &str) {
        let tab = self.tab;
        let text = format!("{words}{SHARED}");
        self.app.edit_note(tab, 1, &text, Instant::now());
        self.owner_shares_it(false);
        wait_until(&mut self.app, "the tab follows", |app| {
            app.note(tab)
                .is_some_and(|note| note.relative_path() == "Open.md")
        });
    }

    /// You type `words` and move the note out yourself in another app.
    fn moves_it_out(&mut self, words: &str) {
        let tab = self.tab;
        let text = format!("{words}{SHARED}");
        self.app.edit_note(tab, 1, &text, Instant::now());
        rename(&self.team.grantee_folder, OPEN, "Open.md");
        wait_until(&mut self.app, "the tab follows", |app| {
            app.note(tab)
                .is_some_and(|note| note.relative_path() == "Open.md")
        });
        self.tries_to_save();
        self.settle();
    }

    /// An AI run that read `sources` writes `words` in the note at `path`.
    fn a_run_writes(&mut self, path: &str, sources: &[local_core::Source], words: &str) {
        self.engine.keep_file_here(path, sources).expect("marked");
        let text = format!("{}{SHARED}{words}\n", self.head);
        self.team.grantee_folder.write(path, text.as_bytes());
    }

    /// `words` reach nobody new until you say yes.
    fn waits_and_goes_with_a_yes(&mut self, words: &str) {
        let case = format!("ID {}", !self.head.is_empty());
        self.settle();
        self.settle();
        assert!(!self.outsider_reads(words), "{case}: unasked");
        let sync = &mut self.team.grantee_sync;
        let held = sync.held();
        assert_eq!(held.len(), 1, "{case}: it asks");
        sync.resolve_held(held[0].0, HeldChoice::KeepMine)
            .expect("yes");
        self.settle();
        assert!(self.outsider_reads(words), "{case}: you said yes");
        assert_eq!(self.team.grantee_sync.status().held, 0, "{case}");
    }

    fn outsider_reads(&self, words: &str) -> bool {
        let files = self.team.outsider_folder.files();
        files
            .values()
            .any(|bytes| String::from_utf8_lossy(bytes).contains(words))
    }

    fn tries_to_save(&mut self) {
        let tab = self.tab;
        self.app.save_note_now(tab);
        wait_until(&mut self.app, "the save ends", |app| {
            app.note(tab)
                .is_none_or(|note| !note.is_unsaved() || note.is_deleted())
        });
    }
}

/// You type in a restricted note while its owner moves it to where everyone
/// reads. What you typed waits for your answer, as it was meant for the
/// folder's readers.
fn typed_while_shared(edits: bool) {
    let mut out = Vec::new();
    for head in ["", ID] {
        let case = format!("edits {edits}, ID {}", !head.is_empty());
        let mut desk = Colleague::new(head);
        let tab = desk.tab;
        let words = format!("mine {SHARED}");
        desk.app.edit_note(tab, 1, &words, Instant::now());
        desk.owner_shares_it(edits);
        let held = desk.team.grantee_sync.status().held > 0;
        wait_until(&mut desk.app, "the window sees the move", |app| {
            app.note(tab)
                .is_some_and(|note| note.relative_path() == "Open.md" || note.is_deleted() || held)
        });
        // The document of the shared note doesn't get the words either.
        desk.bridge.open("Open.md");
        desk.bridge.serve(&mut desk.team.grantee_sync);
        assert!(edits || desk.bridge.is_ready("Open.md"), "{case}");
        assert!(desk.app.take_note_document(tab, &words).is_none(), "{case}");
        desk.tries_to_save();
        desk.settle();
        desk.settle();
        if desk.outsider_reads("mine") {
            out.push(case);
            continue;
        }
        let note = desk.app.note(tab).expect("the tab stays");
        assert!(note.text().contains("mine"), "{case}: the window has them");
        // It asks, or the window offers to write the note back where it was,
        // when no file went along.
        assert_eq!(note.is_deleted(), edits && head.is_empty(), "{case}");
        let held = desk.team.grantee_sync.held();
        assert_eq!(held.len(), usize::from(!note.is_deleted()), "{case}");
        let Some((rid, _)) = held.into_iter().next() else {
            continue;
        };
        // The window says so too, unlike for what an AI run read.
        assert!(!desk.team.grantee_sync.held_for_a_run(&rid), "{case}");
        let sync = &mut desk.team.grantee_sync;
        sync.resolve_held(rid, HeldChoice::KeepMine).expect("yes");
        desk.settle();
        assert!(desk.outsider_reads("mine"), "{case}: you said yes");
        assert_eq!(desk.team.grantee_sync.status().held, 0, "{case}");
    }
    assert_eq!(out, [""; 0], "they went out unasked");
}

#[test]
fn unsaved_words_wait_when_the_note_moves_to_more_people() {
    typed_while_shared(false);
}

#[test]
fn unsaved_words_wait_when_the_note_moves_to_more_people_with_an_edit() {
    typed_while_shared(true);
}

/// You edit a restricted note in another app while its owner edits it too and
/// moves it to where everyone reads. A yes sends your version to the note's
/// new place and doesn't bring the note back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_waits_where_its_owner_moved_the_note() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    let note = |end: &str| format!("{ID}{SHARED}{end}\n");
    team.folder.write(OPEN, note("").as_bytes());
    team.settle().await;
    team.restrict(Level::Write).await;
    team.settle().await;
    team.grantee_folder.write(OPEN, note("mine").as_bytes());
    team.folder.write(OPEN, note("owner").as_bytes());
    rename(&team.folder, OPEN, "Open.md");
    owner_rounds(&mut team, 1).await;
    let asked = team.sync.moves_for_review().to_vec();
    assert_eq!(asked.len(), 1, "the owner is asked");
    team.sync.confirm_move_as_asked(asked[0].rid);
    team.settle().await;

    let shared = |team: &Team| read(&team.outsider_folder, "Open.md");
    assert_eq!(shared(&team), Some(note("owner")));
    let held = team.grantee_sync.held();
    assert_eq!(held.len(), 1, "it asks");
    assert_eq!(held[0].1, "Open.md");
    let sync = &mut team.grantee_sync;
    sync.resolve_held(held[0].0, HeldChoice::KeepMine)
        .expect("yes");
    team.settle().await;
    team.settle().await;
    assert_eq!(shared(&team), Some(note("mine")));
    assert_eq!(read(&team.folder, "Open.md"), Some(note("mine")));
    assert_eq!(read(&team.folder, OPEN), None);
}

/// You type in a restricted note and move it out yourself in another app.
/// Your answer about the move covers what you typed.
#[test]
fn one_answer_covers_a_note_you_move_out_and_its_unsaved_words() {
    let mut desk = Colleague::new(ID);
    let tab = desk.tab;
    let words = format!("mine {SHARED}");
    desk.app.edit_note(tab, 1, &words, Instant::now());
    rename(&desk.team.grantee_folder, OPEN, "Open.md");
    wait_until(&mut desk.app, "the tab follows", |app| {
        app.note(tab)
            .is_some_and(|note| note.relative_path() == "Open.md")
    });
    desk.tries_to_save();
    desk.settle();
    assert!(!desk.outsider_reads("Plan\n\nFriday"), "it waits");
    let asked = desk.team.grantee_sync.moves_for_review().to_vec();
    assert_eq!(asked.len(), 1, "one question");
    assert_eq!(desk.team.grantee_sync.status().held, 0, "and no other");
    desk.team.grantee_sync.confirm_move_as_asked(asked[0].rid);
    desk.settle();
    assert!(desk.outsider_reads("mine"), "you said yes");
    assert_eq!(desk.team.grantee_sync.moves_for_review().len(), 0);
    // What you type there from now on is for everyone.
    desk.bridge.set_served(false);
    let words = format!("more {words}");
    desk.app.edit_note(tab, 2, &words, Instant::now());
    desk.tries_to_save();
    desk.settle();
    assert!(desk.outsider_reads("more mine"));
}

/// You said yes to a note you moved out, with what you typed. What an AI run
/// that read the folder writes there later asks again.
#[test]
fn a_yes_for_typed_words_leaves_out_what_a_run_writes_later() {
    let mut desk = Colleague::new(ID);
    let sources = desk.engine.sources_of(OPEN);
    desk.moves_it_out("mine ");
    let asked = desk.team.grantee_sync.moves_for_review().to_vec();
    desk.team.grantee_sync.confirm_move_as_asked(asked[0].rid);
    desk.settle();
    assert!(desk.outsider_reads("mine"), "you said yes");
    desk.a_run_writes("Open.md", &sources, "a run read");
    desk.settle();
    assert!(!desk.outsider_reads("a run read"));
    assert_eq!(desk.team.grantee_sync.held().len(), 1, "it asks");
}

/// A colleague moves the note to where more people read, and you rename it
/// with words you haven't saved. They wait under the new name.
#[test]
fn unsaved_words_wait_when_you_rename_the_note() {
    for head in ["", ID] {
        let mut desk = Colleague::new(head);
        desk.follows_with("mine ");
        desk.app.rename_note(desk.tab, "Else");
        let note = desk.app.note(desk.tab).expect("the note");
        assert_eq!(note.relative_path(), "Else.md");
        desk.waits_and_goes_with_a_yes("mine");
    }
}

/// The same, but you quit right after the save and rename the file in
/// another app.
#[test]
fn unsaved_words_wait_when_the_file_is_renamed_while_noura_is_closed() {
    for head in ["", ID] {
        let mut desk = Colleague::new(head);
        desk.follows_with("mine ");
        desk.tries_to_save();
        rename(&desk.team.grantee_folder, "Open.md", "Else.md");
        desk.waits_and_goes_with_a_yes("mine");
    }
}

/// Sync hasn't looked at the saved words yet. The note's document doesn't
/// get them, and the window says that the file waits, though an AI run wrote
/// in it too.
#[test]
fn saved_words_that_wait_stay_out_of_the_document() {
    let mut desk = Colleague::new(ID);
    let sources = desk.engine.sources_of(OPEN);
    desk.follows_with("mine ");
    desk.tries_to_save();
    desk.bridge.open("Open.md");
    desk.bridge.serve(&mut desk.team.grantee_sync);
    assert!(!desk.bridge.is_ready("Open.md"));
    let marked = desk.engine.keep_file_here("Open.md", &sources);
    marked.expect("marked");
    desk.settle();
    let held = desk.team.grantee_sync.held();
    assert_eq!(held.len(), 1);
    assert!(!desk.team.grantee_sync.held_for_a_run(&held[0].0));
    assert!(!desk.outsider_reads("mine"));
}

/// The folder becomes restricted while a question about two versions is
/// open, and you type on. What you typed since is for the folder's readers.
#[test]
fn words_typed_once_the_folder_is_restricted_wait() {
    let mut desk = Colleague::before_restricting(ID);
    let tab = desk.tab;
    // No document of the note comes to merge the two versions.
    desk.bridge.set_served(false);
    let typed = |words: &str| format!("{words}# Plan\n\nFriday\n");
    desk.app.edit_note(tab, 1, &typed("early "), Instant::now());
    let theirs = format!("{ID}{}", typed("theirs "));
    desk.team.folder.write(OPEN, theirs.as_bytes());
    desk.settle();
    desk.app.save_note_now(tab);
    wait_until(&mut desk.app, "the question", |app| {
        app.note(tab).is_some_and(|note| note.conflict().is_some())
    });
    desk.restrict();
    let note = desk.app.note(tab).expect("the note");
    assert!(note.conflict().is_some());
    desk.app
        .edit_note(tab, 2, &typed("secret early "), Instant::now());
    desk.owner_shares_it(false);
    wait_until(&mut desk.app, "the tab follows", |app| {
        app.note(tab)
            .is_some_and(|note| note.relative_path() == "Open.md")
    });
    desk.app.choose_version(tab, app_core::ConflictChoice::Mine);
    desk.app.confirm_version(tab);
    let note = desk.app.note(tab).expect("the note");
    assert!(note.conflict().is_none(), "you picked yours");
    desk.waits_and_goes_with_a_yes("secret");
}

/// A run's text is in a note you moved out. Move moves it, once.
#[test]
fn a_yes_moves_a_note_that_a_run_wrote_in() {
    let mut desk = Colleague::new(ID);
    let sources = desk.engine.sources_of(OPEN);
    rename(&desk.team.grantee_folder, OPEN, "Open.md");
    desk.a_run_writes("Open.md", &sources, "a run read");
    desk.settle();
    assert!(!desk.outsider_reads("a run read"), "it waits");
    let asked = desk.team.grantee_sync.moves_for_review().to_vec();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].people, 1);
    desk.team.grantee_sync.confirm_move_as_asked(asked[0].rid);
    desk.settle();
    assert!(desk.outsider_reads("a run read"), "you said yes");
    assert_eq!(desk.team.grantee_sync.moves_for_review().len(), 0);
    assert_eq!(desk.team.grantee_sync.status().held, 0);
    // A later run asks again.
    desk.a_run_writes("Open.md", &sources, "another run");
    desk.settle();
    assert!(!desk.outsider_reads("another run"));
}

/// The same, but the run read another restricted folder after the question
/// came up. Your yes doesn't cover that, so it asks again.
#[test]
fn a_yes_leaves_out_what_a_run_read_after_the_question() {
    let mut desk = Colleague::new(ID);
    rename(&desk.team.grantee_folder, OPEN, "Open.md");
    desk.settle();
    let asked = desk.team.grantee_sync.moves_for_review().to_vec();
    let mut other = desk.engine.sources_of("Open.md");
    other[0].domain = "2".repeat(32);
    desk.a_run_writes("Open.md", &other, "a run read");
    desk.team.grantee_sync.confirm_move_as_asked(asked[0].rid);
    desk.settle();
    assert!(!desk.outsider_reads("a run read"));
    assert_eq!(desk.team.grantee_sync.moves_for_review().len(), 1);
    desk.team.grantee_sync.confirm_move_as_asked(asked[0].rid);
    desk.settle();
    assert!(desk.outsider_reads("a run read"), "you said yes to both");
}

impl Colleague {
    /// The owner restricts `folder` to the colleague and the outsider, so
    /// the outsider reads it and not the note's own folder.
    fn restrict_for_the_outsider(&mut self, folder: &str) -> Id {
        let team = &mut self.team;
        let access = [&team.grantee, &team.outsider].map(|who| Access {
            account: who.credentials.account,
            level: Level::Write,
        });
        team.folder.write(&format!("{folder}/Other.md"), b"other\n");
        self.runtime.block_on(team.settle());
        let restricted = team
            .sync
            .restrict_folder(&mut team.owner.service, folder, &access);
        let domain = self.runtime.block_on(restricted).expect("restricted");
        self.settle();
        domain
    }

    fn domain_of(&self, path: &str) -> Option<Id> {
        let sync = &self.team.grantee_sync;
        sync.object_domain(&sync.rid_at(path).expect("mapped"))
    }
}

/// A colleague moves the note to where everyone reads, your tab goes along
/// with unsaved words, and you drag it into a folder that someone reads who
/// can't read the first one. Sync hasn't looked in between.
#[test]
fn unsaved_words_wait_when_you_drag_the_note_into_another_folder() {
    let mut desk = Colleague::new(ID);
    let domain = desk.restrict_for_the_outsider("Team");
    desk.follows_with("mine ");
    desk.app.move_into("Open.md", "Team");
    let note = desk.app.note(desk.tab).expect("the note");
    assert_eq!(note.relative_path(), "Team/Open.md");
    desk.settle();
    desk.settle();
    assert!(!desk.outsider_reads("mine"), "unasked");
    let asked = desk.team.grantee_sync.moves_for_review().to_vec();
    assert_eq!(asked.len(), 1, "it asks");
    assert_eq!(
        asked[0].people, 1,
        "the outsider can't read the first folder"
    );
    desk.team.grantee_sync.confirm_move_as_asked(asked[0].rid);
    desk.settle();
    assert!(desk.outsider_reads("mine"), "you said yes");
    assert_eq!(desk.domain_of("Team/Open.md"), Some(domain));
    assert_eq!(desk.team.grantee_sync.moves_for_review().len(), 0);
    assert_eq!(desk.team.grantee_sync.status().held, 0);
}

/// The same, once the words already wait. Your yes sends them to the
/// readers of the folder the note is in now, and to nobody else.
#[test]
fn a_yes_for_a_waiting_note_goes_to_the_folder_it_is_in() {
    let mut desk = Colleague::new(ID);
    let domain = desk.restrict_for_the_outsider("Team");
    desk.follows_with("mine ");
    desk.tries_to_save();
    desk.settle();
    assert_eq!(desk.team.grantee_sync.held().len(), 1, "it asks");
    desk.app.move_into("Open.md", "Team");
    desk.waits_and_goes_with_a_yes("mine");
    assert_eq!(desk.domain_of("Team/Open.md"), Some(domain));
}

/// "Sync anyway" was on the screen when a run wrote in the note, or when
/// the note went into another folder. A click on that question sends
/// nothing, and the next one does.
#[test]
fn sync_anyway_covers_only_what_the_screen_showed() {
    for how in ["a run writes", "a drag"] {
        let mut desk = Colleague::new(ID);
        desk.restrict_for_the_outsider("Team");
        desk.follows_with("mine ");
        desk.tries_to_save();
        desk.settle();
        let rid = desk.team.grantee_sync.held()[0].0;
        let shown = desk.team.grantee_sync.held_shown(&rid);
        if how == "a drag" {
            desk.app.move_into("Open.md", "Team");
            desk.settle();
        } else {
            let mut other = desk.engine.sources_of("Pay/.noura-domain");
            other[0].domain = "2".repeat(32);
            desk.a_run_writes("Open.md", &other, "a run read, mine");
        }
        let sync = &mut desk.team.grantee_sync;
        sync.resolve_shown(rid, HeldChoice::KeepMine, &shown)
            .expect("no yes to that");
        desk.settle();
        assert!(!desk.outsider_reads("mine"), "{how}: you didn't see that");
        let sync = &mut desk.team.grantee_sync;
        assert_eq!(sync.held().len(), 1, "{how}: it still asks");
        let shown = sync.held_shown(&rid);
        sync.resolve_shown(rid, HeldChoice::KeepMine, &shown)
            .expect("yes");
        desk.settle();
        assert!(desk.outsider_reads("mine"), "{how}: you said yes");
    }
}

/// How a second file of a note comes to be.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Copied {
    /// Duplicate, in Noura.
    Duplicate,
    /// Another app copies the bytes.
    Outside,
    /// A file dropped on Noura from its own folder.
    Dropped,
}

/// Makes a second file of `Open.md`, with an ID of its own when it has one,
/// so sync takes it for another note. Returns its path.
fn copy_the_note(desk: &mut Colleague, how: Copied) -> String {
    match how {
        Copied::Duplicate => {
            desk.app.duplicate("Open.md");
            "Open 1.md".into()
        }
        Copied::Outside => {
            let bytes = read(&desk.team.grantee_folder, "Open.md").expect("the note");
            desk.team.grantee_folder.write("Twin.md", bytes.as_bytes());
            "Twin.md".into()
        }
        Copied::Dropped => {
            let folder = desk.team.grantee_folder.dir.path();
            let source = folder.join("Open.md");
            std::fs::create_dir_all(folder.join("Else")).expect("a folder");
            let done = desk.engine.import_external(&[source], "Else");
            assert_eq!(done.expect("copied").imported, ["Else/Open.md"]);
            "Else/Open.md".into()
        }
    }
}

/// Words that wait go into a second file while the first stays in place.
/// Both wait, and a yes for one says nothing about the other.
fn a_copy_waits(how: Copied, looked: bool) {
    for head in ["", ID] {
        // Two files with one ID both stay out of sync until you mend that.
        if how == Copied::Outside && !head.is_empty() {
            continue;
        }
        let case = format!("{how:?}, looked {looked}, ID {}", !head.is_empty());
        let mut desk = Colleague::new(head);
        desk.follows_with("mine ");
        desk.tries_to_save();
        if looked {
            desk.settle();
        }
        let copy = copy_the_note(&mut desk, how);
        desk.settle();
        desk.settle();
        assert!(!desk.outsider_reads("mine"), "{case}: unasked");
        let sync = &mut desk.team.grantee_sync;
        let held = sync.held();
        assert_eq!(held.len(), 2, "{case}: both ask");
        assert!(held.iter().all(|(rid, _)| !sync.held_for_a_run(rid)));
        let (rid, _) = held.iter().find(|(_, path)| *path == copy).expect("it");
        sync.resolve_held(*rid, HeldChoice::KeepMine).expect("yes");
        desk.settle();
        assert!(read(&desk.team.outsider_folder, &copy).is_some(), "{case}");
        let first = read(&desk.team.outsider_folder, "Open.md");
        assert!(!first.unwrap_or_default().contains("mine"), "{case}");
        assert_eq!(desk.team.grantee_sync.held().len(), 1, "{case}");
    }
}

#[test]
fn a_duplicate_of_a_waiting_note_waits() {
    a_copy_waits(Copied::Duplicate, false);
    a_copy_waits(Copied::Duplicate, true);
}

#[test]
fn another_apps_copy_of_a_waiting_note_waits() {
    a_copy_waits(Copied::Outside, false);
    a_copy_waits(Copied::Outside, true);
}

#[test]
fn a_dropped_copy_of_a_waiting_note_waits() {
    a_copy_waits(Copied::Dropped, false);
    a_copy_waits(Copied::Dropped, true);
}

/// You move a restricted note out, and a second file of it comes to be while
/// the move waits for your answer.
#[test]
fn a_copy_of_a_note_whose_move_waits_does_too() {
    for how in [Copied::Duplicate, Copied::Outside, Copied::Dropped] {
        for looked in [false, true] {
            let head = if how == Copied::Outside { "" } else { ID };
            let case = format!("{how:?}, looked {looked}");
            let mut desk = Colleague::new(head);
            let text = format!("{head}mine {SHARED}");
            let folder = &desk.team.grantee_folder;
            folder.write(OPEN, text.as_bytes());
            rename(folder, OPEN, "Open.md");
            if looked {
                desk.settle();
            }
            copy_the_note(&mut desk, how);
            desk.settle();
            desk.settle();
            assert!(!desk.outsider_reads("mine"), "{case}: unasked");
            assert_eq!(desk.team.grantee_sync.held().len(), 1, "{case}");
            let moves = desk.team.grantee_sync.moves_for_review().len();
            assert_eq!(moves, 1, "{case}");
        }
    }
}

/// An AI run that read the folder writes in a shared note, and the file
/// moves, gets another name or a second file before sync looks.
#[test]
fn what_a_run_wrote_waits_wherever_its_file_goes() {
    for how in ["rename", "outside", "drag", "duplicate"] {
        for head in ["", ID] {
            let case = format!("{how}, ID {}", !head.is_empty());
            let mut desk = Colleague::new(ID);
            let sources = desk.engine.sources_of(OPEN);
            desk.team.grantee_folder.write("Free.md", b"free\n");
            desk.restrict_for_the_outsider("Team");
            let other = head.replace("s1t3", "s1t4");
            let text = format!("{other}a run read\n");
            desk.engine
                .keep_file_here("Free.md", &sources)
                .expect("marked");
            desk.team.grantee_folder.write("Free.md", text.as_bytes());
            // What a run writes goes through Noura, which notes the file.
            desk.engine
                .keep_file_here("Free.md", &sources)
                .expect("marked");
            match how {
                "rename" => desk.engine.move_file("Free.md", "Else.md").unwrap(),
                "outside" => rename(&desk.team.grantee_folder, "Free.md", "Else.md"),
                "drag" => desk.engine.move_file("Free.md", "Team/Free.md").unwrap(),
                _ => desk.engine.copy_file("Free.md", "Free 1.md").unwrap(),
            }
            desk.settle();
            desk.settle();
            assert!(!desk.outsider_reads("a run read"), "{case}: unasked");
            let sync = &desk.team.grantee_sync;
            let asks = sync.held().len() + sync.moves_for_review().len();
            assert_eq!(asks, if how == "duplicate" { 2 } else { 1 }, "{case}");
        }
    }
}

/// What waits in a file that you delete and put back.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Waits {
    /// Words you typed in the folder.
    Typed,
    /// What an AI run that read the folder wrote.
    Run,
    /// A note you moved out of the folder yourself.
    Moved,
    /// A second file of such a note.
    Copy,
}

/// How a file goes away and comes back.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Away {
    /// Another app moves it out of the workspace and back.
    Out,
    /// The same, on a drive without file IDs.
    NoIds,
    /// It comes back as another file, as from a backup.
    Backup,
    /// "Move to Trash" is your answer.
    Answered,
    /// You move it to the trash in Noura, and undo that once sync looked.
    Undone,
    /// You undo it before sync looked.
    UndoneAtOnce,
}

/// A file that waits for your answer goes away, sync looks, and the file
/// comes back at `back`, or in its place when you undo. It waits again, and
/// goes out with your yes.
fn comes_back(waits: Waits, away: Away, head: &'static str, back: &str) {
    let case = format!("{waits:?}, {away:?}, ID {}, {back}", !head.is_empty());
    let mut desk = Colleague::new(head);
    if away == Away::NoIds {
        desk.engine
            .stand_in_file_ids(Some(local_core::StandIn::Never));
        desk.settle();
    }
    let sources = desk.engine.sources_of(OPEN);
    match waits {
        Waits::Typed => {
            desk.follows_with("mine ");
            desk.tries_to_save();
        }
        Waits::Run => {
            desk.owner_shares_it(false);
            desk.a_run_writes("Open.md", &sources, "mine");
            desk.engine
                .keep_file_here("Open.md", &sources)
                .expect("marked");
        }
        Waits::Moved | Waits::Copy => {
            let text = format!("{head}mine {SHARED}");
            let folder = &desk.team.grantee_folder;
            folder.write(OPEN, text.as_bytes());
            rename(folder, OPEN, "Open.md");
        }
    }
    desk.settle();
    let mut at = match waits {
        // Two files with one ID don't sync, and Noura gives its copy another.
        Waits::Copy if head.is_empty() => copy_the_note(&mut desk, Copied::Outside),
        Waits::Copy => copy_the_note(&mut desk, Copied::Duplicate),
        _ => "Open.md".into(),
    };
    desk.settle();
    if away == Away::Answered {
        // Without an ID, either of the two files may ask as the copy.
        at = desk.team.grantee_sync.held()[0].1.clone();
    }
    let undone = matches!(away, Away::Undone | Away::UndoneAtOnce);
    let back = if undone { at.as_str() } else { back };
    let root = desk.team.grantee_folder.dir.path().to_owned();
    // Without its file ID, only what it holds in the end tells.
    if matches!(away, Away::NoIds | Away::Backup) {
        let text = std::fs::read_to_string(root.join(&at)).expect("the file");
        let text = format!("{text}another app adds this\n");
        std::fs::write(root.join(&at), text).expect("edited");
        desk.settle();
    }
    let trash = tempfile::tempdir().expect("a trash");
    let gone = trash.path().join("gone.md");
    let held = |desk: &Colleague| {
        let held = desk.team.grantee_sync.held();
        held.into_iter().find(|(_, path)| *path == at)
    };
    if away == Away::Answered {
        std::fs::copy(root.join(&at), &gone).expect("kept");
        let (rid, _) = held(&desk).unwrap_or_else(|| panic!("{case}: it asks"));
        let sync = &mut desk.team.grantee_sync;
        sync.resolve_held(rid, HeldChoice::KeepLive).expect("no");
    } else if undone {
        desk.app.trash(&at);
        assert!(!root.join(&at).exists(), "{case}: in the trash");
    } else {
        std::fs::rename(root.join(&at), &gone).expect("gone");
    }
    if away != Away::UndoneAtOnce {
        desk.settle();
        desk.settle();
    }
    if undone {
        assert!(desk.app.notice_undoes(), "{case}: the notice offers Undo");
        desk.app.undo_notice();
        wait_until(&mut desk.app, "the file comes back", |_| {
            root.join(&at).exists()
        });
    } else if !root.join(back).exists() {
        match away {
            Away::Out | Away::NoIds => std::fs::rename(&gone, root.join(back)),
            _ => std::fs::copy(&gone, root.join(back)).map(|_| ()),
        }
        .expect("back");
    } else {
        // The shared note itself came back to its place.
        std::fs::copy(&gone, root.join(back)).expect("back");
    }
    desk.settle();
    desk.settle();
    assert!(!desk.outsider_reads("mine"), "{case}: unasked");
    // The synced version is back too, and two files with one ID don't sync:
    // the one from the trash asks once it's the only one.
    let twice = desk
        .team
        .grantee_sync
        .status()
        .skipped
        .iter()
        .any(|line| line.path == back && line.why == SkipWhy::IdentityConflict);
    assert_eq!(
        twice,
        away == Away::Answered && waits != Waits::Copy && !head.is_empty() && back != at,
        "{case}: {:?}",
        desk.team.grantee_sync.status().skipped
    );
    if twice {
        std::fs::remove_file(root.join(&at)).expect("removed");
        desk.settle();
        desk.settle();
        assert!(!desk.outsider_reads("mine"), "{case}: unasked");
    }
    let sync = &mut desk.team.grantee_sync;
    let asks = sync.held().into_iter().find(|(_, path)| path == back);
    let moves = sync.moves_for_review().to_vec();
    let moves = moves.into_iter().find(|review| review.path == back);
    assert!(asks.is_some() != moves.is_some(), "{case}: it asks once");
    if let Some((rid, _)) = asks {
        sync.resolve_held(rid, HeldChoice::KeepMine).expect("yes");
    } else if let Some(review) = moves {
        sync.confirm_move_as_asked(review.rid);
    }
    desk.settle();
    assert!(desk.outsider_reads("mine"), "{case}: you said yes");
}

/// Another app edits a note you moved out, or a copy of it, twice. A backup
/// of the text in between waits too.
#[test]
fn a_backup_of_a_waiting_file_waits_as_well() {
    for copy in [false, true] {
        let mut desk = Colleague::new("");
        let folder = &desk.team.grantee_folder;
        folder.write(OPEN, format!("mine {SHARED}").as_bytes());
        rename(folder, OPEN, "Open.md");
        desk.settle();
        let mut at = "Open.md".to_owned();
        if copy {
            at = copy_the_note(&mut desk, Copied::Outside);
            desk.settle();
        }
        for text in ["mine, once\n", "mine, twice\n"] {
            desk.team.grantee_folder.write(&at, text.as_bytes());
            desk.settle();
        }
        desk.team.grantee_folder.write("Back.md", b"mine, once\n");
        desk.settle();
        desk.settle();
        assert!(!desk.outsider_reads("mine"), "copy {copy}: unasked");
        let held = desk.team.grantee_sync.held();
        let asks = held.iter().any(|(_, path)| path == "Back.md");
        assert!(asks, "copy {copy}: it asks");
    }
}

/// Every way a file of `waits` goes away and comes back, under its own name
/// and another one.
fn comes_back_every_way(waits: Waits) {
    for away in [Away::Out, Away::NoIds, Away::Backup, Away::Answered] {
        // The question about a move has no such answer.
        if waits == Waits::Moved && away == Away::Answered {
            continue;
        }
        for (head, back) in [("", "Else.md"), (ID, "Open.md")] {
            comes_back(waits, away, head, back);
        }
        // Your answer brings the synced version back, which has the same ID.
        if away == Away::Answered {
            comes_back(waits, away, "", "Open.md");
            comes_back(waits, away, ID, "Else.md");
        }
    }
}

#[test]
fn typed_words_wait_again_when_the_note_comes_back() {
    comes_back_every_way(Waits::Typed);
}

#[test]
fn a_runs_text_waits_again_when_the_file_comes_back() {
    comes_back_every_way(Waits::Run);
}

#[test]
fn a_moved_note_waits_again_when_it_comes_back() {
    comes_back_every_way(Waits::Moved);
}

#[test]
fn a_copy_waits_again_when_it_comes_back() {
    comes_back_every_way(Waits::Copy);
}

/// You move a file that waits to the trash and undo that. Its new file waits
/// for your answer as the old one did.
#[test]
fn a_waiting_file_waits_again_when_you_undo_its_move_to_the_trash() {
    for waits in [Waits::Typed, Waits::Run, Waits::Moved, Waits::Copy] {
        for away in [Away::Undone, Away::UndoneAtOnce] {
            for head in ["", ID] {
                comes_back(waits, away, head, "");
            }
        }
    }
}

/// You synced an AI run's text anyway. What later runs write there from the
/// same folder syncs, and text of another folder asks.
#[test]
fn sync_anyway_holds_for_later_runs_of_the_same_folder() {
    for outside in [false, true] {
        let mut desk = Colleague::new(ID);
        let pay = desk.engine.sources_of(OPEN);
        desk.restrict_for_the_outsider("Team");
        let mut asked = 0;
        let mut revision = None;
        let mut writes = |desk: &mut Colleague, sources: &[local_core::Source], words: &str| {
            let text = format!("{words}\n");
            if outside {
                desk.engine
                    .keep_file_here("AGENTS.md", sources)
                    .expect("marked");
                let folder = &desk.team.grantee_folder;
                folder.write("AGENTS.md", text.as_bytes());
                desk.engine
                    .keep_file_here("AGENTS.md", sources)
                    .expect("marked");
            } else {
                let written = desk.engine.apply_proposal_write(
                    "AGENTS.md",
                    &text,
                    revision.as_deref(),
                    sources,
                );
                revision = Some(written.expect("written").1.revision);
            }
            desk.settle();
            desk.settle();
            let sync = &mut desk.team.grantee_sync;
            if let Some((rid, _)) = sync.held().into_iter().next() {
                asked += 1;
                sync.resolve_held(rid, HeldChoice::KeepMine).expect("yes");
                desk.settle();
            }
            assert!(desk.outsider_reads(words), "outside {outside}: {words}");
            asked
        };
        for words in ["first", "second", "third"] {
            assert_eq!(writes(&mut desk, &pay, words), 1, "{outside}: {words}");
        }
        let mut other = pay.clone();
        other[0].domain = "2".repeat(32);
        let both = [pay.clone(), other].concat();
        assert_eq!(writes(&mut desk, &both, "fourth"), 2, "another folder");
        assert_eq!(writes(&mut desk, &both, "fifth"), 2, "and only once");
    }
}

/// The question about a move is on the screen, and the next look finds what
/// a run wrote meanwhile. A click on the old question doesn't cover it.
#[test]
fn a_click_covers_only_what_the_screen_showed() {
    let mut desk = Colleague::new(ID);
    let sources = desk.engine.sources_of(OPEN);
    rename(&desk.team.grantee_folder, OPEN, "Open.md");
    desk.settle();
    let shown = desk.team.grantee_sync.moves_for_review().to_vec();
    desk.a_run_writes("Open.md", &sources, "a run read");
    desk.team.grantee_sync.capture().expect("a look");
    let question = shown[0].shown.clone();
    desk.team.grantee_sync.confirm_move(shown[0].rid, question);
    desk.settle();
    assert!(!desk.outsider_reads("a run read"), "you didn't see that");
    let asked = desk.team.grantee_sync.moves_for_review().to_vec();
    assert_eq!(asked.len(), 1, "it asks again");
    desk.team.grantee_sync.confirm_move_as_asked(asked[0].rid);
    desk.settle();
    assert!(desk.outsider_reads("a run read"), "you said yes");
}

/// The list of typed words can't be read when Noura starts again. Your
/// changes wait, others' arrive, and sync goes on once it reads again or you
/// answered for the files that wait because of it. A file that waited
/// before then stops nothing.
#[test]
fn a_damaged_list_stops_sync_until_it_reads_or_you_answer() {
    for looked in [false, true] {
        for mended in [true, false] {
            let case = format!("mended {mended}, looked {looked}");
            let mut desk = Colleague::new(ID);
            desk.follows_with("mine ");
            desk.tries_to_save();
            if looked {
                desk.settle();
            }
            let folder = desk.team.grantee_folder.dir.path().to_owned();
            let list = folder.join(".noura/typed-words.json");
            let good = std::fs::read(&list).expect("the list");
            std::fs::write(&list, b"[{").expect("damaged");
            let data = desk.team.grantee_folder.app_data.path().to_owned();
            let engine =
                local_core::WorkspaceEngine::open_or_initialize_with_app_data(&folder, None, &data)
                    .expect("Noura starts again");
            desk.team = desk.team.grantee_on(Arc::new(engine));
            desk.team.folder.write("Later.md", b"later\n");
            let runtime = &desk.runtime;
            let grantee = &mut desk.team.grantee;
            let sync = &mut desk.team.grantee_sync;
            let owner = &mut desk.team.owner.service;
            let sent = runtime.block_on(desk.team.sync.round(owner, 0));
            assert_eq!(sent.expect("sent").pushed, 1, "{case}");
            for _ in 0..3 {
                let round = runtime.block_on(sync.round(&mut grantee.service, 0));
                if looked {
                    round.expect("sync goes on");
                    continue;
                }
                let says = round.expect_err("your changes wait").to_string();
                assert!(says.contains("Settings > Sync"), "{case}: {says}");
            }
            let later = folder.join("Later.md");
            assert!(later.exists(), "{case}: what others write arrives");
            if !looked {
                assert_eq!(std::fs::read(&list).unwrap(), b"[{", "{case}: kept");
            }
            if mended {
                std::fs::write(&list, &good).expect("mended");
            } else {
                let held = sync.held();
                assert_eq!(held.len(), 1, "{case}: it asks");
                sync.resolve_held(held[0].0, HeldChoice::KeepMine)
                    .expect("yes");
            }
            desk.settle();
            desk.settle();
            assert_eq!(desk.outsider_reads("mine"), !mended, "{case}");
            let held = desk.team.grantee_sync.held().len();
            assert_eq!(held, usize::from(mended), "{case}");
            if !mended {
                let mut files = std::fs::read_dir(folder.join(".noura")).unwrap();
                let kept = files.any(|file| {
                    std::fs::read(file.unwrap().path()).is_ok_and(|bytes| bytes == b"[{")
                });
                assert!(kept, "{case}: the damaged file is still there");
            }
        }
    }
}

/// The list is damaged, and your answer about the file it holds is the
/// trash. The words wait again when the file comes back.
#[test]
fn a_no_while_the_list_is_damaged_holds_too() {
    let mut desk = Colleague::new("");
    desk.follows_with("mine ");
    desk.tries_to_save();
    let folder = desk.team.grantee_folder.dir.path().to_owned();
    std::fs::write(folder.join(".noura/typed-words.json"), b"[{").expect("damaged");
    let data = desk.team.grantee_folder.app_data.path().to_owned();
    let engine =
        local_core::WorkspaceEngine::open_or_initialize_with_app_data(&folder, None, &data)
            .expect("Noura starts again");
    desk.team = desk.team.grantee_on(Arc::new(engine));
    let service = &mut desk.team.grantee.service;
    let sync = &mut desk.team.grantee_sync;
    assert!(desk.runtime.block_on(sync.round(service, 0)).is_err());
    let words = std::fs::read(folder.join("Open.md")).expect("your words");
    let held = sync.held();
    assert_eq!(held.len(), 1);
    sync.resolve_held(held[0].0, HeldChoice::KeepLive)
        .expect("no");
    desk.settle();
    desk.settle();
    std::fs::write(folder.join("Back.md"), words).expect("back");
    desk.settle();
    desk.settle();
    assert!(!desk.outsider_reads("mine"), "unasked");
    assert_eq!(desk.team.grantee_sync.held().len(), 1, "it asks");
}

/// An AI run's file and a note you moved out wait since earlier when the
/// list turns out damaged. They have nothing to do with it, so sync goes on
/// once you answered for the file it could no longer tell of, and they wait
/// on.
#[test]
fn a_damaged_list_waits_only_for_the_files_it_holds() {
    let mut desk = Colleague::new(ID);
    let sources = desk.engine.sources_of(OPEN);
    let folder = &desk.team.grantee_folder;
    folder.write("Pay/Out.md", b"moved out\n");
    desk.settle();
    rename(&desk.team.grantee_folder, "Pay/Out.md", "Out.md");
    desk.engine
        .keep_file_here("Run.md", &sources)
        .expect("marked");
    desk.team.grantee_folder.write("Run.md", b"a run read\n");
    desk.engine
        .keep_file_here("Run.md", &sources)
        .expect("marked");
    desk.settle();
    assert_eq!(desk.team.grantee_sync.held().len(), 1);
    assert_eq!(desk.team.grantee_sync.moves_for_review().len(), 1);
    desk.follows_with("mine ");
    desk.tries_to_save();
    let folder = desk.team.grantee_folder.dir.path().to_owned();
    std::fs::write(folder.join(".noura/typed-words.json"), b"[{").expect("damaged");
    let data = desk.team.grantee_folder.app_data.path().to_owned();
    let engine =
        local_core::WorkspaceEngine::open_or_initialize_with_app_data(&folder, None, &data)
            .expect("Noura starts again");
    desk.team = desk.team.grantee_on(Arc::new(engine));
    let runtime = &desk.runtime;
    let service = &mut desk.team.grantee.service;
    let sync = &mut desk.team.grantee_sync;
    assert!(runtime.block_on(sync.round(service, 0)).is_err(), "stops");
    let held = sync.held();
    let mine = held.iter().find(|(_, path)| path == "Open.md");
    sync.resolve_held(mine.expect("it asks").0, HeldChoice::KeepMine)
        .expect("yes");
    let round = runtime.block_on(sync.round(service, 0));
    round.expect("sync goes on");
    desk.settle();
    desk.settle();
    assert!(desk.outsider_reads("mine"), "you said yes");
    assert!(!desk.outsider_reads("a run read"), "it waits on");
    assert!(!desk.outsider_reads("moved out"), "it waits on");
    assert_eq!(desk.team.grantee_sync.held().len(), 1);
    assert_eq!(desk.team.grantee_sync.moves_for_review().len(), 1);
}

/// Someone who writes in the folder deletes the note and says it became the
/// one at `target`, which holds `text`. Your tab doesn't go there with your
/// words.
fn stays_when_deleted_for(target: &str, text: &str) {
    let mut desk = Colleague::new("");
    desk.team.folder.write(target, text.as_bytes());
    desk.settle();
    let tab = desk.tab;
    let words = format!("mine {SHARED}");
    desk.app.edit_note(tab, 1, &words, Instant::now());
    std::fs::remove_file(desk.team.folder.path(OPEN)).expect("deleted");
    let owner = &mut desk.team.sync;
    owner.sign_false_move(OPEN, target).expect("signed");
    desk.settle();
    wait_until(&mut desk.app, "the window sees the delete", |app| {
        let note = app.note(tab).expect("the tab stays");
        note.is_deleted() || note.relative_path() != OPEN
    });
    let note = desk.app.note(tab).expect("the note");
    assert_eq!(note.relative_path(), OPEN);
    assert_eq!(note.text(), words);
    let other = read(&desk.team.grantee_folder, target);
    assert_eq!(other.as_deref(), Some(text));
}

#[test]
fn a_false_move_takes_no_tab_to_another_note() {
    stays_when_deleted_for("Pay/Other.md", "# Other\n");
}

#[test]
fn a_false_move_takes_no_tab_to_where_more_people_read() {
    stays_when_deleted_for("Same.md", SHARED);
}

/// The connection drops after the server took your answer to a conflict,
/// with or without its receipt. The conflict stays settled, and takes no
/// second answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_answer_the_server_took_isnt_asked_again() {
    use std::sync::atomic::{AtomicBool, Ordering};
    for receipt in [true, false] {
        let mut pair = pair().await;
        pair.a.write("Ideas.md", b"# Ideas\n");
        rounds(&mut pair).await;
        pair.a.write("Ideas.md", b"# Ideas\nana\n");
        pair.b.write("Ideas.md", b"# Ideas\nben\n");
        pair.sync_a.capture().expect("signed");
        pair.sync_b.capture().expect("signed");
        rounds(&mut pair).await;
        let conflict = pair.sync_a.conflicts().pop().expect("a conflict");
        let rid = conflict.rid;
        let [first, second] = &conflict.branches[..] else {
            panic!("two branches");
        };
        pair.sync_a.choose(rid, first.key).expect("your answer");
        assert_eq!(pair.sync_a.conflicts(), []);
        let pushed = Arc::new(AtomicBool::new(false));
        let seen = pushed.clone();
        pair.proxy.lose(Box::new(move |method, path| {
            if method == "POST" && path.ends_with("/ops") {
                seen.store(true, Ordering::SeqCst);
                return !receipt;
            }
            path.contains("/pull") && seen.load(Ordering::SeqCst)
        }));
        for _ in 0..3 {
            // The rounds fail, since no pull comes back.
            let _ = pair.sync_a.round(&mut pair.service, 0).await;
            assert_eq!(pair.sync_a.conflicts(), [], "receipt {receipt}");
            assert!(pair.sync_a.choose(rid, second.key).is_err());
        }
        assert!(pushed.load(Ordering::SeqCst));
        if receipt {
            assert_eq!(pair.sync_a.status().pending, 0, "the server has it");
        }
        let settled = read(&pair.a, "Ideas.md");
        pair.proxy.honest();
        rounds(&mut pair).await;
        rounds(&mut pair).await;
        assert_eq!(pair.sync_a.status().pending, 0, "receipt {receipt}");
        assert_eq!(pair.sync_a.conflicts(), []);
        assert_eq!(pair.sync_b.conflicts(), []);
        assert_eq!(read(&pair.a, "Ideas.md"), settled);
        assert_eq!(read(&pair.b, "Ideas.md"), settled);
    }
}

/// The disk is full as the other half of a move to more people arrives, so
/// what you typed can't reach the file yet. Once there is room it's there,
/// and waits for your answer.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_typed_as_a_note_moves_out_on_a_full_disk_wait_for_your_answer() {
    use std::os::unix::fs::PermissionsExt;
    let (from, to) = Way::Out.paths();
    let server = Server::start().await;
    let (mut team, mut document, other_half) = Box::pin(half_moved(&server, Way::Out, false)).await;
    let folder = team.grantee_folder.path("Pay");
    let set = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(&folder, mode).expect("permissions");
    };
    set(0o500);
    type_at(&mut document, 0, "late ");
    let service = &mut team.grantee.service;
    for _ in 0..5 {
        let sent = team.grantee_sync.text_step(service).await.expect("a step");
        assert_eq!(sent, 0, "the old readers get nothing");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        read(&team.grantee_folder, from).as_deref(),
        Some("live # Plan\n"),
        "the file can't take it"
    );
    let handled = team.grantee_sync.on_frame(service, &other_half).await;
    println!("the full disk: {:?}", handled.err());
    set(0o700);
    for _ in 0..3 {
        team.settle().await;
        assert!(!outsiders_read(&team, "late"), "the outsider reads it");
    }
    assert_eq!(
        read(&team.grantee_folder, to).as_deref(),
        Some("late live # Plan\n")
    );
    assert_eq!(team.grantee_sync.status().held, 1, "one question");
}
