//! Connected tools on Chat's and Orbs' pages in Settings, through
//! AccessKit: adding an MCP server, one that fails, pasted JSON, the
//! switches, removing one, and the servers an Orb may use.

use std::path::Path;

use app_core::{LanguageChoice, McpServerRow, McpState, Platform};
use egui::{
    Key, Theme,
    accesskit::{Role, Toggled},
};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::{
    renders::write_png,
    support::{
        self,
        scenes::{self, Draw, Scene, Ui},
        settle, wait_until,
    },
};

pub(crate) const GROUP: &str = "Connected tools (MCP)";
const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");

/// A stdio MCP server with three tools.
const SERVER: &str = r#"import json, sys
def tool(name, description):
    return {"name": name, "description": description, "inputSchema": {"type": "object"},
            "annotations": {"readOnlyHint": name != "create_issue"}}
TOOLS = [tool("search_issues", "Find issues by their words, labels or author."),
         tool("read_issue", "Read an issue and its comments."),
         tool("create_issue", "Open a new issue.")]
for line in sys.stdin:
    msg = json.loads(line)
    if msg.get("id") is None:
        continue
    method = msg["method"]
    if method == "initialize":
        result = {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}},
                  "serverInfo": {"name": "fake", "version": "1"}}
    elif method == "tools/list":
        result = {"tools": TOOLS}
    else:
        result = {}
    print(json.dumps({"jsonrpc": "2.0", "id": msg["id"], "result": result}), flush=True)
"#;

/// The window on `plugin`'s page in Settings, or none when the plugins
/// aren't built.
pub(crate) fn on_the_page(plugin: &str, draw: Draw, language: LanguageChoice) -> Option<Scene> {
    let stage = scenes::Stage::workspace("Studio").platform(Platform::MacOs);
    stage.install(&[support::plugins::CHAT, support::plugins::ORBS], true)?;
    support::set_up_provider(stage.app_data());
    let mut scene = stage.draw(draw);
    let app = scene.harness.state_mut().app_mut();
    app.set_language(language);
    app.open_settings_at(app_core::settings_section::PLUGINS);
    app.show_plugin_details(Some(plugin));
    settle(&mut scene.harness);
    Some(scene)
}

pub(crate) fn rows(harness: &Ui) -> Vec<McpServerRow> {
    harness.state().app().mcp_server_rows()
}

pub(crate) fn press(harness: &mut Ui, label: &str) {
    harness
        .get_by_role_and_label(Role::Button, label)
        .click_accesskit();
    settle(harness);
}

pub(crate) fn type_in(harness: &mut Ui, role: Role, label: &str, text: &str) {
    harness.get_by_role_and_label(role, label).focus();
    settle(harness);
    harness.get_by_role_and_label(role, label).type_text(text);
    settle(harness);
}

pub(crate) fn pick(harness: &mut Ui, label: &str) {
    harness
        .get_by_role_and_label(Role::RadioButton, label)
        .click_accesskit();
    settle(harness);
}

pub(crate) fn show_group(harness: &mut Ui, group: &str) {
    harness
        .get_by_role_and_label(Role::Group, group)
        .scroll_to_me();
    settle(harness);
}

/// Write the server in `folder` and give the command that starts it.
fn command(folder: &Path) -> String {
    let path = folder.join("issues.py");
    std::fs::write(&path, SERVER).unwrap();
    format!("python3 {}", path.display())
}

pub(crate) fn alert(harness: &Ui) -> Option<String> {
    let node = harness.query_all_by_role(Role::Alert).next()?;
    node.accesskit_node().label()
}

#[test]
fn a_program_is_shown_then_tested_then_listed_with_its_switches() {
    let Some(mut scene) = on_the_page(app_core::ORBS_PLUGIN, Draw::Test, LanguageChoice::En) else {
        return;
    };
    let harness = &mut scene.harness;
    let folder = tempfile::tempdir().unwrap();
    show_group(harness, GROUP);
    assert!(harness.query_by_label("No connected tools").is_some());
    press(harness, "Connect tools");
    pick(harness, "On this computer");
    let line = command(folder.path());
    type_in(harness, Role::TextInput, "Command", &line);
    let shown = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Group, "Noura will run")
            .query_all_by_role(Role::Label)
            .filter_map(|node| node.accesskit_node().value())
            .collect::<Vec<_>>()
            .join("\n")
    };
    // The full path shows once the shell told Noura its folders.
    let found = if cfg!(windows) {
        "\\python3.exe "
    } else {
        "/python3 "
    };
    wait_until(harness, |harness| shown(harness).contains(found));
    let whole = shown(harness);
    assert!(whole.contains("issues.py"), "{whole}");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Without a name, the dialog says so, and nothing started.
    press(harness, "Connect");
    assert_eq!(alert(harness).as_deref(), Some("Type a name."));
    assert!(rows(harness).is_empty());

    type_in(harness, Role::TextInput, "Name", "Issues");
    press(harness, "Connect");
    wait_until(harness, |harness| !rows(harness).is_empty());
    settle(harness);
    let row = rows(harness).remove(0);
    assert_eq!(
        (row.id.as_str(), row.state),
        ("issues", Some(McpState::Working))
    );
    assert_eq!(row.tools, (3, 3));

    // It opens on what it offers, and one tool turns off.
    let tool = harness.get_by_role_and_label(Role::Switch, "create_issue");
    assert_eq!(tool.accesskit_node().toggled(), Some(Toggled::True));
    tool.click_accesskit();
    settle(harness);
    assert_eq!(rows(harness)[0].tools, (2, 3));

    harness
        .get_by_role_and_label(Role::Switch, "Issues")
        .click_accesskit();
    settle(harness);
    assert_eq!(rows(harness)[0].state, Some(McpState::Off));

    press(harness, "Edit");
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Edit connection")
            .is_some()
    );
    harness.key_press(Key::Escape);
    settle(harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Edit connection")
            .is_none()
    );
    assert!(
        harness.state().app().settings().is_some(),
        "Settings stays open"
    );

    // The plugin's own Remove is in the card at the end of the page.
    harness
        .get_by_role_and_label(Role::Group, GROUP)
        .get_by_role_and_label(Role::Button, "Remove")
        .click_accesskit();
    settle(harness);
    let dialog = harness.get_by_role_and_label(Role::Dialog, "Remove Issues?");
    dialog
        .get_by_role_and_label(Role::Button, "Remove")
        .click_accesskit();
    settle(harness);
    assert!(rows(harness).is_empty());
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn pasted_json_fills_the_dialog_and_its_key_never_shows() {
    let Some(mut scene) = on_the_page(app_core::CHAT_PLUGIN, Draw::Test, LanguageChoice::En) else {
        return;
    };
    let harness = &mut scene.harness;
    show_group(harness, GROUP);
    press(harness, "Connect tools");
    let json = format!(
        r#"{{"mcpServers": {{"Wiki": {{"url": "http://127.0.0.1:9/mcp", "headers": {{"Authorization": "Bearer {TOKEN}"}}}}}}}}"#
    );
    type_in(harness, Role::TextInput, "Address", &json);
    let value = |harness: &Ui, label| {
        harness
            .get_by_role_and_label(Role::TextInput, label)
            .accesskit_node()
            .value()
    };
    assert_eq!(
        value(harness, "Address").as_deref(),
        Some("http://127.0.0.1:9/mcp")
    );
    assert_eq!(value(harness, "Name").as_deref(), Some("Wiki"));
    let key = harness.get_by_role_and_label(Role::PasswordInput, "Key");
    assert!(
        !key.accesskit_node()
            .value()
            .unwrap_or_default()
            .contains(TOKEN)
    );

    // Undo in the address can't bring the key back.
    harness
        .get_by_role_and_label(Role::TextInput, "Address")
        .focus();
    settle(harness);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    settle(harness);
    assert!(
        !value(harness, "Address")
            .unwrap_or_default()
            .contains(TOKEN)
    );

    press(harness, "Connect");
    wait_until(harness, |harness| alert(harness).is_some());
    assert_eq!(
        alert(harness).as_deref(),
        Some("Noura couldn't reach the server. Check the address and your connection.")
    );
    assert!(rows(harness).is_empty(), "a failed test keeps nothing");
    press(harness, "Save anyway");
    wait_until(harness, |harness| !rows(harness).is_empty());
    settle(harness);
    assert_eq!(scene.system.credentials.secrets().len(), 1);
}

/// What the plugin does comes first, then the card with its permissions,
/// its version and Remove.
#[test]
fn a_page_shows_providers_tools_web_search_then_the_card() {
    for plugin in ["chat", "orbs"] {
        let Some(scene) = on_the_page(plugin, Draw::Test, LanguageChoice::En) else {
            return;
        };
        let top = |label: &str| {
            scene
                .harness
                .query_all_by_label(label)
                .map(|node| node.rect().top())
                .reduce(f32::max)
                .unwrap_or_else(|| panic!("{plugin} shows no {label}"))
        };
        let tops = ["Providers", GROUP, "Web search", "Permissions"].map(top);
        assert!(tops.is_sorted(), "{plugin}: {tops:?}");
    }
}

#[test]
fn an_orb_uses_the_servers_you_turn_on_in_its_panel() {
    let Some(mut scene) = on_the_page(app_core::ORBS_PLUGIN, Draw::Test, LanguageChoice::En) else {
        return;
    };
    let harness = &mut scene.harness;
    let app = harness.state_mut().app_mut();
    app.save_mcp_draft(
        &app_core::McpDraft {
            name: "Issues".to_owned(),
            address: "http://127.0.0.1:9/mcp".to_owned(),
            ..app_core::McpDraft::default()
        },
        app_core::McpSave::Untested,
    )
    .unwrap();
    wait_until(harness, |harness| !rows(harness).is_empty());
    let app = harness.state_mut().app_mut();
    app.end_mcp_saving();
    let orb = app.create_orb("Meetings").unwrap();
    app.close_settings();
    settle(harness);
    crate::suggested::open_orb_panel(harness, "Meetings");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Switch, "Issues")
            .is_some()
    });
    let switch = harness.get_by_role_and_label(Role::Switch, "Issues");
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::False));
    switch.click_accesskit();
    settle(harness);
    let shown = harness.state().app().orb_capabilities(&orb.id).unwrap();
    assert!(shown.connectors[0].on);
}

/// A server on this computer that refuses every call and says where to sign
/// in, and its address.
fn wants_a_sign_in() -> String {
    use std::io::{Read as _, Write as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let address = format!("{base}/mcp");
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut bytes = [0_u8; 8192];
            let read = stream.read(&mut bytes).unwrap_or(0);
            let head = String::from_utf8_lossy(&bytes[..read]).into_owned();
            let path = head.split(' ').nth(1).unwrap_or_default();
            let (status, body) = if path.contains("oauth-protected-resource") {
                (
                    200,
                    format!(r#"{{"resource":"{base}/mcp","authorization_servers":["{base}"]}}"#),
                )
            } else if path.contains("oauth-authorization-server") {
                (
                    200,
                    format!(
                        r#"{{"issuer":"{base}","authorization_endpoint":"{base}/authorize","token_endpoint":"{base}/token","registration_endpoint":"{base}/register","code_challenge_methods_supported":["S256"],"response_types_supported":["code"]}}"#
                    ),
                )
            } else if path == "/register" {
                (
                    200,
                    r#"{"client_id":"client-1","redirect_uris":[]}"#.to_owned(),
                )
            } else {
                (401, String::new())
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} \r\nWWW-Authenticate: Bearer\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    address
}

fn asks_to_sign_in(harness: &mut Ui) {
    type_in(harness, Role::TextInput, "Address", &wants_a_sign_in());
    type_in(harness, Role::TextInput, "Name", "Wiki");
    press(harness, "Connect");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Sign in")
            .is_some()
    });
}

#[test]
fn a_server_that_wants_a_sign_in_opens_the_browser() {
    let Some(mut scene) = on_the_page(app_core::ORBS_PLUGIN, Draw::Test, LanguageChoice::En) else {
        return;
    };
    let harness = &mut scene.harness;
    show_group(harness, GROUP);
    press(harness, "Connect tools");
    asks_to_sign_in(harness);
    assert_eq!(alert(harness), None, "nothing went wrong");
    press(harness, "Sign in");
    let system = scene.system.clone();
    wait_until(harness, |_| {
        system
            .calls()
            .iter()
            .any(|call| call.contains("/authorize?"))
    });
    assert!(
        harness
            .query_by_label("Finish signing in in your browser.")
            .is_some()
    );
    press(harness, "Cancel");
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Connect tools")
            .is_none()
    );
    assert!(harness.state().app().settings().is_some());
    assert!(harness.state().app().mcp_saving().is_none());
    assert!(rows(harness).is_empty());
}

#[test]
#[ignore = "draws Connected tools to PNG files, which needs a GPU"]
fn connected_tools_render_in_light_dark_and_french() {
    for (theme, language, name) in [
        (Theme::Light, LanguageChoice::En, "light"),
        (Theme::Dark, LanguageChoice::En, "dark"),
        (Theme::Light, LanguageChoice::Fr, "french"),
        (Theme::Dark, LanguageChoice::Es, "spanish"),
    ] {
        let how = Draw::Window { theme, gpu: true };
        let Some(mut scene) = on_the_page(app_core::ORBS_PLUGIN, how, language) else {
            return;
        };
        let folder = tempfile::tempdir().unwrap();
        let line = command(folder.path());
        let harness = &mut scene.harness;
        let lang = harness.state().app().lang();
        let group = lang.pick(
            GROUP,
            "Outils connectés (MCP)",
            "Herramientas conectadas (MCP)",
        );
        let connect = lang.pick(
            "Connect tools",
            "Connecter des outils",
            "Conectar herramientas",
        );
        let snap = |harness: &mut Ui, screen: &str| {
            crate::renders::leave(harness);
            let image = harness.render().expect("the window renders");
            write_png(&image, &format!("connected-tools-{screen}-{name}"));
        };
        harness
            .get_by_role_and_label(Role::Button, connect)
            .scroll_to_me();
        settle(harness);
        snap(harness, "empty");

        for (title, address, command) in [
            ("Issues", "", line.as_str()),
            ("Team wiki", "http://127.0.0.1:9/mcp", ""),
        ] {
            let app = harness.state_mut().app_mut();
            app.save_mcp_draft(
                &app_core::McpDraft {
                    name: title.to_owned(),
                    local: !command.is_empty(),
                    address: address.to_owned(),
                    command: command.to_owned(),
                    ..app_core::McpDraft::default()
                },
                app_core::McpSave::Untested,
            )
            .unwrap();
            wait_until(harness, |harness| {
                rows(harness).iter().any(|row| row.name == title)
            });
        }
        harness.state_mut().app_mut().end_mcp_saving();
        settle(harness);
        wait_until(harness, |harness| {
            rows(harness)
                .iter()
                .all(|row| matches!(row.state, Some(McpState::Working | McpState::Problem(_))))
        });
        press(harness, "Issues");
        show_group(harness, group);
        harness
            .get_by_role_and_label(Role::Button, connect)
            .scroll_to_me();
        settle(harness);
        snap(harness, "list");

        press(harness, connect);
        snap(harness, "add-address");
        pick(
            harness,
            lang.pick("On this computer", "Sur cet ordinateur", "En este equipo"),
        );
        let field = lang.pick("Command", "Commande", "Comando");
        type_in(
            harness,
            Role::TextInput,
            field,
            &format!("npx -y @example/files --token {TOKEN} ~/Notes"),
        );
        snap(harness, "add-program");
        pick(
            harness,
            lang.pick("Web address", "Adresse Web", "Dirección web"),
        );
        let field = lang.pick("Address", "Adresse", "Dirección");
        type_in(harness, Role::TextInput, field, "http://127.0.0.1:9/mcp");
        type_in(
            harness,
            Role::TextInput,
            lang.pick("Name", "Nom", "Nombre"),
            "Calendar",
        );
        press(
            harness,
            lang.pick("Add key", "Ajouter une clé", "Agregar clave"),
        );
        press(harness, lang.pick("Connect", "Connecter", "Conectar"));
        wait_until(harness, |harness| alert(harness).is_some());
        settle(harness);
        snap(harness, "error");
        if language == LanguageChoice::En {
            press(harness, "Cancel");
            press(harness, connect);
            asks_to_sign_in(harness);
            snap(harness, "sign-in");
        }
    }
}
