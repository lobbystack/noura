//! The Connect tools dialog against real services (`#[ignore]`): the JSON
//! their pages publish, pasted as it is, and how far a sign-in gets.
//!
//! Run with:
//! `cargo test -p app-ui --test it -- --ignored --nocapture --test-threads=1 connected_tools_live`
//!
//! The keychain and the browser are `FakeSystem`'s, so nothing opens and
//! nobody signs in. The addresses it would open are printed.

use std::time::Instant;

use app_core::{LanguageChoice, McpSaving};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;

use crate::{
    connected_tools::{GROUP, alert, on_the_page, pick, press, rows, show_group, type_in},
    support::{scenes::Draw, settle},
};

/// What each page publishes. The last two are not JSON: only an address.
const PUBLISHED: &[(&str, &str)] = &[
    (
        "DeepWiki",
        "{\n  \"mcpServers\": {\n    \"deepwiki\": {\n      \"url\": \"https://mcp.deepwiki.com/mcp\"\n    }\n  }\n}",
    ),
    ("Cloudflare docs", "https://docs.mcp.cloudflare.com/mcp"),
    ("old DeepWiki address", "https://mcp.deepwiki.com/sse"),
    (
        "old Cloudflare address",
        "https://docs.mcp.cloudflare.com/sse",
    ),
    (
        "filesystem README",
        "{\n  \"mcpServers\": {\n    \"filesystem\": {\n      \"command\": \"npx\",\n      \"args\": [\n        \"-y\",\n        \"@modelcontextprotocol/server-filesystem\",\n        \"/Users/username/Desktop\",\n        \"/path/to/other/allowed/dir\"\n      ]\n    }\n  }\n}",
    ),
    (
        "Linear",
        "{\n  \"mcpServers\": {\n    \"linear\": {\n      \"url\": \"https://mcp.linear.app/mcp\"\n    }\n  }\n}",
    ),
    (
        "Notion",
        "{\n  \"mcpServers\": {\n    \"notion\": {\n      \"url\": \"https://mcp.notion.com/mcp\"\n    }\n  }\n}",
    ),
    (
        "GitHub",
        "{\n  \"servers\": {\n    \"github\": {\n      \"type\": \"http\",\n      \"url\": \"https://api.githubcopilot.com/mcp/\"\n    }\n  }\n}",
    ),
];

#[test]
#[ignore = "calls real services"]
fn published_servers_connect_or_say_why() {
    for (what, pasted) in PUBLISHED {
        let mut scene = on_the_page(app_core::CHAT_PLUGIN, Draw::Test, LanguageChoice::En).unwrap();
        let harness = &mut scene.harness;
        show_group(harness, GROUP);
        press(harness, "Connect tools");
        if pasted.contains("\"command\"") {
            pick(harness, "On this computer");
            type_in(harness, Role::TextInput, "Command", pasted);
        } else {
            type_in(harness, Role::TextInput, "Address", pasted);
        }
        if !pasted.starts_with('{') {
            type_in(harness, Role::TextInput, "Name", "Test");
        }
        let started = Instant::now();
        press(harness, "Connect");
        let running = |app: &app_core::App| app.mcp_saving().is_some_and(|saving| saving.running());
        while running(harness.state().app()) {
            std::thread::sleep(std::time::Duration::from_millis(50));
            settle(harness);
        }
        settle(harness);
        println!(
            "{what}: {:.1?} alert={:?} rows={:?}",
            started.elapsed(),
            alert(harness),
            rows(harness)
                .iter()
                .map(|row| (row.id.clone(), row.state, row.tools))
                .collect::<Vec<_>>()
        );
        if harness
            .query_by_role_and_label(Role::Button, "Sign in")
            .is_none()
        {
            continue;
        }
        press(harness, "Sign in");
        let opened = loop {
            settle(harness);
            let opened = scene
                .system
                .calls()
                .into_iter()
                .find_map(|call| Some(call.get(call.find("https://")?..)?.to_owned()));
            if opened.is_some() || !running(harness.state().app()) {
                break opened;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        settle(harness);
        println!(
            "{what}: sign-in alert={:?} saving={:?}\n{what}: opens {opened:?}",
            alert(harness),
            harness.state().app().mcp_saving() == Some(McpSaving::SigningIn),
        );
    }
}
