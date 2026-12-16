//! The run view's kernel half (ticket 13): one table of step words for
//! every surface, plugin manifest words, typed secrets hidden from the
//! expanded step, the Plan, Files and Sources a run leaves, and the same
//! view on a second engine.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::support::{
    FakeSystem, Fixture,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
    web::{FakeWeb, FakeWebClient},
};
use app_core::{App, PluginWords, RunAuthor, RunStepState, StepIcon, ThreadItem};
use plugin_host::ToolWord;
use serde_json::json;

fn words<'a>(plugin: &'a str, tool: &'a str, word: &'a ToolWord) -> PluginWords<'a> {
    PluginWords {
        plugin_name: plugin,
        tool,
        words: Some(word),
    }
}

#[test]
fn steps_use_kernel_words() {
    // Each row of ui.md's step table, in present and past tense.
    assert_eq!(
        app_core::copy::doing("noura__web_search", r#"{"query":"plants"}"#).as_deref(),
        Some("Searching the web")
    );
    assert_eq!(
        app_core::copy::done("noura__web_search", r#"{"query":"plants"}"#).as_deref(),
        Some("Searched the web for \u{201c}plants\u{201d}")
    );
    let fetch = r#"{"url":"https://www.twilio.com/pricing/"}"#;
    assert_eq!(
        app_core::copy::doing("noura__web_fetch", fetch).as_deref(),
        Some("Reading twilio.com/pricing")
    );
    assert_eq!(
        app_core::copy::done("noura__web_fetch", fetch).as_deref(),
        Some("Opened twilio.com/pricing")
    );
    assert_eq!(
        app_core::copy::doing("noura__browser_open", fetch).as_deref(),
        Some("Reading twilio.com/pricing")
    );
    assert_eq!(
        app_core::copy::done("noura__browser_open", fetch).as_deref(),
        Some("Opened twilio.com/pricing")
    );
    let read = r#"{"path":"Clients/Acme.md"}"#;
    assert_eq!(
        app_core::copy::doing("noura__read", read).as_deref(),
        Some("Reading Clients/Acme.md")
    );
    assert_eq!(
        app_core::copy::done("noura__read", read).as_deref(),
        Some("Read Clients/Acme.md")
    );
    let write = r#"{"path":"Notes/Plan.md","content":"x"}"#;
    assert_eq!(
        app_core::copy::doing("noura__write", write).as_deref(),
        Some("Writing Notes/Plan.md")
    );
    assert_eq!(
        app_core::copy::done_with(
            "noura__write",
            write,
            Some(r#"{"revision":"r","created":true}"#),
            None
        )
        .as_deref(),
        Some("Created Notes/Plan.md")
    );
    assert_eq!(
        app_core::copy::done_with(
            "noura__write",
            write,
            Some(r#"{"revision":"r","created":false}"#),
            None
        )
        .as_deref(),
        Some("Replaced Notes/Plan.md")
    );
    let edit = r#"{"path":"Notes/Acme.md","edits":[]}"#;
    assert_eq!(
        app_core::copy::doing("noura__edit", edit).as_deref(),
        Some("Editing Notes/Acme.md")
    );
    assert_eq!(
        app_core::copy::done("noura__edit", edit).as_deref(),
        Some("Edited Notes/Acme.md")
    );
    assert_eq!(
        app_core::copy::doing("noura__ask", r#"{"question":"Which?"}"#).as_deref(),
        Some("Waiting for you")
    );
    assert_eq!(
        app_core::copy::done("noura__ask", r#"{"question":"Which?"}"#).as_deref(),
        Some("Asked you")
    );
    let run = r#"{"command":"npm test"}"#;
    assert_eq!(
        app_core::copy::doing("noura__run", run).as_deref(),
        Some("Running `npm test`")
    );
    assert_eq!(
        app_core::copy::done("noura__run", run).as_deref(),
        Some("Ran `npm test`")
    );
    let click = r#"{"ref":"e2"}"#;
    assert_eq!(
        app_core::copy::browser_doing("noura__browser_click", click, Some("Subscribe")).as_deref(),
        Some("Clicking \u{201c}Subscribe\u{201d}")
    );
    assert_eq!(
        app_core::copy::browser_done("noura__browser_click", click, Some("Subscribe")).as_deref(),
        Some("Clicked \u{201c}Subscribe\u{201d}")
    );
    let typed = r#"{"ref":"e3","text":"hunter2"}"#;
    assert_eq!(
        app_core::copy::browser_doing("noura__browser_type", typed, Some("Password")).as_deref(),
        Some("Typing in \u{201c}Password\u{201d}")
    );
    assert_eq!(
        app_core::copy::browser_done("noura__browser_type", typed, Some("Password")).as_deref(),
        Some("Typed in \u{201c}Password\u{201d}")
    );
    // noura__plan writes no step; the Plan part shows it.
    assert_eq!(app_core::copy::doing("noura__plan", "{}"), None);
    assert_eq!(app_core::copy::done("noura__plan", "{}"), None);
    assert_eq!(
        app_core::copy::step_icon("noura__web_search"),
        StepIcon::Web
    );
    assert_eq!(app_core::copy::step_icon("noura__read"), StepIcon::Read);
    assert_eq!(app_core::copy::step_icon("noura__write"), StepIcon::Write);
    assert_eq!(app_core::copy::step_icon("noura__edit"), StepIcon::Edit);
    assert_eq!(app_core::copy::step_icon("noura__ask"), StepIcon::Ask);
    assert_eq!(app_core::copy::step_icon("noura__run"), StepIcon::Command);
    assert_eq!(
        app_core::copy::step_icon("noura__browser_click"),
        StepIcon::Browser
    );
}

#[test]
fn plugin_step_words() {
    let manifest = ToolWord {
        ask: Some("Send an email to {to}".to_owned()),
        doing: Some("Sending an email".to_owned()),
        done: Some("Sent an email".to_owned()),
    };
    let plugin = words("Mail", "send", &manifest);
    let arguments = r#"{"to":"anna@acme.co"}"#;
    assert_eq!(
        app_core::copy::doing_with("mail__send", arguments, Some(&plugin)).as_deref(),
        Some("Sending an email")
    );
    assert_eq!(
        app_core::copy::done_with("mail__send", arguments, None, Some(&plugin)).as_deref(),
        Some("Sent an email")
    );
    assert_eq!(
        app_core::copy::fill(manifest.ask.as_deref().unwrap(), arguments).as_deref(),
        Some("Send an email to anna@acme.co")
    );
    // A plugin tool without words reads as Noura's approvals name it.
    let bare = PluginWords {
        plugin_name: "Recipes",
        tool: "add_ingredient",
        words: None,
    };
    assert_eq!(
        app_core::copy::doing_with("recipes__add_ingredient", "{}", Some(&bare)).as_deref(),
        Some("Using Recipes: add ingredient")
    );
    assert_eq!(
        app_core::copy::done_with("recipes__add_ingredient", "{}", None, Some(&bare)).as_deref(),
        Some("Used Recipes: add ingredient")
    );
}

#[test]
fn typed_secrets_stay_hidden() {
    let typed = r#"{"ref":"e3","text":"hunter2"}"#;
    for word in [
        app_core::copy::browser_doing("noura__browser_type", typed, Some("Password")),
        app_core::copy::browser_done("noura__browser_type", typed, Some("Password")),
    ] {
        let word = word.unwrap();
        assert!(!word.contains("hunter2"), "{word}");
    }
    let (input, output) = app_core::step_detail(
        "noura__browser_type",
        typed,
        Some(r#"{"ok":true,"text":"hunter2"}"#),
    );
    assert!(!input.contains("hunter2"), "{input}");
    assert!(!output.unwrap().contains("hunter2"));
    // Another tool's text is not hidden.
    let (input, _) = app_core::step_detail(
        "noura__write",
        r#"{"path":"Notes/A.md","content":"hello"}"#,
        None,
    );
    assert!(input.contains("hello"));
}

fn orb_fixture() -> Fixture {
    let file = orbs::orb_file(
        MEETINGS,
        "tools:\n- noura__*\nwrites:\n- '*'\n",
        "You research and write.\n",
        "2026-11-01T10:00:00Z",
    );
    Fixture::new(&[
        (MEETINGS_FILE, &file),
        ("Notes/Seed.md", b"# Seed\n\nPlant in May.\n"),
    ])
}

#[test]
fn panel_parts() {
    let fixture = orb_fixture();
    let mut app = fixture.app_with(FakeSystem::new());
    let web = FakeWeb::new();
    app.set_web_client(Arc::new(FakeWebClient(web.clone())));
    let provider = Scripted::new(|request| {
        let results = request
            .messages
            .iter()
            .filter(|message| message.starts_with("tool: result"))
            .count();
        match results {
            0 => Reply::Call(
                "noura__plan".to_owned(),
                json!({"items":[
                    {"text":"Read the note","done":true},
                    {"text":"Check prices","done":false},
                    {"text":"Draft the reply","done":false}
                ]}),
            ),
            1 => Reply::Call(
                "noura__web_search".to_owned(),
                json!({"query":"tomato care"}),
            ),
            2 => Reply::Call(
                "noura__web_fetch".to_owned(),
                json!({"url":"https://garden.example.com/tomatoes"}),
            ),
            3 => Reply::Call(
                "noura__write".to_owned(),
                json!({"path":"Notes/Summary.md","content":"# Summary\n\nWater weekly.\n"}),
            ),
            _ => Reply::Text("Done.".to_owned()),
        }
    });
    app.set_ai_client(provider);
    app.save_ai_provider(crate::support::ai::provider(
        "Local", "ollama", "llama3", None,
    ))
    .unwrap();
    app.send_to_orb(MEETINGS, "Research it.").unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    let run = runs[0].id.clone();
    let view = app.read_run_view(&run).unwrap();
    assert_eq!(view.row.status_label, "Done");
    // Plan: 1 of 3, with Now on the first open item.
    assert_eq!(view.plan.len(), 3);
    assert!(matches!(view.plan[0].state, app_core::PlanState::Done));
    assert!(matches!(view.plan[1].state, app_core::PlanState::Now));
    assert!(matches!(view.plan[2].state, app_core::PlanState::Todo));
    assert!(view.plan_path.unwrap().ends_with("Plan.md"));
    // Files: the write, New, and Undo run can reverse it.
    assert_eq!(view.files.len(), 1);
    assert_eq!(view.files[0].path, "Notes/Summary.md");
    assert!(matches!(view.files[0].kind, app_core::ChangeKindView::New));
    assert!(view.can_undo);
    // Sources: the search's two pages, the fetched one once.
    assert_eq!(view.sources.len(), 2, "{:?}", view.sources);
    assert_eq!(view.sources.len(), view.row.sources as usize);
    assert!(
        view.sources
            .iter()
            .any(|source| source.title == "tomato care guide"
                && source.url == "https://garden.example.com/tomatoes"
                && source.host == "garden.example.com")
    );
    assert!(
        view.sources
            .iter()
            .any(|source| source.title == "Pruning" && source.host == "notes.example.com")
    );
    // The Thread has the steps in Noura's words; plan writes none.
    let steps: Vec<(String, RunStepState)> = view
        .thread
        .iter()
        .filter_map(|item| match item {
            ThreadItem::Step(step) => Some((step.words.clone(), step.state)),
            _ => None,
        })
        .collect();
    assert_eq!(steps.len(), 3, "{steps:?}");
    assert!(
        steps
            .iter()
            .any(|(words, _)| words == "Searched the web for \u{201c}tomato care\u{201d}")
    );
    assert!(
        steps
            .iter()
            .any(|(words, _)| words == "Opened garden.example.com/tomatoes")
    );
    assert!(
        steps
            .iter()
            .any(|(words, _)| words == "Created Notes/Summary.md")
    );
    assert!(view.thread.iter().any(|item| matches!(
        item,
        ThreadItem::Message(message) if message.author == RunAuthor::Orb && message.text.contains("Done.")
    )));
}

#[test]
fn streams_from_checkpoints() {
    let fixture = orb_fixture();
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let provider = Scripted::new(|request| {
        if request
            .messages
            .iter()
            .any(|message| message.starts_with("tool: result"))
        {
            Reply::Text("Done.".to_owned())
        } else {
            Reply::Call("noura__list_notes".to_owned(), json!({}))
        }
    });
    app.set_ai_client(provider);
    app.save_ai_provider(crate::support::ai::provider(
        "Local", "ollama", "llama3", None,
    ))
    .unwrap();
    let entered = Arc::new(AtomicBool::new(false));
    let released = Arc::new(AtomicBool::new(false));
    let entered_gate = entered.clone();
    let released_gate = released.clone();
    app.set_ai_tool_gate(Some(Arc::new(move |_tool: &str| {
        entered_gate.store(true, Ordering::SeqCst);
        while !released_gate.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    })));
    let started = app.send_to_orb(MEETINGS, "List the notes.").unwrap();
    let run = started.id.clone();
    // Wait until the first step's checkpoint has landed.
    crate::support::wait_until(&mut app, "the run reaches its tool", |app| {
        app.read_run_view(&run).is_ok_and(|view| {
            view.thread.iter().any(|item| {
                matches!(
                    item,
                    ThreadItem::Step(step)
                        if step.words == "Listing notes" && step.state == RunStepState::Running
                )
            })
        })
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !entered.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        entered.load(Ordering::SeqCst),
        "the gate runs on the tool call's thread"
    );

    released.store(true, Ordering::SeqCst);
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    let finished = app.read_run_view(&run).unwrap();
    assert_eq!(finished.row.status_label, "Done");
    assert!(finished.thread.iter().any(|item| {
        matches!(
            item,
            ThreadItem::Step(step)
                if step.words == "Listed notes" && step.state == RunStepState::Done
        )
    }));

    // A second engine on the same workspace sees the same view.
    let other_data = tempfile::tempdir().unwrap();
    let mut other = App::launch_with(other_data.path(), FakeSystem::new());
    other.open_folder(fixture.root.clone());
    crate::support::wait_until(&mut other, "the other engine opens", |app| {
        app.workspace().is_some()
    });
    let other_view = other.read_run_view(&run).unwrap();
    assert_eq!(other_view.row.status_label, "Done");
    assert!(other_view.thread.iter().any(|item| {
        matches!(
            item,
            ThreadItem::Step(step)
                if step.words == "Listed notes" && step.state == RunStepState::Done
        )
    }));
}
