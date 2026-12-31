//! Attachments at seam 4 (sync-v2.md §21): files above the inline limit
//! sync between two desktops as encrypted blobs. The server stores only
//! padded ciphertext; a move inside the domain reuses the blob; a corrupt
//! download leaves the old file alone; and two edits of one attachment keep
//! both versions, as text files do.

use crate::sync_support;
use sync_protocol::blob::is_valid_blob_ciphertext_len;
use sync_protocol::types::to_hex;
use sync_support::{Pair, pair, rounds};

/// A marker that appears only in the plaintext of the test files.
const MARKER: &[u8] = b"ATTACHMENT-PLAINTEXT-MARKER";

/// `len` bytes that start with `head` and repeat the marker.
fn attachment(head: &[u8], len: usize, seed: u8) -> Vec<u8> {
    let mut bytes = head.to_vec();
    let mut i: usize = seed.into();
    while bytes.len() < len {
        if i.is_multiple_of(4096) {
            bytes.extend_from_slice(MARKER);
        } else {
            bytes.push((i.wrapping_mul(31) % 251) as u8);
        }
        i += 1;
    }
    bytes.truncate(len);
    bytes
}

fn holds_marker(bytes: &[u8]) -> bool {
    bytes.windows(MARKER.len()).any(|w| w == MARKER)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pdf_and_an_image_sync_as_blobs_and_a_move_uploads_nothing() {
    let Pair {
        server,
        proxy: _proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = pair().await;
    let pdf = attachment(b"%PDF-1.7\n", 700_000, 1);
    let png = attachment(b"\x89PNG\r\n\x1a\n", 1_500_000, 2);
    a.write("Docs/Report.pdf", &pdf);
    a.write("Images/Photo.png", &png);
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert!(b.files()["Docs/Report.pdf"] == pdf);
    assert!(b.files()["Images/Photo.png"] == png);
    assert!(a.files() == b.files());

    // The server holds only padded ciphertext: one 1 MiB segment for the
    // PDF and two for the image, none with the marker.
    let segments = server.blob_files();
    assert_eq!(segments.len(), 3);
    let mut lengths = std::collections::BTreeMap::new();
    for file in &segments {
        let bytes = std::fs::read(file).expect("a segment");
        assert!(!holds_marker(&bytes), "{} holds plaintext", file.display());
        let blob = file.parent().expect("a blob folder").to_owned();
        *lengths.entry(blob).or_insert(0u64) += bytes.len() as u64;
    }
    assert_eq!(lengths.len(), 2);
    for length in lengths.values() {
        assert!(is_valid_blob_ciphertext_len(*length));
    }
    for file in server.stored_files().await {
        let bytes = std::fs::read(&file).unwrap_or_default();
        assert!(!holds_marker(&bytes), "{} holds plaintext", file.display());
    }

    // A move inside the domain reuses the blob_ref and uploads nothing.
    std::fs::create_dir_all(a.path("Archive")).expect("a folder");
    std::fs::rename(a.path("Docs/Report.pdf"), a.path("Archive/Report.pdf")).expect("moved");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert_eq!(server.blob_files().len(), 3, "the move uploaded nothing");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert!(b.files()["Archive/Report.pdf"] == pdf);
    assert!(!b.files().contains_key("Docs/Report.pdf"));

    // An edit on the other desktop comes back as a new blob.
    let edited = attachment(b"%PDF-1.7\n", 800_000, 9);
    b.write("Archive/Report.pdf", &edited);
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert!(a.files()["Archive/Report.pdf"] == edited);
    assert!(a.files() == b.files());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_corrupt_download_leaves_the_old_file_and_the_cursor() {
    let Pair {
        server: _server,
        proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = pair().await;
    let first = attachment(b"%PDF-1.7\n", 600_000, 3);
    a.write("Report.pdf", &first);
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert!(b.files()["Report.pdf"] == first);

    let second = attachment(b"%PDF-1.7\n", 650_000, 4);
    b.write("Report.pdf", &second);
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    // Every blob byte the laptop downloads through the proxy comes back
    // with its last byte flipped.
    proxy.tamper(Box::new(|path: &str, mut bytes: Vec<u8>| {
        if path.contains("/blobs/")
            && let Some(byte) = bytes.last_mut()
        {
            *byte ^= 1;
        }
        bytes
    }));
    assert!(sync_a.round(&mut service, 0).await.is_err());
    assert!(a.files()["Report.pdf"] == first, "the old file stays");

    // Once the downloads are honest, the same records apply.
    proxy.honest();
    sync_a.round(&mut service, 0).await.expect("a round");
    assert!(a.files()["Report.pdf"] == second);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_edits_of_one_attachment_keep_both_versions() {
    let Pair {
        server: _server,
        proxy: _proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = pair().await;
    let original = attachment(b"\x89PNG\r\n\x1a\n", 480_000, 7);
    a.write("Photo.png", &original);
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert!(b.files()["Photo.png"] == original);

    let laptop_version = attachment(b"\x89PNG\r\n\x1a\n", 500_000, 5);
    let desktop_version = attachment(b"\x89PNG\r\n\x1a\n", 520_000, 6);
    a.write("Photo.png", &laptop_version);
    b.write("Photo.png", &desktop_version);
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert!(
        a.files()["Photo.png"] == laptop_version,
        "neither file is overwritten"
    );
    assert!(b.files()["Photo.png"] == desktop_version);
    assert_eq!(sync_a.status().conflicts, 1);
    assert_eq!(sync_b.status().conflicts, 1);
    let conflict = sync_a.conflicts().pop().expect("the conflict");
    assert_eq!(conflict.branches.len(), 2);
    // Each device keeps the other's version in its review store.
    let kept = |folder: &sync_support::Folder, version: &[u8]| {
        let mut stack = vec![folder.path(".noura/sync")];
        while let Some(next) = stack.pop() {
            for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    stack.push(entry.path());
                } else if std::fs::read(entry.path()).is_ok_and(|b| b == version) {
                    return true;
                }
            }
        }
        false
    };
    assert!(kept(&a, &desktop_version));
    assert!(kept(&b, &laptop_version));
}

/// Whether any file under `dir` holds `needle`.
fn holds(dir: &std::path::Path, needle: &[u8]) -> bool {
    std::fs::read_dir(dir).unwrap().flatten().any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            holds(&path, needle)
        } else {
            // Windows refuses a file another thread holds locked, as an
            // open index.
            std::fs::read(&path)
                .is_ok_and(|bytes| bytes.windows(needle.len()).any(|window| window == needle))
        }
    })
}

/// No blob key sits in the folder, in the clear or as hexadecimal, while a
/// record waits in the outbox, after it went, or on the device that pulled
/// it: a copy of the folder opens no blob of the server's (§15, §21).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_blob_key_rests_in_the_folder() {
    let mut pair = pair().await;
    pair.a.write("Scan.pdf", &vec![7; 400_000]);
    pair.sync_a.capture().expect("signed into the outbox");
    let check = |sync: &app_core::sync::workspace::WorkspaceSync, folder: &sync_support::Folder| {
        let keys = sync.blob_keys_for_testing();
        assert!(!keys.is_empty(), "a key to look for");
        let journals = folder.path(".noura/sync");
        for key in keys {
            let raw = key.expose();
            assert!(!holds(&journals, raw));
            assert!(!holds(&journals, to_hex(raw).as_bytes()));
        }
    };
    check(&pair.sync_a, &pair.a);
    rounds(&mut pair).await;
    assert_eq!(pair.a.files(), pair.b.files());
    check(&pair.sync_a, &pair.a);
    check(&pair.sync_b, &pair.b);
}

/// A blob that went missing from the journal seals again after a restart
/// from the key in the record's payload (§14, §15).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_outbox_record_keeps_its_blob_key_in_its_payload() {
    let mut pair = pair().await;
    pair.a.write("Scan.pdf", &vec![7; 400_000]);
    pair.sync_a.capture().expect("signed into the outbox");
    let uploads = pair
        .a
        .path(".noura/sync")
        .join(pair.laptop.id().to_hex())
        .join("uploads");
    std::fs::remove_dir_all(&uploads).expect("the ciphertext goes");
    pair.sync_a.lose_saves();
    pair.sync_a = app_core::sync::workspace::WorkspaceSync::open(
        pair.a.engine.clone(),
        pair.laptop.credentials.clone(),
        pair.laptop.secrets(),
        &pair.a.registry,
    )
    .expect("the folder opens");
    rounds(&mut pair).await;
    assert_eq!(pair.a.files(), pair.b.files());
}

/// Files attached to a chat sync like any other, a copy of a note among
/// them, whose stable ID it holds too.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_attached_to_a_chat_sync_with_it() {
    let Pair {
        server: _server,
        proxy: _proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = pair().await;
    let note = b"---\nid: note_01j00000000000000000000001\ntype: note\n---\nBeds.\n";
    let photo = attachment(b"\x89PNG\r\n\x1a\n", 700_000, 1);
    a.write("Beds.md", note);
    a.write("Chats/garden--abc123/files/Beds.md", note);
    a.write("Chats/garden--abc123/files/photo.png", &photo);
    a.write("Chats/garden--abc123/files/raw.txt", b"\xff\xfe");
    for _ in 0..2 {
        sync_a.round(&mut service, 0).await.expect("a round");
        sync_b
            .round(&mut desktop.service, 0)
            .await
            .expect("a round");
    }
    assert_eq!(b.files()["Beds.md"], note);
    assert_eq!(b.files()["Chats/garden--abc123/files/Beds.md"], note);
    assert!(b.files()["Chats/garden--abc123/files/photo.png"] == photo);
    assert_eq!(b.files()["Chats/garden--abc123/files/raw.txt"], b"\xff\xfe");
    assert!(a.files() == b.files());
}

/// A note written while a large attachment goes up doesn't wait for it, and
/// the attachment still arrives, listed once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_passes_an_attachment_on_its_way_up() {
    let mut pair = pair().await;
    rounds(&mut pair).await;
    pair.sync_a.set_upload_turn(std::time::Duration::ZERO);
    let image = attachment(b"\x89PNG\r\n\x1a\n", 5_000_000, 3);
    pair.a.write("Images/Photo.png", &image);
    pair.a.write("Images/Second.png", &image[..3_000_000]);
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("a round");
    assert!(pair.sync_a.uploading());
    for number in 0..3 {
        let note = format!("Note {number}.md");
        pair.a.write(&note, b"# Written meanwhile\n");
        rounds(&mut pair).await;
        let held = pair.b.files();
        assert!(held.contains_key(&note), "{:?}", held.keys());
        if number == 0 {
            assert!(!held.contains_key("Images/Photo.png"));
        }
    }
    for _ in 0..12 {
        rounds(&mut pair).await;
    }
    assert!(!pair.sync_a.uploading());
    assert!(pair.sync_a.outbox().is_empty());
    assert!(pair.b.files() == pair.a.files());
    // An edit after the wait covers the record that went out.
    let edited = attachment(b"\x89PNG\r\n\x1a\n", 1_200_000, 9);
    pair.a.write("Images/Photo.png", &edited);
    for _ in 0..6 {
        rounds(&mut pair).await;
    }
    assert!(pair.b.files()["Images/Photo.png"] == edited);
    assert_eq!(pair.sync_b.status().conflicts, 0);
}

/// `pair` with a note both hold and a large attachment on its way down to
/// `b`, whose first round asked for some of it.
async fn with_a_download(size: usize) -> (Pair<sync_store_sqlite::SqliteBackend>, Vec<u8>) {
    let mut pair = pair().await;
    pair.a.write("Note.md", b"# Note\n");
    rounds(&mut pair).await;
    pair.sync_b.set_upload_turn(std::time::Duration::ZERO);
    let image = attachment(b"\x89PNG\r\n\x1a\n", size, 3);
    pair.a.write("Images/Photo.png", &image);
    rounds(&mut pair).await;
    assert!(pair.sync_b.files_on_their_way());
    assert!(!pair.b.files().contains_key("Images/Photo.png"));
    (pair, image)
}

/// Changes behind a large attachment show up before it's down, and this
/// device's own go out; the attachment then arrives whole.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn changes_pass_an_attachment_on_its_way_down() {
    let (mut pair, image) = with_a_download(12_000_000).await;
    pair.a.write("Behind.md", b"# Behind\n");
    pair.b.write("Own.md", b"# Own\n");
    rounds(&mut pair).await;
    assert!(pair.b.files().contains_key("Behind.md"));
    assert!(!pair.b.files().contains_key("Images/Photo.png"));
    rounds(&mut pair).await;
    assert!(pair.a.files().contains_key("Own.md"));
    for _ in 0..14 {
        rounds(&mut pair).await;
    }
    assert!(!pair.sync_b.files_on_their_way());
    assert!(pair.b.files()["Images/Photo.png"] == image);
    assert!(pair.a.files() == pair.b.files());
    assert_eq!(pair.sync_b.status().conflicts, 0);
}

/// An attachment that moves, changes or goes while it's on its way down
/// ends up as it last was.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_attachment_changed_on_its_way_down_arrives_as_it_is_now() {
    let edited = attachment(b"\x89PNG\r\n\x1a\n", 3_000_000, 8);
    for change in ["move", "edit", "shrink", "delete"] {
        let (mut pair, image) = with_a_download(5_000_000).await;
        match change {
            "move" => {
                std::fs::create_dir_all(pair.a.path("Kept")).unwrap();
                std::fs::rename(
                    pair.a.path("Images/Photo.png"),
                    pair.a.path("Kept/Photo.png"),
                )
                .unwrap();
            }
            "edit" => pair.a.write("Images/Photo.png", &edited),
            "shrink" => pair.a.write("Images/Photo.png", b"tiny"),
            _ => std::fs::remove_file(pair.a.path("Images/Photo.png")).unwrap(),
        }
        for _ in 0..12 {
            rounds(&mut pair).await;
        }
        assert!(pair.a.files() == pair.b.files(), "after {change}");
        assert_eq!(
            pair.b.files().get("Kept/Photo.png") == Some(&image),
            change == "move"
        );
        assert!(!pair.sync_b.files_on_their_way(), "after {change}");
        assert_eq!(pair.sync_b.status().conflicts, 0, "after {change}");
    }
}

/// A restart midway, and one that lost the note of the file just written,
/// end with one file on each side.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_attachment_on_its_way_down_survives_a_restart() {
    for written in [false, true] {
        let (mut pair, image) = with_a_download(5_000_000).await;
        if written {
            // The file reached disk, and the journal's save didn't.
            pair.b.write("Images/Photo.png", &image);
        }
        pair.sync_b.lose_saves();
        pair.sync_b = super::sync_crashes::reopened(&pair);
        pair.sync_b.set_upload_turn(std::time::Duration::ZERO);
        for _ in 0..10 {
            rounds(&mut pair).await;
        }
        assert!(pair.b.files()["Images/Photo.png"] == image);
        assert!(
            pair.a.files() == pair.b.files(),
            "{:?}",
            pair.a.files().keys()
        );
        assert_eq!(
            pair.b.files().keys().collect::<Vec<_>>(),
            ["Images/Photo.png", "Note.md", "Plan.md"],
            "written: {written}"
        );
    }
}

/// Single-segment, multi-segment, and run-blob uploads send zero `HEAD`
/// requests on the happy path, and still recover via `HEAD` on
/// `blob_offset_conflict` or a dropped `PATCH` response.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn blob_uploads_send_zero_head_requests_and_recover_via_head_on_conflict_or_drop() {
    use app_core::RunBlobSite;
    use app_core::sync::run_blobs::ServerRunBlobs;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use sync_protocol::codec::{Encode, Text};
    use sync_protocol::messages::ErrorBody;
    use sync_protocol::records::{LeaseState, RunLease, Signed, lease_id};
    use sync_protocol::types::Digest;
    use sync_store::Session;

    let mut pair = pair().await;
    rounds(&mut pair).await;

    // Happy path: one single-segment blob (~400 KB) and one multi-segment blob (~2.3 MB).
    pair.proxy.forget_recorded();
    let small = attachment(b"%PDF-1.7\n", 400_000, 11);
    let large = attachment(b"\x89PNG\r\n\x1a\n", 2_300_000, 12);
    pair.a.write("Docs/Small.pdf", &small);
    pair.a.write("Images/Large.png", &large);
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("happy upload round");
    let heads = pair
        .proxy
        .requests()
        .into_iter()
        .filter(|r| r.method == "HEAD" && r.path.contains("/blobs/"))
        .count();
    assert_eq!(heads, 0, "happy-path blob uploads must send zero HEADs");
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("peer pull");
    assert_eq!(pair.b.files()["Docs/Small.pdf"], small);
    assert_eq!(pair.b.files()["Images/Large.png"], large);

    // Run-blob happy path (multi-segment > 1 MiB): also zero HEAD requests.
    let workspace = pair.sync_a.workspace();
    let account = pair.laptop.credentials.account;
    let laptop = pair.laptop.id();
    let lease = lease_id(&workspace, "upload-speed-run");
    let session = Session {
        account,
        device: laptop,
        recovery: None,
    };
    let lease_record = Signed::sign(
        RunLease {
            workspace,
            lease,
            account,
            epoch: 1,
            holder: Some(laptop),
            previous: Digest::ZERO,
            ttl: 60,
            state: LeaseState::Held,
            signer: laptop,
        },
        pair.laptop.credentials.keys.signing(),
    );
    pair.server
        .store
        .put_lease(session, workspace, lease, lease_record)
        .await
        .expect("lease held");
    let temp = tempfile::tempdir().unwrap();
    let transport_a = ServerRunBlobs::new(
        &pair.proxy.base,
        &pair.laptop.credentials.session_token,
        temp.path(),
    )
    .unwrap();
    let site_a = RunBlobSite {
        workspace,
        account,
        keys: pair.laptop.credentials.keys.clone(),
        cards: pair.sync_a.account_cards(&account),
        transport: transport_a,
    };
    let recipients = site_a.all_cards();
    let run_payload = attachment(b"RUNBLOB", 1_400_000, 13);
    pair.proxy.forget_recorded();
    let site_upload = site_a.clone();
    let payload_upload = run_payload.clone();
    let recipients_upload = recipients.clone();
    tokio::task::spawn_blocking(move || {
        site_upload.upload_archive(lease, &payload_upload, &recipients_upload)
    })
    .await
    .unwrap()
    .expect("run blob upload");
    let run_heads = pair
        .proxy
        .requests()
        .into_iter()
        .filter(|r| r.method == "HEAD" && r.path.contains("/blobs/"))
        .count();
    assert_eq!(
        run_heads, 0,
        "happy-path run-blob upload must send zero HEADs"
    );

    // Conflict recovery: forge 409 blob_offset_conflict on the first PATCH.
    pair.proxy.forget_recorded();
    let conflicts = Arc::new(AtomicUsize::new(0));
    let seen = conflicts.clone();
    pair.proxy.forge(Box::new(move |method, path| {
        if method == "PATCH" && path.contains("/blobs/") && seen.fetch_add(1, Ordering::SeqCst) == 0
        {
            let body = ErrorBody {
                code: Text("blob_offset_conflict".into()),
                message: Text("offset mismatch".into()),
                detail: None,
                retry_after_seconds: None,
            }
            .to_bytes();
            return Some((409, body));
        }
        None
    }));
    let conflicted = attachment(b"%PDF-1.7\n", 1_500_000, 14);
    pair.a.write("Docs/Conflict.pdf", &conflicted);
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("recovered after blob_offset_conflict");
    pair.proxy.honest();
    let conflict_heads = pair
        .proxy
        .requests()
        .into_iter()
        .filter(|r| r.method == "HEAD" && r.path.contains("/blobs/"))
        .count();
    assert!(
        conflict_heads >= 1,
        "blob_offset_conflict must fall back to HEAD"
    );
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("peer pull");
    assert_eq!(pair.b.files()["Docs/Conflict.pdf"], conflicted);

    // Transient network drop: lose the response of the first PATCH after server stored it.
    pair.proxy.forget_recorded();
    let drops = Arc::new(AtomicUsize::new(0));
    let seen_drops = drops.clone();
    pair.proxy.lose(Box::new(move |method, path| {
        method == "PATCH"
            && path.contains("/blobs/")
            && seen_drops.fetch_add(1, Ordering::SeqCst) == 0
    }));
    let dropped = attachment(b"\x89PNG\r\n\x1a\n", 2_200_000, 15);
    pair.a.write("Images/Dropped.png", &dropped);
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("recovered after transient PATCH drop");
    pair.proxy.honest();
    let drop_heads = pair
        .proxy
        .requests()
        .into_iter()
        .filter(|r| r.method == "HEAD" && r.path.contains("/blobs/"))
        .count();
    assert!(
        drop_heads >= 1,
        "dropped PATCH response must fall back to HEAD"
    );
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("peer pull");
    assert_eq!(pair.b.files()["Images/Dropped.png"], dropped);
}

/// Multiple blobs upload concurrently (up to 4 in flight), progress stays
/// accurate without double-counting, and refusals (`quota_exceeded`,
/// `file_too_large`, `over_plan`) preserve deterministic outbox semantics.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_blob_uploads_stream_in_parallel_and_handle_refusals() {
    use std::collections::BTreeSet;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use sync_protocol::codec::{Bytes, Encode, Text};
    use sync_protocol::messages::{ErrorBody, FileTooLargeDetail};

    let mut pair = pair().await;
    rounds(&mut pair).await;

    // Hold the very first blob POST briefly to prove additional blob POSTs
    // arrive concurrently before the first one finishes, and verify live
    // progress stays accurate without double-counting.
    let seen_progress = Arc::new(std::sync::Mutex::new(Vec::new()));
    let record_progress = seen_progress.clone();
    pair.sync_a.set_progress_sink(Some(Arc::new(move |p| {
        if let Some(p) = p {
            record_progress.lock().unwrap().push(p);
        }
    })));
    pair.proxy.forget_recorded();
    let (arrived, release) = pair.proxy.hold("/blobs");
    for i in 0..5u8 {
        let data = attachment(b"%PDF-1.7\n", 400_000, 20 + i);
        pair.a.write(&format!("Batch/File{i}.pdf"), &data);
    }
    let proxy = &pair.proxy;
    let observer = async {
        arrived.notified().await;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut distinct_posts = 0usize;
        while std::time::Instant::now() < deadline {
            distinct_posts = proxy
                .requests()
                .into_iter()
                .filter(|r| r.method == "POST" && r.path.ends_with("/blobs"))
                .count();
            if distinct_posts >= 3 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        release.notify_one();
        distinct_posts
    };
    let (concurrent_posts, round_result) =
        tokio::join!(observer, pair.sync_a.round(&mut pair.service, 0));
    round_result.expect("concurrent batch round");
    assert!(
        concurrent_posts >= 3,
        "expected concurrent blob POSTs while first POST was held, saw {concurrent_posts}"
    );
    let snapshots = seen_progress.lock().unwrap().clone();
    let upload_snaps: Vec<_> = snapshots
        .iter()
        .filter(|p| p.phase == app_core::folder_sync::SyncProgressPhase::Uploading)
        .collect();
    assert!(
        !upload_snaps.is_empty(),
        "expected upload progress snapshots"
    );
    for snap in &upload_snaps {
        assert!(
            snap.done_bytes <= snap.total_bytes,
            "done_bytes must never exceed total_bytes (double-counting): {snap:?}"
        );
        assert!(
            snap.done_files <= snap.total_files,
            "done_files must never exceed total_files: {snap:?}"
        );
    }
    pair.sync_a.set_progress_sink(None);
    assert_eq!(pair.sync_a.status().pending, 0);
    assert_eq!(pair.sync_a.status().progress, None);
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("peer pull");
    assert_eq!(pair.b.files(), pair.a.files());

    // Refusal 1: `quota_exceeded` on two blobs in a concurrent wave while a
    // third blob and a note succeed.
    let quota_blobs = Arc::new(std::sync::Mutex::new(BTreeSet::<String>::new()));
    let q_refused = quota_blobs.clone();
    pair.proxy.forge(Box::new(move |method, path| {
        if method == "PATCH" && path.contains("/blobs/") {
            let mut set = q_refused.lock().unwrap();
            if set.len() < 2 {
                set.insert(path.to_owned());
            }
            if set.contains(path) {
                let body = ErrorBody {
                    code: Text("quota_exceeded".into()),
                    message: Text("workspace full".into()),
                    detail: None,
                    retry_after_seconds: None,
                }
                .to_bytes();
                return Some((507, body));
            }
        }
        None
    }));
    for i in 0..3u8 {
        pair.a.write(
            &format!("Quota/Q{i}.pdf"),
            &attachment(b"%PDF-1.7\n", 400_000, 40 + i),
        );
    }
    pair.a.write("Quota/Note.md", b"# Fits\n");
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("quota wave finishes");
    pair.proxy.honest();
    assert_eq!(pair.sync_a.status().waiting_for_space, 2);
    assert_eq!(pair.sync_a.status().pending, 0);
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("peer pull");
    assert_eq!(pair.b.files()["Quota/Note.md"], b"# Fits\n");
    // Remove the held-back quota files so later refusal sub-tests start clean.
    for i in 0..3u8 {
        let _ = std::fs::remove_file(pair.a.path(&format!("Quota/Q{i}.pdf")));
    }
    rounds(&mut pair).await;

    // Refusal 2: `file_too_large` on one blob in a concurrent wave records
    // `max_file`, drops the too-large file from outbox, and still uploads the
    // other file.
    let too_large_once = Arc::new(AtomicUsize::new(0));
    let seen_tl = too_large_once.clone();
    pair.proxy.forge(Box::new(move |method, path| {
        if method == "PATCH"
            && path.contains("/blobs/")
            && seen_tl.fetch_add(1, Ordering::SeqCst) == 0
        {
            let detail = FileTooLargeDetail {
                max_file_bytes: 500_000,
            }
            .to_bytes();
            let body = ErrorBody {
                code: Text("file_too_large".into()),
                message: Text("too large".into()),
                detail: Some(Bytes(detail)),
                retry_after_seconds: None,
            }
            .to_bytes();
            return Some((413, body));
        }
        None
    }));
    pair.a
        .write("Large/Big.pdf", &attachment(b"%PDF-1.7\n", 600_000, 50));
    pair.a
        .write("Large/Ok.pdf", &attachment(b"%PDF-1.7\n", 400_000, 51));
    pair.sync_a.capture().expect("capture");
    pair.sync_a
        .push_everything(&mut pair.service)
        .await
        .expect("file_too_large wave finishes");
    pair.proxy.honest();
    assert_eq!(pair.sync_a.status().max_file, Some(500_000));
    assert_eq!(pair.sync_a.status().pending, 0);
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("peer pull");
    let received_large = usize::from(pair.b.files().contains_key("Large/Big.pdf"))
        + usize::from(pair.b.files().contains_key("Large/Ok.pdf"));
    assert_eq!(
        received_large, 1,
        "only the non-refused blob should upload after file_too_large"
    );
    let _ = std::fs::remove_file(pair.a.path("Large/Big.pdf"));
    let _ = std::fs::remove_file(pair.a.path("Large/Ok.pdf"));
    rounds(&mut pair).await;

    // Refusal 3: `forbidden` on one blob in a concurrent wave invokes
    // `refused_at` cleanly (dropping from that outbox position onward and
    // keeping local files so a later round re-captures and delivers both).
    let forbidden_once = Arc::new(AtomicUsize::new(0));
    let seen_fb = forbidden_once.clone();
    pair.proxy.forge(Box::new(move |method, path| {
        if method == "PATCH"
            && path.contains("/blobs/")
            && seen_fb.fetch_add(1, Ordering::SeqCst) == 0
        {
            let body = ErrorBody {
                code: Text("forbidden".into()),
                message: Text("forbidden".into()),
                detail: None,
                retry_after_seconds: None,
            }
            .to_bytes();
            return Some((403, body));
        }
        None
    }));
    pair.a
        .write("Perm/A.pdf", &attachment(b"%PDF-1.7\n", 350_000, 55));
    pair.a
        .write("Perm/B.pdf", &attachment(b"%PDF-1.7\n", 350_000, 56));
    pair.sync_a.capture().expect("capture");
    let pushed = pair
        .sync_a
        .push_everything(&mut pair.service)
        .await
        .expect("forbidden refusal handled cleanly");
    assert!(
        pushed <= 1,
        "at least the refused blob must be dropped, pushed {pushed}"
    );
    assert_eq!(pair.sync_a.status().pending, 0);
    pair.proxy.honest();
    rounds(&mut pair).await;
    assert!(pair.b.files().contains_key("Perm/A.pdf"));
    assert!(pair.b.files().contains_key("Perm/B.pdf"));

    // Refusal 4: `over_plan` stops the wave and marks workspace over_plan.
    pair.proxy.forge(Box::new(move |method, path| {
        if method == "POST" && path.ends_with("/blobs") {
            let body = ErrorBody {
                code: Text("over_plan".into()),
                message: Text("over plan".into()),
                detail: None,
                retry_after_seconds: None,
            }
            .to_bytes();
            return Some((403, body));
        }
        None
    }));
    pair.a
        .write("Plan/A.pdf", &attachment(b"%PDF-1.7\n", 400_000, 60));
    pair.a
        .write("Plan/B.pdf", &attachment(b"%PDF-1.7\n", 400_000, 61));
    pair.sync_a.capture().expect("capture");
    pair.sync_a
        .push_everything(&mut pair.service)
        .await
        .expect("over_plan wave stops cleanly");
    pair.proxy.honest();
    assert!(pair.sync_a.status().over_plan);
    assert!(pair.sync_a.status().pending >= 2);
}

/// Idle bulk uploads run continuously within a generous turn without chopping
/// every second, while raising the transfer interrupt yields at the next
/// segment boundary so small notes pass immediately and the resumed upload
/// skips redundant `POST` and `HEAD` requests.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bulk_turn_uploads_continuously_when_idle_and_yields_on_interrupt() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    let mut pair = pair().await;
    rounds(&mut pair).await;

    let interrupt = Arc::new(AtomicBool::new(false));
    pair.sync_a.set_upload_turn(Duration::from_secs(15));
    pair.sync_a.set_transfer_interrupt(Some(interrupt.clone()));

    // Idle bulk upload: 4 multi-segment/single-segment files finish in one round.
    for i in 0..4u8 {
        pair.a.write(
            &format!("Idle/File{i}.bin"),
            &attachment(b"IDLE", 1_100_000, 70 + i),
        );
    }
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("idle bulk round");
    assert!(
        !pair.sync_a.uploading(),
        "idle bulk turn should finish all 4 files in one round"
    );
    assert_eq!(pair.sync_a.status().pending, 0);

    // Now raise interrupt as soon as the first PATCH of a 5 MB file hits the proxy.
    let big = attachment(b"YIELD", 5_000_000, 80);
    pair.a.write("Interrupt/Big.bin", &big);
    pair.a.write("Interrupt/Quick.md", b"# Urgent note\n");
    pair.proxy.forget_recorded();
    let flag = interrupt.clone();
    pair.proxy.forge(Box::new(move |method, path| {
        if method == "PATCH" && path.contains("/blobs/") {
            flag.store(true, Ordering::Relaxed);
        }
        None
    }));
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("interrupted round");
    pair.proxy.honest();
    assert!(
        pair.sync_a.uploading(),
        "interrupted transfer should yield before uploading all 5 segments"
    );
    let patches_first_round = pair
        .proxy
        .requests()
        .into_iter()
        .filter(|r| r.method == "PATCH" && r.path.contains("/blobs/"))
        .count();
    assert!(
        patches_first_round < 5,
        "expected early yield, sent {patches_first_round} PATCHes"
    );
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("peer pull");
    assert_eq!(
        pair.b.files()["Interrupt/Quick.md"],
        b"# Urgent note\n",
        "small note must pass ahead of interrupted attachment"
    );
    assert!(!pair.b.files().contains_key("Interrupt/Big.bin"));

    // Clear interrupt and finish in the next round: must resume directly with
    // PATCH (0 new POSTs and 0 HEADs).
    interrupt.store(false, Ordering::Relaxed);
    pair.proxy.forget_recorded();
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("resumed round");
    let posts_resumed = pair
        .proxy
        .requests()
        .into_iter()
        .filter(|r| r.method == "POST" && r.path.ends_with("/blobs"))
        .count();
    let heads_resumed = pair
        .proxy
        .requests()
        .into_iter()
        .filter(|r| r.method == "HEAD" && r.path.contains("/blobs/"))
        .count();
    assert_eq!(
        posts_resumed, 0,
        "in-session resume must skip redundant POST"
    );
    assert_eq!(heads_resumed, 0, "in-session resume must send zero HEADs");
    assert!(!pair.sync_a.uploading());
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("peer pull");
    assert_eq!(pair.b.files()["Interrupt/Big.bin"], big);
}
