//! What a failed write or a killed app leaves behind on a client
//! (sync-v2.md §15): a page counts only once its file changes reached disk,
//! and a restart picks up from what the journal and the files say.

use crate::sync_support;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use app_core::sync::invitations::InvitationBook;
use app_core::sync::workspace::text::Entered;
use app_core::sync::workspace::{SkipWhy, WorkspaceSync};
use editor_core::text_mode::{CollabDocument, Utf16Splice};
use sync_protocol::matching::MARKER;
use sync_protocol::records::{Access, Level, Role};
use sync_store::{Backend, Retention};
use sync_support::{
    Folder, Pair, Proxy, Server, approve, cut_off, first_desktop, invite_and_join, pair, pair_on,
    rounds,
};

#[cfg(unix)]
fn set_read_only(path: &std::path::Path, read_only: bool) {
    let mode = if read_only { 0o555 } else { 0o755 };
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// A write that fails in the middle of a page leaves the page to come back
/// whole: the file that failed still arrives, and so do the changes after
/// it, once the disk takes them.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_write_brings_the_whole_page_back() {
    let mut pair = pair().await;
    pair.a.write("Locked/Old.md", b"# Old\n");
    rounds(&mut pair).await;

    set_read_only(&pair.b.path("Locked"), true);
    pair.a.write("Another.md", b"# Another\n");
    pair.a.write("Locked/New.md", b"# New\n");
    pair.a.write("Plan.md", b"# Plan, edited\n");
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("a round");
    let failed = pair.sync_b.round(&mut pair.desktop.service, 0).await;
    assert!(failed.is_err(), "the page can't finish: {failed:?}");

    // Another try fails the same way, and costs nothing.
    let failed = pair.sync_b.round(&mut pair.desktop.service, 0).await;
    assert!(failed.is_err(), "the page still can't finish: {failed:?}");

    set_read_only(&pair.b.path("Locked"), false);
    rounds(&mut pair).await;
    assert_eq!(pair.b.files(), pair.a.files());
    assert_eq!(pair.b.files()["Locked/New.md"], b"# New\n");
    assert_eq!(pair.b.files()["Plan.md"], b"# Plan, edited\n");
    assert_eq!(pair.sync_b.status().conflicts, 0);
    assert_eq!(pair.sync_a.status().conflicts, 0);
}

/// The same failure, with a kill before the page comes back: the journal
/// the next start reads names no record it can't finish applying.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_write_and_a_restart_bring_the_whole_page_back() {
    let mut pair = pair().await;
    pair.a.write("Locked/Old.md", b"# Old\n");
    rounds(&mut pair).await;

    set_read_only(&pair.b.path("Locked"), true);
    pair.a.write("Locked/New.md", b"# New\n");
    pair.a.write("Plan.md", b"# Plan, edited\n");
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("a round");
    assert!(
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .is_err()
    );
    // The next round's capture saves what the failed page left in memory.
    assert!(
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .is_err()
    );
    set_read_only(&pair.b.path("Locked"), false);

    pair.sync_b.lose_saves();
    pair.sync_b = reopened(&pair);
    rounds(&mut pair).await;
    assert_eq!(pair.b.files(), pair.a.files());
    assert_eq!(pair.sync_b.status().conflicts, 0);
}

/// A kill after a page's files reached disk and before the journal saved
/// them leaves files no object maps. The first round after the restart
/// signs none of them as a new object: the page comes back and maps them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_kill_in_a_page_uploads_no_applied_file_as_new() {
    let mut pair = pair().await;
    pair.a.write("New.md", b"# New\n");
    pair.a.write("Another.md", b"# Another\n");
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("a round");

    pair.sync_b.kill_after_page();
    let killed = pair.sync_b.pull(&mut pair.desktop.service, 0).await;
    assert!(killed.is_err(), "the kill: {killed:?}");
    assert_eq!(pair.b.files()["New.md"], b"# New\n");

    pair.sync_b = reopened(&pair);
    // A local file that arrived meanwhile waits no longer than the page,
    // and the list of skipped files says so.
    pair.b.write("Mine.md", b"# Mine\n");
    pair.sync_b.capture().expect("a capture");
    assert!(
        pair.sync_b
            .status()
            .skipped
            .iter()
            .any(|s| s.path == "Mine.md" && s.why == SkipWhy::WaitsForPage),
    );
    rounds(&mut pair).await;
    let names: Vec<String> = pair.a.files().keys().cloned().collect();
    assert_eq!(names, ["Another.md", "Mine.md", "New.md", "Plan.md"]);
    assert_eq!(pair.b.files(), pair.a.files());
    assert_eq!(pair.sync_a.status().conflicts, 0);
    assert_eq!(pair.sync_b.status().conflicts, 0);
    assert_eq!(pair.sync_a.status().pending, 0);
    assert!(pair.sync_b.status().skipped.is_empty());
}

/// The same kill in the bootstrap of a device the floor passed: the files
/// its first bucket wrote wait for the bootstrap to map them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_kill_in_a_compaction_bootstrap_uploads_no_applied_file_as_new() {
    let retention = Retention {
        retained_bytes: 1,
        ..Retention::default()
    };
    let mut pair = pair_on(Server::start_with_retention(4, retention).await).await;
    pair.sync_a.set_checkpoint_wait(Duration::ZERO);
    pair.sync_b.set_checkpoint_wait(Duration::ZERO);
    for i in 0..10 {
        pair.b
            .write(&format!("Away{i}.md"), format!("# {i}\n").as_bytes());
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .expect("a round on the desktop");
        pair.server.store.maintain().await.expect("a pass");
    }
    let before = pair.a.files().len();

    pair.sync_a.kill_after_page();
    let killed = pair.sync_a.pull(&mut pair.service, 0).await;
    assert!(killed.is_err(), "the kill: {killed:?}");
    assert!(pair.a.files().len() > before, "a bucket reached disk");

    pair.sync_a = laptop_reopened(&pair);
    pair.a.write("Mine.md", b"# Mine\n");
    rounds(&mut pair).await;
    rounds(&mut pair).await;
    assert_eq!(pair.a.files().len(), 12, "ten away, the plan and yours");
    assert_eq!(pair.a.files(), pair.b.files());
    assert_eq!(pair.sync_a.status().conflicts, 0);
    assert_eq!(pair.sync_b.status().conflicts, 0);
    assert_eq!(pair.sync_a.status().pending, 0);
}

/// The same kill in a restricted domain's bootstrap: the files of its
/// first bucket wait beneath the root, and a new file elsewhere goes out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_kill_in_a_restricted_bootstrap_uploads_no_applied_file_as_new() {
    let retention = Retention {
        retained_bytes: 1,
        ..Retention::default()
    };
    let server = Server::start_with_retention(4, retention).await;
    let mut owner = first_desktop(&server, "ana@example.com").await;
    let mut folder = Folder::new("Field notes");
    folder.write("Plan.md", b"# Plan\n");
    let mut sync = WorkspaceSync::turn_on(
        &mut owner.service,
        folder.engine.clone(),
        "Field notes",
        &mut folder.registry,
    )
    .await
    .expect("sync turns on");
    sync.set_checkpoint_wait(Duration::ZERO);
    sync.round(&mut owner.service, 0).await.expect("a round");
    let mut book = InvitationBook::open(owner.state.path(), owner.id()).unwrap();
    let mut grantee = first_desktop(&server, "ben@example.com").await;
    let (mut grantee_sync, grantee_folder) =
        invite_and_join(&mut owner, &mut sync, &mut book, &mut grantee, Role::Editor).await;
    grantee_sync
        .round(&mut grantee.service, 0)
        .await
        .expect("a round");
    sync.round(&mut owner.service, 0).await.expect("a round");
    sync.restrict_folder(
        &mut owner.service,
        "Pay",
        &[Access {
            account: grantee.credentials.account,
            level: Level::Write,
        }],
    )
    .await
    .expect("restricted");
    grantee_sync.set_checkpoint_wait(Duration::ZERO);
    for _ in 0..3 {
        sync.round(&mut owner.service, 0).await.expect("a round");
        grantee_sync
            .round(&mut grantee.service, 0)
            .await
            .expect("a round");
    }
    assert!(grantee_folder.path(&format!("Pay/{MARKER}")).exists());
    for i in 0..10 {
        folder.write(&format!("Pay/{i}.md"), format!("# {i}\n").as_bytes());
        sync.round(&mut owner.service, 0).await.expect("a round");
        sync.round(&mut owner.service, 0).await.expect("a round");
        server.store.maintain().await.expect("a pass");
    }

    grantee_sync.kill_after_page();
    let killed = grantee_sync.pull(&mut grantee.service, 0).await;
    assert!(killed.is_err(), "the kill: {killed:?}");
    assert!(
        grantee_folder
            .files()
            .keys()
            .any(|p| p.ends_with(".md") && p.starts_with("Pay/")),
        "a bucket reached disk"
    );

    drop(grantee_sync);
    grantee_folder.write("Open.md", b"# Open\n");
    grantee_folder.write("Pay/Mine.md", b"# Mine\n");
    let mut grantee_sync = WorkspaceSync::open(
        grantee_folder.engine.clone(),
        grantee.credentials.clone(),
        grantee.secrets(),
        &grantee_folder.registry,
    )
    .expect("the journal opens");
    for _ in 0..4 {
        grantee_sync
            .round(&mut grantee.service, 0)
            .await
            .expect("a round");
        sync.round(&mut owner.service, 0).await.expect("a round");
    }
    assert_eq!(grantee_folder.files(), folder.files());
    let names = folder
        .files()
        .keys()
        .filter(|p| !p.contains(MARKER))
        .count();
    assert_eq!(names, 13, "ten paid, the plan, and two of yours");
    assert_eq!(grantee_sync.status().conflicts, 0);
    assert_eq!(sync.status().conflicts, 0);
    assert_eq!(grantee_sync.status().pending, 0);
}

/// A download that hasn't reached the server signs nothing for the files
/// the folder holds: each waits to be matched with the workspace's objects.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_download_that_stays_offline_uploads_no_local_file() {
    let server = Server::start().await;
    let proxy = Proxy::start(&server.base).await;
    let mut laptop = first_desktop(&server, "ana@example.com").await;
    let mut service = laptop.connect_through(&proxy.base).await;
    let mut a = Folder::new("Field notes");
    a.write("Plan.md", b"# Plan\n");
    let mut sync_a = WorkspaceSync::turn_on(
        &mut service,
        a.engine.clone(),
        "Field notes",
        &mut a.registry,
    )
    .await
    .expect("sync turns on");
    sync_a.round(&mut service, 0).await.expect("a round");
    let desktop = approve(
        &server,
        &mut laptop,
        std::slice::from_mut(sync_a.remote_mut().expect("connected")),
    )
    .await;
    let mut desktop_service = desktop.connect_through(&proxy.base).await;

    let mut b = Folder::new("Copy");
    let mut sync_b = WorkspaceSync::download(
        &mut desktop_service,
        b.engine.clone(),
        sync_a.workspace(),
        &mut b.registry,
    )
    .await
    .expect("the download starts");
    b.write("Plan.md", b"# Plan\n");
    cut_off(&proxy);
    assert!(sync_b.round(&mut desktop_service, 0).await.is_err());
    assert_eq!(sync_b.status().pending, 0, "nothing waits to go out");
    proxy.honest();

    for _ in 0..2 {
        sync_b
            .round(&mut desktop_service, 0)
            .await
            .expect("a round");
        sync_a.round(&mut service, 0).await.expect("a round");
    }
    let names: Vec<String> = a.files().keys().cloned().collect();
    assert_eq!(names, ["Plan.md"]);
    assert_eq!(b.files(), a.files());
}

const MANAGED: &[u8] = b"---\nid: note_01j9z3y7q8r2s4t6v8w0x2y4z6\ntype: note\n---\n# Plan\n";

/// A kill after an outside edit ended a note's text mode and before the
/// journal saved it: the note keeps syncing, and the edit still goes out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_kill_as_text_mode_ends_keeps_the_note_syncing() {
    let mut pair = pair().await;
    pair.a.write("Note.md", MANAGED);
    rounds(&mut pair).await;
    let (entered, document) = pair.sync_a.open_text("Note.md").expect("the note opens");
    assert_eq!(entered, Entered::Yes);
    drop(document);
    let rid = pair.sync_a.text_rid("Note.md").expect("the note");
    pair.sync_a.close_text_note(rid).expect("it closes");
    rounds(&mut pair).await;

    // With no frontmatter the file stops fitting the document.
    pair.a.write("Note.md", b"# Plan without frontmatter\n");
    pair.sync_a.lose_saves();
    assert!(pair.sync_a.capture().is_err());

    pair.sync_a = laptop_reopened(&pair);
    rounds(&mut pair).await;
    assert_eq!(pair.b.files()["Note.md"], b"# Plan without frontmatter\n");
    assert!(!pair.sync_a.in_text_mode(&rid));

    pair.a.write("Note.md", b"# Plan, later\n");
    rounds(&mut pair).await;
    assert_eq!(pair.b.files()["Note.md"], b"# Plan, later\n");
    assert_eq!(pair.sync_a.status().conflicts, 0);
}

/// A kill after a text update reached the note's journal file and before
/// the outbox saved it: the update still goes out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_kill_after_a_text_update_still_sends_it() {
    let mut pair = pair().await;
    let (entered, document) = pair.sync_a.open_text("Plan.md").expect("the note opens");
    assert_eq!(entered, Entered::Yes);
    let mut document = document.expect("the document");
    rounds(&mut pair).await;
    document.edit(
        vec![Utf16Splice {
            start: 0,
            removed: 0,
            inserted: "Hello ".to_owned(),
        }],
        true,
    );
    let rid = pair.sync_a.text_rid("Plan.md").expect("the note");
    pair.sync_a.send_text_for_testing(rid).expect("signed");
    pair.sync_a.lose_saves();
    drop(document);

    pair.sync_a = laptop_reopened(&pair);
    rounds(&mut pair).await;
    let plan = String::from_utf8(pair.b.files()["Plan.md"].clone()).unwrap();
    assert!(plan.contains("Hello "), "{plan}");
    assert_eq!(pair.sync_a.status().pending, 0);
}

/// A kill after a snapshot reached the note's journal file and before the
/// outbox saved it leaves no snapshot that seems on its way: a `file`
/// operation still ends the note's text mode here.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_kill_after_a_text_snapshot_lets_the_lineage_end() {
    let mut pair = pair().await;
    pair.a.write("Note.md", MANAGED);
    rounds(&mut pair).await;
    let (entered, document) = pair.sync_a.open_text("Note.md").expect("the note opens");
    assert_eq!(entered, Entered::Yes);
    drop(document);
    rounds(&mut pair).await;
    let (entered, document) = pair.sync_b.open_text("Note.md").expect("the note opens");
    assert_eq!(entered, Entered::Yes);
    drop(document);
    let rid = pair.sync_a.text_rid("Note.md").expect("the note");
    pair.sync_b.close_text_note(rid).expect("it closes");
    rounds(&mut pair).await;

    pair.sync_a
        .write_snapshot_for_testing(rid)
        .expect("a snapshot");
    pair.sync_a.lose_saves();
    pair.sync_a = laptop_reopened(&pair);

    pair.b.write("Note.md", b"# Plan without frontmatter\n");
    rounds(&mut pair).await;
    assert!(!pair.sync_a.in_text_mode(&rid));
    assert_eq!(pair.a.files()["Note.md"], b"# Plan without frontmatter\n");
}

fn laptop_reopened<B: Backend>(pair: &Pair<B>) -> WorkspaceSync {
    WorkspaceSync::open(
        pair.a.engine.clone(),
        pair.laptop.credentials.clone(),
        pair.laptop.secrets(),
        &pair.a.registry,
    )
    .expect("the journal opens")
}

pub(crate) fn reopened<B: Backend>(pair: &Pair<B>) -> WorkspaceSync {
    WorkspaceSync::open(
        pair.b.engine.clone(),
        pair.desktop.credentials.clone(),
        pair.desktop.secrets(),
        &pair.b.registry,
    )
    .expect("the journal opens")
}

/// A page's text records reach the disk together. A power cut in the middle
/// leaves some of them cut short and no journal file that names them, so
/// the page comes back whole after the restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_power_cut_in_a_group_of_edits_loses_none() {
    let mut pair = pair().await;
    let (_, document) = pair.sync_a.open_text("Plan.md").expect("the note opens");
    let mut document = document.expect("the document");
    rounds(&mut pair).await;
    let rid = pair.sync_a.text_rid("Plan.md").expect("the note");
    for _ in 0..20 {
        document.edit(
            vec![Utf16Splice {
                start: 0,
                removed: 0,
                inserted: "é".to_owned(),
            }],
            true,
        );
        pair.sync_a.send_text_for_testing(rid).expect("signed");
    }
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("a round");

    let records = pair.b.path(&format!(
        ".noura/sync/{}/text/{}",
        pair.desktop.id().to_hex(),
        rid.to_hex()
    ));
    let held = |folder: &std::path::Path| -> std::collections::BTreeSet<std::path::PathBuf> {
        std::fs::read_dir(folder)
            .map(|found| found.map(|entry| entry.unwrap().path()).collect())
            .unwrap_or_default()
    };
    let before = held(&records);
    pair.sync_b.kill_in_group();
    let killed = pair.sync_b.pull(&mut pair.desktop.service, 0).await;
    assert!(killed.is_err(), "the kill: {killed:?}");
    let new: Vec<_> = held(&records).difference(&before).cloned().collect();
    assert!(new.len() >= 20, "{} records", new.len());
    for (index, path) in new.iter().enumerate() {
        let bytes = std::fs::read(path).unwrap();
        match index % 3 {
            0 => std::fs::write(path, &bytes[..bytes.len() / 2]).unwrap(),
            1 => std::fs::remove_file(path).unwrap(),
            _ => {}
        }
    }

    pair.sync_b = reopened(&pair);
    rounds(&mut pair).await;
    assert_eq!(pair.b.files(), pair.a.files());
    let plan = String::from_utf8(pair.b.files()["Plan.md"].clone()).unwrap();
    assert_eq!(plan.matches('é').count(), 20, "{plan}");
    assert_eq!(pair.sync_b.status().conflicts, 0);
}

fn reopened_laptop<B: Backend>(pair: &mut Pair<B>) -> WorkspaceSync {
    pair.sync_a.lose_saves();
    WorkspaceSync::open(
        pair.a.engine.clone(),
        pair.laptop.credentials.clone(),
        pair.laptop.secrets(),
        &pair.a.registry,
    )
    .expect("the journal opens")
}

/// The server took the laptop's changes and its answer never arrived,
/// then the app quit.
async fn quit_before_the_answer(note: bool, stuck: bool) {
    const NOTE: &str = "Plan.md";
    let mut pair = sync_support::pair_of_accounts_on(Server::start().await).await;
    rounds(&mut pair).await;
    let mut document = note.then(|| {
        let (_, document) = pair.sync_a.open_text(NOTE).expect("opens");
        document.expect("the document")
    });
    rounds(&mut pair).await;
    for letter in ["a", "b", "c"] {
        match &mut document {
            Some(document) => {
                document.edit(
                    vec![Utf16Splice {
                        start: 0,
                        removed: 0,
                        inserted: letter.into(),
                    }],
                    true,
                );
                let rid = pair.sync_a.text_rid(NOTE).unwrap();
                pair.sync_a.send_text_for_testing(rid).expect("signed");
            }
            None => pair.a.write(&format!("{letter}.md"), letter.as_bytes()),
        }
    }
    pair.sync_a.capture().expect("signed");
    pair.proxy.lose(Box::new(|_, path| path.ends_with("/ops")));
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect_err("no answer");
    pair.proxy.honest();
    drop(document);
    pair.sync_a = reopened_laptop(&mut pair);
    if stuck {
        pair.sync_a.seal_taken_again_for_testing();
        pair.sync_a = reopened_laptop(&mut pair);
    }
    for step in 0..3 {
        rounds(&mut pair).await;
        pair.a
            .write(&format!("After {step}.md"), b"after the restart\n");
    }
    rounds(&mut pair).await;
    assert_eq!(pair.sync_a.status().pending, 0, "nothing stays behind");
    assert_eq!(pair.sync_a.status().conflicts, 0);
    assert_eq!(pair.a.files(), pair.b.files());
    if note {
        let text = String::from_utf8(pair.b.files()[NOTE].clone()).unwrap();
        assert!(text.starts_with("cba# "), "{text}");
    } else {
        assert_eq!(pair.b.files()["c.md"], b"c");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_the_server_took_before_a_quit_hold_nothing_back() {
    quit_before_the_answer(false, false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn typing_the_server_took_before_a_quit_holds_nothing_back() {
    quit_before_the_answer(true, false).await;
}

/// 0.7.1 left such a device unable to send anything again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_an_older_version_left_stuck_sends_again() {
    quit_before_the_answer(false, true).await;
    quit_before_the_answer(true, true).await;
}
