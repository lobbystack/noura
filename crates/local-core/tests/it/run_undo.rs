//! The activity log and per-run undo: each change a run makes lands in its
//! record, with a copy of what it replaced, before the change itself; Undo
//! run puts the files back, newest first, leaves files changed since as
//! they are, finishes after a quit, and stays out of sync's and other
//! callers' reach.

use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use local_core::{
    CreateObjectInput, ObjectPatch, RawSaveInput, RawSaveResult, UNDO_FOLDER, WorkspaceEngine,
};
use serde_json::Value;
use tempfile::TempDir;
use workspace_format::{
    orb::{self, UndoState},
    run_log::{ChangeKind, ChangeState, RunLog},
};

const RUN: &str = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b";
const OTHER_RUN: &str = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8c";
const KEY: &str = "534f039e114c72319579fb8554f07bc0b6a0118a37b191312b69b54ef10e3966";

struct Workspace {
    root: TempDir,
    app_data: TempDir,
    engine: WorkspaceEngine,
}

impl Workspace {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        let engine = WorkspaceEngine::create_with_app_data(root.path(), app_data.path()).unwrap();
        Self {
            root,
            app_data,
            engine,
        }
    }

    /// Open the workspace again, as at the next launch.
    fn reopen(self) -> Self {
        let Self {
            root,
            app_data,
            engine,
        } = self;
        drop(engine);
        let engine = WorkspaceEngine::open_with_app_data(root.path(), app_data.path()).unwrap();
        Self {
            root,
            app_data,
            engine,
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.path().join(relative)
    }

    fn read(&self, relative: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(relative)).ok()
    }
}

fn record_path(run: &str) -> String {
    format!("Chats/Garden/Runs/2026-11-21/{run}.md")
}

/// Write the record of `run`, running.
fn start_run(workspace: &Workspace, run: &str) {
    let properties = [
        ("orb_id", orb::DEFAULT_ORB_ID),
        ("chat_id", "chat_01jd8x3k9q2m7v4c6b1n0p5r8c"),
        ("started_by", "you"),
        ("status", "running"),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), Value::String(value.to_owned())))
    .collect();
    workspace
        .engine
        .create_object_checked_with_id(
            run,
            CreateObjectInput {
                object_type: orb::ORB_RUN_TYPE.to_owned(),
                title: String::new(),
                body: String::new(),
                relative_path: Some(record_path(run)),
                properties,
            },
            &orb::orb_registry(),
        )
        .unwrap();
}

/// End `run` as succeeded.
fn end_run(workspace: &Workspace, run: &str) {
    workspace
        .engine
        .update_run_record(run, Some(&record_path(run)), |record| {
            record
                .properties
                .insert("status".into(), Value::String("succeeded".into()));
        })
        .unwrap();
}

fn record(workspace: &Workspace, run: &str) -> orb::OrbRun {
    let bytes = workspace.read(&record_path(run)).unwrap();
    match workspace_format::parse_markdown(&record_path(run), &bytes) {
        workspace_format::ParsedMarkdown::Managed(object) => orb::read_orb_run(&object).unwrap(),
        other => panic!("{other:?}"),
    }
}

fn note(workspace: &Workspace, path: &str, body: &str) -> String {
    workspace
        .engine
        .create_object_checked(
            CreateObjectInput {
                object_type: "note".to_owned(),
                title: String::new(),
                body: body.to_owned(),
                relative_path: Some(path.to_owned()),
                properties: Default::default(),
            },
            &workspace_format::ObjectTypeRegistry::new(),
        )
        .unwrap()
        .value
        .id
}

fn edit_raw(workspace: &Workspace, path: &str, body: &str) {
    let read = workspace.engine.read_raw_markdown(path).unwrap();
    let saved = workspace
        .engine
        .save_raw_markdown(RawSaveInput {
            relative_path: path.to_owned(),
            base_revision: read.revision,
            base_body: read.body,
            local_body: body.to_owned(),
        })
        .unwrap();
    assert!(matches!(saved, RawSaveResult::Saved { .. }));
}

/// Every file under the workspace, by path, with its bytes, outside
/// `.noura` and the run records.
fn files(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if relative.starts_with(".noura") || relative.contains("/Runs/") {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else {
                found.push((relative, std::fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

/// A workspace with two notes, and a run that writes a note, edits one,
/// creates a task and deletes a note. Returns the files as they were
/// before the run.
fn run_with_four_changes() -> (Workspace, Vec<(String, Vec<u8>)>) {
    let workspace = Workspace::new();
    note(&workspace, "Notes/Plan.md", "Plant garlic.\n");
    note(&workspace, "Notes/Old.md", "Old plans.\n");
    let before = files(workspace.root.path());
    start_run(&workspace, RUN);
    {
        let _scope = workspace
            .engine
            .open_run_scope(RUN, KEY, Some(&record_path(RUN)))
            .unwrap();
        workspace
            .engine
            .create_file("Notes/New.md", b"# New\n\nA new note.\n")
            .unwrap();
        edit_raw(&workspace, "Notes/Plan.md", "Plant garlic in October.\n");
        note(&workspace, "Tasks/Buy seeds.md", "");
        let old = workspace.engine.read_raw_markdown("Notes/Old.md").unwrap();
        let id = match workspace_format::parse_markdown("Notes/Old.md", old.body.as_bytes()) {
            workspace_format::ParsedMarkdown::Managed(object) => object.id,
            other => panic!("{other:?}"),
        };
        workspace.engine.delete_object(&id, &old.revision).unwrap();
    }
    end_run(&workspace, RUN);
    (workspace, before)
}

#[test]
fn each_change_lands_in_the_record_with_its_revisions_and_key() {
    let (workspace, before) = run_with_four_changes();
    let run = record(&workspace, RUN);
    let log = RunLog::parse(&run.log);
    assert!(!log.is_malformed(), "{}", run.log);
    let changes: Vec<_> = log.changes().collect();
    let kinds: Vec<_> = changes
        .iter()
        .map(|change| (change.kind, change.path.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            (ChangeKind::Created, "Notes/New.md"),
            (ChangeKind::Edited, "Notes/Plan.md"),
            (ChangeKind::Created, "Tasks/Buy seeds.md"),
            (ChangeKind::Deleted, "Notes/Old.md"),
        ]
    );
    for change in &changes {
        assert_eq!(change.key, KEY);
        assert_eq!(change.state, ChangeState::Done);
    }
    let revision = |bytes: &[u8]| workspace_format::revision(bytes);
    let old = &before
        .iter()
        .find(|(path, _)| path == "Notes/Old.md")
        .unwrap()
        .1;
    let plan = &before
        .iter()
        .find(|(path, _)| path == "Notes/Plan.md")
        .unwrap()
        .1;
    assert_eq!(changes[1].before.as_deref(), Some(revision(plan).as_str()));
    assert_eq!(
        changes[1].after.as_deref(),
        Some(revision(&workspace.read("Notes/Plan.md").unwrap()).as_str())
    );
    assert_eq!(changes[3].before.as_deref(), Some(revision(old).as_str()));
    assert!(changes[3].object.is_some() && changes[2].object.is_some());
    // What the edit and the delete replaced waits in the run's undo folder.
    for replaced in [plan, old] {
        let copy = workspace.path(&format!("{UNDO_FOLDER}/{RUN}/{}", revision(replaced)));
        assert_eq!(&std::fs::read(copy).unwrap(), replaced);
    }
}

#[test]
fn a_change_that_cant_be_logged_doesnt_happen_and_a_failed_one_leaves_no_line() {
    let workspace = Workspace::new();
    start_run(&workspace, RUN);
    let scope = workspace
        .engine
        .open_run_scope(RUN, KEY, Some(&record_path(RUN)))
        .unwrap();
    // A file stands where the new file's folder would go: the write fails
    // after its line, which goes again.
    std::fs::write(workspace.path("Blocked"), b"x").unwrap();
    assert!(
        workspace
            .engine
            .create_file("Blocked/New.md", b"x")
            .is_err()
    );
    assert_eq!(
        RunLog::parse(&record(&workspace, RUN).log)
            .changes()
            .count(),
        0
    );
    // The record went, so nothing can log the change: it doesn't happen.
    std::fs::remove_file(workspace.path(&record_path(RUN))).unwrap();
    assert!(workspace.engine.create_file("Notes/New.md", b"x").is_err());
    assert!(workspace.read("Notes/New.md").is_none());
    drop(scope);
    // Outside a run, nothing logs.
    workspace.engine.create_file("Notes/New.md", b"x").unwrap();
}

#[test]
fn undo_restores_every_change_byte_for_byte_and_twice_changes_nothing() {
    let (workspace, before) = run_with_four_changes();
    let report = workspace
        .engine
        .undo_run(RUN, Some(&record_path(RUN)))
        .unwrap();
    assert!(report.kept.is_empty(), "{report:?}");
    assert_eq!(report.undone.len(), 4);
    assert_eq!(files(workspace.root.path()), before);
    let run = record(&workspace, RUN);
    assert_eq!(run.undo, Some(UndoState::Undone));
    assert!(
        RunLog::parse(&run.log)
            .changes()
            .all(|change| change.state == ChangeState::Undone)
    );

    let record_bytes = workspace.read(&record_path(RUN));
    let again = workspace.engine.undo_run(RUN, None).unwrap();
    assert_eq!(again, report);
    assert_eq!(workspace.read(&record_path(RUN)), record_bytes);
    assert_eq!(files(workspace.root.path()), before);
}

/// A run rewrites a note with words that wait for your answer, and you say
/// yes to what it left there. Undoing the run brings the words back, so they
/// wait again.
#[test]
fn undo_brings_back_words_that_wait() {
    use local_core::{Person, RawSaveInput, Source};

    let workspace = Workspace::new();
    let person = |account: &str| Person {
        account: account.to_owned(),
        label: account.to_owned(),
    };
    let domain = "1".repeat(32);
    workspace.engine.set_sync_people(
        true,
        Some("me".to_owned()),
        vec![person("me"), person("them")],
        vec![(domain.clone(), vec![person("me")])],
    );
    std::fs::write(workspace.path("Plan.md"), "old\n").unwrap();
    let typed_in = Source {
        path: "Private/Plan.md".to_owned(),
        domain,
        waits: None,
    };
    let save = RawSaveInput {
        relative_path: "Plan.md".to_owned(),
        base_revision: workspace
            .engine
            .read_raw_markdown("Plan.md")
            .unwrap()
            .revision,
        base_body: "old\n".to_owned(),
        local_body: "secret\n".to_owned(),
    };
    workspace
        .engine
        .save_typed_markdown(save, &[typed_in])
        .unwrap();
    start_run(&workspace, RUN);
    {
        let _scope = workspace
            .engine
            .open_run_scope(RUN, KEY, Some(&record_path(RUN)))
            .unwrap();
        edit_raw(&workspace, "Plan.md", "plain\n");
    }
    end_run(&workspace, RUN);
    workspace.engine.forget_typed("Plan.md").unwrap();
    assert!(!workspace.engine.synced_typed_here("Plan.md"));

    workspace
        .engine
        .undo_run(RUN, Some(&record_path(RUN)))
        .unwrap();
    assert_eq!(workspace.read("Plan.md").unwrap(), b"secret\n");
    assert!(workspace.engine.synced_typed_here("Plan.md"));
}

/// Undo run takes back what a command wrote back from its stage as it
/// takes back the file tools' writes: the edit, the new note, the new
/// file, the conflict copy and the approved removal.
#[test]
fn undo_restores_a_commands_changes() {
    use local_core::{Reach, StageScope};
    use orb_runtime::{RunFolders, Stage};

    let workspace = Workspace::new();
    note(&workspace, "Notes/Plan.md", "Plant garlic.\n");
    note(&workspace, "Notes/Old.md", "Old plans.\n");
    std::fs::write(workspace.path("Notes/data.csv"), b"a,b\n").unwrap();
    start_run(&workspace, RUN);
    let runs = tempfile::tempdir().unwrap();
    let scope = StageScope {
        orb: None,
        reads: Reach::Everything,
        writes: Reach::Paths(vec!["Notes".to_owned()]),
        hidden: Vec::new(),
        seen: Vec::new(),
        chat: String::new(),
    };
    workspace.engine.reconcile().unwrap();
    let mut stage = Stage::open(
        &RunFolders::create(runs.path(), RUN).unwrap(),
        scope.writable(),
    )
    .unwrap();
    stage
        .sync(&workspace.engine.stage_sources(&scope).unwrap())
        .unwrap();
    // The command edits a note, writes a note and a file, edits a file you
    // change too, and removes a note.
    let root = stage.root().to_owned();
    let mut plan = std::fs::read_to_string(root.join("Notes/Plan.md")).unwrap();
    plan.push_str("Water daily.\n");
    std::fs::write(root.join("Notes/Plan.md"), plan).unwrap();
    std::fs::write(root.join("Notes/Seeds.md"), "Order seeds.\n").unwrap();
    std::fs::write(root.join("Notes/table.csv"), "x,y\n").unwrap();
    std::fs::write(root.join("Notes/data.csv"), "a,b,c\n").unwrap();
    std::fs::remove_file(root.join("Notes/Old.md")).unwrap();
    std::fs::write(workspace.path("Notes/data.csv"), b"yours\n").unwrap();
    let before = files(workspace.root.path());
    {
        let _scope = workspace
            .engine
            .open_run_scope(RUN, KEY, Some(&record_path(RUN)))
            .unwrap();
        let report = workspace.engine.write_back(&mut stage, &scope).unwrap();
        assert_eq!(report.held.len(), 1, "{report:?}");
        workspace
            .engine
            .apply_held(&mut stage, &scope, "Notes/Old.md")
            .unwrap();
    }
    end_run(&workspace, RUN);
    assert_ne!(files(workspace.root.path()), before);
    let kinds: Vec<_> = RunLog::parse(&record(&workspace, RUN).log)
        .changes()
        .map(|change| (change.kind, change.path.clone()))
        .collect();
    assert_eq!(
        kinds,
        [
            (ChangeKind::Edited, "Notes/Plan.md".to_owned()),
            (ChangeKind::Created, "Notes/Seeds.md".to_owned()),
            (ChangeKind::Created, "Notes/data (conflict).csv".to_owned()),
            (ChangeKind::Created, "Notes/table.csv".to_owned()),
            (ChangeKind::Deleted, "Notes/Old.md".to_owned()),
        ]
    );
    let report = workspace
        .engine
        .undo_run(RUN, Some(&record_path(RUN)))
        .unwrap();
    assert!(report.kept.is_empty(), "{report:?}");
    assert_eq!(report.undone.len(), 5);
    assert_eq!(files(workspace.root.path()), before);
}

#[test]
fn a_later_edit_wins() {
    let (workspace, before) = run_with_four_changes();
    // Another app edits the note the run edited, and puts a file where the
    // deleted one was.
    std::fs::write(workspace.path("Notes/Plan.md"), b"My own words.\n").unwrap();
    std::fs::write(workspace.path("Notes/Old.md"), b"Mine now.\n").unwrap();
    let report = workspace.engine.undo_run(RUN, None).unwrap();
    assert_eq!(report.kept, ["Notes/Plan.md", "Notes/Old.md"]);
    assert_eq!(workspace.read("Notes/Plan.md").unwrap(), b"My own words.\n");
    assert_eq!(workspace.read("Notes/Old.md").unwrap(), b"Mine now.\n");
    assert!(workspace.read("Notes/New.md").is_none());
    assert!(workspace.read("Tasks/Buy seeds.md").is_none());
    let states: Vec<_> = RunLog::parse(&record(&workspace, RUN).log)
        .changes()
        .map(|change| change.state)
        .collect();
    assert_eq!(
        states,
        [
            ChangeState::Undone,
            ChangeState::Kept,
            ChangeState::Undone,
            ChangeState::Kept
        ]
    );
    drop(before);
}

#[test]
fn an_interrupted_undo_finishes_after_each_step() {
    // One step marks the undo, then two per change: its file and its line.
    for steps in 1..=9 {
        let (workspace, before) = run_with_four_changes();
        workspace.engine.stop_undo_after(Some(steps));
        let stopped = workspace.engine.undo_run(RUN, None).unwrap_err();
        assert_eq!(stopped.code, "run_undo_stopped", "after {steps}");
        assert_eq!(
            record(&workspace, RUN).undo,
            Some(UndoState::Undoing),
            "after {steps}"
        );
        // At the next launch the undo finishes, and nothing goes twice: the
        // run's two new files reach the trash once each, beside the note the
        // run deleted.
        let workspace = workspace.reopen();
        let report = workspace.engine.undo_run(RUN, None).unwrap();
        assert!(report.kept.is_empty(), "after {steps}: {report:?}");
        assert_eq!(files(workspace.root.path()), before, "after {steps}");
        assert_eq!(record(&workspace, RUN).undo, Some(UndoState::Undone));
        let mut trashed = trash(&workspace);
        trashed.sort();
        assert_eq!(
            trashed,
            ["Buy seeds.md", "New.md", "Old.md"],
            "after {steps}"
        );
    }
}

fn trash(workspace: &Workspace) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![workspace.path(".noura/trash")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                folders.push(entry.path());
            } else {
                found.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
    }
    found
}

#[test]
fn a_malformed_line_keeps_the_record_readable_and_refuses_undo() {
    for line in [
        "Undo this, please.".to_owned(),
        format!("- created `../outside.md` · to {KEY} · key {KEY}"),
        format!("- deleted `.noura/workspace.yaml` · from {KEY} · key {KEY}"),
    ] {
        let (workspace, _) = run_with_four_changes();
        let path = workspace.path(&record_path(RUN));
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push_str(&line);
        text.push('\n');
        std::fs::write(&path, text).unwrap();
        let run = record(&workspace, RUN);
        assert_eq!(run.status, orb::RunStatus::Succeeded);
        let refused = workspace.engine.undo_run(RUN, None).unwrap_err();
        assert_eq!(refused.code, "run_log_malformed", "{line}");
        assert!(workspace.read("Notes/New.md").is_some());
        assert!(!workspace.path("outside.md").exists());
        assert!(workspace.root.path().join(".noura/workspace.yaml").exists());
    }
}

#[test]
fn a_running_run_isnt_undone() {
    let workspace = Workspace::new();
    start_run(&workspace, RUN);
    {
        let _scope = workspace.engine.open_run_scope(RUN, KEY, None).unwrap();
        workspace.engine.create_file("Notes/New.md", b"x").unwrap();
    }
    let refused = workspace.engine.undo_run(RUN, None).unwrap_err();
    assert_eq!(refused.code, "run_running");
    assert!(workspace.read("Notes/New.md").is_some());
}

/// Stop the index from changing its file list, as a full disk or a broken
/// index would.
fn refuse_index_writes(workspace: &Workspace) -> rusqlite::Connection {
    let connection = rusqlite::Connection::open(workspace.engine.index_path()).unwrap();
    connection
        .execute_batch(
            "CREATE TRIGGER refuse_insert BEFORE INSERT ON files \
               BEGIN SELECT RAISE(ABORT, 'the index refuses writes'); END;
             CREATE TRIGGER refuse_update BEFORE UPDATE ON files \
               BEGIN SELECT RAISE(ABORT, 'the index refuses writes'); END;",
        )
        .unwrap();
    connection
}

#[test]
fn the_log_and_the_undo_reach_the_disk_while_the_index_refuses_writes() {
    let workspace = Workspace::new();
    note(&workspace, "Notes/Plan.md", "Plant garlic.\n");
    let before = files(workspace.root.path());
    start_run(&workspace, RUN);
    let connection = refuse_index_writes(&workspace);
    {
        let _scope = workspace
            .engine
            .open_run_scope(RUN, KEY, Some(&record_path(RUN)))
            .unwrap();
        edit_raw(&workspace, "Notes/Plan.md", "Plant garlic in October.\n");
        workspace.engine.create_file("Notes/New.md", b"x").unwrap();
    }
    // Key lines and the end of the run reach the record too.
    workspace
        .engine
        .update_run_record(RUN, Some(&record_path(RUN)), |record| {
            let mut log = RunLog::parse(&record.body);
            log.set_call(workspace_format::run_log::CallLine {
                tool: "noura__edit".into(),
                ended: "completed".into(),
                key: Some(KEY.into()),
            });
            record.body = log.serialize();
        })
        .unwrap();
    end_run(&workspace, RUN);
    let run = record(&workspace, RUN);
    assert_eq!(RunLog::parse(&run.log).changes().count(), 2);
    assert!(RunLog::parse(&run.log).call(KEY).is_some());

    let report = workspace
        .engine
        .undo_run(RUN, Some(&record_path(RUN)))
        .unwrap();
    assert_eq!(report.undone.len(), 2);
    assert_eq!(files(workspace.root.path()), before);

    // Once the index takes writes again, an index rebuilt from the files
    // agrees.
    connection
        .execute_batch("DROP TRIGGER refuse_insert; DROP TRIGGER refuse_update;")
        .unwrap();
    drop(connection);
    workspace.engine.rebuild_index().unwrap();
    let listed = workspace.engine.list_objects(orb::ORB_RUN_TYPE).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        orb::read_orb_run(&listed[0]).unwrap().undo,
        Some(UndoState::Undone)
    );
}

#[test]
fn a_moved_record_is_found_by_its_id_and_an_index_rebuilt_from_files_still_undoes() {
    let (workspace, before) = run_with_four_changes();
    // The chat's folder moves, with the record in it, and the index goes.
    std::fs::rename(
        workspace.path("Chats/Garden"),
        workspace.path("Chats/Kitchen"),
    )
    .unwrap();
    let index = workspace.engine.index_path().to_owned();
    let workspace = {
        let Workspace {
            root,
            app_data,
            engine,
        } = workspace;
        drop(engine);
        std::fs::remove_file(&index).unwrap();
        let engine = WorkspaceEngine::open_with_app_data(root.path(), app_data.path()).unwrap();
        Workspace {
            root,
            app_data,
            engine,
        }
    };
    let report = workspace
        .engine
        .undo_run(RUN, Some(&record_path(RUN)))
        .unwrap();
    assert_eq!(report.undone.len(), 4);
    assert_eq!(files(workspace.root.path()), before);
    assert!(
        workspace
            .read(&format!("Chats/Kitchen/Runs/2026-11-21/{RUN}.md"))
            .is_some()
    );
}

#[test]
fn a_deleted_note_that_came_back_elsewhere_keeps_its_place() {
    let (workspace, _) = run_with_four_changes();
    let run = record(&workspace, RUN);
    let deleted = RunLog::parse(&run.log)
        .changes()
        .find(|change| change.kind == ChangeKind::Deleted)
        .cloned()
        .unwrap();
    // You put the note back from the trash, in another folder.
    let copy = workspace
        .read(&format!(
            "{UNDO_FOLDER}/{RUN}/{}",
            deleted.before.as_deref().unwrap()
        ))
        .unwrap();
    std::fs::create_dir_all(workspace.path("Archive")).unwrap();
    std::fs::write(workspace.path("Archive/Old.md"), &copy).unwrap();
    workspace.engine.rebuild_index().unwrap();
    let report = workspace.engine.undo_run(RUN, None).unwrap();
    assert_eq!(report.kept, ["Notes/Old.md"]);
    assert!(workspace.read("Notes/Old.md").is_none());
    assert_eq!(workspace.read("Archive/Old.md").unwrap(), copy);
}

#[test]
fn retention_removes_the_oldest_folders_and_the_record_says_so() {
    let (workspace, _) = run_with_four_changes();
    start_run(&workspace, OTHER_RUN);
    {
        let _scope = workspace
            .engine
            .open_run_scope(OTHER_RUN, KEY, None)
            .unwrap();
        edit_raw(&workspace, "Notes/Plan.md", "Plant garlic in November.\n");
    }
    end_run(&workspace, OTHER_RUN);
    let now = SystemTime::now();
    // Nothing is old or large yet.
    assert!(
        workspace
            .engine
            .expire_undo_folders(now)
            .unwrap()
            .is_empty()
    );
    // Past the size limit, the oldest goes first.
    let first = std::fs::metadata(workspace.path(&format!("{UNDO_FOLDER}/{RUN}")))
        .unwrap()
        .modified()
        .unwrap();
    filetime_set(
        &workspace.path(&format!("{UNDO_FOLDER}/{RUN}")),
        first - Duration::from_secs(60),
    );
    let other_size: u64 = std::fs::read_dir(workspace.path(&format!("{UNDO_FOLDER}/{OTHER_RUN}")))
        .unwrap()
        .map(|entry| entry.unwrap().metadata().unwrap().len())
        .sum();
    let expired = workspace
        .engine
        .expire_undo_folders_within(now, Duration::from_secs(3600), other_size)
        .unwrap();
    assert_eq!(expired, [RUN]);
    assert!(!workspace.engine.has_undo_folder(RUN));
    assert_eq!(record(&workspace, RUN).undo, Some(UndoState::Expired));
    let refused = workspace.engine.undo_run(RUN, None).unwrap_err();
    assert_eq!(refused.code, "run_undo_expired");
    assert!(workspace.read("Notes/New.md").is_some());
    // Past 30 days, the rest goes.
    let expired = workspace
        .engine
        .expire_undo_folders(now + Duration::from_secs(31 * 24 * 60 * 60))
        .unwrap();
    assert_eq!(expired, [OTHER_RUN]);
    assert_eq!(record(&workspace, OTHER_RUN).undo, Some(UndoState::Expired));
}

/// Set the time `folder` and each file in it last changed to `time`.
fn filetime_set(folder: &Path, time: SystemTime) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let file = std::fs::File::options()
            .write(true)
            .open(entry.unwrap().path())
            .unwrap();
        file.set_modified(time).unwrap();
    }
    std::fs::File::open(folder)
        .and_then(|folder| folder.set_modified(time))
        .ok();
}

#[test]
fn undo_folders_stay_private() {
    let (workspace, _) = run_with_four_changes();
    let copy = std::fs::read_dir(workspace.path(&format!("{UNDO_FOLDER}/{RUN}")))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name()
        .to_string_lossy()
        .into_owned();
    let inside = format!("{UNDO_FOLDER}/{RUN}/{copy}");
    // Sync carries none of it, and the workspace lists none of it.
    let listing = workspace.engine.synced_listing().unwrap();
    assert!(
        listing
            .files
            .iter()
            .all(|file| !file.relative_path.starts_with(".noura/undo")),
    );
    assert!(
        workspace
            .engine
            .list_workspace_entries()
            .unwrap()
            .iter()
            .all(|entry| !entry.relative_path.starts_with(".noura"))
    );
    // Callers can't read or write it by path.
    assert!(workspace.engine.read_raw_markdown(&inside).is_err());
    assert!(workspace.engine.read_synced(&inside).is_err());
    assert!(
        workspace
            .engine
            .create_file(&format!("{UNDO_FOLDER}/x"), b"x")
            .is_err()
    );
    assert!(
        workspace
            .engine
            .create_object_checked(
                CreateObjectInput {
                    object_type: "note".into(),
                    title: String::new(),
                    body: String::new(),
                    relative_path: Some(format!("{UNDO_FOLDER}/{RUN}/x.md")),
                    properties: Default::default(),
                },
                &workspace_format::ObjectTypeRegistry::new(),
            )
            .is_err()
    );
    assert!(
        workspace
            .engine
            .update_object_at(
                &inside,
                ObjectPatch {
                    title: None,
                    body: Some(String::new()),
                    properties: Default::default(),
                    remove_properties: Vec::new(),
                    expected_revision: copy.clone(),
                },
            )
            .is_err()
    );
}

#[test]
fn a_record_the_index_refuses_holds_up_no_other_read() {
    let workspace = Workspace::new();
    let plan = note(&workspace, "Notes/Plan.md", "Plant garlic.\n");
    start_run(&workspace, RUN);
    let connection = refuse_index_writes(&workspace);
    // The run writes its call's line twice while the index refuses.
    for ended in ["started", "completed"] {
        workspace
            .engine
            .update_run_record(RUN, Some(&record_path(RUN)), |record| {
                let mut log = RunLog::parse(&record.body);
                log.set_call(workspace_format::run_log::CallLine {
                    tool: "tasks__create".into(),
                    ended: ended.into(),
                    key: Some(KEY.into()),
                });
                record.body = log.serialize();
            })
            .unwrap();
    }
    // A watcher reports the record and its folder, as Windows reports a
    // folder whose file changed: the poll and the reads after it still
    // work, since only the record waits for the index.
    workspace.engine.inject_watch_event(vec![
        workspace.path(&record_path(RUN)),
        workspace.path("Chats/Garden/Runs/2026-11-21"),
        workspace.path("Chats/Garden/Runs"),
    ]);
    workspace
        .engine
        .poll_watcher(Duration::from_millis(200))
        .unwrap();
    assert_eq!(workspace.engine.list_objects("note").unwrap().len(), 1);
    assert!(workspace.engine.read_object(&plan).is_ok());
    assert!(workspace.engine.read_raw_markdown("Notes/Plan.md").is_ok());
    let run = record(&workspace, RUN);
    assert_eq!(
        RunLog::parse(&run.log).call(KEY).unwrap().ended,
        "completed"
    );

    // Once the index takes writes, the next read catches the record up.
    connection
        .execute_batch("DROP TRIGGER refuse_insert; DROP TRIGGER refuse_update;")
        .unwrap();
    let listed = workspace.engine.list_objects(orb::ORB_RUN_TYPE).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].body, run.log);
    let indexed = workspace.engine.get_object(RUN).unwrap().unwrap();
    assert_eq!(indexed.body, run.log);
}
