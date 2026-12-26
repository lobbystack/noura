//! Bundled `$NOURA_DOCS` / `noura-docs://` reference docs and end-to-end
//! creation of managed `task`, `event`, and `project` files through `read`,
//! `write`, and `bash` (stage write-back with `settle_new`).

use serde_json::json;

use crate::support::{
    FakeSystem, Fixture, ai,
    commands::{Fake, FakeNet, Script},
    orbs::{self, MEETINGS, Reply, Scripted},
};

fn fixture() -> Fixture {
    let mut files = orbs::meetings(&["*"], &[], "2026-11-01T10:00:00Z");
    files[0].1 = orbs::orb_file(
        MEETINGS,
        "tools:\n- '*'\nwrites:\n- '*'\ncode: true\nmemory: '[[Memory]]'\n",
        "You manage workspace files.\n",
        "2026-11-01T10:00:00Z",
    );
    files.push((
        "Calendars/Work.md".to_owned(),
        b"---\nid: calendar_01jd8x3k9q2m7v4c6b1n0p5r8c\ntype: calendar\ncolor: blue\n---\n"
            .to_vec(),
    ));
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    Fixture::new(&refs)
}

#[test]
fn agent_reads_noura_docs_and_creates_indexed_objects() {
    let fixture = fixture();
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    let fake = Fake::new(&system, |started| {
        let docs = started
            .env
            .iter()
            .find(|(key, _)| key == "NOURA_DOCS")
            .map(|(_, value)| value.clone())
            .expect("NOURA_DOCS exported to command");
        assert!(
            std::path::Path::new(&docs)
                .join("workspace-format.md")
                .is_file(),
            "materialized workspace-format.md missing at {docs}"
        );
        let stage = started
            .env
            .iter()
            .find(|(key, _)| key == "NOURA_WORKSPACE")
            .map(|(_, value)| value.clone())
            .expect("NOURA_WORKSPACE exported to command");
        std::fs::create_dir_all(format!("{stage}/Projects/Launch")).unwrap();
        std::fs::write(
            format!("{stage}/Projects/Launch/Launch.md"),
            "---\ntype: project\nstatus: active\n---\nShip v1.\n",
        )
        .unwrap();
        std::fs::create_dir_all(format!("{stage}/Events")).unwrap();
        std::fs::write(
            format!("{stage}/Events/Demo.md"),
            "---\ntype: event\ncalendar: calendar_01jd8x3k9q2m7v4c6b1n0p5r8c\nstart: 2026-12-22T14:00:00-05:00\n---\nWalk through the build.\n",
        )
        .unwrap();
        Script::prints(docs, 0)
    });
    app.set_command_host(fake.host(orb_runtime::SandboxStatus::Sandboxed, &FakeNet::new("")));

    let provider = Scripted::new(|request| {
        let results = request
            .messages
            .iter()
            .filter(|line| line.starts_with("tool: result"))
            .count();
        match results {
            0 => Reply::Call(
                "read".to_owned(),
                json!({ "path": "noura-docs://workspace-format.md" }),
            ),
            1 => Reply::Call("read".to_owned(), json!({ "path": "$NOURA_DOCS/orbs.md" })),
            2 => Reply::Call(
                "read".to_owned(),
                json!({ "path": "noura-docs://../secret" }),
            ),
            3 => Reply::Call(
                "write".to_owned(),
                json!({
                    "path": "Tasks/Order compost.md",
                    "content": "---\ntype: task\nstatus: todo\npriority: high\ndue: 2026-12-24\n---\nBefore Saturday.\n"
                }),
            ),
            4 => Reply::Call(
                "bash".to_owned(),
                json!({ "command": "printf '%s' \"$NOURA_DOCS\"" }),
            ),
            5 => Reply::Call(
                "read".to_owned(),
                json!({ "link": "noura-docs://workspace-format.md" }),
            ),
            _ => Reply::Text("Created.".to_owned()),
        }
    });
    app.set_ai_client(provider);
    // Room for the docs the run reads: in a small window the Orb would stop
    // to save its memory halfway.
    let mut provider = ai::provider("Local", "ollama", "llama3", None);
    provider.context_window = Some(64_000);
    app.save_ai_provider(provider).unwrap();

    app.send_to_orb(MEETINGS, "Read docs and create a task, project, and event.")
        .unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(
        runs[0].status,
        app_core::AiOrbRunStatus::Succeeded,
        "{runs:?}"
    );

    let doc1 = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert!(
        doc1["body"].as_str().unwrap_or("").contains("type: task"),
        "{doc1}"
    );
    assert_eq!(doc1["readonly"], json!(true), "{doc1}");

    let doc2 = ai::tool_result(&mut app, &fixture.root, "call_2");
    assert!(
        doc2["body"].as_str().unwrap_or("").contains("HEARTBEAT_OK"),
        "{doc2}"
    );

    let traversal = ai::tool_result(&mut app, &fixture.root, "call_3");
    assert_eq!(
        traversal["error"]["code"],
        json!("tool-not-found"),
        "{traversal}"
    );

    let doc_link = ai::tool_result(&mut app, &fixture.root, "call_6");
    assert!(
        doc_link["body"]
            .as_str()
            .unwrap_or("")
            .contains("type: task"),
        "{doc_link}"
    );
    assert_eq!(doc_link["readonly"], json!(true), "{doc_link}");

    let engine = app.workspace_engine().unwrap();
    for (object_type, expected_prefix, expected_path) in [
        ("task", "task_", "Tasks/Order compost.md"),
        ("project", "project_", "Projects/Launch/Launch.md"),
        ("event", "event_", "Events/Demo.md"),
    ] {
        let objects = engine.list_objects(object_type).unwrap();
        let found = objects
            .iter()
            .find(|obj| obj.relative_path == expected_path)
            .unwrap_or_else(|| {
                panic!("missing indexed {object_type} at {expected_path}: {objects:?}")
            });
        assert!(
            found.id.starts_with(expected_prefix),
            "expected {expected_prefix} ULID, got {}",
            found.id
        );
        assert!(
            workspace_format::valid_object_id(&found.id, object_type),
            "invalid ULID {}",
            found.id
        );
    }
}

/// The file the plugin guide shows for adding to a plugin, written as it
/// says, becomes an object of the plugin's type in that type's folder.
#[test]
fn the_guide_s_way_to_add_to_a_plugin_makes_an_object_of_its_type() {
    let guide = include_str!("../../docs/plugins/README.md");
    let section = guide
        .split("\n## ")
        .find(|section| section.starts_with("Add to what a plugin shows\n"))
        .expect("the guide says how to add to a plugin");
    let file = section
        .split("```markdown\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the section shows a file");
    let path = section
        .split('`')
        .find(|text| text.ends_with(".md"))
        .expect("the section names a file");
    let fixture = fixture();
    let app = fixture.app_with(FakeSystem::new());
    let engine = app.workspace_engine().unwrap();
    engine.write_text_checked(path, file, None).unwrap();
    let objects = engine.list_objects("reading").unwrap();
    assert_eq!(objects.len(), 1, "{objects:?}");
    assert!(objects[0].id.starts_with("reading_"));
    assert_eq!(objects[0].relative_path, path);
    assert_eq!(objects[0].properties["author"], "Frank Herbert");
}
