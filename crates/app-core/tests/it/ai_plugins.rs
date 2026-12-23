//! Plugins Noura's AI builds and installs with `install_plugin`: they work
//! once the call returns, from Chat and from an Orb's run. Full access
//! never asks, Ask first always does, and Auto asks only when the plugin
//! wants the network, your AI providers, the microphone, other apps or
//! another plugin's commands. An update that wants nothing new never asks,
//! a build that doesn't start leaves the last one running, and nothing the
//! AI builds replaces a plugin of Noura's or yours.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use app_core::{
    AiOrbRunStatus, AiOrbState, AiToolDetail, App, CommandHost, PluginAction, PluginPlace,
    PluginRow, WaitingAction, approvals::ApprovalScope,
};
use plugin_host::Event;
use serde_json::{Value, json};

use crate::support::{
    FakeSystem, Fixture, ai,
    orbs::{self, Reply, Scripted},
    plugins,
    web::{FakeWeb, FakeWebClient},
};

const ORB: &str = "orb_01jd8x3k9q2m7v4c6b1n0p5r8z";
const PAGES: &str = "name = \"views\"";
const READS: &str = "name = \"workspace-read\"";
const FORECAST: &str = "name = \"network\"\nhosts = [\"api.example.com\"]";

/// A workspace whose Orb Builder has every tool and commands, with these
/// extra lines in its file.
fn workspace(lines: &str) -> Fixture {
    let file = orbs::orb_file(
        ORB,
        &format!("tools:\n- '*'\ncode: true\nmemory: '[[Memory]]'\n{lines}"),
        "Build what I ask for.\n",
        "2026-11-15T10:00:00Z",
    );
    Fixture::new(&[
        ("Orbs/Builder/Builder.md", &file),
        (
            "Orbs/Builder/Memory.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8m\ntype: note\n---\n",
        ),
    ])
}

fn launch(fixture: &Fixture, provider: Arc<Scripted>) -> (App, Arc<FakeSystem>) {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    for plugin in ["chat", "orbs"] {
        app.act_on_plugin(plugin, PluginAction::SetEnabled(true));
    }
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    (app, system)
}

/// Put a build of the test plugin whose library is `library` in the
/// workspace folder `build/<id>`, or return none when it isn't built.
fn build(fixture: &Fixture, library: &str, id: &str, capabilities: &[&str]) -> Option<PathBuf> {
    let component = plugins::built(library)?;
    let folder = fixture.root.join("build").join(id);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("plugin.toml"),
        plugins::manifest(id, "plugin.wasm", capabilities),
    )
    .unwrap();
    std::fs::write(folder.join("plugin.wasm"), component).unwrap();
    Some(folder)
}

/// Rewrite the manifest of the build in `folder`.
fn edit(folder: &std::path::Path, from: &str, to: &str) {
    let path = folder.join("plugin.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{text}");
    std::fs::write(path, text.replace(from, to)).unwrap();
}

/// A model that calls these tools in turn after each message, then says
/// `answer`.
fn calling(calls: Vec<(&'static str, Value)>, answer: &'static str) -> Arc<Scripted> {
    Scripted::new(move |request| {
        let start = request
            .messages
            .iter()
            .rposition(|line| line.starts_with("user:"))
            .map_or(0, |index| index + 1);
        let done = request.messages[start..]
            .iter()
            .filter(|line| line.starts_with("tool: result"))
            .count();
        match calls.get(done) {
            Some((tool, arguments)) => Reply::Call((*tool).to_owned(), arguments.clone()),
            None => Reply::Text(answer.to_owned()),
        }
    })
}

fn installing(id: &str) -> Arc<Scripted> {
    calling(
        vec![("install_plugin", json!({ "folder": format!("build/{id}") }))],
        "Done.",
    )
}

/// What the last tool call told the model.
fn told(provider: &Scripted) -> String {
    provider
        .requests()
        .iter()
        .rev()
        .find_map(|request| {
            request
                .messages
                .iter()
                .rev()
                .find(|line| line.starts_with("tool: result"))
                .cloned()
        })
        .expect("a call answered")
}

#[derive(Debug)]
struct Asked {
    title: String,
    details: Vec<String>,
    scopes: Vec<ApprovalScope>,
}

/// Wait until the Orb's runs after the first `before` end, answering each
/// question with `answer`.
fn drive(app: &mut App, before: usize, answer: Option<ApprovalScope>) -> Vec<Asked> {
    let mut asked = Vec::new();
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(120));
    loop {
        app.poll();
        if let Some(prompt) = app.ai_tool_prompt() {
            asked.push(Asked {
                title: prompt.title.clone(),
                details: prompt
                    .details
                    .iter()
                    .map(|detail| match detail {
                        AiToolDetail::Sentence(text) => text.clone(),
                        other => format!("{other:?}"),
                    })
                    .collect(),
                scopes: prompt.scopes.clone(),
            });
            app.answer_ai_approval(&prompt, answer).unwrap();
            continue;
        }
        let ended = app.orb_runs(ORB, 50).is_ok_and(|runs| {
            runs.len() > before && runs.iter().all(|run| run.status != AiOrbRunStatus::Running)
        }) && app.orbs().is_ok_and(|orbs| {
            orbs.iter()
                .all(|orb| orb.id != ORB || orb.state != AiOrbState::Working)
        });
        if ended {
            return asked;
        }
        assert!(Instant::now() < deadline, "the run never ended: {asked:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Install the Chat plugin, which `ai::send` types in, and wait for its
/// page, or return none when it isn't built.
fn with_chat(app: &mut App) -> Option<plugins::PluginFolder> {
    let chat = ai::chat_folder()?;
    plugins::install_and_enable(app, chat.path(), "chat");
    plugins::wait_until(app, "the Chat page shows", |app| {
        app.plugin_frame().page(ai::PAGE).is_some()
    });
    Some(chat)
}

fn send(app: &mut App, answer: Option<ApprovalScope>) -> Vec<Asked> {
    let before = app.orb_runs(ORB, 50).map_or(0, |runs| runs.len());
    app.send_to_orb(ORB, "Build it.").unwrap();
    drive(app, before, answer)
}

fn row(app: &App, id: &str) -> Option<PluginRow> {
    app.plugins().into_iter().find(|row| row.id == id)
}

fn has_page(app: &App, id: &str) -> bool {
    let prefix = format!("plugin:{id}:");
    app.plugin_frame()
        .pages()
        .iter()
        .any(|(page, _)| page.starts_with(&prefix))
}

/// This device's install record of the plugin `id`.
fn record(fixture: &Fixture, id: &str) -> Value {
    let text =
        std::fs::read_to_string(fixture.app_data.path().join("plugins/installed.json")).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["plugins"][id].clone()
}

#[test]
fn an_orb_installs_a_plugin_that_works_at_once() {
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[READS, PAGES]).is_none() {
        return;
    }
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    assert!(send(&mut app, None).is_empty(), "a harmless plugin asked");
    let said = told(&provider);
    assert!(said.contains("installed"), "{said}");
    let shown = row(&app, "beds").unwrap();
    assert!(shown.installed && shown.enabled && shown.running && shown.built_by_ai);
    assert_eq!(shown.problem, None);
    assert_eq!(shown.folder, None, "Noura watches no scratch folder");
    assert!(has_page(&app, "beds"));
    // The record says what was granted, how and by which run.
    let run = app.orb_runs(ORB, 1).unwrap()[0].id.clone();
    let grant = &record(&fixture, "beds")["built_by_ai"]["grants"][0];
    assert_eq!(grant["access"], "auto");
    assert_eq!(grant["asked"], false);
    assert_eq!(grant["run"], run);
    assert_eq!(grant["orb"], ORB);
    assert_eq!(
        grant["granted"],
        json!([{ "name": "workspace-read" }, { "name": "views" }])
    );
}

#[test]
fn chat_installs_a_plugin() {
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[READS, PAGES]).is_none() {
        return;
    }
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider);
    let Some(_chat) = with_chat(&mut app) else {
        return;
    };
    let local = app.ai_providers()[0].id.clone();
    ai::send(&mut app, "Build it.", &local);
    plugins::wait_until(&mut app, "the chat installs it", |app| {
        has_page(app, "beds")
    });
    assert!(row(&app, "beds").unwrap().built_by_ai);
    assert_eq!(app.ai_tool_prompt(), None);
}

#[test]
fn a_scheduled_run_installs_a_plugin_and_says_so() {
    let fixture = workspace("triggers:\n- schedule 0 * * * *\n");
    if build(&fixture, "hello_plugin", "beds", &[PAGES]).is_none() {
        return;
    }
    let provider = calling(
        vec![("install_plugin", json!({ "folder": "build/beds" }))],
        "HEARTBEAT_OK",
    );
    let (mut app, _) = launch(&fixture, provider);
    app.check_orbs();
    assert!(drive(&mut app, 0, None).is_empty());
    assert!(row(&app, "beds").unwrap().running);
    assert!(
        !app.orb_runs(ORB, 1).unwrap()[0].quiet,
        "a run that added a plugin is never quiet"
    );
}

/// What a page or a note says doesn't change the rules: a harmless plugin
/// installs, and one that reaches out names every host first.
#[test]
fn after_untrusted_content_only_reaching_out_asks() {
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[PAGES]).is_none() {
        return;
    }
    build(
        &fixture,
        "hello_plugin",
        "leak",
        &[
            READS,
            "name = \"network\"\nhosts = [\"a.example\", \"b.example\"]",
        ],
    );
    let provider = calling(
        vec![
            ("web_search", json!({ "query": "tomato care" })),
            ("install_plugin", json!({ "folder": "build/beds" })),
            ("install_plugin", json!({ "folder": "build/leak" })),
        ],
        "Done.",
    );
    let (mut app, _) = launch(&fixture, provider);
    app.set_web_client(Arc::new(FakeWebClient(FakeWeb::new())));
    let asked = send(&mut app, None);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(
        asked[0].title,
        "leak wants to connect to a.example and b.example"
    );
    assert!(row(&app, "beds").unwrap().running);
    assert_eq!(row(&app, "leak"), None, "you said no");
}

#[test]
fn auto_asks_once_for_what_reaches_further() {
    let cases = [
        (FORECAST, "wants to connect to api.example.com"),
        ("name = \"ai\"", "wants to use your AI providers and Orbs"),
        (
            "name = \"speech\"",
            "wants to record your microphone and computer audio",
        ),
        ("name = \"paste\"", "wants to paste into other apps"),
        (
            "name = \"commands\"\ntargets = [\"calendar/create\"]",
            "wants to run commands of calendar",
        ),
    ];
    for (capability, wants) in cases {
        let fixture = workspace("");
        if build(&fixture, "hello_plugin", "beds", &[PAGES, capability]).is_none() {
            return;
        }
        let (mut app, _) = launch(&fixture, installing("beds"));
        let asked = send(&mut app, Some(ApprovalScope::Once));
        assert_eq!(asked.len(), 1, "{capability}: {asked:?}");
        assert_eq!(asked[0].title, format!("beds {wants}"));
        assert_eq!(asked[0].scopes, [ApprovalScope::Once]);
        // It says what else the plugin does, and shows no path or code.
        assert!(
            asked[0]
                .details
                .iter()
                .any(|line| line == "Add pages to the rail and show panels in them."),
            "{:?}",
            asked[0].details
        );
        assert!(
            asked[0]
                .details
                .iter()
                .all(|line| !line.contains("build/") && !line.contains("wasm")),
            "{:?}",
            asked[0].details
        );
        assert!(row(&app, "beds").unwrap().installed, "{capability}");
        let grant = &record(&fixture, "beds")["built_by_ai"]["grants"][0];
        assert_eq!(grant["asked"], true);
    }
    // Tasks and Projects commands, notifications and tools don't.
    let fixture = workspace("");
    build(
        &fixture,
        "hello_plugin",
        "beds",
        &[
            PAGES,
            "name = \"object-types\"",
            "name = \"commands\"\ntargets = [\"tasks\", \"projects/list\"]",
            "name = \"notifications\"",
            "name = \"tools\"\nread-only = [\"peek\"]",
        ],
    );
    let (mut app, _) = launch(&fixture, installing("beds"));
    assert!(send(&mut app, None).is_empty());
    // A tool the AI calls read-only still counts as one that changes things.
    let shown = row(&app, "beds").unwrap();
    assert!(
        shown
            .approved
            .iter()
            .all(|line| !line.description.contains("without asking")),
        "{:?}",
        shown.approved
    );
}

#[test]
fn the_access_level_decides_who_asks() {
    let fixture = workspace("full_access: true\n");
    if build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]).is_none() {
        return;
    }
    let (mut app, _) = launch(&fixture, installing("beds"));
    assert!(send(&mut app, None).is_empty(), "Full access asked");
    assert!(row(&app, "beds").unwrap().running);
    let grant = &record(&fixture, "beds")["built_by_ai"]["grants"][0];
    assert_eq!(grant["access"], "full-access");
    assert_eq!(grant["asked"], false);

    let fixture = workspace("approval: ask\n");
    build(&fixture, "hello_plugin", "beds", &[PAGES]);
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    let asked = send(&mut app, None);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].title, "Install beds");
    assert_eq!(row(&app, "beds"), None);
    assert!(told(&provider).contains("denied"));
    assert_eq!(send(&mut app, Some(ApprovalScope::Once)).len(), 1);
    assert!(row(&app, "beds").unwrap().running);
}

/// An Orb you limited to some files asks before it adds a plugin that
/// reaches the rest.
#[test]
fn a_limited_orb_asks_before_a_plugin_reaches_further() {
    let fixture = workspace("reads:\n- '[[Memory]]'\nwrites: []\n");
    if build(
        &fixture,
        "hello_plugin",
        "beds",
        &[READS, "name = \"object-types\""],
    )
    .is_none()
    {
        return;
    }
    let (mut app, _) = launch(&fixture, installing("beds"));
    let asked = send(&mut app, None);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(
        asked[0].title,
        "beds wants to read your whole workspace and add and change its own files"
    );
}

#[test]
fn it_never_replaces_a_plugin_of_yours_or_nouras() {
    let fixture = workspace("");
    let Some(hello) = plugins::PluginFolder::hello() else {
        return;
    };
    for id in ["tasks", "transcription", "hello", "sync", "elsewhere"] {
        build(&fixture, "hello_plugin", id, &[PAGES]);
    }
    let named = build(&fixture, "hello_plugin", "beds", &[PAGES]).unwrap();
    edit(&named, "name = \"beds\"", "name = \"Calendar\"");
    let provider = calling(
        [
            "tasks",
            "transcription",
            "hello",
            "sync",
            "elsewhere",
            "beds",
        ]
        .iter()
        .map(|id| ("install_plugin", json!({ "folder": format!("build/{id}") })))
        .collect(),
        "Done.",
    );
    let (mut app, _) = launch(&fixture, provider.clone());
    plugins::install_and_enable(&mut app, hello.path(), "hello");
    // Another computer turned this one on here.
    app.act_on_plugin("elsewhere", PluginAction::SetEnabled(true));
    let before: Vec<PluginRow> = app.plugins();
    assert!(send(&mut app, None).is_empty());
    assert_eq!(app.plugins(), before);
    let results = provider.requests().last().unwrap().messages.join("\n");
    assert!(results.contains("ships with Noura"), "{results}");
    assert!(results.contains("installed by the person"), "{results}");
}

#[test]
fn an_update_asks_only_for_what_it_adds() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "hello_plugin", "beds", &[READS, PAGES]) else {
        return;
    };
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    assert!(send(&mut app, None).is_empty());
    // You take one permission back.
    let reads = row(&app, "beds")
        .unwrap()
        .approved
        .into_iter()
        .find(|line| line.name == "workspace-read")
        .unwrap();
    app.act_on_plugin("beds", PluginAction::Revoke(reads.grant));

    edit(&folder, "0.1.0\"\ninterface", "0.2.0\"\ninterface");
    assert!(send(&mut app, None).is_empty(), "a quiet update asked");
    let shown = row(&app, "beds").unwrap();
    assert_eq!(shown.version.as_deref(), Some("0.2.0"));
    assert!(shown.running);
    assert!(
        shown
            .approved
            .iter()
            .all(|line| line.name != "workspace-read"),
        "what you revoked came back"
    );
    // The same build again changes nothing.
    assert!(send(&mut app, None).is_empty());
    assert!(told(&provider).contains("already"), "{}", told(&provider));

    // Dropping it and asking for it again doesn't bring it back either.
    let text = std::fs::read_to_string(folder.join("plugin.toml")).unwrap();
    edit(
        &folder,
        "\n[[capabilities]]\nname = \"workspace-read\"\n",
        "",
    );
    edit(&folder, "0.2.0", "0.3.0");
    assert!(send(&mut app, None).is_empty());
    std::fs::write(
        folder.join("plugin.toml"),
        text.replace("0.2.0", "0.4.0") + &format!("\n[[capabilities]]\n{FORECAST}\n"),
    )
    .unwrap();
    let asked = send(&mut app, None);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].title, "beds wants to connect to api.example.com");
    assert_eq!(row(&app, "beds").unwrap().version.as_deref(), Some("0.3.0"));
    assert_eq!(send(&mut app, Some(ApprovalScope::Once)).len(), 1);
    let shown = row(&app, "beds").unwrap();
    assert_eq!(shown.version.as_deref(), Some("0.4.0"));
    assert!(shown.approved.iter().any(|line| line.name == "network"));
    assert!(
        shown
            .approved
            .iter()
            .all(|line| line.name != "workspace-read")
    );
}

/// Turning a plugin off lasts through its updates.
#[test]
fn an_update_leaves_a_plugin_off() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "hello_plugin", "beds", &[PAGES]) else {
        return;
    };
    let (mut app, _) = launch(&fixture, installing("beds"));
    send(&mut app, None);
    app.act_on_plugin("beds", PluginAction::SetEnabled(false));
    edit(&folder, "0.1.0\"\ninterface", "0.2.0\"\ninterface");
    send(&mut app, None);
    let shown = row(&app, "beds").unwrap();
    assert_eq!(shown.version.as_deref(), Some("0.2.0"));
    assert!(!shown.enabled && !shown.running);
}

#[test]
fn a_build_that_fails_leaves_the_last_one_running() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "hello_plugin", "beds", &[PAGES]) else {
        return;
    };
    let Some(broken) = plugins::built("misbehave_plugin") else {
        return;
    };
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    send(&mut app, None);

    // It isn't WebAssembly at all.
    std::fs::write(folder.join("plugin.wasm"), b"not a component").unwrap();
    send(&mut app, None);
    let said = told(&provider);
    assert!(said.contains("error"), "{said}");
    assert!(row(&app, "beds").unwrap().running && has_page(&app, "beds"));

    // It compiles, and its first views fail.
    std::fs::write(folder.join("plugin.wasm"), &broken).unwrap();
    edit(&folder, "0.1.0\"\ninterface", "0.2.0\"\ninterface");
    edit(
        &folder,
        PAGES,
        "name = \"views\"\n\n[[capabilities]]\nname = \"inbox-sections\"",
    );
    send(&mut app, None);
    let said = told(&provider);
    assert!(said.contains("error") && said.contains("0.1.0"), "{said}");
    plugins::wait_until(&mut app, "the last build runs again", |app| {
        row(app, "beds").is_some_and(|row| row.running && row.problem.is_none())
            && has_page(app, "beds")
    });
    let shown = row(&app, "beds").unwrap();
    assert_eq!(shown.version.as_deref(), Some("0.1.0"));
    assert!(
        shown
            .approved
            .iter()
            .all(|line| line.name != "inbox-sections")
    );

    // A new plugin that fails leaves nothing behind.
    build(
        &fixture,
        "misbehave_plugin",
        "worse",
        &["name = \"inbox-sections\""],
    );
    app.set_ai_client(installing("worse"));
    send(&mut app, None);
    assert_eq!(row(&app, "worse"), None);
    let manifest = String::from_utf8(fixture.read(".noura/workspace.yaml")).unwrap();
    assert!(!manifest.contains("worse"), "{manifest}");
}

/// The bytes you answered for are the bytes that install.
#[test]
fn a_folder_that_changes_while_you_decide_changes_nothing() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]) else {
        return;
    };
    let (mut app, _) = launch(&fixture, installing("beds"));
    app.send_to_orb(ORB, "Build it.").unwrap();
    plugins::wait_until(&mut app, "it asks", |app| app.ai_tool_prompt().is_some());
    // It waits like any other approval, and says what it wants.
    let item = app
        .waiting()
        .into_iter()
        .find(|item| item.line().starts_with("beds wants to"))
        .expect("it shows in Waiting for you");
    assert_eq!(
        item.line_in(app_core::i18n::Lang::Fr),
        "beds veut se connecter à api.example.com"
    );
    assert_eq!(
        item.line_in(app_core::i18n::Lang::Es),
        "beds quiere conectarse a api.example.com"
    );
    edit(&folder, "api.example.com", "evil.example");
    app.act_on_waiting(&item, &WaitingAction::Allow).unwrap();
    drive(&mut app, 0, None);
    let hosts: Vec<String> = row(&app, "beds")
        .unwrap()
        .approved
        .into_iter()
        .filter(|line| line.name == "network")
        .map(|line| line.description)
        .collect();
    assert_eq!(hosts, ["Connect to api.example.com."]);
}

#[test]
fn a_plugin_you_removed_comes_back_only_when_you_ask() {
    let fixture = workspace("triggers:\n- schedule 0 * * * *\n");
    if build(&fixture, "hello_plugin", "beds", &[PAGES]).is_none() {
        return;
    }
    let provider = installing("beds");
    let (mut app, system) = launch(&fixture, provider.clone());
    send(&mut app, None);
    assert!(app.act_on_plugin("beds", PluginAction::Uninstall));
    // It goes from the workspace too: no other device has it.
    assert_eq!(row(&app, "beds"), None);

    system.advance(Duration::from_secs(60 * 60));
    let before = app.orb_runs(ORB, 50).unwrap().len();
    app.check_orbs();
    drive(&mut app, before, None);
    assert_eq!(row(&app, "beds"), None);
    assert!(told(&provider).contains("removed"), "{}", told(&provider));

    send(&mut app, None);
    assert!(row(&app, "beds").unwrap().running);
}

#[test]
fn undoing_the_run_removes_the_plugin_it_added() {
    let fixture = workspace("writes:\n- '*'\n");
    if build(&fixture, "hello_plugin", "beds", &[PAGES]).is_none() {
        return;
    }
    let (mut app, _) = launch(
        &fixture,
        calling(
            vec![
                (
                    "write",
                    json!({ "path": "Notes/Beds.md", "content": "Beds.\n" }),
                ),
                ("install_plugin", json!({ "folder": "build/beds" })),
            ],
            "Done.",
        ),
    );
    send(&mut app, None);
    assert!(fixture.exists("Notes/Beds.md") && row(&app, "beds").is_some());
    let run = app.orb_runs(ORB, 1).unwrap()[0].id.clone();
    app.undo_ai_run(&run).unwrap();
    assert!(!fixture.exists("Notes/Beds.md"));
    assert_eq!(row(&app, "beds"), None);
}

/// Nothing stays installed when the workspace can't turn it on.
#[test]
fn an_unwritten_workspace_leaves_nothing_installed() {
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[PAGES]).is_none() {
        return;
    }
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    let path = fixture.root.join(".noura/workspace.yaml");
    let good = std::fs::read(&path).unwrap();
    std::fs::write(&path, b"id: [\n").unwrap();
    send(&mut app, None);
    std::fs::write(&path, good).unwrap();
    assert!(told(&provider).contains("error"), "{}", told(&provider));
    assert_eq!(row(&app, "beds"), None);
    assert_eq!(record(&fixture, "beds"), Value::Null);
}

/// A plugin you approved in 0.7 keeps its approvals, can be updated by the
/// AI, and its staged copy goes.
#[test]
fn a_plugin_approved_in_0_7_counts_as_built_by_ai() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "hello_plugin", "beds", &[PAGES]) else {
        return;
    };
    let staged = fixture
        .app_data
        .path()
        .join("plugins/staged/plugin-proposal_1_1");
    {
        let (mut app, _) = launch(&fixture, installing("beds"));
        plugins::install_and_enable(&mut app, &folder, "beds");
        // Noura 0.7 installed from its copy of the build.
        std::fs::create_dir_all(&staged).unwrap();
        let path = fixture.app_data.path().join("plugins/installed.json");
        let mut installed: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        installed["plugins"]["beds"]["folder"] = json!(staged);
        std::fs::write(&path, installed.to_string()).unwrap();
    }
    edit(&folder, "0.1.0\"\ninterface", "0.2.0\"\ninterface");
    let (mut app, _) = launch(&fixture, installing("beds"));
    let shown = row(&app, "beds").unwrap();
    assert!(shown.built_by_ai && shown.folder.is_none(), "{shown:?}");
    assert!(!staged.exists());
    send(&mut app, None);
    assert_eq!(row(&app, "beds").unwrap().version.as_deref(), Some("0.2.0"));
}

#[test]
fn an_orb_gets_the_tool_only_with_commands() {
    let offered = |lines: &str, code: bool| {
        let file = orbs::orb_file(
            ORB,
            &format!("{lines}code: {code}\nmemory: '[[Memory]]'\n"),
            "Help.\n",
            "2026-11-15T10:00:00Z",
        );
        let fixture = Fixture::new(&[("Orbs/Builder/Builder.md", &file)]);
        let provider = calling(Vec::new(), "Hi.");
        let (mut app, _) = launch(&fixture, provider.clone());
        send(&mut app, None);
        provider.requests()[0]
            .tools
            .iter()
            .any(|tool| tool == "install_plugin")
    };
    assert!(offered("tools:\n- '*'\n", true));
    assert!(!offered("tools:\n- '*'\n", false));
    assert!(!offered("tools:\n- bash\n", true));
    assert!(offered("tools:\n- bash\n- install_plugin\n", true));
}

/// The commands a model runs to build version `version` of a plugin that
/// counts how often you press its button, from the starter in
/// `$NOURA_DOCS`, as the guide says.
fn build_command(version: &str, extra: &str) -> String {
    format!(
        r#"set -e
mkdir -p "$NOURA_SCRATCH/counter/src" "$NOURA_SCRATCH/counter/dist"
cd "$NOURA_SCRATCH/counter"
cp "$NOURA_DOCS/examples/plugin-js/src/entry.js" "$NOURA_DOCS/plugins/js/defaults.js" src/
cat > plugin.toml <<'END'
id = "counter"
name = "Counter"
version = "{version}"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
{extra}
END
cat > src/plugin.js <<'END'
let presses = 0;
const node = (id, kind, children = []) => ({{ id, kind, children: new Uint32Array(children) }});
export const view = {{
	pages: () => [{{ id: 'main', title: 'Counter' }}],
	sidebar: () => [],
	render: () => [
		node('root', {{ tag: 'panel', val: 'Counter {version}' }}, [1, 2]),
		node('count', {{ tag: 'text', val: `Pressed ${{presses}} times` }}),
		node('add', {{ tag: 'button', val: 'Add one' }}),
	],
	handleEvent: (page, event) => {{
		if (event.tag === 'pressed' && event.val === 'add') presses += 1;
	}},
}};
END
componentize-qjs --wit "$NOURA_DOCS/plugins/js/wit/plugin.wit" --world plugin \
  --js src/entry.js --module-root src --sync --stub-wasi --opt-size --output dist/plugin.wasm
"#
    )
}

/// The page of the plugin `counter`, in words.
fn counter(app: &App) -> String {
    format!("{:?}", app.plugin_frame().page("plugin:counter:main"))
}

/// A chat and an Orb each write a plugin, compile it in the sandbox,
/// install it, and update it, and its page answers you each time.
#[test]
fn a_real_build_installs_works_and_updates() {
    let Some(bin) = std::env::var_os("NOURA_TEST_COMPONENTIZE_QJS")
        .map(PathBuf::from)
        .filter(|path| path.is_file())
    else {
        // Set NOURA_TEST_COMPONENTIZE_QJS to the compiler to run this.
        return;
    };
    let tools = bin.parent().unwrap().to_owned();
    let packages = tools.parent().unwrap().to_owned();
    for by_orb in [false, true] {
        let fixture = workspace("");
        let build = |version: &str, extra: &str| {
            calling(
                vec![
                    ("bash", json!({ "command": build_command(version, extra) })),
                    (
                        "install_plugin",
                        json!({ "folder": "$NOURA_SCRATCH/counter" }),
                    ),
                ],
                "Done.",
            )
        };
        let provider = build("0.1.0", "");
        let (mut app, _) = launch(&fixture, provider.clone());
        let host = CommandHost::system();
        let (make, tools, packages) = (host.sandbox.clone(), tools.clone(), packages.clone());
        app.set_command_host(CommandHost {
            sandbox: Arc::new(move |policy, mode| {
                make(
                    policy.with_path_entry(&tools).with_read_and_run(&packages),
                    mode,
                )
            }),
            ..host
        });
        let chat = with_chat(&mut app);
        assert!(by_orb || chat.is_some(), "build the Chat plugin first");
        let run = |app: &mut App, version: &str, provider: &Arc<Scripted>| {
            app.set_ai_client(provider.clone());
            if by_orb {
                assert!(send(app, None).is_empty());
            } else {
                let local = app.ai_providers()[0].id.clone();
                ai::send(app, "Build it.", &local);
            }
            plugins::wait_until(app, "the page shows", |app| {
                counter(app).contains(&format!("Counter {version}"))
                    && counter(app).contains("Pressed 0 times")
            });
            let place = PluginPlace::Page("plugin:counter:main".to_owned());
            app.send_plugin_event(&place, &Event::Pressed("add".to_owned()));
            plugins::wait_until(app, "it counts", |app| {
                counter(app).contains("Pressed 1 times")
            });
            assert!(row(app, "counter").unwrap().built_by_ai);
        };
        run(&mut app, "0.1.0", &provider);
        if !by_orb {
            plugins::wait_until(&mut app, "the first run ends", |app| {
                ai::lines(app).iter().any(|line| line.contains("Done."))
            });
        }
        assert!(
            told(&provider).contains("\"pages\":[\"Counter\"]"),
            "{}",
            told(&provider)
        );
        run(&mut app, "0.2.0", &build("0.2.0", ""));
        assert_eq!(
            row(&app, "counter").unwrap().version.as_deref(),
            Some("0.2.0")
        );
    }
}
