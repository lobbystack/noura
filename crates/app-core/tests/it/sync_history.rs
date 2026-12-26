//! Notes and files whose history reaches past checkpoints (sync-v2.md §15):
//! every edit, undo, conflict and right to write outlives them.

use crate::sync_crashes::reopened;
use crate::sync_support;
use std::time::Duration;

use app_core::sync::SyncService;
use app_core::sync::workspace::WorkspaceSync;
use collab_sandbox::SandboxDocument;
use editor_core::text_mode::{CollabDocument, Utf16Splice};
use sync_store::Retention;
use sync_support::{Desktop, Folder, Pair, Server, approve, downloaded_folder, pair_on, rounds};

const PLAN: &str = "Plan.md";

/// Types `text` into the note, one signed update for each letter.
fn type_apart(sync: &mut WorkspaceSync, document: &mut SandboxDocument, text: &str) {
    let rid = sync.text_rid(PLAN).expect("the note");
    for letter in text.chars() {
        document.edit(
            vec![Utf16Splice {
                start: 7,
                removed: 0,
                inserted: letter.to_string(),
            }],
            true,
        );
        sync.send_text_for_testing(rid).expect("signed");
    }
}

fn type_word(sync: &mut WorkspaceSync, document: &mut SandboxDocument, start: usize, word: &str) {
    let splice = Utf16Splice {
        start,
        removed: 0,
        inserted: word.to_owned(),
    };
    document.edit(vec![splice], true);
    let rid = sync.text_rid(PLAN).expect("the note");
    sync.send_text_for_testing(rid).expect("signed");
}

fn open(sync: &mut WorkspaceSync) -> SandboxDocument {
    sync.open_text(PLAN)
        .expect("the note opens")
        .1
        .expect("the document")
}

fn plan(folder: &Folder) -> String {
    String::from_utf8(folder.files()[PLAN].clone()).unwrap()
}

/// Types on this device alone, with a snapshot now and then, until it
/// accepted `checkpoints` more checkpoints.
async fn write_past(
    sync: &mut WorkspaceSync,
    service: &mut SyncService,
    document: &mut SandboxDocument,
    letter: &str,
    checkpoints: u64,
) -> usize {
    let number = |sync: &WorkspaceSync| sync.latest_checkpoint().map_or(0, |c| c.body.number);
    let until = number(sync) + checkpoints;
    let mut typed = 0;
    while number(sync) < until {
        assert!(typed < 2_000, "no checkpoint");
        type_apart(sync, document, &letter.repeat(10));
        typed += 10;
        let rid = sync.text_rid(PLAN).expect("the note");
        sync.write_snapshot_for_testing(rid).expect("a snapshot");
        for _ in 0..2 {
            sync.round(service, 0).await.expect("a round");
        }
    }
    typed
}

async fn ready(entries: u64, retention: Retention) -> Pair<sync_store_sqlite::SqliteBackend> {
    let server = Server::start_with_retention(entries, retention).await;
    let mut pair = pair_on(server).await;
    pair.a.write(PLAN, b"# Plan\n\n");
    pair.sync_a.set_checkpoint_wait(Duration::ZERO);
    pair.sync_b
        .set_checkpoint_wait(Duration::from_secs(1 << 40));
    rounds(&mut pair).await;
    pair
}

/// Two devices type with no connection while a third passes several
/// checkpoints, then come back at once.
async fn back_from_before_the_checkpoint(retention: Retention, compacted: bool) {
    let mut pair = ready(30, retention).await;
    let mut third: Desktop = approve(
        &pair.server,
        &mut pair.laptop,
        std::slice::from_mut(pair.sync_a.remote_mut().unwrap()),
    )
    .await;
    rounds(&mut pair).await;
    let (c, mut sync_c) =
        downloaded_folder(&mut third.service, pair.sync_a.workspace(), "Third").await;
    sync_c.set_checkpoint_wait(Duration::ZERO);
    pair.sync_a
        .set_checkpoint_wait(Duration::from_secs(1 << 40));
    let mut a = open(&mut pair.sync_a);
    rounds(&mut pair).await;
    let mut b = open(&mut pair.sync_b);
    sync_c.round(&mut third.service, 0).await.expect("a round");
    let mut document = open(&mut sync_c);
    // Both hold edits from before the checkpoints.
    type_apart(&mut pair.sync_a, &mut a, "kk");
    type_apart(&mut pair.sync_b, &mut b, "vv");
    rounds(&mut pair).await;

    type_apart(&mut pair.sync_a, &mut a, &"à".repeat(25));
    type_apart(&mut pair.sync_b, &mut b, &"ß".repeat(25));
    let typed = write_past(&mut sync_c, &mut third.service, &mut document, "x", 4).await;
    if compacted {
        for _ in 0..5 {
            pair.server.store.maintain().await.expect("a pass");
        }
    }

    // The snapshot rules would write over the wait here, as on a real
    // device, and a refused one goes again.
    for _ in 0..8 {
        rounds(&mut pair).await;
        sync_c.round(&mut third.service, 0).await.expect("a round");
    }
    let text = plan(&pair.a);
    assert_eq!(text, plan(&pair.b));
    assert_eq!(text, plan(&c));
    for (letter, times) in [('à', 25), ('ß', 25), ('k', 2), ('v', 2), ('x', typed)] {
        assert_eq!(text.matches(letter).count(), times, "{letter} in {text}");
    }
    for sync in [&pair.sync_a, &pair.sync_b, &sync_c] {
        assert_eq!(sync.status().conflicts, 0);
        assert_eq!(sync.status().pending, 0);
        assert!(sync.checkpoint_failures().is_empty());
    }

    // What each typed before the checkpoints it can still undo.
    a.undo();
    let rid = pair.sync_a.text_rid(PLAN).unwrap();
    pair.sync_a.send_text_for_testing(rid).expect("signed");
    rounds(&mut pair).await;
    let text = plan(&pair.b);
    assert!(text.matches('à').count() < 25, "{text}");
    assert_eq!(text.matches('ß').count(), 25, "{text}");
    assert_eq!(text.matches('x').count(), typed, "{text}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_devices_back_from_before_the_checkpoint_lose_nothing() {
    back_from_before_the_checkpoint(Retention::default(), false).await;
}

/// The same once the server dropped that history too, so both bootstrap.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_devices_back_from_below_the_floor_lose_nothing() {
    let little = Retention {
        retained_bytes: 1,
        ..Retention::default()
    };
    back_from_before_the_checkpoint(little, true).await;
}

/// A device removed, and the key changed, right after a checkpoint: the
/// others may write as before.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_removal_after_a_checkpoint_keeps_every_right() {
    let mut pair = ready(30, Retention::default()).await;
    let mut third: Desktop = approve(
        &pair.server,
        &mut pair.laptop,
        std::slice::from_mut(pair.sync_a.remote_mut().unwrap()),
    )
    .await;
    rounds(&mut pair).await;
    let (_c, mut sync_c) =
        downloaded_folder(&mut third.service, pair.sync_a.workspace(), "Third").await;
    sync_c.set_checkpoint_wait(Duration::from_secs(1 << 40));
    let mut a = open(&mut pair.sync_a);
    rounds(&mut pair).await;
    sync_c.round(&mut third.service, 0).await.expect("a round");
    let mut document = open(&mut sync_c);
    type_apart(&mut sync_c, &mut document, "kept");
    sync_c.round(&mut third.service, 0).await.expect("a round");
    rounds(&mut pair).await;

    write_past(&mut pair.sync_a, &mut pair.service, &mut a, "x", 1).await;
    while pair.sync_b.latest_checkpoint().is_none() {
        pair.sync_b
            .round(&mut pair.desktop.service, 0)
            .await
            .expect("a round");
    }
    let epoch = pair.sync_a.remote_mut().unwrap().epoch();
    pair.laptop
        .service
        .remove_device(
            third.id(),
            &[],
            std::slice::from_mut(pair.sync_a.remote_mut().unwrap()),
        )
        .await
        .expect("removed");
    // The removed device types on.
    type_apart(&mut sync_c, &mut document, "zz");
    let _ = sync_c.round(&mut third.service, 0).await;

    pair.sync_b.lose_saves();
    pair.sync_b = reopened(&pair);
    for _ in 0..3 {
        rounds(&mut pair).await;
    }
    let mut b = open(&mut pair.sync_b);
    type_apart(&mut pair.sync_b, &mut b, "ß");
    rounds(&mut pair).await;
    assert_eq!(plan(&pair.a), plan(&pair.b));
    let text = plan(&pair.b);
    assert!(text.contains('ß') && !text.contains('z'), "{text}");
    for sync in [&mut pair.sync_a, &mut pair.sync_b] {
        assert!(sync.checkpoint_failures().is_empty());
        let remote = sync.remote_mut().unwrap();
        assert!(remote.epoch() > epoch, "the key changed");
        let now = remote.policy().head_snapshot();
        assert!(!now.is_device(&third.id()));
        assert!(now.is_device(&pair.desktop.credentials.keys.device()));
    }
    let _ = sync_c.round(&mut third.service, 0).await;
    rounds(&mut pair).await;
    assert!(!plan(&pair.a).contains('z'), "a removed device can't write");
}

/// A note taken away and put back, as **Trash** does, after a checkpoint.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_trash_brings_back_a_note_after_a_checkpoint() {
    let mut pair = ready(30, Retention::default()).await;
    let mut a = open(&mut pair.sync_a);
    rounds(&mut pair).await;
    write_past(&mut pair.sync_a, &mut pair.service, &mut a, "x", 2).await;
    rounds(&mut pair).await;
    let text = plan(&pair.b);
    drop(a);
    let kept = pair.b.path("../Kept.md");
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
    std::fs::rename(pair.b.path(PLAN), &kept).unwrap();
    rounds(&mut pair).await;
    assert!(!pair.a.path(PLAN).exists());
    std::fs::rename(&kept, pair.b.path(PLAN)).unwrap();
    rounds(&mut pair).await;
    assert_eq!(plan(&pair.a), text);
    let mut b = open(&mut pair.sync_b);
    type_apart(&mut pair.sync_b, &mut b, "ß");
    rounds(&mut pair).await;
    assert!(plan(&pair.a).contains('ß'));
    assert_eq!(plan(&pair.a), plan(&pair.b));
}

/// Two versions of a file that stand from before a checkpoint, on devices
/// that both started again since.
async fn a_conflict_older_than_the_checkpoint() -> Pair<sync_store_sqlite::SqliteBackend> {
    const FILE: &str = "Prices.csv";
    let mut pair = ready(30, Retention::default()).await;
    for price in 0..20 {
        pair.a.write(FILE, format!("tea,{price}\n").as_bytes());
        rounds(&mut pair).await;
    }
    pair.a.write(FILE, b"tea,the laptop's\n");
    pair.b.write(FILE, b"tea,the desktop's\n");
    rounds(&mut pair).await;
    assert_eq!(pair.sync_a.status().conflicts, 1);
    assert_eq!(pair.sync_b.status().conflicts, 1);

    let mut a = open(&mut pair.sync_a);
    rounds(&mut pair).await;
    write_past(&mut pair.sync_a, &mut pair.service, &mut a, "x", 2).await;
    rounds(&mut pair).await;
    drop(a);
    pair.sync_a.lose_saves();
    pair.sync_b.lose_saves();
    pair.sync_a = WorkspaceSync::open(
        pair.a.engine.clone(),
        pair.laptop.credentials.clone(),
        pair.laptop.secrets(),
        &pair.a.registry,
    )
    .expect("the journal opens");
    pair.sync_b = reopened(&pair);
    for sync in [&pair.sync_a, &pair.sync_b] {
        assert_eq!(sync.status().conflicts, 1, "the conflict stands");
    }
    pair
}

async fn a_choice_after_a_checkpoint(laptops: bool) {
    let mut pair = a_conflict_older_than_the_checkpoint().await;
    let conflict = pair.sync_a.conflicts().pop().expect("the conflict");
    let device = if laptops {
        pair.sync_a.device()
    } else {
        pair.sync_b.device()
    };
    let branch = conflict
        .branches
        .iter()
        .find(|branch| branch.device == device)
        .expect("its version")
        .key;
    pair.sync_a.choose(conflict.rid, branch).expect("chosen");
    rounds(&mut pair).await;
    let expect: &[u8] = if laptops {
        b"tea,the laptop's\n"
    } else {
        b"tea,the desktop's\n"
    };
    assert_eq!(pair.a.files()["Prices.csv"], expect);
    assert_eq!(pair.a.files(), pair.b.files());
    assert_eq!(pair.sync_a.status().conflicts, 0);
    assert_eq!(pair.sync_b.status().conflicts, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conflict_still_takes_your_version_after_a_checkpoint() {
    a_choice_after_a_checkpoint(true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conflict_still_takes_the_other_version_after_a_checkpoint() {
    a_choice_after_a_checkpoint(false).await;
}

/// The version you didn't keep on this device stays in its archive, and
/// comes back beside the file after a checkpoint and a rebuild.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_archived_version_comes_back_after_a_checkpoint() {
    let mut pair = a_conflict_older_than_the_checkpoint().await;
    pair.sync_b.lose_saves();
    let mut sync = WorkspaceSync::rebuild(
        &mut pair.desktop.service,
        pair.b.engine.clone(),
        &mut pair.b.registry,
    )
    .await
    .expect("rebuilt");
    let at = sync
        .archived()
        .iter()
        .position(|kept| kept.path == "Prices.csv")
        .expect("the other version");
    sync.resolve_archived(at, true).expect("restored");
    pair.sync_b = sync;
    rounds(&mut pair).await;
    // The conflict stands, so this folder's own version is in the file.
    let files = pair.b.files();
    let mut versions = vec![files["Prices.csv"].clone(), files["Prices (2).csv"].clone()];
    versions.sort();
    assert_eq!(
        versions,
        [
            b"tea,the desktop's\n".to_vec(),
            b"tea,the laptop's\n".to_vec()
        ]
    );
    assert_eq!(pair.a.files()["Prices (2).csv"], files["Prices (2).csv"]);
}

/// Two people write in a note that stays open. Each snapshot is checked
/// against the records it could disagree with, never against the whole
/// session: the check spends its writer's allowance, and once that ran out
/// the other device stopped showing that person's words.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_session_never_uses_up_a_writers_allowance() {
    let mut pair = pair_on(Server::start().await).await;
    pair.a.write(PLAN, b"# Plan\n\n");
    rounds(&mut pair).await;
    let mut a = open(&mut pair.sync_a);
    rounds(&mut pair).await;
    let mut b = open(&mut pair.sync_b);
    rounds(&mut pair).await;
    let words: usize = std::env::var("WORDS").map_or(400, |n| n.parse().unwrap());
    let started = std::time::Instant::now();
    // Ben writes his own paragraph above Ana's.
    let (mut length, mut held) = (8, 0);
    for word in 0..words {
        type_word(&mut pair.sync_a, &mut a, length, "ab ");
        length += 3;
        type_word(&mut pair.sync_b, &mut b, 7 + 3 * word, "cd ");
        if word % 25 == 24 {
            for _ in 0..2 {
                pair.sync_a.round(&mut pair.service, 0).await.expect("a");
                pair.sync_b
                    .round(&mut pair.desktop.service, 0)
                    .await
                    .expect("b");
            }
            length += a.poll().iter().map(|s| s.inserted.len()).sum::<usize>();
            b.poll();
        }
        if word % 100 == 99 {
            let rid = pair.sync_a.text_rid(PLAN).expect("the note");
            pair.sync_a
                .write_snapshot_for_testing(rid)
                .expect("a snapshot");
            rounds(&mut pair).await;
            held = held
                .max(pair.sync_a.records_held_for_testing(PLAN))
                .max(pair.sync_b.records_held_for_testing(PLAN));
            let spent = pair.sync_b.fuel_spent_for_testing(PLAN);
            println!(
                "{} letters after {:?}: at most {held} records held, {} M spent since the last",
                plan(&pair.b).len(),
                started.elapsed(),
                spent / 1_000_000
            );
        }
    }
    assert_eq!(plan(&pair.a), plan(&pair.b));
    assert!(held < 300, "{held} records held");
}

/// What each edit writes, file by file, in a note of each length whose
/// last snapshot 400 edits followed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a measurement, not a check"]
async fn what_an_edit_writes() {
    use app_core::sync::journal::stats;
    for letters in [1_000usize, 20_000, 60_000] {
        let mut pair = pair_on(Server::start().await).await;
        let line = "A line of a note with some words.\n\n";
        let text = format!("# Plan\n\n{}", line.repeat(letters / line.len()));
        pair.a.write(PLAN, text.as_bytes());
        rounds(&mut pair).await;
        let mut a = open(&mut pair.sync_a);
        rounds(&mut pair).await;
        let mut b = open(&mut pair.sync_b);
        for _ in 0..200 {
            type_word(&mut pair.sync_a, &mut a, 8, "ab ");
            type_word(&mut pair.sync_b, &mut b, 8, "cd ");
        }
        rounds(&mut pair).await;
        a.poll();
        b.poll();
        stats::take_kinds();
        let edits = 20;
        let started = std::time::Instant::now();
        for _ in 0..edits {
            a.edit(
                vec![Utf16Splice {
                    start: 8,
                    removed: 0,
                    inserted: "ab ".into(),
                }],
                true,
            );
            // As the app runs: a tick, then a push, and the other's pull
            // and tick.
            let now = std::time::Instant::now();
            pair.sync_a.text_tick(now).expect("a tick");
            pair.sync_a.round(&mut pair.service, 0).await.expect("a");
            pair.sync_b
                .round(&mut pair.desktop.service, 0)
                .await
                .expect("b");
            pair.sync_b.text_tick(now).expect("a tick");
            b.poll();
        }
        println!(
            "{letters} letters: {:?} an edit",
            started.elapsed() / edits as u32
        );
        for (kind, (count, bytes)) in stats::take_kinds() {
            println!(
                "    {kind:20} {:5.1} writes, {:8.1} KB an edit on both devices",
                count as f64 / f64::from(edits),
                bytes as f64 / 1024.0 / f64::from(edits),
            );
        }
    }
}
