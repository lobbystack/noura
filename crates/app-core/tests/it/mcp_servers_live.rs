//! Real public MCP servers, called through the engine (`#[ignore]`): two
//! that need no key and one that `npx` starts on a temporary folder.
//!
//! Run with:
//! `cargo test -p app-core --test it -- --ignored --nocapture --test-threads=1 mcp_servers_live`
//!
//! The keychain is `FakeSystem`'s, in memory, and only the fixed questions
//! below leave the computer. `NOURA_LIVE_MCP=npx` or `=remote` runs a part.

use std::{sync::Mutex, time::Instant};

use app_core::{McpDraft, McpSaving, approvals::ApprovalScope};
use serde_json::{Value, json};

use super::mcp_servers::desk;
use crate::support::{
    ai,
    orbs::{self, MEETINGS, Reply, Scripted},
};

/// Add the server in `pasted`, call `tool` in Auto and give the questions
/// asked and the last thing the model got back.
fn try_it(id: &str, pasted: &str, tool: &str, arguments: &Value) -> (Vec<String>, String) {
    let mut desk = desk(&format!(
        "connectors:\n- {id}\ncode: true\napproval: auto\n"
    ));
    let draft = McpDraft::from_json(pasted).unwrap().unwrap().remove(0);
    println!(
        "{id}: PATH={:?} TERM={:?}",
        std::env::var_os("PATH"),
        std::env::var_os("TERM")
    );
    let started = Instant::now();
    let saved = desk.save(&draft);
    println!("{id}: {saved:?} after {:.1?}", started.elapsed());
    // The shell answered by now, so this is the program that ran.
    println!("{id}: starts {:?}", draft.starts());
    assert_eq!(saved, McpSaving::Saved(id.to_owned()));
    for tool in desk.app.mcp_server_rows() {
        println!("{id}: {tool:?}");
    }

    let line = format!("noura-mcp call {id} {tool} '{arguments}'");
    let first = Mutex::new(true);
    let client = Scripted::new(move |_| {
        if std::mem::take(&mut *first.lock().unwrap()) {
            Reply::Call("bash".to_owned(), json!({ "command": line }))
        } else {
            Reply::Text("Done.".to_owned())
        }
    });
    desk.app.set_ai_client(client.clone());
    desk.app.send_to_orb(MEETINGS, "Go.").unwrap();
    let mut asked = Vec::new();
    loop {
        ai::wait_until(&mut desk.app, "the run asks or ends", |app| {
            app.ai_tool_prompt().is_some()
                || app.orb_runs(MEETINGS, 9).is_ok_and(|runs| {
                    runs.iter()
                        .any(|run| run.status != app_core::AiOrbRunStatus::Running)
                })
        });
        let Some(prompt) = desk.app.ai_tool_prompt() else {
            break;
        };
        asked.push(prompt.title.clone());
        desk.app
            .answer_ai_approval(&prompt, Some(ApprovalScope::Once))
            .unwrap();
    }
    let (_, record) = orbs::run_files(&desk.fixture.root).pop().unwrap();
    assert!(record.contains("label: mcp"), "{record}");
    let got = client
        .requests()
        .iter()
        .find(|request| orbs::has_result(request))
        .map(|request| format!("{request:?}"))
        .expect("the model gets a result");
    let from = got.rfind("result call_1").unwrap_or(0);
    let got: String = got[from..].chars().take(3_000).collect();
    let label = record.find("untrusted:").unwrap_or(0);
    let label: String = record[label..]
        .lines()
        .take(4)
        .collect::<Vec<_>>()
        .join(" ");
    println!("{id}: {label}");
    println!("{id}: asked {asked:?}\n{id}: got {got}\n");
    (asked, got)
}

fn wants(part: &str) -> bool {
    std::env::var("NOURA_LIVE_MCP").is_ok_and(|only| only != part)
}

#[test]
#[ignore = "calls DeepWiki's public MCP server"]
fn deepwiki_answers() {
    if wants("remote") {
        return;
    }
    let (_, got) = try_it(
        "deepwiki",
        r#"{"mcpServers": {"deepwiki": {"url": "https://mcp.deepwiki.com/mcp"}}}"#,
        "read_wiki_structure",
        &json!({ "repoName": "modelcontextprotocol/servers" }),
    );
    assert!(got.to_lowercase().contains("filesystem"), "{got}");
}

#[test]
#[ignore = "calls Cloudflare's public documentation server"]
fn cloudflare_docs_answer() {
    if wants("remote") {
        return;
    }
    let (_, got) = try_it(
        "cloudflare-docs",
        r#"{"mcpServers": {"cloudflare-docs": {"url": "https://docs.mcp.cloudflare.com/mcp"}}}"#,
        "search_cloudflare_documentation",
        &json!({ "query": "Workers KV limits" }),
    );
    assert!(got.contains("KV"), "{got}");
}

#[test]
#[ignore = "downloads and runs the reference filesystem server"]
fn the_filesystem_server_starts_through_npx() {
    if wants("npx") {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().canonicalize().unwrap();
    std::fs::write(folder.join("hello.txt"), "A teapot.").unwrap();
    // Its README's block, with the folders replaced.
    let pasted = json!({ "mcpServers": { "filesystem": {
        "command": "npx",
        "args": ["-y", "@modelcontextprotocol/server-filesystem", folder],
    } } });
    let (asked, got) = try_it(
        "filesystem",
        &pasted.to_string(),
        "read_text_file",
        &json!({ "path": folder.join("hello.txt") }),
    );
    assert!(asked.is_empty(), "a read you accepted runs: {asked:?}");
    assert!(got.contains("A teapot."), "{got}");
    let (asked, _) = try_it(
        "filesystem",
        &pasted.to_string(),
        "create_directory",
        &json!({ "path": folder.join("new") }),
    );
    assert_eq!(asked, ["Use filesystem: create_directory"]);
    assert!(folder.join("new").is_dir());
}
