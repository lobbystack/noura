//! Run scratch archives (ADR 0013, sync-v2.md §35): base and delta
//! archives rebuild a scratch folder, a base follows 20 MB or 10 minutes
//! between steps, hashes are checked before unpacking, paths stay inside,
//! and undo copies travel to a second engine.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use app_core::RunBlobSite;
use app_core::sync::run_blobs::ServerRunBlobs;
use orb_runtime::archive::{
    ArchiveIndex, ArchiveKind, BaseSchedule, EntryKind, RebuildableFolder, RunArchiveHashes,
    changed_bytes, check_hash, detect_rebuildable, hash_bytes, pack_base, pack_delta, read_index,
    unpack,
};
use sync_protocol::records::{LeaseState, RunLease, Signed, lease_id};
use sync_protocol::types::Digest;
use sync_store::Session;

fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            let meta = std::fs::symlink_metadata(&path).unwrap();
            if meta.file_type().is_symlink() {
                out.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    format!("->{}", std::fs::read_link(&path).unwrap().display()).into_bytes(),
                );
            } else if meta.is_dir() {
                stack.push(path);
            } else {
                out.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    std::fs::read(&path).unwrap(),
                );
            }
        }
    }
    out
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn base_and_delta_rebuild_the_folder() {
    let source = tempfile::tempdir().unwrap();
    let scratch = source.path().join("scratch");
    let undo = source.path().join("undo");
    write(&scratch.join("notes/a.md"), b"alpha\n");
    write(&scratch.join("notes/b.md"), b"beta\n");
    write(&scratch.join("deleted.txt"), b"gone soon\n");
    write(&scratch.join("package-lock.json"), b"{}\n");
    write(
        &scratch.join("node_modules/pkg/index.js"),
        b"module.exports = 1\n",
    );
    write(&scratch.join("uv.lock"), b"version = 1\n");
    write(&scratch.join(".venv/lib/x.py"), b"x = 1\n");
    write(&scratch.join("requirements.txt"), b"requests\n");
    write(&scratch.join(".venv2/keep.txt"), b"keep\n");
    write(&scratch.join(".cache/tmp.bin"), b"cache\n");
    write(&undo.join("0123"), b"before\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink("a.md", scratch.join("notes/link.md")).unwrap();

    let base_bytes = pack_base(&scratch, Some(&undo), &[]).unwrap();
    let hash = hash_bytes(&base_bytes);
    check_hash(&base_bytes, &hash).unwrap();
    assert!(matches!(
        check_hash(&base_bytes, &"0".repeat(64)),
        Err(orb_runtime::archive::ArchiveError::HashMismatch)
    ));
    let base_index = read_index(&base_bytes).unwrap();
    assert_eq!(base_index.kind, ArchiveKind::Base);
    assert_eq!(base_index.version, orb_runtime::archive::ARCHIVE_VERSION);
    // The rebuildable folders are listed with lockfiles and commands and
    // left out of the archive.
    let rebuildable = detect_rebuildable(&scratch, &[]);
    assert_eq!(rebuildable.len(), 3, "{rebuildable:?}");
    let find = |path: &str| rebuildable.iter().find(|r| r.path == path).unwrap();
    assert_eq!(find("node_modules").command, "npm ci");
    assert_eq!(find("node_modules").lockfile, "package-lock.json");
    assert_eq!(find(".venv").command, "uv sync");
    assert_eq!(find(".venv").lockfile, "uv.lock");
    assert_eq!(find(".cache").command, "");
    assert_eq!(find(".cache").lockfile, "");
    assert!(base_index.entries.iter().all(|e| {
        !e.path.starts_with("scratch/node_modules/")
            && !e.path.starts_with("scratch/.venv/")
            && !e.path.starts_with("scratch/.cache/")
    }));
    // The index records each file's path, size, time and hash.
    let file = base_index
        .entries
        .iter()
        .find(|e| e.path == "scratch/notes/a.md")
        .unwrap();
    assert_eq!(file.kind, EntryKind::File);
    assert_eq!(file.size, 6);
    assert_eq!(file.hash, hash_bytes(b"alpha\n"));
    assert!(file.time > 0);
    // A symlink is an indexed link entry.
    #[cfg(unix)]
    {
        let link = base_index
            .entries
            .iter()
            .find(|e| e.path == "scratch/notes/link.md")
            .unwrap();
        assert_eq!(link.kind, EntryKind::Symlink);
        assert_eq!(link.link_target.as_deref(), Some("a.md"));
    }

    // Change one file, add one, delete one after the base.
    write(&scratch.join("notes/a.md"), b"alpha changed\n");
    write(&scratch.join("notes/c.md"), b"gamma\n");
    std::fs::remove_file(scratch.join("deleted.txt")).unwrap();
    write(&undo.join("4567"), b"later\n");
    let delta_bytes = pack_delta(&base_index, &scratch, Some(&undo), &[]).unwrap();
    let delta_index = read_index(&delta_bytes).unwrap();
    assert_eq!(delta_index.kind, ArchiveKind::Delta);
    assert_eq!(delta_index.deleted, vec!["scratch/deleted.txt".to_owned()]);
    assert!(
        delta_index
            .entries
            .iter()
            .any(|e| e.path == "scratch/notes/a.md")
    );
    assert!(
        delta_index
            .entries
            .iter()
            .any(|e| e.path == "scratch/notes/c.md")
    );
    assert!(
        !delta_index
            .entries
            .iter()
            .any(|e| e.path == "scratch/notes/b.md"),
        "unchanged files stay out of the delta"
    );
    assert_eq!(changed_bytes(&scratch, Some(&base_index), &[]), 14 + 6 + 10);

    // Unpacking base and delta into an empty folder, then rebuilding the
    // listed folders, gives the source's files byte for byte.
    let target = tempfile::tempdir().unwrap();
    let out_scratch = target.path().join("scratch");
    let out_undo = target.path().join("undo");
    unpack(&base_bytes, &out_scratch, Some(&out_undo)).unwrap();
    assert!(!out_scratch.join("node_modules").exists());
    assert!(!out_scratch.join(".venv").exists());
    unpack(&delta_bytes, &out_scratch, Some(&out_undo)).unwrap();
    assert!(!out_scratch.join("deleted.txt").exists());
    // Simulate the destination's rebuild commands.
    write(
        &out_scratch.join("node_modules/pkg/index.js"),
        b"module.exports = 1\n",
    );
    write(&out_scratch.join(".venv/lib/x.py"), b"x = 1\n");
    let excluded = |path: &String| {
        path.starts_with("node_modules/")
            || path.starts_with(".venv/")
            || path.starts_with(".cache/")
    };
    let mut source_files = files(&scratch);
    source_files.retain(|path, _| !excluded(path));
    let mut out_files = files(&out_scratch);
    out_files.retain(|path, _| !excluded(path));
    assert_eq!(out_files, source_files);
    assert_eq!(files(&out_undo), files(&undo));
    #[cfg(unix)]
    assert!(
        std::fs::symlink_metadata(out_scratch.join("notes/link.md"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    // A rebuilt folder's contents match the source too after rebuilding.
    assert_eq!(
        std::fs::read(out_scratch.join("node_modules/pkg/index.js")).unwrap(),
        b"module.exports = 1\n"
    );
    // A `pip install -r` folder is detected too.
    let pip_root = tempfile::tempdir().unwrap();
    write(&pip_root.path().join("requirements.txt"), b"x\n");
    write(&pip_root.path().join(".venv/bin/python"), b"bin");
    let found = detect_rebuildable(
        pip_root.path(),
        &[RebuildableFolder {
            path: "custom".into(),
            lockfile: "custom.lock".into(),
            command: "make custom".into(),
        }],
    );
    let pip = found.iter().find(|r| r.path == ".venv").unwrap();
    assert_eq!(pip.command, "pip install -r requirements.txt");
    assert_eq!(pip.lockfile, "requirements.txt");
    assert!(found.iter().any(|r| r.path == "custom"));
}

#[test]
fn base_timing() {
    let mut schedule = BaseSchedule::new(1_000);
    schedule.begin_step();
    assert!(!schedule.end_step(1_100, 19 * 1024 * 1024));
    assert!(!schedule.due(1_599));
    // 20 MB of changes makes a base due, but never during a step.
    schedule.begin_step();
    assert!(!schedule.due(1_100));
    assert!(schedule.end_step(1_100, 1024 * 1024));
    // After a base nothing is due before 20 MB or 10 minutes.
    assert!(!schedule.due(1_699));
    // The 10 minute rule fires with no changes, never during a step.
    schedule.begin_step();
    assert!(!schedule.due(1_700));
    assert!(schedule.end_step(1_700, 0));
    // A new base after 20 MB of changes in one step boundary.
    let mut changes = BaseSchedule::new(0);
    changes.begin_step();
    assert!(!changes.end_step(1, 20 * 1024 * 1024 - 1));
    assert!(changes.end_step(2, 1));
    // The timing is driven by a fake clock; no wall clock is read.
    let mut fake = BaseSchedule::new(1_760_000_000);
    for second in 1..=599 {
        assert!(!fake.due(1_760_000_000 + second));
    }
    assert!(fake.due(1_760_000_600));
}

#[test]
fn hashes_are_checked() {
    let source = tempfile::tempdir().unwrap();
    write(&source.path().join("a.txt"), b"archive bytes\n");
    let base = pack_base(source.path(), None, &[]).unwrap();
    let base_hash = hash_bytes(&base);
    let hashes = RunArchiveHashes::from_values(Some(&base_hash), None, Some(&"1".repeat(64)));
    hashes.check_base(&base).unwrap();
    assert!(hashes.check_delta(&base).is_err(), "no delta is named");
    assert!(
        hashes.check_browser_state(b"not the state").is_err(),
        "a browser state whose hash differs is refused"
    );
    let mut wrong = hashes.clone();
    wrong.base = Some("f".repeat(64));
    assert!(wrong.check_base(&base).is_err());
    let mut tampered = base.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 1;
    assert!(hashes.check_base(&tampered).is_err());
    // The run record refuses a malformed archive hash.
    let record_markdown = "---\nid: orb-run_01jd8x3k9q2m7v4c6b1n0p5r8h\ntype: orb-run\norb_id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t\nchat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\nstarted_by: you\nstatus: running\nbase_archive: not-a-hash\n---\n";
    match workspace_format::parse_markdown(
        "Orbs/Meetings/Runs/2026-12-15/orb-run_01jd8x3k9q2m7v4c6b1n0p5r8h.md",
        record_markdown.as_bytes(),
    ) {
        workspace_format::ParsedMarkdown::Managed(object) => {
            assert_eq!(
                workspace_format::orb::read_orb_run(&object)
                    .unwrap_err()
                    .code,
                "invalid_hash"
            );
        }
        other => panic!("{other:?}"),
    }
    let _: Option<ArchiveIndex> = None;
}

#[test]
fn paths_stay_inside() {
    let source = tempfile::tempdir().unwrap();
    let scratch = source.path().join("scratch");
    write(&scratch.join("dir/inside.txt"), b"inside\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink("dir/inside.txt", scratch.join("link.txt")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("../../outside", scratch.join("dir/escape")).unwrap();
    // Packing a symlink that points outside the folder records it as a
    // link, and unpacking refuses it rather than following it out.
    let base = pack_base(&scratch, None, &[]).unwrap();
    #[cfg(unix)]
    let index = read_index(&base).unwrap();
    #[cfg(unix)]
    assert!(
        index
            .entries
            .iter()
            .any(|e| e.path == "scratch/dir/escape" && e.kind == EntryKind::Symlink)
    );
    let target = tempfile::tempdir().unwrap();
    let out = target.path().join("out");
    let result = unpack(&base, &out, None);
    #[cfg(unix)]
    {
        assert!(result.is_err(), "an escaping symlink is refused");
        assert!(!target.path().join("outside").exists());
    }
    #[cfg(not(unix))]
    let _ = result;
    // A safe symlink unpacks as a link inside the folder, never through it.
    let safe = tempfile::tempdir().unwrap();
    let safe_scratch = safe.path().join("scratch");
    write(&safe_scratch.join("dir/inside.txt"), b"inside\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink("dir/inside.txt", safe_scratch.join("link.txt")).unwrap();
    let safe_base = pack_base(&safe_scratch, None, &[]).unwrap();
    let dest = tempfile::tempdir().unwrap();
    let dest_scratch = dest.path().join("out");
    unpack(&safe_base, &dest_scratch, None).unwrap();
    #[cfg(unix)]
    {
        let meta = std::fs::symlink_metadata(dest_scratch.join("link.txt")).unwrap();
        assert!(meta.file_type().is_symlink());
        assert_eq!(
            std::fs::read_link(dest_scratch.join("link.txt")).unwrap(),
            std::path::PathBuf::from("dir/inside.txt")
        );
    }

    // A tar whose entry path contains `..` is refused before writing.
    let bad = tempfile::tempdir().unwrap();
    let index = ArchiveIndex {
        version: orb_runtime::archive::ARCHIVE_VERSION,
        kind: ArchiveKind::Base,
        entries: vec![orb_runtime::archive::ArchiveEntry {
            path: "scratch/../escape.txt".into(),
            kind: EntryKind::File,
            size: 4,
            time: 0,
            hash: hash_bytes(b"evil"),
            link_target: None,
        }],
        deleted: Vec::new(),
        rebuildable: Vec::new(),
    };
    let index_bytes = serde_json::to_vec(&index).unwrap();
    let raw_entry = |name: &str, data: &[u8]| -> Vec<u8> {
        let mut header = [0u8; 512];
        let name_bytes = name.as_bytes();
        header[..name_bytes.len()].copy_from_slice(name_bytes);
        header[100..107].copy_from_slice(b"0000600");
        header[108..115].copy_from_slice(b"0000000");
        header[116..123].copy_from_slice(b"0000000");
        let size = format!("{:011o}", data.len());
        header[124..135].copy_from_slice(size.as_bytes());
        header[136..147].copy_from_slice(b"00000000000");
        header[148..156].fill(b' ');
        header[156] = b'0';
        header[257..263].copy_from_slice(b"ustar\0");
        header[263..265].copy_from_slice(b"00");
        let sum: u32 = header.iter().map(|b| u32::from(*b)).sum();
        let checksum = format!("{:06o}\0 ", sum);
        header[148..156].copy_from_slice(checksum.as_bytes());
        let mut out = header.to_vec();
        out.extend_from_slice(data);
        out.resize(out.len().div_ceil(512) * 512, 0);
        out
    };
    let mut tar_bytes = raw_entry("index.json", &index_bytes);
    tar_bytes.extend_from_slice(&raw_entry("scratch/../escape.txt", b"evil"));
    tar_bytes.extend_from_slice(&[0u8; 1024]);
    let mut encoder = zstd::stream::write::Encoder::new(Vec::new(), 3).unwrap();
    encoder.write_all(&tar_bytes).unwrap();
    let compressed = encoder.finish().unwrap();
    let out = bad.path().join("out");
    let refused = unpack(&compressed, &out, None);
    assert!(refused.is_err(), "a .. path is refused");
    assert!(!bad.path().join("escape.txt").exists());
    assert!(!out.exists() || !out.join("escape.txt").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_travels() {
    use crate::sync_support;

    let mut pair = sync_support::pair().await;
    let workspace = pair.sync_a.workspace();
    let account = pair.laptop.credentials.account;
    let laptop = pair.laptop.id();
    let desktop = pair.desktop.id();
    let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b";
    let note = "Notes/Plan.md";
    let original = b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8a\ntype: note\n---\nPlant in spring.\n";
    let edited = b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8a\ntype: note\n---\nPlant in autumn.\n";
    let record = "Orbs/Meetings/Runs/2026-12-15/orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b.md";
    let record_md = format!(
        "---\nid: {run}\ntype: orb-run\norb_id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t\nchat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\nstarted_by: you\nstatus: succeeded\n---\n"
    );
    pair.a.write(note, original);
    pair.a.write(record, record_md.as_bytes());
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("pushed");
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("pulled");
    assert_eq!(
        std::fs::read(pair.b.path(note)).unwrap(),
        original,
        "the note synced first"
    );

    // The first engine makes the run's change inside a run scope, which
    // logs it in the run record and keeps undo copies in its workspace.
    let key = "0".repeat(64);
    let engine = pair.a.engine.clone();
    {
        let _scope = engine
            .open_run_scope(run, &key, Some(record))
            .expect("run scope");
        let read = engine.read_raw_markdown(note).unwrap();
        engine
            .save_raw_markdown(local_core::RawSaveInput {
                relative_path: note.to_owned(),
                base_revision: read.revision,
                local_body: read.body.replace("spring", "autumn"),
                base_body: read.body,
            })
            .unwrap();
    }
    let undo_a = engine.undo_folder_path(run).unwrap();
    assert!(undo_a.is_dir(), "the first engine holds the undo copy");
    // Sync the edited note and its run record to the second engine.
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("pushed change");
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("pulled change");
    assert_eq!(std::fs::read(pair.b.path(note)).unwrap(), edited);
    assert!(!pair.b.engine.has_undo_folder(run));

    // A base archive of the first engine's scratch folder, undo copies
    // included, uploads as a run blob of a lease and downloads on the
    // second engine.
    let scratch_a = tempfile::tempdir().unwrap();
    write(&scratch_a.path().join("work.txt"), b"scratch state\n");
    let archive = pack_base(scratch_a.path(), Some(&undo_a), &[]).unwrap();
    let archive_hash = hash_bytes(&archive);
    let lease = lease_id(&workspace, run);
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
        &pair.server.base,
        &pair.laptop.credentials.session_token,
        temp.path(),
    )
    .unwrap();
    let cards_a = pair.sync_a.account_cards(&account);
    let site_a = RunBlobSite {
        workspace,
        account,
        keys: pair.laptop.credentials.keys.clone(),
        cards: cards_a,
        transport: transport_a,
    };
    let recipients = site_a.all_cards();
    assert!(recipients.iter().any(|card| card.device == desktop));
    let site_a_upload = site_a.clone();
    let archive_upload = archive.clone();
    let recipients_upload = recipients.clone();
    let (hash, _blob_ref) = tokio::task::spawn_blocking(move || {
        site_a_upload.upload_archive(lease, &archive_upload, &recipients_upload)
    })
    .await
    .unwrap()
    .unwrap();
    assert_eq!(hash, archive_hash);

    let transport_b = ServerRunBlobs::new(
        &pair.server.base,
        &pair.desktop.credentials.session_token,
        temp.path(),
    )
    .unwrap();
    let site_b = RunBlobSite {
        workspace,
        account,
        keys: pair.desktop.credentials.keys.clone(),
        cards: pair.sync_b.account_cards(&account),
        transport: transport_b,
    };
    let site_b_download = site_b.clone();
    let hash_download = hash.clone();
    let downloaded = tokio::task::spawn_blocking(move || {
        site_b_download.download_archive(lease, &hash_download)
    })
    .await
    .unwrap()
    .unwrap();
    assert_eq!(hash_bytes(&downloaded), hash);
    let scratch_b = tempfile::tempdir().unwrap();
    let scratch_b_dir = scratch_b.path().join("scratch");
    let undo_b = pair.b.engine.undo_folder_path(run).unwrap();
    let index = unpack(&downloaded, &scratch_b_dir, Some(&undo_b)).unwrap();
    assert!(index.entries.iter().any(|e| e.path == "scratch/work.txt"));
    assert_eq!(
        std::fs::read(scratch_b_dir.join("work.txt")).unwrap(),
        b"scratch state\n"
    );
    assert!(pair.b.engine.has_undo_folder(run));

    // Undo run on the second engine reverses the change the run made on
    // the first.
    let report = pair
        .b
        .engine
        .undo_run(run, Some(record))
        .expect("undo on the second engine");
    assert_eq!(report.undone, vec![note.to_owned()]);
    assert!(report.kept.is_empty(), "{report:?}");
    assert_eq!(
        std::fs::read(pair.b.path(note)).unwrap(),
        original,
        "the second engine puts the original bytes back"
    );
}
