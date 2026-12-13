//! Undo run: it puts back every file a run changed, newest first, the
//! deleted note included, and removes what the run created. A file you
//! changed after the run keeps your change. An undo a quit cut short
//! finishes at the next launch, undoing nothing twice, and a second undo
//! changes nothing. Undo copies go after 30 days, and stay out of reach of
//! sync, plugins, model tools and tools outside Noura.

use crate::{
    activity::{self, Changed, files, record, run_with_four_changes},
    support,
};
use std::time::Duration;

use app_core::AgentWorkspace;
use local_core::{AiToolCall, UNDO_FOLDER};
use support::{
    FakeSystem,
    ai::{self},
    plugins,
};
use workspace_format::{
    orb::UndoState,
    run_log::{ChangeState, RunLog},
};

fn states(changed: &Changed) -> Vec<ChangeState> {
    RunLog::parse(&record(&changed.fixture.root, &changed.run).log)
        .changes()
        .map(|change| change.state)
        .collect()
}

#[test]
fn undo_restores_every_change() {
    let Some(mut changed) = run_with_four_changes() else {
        return;
    };
    assert_ne!(files(&changed.fixture.root), changed.before);
    let undone = changed.app.undo_ai_run(&changed.run).unwrap();
    assert!(undone.undone && !undone.can_undo, "{undone:?}");
    assert!(undone.kept.is_empty(), "{undone:?}");
    // Every file is as it was, byte for byte: the edit and the deleted
    // note are back, and the new note and the task are gone.
    assert_eq!(files(&changed.fixture.root), changed.before);
    assert!(!changed.fixture.exists("Tasks/Buy seeds.md"));
    assert_eq!(states(&changed), [ChangeState::Undone; 4]);
    assert_eq!(
        record(&changed.fixture.root, &changed.run).undo,
        Some(UndoState::Undone)
    );
    // The notes read again from their files.
    plugins::wait_until(&mut changed.app, "the deleted note lists again", |app| {
        app.workspace_engine()
            .unwrap()
            .read_object("note_01jd8x3k9q2m7v4c6b1n0p5r8b")
            .is_ok()
    });
}

#[test]
fn a_later_edit_wins() {
    let Some(mut changed) = run_with_four_changes() else {
        return;
    };
    // You edit the note the run edited, in another app.
    std::fs::write(
        changed.fixture.root.join("Notes/Plan.md"),
        b"My own plan.\n",
    )
    .unwrap();
    let undone = changed.app.undo_ai_run(&changed.run).unwrap();
    assert_eq!(undone.kept, ["Notes/Plan.md"]);
    assert_eq!(changed.fixture.read("Notes/Plan.md"), b"My own plan.\n");
    // The rest went back.
    let now = files(&changed.fixture.root);
    let others = |files: &[(String, Vec<u8>)]| -> Vec<(String, Vec<u8>)> {
        files
            .iter()
            .filter(|(path, _)| path != "Notes/Plan.md")
            .cloned()
            .collect()
    };
    assert_eq!(others(&now), others(&changed.before));
    assert_eq!(
        states(&changed),
        [
            ChangeState::Undone,
            ChangeState::Kept,
            ChangeState::Undone,
            ChangeState::Undone
        ]
    );
    // The chat lists the file it kept.
    let runs = changed.app.ai_chat_runs(&changed.chat).unwrap();
    assert_eq!(runs[0].kept, ["Notes/Plan.md"]);
}

#[test]
fn an_interrupted_undo_finishes() {
    // One step marks the undo, then two for each change: its file and its
    // line in the record. Stop after each in turn, then launch again.
    for steps in 1..=8 {
        let Some(mut changed) = run_with_four_changes() else {
            return;
        };
        let engine = changed.app.workspace_engine().unwrap();
        engine.stop_undo_after(Some(steps));
        assert!(
            changed.app.undo_ai_run(&changed.run).is_err(),
            "after {steps}"
        );
        drop(engine);
        assert_eq!(
            record(&changed.fixture.root, &changed.run).undo,
            Some(UndoState::Undoing),
            "after {steps}"
        );
        changed.relaunch(FakeSystem::new());
        let root = changed.fixture.root.clone();
        let run = changed.run.clone();
        plugins::wait_until(&mut changed.app, "the undo finishes", |_| {
            record(&root, &run).undo == Some(UndoState::Undone)
        });
        assert_eq!(
            files(&changed.fixture.root),
            changed.before,
            "after {steps}"
        );
        assert_eq!(states(&changed), [ChangeState::Undone; 4], "after {steps}");
    }
}

#[test]
fn undo_is_idempotent() {
    let Some(mut changed) = run_with_four_changes() else {
        return;
    };
    let first = changed.app.undo_ai_run(&changed.run).unwrap();
    let records = activity::records(&changed.fixture.root);
    let second = changed.app.undo_ai_run(&changed.run).unwrap();
    assert_eq!(second, first);
    assert_eq!(activity::records(&changed.fixture.root), records);
    assert_eq!(files(&changed.fixture.root), changed.before);
}

#[test]
fn retention() {
    let Some(mut changed) = run_with_four_changes() else {
        return;
    };
    let folder = changed
        .fixture
        .root
        .join(format!("{UNDO_FOLDER}/{}", changed.run));
    assert!(folder.is_dir());
    // At the next launch 31 days on, the run's undo copies go, and its
    // record says it can't be undone.
    let later = jiff::Timestamp::now() + Duration::from_secs(31 * 24 * 60 * 60);
    let system = FakeSystem::new();
    system.set_clock(&later.to_string(), "America/Toronto");
    changed.relaunch(system);
    let root = changed.fixture.root.clone();
    let run = changed.run.clone();
    plugins::wait_until(&mut changed.app, "the undo copies go", |_| {
        record(&root, &run).undo == Some(UndoState::Expired) && !folder.exists()
    });
    let runs = changed.app.ai_chat_runs(&changed.chat).unwrap();
    assert!(!runs[0].can_undo, "{:?}", runs[0]);
    assert!(changed.app.undo_ai_run(&changed.run).is_err());
    assert!(changed.fixture.exists("Notes/New.md"));
}

#[test]
fn undo_folders_stay_private() {
    let Some(mut changed) = run_with_four_changes() else {
        return;
    };
    let folder = format!("{UNDO_FOLDER}/{}", changed.run);
    let copy = std::fs::read_dir(changed.fixture.root.join(&folder))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name()
        .to_string_lossy()
        .into_owned();
    let inside = format!("{folder}/{copy}");
    let engine = changed.app.workspace_engine().unwrap();
    // Sync never carries them.
    let listing = engine.synced_listing().unwrap();
    assert!(
        listing
            .files
            .iter()
            .all(|file| !file.relative_path.starts_with(UNDO_FOLDER))
    );
    // A plugin's reads can't reach them, nor list them.
    assert!(engine.read_file(&inside, 1 << 20).is_err());
    assert!(
        engine
            .list_workspace_entries()
            .unwrap()
            .iter()
            .all(|entry| !entry.relative_path.starts_with(".noura"))
    );
    drop(engine);
    // Nor can a tool outside Noura.
    let agent =
        AgentWorkspace::open(changed.fixture.app_data.path(), &changed.fixture.root).unwrap();
    let workspace = agent.workspace();
    assert!(workspace.read_item_at(&inside).is_err());
    assert!(workspace.create_named_note(&folder, "x", "x").is_err());
    drop(agent);
    // Nor the model's read.
    let provider = changed.provider.clone();
    ai::send(&mut changed.app, "Read the copy", &changed.provider_id);
    ai::wait_until(&mut changed.app, "the request leaves", |_| {
        provider.requests().len() == 3
    });
    provider.call_tools(
        2,
        vec![AiToolCall {
            call_id: "call_read".into(),
            name: "noura__read".into(),
            arguments: serde_json::json!({ "link": inside }),
        }],
    );
    let result = ai::tool_result(&mut changed.app, &changed.fixture.root, "call_read");
    assert!(result.get("body").is_none(), "{result}");
    let copy_text = String::from_utf8_lossy(&changed.fixture.read(&inside)).into_owned();
    assert!(!result.to_string().contains(copy_text.trim()), "{result}");
}
