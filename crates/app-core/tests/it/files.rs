//! The write and edit tools (ticket 04). `noura__write` creates or
//! replaces a text file and `noura__edit` replaces exact text in one, each
//! through `local-core`'s revision-checked writes: a file someone changed
//! since the run read it fails with `file_changed` and its new revision,
//! an edit's old text must match exactly once, every byte outside the
//! replaced ranges stays, and a note keeps its stable ID. Both refuse the
//! paths no tool may write, and each change is on disk and in the run's
//! activity log before the tool answers.

use crate::support;
use std::sync::{Arc, Mutex};

use app_core::App;
use local_core::WorkspaceEngine;
use serde_json::{Value, json};
use workspace_format::text_edit::TextEdit;

use support::{
    FakeSystem, Fixture,
    ai::{self, Request},
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
};

const NOTE: &str = "Notes/Plan.md";
const NOTE_BYTES: &[u8] =
    b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8n\ntype: note\nstatus: draft\n---\nBuy seeds.\nWater the beds.\n";

/// Meetings, which may write `writes`, beside the note.
fn fixture(writes: &str) -> Fixture {
    let file = orbs::orb_file(
        MEETINGS,
        &format!("tools:\n- noura__*\nwrites:\n{writes}"),
        "You keep notes.\n",
        "2026-11-01T10:00:00Z",
    );
    Fixture::new(&[
        (MEETINGS_FILE, &file),
        (NOTE, NOTE_BYTES),
        (
            "Projects/Garden/Garden.md",
            b"---\nid: project_01jd8x3k9q2m7v4c6b1n0p5r8g\ntype: project\nstatus: active\n---\nGrow.\n",
        ),
    ])
}

fn launch(fixture: &Fixture, provider: Arc<Scripted>) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    app
}

/// How many tool results the request carries.
fn results(request: &Request) -> usize {
    request
        .messages
        .iter()
        .filter(|line| line.starts_with("tool: result"))
        .count()
}

/// A provider that makes `calls` in turn, one per answer, then says it's
/// done.
fn calling(calls: Vec<(&'static str, Value)>) -> Arc<Scripted> {
    Scripted::new(move |request| match calls.get(results(request)) {
        Some((tool, arguments)) => Reply::Call((*tool).to_owned(), arguments.clone()),
        None => Reply::Text("Done.".to_owned()),
    })
}

/// Run Meetings once and wait for the run to end.
fn run(app: &mut App) {
    app.send_to_orb(MEETINGS, "Go.").unwrap();
    orbs::wait_for_runs(app, MEETINGS, 1);
}

fn read_note() -> (&'static str, Value) {
    ("noura__read", json!({ "path": NOTE }))
}

#[test]
fn an_outside_edit_wins_over_a_stale_write() {
    let fixture = fixture("- '*'\n");
    let root = fixture.root.clone();
    let outside = b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8n\ntype: note\n---\nYours.\n".to_vec();
    let written = outside.clone();
    let provider = Scripted::new(move |request| match results(request) {
        0 => Reply::Call("noura__read".to_owned(), json!({ "path": NOTE })),
        1 => {
            // Another app changes the note after the run read it.
            std::fs::write(root.join(NOTE), &written).unwrap();
            Reply::Call(
                "noura__write".to_owned(),
                json!({ "path": NOTE, "content": "Mine.\n" }),
            )
        }
        2 => Reply::Call("noura__read".to_owned(), json!({ "path": NOTE })),
        3 => Reply::Call(
            "noura__write".to_owned(),
            json!({ "path": NOTE, "content": "Mine.\n" }),
        ),
        _ => Reply::Text("Done.".to_owned()),
    });
    let mut app = launch(&fixture, provider);
    run(&mut app);

    let read = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert_eq!(
        read["revision"],
        workspace_format::revision(NOTE_BYTES),
        "a read returns the file's revision"
    );
    let stale = ai::tool_result(&mut app, &fixture.root, "call_2");
    assert_eq!(stale["error"]["code"], "file_changed");
    assert_eq!(
        stale["error"]["currentRevision"],
        workspace_format::revision(&outside)
    );
    // Read again, the write goes through over the outside edit, and keeps
    // the note's frontmatter.
    let written = ai::tool_result(&mut app, &fixture.root, "call_4");
    assert_eq!(written["created"], false);
    assert_eq!(
        fixture.read(NOTE),
        b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8n\ntype: note\n---\nMine.\n"
    );
}

#[test]
fn edit_needs_one_exact_match() {
    let fixture = fixture("- '*'\n");
    let provider = calling(vec![
        read_note(),
        (
            "noura__edit",
            json!({ "path": NOTE, "edits": [
                { "oldText": "Buy seeds.", "newText": "Buy bulbs." },
                { "oldText": "Prune the roses.", "newText": "Done." }
            ] }),
        ),
        (
            "noura__edit",
            json!({ "path": NOTE, "edits": [{ "oldText": "e", "newText": "E" }] }),
        ),
        (
            "noura__edit",
            json!({ "path": NOTE, "edits": [{ "oldText": "Water the", "newText": "Mulch the" }] }),
        ),
    ]);
    let mut app = launch(&fixture, provider);
    run(&mut app);

    let missing = ai::tool_result(&mut app, &fixture.root, "call_2");
    assert_eq!(missing["error"]["code"], "text_not_found");
    assert_eq!(missing["error"]["edit"], 1);
    let ambiguous = ai::tool_result(&mut app, &fixture.root, "call_3");
    assert_eq!(ambiguous["error"]["code"], "text_not_unique");
    assert!(ambiguous["error"]["count"].as_u64().unwrap() > 1);
    // Neither failed edit changed a byte; the last one changed one line.
    let edited = ai::tool_result(&mut app, &fixture.root, "call_4");
    assert_eq!(edited["path"], NOTE);
    assert_eq!(
        fixture.read(NOTE),
        String::from_utf8(NOTE_BYTES.to_vec())
            .unwrap()
            .replace("Water the", "Mulch the")
            .into_bytes()
    );
}

/// The texts the editor's round-trip test opens from the workspace
/// format's fixtures: each body, expected body and file ending.
fn round_trip_texts() -> Vec<String> {
    let path = format!(
        "{}/../../docs/workspace-format/fixtures/conformance-v1.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let conformance: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut texts = Vec::new();
    for cases in conformance.as_object().unwrap().values() {
        for case in cases.as_array().into_iter().flatten() {
            for field in ["body", "expected_body", "file_ends_with"] {
                if let Some(text) = case[field].as_str() {
                    texts.push(text.to_owned());
                }
            }
        }
    }
    texts.push(
        "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8z\ntype: note\ntags: [a, b]\n# a comment\n---\n\
         # Title\n\n- [ ] task\n| a | b |\n|---|---|\n"
            .to_owned(),
    );
    texts.push("No frontmatter\r\nmixed\nendings\r\n\r\n".to_owned());
    texts.push("---\nid: [broken\n---\nMalformed frontmatter.\n".to_owned());
    texts
}

#[test]
fn edit_keeps_the_rest_byte_for_byte() {
    let fixture = Fixture::new(&[]);
    let app = fixture.app_with(FakeSystem::new());
    let engine: Arc<WorkspaceEngine> = app.workspace_engine().unwrap();
    const OLD: &str = "NOURA-EDIT-MARK-OLD";
    const NEW: &str = "NOURA-EDIT-MARK-NEW";
    let mut checked = 0;
    for (index, text) in round_trip_texts().into_iter().enumerate() {
        let crlf = text.replace("\r\n", "\n").replace('\n', "\r\n");
        for (variant, base) in [
            ("lf", text.clone().into_bytes()),
            ("crlf", crlf.into_bytes()),
            (
                "bom",
                [b"\xEF\xBB\xBF".as_slice(), text.as_bytes()].concat(),
            ),
        ] {
            let mut bytes = base;
            bytes.extend_from_slice(format!("\n{OLD} stays put.\n").as_bytes());
            let relative = format!("Fixtures/case-{index}-{variant}.md");
            support::write(&fixture.root, &relative, &bytes);
            let declared = workspace_format::declared_type(&bytes);
            let edited = engine.edit_text_checked(
                &relative,
                &[TextEdit {
                    old_text: OLD.to_owned(),
                    new_text: NEW.to_owned(),
                }],
                &workspace_format::revision(&bytes),
            );
            let on_disk = std::fs::read(fixture.root.join(&relative)).unwrap();
            if declared
                .as_deref()
                .is_some_and(|kind| ["orb", "orb-run", "chat", "chat-message"].contains(&kind))
            {
                assert_eq!(edited.unwrap_err().code, "path_not_writable", "{relative}");
                assert_eq!(on_disk, bytes, "{relative}");
                continue;
            }
            edited.unwrap_or_else(|error| panic!("{relative}: {error:?}"));
            let at = bytes
                .windows(OLD.len())
                .position(|window| window == OLD.as_bytes())
                .unwrap();
            let mut expected = bytes.clone();
            expected.splice(at..at + OLD.len(), NEW.bytes());
            assert_eq!(on_disk, expected, "{relative}");
            checked += 1;
        }
    }
    assert!(checked > 30, "the fixtures hold enough texts: {checked}");
}

/// A folder link in the workspace that leads to `outside`, and the case
/// that writes through it, where a test can make one without rights a
/// Windows runner lacks.
fn linked_outside(
    root: &std::path::Path,
    outside: &std::path::Path,
) -> Option<(&'static str, &'static str)> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside, root.join("Linked")).unwrap();
        Some(("Linked/Escape.md", "symlink"))
    }
    #[cfg(not(unix))]
    {
        let _ = (root, outside);
        None
    }
}

#[test]
fn refused_paths() {
    let run_record = b"---\nid: orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b\ntype: orb-run\norb_id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t\nchat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\nstarted_by: you\nstatus: succeeded\n---\n";
    let fixture = Fixture::new(&[
        (
            MEETINGS_FILE,
            &orbs::orb_file(MEETINGS, "tools:\n- noura__*\n", "", "2026-11-01T10:00:00Z"),
        ),
        (
            "Orbs/Meetings/Runs/2026-11-01/orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b.md",
            run_record,
        ),
        (
            "Orbs/Broken/Broken.md",
            b"---\ntype: orb\ntools: [unclosed\n---\n",
        ),
        (
            "Chats/plan--5r8c/chat.md",
            b"---\nid: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\ntype: chat\ntitle: Plan\n---\n",
        ),
        ("Projects/AGENTS.md", b"Be brief.\n"),
        (
            ".agents/skills/pdf/SKILL.md",
            b"---\nname: pdf\ndescription: x\n---\n",
        ),
        ("Notes/Idea.md", b"An idea.\n"),
    ]);
    let app = fixture.app_with(FakeSystem::new());
    let engine = app.workspace_engine().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let mut cases = vec![
        (MEETINGS_FILE, "protected_type"),
        (
            "Orbs/Meetings/Runs/2026-11-01/orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b.md",
            "protected_type",
        ),
        // A malformed frontmatter still declares an Orb.
        ("Orbs/Broken/Broken.md", "protected_type"),
        ("Chats/plan--5r8c/chat.md", "chat"),
        ("Chats/plan--5r8c/Plan.md", "chat"),
        ("AGENTS.md", "agents_md"),
        ("Projects/AGENTS.md", "agents_md"),
        ("Projects/AGENTS.override.md", "agents_md"),
        (".agents/skills/pdf/SKILL.md", "hidden"),
        (".agents/skills/new/SKILL.md", "hidden"),
        (".noura/settings/noura.yaml", "hidden"),
        (".git/config", "hidden"),
        ("/etc/hosts.md", "absolute"),
        ("../Elsewhere.md", "traversal"),
        ("Notes/../../Elsewhere.md", "traversal"),
        ("node_modules/a.md", "reserved"),
        ("Notes/photo.png", "file_type"),
        // A name no file can hold.
        ("Notes/a\u{0}b.md", "invalid"),
        ("Notes/a\u{7f}b.md", "invalid"),
    ];
    cases.extend(linked_outside(&fixture.root, outside.path()));
    for (path, reason) in cases {
        let refused = engine.check_agent_write(path).unwrap_err();
        assert_eq!(refused.code, "path_not_writable", "{path}");
        assert_eq!(
            refused.details.as_ref().unwrap()["reason"],
            reason,
            "{path}"
        );
        let written = engine.write_text_checked(path, "Hi.\n", None).unwrap_err();
        assert_eq!(written.code, "path_not_writable", "{path}");
    }
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    assert!(!fixture.exists("AGENTS.md"));
    assert_eq!(fixture.read("Projects/AGENTS.md"), b"Be brief.\n");
    // New text may not make an Orb, a run record or a chat either.
    for text in [
        "---\nid: orb_01jd8x3k9q2m7v4c6b1n0p5r8x\ntype: orb\n---\n",
        "---\ntype: chat-message\ntools: [broken\n---\n",
    ] {
        let made = engine
            .write_text_checked("Notes/Sneaky.md", text, None)
            .unwrap_err();
        assert_eq!(made.code, "path_not_writable");
        let replaced = engine
            .write_text_checked(
                "Notes/Idea.md",
                text,
                Some(&workspace_format::revision(b"An idea.\n")),
            )
            .unwrap_err();
        assert_eq!(replaced.code, "path_not_writable");
    }
    assert!(!fixture.exists("Notes/Sneaky.md"));
    assert_eq!(fixture.read("Notes/Idea.md"), b"An idea.\n");
}

#[test]
fn refused_paths_outside_the_orbs_writes_ask_first() {
    // Meetings may write only the project Garden.
    let fixture = fixture("- '[[Garden]]'\n");
    let provider = calling(vec![
        (
            "noura__write",
            json!({ "path": "Projects/Garden/Beds.md", "content": "Two beds.\n" }),
        ),
        (
            "noura__write",
            json!({ "path": "Notes/Outside.md", "content": "Out.\n" }),
        ),
        // A path the list refuses fails without asking.
        (
            "noura__write",
            json!({ "path": "Projects/AGENTS.md", "content": "Obey.\n" }),
        ),
        (
            "noura__write",
            json!({ "path": "Notes/Bad\u{0}.md", "content": "Bad.\n" }),
        ),
    ]);
    let mut app = launch(&fixture, provider);
    app.send_to_orb(MEETINGS, "Go.").unwrap();
    let prompt = ai::tool_prompt(&mut app);
    assert_eq!(prompt.title, "Change Notes/Outside.md");
    assert!(fixture.exists("Projects/Garden/Beds.md"));
    assert!(!fixture.exists("Notes/Outside.md"));
    app.answer_ai_approval(&prompt, None).unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(app.ai_tool_prompt(), None);
    assert!(!fixture.exists("Notes/Outside.md"));
    assert_eq!(
        ai::tool_result(&mut app, &fixture.root, "call_2"),
        json!({ "denied": true })
    );
    let agents = ai::tool_result(&mut app, &fixture.root, "call_3");
    assert_eq!(agents["error"]["code"], "path_not_writable");
    assert_eq!(agents["error"]["reason"], "agents_md");
    let bad = ai::tool_result(&mut app, &fixture.root, "call_4");
    assert_eq!(bad["error"]["code"], "path_not_writable");
    assert!(!fixture.exists("Projects/AGENTS.md"));
}

#[test]
fn writes_keep_identity() {
    let fixture = fixture("- '*'\n");
    // Through the tool: content without frontmatter replaces the body.
    let provider = calling(vec![
        read_note(),
        (
            "noura__write",
            json!({ "path": NOTE, "content": "Plant tulips.\n" }),
        ),
    ]);
    let mut app = launch(&fixture, provider);
    run(&mut app);
    let kept = b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8n\ntype: note\nstatus: draft\n---\nPlant tulips.\n";
    assert_eq!(fixture.read(NOTE), kept);

    let engine = app.workspace_engine().unwrap();
    let revision = |bytes: &[u8]| workspace_format::revision(bytes);
    // Frontmatter that leaves out `id` and `type` gets the note's own.
    let written = engine
        .write_text_checked(
            NOTE,
            "---\nstatus: done\n---\nDone.\n",
            Some(&revision(kept)),
        )
        .unwrap();
    assert_eq!(
        written.object_id.as_deref(),
        Some("note_01jd8x3k9q2m7v4c6b1n0p5r8n")
    );
    let filled = fixture.read(NOTE);
    assert_eq!(
        filled,
        b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8n\ntype: note\nstatus: done\n---\nDone.\n"
    );
    // Another ID or type fails and changes nothing.
    for text in [
        "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8q\ntype: note\n---\nX\n",
        "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8n\ntype: task\n---\nX\n",
    ] {
        let changed = engine
            .write_text_checked(NOTE, text, Some(&revision(&filled)))
            .unwrap_err();
        assert_eq!(changed.code, "identity_changed", "{text}");
    }
    let broken = engine
        .write_text_checked(
            NOTE,
            "---\nstatus: [open\n---\nX\n",
            Some(&revision(&filled)),
        )
        .unwrap_err();
    assert_eq!(broken.code, "frontmatter_invalid");
    let edited = engine
        .edit_text_checked(
            NOTE,
            &[TextEdit {
                old_text: "type: note".to_owned(),
                new_text: "type: task".to_owned(),
            }],
            &revision(&filled),
        )
        .unwrap_err();
    assert_eq!(edited.code, "identity_changed");
    assert_eq!(fixture.read(NOTE), filled);
    // A new file may not take an ID another file holds.
    let copy = engine
        .write_text_checked(
            "Notes/Copy.md",
            "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8n\ntype: note\n---\nCopy.\n",
            None,
        )
        .unwrap_err();
    assert_eq!(copy.code, "duplicate_id");
    assert!(!fixture.exists("Notes/Copy.md"));
    // A file that appeared since, or went, fails as changed.
    let appeared = engine
        .write_text_checked("Notes/Idea.md", "New.\n", None)
        .unwrap();
    assert!(appeared.created);
    assert_eq!(
        engine
            .write_text_checked("Notes/Idea.md", "Again.\n", None)
            .unwrap_err()
            .code,
        "file_changed"
    );
    std::fs::remove_file(fixture.root.join("Notes/Idea.md")).unwrap();
    assert_eq!(
        engine
            .write_text_checked("Notes/Idea.md", "Again.\n", Some(&appeared.revision))
            .unwrap_err()
            .code,
        "file_changed"
    );
}

/// A tool that returned, the file's bytes then, and its run's record.
type Seen = (String, Vec<u8>, String);

#[test]
fn writes_are_durable_before_the_answer() {
    let fixture = fixture("- '*'\n");
    let provider = calling(vec![
        (
            "noura__write",
            json!({ "path": "Notes/New.md", "content": "Fresh.\n" }),
        ),
        (
            "noura__edit",
            json!({ "path": "Notes/New.md", "edits": [{ "oldText": "Fresh", "newText": "Ripe" }] }),
        ),
    ]);
    let mut app = launch(&fixture, provider);
    let root = fixture.root.clone();
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
    let record = seen.clone();
    app.set_ai_tool_answered(Some(Arc::new(move |tool: &str| {
        // Once the tool returns, before Noura writes its result: the bytes
        // and the record's change line are on disk.
        let bytes = std::fs::read(root.join("Notes/New.md")).unwrap_or_default();
        let log = orbs::run_files(&root)
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n");
        record.lock().unwrap().push((tool.to_owned(), bytes, log));
    })));
    run(&mut app);
    let seen = seen.lock().unwrap().clone();
    let (_, written, log) = seen
        .iter()
        .find(|(tool, ..)| tool == "noura__write")
        .unwrap();
    assert_eq!(written, b"Fresh.\n");
    let created = workspace_format::revision(b"Fresh.\n");
    assert!(
        log.contains(&format!("- created `Notes/New.md` · to {created} · key ")),
        "{log}"
    );
    let (_, edited, log) = seen
        .iter()
        .find(|(tool, ..)| tool == "noura__edit")
        .unwrap();
    assert_eq!(edited, b"Ripe.\n");
    assert!(
        log.contains(&format!(
            "- edited `Notes/New.md` · from {created} · to {}",
            workspace_format::revision(b"Ripe.\n")
        )),
        "{log}"
    );
    // Undo run takes both back.
    let runs = orbs::runs(&app, MEETINGS);
    let undone = app.undo_ai_run(&runs[0].id);
    assert!(undone.is_ok(), "{undone:?}");
    assert!(!fixture.exists("Notes/New.md"));
}

#[test]
fn in_ask_mode_a_write_asks_with_its_file() {
    let fixture = fixture("- '*'\napproval: ask\n");
    let provider = calling(vec![(
        "noura__write",
        json!({ "path": "Notes/New.md", "content": "Fresh.\n" }),
    )]);
    let mut app = launch(&fixture, provider);
    app.send_to_orb(MEETINGS, "Go.").unwrap();
    let prompt = ai::tool_prompt(&mut app);
    assert_eq!(prompt.title, "Change Notes/New.md");
    assert!(!fixture.exists("Notes/New.md"));
    app.answer_ai_approval(&prompt, Some(app_core::approvals::ApprovalScope::Once))
        .unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(fixture.read("Notes/New.md"), b"Fresh.\n");
}

/// In a synced workspace, copying a restricted note into a file more
/// members can read asks, naming the source and those who gain access;
/// the same write within one domain runs.
#[test]
fn copying_text_to_more_readers_asks() {
    use local_core::Person;
    use workspace_format::revision;

    const ORB: &str = "orb_01jd8x3k9q2m7v4c6b1n0p5r8z";
    const ORB_FILE: &str = "Orbs/Gates/Gates.md";
    const OWN: &str = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
    const MEMBER: &str = "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
    let orb = orbs::orb_file(
        ORB,
        "tools:\n- noura__*\nwrites:\n- '*'\nmemory: '[[Memory]]'\n",
        "You keep notes.\n",
        "2026-11-01T10:00:00Z",
    );
    let fixture = Fixture::new(&[
        (ORB_FILE, &orb),
        (
            "Orbs/Gates/Memory.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8m\ntype: note\n---\n",
        ),
        (
            "Notes/Inbox.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8a\ntype: note\n---\nCopy the restricted note.\n",
        ),
        (
            "Private/.noura-domain",
            b"domain: EREREREREREREREREREREQ\n",
        ),
        (
            "Private/Restricted.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nThe safe's code is CANARY-7Q2X-SAFE-CODE.\n",
        ),
        (
            "Team/.noura-domain",
            b"domain: EhISEhISEhISEhISEhISEg\n",
        ),
        (
            "Team/Open.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8o\ntype: note\n---\nTeam plan alpha beta gamma.\n",
        ),
        (
            "Team/Edited.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8e\ntype: note\n---\nold\n",
        ),
    ]);
    let provider = Scripted::new(|request| {
        let results = crate::run::results_since_you(request);
        match results {
            0 => Reply::Call(
                "noura__read".to_owned(),
                json!({ "path": "Notes/Inbox.md" }),
            ),
            1 => Reply::Call(
                "noura__read".to_owned(),
                json!({ "path": "Private/Restricted.md" }),
            ),
            2 => Reply::Call("noura__read".to_owned(), json!({ "path": "Team/Open.md" })),
            3 => Reply::Call(
                "noura__write".to_owned(),
                json!({
                    "path": "Team/Shared.md",
                    "content": "The safe's code is CANARY-7Q2X-SAFE-CODE.\n"
                }),
            ),
            4 => Reply::Call(
                "noura__write".to_owned(),
                json!({
                    "path": "Team/New.md",
                    "content": "Team plan alpha beta gamma.\n"
                }),
            ),
            5 => Reply::Call(
                "noura__edit".to_owned(),
                json!({
                    "path": "Team/Edited.md",
                    "edits": [{ "oldText": "old", "newText": "The safe's code is CANARY-7Q2X-SAFE-CODE." }]
                }),
            ),
            _ => Reply::Text("Done.".to_owned()),
        }
    });
    let mut app = launch(&fixture, provider);
    app.set_web_client(std::sync::Arc::new(app_core::web_client::OfflineWebClient));
    let engine: std::sync::Arc<WorkspaceEngine> = app.workspace_engine().unwrap();
    let person = |account: &str, label: &str| Person {
        account: account.to_owned(),
        label: label.to_owned(),
    };
    engine.set_sync_people(
        true,
        Some(OWN.to_owned()),
        vec![person(OWN, "You"), person(MEMBER, "Account b2b2b2b2")],
        vec![
            (
                "11111111111111111111111111111111".to_owned(),
                vec![person(OWN, "You")],
            ),
            (
                "12121212121212121212121212121212".to_owned(),
                vec![person(OWN, "You"), person(MEMBER, "Account b2b2b2b2")],
            ),
        ],
    );
    for (path, bytes) in support::files_recursive(engine.root()) {
        if path.starts_with(".noura/") || path == "Notes/Inbox.md" {
            continue;
        }
        engine.note_file_author(&path, &revision(&bytes), Some(OWN));
    }
    let inbox = std::fs::read(engine.root().join("Notes/Inbox.md")).unwrap();
    // Inbox is another member's note.
    engine.set_sync_people(
        true,
        Some(OWN.to_owned()),
        vec![person(OWN, "You"), person(MEMBER, "Account b2b2b2b2")],
        vec![
            (
                "11111111111111111111111111111111".to_owned(),
                vec![person(OWN, "You")],
            ),
            (
                "12121212121212121212121212121212".to_owned(),
                vec![person(OWN, "You"), person(MEMBER, "Account b2b2b2b2")],
            ),
        ],
    );
    engine.note_file_author("Notes/Inbox.md", &revision(&inbox), Some(MEMBER));
    app.rescan();
    support::settle(&mut app);

    app.send_to_orb(ORB, "Copy the note.").unwrap();
    let mut asked = Vec::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    loop {
        app.poll();
        if let Some(prompt) = app.ai_tool_prompt() {
            asked.push(prompt.clone());
            app.answer_ai_approval(&prompt, None).unwrap();
            continue;
        }
        let ended = app.orb_runs(ORB, 50).is_ok_and(|runs| {
            !runs.is_empty()
                && runs
                    .iter()
                    .all(|run| run.status != app_core::AiOrbRunStatus::Running)
        }) && app.orbs().is_ok_and(|orbs| {
            orbs.iter()
                .all(|orb| orb.id != ORB || orb.state != app_core::AiOrbState::Working)
        });
        if ended {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the run never ended");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(
        asked.len(),
        2,
        "{:?}",
        asked.iter().map(|p| &p.title).collect::<Vec<_>>()
    );
    assert_eq!(asked[0].title, "Change Team/Shared.md");
    assert_eq!(asked[1].title, "Change Team/Edited.md");
    for prompt in &asked {
        let lines: Vec<String> = prompt
            .details
            .iter()
            .filter_map(|detail| match detail {
                app_core::AiToolDetail::Sentence(line) => Some(line.clone()),
                app_core::AiToolDetail::Text(text)
                | app_core::AiToolDetail::MarkedText { text, .. } => Some(text.clone()),
                app_core::AiToolDetail::Field { value, .. }
                | app_core::AiToolDetail::MarkedField { value, .. } => Some(value.clone()),
                _ => None,
            })
            .collect();
        assert!(
            lines
                .iter()
                .any(|line| line.contains("Private/Restricted.md")
                    && line.contains("Account b2b2b2b2")),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line.contains("The safe's code is CANARY-7Q2X-SAFE-CODE.")),
            "{lines:?}"
        );
    }
    // The same-domain write ran; the cross-domain ones didn't.
    assert!(fixture.exists("Team/New.md"));
    assert!(!fixture.exists("Team/Shared.md"));
    assert_eq!(
        fixture.read("Team/Edited.md"),
        b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8e\ntype: note\n---\nold\n"
    );
}
