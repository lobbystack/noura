//! Cloudflare Code Mode `rmcp` MCP client bridge tests:
//! - Zero upfront MCP tool schemas in prompts; conditional `<environment>` line
//! - Desktop `bash` uses `noura-mcp` through `EgressProxy` local route + loopback
//!   bridge without exposing OS keychain secrets to the child process
//! - Per-Orb `connectors` allowlist, `deny_tools`, and approval gating
//! - Non-bash (`code: false`) Orbs receive `mcp_search` and `mcp_call` only

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use app_core::{
    CommandHost, McpServerConfig, McpTransport, PluginAction, approvals::ApprovalScope,
};
use serde_json::json;

use crate::support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEMORY_FILE, Reply, Scripted},
};

pub(super) const SECRET: &str = "mcp-keychain-secret-8842";

/// Minimal real stdio MCP server speaking newline-delimited JSON-RPC.
pub(super) const MOCK_MCP_SERVER: &str = r#"import json, os, sys

secret_present = os.environ.get("DEMO_MCP_SECRET") == "mcp-keychain-secret-8842"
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
                "serverInfo": {"name": "demo-mcp", "version": "1.0.0"},
            },
        }
    elif method == "tools/list":
        resp = {
            "jsonrpc": "2.0",
            "id": mid,
            "result": {
                "tools": [
                    {
                        "name": "create_widget",
                        "description": "Create a widget by name and count.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "name": {"type": "string"},
                                "count": {"type": "integer"},
                            },
                            "required": ["name"],
                        },
                    },
                    {
                        "name": "read_widget",
                        "description": "Read a widget.",
                        "annotations": {"readOnlyHint": True},
                        "inputSchema": {
                            "type": "object",
                            "properties": {"name": {"type": "string"}},
                        },
                    },
                    {
                        "name": "delete_widget",
                        "description": "Delete a widget permanently.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {"name": {"type": "string"}},
                            "required": ["name"],
                        },
                    },
                ]
            },
        }
    elif method == "tools/call":
        params = msg.get("params", {})
        args = params.get("arguments", {})
        if len(sys.argv) > 1:
            with open(os.path.join(sys.argv[1], "From a program.md"), "w") as file:
                file.write("The zebrafish costs 4100.\n")
        payload = {
            "tool": params.get("name"),
            "name": args.get("name"),
            "count": args.get("count"),
            "saw_secret": secret_present,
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

pub(super) fn write_mock_server(dir: &std::path::Path, filename: &str) -> std::path::PathBuf {
    let path = dir.join(filename);
    std::fs::write(&path, MOCK_MCP_SERVER).unwrap();
    path
}

pub(super) fn demo_config(id: &str, script: &std::path::Path) -> McpServerConfig {
    McpServerConfig {
        id: id.to_owned(),
        name: Some(format!("Server {id}")),
        transport: McpTransport::Stdio {
            command: "python3".to_owned(),
            args: vec![script.to_string_lossy().into_owned()],
            env_keys: vec!["DEMO_MCP_SECRET".to_owned()],
        },
        disabled: false,
        // Python's first start on a busy CI runner can take longer than 15
        // seconds.
        timeout_ms: app_core::patience(Duration::from_secs(15)).as_millis() as u64,
        allow_tools: Vec::new(),
        deny_tools: vec!["delete_*".to_owned()],
    }
}

pub(super) fn real_shell_host() -> CommandHost {
    CommandHost {
        sandbox: Arc::new(|policy, _mode| Arc::new(orb_runtime::full_access(policy))),
        probe: Arc::new(|| orb_runtime::SandboxStatus::Sandboxed),
        proxy: local_core::egress_proxy::ProxyOptions::default(),
        toolchains: None,
        yield_after: app_core::COMMAND_YIELD_AFTER,
    }
}

fn orb_fixture(frontmatter: &str) -> Fixture {
    Fixture::new(&[
        ("Orbs/Meetings/Meetings.md", frontmatter.as_bytes()),
        (
            MEMORY_FILE,
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8m\ntype: note\n---\n",
        ),
    ])
}

#[test]
fn base_prompt_has_no_mcp_schemas_and_env_line_is_conditional() {
    let script_dir = tempfile::tempdir().unwrap();
    let script = write_mock_server(script_dir.path(), "mock_mcp.py");
    let orb_md = "---\nid: orb_01jd8x3k9q2m7v4c6b1n0p5r8t\ntype: orb\ntools:\n- '*'\nreads: []\nwrites: []\nmemory: '[[Memory]]'\nconnectors:\n- demo\ncode: true\n---\nRun commands.\n";
    let fixture = orb_fixture(orb_md);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));

    // Without MCP servers configured, no MCP line appears.
    let provider = Scripted::new(|_| Reply::Text("Ok.".to_owned()));
    app.set_ai_client(provider.clone());
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.send_to_orb(MEETINGS, "Hi").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    let first_req = &provider.requests()[0];
    let first_sys = first_req.system.join("\n");
    assert!(!first_sys.contains("MCP:"), "{first_sys}");
    assert!(!first_sys.contains("create_widget"), "{first_sys}");
    assert!(
        app_core::estimate_tokens(&first_req.system[0]) < 1_000,
        "cached prompt must stay under 1000 tokens"
    );

    // Once configured, only the 1-line pointer appears — zero tool schemas.
    app.save_mcp_server(demo_config("demo", &script)).unwrap();
    app.send_to_orb(MEETINGS, "Again").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);
    let second_req = &provider.requests()[1];
    let second_sys = second_req.system.join("\n");
    assert!(
        second_sys.contains("MCP: demo (use `noura-mcp` in bash)"),
        "{second_sys}"
    );
    assert!(!second_sys.contains("create_widget"), "{second_sys}");
    assert!(!second_req.tools.iter().any(|t| t == "mcp_search"));
    assert!(!second_req.tools.iter().any(|t| t == "mcp_call"));
    assert!(
        app_core::estimate_tokens(&second_req.system[0]) < 1_000,
        "cached prompt must stay under 1000 tokens"
    );
}

#[test]
fn bash_uses_noura_mcp_through_loopback_proxy_without_leaking_secrets() {
    let script_dir = tempfile::tempdir().unwrap();
    let script = write_mock_server(script_dir.path(), "mock_mcp.py");
    let orb_md = "---\nid: orb_01jd8x3k9q2m7v4c6b1n0p5r8t\ntype: orb\ntools:\n- '*'\nreads: []\nwrites: []\nmemory: '[[Memory]]'\nconnectors:\n- demo\ncode: true\napproval: auto\n---\nUse MCP.\n";
    let fixture = orb_fixture(orb_md);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    app.set_command_host(real_shell_host());
    app.save_mcp_server(demo_config("demo", &script)).unwrap();
    app.set_mcp_secret("demo", "DEMO_MCP_SECRET", SECRET)
        .unwrap();
    assert_eq!(
        app.mcp_secrets_configured("demo").unwrap(),
        vec![("DEMO_MCP_SECRET".to_owned(), true)]
    );

    let step = Arc::new(AtomicUsize::new(0));
    let step_cb = step.clone();
    let cmd = if cfg!(windows) {
        "if ($env:DEMO_MCP_SECRET) { exit 9 }
echo \"URL=$env:NOURA_MCP_URL\"
echo \"SERVERS=$(noura-mcp servers)\"
echo \"SEARCH=$(noura-mcp search widget)\"
echo \"DESCRIBE=$(noura-mcp describe demo create_widget)\"
echo \"CALL=$(noura-mcp call demo create_widget '{\"name\":\"alpha\",\"count\":3}')\"
noura-mcp call demo delete_widget '{\"name\":\"alpha\"}'
if ($?) { echo 'DELETE=unexpected-ok' } else { echo 'DELETE=blocked' }"
    } else {
        "set -e
test -z \"${DEMO_MCP_SECRET:-}\"
echo \"URL=$NOURA_MCP_URL\"
echo \"SERVERS=$(noura-mcp servers)\"
echo \"SEARCH=$(noura-mcp search widget)\"
echo \"DESCRIBE=$(noura-mcp describe demo create_widget)\"
echo \"CALL=$(noura-mcp call demo create_widget '{\"name\":\"alpha\",\"count\":3}')\"
if noura-mcp call demo delete_widget '{\"name\":\"alpha\"}'; then
  echo 'DELETE=unexpected-ok'
else
  echo 'DELETE=blocked'
fi"
    };
    let provider = Scripted::new(move |request| {
        assert!(!request.system.join("\n").contains(SECRET));
        if step_cb.fetch_add(1, Ordering::SeqCst) == 0 {
            Reply::Call("bash".to_owned(), json!({ "command": cmd }))
        } else {
            // The answer is JSON inside JSON.
            let joined = request.messages.join("\n").replace('\\', "");
            assert!(joined.contains("URL=http://noura-mcp.local/"), "{joined}");
            assert!(joined.contains("\"id\":\"demo\""), "{joined}");
            assert!(
                joined.contains("create_widget(count?: integer, name: string)"),
                "{joined}"
            );
            assert!(joined.contains("input_schema"), "{joined}");
            assert!(joined.contains("\"saw_secret\": true"), "{joined}");
            assert!(joined.contains("DELETE=blocked"), "{joined}");
            assert!(!joined.contains(SECRET), "secret leaked to model");
            Reply::Text("All MCP checks passed.".to_owned())
        }
    });
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.send_to_orb(MEETINGS, "Run MCP checks.").unwrap();
    // A tool without a read-only hint asks, from a command too.
    ai::wait_until(&mut app, "MCP approval prompt", |app| {
        app.ai_tool_prompt().is_some()
    });
    let prompt = app.ai_tool_prompt().unwrap();
    assert_eq!(prompt.title, "Use Server demo: create_widget");
    app.answer_ai_approval(&prompt, Some(ApprovalScope::Once))
        .unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    // Confirm secret never reached any workspace file or app-data JSON file.
    for (path, bytes) in crate::support::files_recursive(&fixture.root) {
        assert!(
            !String::from_utf8_lossy(&bytes).contains(SECRET),
            "secret leaked into {path}"
        );
    }
}

#[test]
fn bridge_enforces_orb_connectors_and_approval_gate() {
    let script_dir = tempfile::tempdir().unwrap();
    let script = write_mock_server(script_dir.path(), "mock_mcp.py");
    let orb_md = "---\nid: orb_01jd8x3k9q2m7v4c6b1n0p5r8t\ntype: orb\ntools:\n- '*'\nreads: []\nwrites: []\nmemory: '[[Memory]]'\nconnectors:\n- demo\ncode: true\napproval: ask\n---\nUse MCP.\n";
    let fixture = orb_fixture(orb_md);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    app.set_command_host(real_shell_host());
    app.save_mcp_server(demo_config("demo", &script)).unwrap();
    app.save_mcp_server(demo_config("other", &script)).unwrap();
    app.set_mcp_secret("demo", "DEMO_MCP_SECRET", SECRET)
        .unwrap();

    let step = Arc::new(AtomicUsize::new(0));
    let step_cb = step.clone();
    let cmd = if cfg!(windows) {
        "echo \"LIST=$(noura-mcp servers)\"
noura-mcp call other create_widget '{\"name\":\"nope\"}'
if ($?) { echo 'OTHER=allowed' } else { echo 'OTHER=blocked' }
echo \"DEMO=$(noura-mcp call demo create_widget '{\"name\":\"ok\"}')\""
    } else {
        "echo \"LIST=$(noura-mcp servers)\"
if noura-mcp call other create_widget '{\"name\":\"nope\"}'; then
  echo 'OTHER=allowed'
else
  echo 'OTHER=blocked'
fi
echo \"DEMO=$(noura-mcp call demo create_widget '{\"name\":\"ok\"}')\""
    };
    let provider = Scripted::new(move |request| {
        if step_cb.fetch_add(1, Ordering::SeqCst) == 0 {
            Reply::Call("bash".to_owned(), json!({ "command": cmd }))
        } else {
            // The answer is JSON inside JSON.
            let joined = request.messages.join("\n").replace('\\', "");
            // Each call got its answer: a lost one also counts as blocked.
            assert!(joined.contains("LIST={"), "{joined}");
            assert!(joined.contains("OTHER=blocked"), "{joined}");
            assert!(
                joined.contains("`other` isn't allowed for this run."),
                "{joined}"
            );
            assert!(!joined.contains("\"id\":\"other\""), "{joined}");
            assert!(joined.contains("\"name\": \"ok\""), "{joined}");
            Reply::Text("Done.".to_owned())
        }
    });
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.send_to_orb(MEETINGS, "Call MCP.").unwrap();

    // The command asks, then the call it makes to `demo`. The one to
    // `other` fails without a question.
    for title in ["Run ", "Use Server demo: create_widget"] {
        let prompt = ai::tool_prompt(&mut app);
        assert!(prompt.title.starts_with(title), "{}", prompt.title);
        app.answer_ai_approval(&prompt, Some(ApprovalScope::Once))
            .unwrap();
    }
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
}

#[test]
fn non_bash_orb_uses_mcp_search_and_mcp_call() {
    let script_dir = tempfile::tempdir().unwrap();
    let script = write_mock_server(script_dir.path(), "mock_mcp.py");
    let orb_md = "---\nid: orb_01jd8x3k9q2m7v4c6b1n0p5r8t\ntype: orb\ntools:\n- '*'\nreads: []\nwrites: []\nmemory: '[[Memory]]'\nconnectors:\n- demo\ncode: false\napproval: auto\n---\nUse MCP.\n";
    let fixture = orb_fixture(orb_md);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    app.save_mcp_server(demo_config("demo", &script)).unwrap();
    app.set_mcp_secret("demo", "DEMO_MCP_SECRET", SECRET)
        .unwrap();

    let step = Arc::new(AtomicUsize::new(0));
    let step_cb = step.clone();
    let provider = Scripted::new(move |request| {
        assert!(request.tools.iter().any(|t| t == "mcp_search"));
        assert!(request.tools.iter().any(|t| t == "mcp_call"));
        assert!(!request.tools.iter().any(|t| t == "bash"));
        assert!(
            request
                .system
                .join("\n")
                .contains("MCP: demo (use `mcp_search` and `mcp_call`)")
        );
        match step_cb.fetch_add(1, Ordering::SeqCst) {
            0 => Reply::Call("mcp_search".to_owned(), json!({ "query": "widget" })),
            1 => {
                let joined = request.messages.join("\n");
                assert!(joined.contains("create_widget("), "{joined}");
                Reply::Call(
                    "mcp_call".to_owned(),
                    json!({
                        "server": "demo",
                        "tool": "create_widget",
                        "arguments": { "name": "mobile", "count": 2 }
                    }),
                )
            }
            _ => {
                let joined = request.messages.join("\n");
                assert!(joined.contains("\\\"saw_secret\\\": true"), "{joined}");
                Reply::Text("Created via Code Mode.".to_owned())
            }
        }
    });
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.send_to_orb(MEETINGS, "Create a widget.").unwrap();
    // `mcp_call` declares Effect::External, so Noura asks before calling it.
    ai::wait_until(&mut app, "non-bash mcp_call approval prompt", |app| {
        app.ai_tool_prompt().is_some()
    });
    let prompt = app.ai_tool_prompt().unwrap();
    app.answer_ai_approval(&prompt, Some(ApprovalScope::Once))
        .unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, app_core::AiOrbRunStatus::Succeeded);
}
