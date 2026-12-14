//! The activity log: each file a run's tool call creates, edits or deletes
//! lands in the run's record, with its revisions and the call's key,
//! before the tool answers. A plain chat's run here writes a note, edits
//! one, creates a task through the Tasks plugin and deletes a note.

use crate::support;
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use app_core::{AiOrbRunStatus, App};
use local_core::{AiToolCall, RawSaveInput};
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
    note, plugins, tasks,
};
use workspace_format::{
    orb,
    run_log::{ChangeKind, RunLog},
};

/// A run that changed four files, in a workspace you can open again.
pub(crate) struct Changed {
    pub(crate) app: App,
    pub(crate) fixture: Fixture,
    /// The workspace's files before the run, outside its chats.
    pub(crate) before: Vec<(String, Vec<u8>)>,
    pub(crate) run: String,
    pub(crate) chat: String,
    /// The calls' IDs, in the order the model asked for them.
    pub(crate) calls: Vec<String>,
    /// What the run's record listed as each call returned, by call.
    pub(crate) listed: Arc<Mutex<Vec<usize>>>,
    pub(crate) provider: Arc<FakeProvider>,
    /// The provider Local's ID.
    pub(crate) provider_id: String,
    /// Kept until the app closes.
    pub(crate) _plugins: Vec<plugins::PluginFolder>,
}

impl Changed {
    /// Close the app and open it again on the same app data, as the next
    /// launch does.
    pub(crate) fn relaunch(&mut self, system: Arc<FakeSystem>) {
        self.app.close_window();
        let app = self.fixture.app_with(system);
        drop(std::mem::replace(&mut self.app, app));
    }
}

/// Every file under the workspace outside `.noura` and the chats, by
/// path, with its bytes.
pub(crate) fn files(root: &Path) -> Vec<(String, Vec<u8>)> {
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
            if relative.starts_with(".noura") || relative.to_lowercase().starts_with("chats") {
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

/// The run records under the workspace's chats, by path, with their text.
pub(crate) fn records(root: &Path) -> Vec<(String, String)> {
    // A hidden file beside a record is the temporary file of a write in
    // progress, as one that settles the run makes.
    let mut found: Vec<(String, String)> = ai::chat_files(root)
        .into_iter()
        .filter(|(path, _)| {
            path.contains("/Runs/")
                && !path
                    .rsplit('/')
                    .next()
                    .is_some_and(|name| name.starts_with('.'))
        })
        .collect();
    found.sort();
    found
}

/// The run record of `run`, read.
pub(crate) fn record(root: &Path, run: &str) -> orb::OrbRun {
    let (path, text) = records(root)
        .into_iter()
        .find(|(path, _)| path.ends_with(&format!("{run}.md")))
        .unwrap();
    match workspace_format::parse_markdown(&path, text.as_bytes()) {
        workspace_format::ParsedMarkdown::Managed(object) => orb::read_orb_run(&object).unwrap(),
        other => panic!("{other:?}"),
    }
}

/// A plain chat's run whose four calls write `Notes/New.md`, edit
/// `Notes/Plan.md`, create the task Buy seeds through the Tasks plugin and
/// delete `Notes/Old.md`, with Ask before the AI changes your workspace
/// off. The echo tool stands in for tools that write notes: what the test
/// changes while it runs counts as its call's change. Its calls still ask,
/// and the test allows each.
pub(crate) fn run_with_four_changes() -> Option<Changed> {
    let fixture = Fixture::new(&[
        (
            "Notes/Plan.md",
            &note("01jd8x3k9q2m7v4c6b1n0p5r8a", "Plant garlic.\n"),
        ),
        (
            "Notes/Old.md",
            &note("01jd8x3k9q2m7v4c6b1n0p5r8b", "Old plans.\n"),
        ),
    ]);
    let mut app = fixture.app_with(FakeSystem::new());
    let component = plugins::built("tasks_plugin")?;
    let tasks_folder = plugins::PluginFolder::new(tasks::MANIFEST, "tasks_plugin.wasm", &component);
    plugins::install_and_enable(&mut app, tasks_folder.path(), "tasks");
    let probe = plugins::folder_for(
        "probe_plugin",
        "echoer",
        &["name = \"views\"", "name = \"tools\""],
    )?;
    plugins::install_and_enable(&mut app, probe.path(), "echoer");
    let provider = FakeProvider::new();
    let chat_plugin = ai::with_ai(&mut app, &provider)?;
    let id = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.set_ai_asks_before_changes(false).unwrap();
    support::settle(&mut app);
    let before = files(&fixture.root);

    // The echo calls change notes, in turn, as they run.
    let engine = app.workspace_engine().unwrap();
    let echoes = Arc::new(AtomicUsize::new(0));
    app.set_ai_tool_gate(Some(Arc::new({
        let engine = engine.clone();
        move |tool: &str| {
            if tool != "echoer__echo" {
                return;
            }
            match echoes.fetch_add(1, Ordering::SeqCst) {
                0 => engine
                    .create_file("Notes/New.md", b"# New\n\nA new note.\n")
                    .unwrap(),
                1 => {
                    let read = engine.read_raw_markdown("Notes/Plan.md").unwrap();
                    engine
                        .save_raw_markdown(RawSaveInput {
                            relative_path: "Notes/Plan.md".into(),
                            base_revision: read.revision,
                            local_body: read
                                .body
                                .replace("Plant garlic.", "Plant garlic in October."),
                            base_body: read.body,
                        })
                        .unwrap();
                }
                _ => {
                    let read = engine.read_raw_markdown("Notes/Old.md").unwrap();
                    engine
                        .delete_object("note_01jd8x3k9q2m7v4c6b1n0p5r8b", &read.revision)
                        .unwrap();
                }
            }
        }
    })));
    // Once each call returns, before Noura writes anything about it, the
    // record already lists what it changed.
    let listed = Arc::new(Mutex::new(Vec::new()));
    app.set_ai_tool_answered(Some(Arc::new({
        let root = fixture.root.clone();
        let listed = listed.clone();
        move |_tool: &str| {
            let count = records(&root)
                .first()
                .map(|(_, text)| RunLog::parse(ai::body(text)).changes().count())
                .unwrap_or_default();
            listed.lock().unwrap().push(count);
        }
    })));

    ai::send(&mut app, "Tidy my garden notes", &id);
    ai::wait_until(&mut app, "the request leaves", |_| {
        provider.requests().len() == 1
    });
    let calls: Vec<String> = (1..=4).map(|n| format!("call_{n}")).collect();
    let call = |id: &str, name: &str, arguments: serde_json::Value| AiToolCall {
        call_id: id.into(),
        name: name.into(),
        arguments,
    };
    provider.call_tools(
        0,
        vec![
            call(
                &calls[0],
                "echoer__echo",
                serde_json::json!({ "text": "write" }),
            ),
            call(
                &calls[1],
                "echoer__echo",
                serde_json::json!({ "text": "edit" }),
            ),
            call(
                &calls[2],
                "tasks__create",
                serde_json::json!({ "title": "Buy seeds" }),
            ),
            call(
                &calls[3],
                "echoer__echo",
                serde_json::json!({ "text": "delete" }),
            ),
        ],
    );
    // The echo tool's plugin doesn't say what its tool may do, so each of
    // its calls asks; you allow each one.
    for _ in 0..3 {
        let prompt = ai::tool_prompt(&mut app);
        app.answer_ai_tool(&prompt, true);
    }
    ai::wait_until(&mut app, "the answer goes on", |_| {
        provider.requests().len() == 2
    });
    provider.say(1, "Done.");
    provider.finish(1);
    ai::wait_until(&mut app, "the answer ends", |app| {
        ai::lines(app).contains(&"md: Done.".to_owned())
    });
    // The run's record says how it ended a moment after the answer shows.
    let root = fixture.root.clone();
    ai::wait_until(&mut app, "the run's record ends", |_| {
        let records = records(&root);
        records.len() == 1
            && matches!(
                workspace_format::parse_markdown(&records[0].0, records[0].1.as_bytes()),
                workspace_format::ParsedMarkdown::Managed(object)
                    if orb::read_orb_run(&object)
                        .is_ok_and(|run| run.status != orb::RunStatus::Running)
            )
    });
    app.set_ai_tool_gate(None);
    app.set_ai_tool_answered(None);
    let chat = ai::chat_ids(&app)[0].clone();
    // The answer shows before the run ends, and Undo waits for its end:
    // its record says it succeeded only once it no longer runs.
    ai::wait_until(&mut app, "the run ends", |app| {
        app.ai_chat_runs(&chat).is_ok_and(|runs| {
            runs.first()
                .is_some_and(|run| run.status == AiOrbRunStatus::Succeeded)
        })
    });
    let records = records(&fixture.root);
    assert_eq!(records.len(), 1, "{records:?}");
    let run = Path::new(&records[0].0)
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    Some(Changed {
        app,
        fixture,
        before,
        run,
        chat,
        calls,
        listed,
        provider,
        provider_id: id,
        _plugins: vec![tasks_folder, probe, chat_plugin],
    })
}

#[test]
fn each_change_is_logged_before_the_answer() {
    let Some(changed) = run_with_four_changes() else {
        return;
    };
    // Each call's change was in the record when it returned.
    assert_eq!(*changed.listed.lock().unwrap(), [1, 2, 3, 4]);

    let run = record(&changed.fixture.root, &changed.run);
    assert_eq!(run.status, orb::RunStatus::Succeeded);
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
    // Each names the key of the call that made it, from the run's first
    // answer, and the file's revisions on either side.
    for (change, call) in changes.iter().zip(&changed.calls) {
        assert_eq!(change.key, orb::call_key(&changed.run, 1, call));
        assert!(log.call(&change.key).is_some(), "{}", run.log);
    }
    let revision = |bytes: &[u8]| workspace_format::revision(bytes);
    let plan = &changed
        .before
        .iter()
        .find(|(path, _)| path == "Notes/Plan.md")
        .unwrap()
        .1;
    assert_eq!(changes[1].before.as_deref(), Some(revision(plan).as_str()));
    assert_eq!(
        changes[1].after.as_deref(),
        Some(revision(&changed.fixture.read("Notes/Plan.md")).as_str())
    );
    assert_eq!(
        changes[2].after.as_deref(),
        Some(revision(&changed.fixture.read("Tasks/Buy seeds.md")).as_str())
    );
    assert!(
        changes[2]
            .object
            .as_deref()
            .is_some_and(|id| id.starts_with("task_"))
    );
    assert_eq!(
        changes[3].object.as_deref(),
        Some("note_01jd8x3k9q2m7v4c6b1n0p5r8b")
    );
    assert_eq!(run.tool_calls, 4);

    // The chat says the run changed four files and can undo them.
    let runs = changed.app.ai_chat_runs(&changed.chat).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].changes, 4);
    assert!(runs[0].can_undo && !runs[0].undone, "{:?}", runs[0]);
}
