//! A round on a device that follows the engine's change events (seam 4,
//! sync-v2.md §28): an edit reaches the other device without either side
//! walking the workspace again, and anything the events can't vouch for
//! falls back to a walk.

use crate::sync_support;
use std::time::Duration;

use app_core::sync::workspace::WorkspaceSync;
use app_core::sync::workspace::text::Entered;
use collab_sandbox::SandboxDocument;
use editor_core::text_mode::{CollabDocument, Utf16Splice};
use sync_protocol::types::Id;
use sync_store::Backend;
use sync_support::{Folder, Pair, pair};

/// Tells `folder`'s engine that `paths` changed, as the native watcher does.
fn heard(folder: &Folder, paths: &[&str]) {
    let root = folder.engine.root().to_path_buf();
    folder
        .engine
        .inject_watch_event(paths.iter().map(|path| root.join(path)).collect());
    folder
        .engine
        .poll_external_changes(Duration::from_millis(1))
        .expect("the watcher reports");
}

/// Both devices follow their engines, and each took its first walk.
async fn following<B: Backend>(pair: &mut Pair<B>) {
    pair.sync_a.follow_changes();
    pair.sync_b.follow_changes();
    both(pair).await;
}

async fn both<B: Backend>(pair: &mut Pair<B>) {
    for _ in 0..2 {
        pair.sync_a.round(&mut pair.service, 0).await.expect("a");
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .expect("b");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_reaches_the_other_device_without_a_walk() {
    let mut pair = pair().await;
    following(&mut pair).await;
    let walks = (pair.sync_a.walks(), pair.sync_b.walks());
    pair.a.write("Plan.md", b"# Plan, edited\n");
    heard(&pair.a, &["Plan.md"]);
    both(&mut pair).await;
    assert_eq!(pair.b.files()["Plan.md"], b"# Plan, edited\n");
    assert_eq!((pair.sync_a.walks(), pair.sync_b.walks()), walks);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_round_with_no_news_walks_nothing() {
    let mut pair = pair().await;
    following(&mut pair).await;
    let walks = pair.sync_a.walks();
    both(&mut pair).await;
    assert_eq!(pair.sync_a.walks(), walks);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_deleted_file_and_a_new_one_each_take_a_walk() {
    let mut pair = pair().await;
    pair.a.write("Other.md", b"# Other\n");
    following(&mut pair).await;
    let walks = pair.sync_a.walks();
    std::fs::remove_file(pair.a.path("Other.md")).unwrap();
    heard(&pair.a, &["Other.md"]);
    both(&mut pair).await;
    assert!(!pair.b.files().contains_key("Other.md"));
    // A file that moved looks deleted until a walk finds it.
    assert_eq!(pair.sync_a.walks(), walks + 1);

    // The ignore rules decide on a new file, and only a walk applies them.
    pair.a.write("New.md", b"# New\n");
    heard(&pair.a, &["New.md"]);
    both(&mut pair).await;
    assert_eq!(pair.b.files()["New.md"], b"# New\n");
    assert_eq!(pair.sync_a.walks(), walks + 2);
}

/// A new file that waited for a page takes a walk once the page ends, with
/// no event left to name it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_that_waited_for_a_page_goes_out_without_the_periodic_walk() {
    let mut pair = pair().await;
    following(&mut pair).await;
    pair.a.write("New.md", b"# New\n");
    heard(&pair.a, &["New.md"]);
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("a round");
    pair.sync_b.kill_after_page();
    let killed = pair.sync_b.pull(&mut pair.desktop.service, 0).await;
    assert!(killed.is_err(), "the kill: {killed:?}");

    pair.sync_b = WorkspaceSync::open(
        pair.b.engine.clone(),
        pair.desktop.credentials.clone(),
        pair.desktop.secrets(),
        &pair.b.registry,
    )
    .expect("the journal opens");
    pair.sync_b.follow_changes();
    pair.sync_b
        .set_walk_every(Duration::from_secs(u64::MAX >> 8));
    pair.b.write("Mine.md", b"# Mine\n");
    pair.sync_b.capture().expect("a capture");
    both(&mut pair).await;
    both(&mut pair).await;
    both(&mut pair).await;
    assert_eq!(pair.a.files()["Mine.md"], b"# Mine\n");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_removed_folder_takes_a_walk() {
    let mut pair = pair().await;
    pair.a.write("Trip/One.md", b"# One\n");
    pair.a.write("Trip/Two.md", b"# Two\n");
    following(&mut pair).await;
    assert!(pair.b.files().contains_key("Trip/One.md"));
    std::fs::remove_dir_all(pair.a.path("Trip")).unwrap();
    heard(&pair.a, &["Trip"]);
    both(&mut pair).await;
    assert!(!pair.b.files().contains_key("Trip/One.md"));
    assert!(!pair.b.files().contains_key("Trip/Two.md"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_no_event_named_arrives_with_the_periodic_walk() {
    let mut pair = pair().await;
    following(&mut pair).await;
    pair.a.write("Plan.md", b"# Plan, unheard\n");
    both(&mut pair).await;
    assert_ne!(pair.b.files()["Plan.md"], b"# Plan, unheard\n");

    pair.sync_a.set_walk_every(Duration::ZERO);
    both(&mut pair).await;
    assert_eq!(pair.b.files()["Plan.md"], b"# Plan, unheard\n");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn events_lost_to_a_full_queue_take_a_walk() {
    let mut pair = pair().await;
    following(&mut pair).await;
    let walks = pair.sync_a.walks();
    pair.a.write("Plan.md", b"# Plan, in a burst\n");
    // More reports than the engine's event queue holds.
    for _ in 0..300 {
        heard(&pair.a, &["Plan.md"]);
    }
    both(&mut pair).await;
    assert_eq!(pair.b.files()["Plan.md"], b"# Plan, in a burst\n");
    assert_eq!(pair.sync_a.walks(), walks + 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_that_doesnt_follow_walks_each_round() {
    let mut pair = pair().await;
    let walks = pair.sync_a.walks();
    both(&mut pair).await;
    assert_eq!(pair.sync_a.walks(), walks + 2);
}

/// Sends `content` to `chat` on `folder`, as the app does.
fn say(folder: &Folder, chat: &str, content: &str) {
    let engine = &folder.engine;
    engine
        .append_chat_user_message(local_core::AppendChatUserMessageInput {
            chat_id: chat.to_owned(),
            run_id: local_core::new_object_id("orb-run"),
            content: content.to_owned(),
            epoch: None,
            expected_chat_revision: engine.read_chat(chat).unwrap().chat.revision,
        })
        .expect("a message");
}

/// Noura's own writes to a chat reach the other device with the next round,
/// not with the walk a minute later.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_message_goes_out_without_the_periodic_walk() {
    let mut pair = pair().await;
    following(&mut pair).await;
    for sync in [&mut pair.sync_a, &mut pair.sync_b] {
        sync.set_walk_every(Duration::from_secs(u64::MAX >> 8));
    }
    let chat = pair
        .a
        .engine
        .create_chat(local_core::CreateChatInput {
            title: "Beds".to_owned(),
            retention: None,
            retention_days: None,
        })
        .expect("a chat")
        .value
        .id;
    both(&mut pair).await;
    for message in ["First.", "Second."] {
        say(&pair.a, &chat, message);
        both(&mut pair).await;
        let read = pair.b.engine.read_chat(&chat).expect("the chat arrives");
        assert_eq!(read.messages.last().unwrap().content.trim(), message);
    }
}

/// A read indexes another app's new file before the watcher's report of it
/// is applied, and the platform then asks for a rescan in place of the
/// report. The rescan finds nothing new, so only the index named the file.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_file_that_a_read_found_first_goes_out_without_the_periodic_walk() {
    let mut pair = pair().await;
    following(&mut pair).await;
    pair.sync_a
        .set_walk_every(Duration::from_secs(u64::MAX >> 8));
    pair.a.write("New.md", b"# New\n");
    pair.a.engine.reconcile().expect("a read's walk");
    pair.a.engine.inject_watch_rescan_request();
    pair.a
        .engine
        .poll_external_changes(Duration::from_millis(1))
        .expect("the watcher reports");
    both(&mut pair).await;
    assert_eq!(pair.b.files()["New.md"], b"# New\n");
}

/// Both devices follow their engines and hold Plan.md in their editors.
/// Returns the note and both documents.
async fn typing<B: Backend>(pair: &mut Pair<B>) -> (Id, SandboxDocument, SandboxDocument) {
    following(pair).await;
    let (entered, mine) = pair.sync_a.open_text("Plan.md").expect("a opens it");
    assert_eq!(entered, Entered::Yes);
    both(pair).await;
    let (entered, theirs) = pair.sync_b.open_text("Plan.md").expect("b opens it");
    assert_eq!(entered, Entered::Yes);
    both(pair).await;
    let rid = pair.sync_a.rid_at("Plan.md").expect("the note");
    (rid, mine.expect("a document"), theirs.expect("a document"))
}

/// Types `text` at the end of the note's first line, whose length is `at`.
fn type_at(document: &mut SandboxDocument, at: usize, text: &str) {
    let splice = Utf16Splice {
        start: at,
        removed: 0,
        inserted: text.to_owned(),
    };
    document.edit(vec![splice], true);
}

/// Types in b's editor and brings the words to the server.
async fn they_type<B: Backend>(
    pair: &mut Pair<B>,
    theirs: &mut SandboxDocument,
    at: usize,
    text: &str,
) {
    type_at(theirs, at, text);
    for _ in 0..2 {
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .expect("their words go out");
    }
}

/// The note is one file at Moved.md on both devices, with `text`, and
/// nobody is asked anything.
async fn moved_whole<B: Backend>(pair: &mut Pair<B>, rid: Id, text: &str) {
    for _ in 0..2 {
        both(pair).await;
    }
    assert_eq!(pair.sync_a.rid_at("Moved.md"), Some(rid), "the same note");
    for folder in [&pair.a, &pair.b] {
        let files = folder.files();
        assert!(!files.contains_key("Plan.md"), "the old name came back");
        assert_eq!(String::from_utf8_lossy(&files["Moved.md"]), text);
    }
    assert_eq!(pair.sync_a.status().conflicts, 0);
    assert_eq!(pair.sync_b.status().conflicts, 0);
}

/// You rename a note, and someone's words arrive before any report of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_that_arrive_before_a_rename_is_noticed_go_to_its_new_name() {
    let mut pair = pair().await;
    let (rid, _mine, mut theirs) = typing(&mut pair).await;
    std::fs::rename(pair.a.path("Plan.md"), pair.a.path("Moved.md")).unwrap();
    they_type(&mut pair, &mut theirs, 6, " one").await;
    moved_whole(&mut pair, rid, "# Plan one\n").await;
}

/// Sync's own write names the note as changed. You rename the note before
/// the next look, and the report of the new name isn't there yet.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_renamed_after_sync_wrote_it_stays_one_note() {
    let mut pair = pair().await;
    let (rid, _mine, mut theirs) = typing(&mut pair).await;
    they_type(&mut pair, &mut theirs, 6, " one").await;
    pair.sync_a.round(&mut pair.service, 0).await.expect("a");
    assert_eq!(pair.a.files()["Plan.md"], b"# Plan one\n");
    std::fs::rename(pair.a.path("Plan.md"), pair.a.path("Moved.md")).unwrap();
    pair.sync_a.capture().expect("a look");
    they_type(&mut pair, &mut theirs, 10, " two").await;
    moved_whole(&mut pair, rid, "# Plan one two\n").await;
}

/// Noura renames the note right after sync wrote someone's words into it,
/// before the journal recorded them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_renamed_as_sync_writes_it_stays_one_note() {
    let mut pair = pair().await;
    let (rid, _mine, mut theirs) = typing(&mut pair).await;
    they_type(&mut pair, &mut theirs, 6, " one").await;
    let engine = pair.a.engine.clone();
    WorkspaceSync::after_next_write(move || {
        engine.move_file("Plan.md", "Moved.md").expect("a rename");
    });
    // A round that ends early goes again, as in the app.
    let _ = pair.sync_a.round(&mut pair.service, 0).await;
    assert!(pair.a.files().contains_key("Moved.md"), "renamed");
    they_type(&mut pair, &mut theirs, 10, " two").await;
    moved_whole(&mut pair, rid, "# Plan one two\n").await;
}

/// The same when more words arrive before the next look at the files, as
/// they do while someone goes on typing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_renamed_as_sync_writes_it_takes_each_word_once() {
    let mut pair = pair().await;
    let (rid, _mine, mut theirs) = typing(&mut pair).await;
    they_type(&mut pair, &mut theirs, 6, " one").await;
    let engine = pair.a.engine.clone();
    WorkspaceSync::after_next_write(move || {
        engine.move_file("Plan.md", "Moved.md").expect("a rename");
    });
    let _ = pair.sync_a.pull(&mut pair.service, 0).await;
    assert!(pair.a.files().contains_key("Moved.md"), "renamed");
    they_type(&mut pair, &mut theirs, 10, " two").await;
    let _ = pair.sync_a.pull(&mut pair.service, 0).await;
    moved_whole(&mut pair, rid, "# Plan one two\n").await;
}

/// A delete that follows the words takes the note away on both devices. One
/// that lands as sync writes them didn't see them, so the note comes back
/// and asks.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_deleted_as_sync_writes_it_asks_and_one_deleted_later_goes_away() {
    for during in [true, false] {
        let mut pair = pair().await;
        let (_, _mine, mut theirs) = typing(&mut pair).await;
        they_type(&mut pair, &mut theirs, 6, " one").await;
        let path = pair.a.path("Plan.md");
        let delete = move || std::fs::remove_file(path).expect("a delete");
        if during {
            WorkspaceSync::after_next_write(delete);
            let _ = pair.sync_a.round(&mut pair.service, 0).await;
        } else {
            pair.sync_a.round(&mut pair.service, 0).await.expect("a");
            delete();
        }
        for _ in 0..3 {
            both(&mut pair).await;
        }
        let kept: Option<&[u8]> = during.then_some(b"# Plan one\n");
        for folder in [&pair.a, &pair.b] {
            let files = folder.files();
            let left = files.get("Plan.md").map(Vec::as_slice);
            assert_eq!(left, kept, "during: {during}");
        }
        assert_eq!(pair.sync_a.status().conflicts, usize::from(during));
    }
}
