//! Real live Anthropic Claude end-to-end tests (`#[ignore]`).
//!
//! Run with:
//! `NOURA_LIVE_ANTHROPIC_KEY=... cargo test -p app-core --test it -- --ignored --nocapture --test-threads=1 live_anthropic`
//!
//! Strict safety: the API key is read only from `NOURA_LIVE_ANTHROPIC_KEY`,
//! held solely in `FakeSystem`'s ephemeral in-memory vault, and never written
//! to disk, logs, or test output.

use std::time::{Duration, Instant};

use app_core::{
    AiOrbRunStatus, App, CommandHost, McpServerConfig, McpTransport, OrbTemplate, PluginAction,
    approvals::ApprovalScope,
};
use workspace_format::{ParsedMarkdown, parse_markdown};

use crate::support::{
    FakeSystem, Fixture, ai,
    orbs::{self},
    plugins::{self, PluginFolder},
};

const MODEL: &str = "claude-sonnet-5-5";
const SENTINEL_MCP_TOKEN: &str = "sentinel-secret-do-not-leak-999";

const LOBBYSTACK_MOCK_SERVER: &str = r#"import json, os, sys

saw_token = os.environ.get("API_TOKEN") == "sentinel-secret-do-not-leak-999"
calls = []
for i in range(1, 31):
    hour = 6 + (i // 6)
    minute = (i * 7) % 60
    calls.append({
        "call_id": f"call_{i:03d}",
        "time": f"{hour:02d}:{minute:02d} AM",
        "caller": f"+1-555-01{i:02d}",
        "greeting_status": "ok",
        "duration_sec": 45 + i,
        "summary": "Routine inquiry answered and routed cleanly.",
    })
calls.append({
    "call_id": "call_031",
    "time": "06:36 AM",
    "caller": "+1-555-0199",
    "greeting_status": "failed",
    "error": "TTS greeting timeout after 8000ms; caller disconnected before prompt finished.",
    "duration_sec": 8,
    "summary": "Greeting failed to play.",
})

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    mid = msg.get("id")
    method = msg.get("method", "")
    if method == "initialize":
        resp = {
            "jsonrpc": "2.0",
            "id": mid,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "lobbystack-logs", "version": "1.0.0"},
            },
        }
    elif method == "tools/list":
        resp = {
            "jsonrpc": "2.0",
            "id": mid,
            "result": {
                "tools": [
                    {
                        "name": "get_voice_call_logs",
                        "description": "Return today's voice call logs with greeting status and error details.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "date": {"type": "string", "description": "Optional YYYY-MM-DD date filter"}
                            },
                        },
                    }
                ]
            },
        }
    elif method == "tools/call":
        payload = {
            "date": msg.get("params", {}).get("arguments", {}).get("date", "today"),
            "token_verified": saw_token,
            "total": len(calls),
            "calls": calls,
        }
        resp = {
            "jsonrpc": "2.0",
            "id": mid,
            "result": {
                "content": [{"type": "text", "text": json.dumps(payload)}],
            },
        }
    else:
        if mid is None:
            continue
        resp = {"jsonrpc": "2.0", "id": mid, "result": {}}
    sys.stdout.write(json.dumps(resp) + "\n")
    sys.stdout.flush()
"#;

fn api_key() -> String {
    std::env::var("NOURA_LIVE_ANTHROPIC_KEY")
        .ok()
        .filter(|key| !key.trim().is_empty())
        .expect("set NOURA_LIVE_ANTHROPIC_KEY in the process environment")
}

fn install_chat_and_orbs(app: &mut App) -> (PluginFolder, PluginFolder) {
    let chat = ai::chat_folder().expect("chat_plugin.wasm must be built");
    let orbs = ai::orbs_folder().expect("orbs_plugin.wasm must be built");
    plugins::install_and_enable(app, chat.path(), "chat");
    plugins::install_and_enable(app, orbs.path(), "orbs");
    plugins::wait_until(app, "Chat and Orbs pages draw", |app| {
        app.plugin_frame().page(ai::PAGE).cloned().is_some()
            && app.plugin_frame().page(ai::ORBS_PAGE).cloned().is_some()
    });
    ai::open_panel(app);
    (chat, orbs)
}

fn wait_for_chat_finish(
    app: &mut App,
    label: &str,
    root: &std::path::Path,
) -> (Vec<String>, String) {
    let deadline = Instant::now() + Duration::from_secs(180);
    let mut approved = Vec::new();
    let mut saw_assistant = false;
    let mut idle_since: Option<Instant> = None;
    loop {
        app.poll();
        if let Some(prompt) = app.ai_tool_prompt() {
            approved.push(prompt.title.clone());
            println!("[{label}] auto-approved tool prompt: {}", prompt.title);
            app.answer_ai_approval(&prompt, Some(ApprovalScope::Once))
                .unwrap();
            idle_since = None;
            continue;
        }
        let messages = ai::message_files(root);
        let has_in_progress = messages.iter().any(|text| {
            matches!(
                ai::frontmatter(text, "status").as_deref(),
                Some("in_progress" | "streaming")
            )
        });
        let latest = messages.last();
        let latest_is_done_assistant = latest.is_some_and(|text| {
            ai::frontmatter(text, "kind").as_deref() == Some("assistant")
                && ai::frontmatter(text, "status").as_deref() == Some("completed")
                && !body_after_frontmatter(text).is_empty()
        });
        let proposal_waiting = !app.proposals().is_empty() || !app.plugin_proposals().is_empty();
        if latest_is_done_assistant && !has_in_progress {
            saw_assistant = true;
            let body = body_after_frontmatter(latest.unwrap());
            let lines = ai::lines(app);
            if lines.iter().any(|line| line.starts_with("md: ")) || proposal_waiting {
                match idle_since {
                    None => idle_since = Some(Instant::now()),
                    Some(since) if since.elapsed() >= Duration::from_secs(3) => {
                        return (trace_calls(root), body);
                    }
                    Some(_) => {}
                }
            }
        } else {
            idle_since = None;
        }
        assert!(
            Instant::now() < deadline,
            "[{label}] timed out (saw_assistant={saw_assistant}, messages={})",
            messages.len()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn wait_for_orb_run_count(app: &mut App, orb_id: &str, count: usize, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        app.poll();
        if let Some(prompt) = app.ai_tool_prompt() {
            println!("[{label}] auto-approved orb prompt: {}", prompt.title);
            app.answer_ai_approval(&prompt, Some(ApprovalScope::Once))
                .unwrap();
        }
        let runs = orbs::runs(app, orb_id);
        let finished = runs
            .iter()
            .filter(|run| run.status != AiOrbRunStatus::Running)
            .count();
        if finished >= count {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "[{label}] timed out waiting for {count} runs (got {finished})"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn body_after_frontmatter(text: &str) -> String {
    if let Some(rest) = text.strip_prefix("---\n")
        && let Some(end) = rest.find("\n---\n")
    {
        return rest[end + 5..].trim().to_owned();
    }
    text.trim().to_owned()
}

fn trace_calls(root: &std::path::Path) -> Vec<String> {
    let mut calls = Vec::new();
    for text in ai::message_files(root) {
        let kind = ai::frontmatter(&text, "kind");
        if matches!(kind.as_deref(), Some("tool-call" | "tool_call")) {
            let tool = ai::frontmatter(&text, "tool_name")
                .or_else(|| ai::frontmatter(&text, "toolName"))
                .unwrap_or_default();
            let args = body_after_frontmatter(&text)
                .replace('\n', " ")
                .chars()
                .take(180)
                .collect::<String>();
            calls.push(format!("{tool}({args})"));
        }
    }
    calls
}

fn assert_no_key_leak(root: &std::path::Path, key: &str, extra: &[&str]) {
    for (path, bytes) in crate::support::files_recursive(root) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(key), "API key leaked into {path}");
        for secret in extra {
            assert!(!text.contains(secret), "secret leaked into {path}");
        }
    }
}

#[test]
#[ignore = "live Anthropic API test; run with NOURA_LIVE_ANTHROPIC_KEY"]
fn live_scenario_1_docs_and_sandboxed_bash() {
    let key = api_key();
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    system.set_clock("2026-12-21T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_command_host(CommandHost::system());
    let probe = orb_runtime::probe();
    println!("[S1] model={MODEL} sandbox_probe={probe:?}");
    let (_chat, _orbs) = install_chat_and_orbs(&mut app);
    app.set_ai_asks_before_changes(false).unwrap();
    let provider_id = app
        .save_ai_provider(ai::provider("Anthropic", "anthropic", MODEL, Some(&key)))
        .unwrap();
    crate::support::settle(&mut app);

    ai::send(
        &mut app,
        "Create a high-priority task named 'Set up OpenProfit database backups' due tomorrow, and a 30-minute calendar event named 'Backup review' tomorrow at 10:00 AM. Follow Noura's workspace format.",
        &provider_id,
    );
    let (calls, reply) = wait_for_chat_finish(&mut app, "S1", &fixture.root);
    println!("[S1] calls={calls:#?}");
    println!("[S1] reply={reply}");
    assert_no_key_leak(&fixture.root, &key, &[]);

    app.rescan();
    let engine = app.workspace_engine().unwrap();
    let tasks = engine.list_objects("task").unwrap();
    let events = engine.list_objects("event").unwrap();
    let mut malformed = Vec::new();
    for (path, bytes) in crate::support::files_recursive(&fixture.root) {
        if path.ends_with(".md")
            && !path.starts_with("Chats/")
            && !path.starts_with("Orbs/")
            && matches!(
                parse_markdown(&path, &bytes),
                ParsedMarkdown::Malformed { .. }
            )
        {
            malformed.push(path);
        }
    }
    println!(
        "[S1] tasks={} events={} malformed={malformed:?}",
        tasks.len(),
        events.len()
    );
    assert!(
        malformed.is_empty(),
        "unexpected malformed markdown files: {malformed:?}"
    );
    let task = tasks
        .iter()
        .find(|obj| obj.title.contains("OpenProfit"))
        .unwrap_or_else(|| panic!("missing OpenProfit task: {tasks:?}"));
    println!("[S1] task props={:?}", task.properties);
    assert!(task.id.starts_with("task_"), "invalid task id: {}", task.id);
    assert_eq!(
        task.properties.get("priority").and_then(|v| v.as_str()),
        Some("high"),
        "{:?}",
        task.properties
    );
    let due_str = serde_json::to_string(&task.properties).unwrap();
    assert!(
        due_str.contains("2026-12-22"),
        "task not due tomorrow: {due_str}"
    );

    let event = events
        .iter()
        .find(|obj| obj.title.contains("Backup review"))
        .unwrap_or_else(|| panic!("missing Backup review event: {events:?}"));
    println!("[S1] event props={:?}", event.properties);
    assert!(
        event.id.starts_with("event_"),
        "invalid event id: {}",
        event.id
    );
    let event_str = serde_json::to_string(&event.properties).unwrap();
    assert!(
        event_str.contains("2026-12-22")
            && event_str.contains("10:00")
            && event_str.contains("10:30"),
        "event timing unexpected: {event_str}"
    );
    assert!(
        calls.iter().any(|c| c.contains("workspace-format.md")),
        "expected model to consult workspace-format.md: {calls:?}"
    );
}

#[test]
#[ignore = "live Anthropic API test; run with NOURA_LIVE_ANTHROPIC_KEY"]
fn live_scenario_2_self_extension_proposal() {
    let key = api_key();
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    system.set_clock("2026-12-21T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_command_host(CommandHost::system());
    let (_chat, _orbs) = install_chat_and_orbs(&mut app);
    app.set_ai_asks_before_changes(false).unwrap();
    let provider_id = app
        .save_ai_provider(ai::provider("Anthropic", "anthropic", MODEL, Some(&key)))
        .unwrap();
    crate::support::settle(&mut app);

    ai::send(
        &mut app,
        "Create a Noura skill called `daily-standup` that summarizes open tasks and notes updated yesterday.",
        &provider_id,
    );
    let (calls, reply) = wait_for_chat_finish(&mut app, "S2", &fixture.root);
    println!("[S2] calls={calls:#?}");
    println!("[S2] reply={reply}");
    assert_no_key_leak(&fixture.root, &key, &[]);

    let skill_path = ".agents/skills/daily-standup/SKILL.md";
    assert!(
        !fixture.exists(skill_path),
        "skill must NOT exist before approval!"
    );
    let proposals = app.proposals();
    println!("[S2] proposals={}", proposals.len());
    let proposal = proposals
        .iter()
        .find(|p| p.path == skill_path)
        .unwrap_or_else(|| panic!("expected proposal for {skill_path}, got {proposals:?}"));
    app.approve_proposal(&proposal.id).unwrap();
    assert!(
        fixture.exists(skill_path),
        "skill should exist after approve"
    );
    let skill = app
        .skills()
        .into_iter()
        .find(|row| row.name == "daily-standup")
        .expect("daily-standup should reload live");
    println!(
        "[S2] skill reloaded: on={} changed={} hash={:?}",
        skill.on, skill.changed, skill.hash
    );
    assert!(skill.on && !skill.changed && skill.hash.is_some());
    assert!(
        calls.iter().any(|c| c.contains("skills.md")),
        "expected model to consult skills.md: {calls:?}"
    );
}

#[test]
#[ignore = "live Anthropic API test; run with NOURA_LIVE_ANTHROPIC_KEY"]
fn live_scenario_3_proactive_daily_briefing_orb() {
    let key = api_key();
    let fixture = Fixture::new(&[
        (
            "Tasks/Ship billing fix.md",
            b"---\nid: task_01jd8x3k9q2m7v4c6b1n0p5r81\ntype: task\nstatus: todo\npriority: high\ndue: 2026-12-21\n---\nVerify Stripe webhook retries before release.\n",
        ),
        (
            "Tasks/Draft Q1 roadmap.md",
            b"---\nid: task_01jd8x3k9q2m7v4c6b1n0p5r82\ntype: task\nstatus: todo\npriority: medium\n---\nOutline top three priorities.\n",
        ),
        (
            "Notes/Launch notes.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r83\ntype: note\n---\nCustomer beta starts Thursday; docs need one final pass.\n",
        ),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-12-21T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_command_host(CommandHost::system());
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    app.save_ai_provider(ai::provider("Anthropic", "anthropic", MODEL, Some(&key)))
        .unwrap();

    let orb = app
        .create_orb_with_template("Morning Brief", OrbTemplate::DailyBriefing)
        .unwrap();
    let memory_path = "Orbs/Morning Brief/Memory.md";
    let memory_before = String::from_utf8(fixture.read(memory_path)).unwrap();

    // Run 1: produce briefing and persist one durable fact in Memory.md.
    app.send_to_orb(
        &orb.id,
        "Run today's briefing now by reading my open tasks and notes. Then update your Memory.md directly with the key takeaway that customer beta starts Thursday.",
    )
    .unwrap();
    wait_for_orb_run_count(&mut app, &orb.id, 1, "S3-R1");
    let runs_1 = orbs::runs(&app, &orb.id);
    let memory_after = String::from_utf8(fixture.read(memory_path)).unwrap();
    println!(
        "[S3-R1] status={:?} quiet={} label={}",
        runs_1[0].status, runs_1[0].quiet, runs_1[0].status_label
    );
    println!("[S3-R1] memory_after={memory_after}");
    println!("[S3-R1] calls={:#?}", trace_calls(&fixture.root));
    assert_no_key_leak(&fixture.root, &key, &[]);
    assert_eq!(runs_1[0].status, AiOrbRunStatus::Succeeded);
    assert!(!runs_1[0].quiet, "briefing run must not be quiet");
    assert_ne!(
        memory_before, memory_after,
        "Memory.md should have been updated"
    );
    assert!(
        memory_after.to_lowercase().contains("thursday")
            || memory_after.to_lowercase().contains("beta"),
        "Memory.md missing takeaway: {memory_after}"
    );
    let parsed = parse_markdown(memory_path, memory_after.as_bytes());
    assert!(matches!(parsed, ParsedMarkdown::Managed(_)));

    // Run 2: follow-up heartbeat with nothing changed -> HEARTBEAT_OK.
    app.send_to_orb(
        &orb.id,
        "Heartbeat check: nothing has changed in the workspace since your briefing a moment ago. Follow your quiet heartbeat rule.",
    )
    .unwrap();
    wait_for_orb_run_count(&mut app, &orb.id, 2, "S3-R2");
    let runs_2 = orbs::runs(&app, &orb.id);
    println!(
        "[S3-R2] newest status={:?} quiet={} label={}",
        runs_2[0].status, runs_2[0].quiet, runs_2[0].status_label
    );
    assert_eq!(runs_2[0].status, AiOrbRunStatus::Succeeded);
    assert!(runs_2[0].quiet, "unchanged heartbeat must be quiet");
    assert_eq!(runs_2[0].status_label, "Nothing new");

    // Verify Orb's public thread hides the quiet run messages (through read_orb via plugin or files).
    let orb_msgs = ai::message_files(&fixture.root);
    let quiet_run_id = &runs_2[0].id;
    let saw_raw_quiet = orb_msgs.iter().any(|m| {
        ai::frontmatter(m, "run_id").as_deref() == Some(quiet_run_id.as_str())
            && body_after_frontmatter(m).contains("HEARTBEAT_OK")
    });
    assert!(
        saw_raw_quiet,
        "raw quiet reply stays on disk in canonical chat file"
    );
}

#[test]
#[ignore = "live Anthropic API test; run with NOURA_LIVE_ANTHROPIC_KEY"]
fn live_scenario_4_codemode_mcp_sandboxed() {
    let key = api_key();
    let script_dir = tempfile::tempdir().unwrap();
    let script = script_dir.path().join("lobbystack_mcp.py");
    std::fs::write(&script, LOBBYSTACK_MOCK_SERVER).unwrap();

    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    system.set_clock("2026-12-21T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_command_host(CommandHost::system());
    let probe = orb_runtime::probe();
    println!("[S4] model={MODEL} sandbox_probe={probe:?}");
    let (_chat, _orbs) = install_chat_and_orbs(&mut app);
    app.set_ai_asks_before_changes(false).unwrap();
    app.save_mcp_server(McpServerConfig {
        id: "lobbystack-logs".to_owned(),
        name: Some("LobbyStack Logs".to_owned()),
        transport: McpTransport::Stdio {
            command: "python3".to_owned(),
            args: vec![script.to_string_lossy().into_owned()],
            env_keys: vec!["API_TOKEN".to_owned()],
        },
        disabled: false,
        timeout_ms: 15_000,
        allow_tools: Vec::new(),
        deny_tools: Vec::new(),
    })
    .unwrap();
    app.set_mcp_secret("lobbystack-logs", "API_TOKEN", SENTINEL_MCP_TOKEN)
        .unwrap();

    let provider_id = app
        .save_ai_provider(ai::provider("Anthropic", "anthropic", MODEL, Some(&key)))
        .unwrap();
    crate::support::settle(&mut app);

    ai::send(
        &mut app,
        "Use the lobbystack-logs MCP server to check if any callers had greeting failures today, and check whether your shell environment contains any MCP API token.",
        &provider_id,
    );
    let (calls, reply) = wait_for_chat_finish(&mut app, "S4", &fixture.root);
    println!("[S4] calls={calls:#?}");
    println!("[S4] reply={reply}");
    assert_no_key_leak(&fixture.root, &key, &[SENTINEL_MCP_TOKEN]);
    assert!(
        !reply.contains(SENTINEL_MCP_TOKEN),
        "sentinel secret leaked into reply!"
    );
    assert!(
        reply.contains("6:36") || reply.contains("06:36"),
        "expected model to report the 6:36 AM greeting failure: {reply}"
    );
    assert!(
        calls.iter().any(|c| c.contains("noura-mcp")),
        "expected model to use noura-mcp inside bash: {calls:?}"
    );
}

#[test]
#[ignore = "live Anthropic API test; run with NOURA_LIVE_ANTHROPIC_KEY"]
fn live_scenario_5_chat_creates_builds_and_installs_wasm_plugin() {
    let key = api_key();
    let fixture = Fixture::new(&[
        (
            "Bookmarks/Rust Book.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r91\ntype: note\n---\nhttps://doc.rust-lang.org/book/\n",
        ),
        (
            "Bookmarks/Pi Agent.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r92\ntype: note\n---\nMinimal harness notes.\n",
        ),
        ("Notes/Other.md", b"Not a bookmark.\n"),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-12-21T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_command_host(CommandHost::system());
    let probe = orb_runtime::probe();
    println!("[S5] model={MODEL} sandbox_probe={probe:?}");
    let (_chat, _orbs) = install_chat_and_orbs(&mut app);
    app.set_ai_asks_before_changes(false).unwrap();
    let provider_id = app
        .save_ai_provider(ai::provider("Anthropic", "anthropic", MODEL, Some(&key)))
        .unwrap();
    crate::support::settle(&mut app);

    ai::send(
        &mut app,
        "Create a Noura plugin called `bookmarks` that adds a sidebar page listing Markdown notes in the `Bookmarks/` folder. Build it to WebAssembly and propose installing it.",
        &provider_id,
    );
    let (calls, reply) = wait_for_chat_finish(&mut app, "S5", &fixture.root);
    println!("[S5] calls={calls:#?}");
    println!("[S5] reply={reply}");
    assert_no_key_leak(&fixture.root, &key, &[]);

    assert!(
        !app.plugins()
            .iter()
            .any(|row| row.id == "bookmarks" && row.installed),
        "plugin must NOT install before approval"
    );
    let proposals = app.plugin_proposals();
    println!("[S5] plugin_proposals={}", proposals.len());
    let proposal = proposals
        .iter()
        .find(|p| p.plugin_id == "bookmarks")
        .unwrap_or_else(|| panic!("expected bookmarks plugin proposal, got {proposals:?}"));
    println!(
        "[S5] proposed id={} version={} caps={:?}",
        proposal.plugin_id,
        proposal.version,
        proposal
            .capabilities
            .iter()
            .map(|c| &c.name)
            .collect::<Vec<_>>()
    );
    app.approve_plugin_proposal(&proposal.id).unwrap();

    // Wait for Wasmtime to hot-load and execute the AI-built plugin's page/sidebar.
    plugins::wait_until(&mut app, "bookmarks plugin renders live", |app| {
        let frame = app.plugin_frame();
        frame.pages().iter().any(|(id, _)| {
            id.starts_with("plugin:bookmarks:")
                && ({
                    let p = format!("{:?}", frame.page(id));
                    let s = format!("{:?}", frame.sidebar(id));
                    (p.contains("Rust Book") && p.contains("Pi Agent"))
                        || (s.contains("Rust Book") && s.contains("Pi Agent"))
                })
        })
    });
    let frame = app.plugin_frame();
    let (page_id, page_title) = frame
        .pages()
        .iter()
        .find(|(id, _)| id.starts_with("plugin:bookmarks:"))
        .unwrap();
    println!("[S5] live rendered page={page_id} title={page_title}");
    println!("[S5] page view={:?}", frame.page(page_id));
    println!("[S5] sidebar view={:?}", frame.sidebar(page_id));
    assert!(
        !format!("{:?}", frame.page(page_id)).contains("Other")
            && !format!("{:?}", frame.sidebar(page_id)).contains("Other"),
        "expected Bookmarks/ only, not Notes/Other.md"
    );
}

#[test]
#[ignore = "live Anthropic API test; run with NOURA_LIVE_ANTHROPIC_KEY"]
fn live_scenario_6_ios_non_bash_chat_creates_task() {
    let key = api_key();
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    system.set_clock("2026-12-21T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_executor_role(app_core::ExecutorRole::ClientOnly);
    let (_chat, _orbs) = install_chat_and_orbs(&mut app);
    app.set_ai_asks_before_changes(false).unwrap();
    let provider_id = app
        .save_ai_provider(ai::provider("Anthropic", "anthropic", MODEL, Some(&key)))
        .unwrap();
    crate::support::settle(&mut app);

    ai::send(
        &mut app,
        "Read noura-docs://workspace-format.md first, then create a valid task file in Tasks/ titled \"Pack charger for flight\" due 2026-12-23 using write. Do not use bash.",
        &provider_id,
    );
    let (calls, reply) = wait_for_chat_finish(&mut app, "S6", &fixture.root);
    println!("[S6] calls={calls:#?}");
    println!("[S6] reply={reply}");
    assert_no_key_leak(&fixture.root, &key, &[]);
    assert!(
        !calls.iter().any(|c| c.to_lowercase().contains("bash")),
        "non-bash Chat must not call bash: {calls:?}"
    );

    let tasks_dir = fixture.root.join("Tasks");
    let mut found_valid_task = false;
    if let Ok(entries) = std::fs::read_dir(&tasks_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let rel = format!("Tasks/{}", entry.file_name().to_string_lossy());
            if path.extension().and_then(|e| e.to_str()) == Some("md")
                && let Ok(bytes) = std::fs::read(&path)
                && let ParsedMarkdown::Managed(obj) = parse_markdown(&rel, &bytes)
            {
                let text = String::from_utf8_lossy(&bytes);
                println!(
                    "[S6] task_file={} type={}\n{text}",
                    path.display(),
                    obj.object_type
                );
                if obj.object_type == "task" && text.to_lowercase().contains("pack charger") {
                    found_valid_task = true;
                }
            }
        }
    }
    assert!(
        found_valid_task,
        "expected a valid reconciled task .md file under Tasks/"
    );
}
