//! Conflicts and collisions between two desktops (seam 4, sync-v2.md §16,
//! with the live-set rules of `sync-v2-live.json`): when both change one
//! file, neither version is overwritten, the other one waits in each
//! device's review store and status counts the conflict until you choose.
//! Identical branches aren't a conflict, a path-only change and a
//! content-only change merge, an edit against a delete keeps the edit and
//! asks, and two objects whose paths collide end at distinct names.

use crate::sync_support;
use std::path::PathBuf;

use sync_protocol::types::Id;
use sync_support::{Folder, Pair, pair};

/// Every file in `device`'s review store of conflict branches.
fn review_store(folder: &Folder, device: Id) -> Vec<Vec<u8>> {
    let dir: PathBuf = folder
        .path(".noura/sync")
        .join(device.to_hex())
        .join("conflicts");
    let mut found = Vec::new();
    let mut stack = vec![dir];
    while let Some(next) = stack.pop() {
        for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                stack.push(entry.path());
            } else {
                found.push(std::fs::read(entry.path()).unwrap());
            }
        }
    }
    found
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_edits_of_one_file_keep_both_until_you_choose() {
    let Pair {
        server: _server,
        proxy: _proxy,
        laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = pair().await;
    a.write("Plan.md", b"# Plan, as the laptop wrote it\n");
    b.write("Plan.md", b"# Plan, as the desktop wrote it\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");

    // Neither file got overwritten, and each device keeps the other one.
    assert_eq!(a.files()["Plan.md"], b"# Plan, as the laptop wrote it\n");
    assert_eq!(b.files()["Plan.md"], b"# Plan, as the desktop wrote it\n");
    assert_eq!(
        review_store(&a, laptop.id()),
        vec![b"# Plan, as the desktop wrote it\n".to_vec()]
    );
    assert_eq!(
        review_store(&b, desktop.id()),
        vec![b"# Plan, as the laptop wrote it\n".to_vec()]
    );
    assert_eq!(sync_a.status().conflicts, 1);
    assert_eq!(sync_b.status().conflicts, 1);

    // Another edit on the laptop covers only its own branch: the conflict
    // stays.
    a.write("Plan.md", b"# Plan, the laptop again\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(sync_b.status().conflicts, 1);
    assert_eq!(b.files()["Plan.md"], b"# Plan, as the desktop wrote it\n");

    // Choosing the desktop's version on the laptop covers every branch.
    let conflict = sync_a.conflicts().pop().expect("the conflict");
    let theirs = conflict
        .branches
        .iter()
        .find(|branch| branch.device == desktop.id())
        .expect("the desktop's branch")
        .key;
    sync_a.choose(conflict.rid, theirs).expect("chosen");
    assert_eq!(a.files()["Plan.md"], b"# Plan, as the desktop wrote it\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(sync_a.status().conflicts, 0);
    assert_eq!(sync_b.status().conflicts, 0);
    assert_eq!(a.files(), b.files());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn identical_edits_are_no_conflict_and_the_next_edit_covers_both() {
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
    a.write("Plan.md", b"# Plan, the same on both\n");
    b.write("Plan.md", b"# Plan, the same on both\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert_eq!(sync_a.status().conflicts, 0);
    assert_eq!(sync_b.status().conflicts, 0);

    a.write("Plan.md", b"# Plan, then the laptop\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(b.files()["Plan.md"], b"# Plan, then the laptop\n");
    assert_eq!(sync_b.status().conflicts, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_rename_and_an_edit_merge() {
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
    std::fs::rename(a.path("Plan.md"), a.path("Renamed.md")).unwrap();
    b.write("Plan.md", b"# Plan, edited on the desktop\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");

    let merged = std::collections::BTreeMap::from([(
        "Renamed.md".to_owned(),
        b"# Plan, edited on the desktop\n".to_vec(),
    )]);
    assert_eq!(a.files(), merged);
    assert_eq!(b.files(), merged);
    assert_eq!(sync_a.status().conflicts, 0);
    assert_eq!(sync_b.status().conflicts, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_against_a_delete_keeps_the_edit_and_asks() {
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
    std::fs::remove_file(a.path("Plan.md")).unwrap();
    b.write("Plan.md", b"# Plan, still wanted\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");

    assert_eq!(b.files()["Plan.md"], b"# Plan, still wanted\n");
    assert_eq!(
        a.files()["Plan.md"],
        b"# Plan, still wanted\n",
        "the edit comes back on the device that deleted it"
    );
    let conflict = sync_a.conflicts().pop().expect("the conflict asks");
    assert_eq!(conflict.branches.len(), 2);
    assert!(conflict.branches.iter().any(|b| b.path.is_none()));
    assert_eq!(sync_b.status().conflicts, 1);

    // Keeping the delete removes the file on both.
    let delete = conflict
        .branches
        .iter()
        .find(|b| b.path.is_none())
        .unwrap()
        .key;
    sync_a.choose(conflict.rid, delete).expect("chosen");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert!(a.files().is_empty());
    assert!(b.files().is_empty());
    assert_eq!(sync_b.status().conflicts, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_new_files_whose_paths_collide_end_at_distinct_names() {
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
    a.write("Notes/Idea.md", b"# The laptop's idea\n");
    b.write("notes/idea.md", b"# The desktop's idea\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");

    // Each device keeps its own folder's case, as a file system that
    // ignores case does; the files are the same.
    let folded = |files: std::collections::BTreeMap<String, Vec<u8>>| {
        files
            .into_iter()
            .map(|(path, bytes)| (path.to_lowercase(), bytes))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let files = a.files();
    assert_eq!(folded(files.clone()), folded(b.files()));
    // Another round changes nothing: no device moves a file back and forth.
    let before = (a.files(), b.files());
    let round = sync_a.round(&mut service, 0).await.expect("a round");
    assert_eq!(round.captured, 0);
    let round = sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(round.captured, 0);
    assert_eq!((a.files(), b.files()), before);
    let ideas: Vec<&Vec<u8>> = files
        .iter()
        .filter(|(path, _)| path.to_lowercase().contains("idea"))
        .map(|(_, bytes)| bytes)
        .collect();
    assert_eq!(ideas.len(), 2, "{:?}", files.keys().collect::<Vec<_>>());
    assert!(
        files.keys().any(|path| path.ends_with("dea (2).md")),
        "{:?}",
        files.keys().collect::<Vec<_>>()
    );
}

/// Both devices make a file with one name. One of them sees the other's step
/// aside, and deletes its own: the one that's left has its name everywhere.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_has_its_own_name_again_once_the_other_is_gone() {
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
    // Which of two files steps aside goes by their digests, so there are
    // several of each kind to meet both cases.
    let names: Vec<String> = (0..6)
        .flat_map(|n| [format!("Bonus {n}.png"), format!("Bonus {n}.md")])
        .collect();
    for name in &names {
        a.write(name, format!("the laptop's {name}\n").as_bytes());
        b.write(name, format!("the desktop's {name}\n").as_bytes());
    }
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    let mut aside = 0;
    for (path, bytes) in b.files() {
        if path.contains("Bonus") && bytes.starts_with(b"the desktop's") {
            aside += usize::from(!path.contains("(2)"));
            std::fs::remove_file(b.path(&path)).unwrap();
        }
    }
    assert!(aside > 0, "none of the laptop's files stepped aside");
    for _ in 0..3 {
        sync_b
            .round(&mut desktop.service, 0)
            .await
            .expect("a round");
        sync_a.round(&mut service, 0).await.expect("a round");
    }
    assert_eq!(b.files(), a.files());
    for name in &names {
        assert!(b.path(name).exists(), "{name}");
    }
}

/// A link rewrite after a rename is an ordinary edit of the linking file
/// (ADR 0005): against an edit of the same file on another device, both
/// versions stay and wait for you, as any two edits do. The device that
/// receives the rename doesn't rewrite the link a second time.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_link_rewrite_and_a_remote_edit_of_one_file_conflict_like_two_edits() {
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
    a.write(
        "Garden.md",
        b"---\nid: project_01jbcdefghjkmnpqrstvwxyz0h\ntype: project\n---\nBeds.\n",
    );
    a.write("Plan.md", b"Start with [[Garden]].\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(b.files()["Plan.md"], b"Start with [[Garden]].\n");

    a.engine.reconcile().unwrap();
    a.engine.move_file("Garden.md", "Backyard.md").unwrap();
    assert_eq!(a.files()["Plan.md"], b"Start with [[Backyard]].\n");
    b.write("Plan.md", b"Start with [[Garden]], then the paths.\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");

    assert_eq!(a.files()["Plan.md"], b"Start with [[Backyard]].\n");
    assert_eq!(
        b.files()["Plan.md"],
        b"Start with [[Garden]], then the paths.\n"
    );
    assert!(b.files().contains_key("Backyard.md"));
    assert_eq!(sync_a.status().conflicts, 1);
    assert_eq!(sync_b.status().conflicts, 1);
}

/// Two devices completing the same repeating task offline merge property by
/// property without creating a conflict, keeping edits made to other
/// properties and the body.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_devices_completing_a_repeating_task_merge_without_conflict() {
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
    let base = b"---\nid: task_01jbcdefghjkmnpqrstvwxyz0a\ntype: task\nstatus: todo\npriority: medium\ndue: 2026-12-21\nrepeat: FREQ=WEEKLY;BYDAY=MO\n---\nWater the plants.\n";
    a.write("tasks/Water.md", base);
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("b round");
    assert_eq!(b.files()["tasks/Water.md"], base);

    // Device A completes the 2026-12-21 occurrence offline.
    a.write(
        "tasks/Water.md",
        b"---\nid: task_01jbcdefghjkmnpqrstvwxyz0a\ntype: task\nstatus: todo\npriority: medium\ndue: 2026-12-28\nrepeat: FREQ=WEEKLY;BYDAY=MO\nrepeat_log:\n- 2026-12-21 done 2026-12-21T10:00:00Z\n---\nWater the plants.\n",
    );
    // Device B also completes 2026-12-21 offline, raises priority, and edits the body.
    b.write(
        "tasks/Water.md",
        b"---\nid: task_01jbcdefghjkmnpqrstvwxyz0a\ntype: task\nstatus: todo\npriority: high\ndue: 2026-12-28\nrepeat: FREQ=WEEKLY;BYDAY=MO\nrepeat_log:\n- 2026-12-21 done 2026-12-21T10:05:00Z\n---\nWater the plants and ferns.\n",
    );

    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("b round");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("b round");

    assert_eq!(sync_a.status().conflicts, 0);
    assert_eq!(sync_b.status().conflicts, 0);
    assert_eq!(a.files()["tasks/Water.md"], b.files()["tasks/Water.md"]);
    let merged = String::from_utf8(a.files()["tasks/Water.md"].clone()).unwrap();
    assert!(merged.contains("due: 2026-12-28"), "{merged}");
    assert!(merged.contains("priority: high"), "{merged}");
    assert_eq!(
        merged.matches("2026-12-21 done").count(),
        1,
        "completion logged once: {merged}"
    );
    assert!(
        merged.ends_with("Water the plants and ferns.\n"),
        "{merged}"
    );
}

/// Separate exception and occurrence edits to a repeating event on two
/// offline devices combine without conflict.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn repeating_event_exceptions_and_changes_merge_across_devices() {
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
    let base = b"---\nid: event_01jbcdefghjkmnpqrstvwxyz1b\ntype: event\ncalendar: calendar_01jbcdefghjkmnpqrstvwxyz0b\nstart: 2026-10-21T18:00:00-04:00\nend: 2026-10-21T19:00:00-04:00\nrepeat: FREQ=WEEKLY;BYDAY=WE\ntime_zone: America/Toronto\n---\nBring water.\n";
    a.write("Events/Rowing.md", base);
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("b round");

    a.write(
        "Events/Rowing.md",
        b"---\nid: event_01jbcdefghjkmnpqrstvwxyz1b\ntype: event\ncalendar: calendar_01jbcdefghjkmnpqrstvwxyz0b\nstart: 2026-10-21T18:00:00-04:00\nend: 2026-10-21T19:00:00-04:00\nrepeat: FREQ=WEEKLY;BYDAY=WE\nrepeat_except:\n- 2026-10-28\ntime_zone: America/Toronto\n---\nBring water.\n",
    );
    b.write(
        "Events/Rowing.md",
        b"---\nid: event_01jbcdefghjkmnpqrstvwxyz1b\ntype: event\ncalendar: calendar_01jbcdefghjkmnpqrstvwxyz0b\nstart: 2026-10-21T18:00:00-04:00\nend: 2026-10-21T19:00:00-04:00\nrepeat: FREQ=WEEKLY;BYDAY=WE\nrepeat_changes:\n- date: 2026-11-04\n  title: Regatta\ntime_zone: America/Toronto\n---\nBring water.\n",
    );

    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("b round");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("b round");

    assert_eq!(sync_a.status().conflicts, 0);
    assert_eq!(sync_b.status().conflicts, 0);
    assert_eq!(a.files()["Events/Rowing.md"], b.files()["Events/Rowing.md"]);
    let merged = String::from_utf8(a.files()["Events/Rowing.md"].clone()).unwrap();
    assert!(merged.contains("2026-10-28"), "{merged}");
    assert!(merged.contains("Regatta"), "{merged}");
}

/// Completing a repeating task on one device while manually moving its due
/// date on another device still surfaces as a conflict for a person to choose.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_completion_and_a_manual_reschedule_still_surface_a_conflict() {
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
    let base = b"---\nid: task_01jbcdefghjkmnpqrstvwxyz0c\ntype: task\nstatus: todo\ndue: 2026-12-21\nrepeat: FREQ=WEEKLY;BYDAY=MO\n---\n";
    a.write("tasks/Rent.md", base);
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("b round");

    // Device A completes the occurrence; device B manually reschedules it.
    a.write(
        "tasks/Rent.md",
        b"---\nid: task_01jbcdefghjkmnpqrstvwxyz0c\ntype: task\nstatus: todo\ndue: 2026-12-28\nrepeat: FREQ=WEEKLY;BYDAY=MO\nrepeat_log:\n- 2026-12-21 done 2026-12-21T10:00:00Z\n---\n",
    );
    b.write(
        "tasks/Rent.md",
        b"---\nid: task_01jbcdefghjkmnpqrstvwxyz0c\ntype: task\nstatus: todo\ndue: 2026-12-24\nrepeat: FREQ=WEEKLY;BYDAY=MO\n---\n",
    );

    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("b round");
    sync_a.round(&mut service, 0).await.expect("a round");

    assert_eq!(sync_a.status().conflicts, 1);
    assert_eq!(sync_b.status().conflicts, 1);
}
