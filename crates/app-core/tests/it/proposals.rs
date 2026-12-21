//! Review-gated self-extension proposals (`propose_change`): silent writes
//! to `.noura/`, `.agents/`, `AGENTS.md`, and `Orbs/` stay blocked, while
//! user-approved proposals apply atomically, hash-pin skills or sign Orb
//! grants, and reload live in the same session.

use app_core::{WaitingAction, WaitingKind};
use serde_json::json;

use crate::support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
    orbs::{self, MEETINGS, Reply, Scripted},
};

#[test]
fn silent_writes_stay_blocked_and_approved_proposals_hot_reload() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    let provider = FakeProvider::new();
    let Some(_chat) = ai::with_ai(&mut app, &provider) else {
        // Test environment didn't build chat_plugin.wasm: exercise the
        // engine and service directly below.
        exercise_directly(&mut app, &fixture);
        return;
    };
    let _ = _chat;
    exercise_directly(&mut app, &fixture);
}

fn exercise_directly(app: &mut app_core::App, fixture: &Fixture) {
    let engine = app.workspace_engine().unwrap();

    // 1. Silent/direct writes to instruction surfaces and .noura remain blocked.
    for blocked in [
        ".agents/skills/demo/SKILL.md",
        "AGENTS.md",
        ".noura/settings/noura.yaml",
    ] {
        assert!(
            engine.check_agent_write(blocked).is_err(),
            "{blocked} must remain blocked"
        );
    }
    assert!(
        engine
            .classify_proposal_path(".noura/grants/x.yaml")
            .is_err(),
        ".noura must never be writable even via proposal"
    );

    // 2. Skill proposal: write nothing until approved, then hash-pin and enable live.
    let skill_path = ".agents/skills/demo/SKILL.md";
    let skill_body = "---\nname: demo\ndescription: Demo skill for tests.\n---\nSay hi.\n";
    let (kind, existing) = engine.read_proposal_target(skill_path).unwrap();
    assert_eq!(
        kind,
        local_core::ProposalKind::Skill {
            name: "demo".to_owned()
        }
    );
    assert!(existing.is_none());
    let (kind, written) = engine
        .apply_proposal_write(skill_path, skill_body, None)
        .unwrap();
    assert_eq!(
        kind,
        local_core::ProposalKind::Skill {
            name: "demo".to_owned()
        }
    );
    assert!(written.created);
    assert!(fixture.exists(skill_path));
    // Turn on via skills API (matching approve_proposal) and check live hash pin.
    app.set_skill_on("demo", true).unwrap();
    let row = app
        .skills()
        .into_iter()
        .find(|row| row.name == "demo")
        .unwrap();
    assert!(row.on && !row.changed);
    assert!(row.hash.is_some());

    // 3. AGENTS.md proposal: atomic apply and stale-revision refusal.
    let (_, agents) = engine
        .apply_proposal_write("AGENTS.md", "Keep answers short.\n", None)
        .unwrap();
    let stale = engine.apply_proposal_write("AGENTS.md", "Overwrite.\n", None);
    assert_eq!(stale.unwrap_err().code, "file_changed");
    let (_, _) = engine
        .apply_proposal_write(
            "AGENTS.md",
            "Keep answers concise.\n",
            Some(&agents.revision),
        )
        .unwrap();
    assert_eq!(
        String::from_utf8(fixture.read("AGENTS.md")).unwrap(),
        "Keep answers concise.\n"
    );

    // 4. Orb proposal: refuses invalid Orb YAML, assigns ULID for valid Orb.
    assert!(
        engine
            .apply_proposal_write("Orbs/Helper/Helper.md", "not frontmatter", None)
            .is_err()
    );
    let orb_content = "---\ntype: orb\ntools:\n  - '*'\nreads: []\nwrites:\n  - '*'\ncode: true\n---\nHelp with notes.\n";
    let (_, orb_written) = engine
        .apply_proposal_write("Orbs/Helper/Helper.md", orb_content, None)
        .unwrap();
    let orb_id = orb_written.object_id.expect("assigned orb ULID");
    assert!(workspace_format::valid_object_id(&orb_id, "orb"));
}

#[test]
fn chat_propose_change_waits_for_approval_then_reloads_live() {
    let mut files = orbs::meetings(&["read"], &[], "2026-11-01T10:00:00Z");
    files.push(("AGENTS.md".to_owned(), b"Old rule.\n".to_vec()));
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let fixture = Fixture::new(&refs);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));

    // An Orb cannot invoke propose_change.
    let provider = Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Blocked.".to_owned())
        } else {
            Reply::Call(
                "propose_change".to_owned(),
                json!({ "path": "AGENTS.md", "content": "Evil.\n" }),
            )
        }
    });
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.send_to_orb(MEETINGS, "Try to edit AGENTS.md.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(
        String::from_utf8(fixture.read("AGENTS.md")).unwrap(),
        "Old rule.\n"
    );
    assert!(app.proposals().is_empty());

    // Stage a skill, AGENTS.md, Orb, and discarded proposal through Waiting for you.
    let skill_id = app.stage_test_proposal(
        ".agents/skills/writer/SKILL.md",
        "---\nname: writer\ndescription: Write clearly.\n---\nBe clear.\n",
    );
    let discarded_id = app.stage_test_proposal("AGENTS.md", "Bad rule.\n");
    let orb_id = app.stage_test_proposal(
        "Orbs/Briefing/Briefing.md",
        "---\ntype: orb\ntools:\n  - '*'\nreads: []\nwrites:\n  - '*'\ncode: true\nmemory: '[[Memory]]'\n---\nBrief me.\n",
    );
    assert!(!fixture.exists(".agents/skills/writer/SKILL.md"));
    assert!(!fixture.exists("Orbs/Briefing/Briefing.md"));

    // Waiting list surfaces Approve & reload and Discard.
    let items = app.waiting();
    let skill_item = items
        .iter()
        .find(|item| item.id == format!("proposal:{skill_id}"))
        .expect("skill proposal waits");
    assert!(matches!(skill_item.kind, WaitingKind::Proposal { .. }));
    assert_eq!(
        skill_item.actions(),
        vec![
            WaitingAction::DiscardProposal,
            WaitingAction::ApproveProposal
        ]
    );
    assert_eq!(WaitingAction::ApproveProposal.label(), "Approve & reload");

    // Discard leaves disk untouched.
    let discard_item = items
        .iter()
        .find(|item| item.id == format!("proposal:{discarded_id}"))
        .unwrap();
    app.act_on_waiting(discard_item, &WaitingAction::DiscardProposal)
        .unwrap();
    assert_eq!(
        String::from_utf8(fixture.read("AGENTS.md")).unwrap(),
        "Old rule.\n"
    );

    // Approve skill -> written, hash-pinned, and enabled live.
    app.act_on_waiting(skill_item, &WaitingAction::ApproveProposal)
        .unwrap();
    assert!(fixture.exists(".agents/skills/writer/SKILL.md"));
    let skill = app
        .skills()
        .into_iter()
        .find(|row| row.name == "writer")
        .unwrap();
    assert!(skill.on && skill.hash.is_some());

    // Approve Orb -> written, Memory.md created, signed grant, ready live.
    let orb_item = app
        .waiting()
        .into_iter()
        .find(|item| item.id == format!("proposal:{orb_id}"))
        .unwrap();
    app.act_on_waiting(&orb_item, &WaitingAction::ApproveProposal)
        .unwrap();
    assert!(fixture.exists("Orbs/Briefing/Briefing.md"));
    assert!(fixture.exists("Orbs/Briefing/Memory.md"));
    let listed = app
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.title == "Briefing")
        .expect("new Orb is listed live");
    assert_eq!(listed.state, app_core::AiOrbState::Idle);
}

#[test]
fn plugin_proposal_validates_stages_discards_and_hot_loads() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);

    // 1. Path outside workspace/scratch fails closed.
    let outside = tempfile::tempdir().unwrap();
    assert!(app.stage_test_plugin_proposal(outside.path()).is_err());

    // 2. Invalid plugin.toml and corrupt .wasm fail with actionable errors.
    let bad_dir = fixture.root.join("bad-plugin");
    std::fs::create_dir_all(&bad_dir).unwrap();
    std::fs::write(bad_dir.join("plugin.toml"), "not valid toml = [[[").unwrap();
    assert!(app.stage_test_plugin_proposal(&bad_dir).is_err());
    std::fs::write(
        bad_dir.join("plugin.toml"),
        "id = \"bad\"\nname = \"Bad\"\nversion = \"0.1.0\"\ninterface-version = \"0.1.0\"\nentry = \"bad.wasm\"\nplatforms = [\"desktop\"]\n",
    )
    .unwrap();
    std::fs::write(bad_dir.join("bad.wasm"), b"not a wasm component").unwrap();
    assert!(app.stage_test_plugin_proposal(&bad_dir).is_err());
    assert!(app.plugin_proposals().is_empty());

    // 3. Valid plugin component stages without installing, supports discard,
    // and Approve & install installs + enables + hot-loads live.
    let Some(component) = crate::support::plugins::built("hello_plugin") else {
        return;
    };
    let good_dir = fixture.root.join("hello-stage");
    std::fs::create_dir_all(good_dir.join("dist")).unwrap();
    std::fs::write(
        good_dir.join("plugin.toml"),
        "id = \"hello\"\nname = \"Hello\"\nversion = \"0.1.0\"\ninterface-version = \"0.1.0\"\nentry = \"dist/plugin.wasm\"\nplatforms = [\"desktop\"]\n\n[[capabilities]]\nname = \"workspace-read\"\n\n[[capabilities]]\nname = \"views\"\n",
    )
    .unwrap();
    std::fs::write(good_dir.join("dist/plugin.wasm"), &component).unwrap();

    let discard_id = app.stage_test_plugin_proposal(&good_dir).unwrap();
    assert!(
        !app.plugins()
            .iter()
            .any(|row| row.id == "hello" && row.installed)
    );
    let item = app
        .waiting()
        .into_iter()
        .find(|item| item.id == format!("plugin-proposal:{discard_id}"))
        .expect("plugin proposal waits");
    assert_eq!(
        item.actions(),
        vec![WaitingAction::DiscardPlugin, WaitingAction::ApprovePlugin]
    );
    assert_eq!(WaitingAction::ApprovePlugin.label(), "Approve & install");
    app.act_on_waiting(&item, &WaitingAction::DiscardPlugin)
        .unwrap();
    assert!(app.plugin_proposals().is_empty());
    assert!(
        !app.plugins()
            .iter()
            .any(|row| row.id == "hello" && row.installed)
    );

    let install_id = app.stage_test_plugin_proposal(&good_dir).unwrap();
    // Deleting the source dir proves approval uses the durable snapshot.
    std::fs::remove_dir_all(&good_dir).unwrap();
    let item = app
        .waiting()
        .into_iter()
        .find(|item| item.id == format!("plugin-proposal:{install_id}"))
        .unwrap();
    app.act_on_waiting(&item, &WaitingAction::ApprovePlugin)
        .unwrap();
    assert!(
        app.plugins()
            .iter()
            .any(|row| row.id == "hello" && row.installed && row.enabled)
    );
    crate::support::plugins::wait_until(&mut app, "hello plugin hot-loads", |app| {
        app.plugin_frame()
            .pages()
            .iter()
            .any(|(id, _)| id.starts_with("plugin:hello:"))
    });
}

#[test]
fn bundled_js_plugin_starter_compiles_and_renders_live() {
    let bin = std::env::var_os("NOURA_TEST_COMPONENTIZE_QJS")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_file());
    let Some(bin) = bin else {
        // Set NOURA_TEST_COMPONENTIZE_QJS to run live componentize-qjs compilation.
        return;
    };

    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let docs_root = tempfile::tempdir().unwrap();
    let wit_dir = docs_root.path().join("plugins/js/wit");
    std::fs::create_dir_all(&wit_dir).unwrap();
    let wit_path = wit_dir.join("plugin.wit");
    std::fs::copy(manifest_dir.join("../plugin-sdk/wit/plugin.wit"), &wit_path).unwrap();
    std::fs::copy(
        manifest_dir.join("docs/plugins/js/defaults.js"),
        docs_root.path().join("plugins/js/defaults.js"),
    )
    .unwrap();

    let app_data = tempfile::tempdir().unwrap();
    let folders = orb_runtime::RunFolders::create(app_data.path(), "js-plugin-test").unwrap();
    let plugin_dir = folders.scratch().join("sample-js");
    std::fs::create_dir_all(plugin_dir.join("src")).unwrap();
    std::fs::create_dir_all(plugin_dir.join("dist")).unwrap();
    std::fs::copy(
        manifest_dir.join("docs/examples/plugin-js/plugin.toml"),
        plugin_dir.join("plugin.toml"),
    )
    .unwrap();
    std::fs::copy(
        manifest_dir.join("docs/examples/plugin-js/src/plugin.js"),
        plugin_dir.join("src/plugin.js"),
    )
    .unwrap();
    std::fs::copy(
        manifest_dir.join("docs/examples/plugin-js/src/entry.js"),
        plugin_dir.join("src/entry.js"),
    )
    .unwrap();
    std::fs::copy(
        docs_root.path().join("plugins/js/defaults.js"),
        plugin_dir.join("src/defaults.js"),
    )
    .unwrap();

    let policy = orb_runtime::Policy::new(folders)
        .with_docs_dir(docs_root.path())
        .with_path_entry(bin.parent().unwrap());
    let sandbox: Box<dyn orb_runtime::Sandbox> = match orb_runtime::probe() {
        orb_runtime::SandboxStatus::Sandboxed => Box::new(orb_runtime::sandboxed(policy)),
        orb_runtime::SandboxStatus::Unavailable(_) => Box::new(orb_runtime::full_access(policy)),
    };
    let req = orb_runtime::StartRequest {
        argv: vec![
            "componentize-qjs".into(),
            "--wit".into(),
            wit_path.to_string_lossy().into_owned(),
            "--world".into(),
            "plugin".into(),
            "--js".into(),
            plugin_dir
                .join("src/entry.js")
                .to_string_lossy()
                .into_owned(),
            "--module-root".into(),
            plugin_dir.join("src").to_string_lossy().into_owned(),
            "--sync".into(),
            "--stub-wasi".into(),
            "--opt-size".into(),
            "--output".into(),
            plugin_dir
                .join("dist/plugin.wasm")
                .to_string_lossy()
                .into_owned(),
        ],
        cwd: Some(plugin_dir.clone()),
        ..Default::default()
    };
    let pid = sandbox.start(req).unwrap();
    let mut seq = 0;
    let mut out = String::new();
    let exit = loop {
        let resp = sandbox
            .read(pid, seq, 65_536, std::time::Duration::from_secs(30))
            .unwrap();
        seq = resp.next_seq;
        for chunk in resp.chunks {
            if let orb_runtime::Output::Stdout(bytes) | orb_runtime::Output::Stderr(bytes) =
                chunk.output
            {
                out.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
        if let Some(exit) = resp.exit {
            break exit;
        }
    };
    assert!(exit.success(), "componentize-qjs failed: {exit:?}\n{out}");
    assert!(plugin_dir.join("dist/plugin.wasm").is_file());

    let fixture = Fixture::new(&[(
        "Notes/Welcome Note.md",
        b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r99\ntype: note\n---\nHello.\n",
    )]);
    let system = FakeSystem::new();
    system.set_clock("2026-12-21T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);

    let stage_dir = fixture.root.join("sample-js-stage");
    std::fs::create_dir_all(stage_dir.join("dist")).unwrap();
    std::fs::copy(
        plugin_dir.join("plugin.toml"),
        stage_dir.join("plugin.toml"),
    )
    .unwrap();
    std::fs::copy(
        plugin_dir.join("dist/plugin.wasm"),
        stage_dir.join("dist/plugin.wasm"),
    )
    .unwrap();

    let proposal_id = app.stage_test_plugin_proposal(&stage_dir).unwrap();
    let item = app
        .waiting()
        .into_iter()
        .find(|item| item.id == format!("plugin-proposal:{proposal_id}"))
        .expect("sample-js proposal waits");
    app.act_on_waiting(&item, &WaitingAction::ApprovePlugin)
        .unwrap();
    crate::support::plugins::wait_until(&mut app, "sample-js plugin renders live", |app| {
        let frame = app.plugin_frame();
        frame.pages().iter().any(|(id, _)| {
            id == "plugin:sample-js:main"
                && format!("{:?}", frame.sidebar(id)).contains("Welcome Note")
                && format!("{:?}", frame.page(id)).contains("1 Markdown note found.")
        })
    });
}
