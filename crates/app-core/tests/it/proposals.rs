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
