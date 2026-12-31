//! Seam 3: the Tasks plugin in the real host. Its manifest declares the
//! `task` type with today's v1 fields, and other plugins change tasks only
//! through the commands it declares: a plugin that names Tasks as a
//! command target can call them, one that doesn't is denied, and Tasks
//! itself can't write an object of another type. The app-core suite runs
//! the same commands against real files.

use crate::support;
use std::{path::Path, sync::Arc};

use plugin_host::{
    Capability, Limits, ObjectRead, ObjectTypes, Router, RunningPlugin, Services, WorkspaceObjects,
    WorkspacePath, read_manifest,
};
use support::plugins::{self, FakeObjects, FakeWorkspace};
use workspace_format::PropertySchema;

/// The Tasks plugin's manifest, as its crate ships it.
const MANIFEST: &str = include_str!("../../../plugins/tasks/plugin.toml");

/// The Tasks plugin's fixture, which holds today's v1 task schema.
const FIXTURE: &str = include_str!("../../../plugins/tasks/fixtures/task-v1.json");

const TASK_ID: &str = "task_01jbcdefghjkmnpqrstvwxyz0a";

const GARDEN: &str = "project_01jbcdefghjkmnpqrstvwxyz0b";

/// A workspace holding the project Garden, which tasks link to.
fn garden() -> FakeWorkspace {
    FakeWorkspace {
        objects: vec![ObjectRead {
            id: GARDEN.to_owned(),
            object_type: "project".to_owned(),
            title: "Garden".to_owned(),
            path: WorkspacePath::new("Projects/Garden/Garden.md").unwrap(),
            body: String::new(),
            properties: "{}".to_owned(),
            revision: "rev-garden".to_owned(),
        }],
        ..FakeWorkspace::default()
    }
}

/// The Tasks plugin, started with what its manifest declares, the probe
/// as `caller` with `targets` as its command targets, and the objects the
/// plugins write.
struct Workspace {
    tasks: Arc<RunningPlugin>,
    caller: Arc<RunningPlugin>,
    types: ObjectTypes,
    objects: Arc<FakeObjects>,
    _router: Arc<Router>,
    _folders: Vec<tempfile::TempDir>,
}

impl Workspace {
    fn new(targets: &str) -> Option<Self> {
        let tasks = plugins::built("tasks_plugin")?;
        let probe = plugins::built("probe_plugin")?;
        let router = Arc::new(Router::default());
        let types = ObjectTypes::new();
        let objects = Arc::new(FakeObjects::default());
        let service: Arc<dyn WorkspaceObjects> = objects.clone();
        let folder = tempfile::tempdir().unwrap();
        let library = tempfile::tempdir().unwrap();
        plugins::write_folder(folder.path(), MANIFEST, "tasks_plugin.wasm", &tasks);
        let host = plugins::host(library.path());
        host.install(&host.inspect(folder.path()).unwrap()).unwrap();
        let loaded = host.load("tasks").unwrap();
        let tasks = host.start(
            &loaded,
            &loaded.manifest().capabilities,
            Services {
                objects: Some(service),
                workspace: Some(Arc::new(garden())),
                types: types.clone(),
                router: Arc::downgrade(&router),
                ..Services::default()
            },
        );
        let (caller, caller_folders) = plugins::start(
            "caller",
            &probe,
            &[
                "name = \"views\"",
                &format!("name = \"commands\"\ntargets = {targets}"),
            ],
            Services {
                router: Arc::downgrade(&router),
                ..Services::default()
            },
            Limits::for_backend(plugins::backend()),
        );
        router.insert(tasks.clone());
        router.insert(caller.clone());
        let [caller_folder, caller_library] = caller_folders;
        Some(Self {
            tasks,
            caller,
            types,
            objects,
            _router: router,
            _folders: vec![folder, library, caller_folder, caller_library],
        })
    }

    /// What the caller's call to the Tasks command `command` with `input`
    /// answered.
    fn call(&self, command: &str, input: &str) -> String {
        let nodes = self
            .caller
            .render(&format!("call:tasks/{command}:{input}"))
            .expect("the caller renders");
        plugins::texts(&nodes).join("\n")
    }

    /// The JSON a call answered with.
    fn answer(&self, command: &str, input: &str) -> serde_json::Value {
        let answer = self.call(command, input);
        let json = answer
            .strip_prefix("answer ")
            .unwrap_or_else(|| panic!("{command} failed: {answer}"));
        serde_json::from_str(json).unwrap()
    }

    /// The JSON of a call that failed.
    fn refusal(&self, command: &str, input: &str) -> serde_json::Value {
        let answer = self.call(command, input);
        let json = answer
            .strip_prefix("error failed ")
            .unwrap_or_else(|| panic!("{command} didn't fail: {answer}"));
        serde_json::from_str(json).unwrap()
    }
}

#[test]
fn the_manifest_declares_the_task_type_with_todays_v1_fields() {
    let manifest = read_manifest(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../plugins/tasks"
    )))
    .expect("the manifest reads");
    assert_eq!(manifest.id, "tasks");
    assert_eq!(
        manifest.capabilities,
        [
            Capability::WorkspaceRead,
            Capability::ObjectTypes,
            Capability::Views,
            Capability::InboxSections,
            Capability::Settings,
            Capability::Reminders,
            Capability::Commands {
                targets: Vec::new()
            },
            Capability::Tools {
                read_only: vec!["list".to_owned()]
            },
        ]
    );
    let Some(workspace) = Workspace::new("[\"hello\"]") else {
        return;
    };

    let registered = workspace.tasks.register_object_types().unwrap();

    assert_eq!(registered, [("task".to_owned(), Ok(()))]);
    assert_eq!(workspace.types.owner("task").as_deref(), Some("tasks"));
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    let expected: PropertySchema = serde_json::from_value(fixture["schema"].clone()).unwrap();
    assert_eq!(workspace.types.schemas().schema("task"), Some(&expected));
}

#[test]
fn tasks_declares_new_task_for_the_palette_and_five_commands_for_other_plugins() {
    let Some(workspace) = Workspace::new("[\"hello\"]") else {
        return;
    };

    let commands: Vec<(String, bool, bool)> = workspace
        .tasks
        .commands()
        .unwrap()
        .into_iter()
        .map(|command| (command.id, command.palette, command.plugins))
        .collect();

    assert_eq!(
        commands,
        [
            ("new-task".to_owned(), true, false),
            ("create".to_owned(), false, true),
            ("update".to_owned(), false, true),
            ("complete".to_owned(), false, true),
            ("reopen".to_owned(), false, true),
            ("list".to_owned(), false, true),
        ]
    );
}

#[test]
fn list_answers_every_task_or_one_projects_tasks_without_their_bodies() {
    let Some(workspace) = Workspace::new("[\"tasks\"]") else {
        return;
    };
    workspace.tasks.register_object_types().unwrap();
    let garden = "project_01jbcdefghjkmnpqrstvwxyz0b";
    workspace.answer(
        "create",
        &format!(r#"{{"title":"Weed the beds","properties":{{"project":"{garden}"}},"body":"All of them."}}"#),
    );

    let all = workspace.answer("list", "{}");
    let tasks = all["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["id"], TASK_ID);
    assert_eq!(tasks[0]["title"], "Weed the beds");
    assert_eq!(tasks[0]["revision"], "rev-1");
    // The file holds a link to the project, and the answer names the
    // project it leads to.
    assert_eq!(tasks[0]["properties"]["project"], "[[Garden]]");
    assert_eq!(tasks[0]["project_id"], garden);
    assert_eq!(tasks[0].get("body"), None);
    let garden_tasks = workspace.answer("list", &format!(r#"{{"project":"{garden}"}}"#));
    assert_eq!(garden_tasks["tasks"], all["tasks"]);
    let by_link = workspace.answer("list", r#"{"project":"[[garden]]"}"#);
    assert_eq!(by_link["tasks"], all["tasks"]);
    let other = workspace.answer(
        "list",
        r#"{"project":"project_01jbcdefghjkmnpqrstvwxyz0c"}"#,
    );
    assert_eq!(other["tasks"], serde_json::json!([]));
    assert_eq!(
        workspace.refusal("list", r#"{"project":7}"#)["code"],
        "invalid_input"
    );
}

#[test]
fn a_plugin_that_names_tasks_as_a_target_creates_updates_completes_and_reopens_tasks() {
    let Some(workspace) = Workspace::new("[\"tasks\"]") else {
        return;
    };
    workspace.tasks.register_object_types().unwrap();

    let created = workspace.answer(
        "create",
        r#"{"title":"Water the plants","properties":{"priority":"high"},"body":"Every morning."}"#,
    );
    assert_eq!(created["id"], TASK_ID);
    assert_eq!(created["revision"], "rev-1");
    assert_eq!(created["properties"]["priority"], "high");
    assert_eq!(created["body"], "Every morning.");

    let target = format!(r#""id":"{TASK_ID}","expected_revision":"rev-1""#);
    workspace.answer(
        "update",
        &format!(
            r#"{{{target},"properties":{{"status":"in-progress","priority":"urgent","project":"project_01jbcdefghjkmnpqrstvwxyz0b","source":"[[Garden]]","due":"2026-10-24","kanban_order":"a0"}}}}"#
        ),
    );
    workspace.answer(
        "update",
        &format!(r#"{{{target},"properties":{{"due":null}}}}"#),
    );
    workspace.answer("complete", &format!("{{{target}}}"));
    workspace.answer("reopen", &format!("{{{target}}}"));

    assert_eq!(
        workspace.objects.calls(),
        [
            "create task Water the plants".to_owned(),
            // A new status completes or reopens a repeating task, so only
            // that one reads the task first.
            format!("get {TASK_ID}"),
            format!(
                r#"update {TASK_ID} rev-1 {{"due":"2026-10-24","kanban_order":"a0","priority":"urgent","project":"[[Garden]]","source":"[[Garden]]","status":"in-progress"}}"#
            ),
            format!("update {TASK_ID} rev-1 {{}}"),
            format!("get {TASK_ID}"),
            format!(r#"update {TASK_ID} rev-1 {{"status":"done"}}"#),
            format!("get {TASK_ID}"),
            format!(r#"update {TASK_ID} rev-1 {{"status":"todo"}}"#),
        ]
    );
}

#[test]
fn a_plugin_that_doesnt_name_tasks_as_a_target_is_denied() {
    let Some(workspace) = Workspace::new("[\"hello\"]") else {
        return;
    };
    workspace.tasks.register_object_types().unwrap();

    for command in ["create", "update", "complete", "reopen", "list"] {
        assert_eq!(
            workspace.call(command, r#"{"title":"Water the plants"}"#),
            format!("error target-not-declared tasks/{command}")
        );
    }
    assert_eq!(workspace.objects.calls(), Vec::<String>::new());
}

#[test]
fn changes_need_the_tasks_id_and_revision_and_only_task_fields() {
    let Some(workspace) = Workspace::new("[\"tasks\"]") else {
        return;
    };
    workspace.tasks.register_object_types().unwrap();

    assert_eq!(
        workspace.refusal("complete", &format!(r#"{{"id":"{TASK_ID}"}}"#))["code"],
        "target_required"
    );
    let unknown = workspace.refusal(
        "update",
        &format!(
            r#"{{"id":"{TASK_ID}","expected_revision":"rev-1","properties":{{"color":"red"}}}}"#
        ),
    );
    assert_eq!(unknown["code"], "unknown_property");
    assert_eq!(unknown["property"], "color");
    assert_eq!(
        workspace.refusal("create", r#"{"title":"  "}"#)["code"],
        "title_required"
    );
    assert_eq!(
        workspace.refusal("create", "not json")["code"],
        "invalid_input"
    );
    assert_eq!(workspace.objects.calls(), Vec::<String>::new());
}

#[test]
fn tasks_cant_write_an_object_of_another_type() {
    let Some(workspace) = Workspace::new("[\"tasks\"]") else {
        return;
    };
    workspace.tasks.register_object_types().unwrap();
    let note = "note_01jbcdefghjkmnpqrstvwxyz0a";

    for (command, input) in [
        (
            "update",
            format!(
                r#"{{"id":"{note}","expected_revision":"rev-1","properties":{{"status":"done"}}}}"#
            ),
        ),
        (
            "complete",
            format!(r#"{{"id":"{note}","expected_revision":"rev-1"}}"#),
        ),
    ] {
        let refused = workspace.refusal(command, &input);
        assert_eq!(refused["code"], "not_a_task", "{command}");
        assert_eq!(refused["capability"], "object-types", "{command}");
    }
    assert_eq!(workspace.objects.calls(), Vec::<String>::new());
}

/// A task's `source` links to the object it came from, of any type. A
/// stable ID becomes the link Noura gives for its object, and `null`
/// clears it.
#[test]
fn create_and_update_take_a_source_link_or_a_stable_id() {
    let Some(workspace) = Workspace::new("[\"tasks\"]") else {
        return;
    };
    workspace.tasks.register_object_types().unwrap();

    let created = workspace.answer(
        "create",
        r#"{"title":"Send the notes","properties":{"source":"[[Team sync]]"}}"#,
    );
    assert_eq!(created["properties"]["source"], "[[Team sync]]");

    let target = format!(r#""id":"{TASK_ID}","expected_revision":"rev-1""#);
    workspace.answer(
        "update",
        &format!(r#"{{{target},"properties":{{"source":"{GARDEN}"}}}}"#),
    );
    workspace.answer(
        "update",
        &format!(r#"{{{target},"properties":{{"source":null}}}}"#),
    );
    assert_eq!(
        workspace.objects.calls()[1..],
        [
            format!(r#"update {TASK_ID} rev-1 {{"source":"[[Garden]]"}}"#),
            format!("update {TASK_ID} rev-1 {{}}"),
        ]
    );
}

#[test]
fn tasks_exports_upcoming_reminders_and_completes_on_done_action() {
    let Some(tasks_wasm) = plugins::built("tasks_plugin") else {
        return;
    };
    let objects = Arc::new(FakeObjects::default());
    objects
        .objects
        .lock()
        .unwrap()
        .push(plugin_host::ObjectRecord {
            id: TASK_ID.to_owned(),
            object_type: "task".to_owned(),
            title: "Pay rent".to_owned(),
            path: WorkspacePath::new("tasks/Pay rent.md").unwrap(),
            body: String::new(),
            properties: serde_json::json!({
                "status": "todo",
                "priority": "medium",
                "due": "2026-12-21T15:00:00Z",
                "reminder": "-PT15M",
            })
            .to_string(),
            revision: "rev-1".to_owned(),
            created: None,
            updated: None,
            problem: None,
        });
    let folder = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    plugins::write_folder(folder.path(), MANIFEST, "tasks_plugin.wasm", &tasks_wasm);
    let host = plugins::host(library.path());
    host.install(&host.inspect(folder.path()).unwrap()).unwrap();
    let loaded = host.load("tasks").unwrap();
    let service: Arc<dyn WorkspaceObjects> = objects.clone();
    let plugin = host.start(
        &loaded,
        &loaded.manifest().capabilities,
        Services {
            objects: Some(service),
            workspace: Some(Arc::new(garden())),
            types: ObjectTypes::new(),
            ..Services::default()
        },
    );
    plugin.register_object_types().unwrap();

    let reminders = plugin
        .upcoming_reminders("2026-12-21T14:00:00Z", "2026-12-21T16:00:00Z")
        .unwrap();
    assert_eq!(reminders.len(), 1, "{reminders:?}");
    assert_eq!(reminders[0].object, TASK_ID);
    assert_eq!(reminders[0].at, "2026-12-21T14:45:00Z");
    assert_eq!(reminders[0].actions.len(), 2);

    plugin
        .reminder_acted(&reminders[0].id, TASK_ID, Some("done"))
        .unwrap();
    assert!(
        objects
            .calls()
            .iter()
            .any(|call| call.contains("update") && call.contains("\"status\":\"done\"")),
        "{:?}",
        objects.calls()
    );
}
