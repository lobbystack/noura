//! Links by title (ADR 0005): the kernel rewrites every link to a file
//! that moves or gets a new title, inside Noura or in another app, checks
//! each file's revision before it writes, and finds backlinks in the
//! index.

use std::collections::BTreeMap;
use std::path::Path;

use local_core::{CreateObjectInput, ObjectPatch, SearchInput, WorkspaceEngine};
use tempfile::TempDir;
use workspace_format::{ObjectTypeRegistry, PropertySchema};

const GARDEN: &str = "project_01j00000000000000000000001";
const TASK: &str = "task_01j00000000000000000000002";

struct Fixture {
    root: TempDir,
    _app_data: TempDir,
    engine: WorkspaceEngine,
}

impl Fixture {
    fn new(files: &[(&str, &str)]) -> Self {
        let root = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        for (path, text) in files {
            write(root.path(), path, text);
        }
        let engine = WorkspaceEngine::create_with_app_data(root.path(), app_data.path()).unwrap();
        engine.reconcile().unwrap();
        Self {
            root,
            _app_data: app_data,
            engine,
        }
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.path().join(path)).unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        write(self.root.path(), path, text);
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn project(id: &str) -> String {
    format!("---\nid: {id}\ntype: project\nstatus: active\n---\nOverview.\n")
}

fn task(id: &str, project: &str) -> String {
    format!(
        "---\nid: {id}\ntype: task\nstatus: todo\nproject: '{project}'\n# kept as written\npriority: high\n---\nSee {project}.\n"
    )
}

fn tasks_schema() -> ObjectTypeRegistry {
    let mut registry = ObjectTypeRegistry::new();
    let schema: PropertySchema = serde_json::from_value(serde_json::json!({
        "properties": [
            { "name": "project", "kind": { "reference": "project" }, "nullable": true },
            { "name": "source", "kind": { "reference": "*" }, "nullable": true },
            { "name": "related", "kind": { "list": { "reference": "*" } } }
        ]
    }))
    .unwrap();
    registry.register("task", schema).unwrap();
    registry
}

fn workspace() -> Fixture {
    Fixture::new(&[
        ("Projects/Garden/Garden.md", &project(GARDEN)),
        ("Tasks/Weed.md", &task(TASK, "[[Garden]]")),
        (
            "Notes/Plan.md",
            "Start with [[Garden#Beds|the beds]], then ![[Garden]].\n`[[Garden]]` stays.\n",
        ),
        ("Notes/Other.md", "Nothing about it.\n"),
    ])
}

#[test]
fn an_in_app_rename_rewrites_body_and_property_links_and_nothing_else() {
    let fixture = workspace();
    let revision = fixture.engine.read_object(GARDEN).unwrap().revision;
    let other_before = fixture.read("Notes/Other.md");

    fixture
        .engine
        .update_object(
            GARDEN,
            ObjectPatch {
                title: Some("Backyard".into()),
                body: None,
                properties: BTreeMap::new(),
                remove_properties: Vec::new(),
                expected_revision: revision,
            },
        )
        .unwrap();

    assert_eq!(fixture.read("Tasks/Weed.md"), task(TASK, "[[Backyard]]"));
    assert_eq!(
        fixture.read("Notes/Plan.md"),
        "Start with [[Backyard#Beds|the beds]], then ![[Backyard]].\n`[[Garden]]` stays.\n"
    );
    assert_eq!(fixture.read("Notes/Other.md"), other_before);
    assert!(
        fixture
            .engine
            .state()
            .diagnostics
            .iter()
            .all(|problem| problem.code != "stale_link")
    );
}

/// A note in a restricted folder gets a new name. Notes its readers share
/// follow it; one that others read too keeps the old name, and shows up
/// among the problems.
#[test]
fn a_restricted_files_new_name_stays_among_its_readers() {
    const PAY: &str = "note_01j00000000000000000000003";
    let note = format!("---\nid: {PAY}\ntype: note\n---\nPay.\n");
    let fixture = Fixture::new(&[
        ("HR/.noura-domain", "domain: EREREREREREREREREREREQ\n"),
        ("HR/Raises.md", &note),
        ("HR/Plan.md", "See [[Raises]].\n"),
        ("Shared.md", "See [[Raises]].\n"),
    ]);
    let person = |account: &str| local_core::Person {
        account: account.to_owned(),
        label: account.to_owned(),
    };
    fixture.engine.set_sync_people(
        true,
        Some("me".to_owned()),
        vec![person("me"), person("them")],
        vec![("11".repeat(16), vec![person("me")])],
    );
    let rename = |title: &str| {
        let revision = fixture.engine.read_object(PAY).unwrap().revision;
        let patch = ObjectPatch {
            title: Some(title.into()),
            body: None,
            properties: BTreeMap::new(),
            remove_properties: Vec::new(),
            expected_revision: revision,
        };
        fixture.engine.update_object(PAY, patch).unwrap();
    };
    rename("Raise for Ada");
    assert_eq!(fixture.read("HR/Plan.md"), "See [[Raise for Ada]].\n");
    assert_eq!(fixture.read("Shared.md"), "See [[Raises]].\n");
    let stale = || -> Vec<Option<String>> {
        let problems = fixture.engine.state().diagnostics;
        let stale = problems.iter().filter(|p| p.code == "stale_link");
        stale.map(|p| p.relative_path.clone()).collect()
    };
    assert_eq!(stale(), [Some("Shared.md".to_owned())]);

    // The old name back, and the link leads there again.
    rename("Raises");
    assert_eq!(fixture.read("HR/Plan.md"), "See [[Raises]].\n");
    assert_eq!(fixture.read("Shared.md"), "See [[Raises]].\n");
}

#[test]
fn a_rename_in_another_app_rewrites_links_once_the_kernel_sees_it() {
    let fixture = workspace();
    std::fs::rename(
        fixture.root.path().join("Projects/Garden/Garden.md"),
        fixture.root.path().join("Projects/Garden/Orchard.md"),
    )
    .unwrap();

    fixture.engine.reconcile().unwrap();

    assert_eq!(
        fixture.engine.read_object(GARDEN).unwrap().relative_path,
        "Projects/Garden/Orchard.md"
    );
    assert!(
        fixture
            .read("Tasks/Weed.md")
            .contains("project: '[[Orchard]]'")
    );
    assert!(fixture.read("Tasks/Weed.md").contains("See [[Orchard]]."));
    assert!(
        fixture
            .read("Notes/Plan.md")
            .contains("[[Orchard#Beds|the beds]]")
    );
}

#[test]
fn a_move_next_to_a_file_with_the_same_title_links_by_path() {
    let fixture = workspace();
    fixture.write("Archive/2025/Old/Garden.md", "An older garden.\n");
    fixture.engine.reconcile().unwrap();
    // `[[Garden]]` still leads to the project: the archived note is
    // further from the linking files.
    assert_eq!(
        fixture
            .engine
            .resolve_link(Some("Tasks/Weed.md"), "[[Garden]]")
            .unwrap()
            .as_deref(),
        Some("Projects/Garden/Garden.md")
    );

    let revision = fixture.engine.read_object(GARDEN).unwrap().revision;
    fixture
        .engine
        .move_object(GARDEN, "Archive/2025/Projects/Garden.md", &revision)
        .unwrap();

    // `[[Garden]]` would lead to the archived note now, so links to the
    // project take its path, and they still lead to it.
    let weed = fixture.read("Tasks/Weed.md");
    assert!(
        weed.contains("project: '[[Archive/2025/Projects/Garden]]'"),
        "{weed}"
    );
    assert_eq!(
        fixture
            .engine
            .resolve_link(Some("Tasks/Weed.md"), "[[Archive/2025/Projects/Garden]]")
            .unwrap()
            .as_deref(),
        Some("Archive/2025/Projects/Garden.md")
    );
}

#[test]
fn two_files_sharing_a_title_keep_their_own_links() {
    let fixture = Fixture::new(&[
        ("Home/Plan.md", "Home plan.\n"),
        ("Work/Plan.md", "Work plan.\n"),
        ("Notes/Index.md", "[[Home/Plan]] and [[Work/Plan]]\n"),
    ]);

    fixture
        .engine
        .move_file("Work/Plan.md", "Work/Roadmap.md")
        .unwrap();

    assert_eq!(
        fixture.read("Notes/Index.md"),
        "[[Home/Plan]] and [[Roadmap]]\n"
    );
}

/// A series split in two: the second file keeps the first one's name in a
/// folder of its own, as the format says, and no link changes its place.
#[test]
fn a_second_event_of_one_name_leaves_the_links_to_the_first_alone() {
    let event = |id: u8, body: &str| {
        format!(
            "---\nid: event_01j0000000000000000000000{id}\ntype: event\nstart: 2026-12-21\n---\n{body}"
        )
    };
    let fixture = Fixture::new(&[
        ("Events/Planning.md", &event(1, "Bring the budget.\n")),
        ("Events/Lunch.md", &event(2, "After [[Planning]].\n")),
        ("Notes/Index.md", "[[Planning]] and ![[Planning]]\n"),
    ]);
    let second = fixture
        .engine
        .create_object_checked(
            CreateObjectInput {
                object_type: "event".into(),
                title: String::new(),
                body: "Bring the budget.\n".into(),
                relative_path: Some("Events/2027-01-05/Planning.md".into()),
                properties: BTreeMap::from([("start".into(), "2027-01-05".into())]),
            },
            &ObjectTypeRegistry::new(),
        )
        .unwrap()
        .value;
    let (first, second) = ("Events/Planning.md", second.relative_path);
    assert_eq!(second, "Events/2027-01-05/Planning.md");
    for source in ["Notes/Index.md", "Events/Lunch.md"] {
        let leads = fixture.engine.resolve_link(Some(source), "Planning");
        assert_eq!(leads.unwrap().as_deref(), Some(first), "from {source}");
    }
    assert_eq!(fixture.engine.backlinks(first).unwrap().len(), 2);
    assert!(fixture.engine.backlinks(&second).unwrap().is_empty());
    let path = fixture
        .engine
        .link_to_path(Some("Notes/Index.md"), &second)
        .unwrap();
    assert!(path.contains("Events/2027-01-05/Planning"), "{path}");

    // Search finds both, by name and by what they say.
    for text in ["planning", "budget"] {
        let mut found: Vec<String> = fixture
            .engine
            .search(&SearchInput {
                query: text.into(),
                limit: Some(10),
                ..SearchInput::default()
            })
            .unwrap()
            .into_iter()
            .map(|hit| hit.relative_path)
            .filter(|path| path.ends_with("Planning.md"))
            .collect();
        found.sort();
        assert_eq!(found, [second.as_str(), first], "{text}");
    }

    // Renaming the second one leaves the links to the first as written.
    let index = fixture.read("Notes/Index.md");
    fixture
        .engine
        .move_file(&second, "Events/2027-01-05/Review.md")
        .unwrap();
    assert_eq!(fixture.read("Notes/Index.md"), index);
}

#[test]
fn moving_a_folder_moves_the_links_to_every_file_in_it() {
    let fixture = Fixture::new(&[
        ("Home/Plan.md", "Plan.\n"),
        ("Home/Budget.md", "Budget.\n"),
        (
            "Notes/Index.md",
            "[[Home/Plan]], [[Home/Budget]] and [[Plan]]\n",
        ),
    ]);

    fixture.engine.move_folder("Home", "House").unwrap();

    assert_eq!(
        fixture.read("Notes/Index.md"),
        "[[Plan]], [[Budget]] and [[Plan]]\n"
    );
}

#[test]
fn a_file_edited_during_the_rewrite_keeps_the_edit_and_shows_as_a_problem() {
    let fixture = workspace();
    let root = fixture.root.path().to_owned();
    let edited = "Start with [[Garden]], edited elsewhere.\n";
    fixture
        .engine
        .set_link_rewrite_hook(Some(Box::new(move |path| {
            if path == "Notes/Plan.md" {
                std::fs::write(root.join(path), edited).unwrap();
            }
        })));
    let revision = fixture.engine.read_object(GARDEN).unwrap().revision;

    fixture
        .engine
        .move_object(GARDEN, "Projects/Garden/Backyard.md", &revision)
        .unwrap();
    fixture.engine.set_link_rewrite_hook(None);

    assert_eq!(fixture.read("Notes/Plan.md"), edited);
    assert!(fixture.read("Tasks/Weed.md").contains("[[Backyard]]"));
    fixture.engine.reconcile().unwrap();
    let problems: Vec<_> = fixture
        .engine
        .state()
        .diagnostics
        .into_iter()
        .filter(|problem| problem.code == "stale_link")
        .collect();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].relative_path.as_deref(), Some("Notes/Plan.md"));

    // Once the file no longer holds the old link, the problem goes.
    fixture.write("Notes/Plan.md", "Start with [[Backyard]].\n");
    fixture.engine.reconcile().unwrap();
    assert!(
        fixture
            .engine
            .state()
            .diagnostics
            .iter()
            .all(|problem| problem.code != "stale_link")
    );
}

#[test]
fn backlinks_come_from_the_index_and_a_rebuild_finds_the_same() {
    let fixture = workspace();
    let before = fixture
        .engine
        .backlinks("Projects/Garden/Garden.md")
        .unwrap();
    assert_eq!(before, ["Notes/Plan.md", "Tasks/Weed.md"]);

    // A rebuild reads every file into a new, empty index, as after you
    // delete `index.sqlite`.
    fixture.engine.rebuild_index().unwrap();

    assert_eq!(
        fixture
            .engine
            .backlinks("Projects/Garden/Garden.md")
            .unwrap(),
        before
    );
    assert!(
        fixture
            .engine
            .backlinks("Notes/Other.md")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_reference_must_lead_to_an_object_of_its_type() {
    let fixture = workspace();
    let schemas = tasks_schema();
    let create = |properties: serde_json::Value| {
        fixture
            .engine
            .create_object_checked(
                CreateObjectInput {
                    object_type: "task".into(),
                    title: "Mulch".into(),
                    body: String::new(),
                    relative_path: None,
                    properties: serde_json::from_value(properties).unwrap(),
                },
                &schemas,
            )
            .map_err(Box::new)
    };

    let refused = |result: Result<_, Box<local_core::CoreError>>| {
        let error = result.unwrap_err();
        assert_eq!(error.code, "invalid_property");
        error.details.unwrap()["code"].clone()
    };
    assert_eq!(
        refused(create(serde_json::json!({"project": "[[Plan]]"}))),
        "invalid_reference"
    );
    assert_eq!(
        refused(create(serde_json::json!({"project": "[[Nowhere]]"}))),
        "invalid_reference"
    );
    assert_eq!(
        refused(create(serde_json::json!({"project": GARDEN}))),
        "invalid_reference"
    );
    assert_eq!(
        refused(create(
            serde_json::json!({"related": ["[[Plan]]", "[[Nowhere]]"]})
        )),
        "invalid_reference"
    );

    let created = create(serde_json::json!({
        "project": "[[Garden]]",
        "source": "[[Weed]]",
        "related": ["[[Weed]]", "[[Garden]]"],
    }))
    .unwrap()
    .value;
    let text = fixture.read(&created.relative_path);
    assert!(text.contains("project: '[[Garden]]'"), "{text}");
    assert!(text.contains("source: '[[Weed]]'"), "{text}");

    // A plain note is no object, so it can't stand for one.
    assert_eq!(
        refused(create(serde_json::json!({"source": "[[Plan]]"}))),
        "invalid_reference"
    );

    // An update that leaves a link alone doesn't check it again.
    std::fs::remove_file(fixture.root.path().join("Tasks/Weed.md")).unwrap();
    fixture.engine.reconcile().unwrap();
    let current = fixture.engine.read_object(&created.id).unwrap();
    fixture
        .engine
        .update_object_checked(
            &created.id,
            ObjectPatch {
                title: None,
                body: Some("Spread it.\n".into()),
                properties: BTreeMap::new(),
                remove_properties: Vec::new(),
                expected_revision: current.revision,
            },
            &schemas,
        )
        .unwrap();
}

#[test]
fn links_and_titles_noura_writes_for_an_object() {
    let fixture = workspace();
    assert_eq!(fixture.engine.link_to_object(GARDEN).unwrap(), "[[Garden]]");
    fixture.write("Garden.md", "Another.\n");
    fixture.engine.reconcile().unwrap();
    assert_eq!(
        fixture.engine.link_to_object(GARDEN).unwrap(),
        "[[Projects/Garden/Garden]]"
    );
    assert_eq!(
        fixture
            .engine
            .resolve_link(None, "../../etc/passwd")
            .unwrap(),
        None
    );
}

#[test]
fn malformed_and_unreadable_files_are_left_as_they_are() {
    let fixture = Fixture::new(&[
        ("Plan.md", "Plan.\n"),
        ("Broken.md", "---\nid: [\n---\n[[Plan]] and [[unclosed\n"),
        (
            "Plain.md",
            "---\ntitle: 'It''s [[Plan]]'\nalso: '[[Plan]]'\n---\n[[Plan]]\n",
        ),
    ]);
    std::fs::write(fixture.root.path().join("Binary.md"), b"[[Plan]] \xff\xfe").unwrap();
    fixture.engine.reconcile().unwrap();

    fixture.engine.move_file("Plan.md", "Roadmap's.md").unwrap();

    assert_eq!(
        fixture.read("Broken.md"),
        "---\nid: [\n---\n[[Roadmap's]] and [[unclosed\n"
    );
    // A title with a quote can't stand in single-quoted YAML as it is, so
    // the frontmatter's text changes too, and that file without an ID is
    // left alone and shows as a problem.
    assert_eq!(
        fixture.read("Plain.md"),
        "---\ntitle: 'It''s [[Plan]]'\nalso: '[[Plan]]'\n---\n[[Plan]]\n"
    );
    assert!(
        fixture
            .engine
            .state()
            .diagnostics
            .iter()
            .any(|problem| problem.code == "stale_link"
                && problem.relative_path.as_deref() == Some("Plain.md"))
    );
    assert_eq!(
        std::fs::read(fixture.root.path().join("Binary.md")).unwrap(),
        b"[[Plan]] \xff\xfe"
    );
}

#[test]
fn a_copy_that_shares_an_id_is_no_move() {
    let fixture = workspace();
    std::fs::copy(
        fixture.root.path().join("Projects/Garden/Garden.md"),
        fixture.root.path().join("Projects/Garden/Garden copy.md"),
    )
    .unwrap();
    let weed = fixture.read("Tasks/Weed.md");

    fixture.engine.reconcile().unwrap();

    assert_eq!(fixture.read("Tasks/Weed.md"), weed);
}

/// A chat in `Chats/Beds` with a message of yours, and its engine.
fn chat(files: &[(&str, &str)], message: &str) -> (Fixture, String, local_core::ChatMessage) {
    let fixture = Fixture::new(files);
    let chat = fixture
        .engine
        .create_chat(local_core::CreateChatInput {
            title: "Beds".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    let id = chat.value.id;
    let mine = fixture
        .engine
        .append_chat_user_message(local_core::AppendChatUserMessageInput {
            chat_id: id.clone(),
            run_id: "run_1".into(),
            content: message.into(),
            epoch: None,
            expected_chat_revision: chat.revision,
        })
        .unwrap()
        .value;
    (fixture, id, mine)
}

/// The revision of the chat `id`'s file.
fn chat_revision(fixture: &Fixture, id: &str) -> String {
    fixture.engine.read_chat(id).unwrap().chat.revision
}

#[test]
fn a_rename_rewrites_the_links_in_a_chat_while_a_run_writes_in_it() {
    let (fixture, id, mine) = chat(
        &[("Notes/Garden.md", "# Beds\n")],
        "Compare [[Garden#Beds|the beds]] with `[[Garden]]`.",
    );
    let engine = &fixture.engine;
    let answer = engine
        .begin_chat_assistant(local_core::BeginChatAssistantInput {
            chat_id: id.clone(),
            run_id: "run_1".into(),
            provider_id: "local".into(),
            model_id: "llama3".into(),
            epoch: None,
            expected_chat_revision: chat_revision(&fixture, &id),
        })
        .unwrap();
    let call = engine
        .begin_chat_tool_call(local_core::BeginChatToolCallInput {
            chat_id: id.clone(),
            run_id: "run_1".into(),
            tool_call_id: "call_1".into(),
            tool_name: "write".into(),
            content: r#"{"content":"See [[Garden]]"}"#.into(),
            epoch: None,
            expected_chat_revision: chat_revision(&fixture, &id),
        })
        .unwrap();
    // The revision a run read before the rename, and sends after it.
    let before = chat_revision(&fixture, &id);

    engine
        .move_file("Notes/Garden.md", "Notes/Vegetable garden.md")
        .unwrap();

    let read = engine.read_chat(&id).unwrap();
    assert_eq!(
        read.messages[0].content.trim_end(),
        "Compare [[Vegetable garden#Beds|the beds]] with `[[Garden]]`."
    );
    assert_eq!(read.messages[0].id, mine.id);
    assert_eq!(read.messages[0].updated, mine.updated);
    // The run finishes its call and its answer at the revisions it knows.
    let done = engine
        .finish_chat_tool_call(local_core::FinishChatToolCallInput {
            chat_id: id.clone(),
            message_id: call.value.id.clone(),
            content: call.value.content.clone(),
            status: local_core::ChatMessageStatus::Completed,
            error_code: None,
            expected_chat_revision: before,
            expected_message_revision: call.revision,
        })
        .unwrap();
    assert_eq!(done.value.content, r#"{"content":"See [[Garden]]"}"#);
    engine
        .finish_chat_assistant(local_core::FinishChatAssistantInput {
            chat_id: id.clone(),
            message_id: answer.value.id,
            content: "The beds in [[Vegetable garden]] are full.".into(),
            status: local_core::ChatMessageStatus::Completed,
            error_code: None,
            expected_chat_revision: done.chat_revision.unwrap(),
            expected_message_revision: answer.revision,
        })
        .unwrap();

    // A settled answer follows too, and a tool's JSON never does.
    engine
        .move_file("Notes/Vegetable garden.md", "Notes/Yard.md")
        .unwrap();
    let texts: Vec<String> = engine
        .read_chat(&id)
        .unwrap()
        .messages
        .into_iter()
        .map(|message| message.content.trim_end().to_owned())
        .collect();
    assert_eq!(
        texts,
        [
            "Compare [[Yard#Beds|the beds]] with `[[Garden]]`.",
            "The beds in [[Yard]] are full.",
            r#"{"content":"See [[Garden]]"}"#,
        ]
    );
    engine.reconcile().unwrap();
    let problems = engine.state().diagnostics;
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn chats_stay_out_of_backlinks_and_unlinked_mentions() {
    let (fixture, _, _) = chat(
        &[
            ("Notes/Garden.md", "# Beds\n"),
            ("Notes/Plan.md", "Dig [[Garden]] today.\n"),
            ("Notes/Loose.md", "The garden waits.\n"),
        ],
        "Weed [[Garden]], then rake the garden.",
    );
    let engine = &fixture.engine;
    let linking: Vec<String> = engine
        .backlink_details("Notes/Garden.md")
        .unwrap()
        .into_iter()
        .map(|link| link.source)
        .collect();
    assert_eq!(linking, ["Notes/Plan.md"]);
    let naming: Vec<String> = engine
        .unlinked_mentions("Notes/Garden.md")
        .unwrap()
        .mentions
        .into_iter()
        .map(|mention| mention.source)
        .collect();
    assert_eq!(naming, ["Notes/Loose.md"]);
    // The index still holds the chat's link, so a rename finds it.
    assert_eq!(engine.backlinks("Notes/Garden.md").unwrap().len(), 2);
}

#[test]
fn a_link_finds_a_file_of_any_kind_by_its_name() {
    let fixture = Fixture::new(&[
        ("Photos/Summer/bed.jpg", "jpg"),
        ("Papers/soil.pdf", "pdf"),
        ("Notes/Garden.md", "# Beds\n"),
    ]);
    let find = |target: &str| {
        fixture
            .engine
            .resolve_file(Some("Chats/Beds/messages/2026-12-22/one.md"), target)
            .unwrap()
    };
    assert_eq!(find("bed.jpg").as_deref(), Some("Photos/Summer/bed.jpg"));
    assert_eq!(
        find("[[soil.pdf#page=2]]").as_deref(),
        Some("Papers/soil.pdf")
    );
    assert_eq!(find("garden").as_deref(), Some("Notes/Garden.md"));
    for nowhere in ["missing.jpg", "../../../../../../etc/hosts", "/etc/hosts"] {
        assert_eq!(find(nowhere), None, "{nowhere}");
    }
}

const EVENT: &str = "event_01jbcdefghjkmnpqrstvwxyz0e";

/// A workspace whose event `Calendar/Garden.md` shares the project's title
/// and sits nearer the top, so a plain `[[Garden]]` leads to it.
fn shared_title() -> Fixture {
    let fixture = Fixture::new(&[
        ("Projects/Garden/Garden.md", &project(GARDEN)),
        (
            "Calendar/Garden.md",
            &format!("---\nid: {EVENT}\ntype: event\nstart: 2026-11-01\n---\n"),
        ),
        ("Tasks/Weed.md", &task(TASK, "[[Garden]]")),
    ]);
    fixture.engine.remember_reference_types(&tasks_schema());
    fixture
}

fn move_file(fixture: &Fixture, id: &str, to: &str) {
    let revision = fixture.engine.read_object(id).unwrap().revision;
    fixture.engine.move_object(id, to, &revision).unwrap();
}

#[test]
fn a_property_that_expects_a_project_passes_an_event_of_the_same_title() {
    let fixture = shared_title();
    let engine = &fixture.engine;
    assert_eq!(
        engine
            .resolve_link(Some("Tasks/Weed.md"), "[[Garden]]")
            .unwrap()
            .as_deref(),
        Some("Calendar/Garden.md")
    );
    assert_eq!(
        engine
            .resolve_typed_link(Some("Tasks/Weed.md"), "[[Garden]]", "project")
            .unwrap()
            .as_deref(),
        Some("Projects/Garden/Garden.md")
    );
    // The property's link and the body's each count for their own file.
    let resolved: Vec<Option<String>> = engine
        .outgoing_links("Tasks/Weed.md")
        .unwrap()
        .into_iter()
        .map(|link| link.resolved)
        .collect();
    assert_eq!(
        resolved,
        [
            Some("Calendar/Garden.md".to_owned()),
            Some("Projects/Garden/Garden.md".to_owned())
        ]
    );
    for path in ["Calendar/Garden.md", "Projects/Garden/Garden.md"] {
        assert_eq!(engine.backlinks(path).unwrap(), ["Tasks/Weed.md"], "{path}");
        let details = engine.backlink_details(path).unwrap();
        assert_eq!(details.len(), 1, "{path}");
        assert_eq!(details[0].mentions.len(), 1, "{path}");
    }
}

#[test]
fn a_write_takes_a_title_the_project_shares_with_an_event() {
    let fixture = shared_title();
    let revision = fixture.engine.read_object(TASK).unwrap().revision;
    let patch = |project: &str| ObjectPatch {
        title: None,
        body: None,
        properties: BTreeMap::from([("project".to_owned(), project.into())]),
        remove_properties: Vec::new(),
        expected_revision: revision.clone(),
    };
    let error = fixture
        .engine
        .update_object_checked(TASK, patch("[[Calendar/Garden]]"), &tasks_schema())
        .unwrap_err();
    assert_eq!(error.code, "invalid_property");
    fixture
        .engine
        .update_object_checked(TASK, patch("[[garden]]"), &tasks_schema())
        .unwrap();
    // What Noura writes for the project names it alone.
    assert_eq!(
        fixture.engine.link_to_object(GARDEN).unwrap(),
        "[[Projects/Garden/Garden]]"
    );
}

#[test]
fn renaming_either_of_two_files_that_share_a_title_moves_only_its_own_links() {
    // The project's new title reaches the property and leaves the body.
    let fixture = shared_title();
    move_file(&fixture, GARDEN, "Projects/Garden/Orchard.md");
    let weed = fixture.read("Tasks/Weed.md");
    assert!(weed.contains("project: '[[Orchard]]'\n# kept"), "{weed}");
    assert!(weed.contains("See [[Garden]]."), "{weed}");

    // The event's reaches the body and leaves the property.
    let fixture = shared_title();
    move_file(&fixture, EVENT, "Calendar/Party.md");
    let weed = fixture.read("Tasks/Weed.md");
    assert!(weed.contains("project: '[[Garden]]'\n# kept"), "{weed}");
    assert!(weed.contains("See [[Party]]."), "{weed}");

    // A move elsewhere keeps the title, which still finds the project.
    let fixture = shared_title();
    let before = fixture.read("Tasks/Weed.md");
    move_file(&fixture, GARDEN, "Archive/2025/Garden/Garden.md");
    assert_eq!(fixture.read("Tasks/Weed.md"), before);
}

#[test]
fn a_project_renamed_before_the_plugins_start_keeps_its_tasks() {
    let fixture = shared_title();
    let Fixture {
        root,
        _app_data: app_data,
        engine,
    } = fixture;
    drop(engine);
    std::fs::rename(
        root.path().join("Projects/Garden/Garden.md"),
        root.path().join("Projects/Garden/Orchard.md"),
    )
    .unwrap();
    let engine = WorkspaceEngine::open_with_app_data(root.path(), app_data.path()).unwrap();
    engine.reconcile().unwrap();
    let weed = std::fs::read_to_string(root.path().join("Tasks/Weed.md")).unwrap();
    assert!(weed.contains("project: '[[Orchard]]'"), "{weed}");
    assert!(weed.contains("See [[Garden]]."), "{weed}");
}
