//! The staged workspace: what it stages, what its diff lists, what a
//! refresh takes from the workspace and what it leaves alone, its record
//! across a reopen, and the sandbox's grant: commands read the whole
//! stage and write only inside the Orb's `writes`.

use std::path::{Path, PathBuf};

use orb_runtime::{
    Policy, RunFolders, Stage, StageRefusal, StageSource, StagedChange, stage::STAGE_FOLDER,
};

use crate::support::{self, AppData, run, shell};

/// A stand-in for a workspace folder, and the sources local-core would
/// hand the stage for it.
struct Workspace {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Workspace {
    fn new(files: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = support::real(dir.path());
        let workspace = Self { _dir: dir, root };
        for (path, text) in files {
            workspace.write(path, text);
        }
        workspace
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// Every file and folder, as local-core's walk lists them.
    fn sources(&self) -> Vec<StageSource> {
        let mut sources = Vec::new();
        let mut folders = vec![(self.root.clone(), String::new())];
        while let Some((folder, prefix)) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let entry = entry.unwrap();
                let name = entry.file_name().into_string().unwrap();
                let relative = if prefix.is_empty() {
                    name
                } else {
                    format!("{prefix}/{name}")
                };
                if entry.file_type().unwrap().is_dir() {
                    sources.push(StageSource::Folder {
                        relative: relative.clone(),
                    });
                    folders.push((entry.path(), relative));
                } else {
                    sources.push(StageSource::File {
                        relative,
                        path: entry.path(),
                    });
                }
            }
        }
        sources
    }
}

fn open(app_data: &AppData, writable: &[&str]) -> Stage {
    let folders = RunFolders::create(&app_data.path, "run-1").unwrap();
    Stage::open(
        &folders,
        writable.iter().map(|path| (*path).to_owned()).collect(),
    )
    .unwrap()
}

fn revision(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

fn staged(stage: &Stage, relative: &str) -> PathBuf {
    stage.path_of(relative).unwrap()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn staging_copies_each_file_and_records_its_revision() {
    let app_data = support::app_data();
    let workspace = Workspace::new(&[("Plan.md", "plan\n"), ("Notes/Seeds.md", "seeds\n")]);
    std::fs::create_dir_all(workspace.root.join("Empty")).unwrap();
    let mut stage = open(&app_data, &["Notes"]);
    let synced = stage.sync(&workspace.sources()).unwrap();
    assert_eq!(synced.staged, ["Notes/Seeds.md", "Plan.md"]);
    assert!(synced.skipped.is_empty(), "{synced:?}");
    assert_eq!(
        stage.root(),
        app_data.path.join("runs/run-1").join(STAGE_FOLDER)
    );
    assert_eq!(read(&staged(&stage, "Notes/Seeds.md")), "seeds\n");
    assert!(staged(&stage, "Empty").is_dir());
    assert_eq!(stage.revision("Plan.md"), Some(revision("plan\n").as_str()));
    assert!(stage.diff().unwrap().is_empty());
    // The grant names the writable folder, inside the stage.
    let grant = stage.grant();
    assert_eq!(grant.root, stage.root());
    assert_eq!(grant.writable, [stage.root().join("Notes")]);
    assert!(stage.is_writable("Notes/Seeds.md") && !stage.is_writable("Plan.md"));
    assert!(!stage.is_writable("Notesx/a.md"));
}

#[test]
fn a_diff_lists_what_a_command_changed() {
    let app_data = support::app_data();
    let workspace = Workspace::new(&[("Plan.md", "plan\n"), ("Notes/Seeds.md", "seeds\n")]);
    let mut stage = open(&app_data, &[""]);
    stage.sync(&workspace.sources()).unwrap();
    std::fs::write(staged(&stage, "Notes/Seeds.md"), "more seeds\n").unwrap();
    std::fs::write(staged(&stage, "Ideas.txt"), "ideas\n").unwrap();
    std::fs::remove_file(staged(&stage, "Plan.md")).unwrap();
    std::fs::create_dir(staged(&stage, "New")).unwrap();
    assert_eq!(
        stage.diff().unwrap(),
        [
            StagedChange::Created {
                path: "Ideas.txt".into(),
                revision: revision("ideas\n"),
            },
            StagedChange::NewFolder { path: "New".into() },
            StagedChange::Edited {
                path: "Notes/Seeds.md".into(),
                base: revision("seeds\n"),
                revision: revision("more seeds\n"),
            },
            StagedChange::Removed {
                path: "Plan.md".into(),
                base: revision("plan\n"),
            },
        ]
    );
    // Writing a file's own bytes again changes nothing.
    std::fs::write(staged(&stage, "Notes/Seeds.md"), "seeds\n").unwrap();
    assert!(
        !stage
            .diff()
            .unwrap()
            .iter()
            .any(|change| change.path() == "Notes/Seeds.md")
    );
}

#[test]
fn a_refresh_takes_outside_edits_and_keeps_a_commands() {
    let app_data = support::app_data();
    let workspace = Workspace::new(&[("Plan.md", "plan\n"), ("Seeds.md", "seeds\n")]);
    let mut stage = open(&app_data, &[""]);
    stage.sync(&workspace.sources()).unwrap();
    // You edit both files; a command edited one of them in the stage.
    std::fs::write(staged(&stage, "Seeds.md"), "the command's seeds\n").unwrap();
    workspace.write("Plan.md", "your plan\n");
    workspace.write("Seeds.md", "your seeds\n");
    let synced = stage.sync(&workspace.sources()).unwrap();
    assert_eq!(synced.staged, ["Plan.md"]);
    assert_eq!(read(&staged(&stage, "Plan.md")), "your plan\n");
    assert_eq!(
        stage.revision("Plan.md"),
        Some(revision("your plan\n").as_str())
    );
    assert_eq!(read(&staged(&stage, "Seeds.md")), "the command's seeds\n");
    assert_eq!(
        stage.diff().unwrap(),
        [StagedChange::Edited {
            path: "Seeds.md".into(),
            base: revision("seeds\n"),
            revision: revision("the command's seeds\n"),
        }]
    );
    // A file that left the workspace leaves the stage.
    std::fs::remove_file(workspace.root.join("Plan.md")).unwrap();
    let synced = stage.sync(&workspace.sources()).unwrap();
    assert_eq!(synced.removed, ["Plan.md"]);
    assert!(!staged(&stage, "Plan.md").exists());
    assert_eq!(stage.revision("Plan.md"), None);
}

#[test]
fn the_record_survives_a_reopen() {
    let app_data = support::app_data();
    let workspace = Workspace::new(&[("Plan.md", "plan\n"), ("Seeds.md", "seeds\n")]);
    let mut stage = open(&app_data, &[""]);
    stage.sync(&workspace.sources()).unwrap();
    std::fs::remove_file(staged(&stage, "Seeds.md")).unwrap();
    stage.hold("Seeds.md", "delete").unwrap();
    std::fs::write(staged(&stage, "Plan.md"), "the command's plan\n").unwrap();
    drop(stage);
    let mut stage = open(&app_data, &[""]);
    assert_eq!(
        stage.held().get("Seeds.md").map(String::as_str),
        Some("delete")
    );
    // The held removal stays out of the diff, and a sync leaves it alone.
    assert_eq!(
        stage.diff().unwrap(),
        [StagedChange::Edited {
            path: "Plan.md".into(),
            base: revision("plan\n"),
            revision: revision("the command's plan\n"),
        }]
    );
    stage.sync(&workspace.sources()).unwrap();
    assert!(!staged(&stage, "Seeds.md").exists());
    // Restoring it brings the workspace's copy back and releases it.
    stage
        .restore("Seeds.md", Some(&workspace.root.join("Seeds.md")))
        .unwrap();
    assert!(stage.held().is_empty());
    assert_eq!(read(&staged(&stage, "Seeds.md")), "seeds\n");
    // Accepting the command's plan makes it the stage's base.
    stage
        .accept("Plan.md", Some(&revision("the command's plan\n")))
        .unwrap();
    assert!(stage.diff().unwrap().is_empty());
    // Replacing puts the workspace's bytes in the stage.
    stage
        .replace("Plan.md", b"---\nid: x\n---\nplan\n")
        .unwrap();
    assert_eq!(read(&staged(&stage, "Plan.md")), "---\nid: x\n---\nplan\n");
    assert!(stage.diff().unwrap().is_empty());
}

#[test]
fn a_stage_without_a_record_starts_again() {
    let app_data = support::app_data();
    let workspace = Workspace::new(&[("Plan.md", "plan\n")]);
    let mut stage = open(&app_data, &[""]);
    stage.sync(&workspace.sources()).unwrap();
    std::fs::write(staged(&stage, "Leftover.md"), "left\n").unwrap();
    drop(stage);
    let run = app_data.path.join("runs/run-1");
    std::fs::remove_file(run.join("stage.json")).unwrap();
    let mut stage = open(&app_data, &[""]);
    assert!(!staged(&stage, "Leftover.md").exists());
    assert!(!staged(&stage, "Plan.md").exists());
    stage.sync(&workspace.sources()).unwrap();
    assert!(stage.diff().unwrap().is_empty());
}

#[test]
fn a_file_staged_before_a_quit_is_kept_when_it_matches() {
    let app_data = support::app_data();
    let workspace = Workspace::new(&[("Plan.md", "plan\n"), ("Seeds.md", "seeds\n")]);
    let mut stage = open(&app_data, &[""]);
    stage.sync(&[]).unwrap();
    // A sync cloned these, then stopped before its record.
    std::fs::write(staged(&stage, "Plan.md"), "plan\n").unwrap();
    std::fs::write(staged(&stage, "Seeds.md"), "a command's seeds\n").unwrap();
    let synced = stage.sync(&workspace.sources()).unwrap();
    assert_eq!(synced.staged, ["Plan.md"]);
    // The other holds bytes the workspace doesn't, so the diff shows it.
    assert_eq!(
        stage.diff().unwrap(),
        [StagedChange::Created {
            path: "Seeds.md".into(),
            revision: revision("a command's seeds\n"),
        }]
    );
}

#[test]
fn links_and_special_files_never_leave_the_stage() {
    let app_data = support::app_data();
    let outside = Workspace::new(&[("secret.txt", "secret\n")]);
    let workspace = Workspace::new(&[("Plan.md", "plan\n")]);
    let mut stage = open(&app_data, &[""]);
    stage.sync(&workspace.sources()).unwrap();
    let mut expected = Vec::new();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.root.join("secret.txt"), staged(&stage, "Linked.md"))
            .unwrap();
        expected.push(("Linked.md".to_owned(), StageRefusal::Symlink));
    }
    #[cfg(windows)]
    if std::os::windows::fs::symlink_file(
        outside.root.join("secret.txt"),
        staged(&stage, "Linked.md"),
    )
    .is_ok()
    {
        expected.push(("Linked.md".to_owned(), StageRefusal::Symlink));
    }
    std::fs::hard_link(outside.root.join("secret.txt"), staged(&stage, "Hard.md")).unwrap();
    expected.push(("Hard.md".to_owned(), StageRefusal::HardLink));
    #[cfg(unix)]
    {
        let fifo = std::ffi::CString::new(
            staged(&stage, "Pipe")
                .into_os_string()
                .into_string()
                .unwrap(),
        )
        .unwrap();
        // SAFETY: the path is a valid C string.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        expected.push(("Pipe".to_owned(), StageRefusal::Special));
    }
    // APFS and NTFS refuse names that aren't UTF-8; ext4 takes them.
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::OsStr::from_bytes(b"caf\xe9.md");
        std::fs::write(stage.root().join(name), "x").unwrap();
        expected.push(("caf\u{fffd}.md".to_owned(), StageRefusal::NotUtf8));
    }
    let mut refused: Vec<(String, StageRefusal)> = stage
        .diff()
        .unwrap()
        .into_iter()
        .map(|change| match change {
            StagedChange::Refused { shown, why, .. } => (shown, why),
            other => panic!("{other:?}"),
        })
        .collect();
    refused.sort();
    expected.sort();
    assert_eq!(refused, expected);
    // Removing a refused entry leaves its target alone.
    for change in stage.diff().unwrap() {
        if let StagedChange::Refused { path, .. } = change {
            stage.remove(&path).unwrap();
        }
    }
    assert!(stage.diff().unwrap().is_empty());
    assert_eq!(read(&outside.root.join("secret.txt")), "secret\n");
}

#[test]
fn an_interrupted_write_back_is_found_at_the_next_launch() {
    let app_data = support::app_data();
    let mut stage = open(&app_data, &[""]);
    stage.begin_write_back().unwrap();
    assert_eq!(Stage::interrupted(&app_data.path), ["run-1"]);
    stage.finish_write_back().unwrap();
    assert!(Stage::interrupted(&app_data.path).is_empty());
    stage.delete().unwrap();
    assert!(!app_data.path.join("runs/run-1").join(STAGE_FOLDER).exists());
    assert!(!app_data.path.join("runs/run-1/stage.json").exists());
}

#[test]
fn commands_find_the_stage_in_their_environment() {
    let app_data = support::app_data();
    let stage = open(&app_data, &[]);
    let folders = RunFolders::create(&app_data.path, "run-1").unwrap();
    let policy = Policy::new(folders).with_stage(stage.grant());
    let env = policy.environment(&[("NOURA_WORKSPACE".into(), "/elsewhere".into())]);
    let value = env
        .iter()
        .find(|(key, _)| key == "NOURA_WORKSPACE")
        .map(|(_, value)| PathBuf::from(value));
    assert_eq!(value.as_deref(), Some(stage.root()));
}

/// The sandbox lets a command read the whole stage and write only the
/// paths the Orb's `writes` reach.
#[test]
fn reads_stay_read_only() {
    let app_data = support::app_data();
    let workspace = Workspace::new(&[
        ("Notes/Plan.md", "plan\n"),
        ("Projects/Garden/Seeds.md", "seeds\n"),
    ]);
    let mut stage = open(&app_data, &["Projects/Garden"]);
    stage.sync(&workspace.sources()).unwrap();
    let folders = RunFolders::create(&app_data.path, "run-1").unwrap();
    let Some(sandbox) = support::sandbox(Policy::new(folders).with_stage(stage.grant())) else {
        return;
    };
    let reads = run(
        &sandbox,
        shell(
            "cat \"$NOURA_WORKSPACE/Notes/Plan.md\"",
            "Get-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Notes\\Plan.md')",
        ),
    );
    assert!(reads.exit.success(), "{reads:?}");
    assert_eq!(reads.stdout.trim(), "plan");
    let writes_inside = run(
        &sandbox,
        shell(
            "echo more >> \"$NOURA_WORKSPACE/Projects/Garden/Seeds.md\" && \
             echo new > \"$NOURA_WORKSPACE/Projects/Garden/New.md\"",
            "Add-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Projects\\Garden\\Seeds.md') -Value more; \
             Set-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Projects\\Garden\\New.md') -Value new",
        ),
    );
    assert!(writes_inside.exit.success(), "{writes_inside:?}");
    for (unix, windows) in [
        (
            "echo more >> \"$NOURA_WORKSPACE/Notes/Plan.md\"",
            "Add-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Notes\\Plan.md') -Value more",
        ),
        (
            "echo new > \"$NOURA_WORKSPACE/Notes/New.md\"",
            "Set-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Notes\\New.md') -Value new",
        ),
        (
            "rm \"$NOURA_WORKSPACE/Notes/Plan.md\"",
            "Remove-Item -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Notes\\Plan.md')",
        ),
        (
            "echo new > \"$NOURA_WORKSPACE/Top.md\"",
            "Set-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Top.md') -Value new",
        ),
    ] {
        let finished = run(&sandbox, shell(unix, windows));
        assert!(!finished.exit.success(), "{unix}: {finished:?}");
    }
    let changed: Vec<String> = stage
        .diff()
        .unwrap()
        .iter()
        .map(|change| change.path().to_owned())
        .collect();
    assert_eq!(
        changed,
        ["Projects/Garden/New.md", "Projects/Garden/Seeds.md"]
    );
    assert_eq!(read(&staged(&stage, "Notes/Plan.md")), "plan\n");
}

/// A `writes` entry that names a file the workspace doesn't hold yet
/// grants its nearest folder that does, so a command can create it; a
/// path already there is granted as it is.
#[test]
fn a_file_not_written_yet_grants_its_folder() {
    let app_data = support::app_data();
    let workspace = Workspace::new(&[("Reports/Old.md", "old\n"), ("Plan.md", "plan\n")]);
    let mut stage = open(
        &app_data,
        &["Reports/Weekly.md", "Reports/2026/Q4.md", "Drafts/New.md"],
    );
    stage.sync(&workspace.sources()).unwrap();
    assert_eq!(
        stage.grant().writable,
        [stage.root().join("Reports"), stage.root().to_owned()],
        "Reports exists, so both of its files grant it; Drafts doesn't, so the stage's top"
    );
    std::fs::write(staged(&stage, "Reports/Weekly.md"), "week\n").unwrap();
    assert_eq!(
        stage.grant().writable,
        [
            stage.root().join("Reports/Weekly.md"),
            stage.root().join("Reports"),
            stage.root().to_owned()
        ]
    );
}

/// The stage's dot folders, such as a project's `.git`, stay read-only to
/// commands, even inside a folder the Orb may write, while the rest of
/// that folder stays writable.
#[test]
fn dot_folders_stay_read_only() {
    let app_data = support::app_data();
    let workspace = Workspace::new(&[
        ("Projects/App/main.py", "print(1)\n"),
        ("Projects/App/.git/HEAD", "ref: refs/heads/main\n"),
        ("Projects/App/.git/refs/heads/main", "0000\n"),
    ]);
    let mut stage = open(&app_data, &["Projects/App"]);
    stage.sync(&workspace.sources()).unwrap();
    let grant = stage.grant();
    assert_eq!(grant.read_only, [stage.root().join("Projects/App/.git")]);
    let folders = RunFolders::create(&app_data.path, "run-1").unwrap();
    let Some(sandbox) = support::sandbox(Policy::new(folders).with_stage(grant)) else {
        return;
    };
    let inside = run(
        &sandbox,
        shell(
            "echo more >> \"$NOURA_WORKSPACE/Projects/App/main.py\"",
            "Add-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Projects\\App\\main.py') -Value more",
        ),
    );
    assert!(inside.exit.success(), "{inside:?}");
    for (unix, windows) in [
        (
            "echo x >> \"$NOURA_WORKSPACE/Projects/App/.git/HEAD\"",
            "Add-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Projects\\App\\.git\\HEAD') -Value x",
        ),
        (
            "echo x > \"$NOURA_WORKSPACE/Projects/App/.git/index.lock\"",
            "Set-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Projects\\App\\.git\\index.lock') -Value x",
        ),
    ] {
        let refused = run(&sandbox, shell(unix, windows));
        assert!(!refused.exit.success(), "{unix}: {refused:?}");
    }
    let changed: Vec<String> = stage
        .diff()
        .unwrap()
        .iter()
        .map(|change| change.path().to_owned())
        .collect();
    assert_eq!(changed, ["Projects/App/main.py"]);
}

/// How long the sandbox takes to start a command over a stage of 10,000
/// files, against an empty one. ProcessContainer grants the stage through
/// access control entries on its folders, so on Windows the count of
/// files may matter. CI runs it in the `orb-runtime-windows-11` job and
/// reports the numbers without failing on them.
#[test]
#[ignore = "a benchmark, run by hand or in CI's Windows 11 job"]
fn granting_a_large_stage() {
    const FILES: usize = 10_000;
    let measure = |files: usize| -> Option<(f64, f64)> {
        let app_data = support::app_data();
        let workspace = Workspace::new(&[]);
        for index in 0..files {
            workspace.write(
                &format!("Data/{:03}/{index:05}.txt", index / 100),
                "a line\n",
            );
        }
        let mut stage = open(&app_data, &["Data/000"]);
        let started = std::time::Instant::now();
        stage.sync(&workspace.sources()).unwrap();
        let staged = started.elapsed().as_secs_f64();
        let folders = RunFolders::create(&app_data.path, "run-1").unwrap();
        let sandbox = support::sandbox(Policy::new(folders).with_stage(stage.grant()))?;
        let started = std::time::Instant::now();
        let finished = run(&sandbox, shell("echo ok", "Write-Output ok"));
        let ran = started.elapsed().as_secs_f64();
        assert!(finished.exit.success(), "{finished:?}");
        Some((staged, ran))
    };
    let Some((_, empty)) = measure(0) else {
        return;
    };
    let Some((staged, large)) = measure(FILES) else {
        return;
    };
    println!("a command over an empty stage took {empty:.2} s");
    println!(
        "staging {FILES} files took {staged:.2} s, and a command over them {large:.2} s, \
         so the grant took about {:.2} s",
        (large - empty).max(0.0)
    );
}
