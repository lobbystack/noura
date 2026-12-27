//! Skills and sync (v1.md, Skills; sync-v2.md §9, §13): the folders in
//! `.agents/skills` reach the other device byte for byte as `skill_file`
//! records, and that device's runs load a skill once the synced list turns
//! it on with the hash its files have there. Moves, deletes, conflicts and
//! collisions go as for any file. A reader that doesn't know the
//! `skill_file` kind, as Noura 0.4.8 doesn't, keeps syncing everything
//! else, leaves the skills alone and never deletes them.

use crate::sync_support;

use app_core::skills;
use sync_support::{Pair, pair};

const SKILL: &str = ".agents/skills/pdf-forms/SKILL.md";
const SKILL_FILE: &[u8] =
    b"---\nname: pdf-forms\ndescription: Fill PDF forms from notes.\n---\nRead the form first.\n";
const SCRIPT: &str = ".agents/skills/pdf-forms/scripts/fill.py";

/// The files under `.agents` in `files`.
fn agents(
    files: std::collections::BTreeMap<String, Vec<u8>>,
) -> std::collections::BTreeMap<String, Vec<u8>> {
    files
        .into_iter()
        .filter(|(path, _)| path.starts_with(".agents/"))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_skill_reaches_the_other_device_and_its_runs_once_the_list_turns_it_on() {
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
    a.write(SKILL, SKILL_FILE);
    a.write(SCRIPT, b"print('fill')\n");
    a.write(".agents/skills/pdf-forms/.DS_Store", b"finder");
    a.write(".agents/other/notes.md", b"# Not a skill\n");
    a.write(".vscode/settings.json", b"{}\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");

    assert_eq!(
        agents(b.files()),
        std::collections::BTreeMap::from([
            (SKILL.to_owned(), SKILL_FILE.to_vec()),
            (SCRIPT.to_owned(), b"print('fill')\n".to_vec()),
        ])
    );
    assert!(!b.path(".vscode").exists());
    // A skill this device never saw starts off.
    let rows = skills::rows(&b.engine).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].on && !rows[0].changed);
    assert!(skills::in_runs(&b.engine).is_empty());
    assert_eq!(
        rows[0].hash,
        skills::rows(&a.engine).unwrap()[0].hash,
        "the skill keeps its hash on the other device"
    );

    // The laptop turns it on, and the desktop's runs load it.
    skills::set_on(&a.engine, "pdf-forms", true).unwrap();
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(skills::in_runs(&b.engine), ["pdf-forms"]);
    assert_eq!(skills::in_runs(&a.engine), ["pdf-forms"]);
    assert!(
        sync_a.status().skipped.is_empty(),
        "{:?}",
        sync_a.status().skipped
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_skill_moves_and_goes_as_any_file() {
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
    a.write(SKILL, SKILL_FILE);
    a.write(SCRIPT, b"print('fill')\n");
    a.write("Notes/Steps.md", b"# Steps\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");

    // The laptop renames the skill's folder, moves its script out to
    // Notes and a note into the skill.
    std::fs::rename(
        a.path(".agents/skills/pdf-forms"),
        a.path(".agents/skills/forms"),
    )
    .unwrap();
    std::fs::rename(
        a.path(".agents/skills/forms/scripts/fill.py"),
        a.path("Notes/fill.py"),
    )
    .unwrap();
    std::fs::rename(
        a.path("Notes/Steps.md"),
        a.path(".agents/skills/forms/steps.md"),
    )
    .unwrap();
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    let moved = std::collections::BTreeMap::from([
        (
            ".agents/skills/forms/SKILL.md".to_owned(),
            SKILL_FILE.to_vec(),
        ),
        (
            ".agents/skills/forms/steps.md".to_owned(),
            b"# Steps\n".to_vec(),
        ),
        ("Notes/fill.py".to_owned(), b"print('fill')\n".to_vec()),
        ("Plan.md".to_owned(), b"# Plan\n".to_vec()),
    ]);
    assert_eq!(a.files(), moved);
    assert_eq!(b.files(), moved);
    assert!(!b.path(".agents/skills/pdf-forms").exists());

    // Deleting the skill on the desktop deletes it on the laptop.
    std::fs::remove_dir_all(b.path(".agents/skills/forms")).unwrap();
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert!(agents(a.files()).is_empty(), "{:?}", a.files().keys());
    // The empty `scripts` folder the laptop's own move left stays.
    assert!(skills::in_runs(&a.engine).is_empty());
    assert_eq!(sync_a.status().conflicts, 0);
    assert_eq!(sync_b.status().conflicts, 0);
}

/// A skill's folder that doesn't open keeps what it holds, and a note you
/// delete elsewhere goes on every device.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_skill_folder_that_doesnt_open_stops_only_itself() {
    use std::os::unix::fs::PermissionsExt;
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
    a.write(SKILL, SKILL_FILE);
    a.write("Old.md", b"# Old\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert!(b.path("Old.md").exists());

    let folder = a.path(".agents/skills/pdf-forms");
    let mode = |mode| std::fs::set_permissions(&folder, PermissionsExt::from_mode(mode)).unwrap();
    mode(0o000);
    std::fs::remove_file(a.path("Old.md")).unwrap();
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    mode(0o755);
    assert!(!b.path("Old.md").exists(), "the note went");
    assert!(b.path(SKILL).exists(), "the skill stays");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_edits_of_a_skill_conflict_and_two_new_skills_at_one_path_end_apart() {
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
    // Both devices write the same new skill file with other bytes.
    a.write(SCRIPT, b"print('the laptop')\n");
    b.write(SCRIPT, b"print('the desktop')\n");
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
    let scripts = |files: std::collections::BTreeMap<String, Vec<u8>>| {
        files
            .into_iter()
            .filter(|(path, _)| path.starts_with(".agents/skills/pdf-forms/scripts/"))
            .map(|(_, bytes)| bytes)
            .collect::<std::collections::BTreeSet<_>>()
    };
    let both = std::collections::BTreeSet::from([
        b"print('the laptop')\n".to_vec(),
        b"print('the desktop')\n".to_vec(),
    ]);
    assert_eq!(scripts(a.files()), both, "{:?}", a.files().keys());
    assert_eq!(a.files(), b.files());
    assert!(
        a.files()
            .keys()
            .any(|path| path == ".agents/skills/pdf-forms/scripts/fill (2).py"),
        "{:?}",
        a.files().keys()
    );

    // Two edits of one file keep both until you choose.
    a.write(SCRIPT, b"print('laptop edit')\n");
    b.write(SCRIPT, b"print('desktop edit')\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert_eq!(a.files()[SCRIPT], b"print('laptop edit')\n");
    assert_eq!(b.files()[SCRIPT], b"print('desktop edit')\n");
    assert_eq!(sync_a.status().conflicts, 1);
    assert_eq!(sync_b.status().conflicts, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reader_that_doesnt_know_skill_files_keeps_syncing_and_leaves_them_alone() {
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
    sync_b.read_like_0_4_8();
    a.write(SKILL, SKILL_FILE);
    a.write(".agents/skills/pdf-forms/notes.md", b"# Notes\n");
    a.write("After.md", b"# After\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("the records don't stop the round");
    assert_eq!(b.files()["After.md"], b"# After\n");
    assert!(agents(b.files()).is_empty(), "{:?}", b.files().keys());
    assert_eq!(sync_b.unreadable().len(), 2);

    // The desktop signs no delete for what it never wrote, so the laptop
    // keeps the skill.
    let round = sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(round.captured, 0);
    sync_a.round(&mut service, 0).await.expect("a round");
    assert_eq!(agents(a.files()).len(), 2);

    // A file the laptop moves out of the skill reaches the desktop.
    std::fs::rename(
        a.path(".agents/skills/pdf-forms/notes.md"),
        a.path("Notes.md"),
    )
    .unwrap();
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(b.files()["Notes.md"], b"# Notes\n");
    assert_eq!(sync_b.unreadable().len(), 1);
}
