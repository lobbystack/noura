//! One loop for every run (ADR 0010). A plain chat's answer is a run of
//! the default Orb: the AI plugin sends one request and Noura runs every
//! call, web and workspace alike, writing a run record beside the chat.
//! Each effect lands on disk before the next, so an Orb's run stopped at
//! any point, as a quit stops it, finishes after the next launch without
//! running any call twice. Calls that only read run side by side; calls
//! that change something keep the model's order.

use crate::support;
use std::{
    future::Future,
    path::Path,
    pin::Pin,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use app_core::{AiOrbRunStatus, AiRunStop, App};
use local_core::{
    AiProviderEventStream, AiProviderStreamEvent, AiStopReason, AiStreamer, AiToolCall,
    ResolvedAiStreamRequest,
};
use serde_json::{Value, json};
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
    orbs::{self, MEETINGS, MEMORY_FILE},
    plugins,
    web::{FakeWeb, FakeWebClient, WebCall},
};

fn fixture_with(files: &[(String, Vec<u8>)]) -> Fixture {
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    Fixture::new(&files)
}

/// The app on `fixture`, talking to `provider` through the provider Local.
fn app_with(fixture: &Fixture, provider: Arc<dyn AiStreamer>) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    app
}

/// What a scripted model answers: text, or calls to tools.
enum Says {
    Text(&'static str),
    Calls(Vec<(&'static str, Value)>),
}

type Script = dyn Fn(usize) -> Says + Send + Sync;

/// A model that answers at once, by how many tool results the request
/// carries, as `script` says. Call IDs never repeat, across instances too.
struct Scripted {
    script: Box<Script>,
    requests: Mutex<Vec<Vec<String>>>,
}

static CALLS: AtomicUsize = AtomicUsize::new(0);

impl Scripted {
    fn new(script: impl Fn(usize) -> Says + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            script: Box::new(script),
            requests: Mutex::new(Vec::new()),
        })
    }

    /// Each request's messages, as `role: text` lines.
    fn requests(&self) -> Vec<Vec<String>> {
        self.requests.lock().unwrap().clone()
    }
}

impl AiStreamer for Scripted {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = local_core::Result<AiProviderEventStream>> + Send + '_>> {
        let lines: Vec<String> = request
            .messages
            .iter()
            .filter(|message| message.role != "system")
            .map(ai::message_line)
            .collect();
        let results = lines
            .iter()
            .filter(|line| line.starts_with("tool: result"))
            .count();
        self.requests.lock().unwrap().push(lines);
        let (text, calls) = match (self.script)(results) {
            Says::Text(text) => (text.to_owned(), Vec::new()),
            Says::Calls(calls) => (
                String::new(),
                calls
                    .into_iter()
                    .map(|(name, arguments)| AiToolCall {
                        call_id: format!("call_{}", CALLS.fetch_add(1, Ordering::SeqCst)),
                        name: name.to_owned(),
                        arguments,
                    })
                    .collect(),
            ),
        };
        let mut events = Vec::new();
        if !text.is_empty() {
            events.push(Ok(AiProviderStreamEvent::TextDelta(text)));
        }
        events.push(Ok(AiProviderStreamEvent::Completed {
            usage: None,
            stop_reason: Some(AiStopReason::Completed { raw: "stop".into() }),
            tool_calls: calls,
        }));
        Box::pin(async move {
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

/// The run record files under `folder`, by path, with their text.
fn records(root: &Path, folder: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    walk(&root.join(folder), root, &mut found);
    found.retain(|(path, _)| path.contains("/Runs/"));
    found.sort();
    found
}

fn walk(folder: &Path, root: &Path, found: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, root, found);
        } else {
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            found.push((relative, std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

/// The chat's tool results for the tool `tool`.
fn results_of(root: &Path, tool: &str) -> Vec<String> {
    ai::message_files(root)
        .into_iter()
        .filter(|text| {
            ai::frontmatter(text, "kind").as_deref() == Some("tool-result")
                && ai::frontmatter(text, "tool_name").as_deref() == Some(tool)
        })
        .collect()
}

/// The memory lines that say `line`.
fn remembered(fixture: &Fixture, line: &str) -> usize {
    String::from_utf8(fixture.read(MEMORY_FILE))
        .unwrap()
        .lines()
        .filter(|known| *known == format!("- {line}"))
        .count()
}

#[test]
fn a_plain_chat_runs_as_a_default_orb_run() {
    let fixture = Fixture::new(&[("Notes/Garden.md", b"Tomatoes.\n")]);
    let mut app = fixture.app_with(FakeSystem::new());
    let provider = FakeProvider::new();
    let Some(_plugin) = ai::with_ai(&mut app, &provider) else {
        return;
    };
    let id = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    support::settle(&mut app);

    ai::send(&mut app, "What's in my notes?", &id);
    for index in 0..3 {
        ai::wait_until(&mut app, &format!("request {index} leaves"), |_| {
            provider.requests().len() > index
        });
        provider.call_tools(
            index,
            vec![AiToolCall {
                call_id: format!("call_{index}"),
                name: "list".into(),
                arguments: json!({ "folder": "Notes" }),
            }],
        );
    }
    ai::wait_until(&mut app, "request 3 leaves", |_| {
        provider.requests().len() > 3
    });
    provider.say(3, "One note: Garden.");
    provider.finish(3);
    ai::wait_until(&mut app, "the answer ends", |app| {
        ai::lines(app).contains(&"md: One note: Garden.".to_owned())
            && !ai::buttons(app).contains(&"Stop".to_owned())
    });

    // The plugin sent one request: Noura ran every call and asked again.
    assert_eq!(app.ai_plugin_starts("chat"), ["send-along"]);
    assert_eq!(provider.requests().len(), 4);
    assert_eq!(results_of(&fixture.root, "list").len(), 3);
    // The run's record sits beside the chat, as the default Orb's.
    let records = records(&fixture.root, "Chats");
    assert_eq!(records.len(), 1, "{records:?}");
    let (path, record) = &records[0];
    assert!(path.starts_with("Chats/"), "{path}");
    let (_, after_runs) = path
        .split_once("/Runs/")
        .unwrap_or_else(|| panic!("{path}"));
    let (day, file) = after_runs
        .split_once('/')
        .unwrap_or_else(|| panic!("{path}"));
    assert!(
        matches!(
            day.as_bytes(),
            [y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2]
                if [y1, y2, y3, y4, m1, m2, d1, d2]
                    .into_iter()
                    .all(u8::is_ascii_digit)
        ) && day.parse::<jiff::civil::Date>().is_ok(),
        "{path}"
    );
    assert!(file.starts_with("orb-run_"), "{path}");
    for (key, value) in [
        ("orb_id", workspace_format::orb::DEFAULT_ORB_ID),
        ("status", "succeeded"),
        ("step", "4"),
        ("tool_calls", "3"),
        ("executor", "null"),
    ] {
        assert_eq!(
            ai::frontmatter(record, key).as_deref(),
            Some(value),
            "{key}: {record}"
        );
    }
}

/// A model that makes the same call forever still answers, long before the
/// budget ends: it hears that it repeats itself, then that no more calls
/// run, and the ones it makes after that don't.
#[test]
fn a_run_that_goes_in_circles_ends_with_an_answer() {
    let fixture = Fixture::new(&[("Notes/Garden.md", b"Tomatoes.\n")]);
    let mut app = fixture.app_with(FakeSystem::new());
    let Some(_plugin) = ai::with_ai(&mut app, &FakeProvider::new()) else {
        return;
    };
    let provider = Scripted::new(|_| Says::Calls(vec![("list", json!({ "folder": "Notes" }))]));
    app.set_ai_client(provider.clone());
    let id = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    support::settle(&mut app);

    ai::send(&mut app, "What's in my notes?", &id);
    ai::wait_until(&mut app, "the answer ends", |app| {
        ai::lines(app)
            .iter()
            .any(|line| line.contains("I kept getting the same result"))
            && !ai::buttons(app).contains(&"Stop".to_owned())
    });
    assert_eq!(results_of(&fixture.root, "list").len(), 6);
    let requests = provider.requests();
    assert_eq!(requests.len(), 7);
    let heard = |request: usize, words: &str| requests[request].last().unwrap().contains(words);
    assert!(!heard(2, "<notice>"), "{:?}", requests[2]);
    assert!(heard(3, "Making it again won't tell you more"));
    assert!(heard(6, "no more calls run"));
    // What the model hears stays out of the chat's files.
    let files = ai::message_files(&fixture.root);
    assert!(files.iter().all(|text| !text.contains("<notice>")));
    let record = &records(&fixture.root, "Chats")[0].1;
    assert_eq!(
        ai::frontmatter(record, "status").as_deref(),
        Some("succeeded")
    );
}

/// After you delete a note the chat wrote, the next message can have it
/// made again under the same name. Within one run it can't, nor over a
/// file you put there since.
#[test]
fn a_note_you_deleted_can_be_written_again_when_you_ask() {
    const PATH: &str = "Notes/List.md";
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(FakeSystem::new());
    let Some(_plugin) = ai::with_ai(&mut app, &FakeProvider::new()) else {
        return;
    };
    let note = fixture.root.join(PATH);
    let gone = note.clone();
    let write = |text: &str| Says::Calls(vec![("write", json!({ "path": PATH, "content": text }))]);
    // Each message takes a few requests, the last of them for the answer.
    let asked = AtomicUsize::new(0);
    app.set_ai_client(Scripted::new(move |_| {
        match asked.fetch_add(1, Ordering::SeqCst) {
            0 => write("First.\n"),
            1 => {
                // You delete it while the run still works.
                std::fs::remove_file(&gone).unwrap();
                write("Back.\n")
            }
            3 => write("Second.\n"),
            5 => {
                // You delete it, and write your own.
                std::fs::write(&gone, "Yours.\n").unwrap();
                write("Third.\n")
            }
            _ => Says::Text("Done."),
        }
    }));
    let id = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    support::settle(&mut app);

    let mut ask = |text: &str, results: usize| {
        ai::send(&mut app, text, &id);
        ai::wait_until(&mut app, "the answer ends", |app| {
            results_of(&fixture.root, "write").len() == results
                && !ai::buttons(app).contains(&"Stop".to_owned())
        });
    };
    ask("Make a list.", 2);
    assert!(!note.exists(), "a run can't bring back what went meanwhile");
    ask("Make it again.", 3);
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "Second.\n");
    std::fs::remove_file(&note).unwrap();
    ask("And again.", 4);
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "Yours.\n");
}

#[test]
fn a_plain_chat_mixes_web_and_workspace_tools() {
    let fixture = Fixture::new(&[("Notes/Garden.md", b"Stake the tomatoes.\n")]);
    let mut app = fixture.app_with(FakeSystem::new());
    let provider = FakeProvider::new();
    let web = FakeWeb::new();
    app.set_web_client(Arc::new(FakeWebClient(web.clone())));
    let Some(_plugin) = ai::with_ai(&mut app, &provider) else {
        return;
    };
    let id = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    support::settle(&mut app);

    ai::send(&mut app, "Compare my notes with the web", &id);
    ai::wait_until(&mut app, "the request leaves", |_| {
        provider.requests().len() == 1
    });
    provider.call_tools(
        0,
        vec![
            AiToolCall {
                call_id: "call_1".into(),
                name: "web_search".into(),
                arguments: json!({ "query": "tomato care" }),
            },
            AiToolCall {
                call_id: "call_2".into(),
                name: "read".into(),
                arguments: json!({ "link": "Garden" }),
            },
        ],
    );
    ai::wait_until(&mut app, "the answer goes on", |_| {
        provider.requests().len() == 2
    });

    let search = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert!(search["results"].is_array(), "{search}");
    let read = ai::tool_result(&mut app, &fixture.root, "call_2");
    assert_eq!(read["body"], "Stake the tomatoes.\n", "{read}");
    assert_eq!(web.calls(), [WebCall::Search("tomato care".into())]);
    assert_eq!(app.ai_tool_prompt(), None, "neither call asks");
    provider.say(1, "Both agree.");
    provider.finish(1);
    ai::wait_until(&mut app, "the answer ends", |app| {
        ai::lines(app).contains(&"md: Both agree.".to_owned())
    });
    assert_eq!(app.ai_plugin_starts("chat"), ["send-along"]);
}

/// The Meetings Orb, which reads and edits its memory, then reads it again.
fn remembers_then_reads() -> Arc<Scripted> {
    Scripted::new(|results| match results {
        0 => Says::Calls(vec![("read", json!({ "path": MEMORY_FILE }))]),
        1 => Says::Calls(vec![(
            "edit",
            json!({
                "path": MEMORY_FILE,
                "edits": [{ "oldText": "- Ada owns the deck.", "newText": "- Ada owns the deck.\n- Ada prefers Fridays." }]
            }),
        )]),
        2 => Says::Calls(vec![("read", json!({ "link": "Memory" }))]),
        _ => Says::Text("Noted."),
    })
}

/// Wait until a test stop stopped a run.
fn wait_for_stop(app: &mut App) {
    plugins::wait_until(app, "the run stops", |app| app.ai_runs_stopped() > 0);
    // Let the stopped run's threads notice.
    std::thread::sleep(Duration::from_millis(150));
}

#[test]
fn a_run_resumes_from_its_last_checkpoint() {
    // A full run carries out eight effects: a request, the first read, a
    // request, the memory edit, a request, the second read, a request,
    // and its end. Stop it after each of the first seven in turn.
    for stop in 1..=7 {
        let fixture = fixture_with(&orbs::meetings(
            &["edit", "read"],
            &[],
            "2026-11-01T10:00:00Z",
        ));
        {
            let mut app = app_with(&fixture, remembers_then_reads());
            app.stop_ai_runs_at(Some(AiRunStop::AfterEffects(stop)));
            app.send_to_orb(MEETINGS, "Remember Ada's day.").unwrap();
            wait_for_stop(&mut app);
            app.close_window();
        }

        let mut app = app_with(&fixture, remembers_then_reads());
        app.check_orbs();
        let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

        assert_eq!(runs.len(), 1, "after effect {stop}: {runs:?}");
        assert_eq!(
            runs[0].status,
            AiOrbRunStatus::Succeeded,
            "after effect {stop}: {runs:?}"
        );
        assert_eq!(
            remembered(&fixture, "Ada prefers Fridays."),
            1,
            "after effect {stop}"
        );
        assert_eq!(
            results_of(&fixture.root, "edit").len(),
            1,
            "after effect {stop}"
        );
        assert_eq!(
            results_of(&fixture.root, "read").len(),
            2,
            "after effect {stop}"
        );
        let user = ai::message_files(&fixture.root)
            .into_iter()
            .filter(|text| ai::frontmatter(text, "kind").as_deref() == Some("user"))
            .count();
        assert_eq!(user, 1, "after effect {stop}");
    }
}

#[test]
fn a_finished_write_is_not_repeated_on_resume() {
    let mut files = orbs::meetings(&["write"], &[], "2026-11-01T10:00:00Z");
    files[0].1 = orbs::orb_file(
        MEETINGS,
        "tools:\n- write\nwrites:\n- '*'\nmemory: '[[Memory]]'\n",
        "You turn meetings into follow-ups.\n",
        "2026-11-01T10:00:00Z",
    );
    let fixture = fixture_with(&files);
    let writes_note = || {
        Scripted::new(|results| match results {
            0 => Says::Calls(vec![(
                "write",
                json!({
                    "path": "Notes/Ada.md",
                    "content": "Ada prefers Fridays.\n"
                }),
            )]),
            _ => Says::Text("Noted."),
        })
    };
    {
        let mut app = app_with(&fixture, writes_note());
        app.stop_ai_runs_at(Some(AiRunStop::BeforeResult));
        app.send_to_orb(MEETINGS, "Note Ada's day.").unwrap();
        wait_for_stop(&mut app);
        app.close_window();
    }
    // The file is on disk and the call's key in the record, but the
    // result never reached the chat.
    assert_eq!(
        String::from_utf8(fixture.read("Notes/Ada.md")).unwrap(),
        "Ada prefers Fridays.\n"
    );
    assert!(results_of(&fixture.root, "write").is_empty());
    let record = &orbs::run_files(&fixture.root)[0].1;
    let key = record
        .lines()
        .find(|line| line.starts_with("- `write` · completed · key "))
        .unwrap_or_else(|| panic!("{record}"))
        .rsplit(' ')
        .next()
        .unwrap()
        .to_owned();

    let mut app = app_with(&fixture, writes_note());
    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded, "{runs:?}");
    assert_eq!(
        String::from_utf8(fixture.read("Notes/Ada.md")).unwrap(),
        "Ada prefers Fridays.\n"
    );
    let results = results_of(&fixture.root, "write");
    assert_eq!(results.len(), 1);
    assert!(
        ai::body(&results[0]).contains("\"done\":true"),
        "{results:?}"
    );
    // The key names the run, the step and the call.
    let run = runs[0].id.clone();
    let call = ai::frontmatter(&results[0], "tool_call_id").unwrap();
    assert_eq!(key, workspace_format::orb::call_key(&run, 1, &call));
}

#[test]
fn an_outbound_call_is_never_repeated() {
    let fixture = fixture_with(&orbs::meetings(&["web_fetch"], &[], "2026-11-01T10:00:00Z"));
    let reads = || {
        Scripted::new(|results| match results {
            0 => Says::Calls(vec![(
                "web_fetch",
                json!({ "url": "https://garden.example.com/tomatoes" }),
            )]),
            _ => Says::Text("Read it."),
        })
    };
    let first = FakeWeb::new();
    {
        let mut app = app_with(&fixture, reads());
        app.set_web_client(Arc::new(FakeWebClient(first.clone())));
        app.stop_ai_runs_at(Some(AiRunStop::AfterTool));
        app.send_to_orb(MEETINGS, "Read the tomato page.").unwrap();
        wait_for_stop(&mut app);
        app.close_window();
    }
    assert_eq!(first.calls().len(), 1);

    let again = FakeWeb::new();
    let provider = reads();
    let mut app = app_with(&fixture, provider.clone());
    app.set_web_client(Arc::new(FakeWebClient(again.clone())));
    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert_eq!(runs[0].status, AiOrbRunStatus::Interrupted, "{runs:?}");
    assert_eq!(runs[0].error_code.as_deref(), Some("orb_interrupted"));
    assert!(again.calls().is_empty(), "the page isn't read again");
    std::thread::sleep(Duration::from_millis(100));
    assert!(provider.requests().is_empty(), "nothing asks again");
}

/// How many gated calls waited at once, at most, and the tools in the
/// order they reached the gate. Each call waits until `meet` calls wait
/// together, or a moment passes.
#[derive(Default)]
struct Gate {
    state: Mutex<(usize, usize, Vec<String>)>,
    met: Condvar,
}

impl Gate {
    fn hold(&self, tool: &str, meet: usize) {
        let mut state = self.state.lock().unwrap();
        state.0 += 1;
        state.1 = state.1.max(state.0);
        state.2.push(tool.to_owned());
        self.met.notify_all();
        let (mut state, _) = self
            .met
            .wait_timeout_while(state, Duration::from_millis(500), |state| state.0 < meet)
            .unwrap();
        state.0 -= 1;
    }
}

#[test]
fn read_only_calls_run_in_parallel() {
    let fixture = fixture_with(&orbs::meetings(&["read"], &[], "2026-11-01T10:00:00Z"));
    let provider = Scripted::new(|results| match results {
        0 => Says::Calls(
            (0..6)
                .map(|_| ("read", json!({ "link": "Memory" })))
                .collect(),
        ),
        _ => Says::Text("Read."),
    });
    let mut app = app_with(&fixture, provider);
    let gate = Arc::new(Gate::default());
    let held = gate.clone();
    app.set_ai_tool_gate(Some(Arc::new(move |tool: &str| held.hold(tool, 4))));

    app.send_to_orb(MEETINGS, "Read your memory six times.")
        .unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded, "{runs:?}");
    let state = gate.state.lock().unwrap();
    assert_eq!(state.1, 4, "four reads met at the gate");
    assert_eq!(state.2.len(), 6);
}

#[test]
fn changing_calls_keep_their_order() {
    let mut files = orbs::meetings(&["read", "write"], &[], "2026-11-01T10:00:00Z");
    files[0].1 = orbs::orb_file(
        MEETINGS,
        "tools:\n- read\n- write\nwrites:\n- '*'\nmemory: '[[Memory]]'\n",
        "You turn meetings into follow-ups.\n",
        "2026-11-01T10:00:00Z",
    );
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|results| match results {
        0 => Says::Calls(vec![
            ("read", json!({ "link": "Memory" })),
            (
                "write",
                json!({ "path": "Notes/First.md", "content": "First.\n" }),
            ),
            ("read", json!({ "link": "Memory" })),
            ("read", json!({ "link": "Memory" })),
            (
                "write",
                json!({ "path": "Notes/Second.md", "content": "Second.\n" }),
            ),
        ]),
        _ => Says::Text("Done."),
    });
    let mut app = app_with(&fixture, provider);
    let gate = Arc::new(Gate::default());
    let held = gate.clone();
    // Two reads in a row may meet; a change meets nothing.
    app.set_ai_tool_gate(Some(Arc::new(move |tool: &str| held.hold(tool, 2))));

    app.send_to_orb(MEETINGS, "Write two notes.").unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded, "{runs:?}");
    let state = gate.state.lock().unwrap();
    assert_eq!(state.2, ["read", "write", "read", "read", "write"]);
    assert_eq!(state.1, 2, "only the two reads between the changes met");
    assert!(fixture.exists("Notes/First.md"));
    assert!(fixture.exists("Notes/Second.md"));
}

#[test]
fn a_trigger_key_gives_one_run_id() {
    let fixture = fixture_with(&orbs::meetings(
        &[],
        &["schedule 30 8 * * 1-5"],
        "2026-11-16T06:00:00Z",
    ));
    let provider = Scripted::new(|_| Says::Text("HEARTBEAT_OK"));
    let system = FakeSystem::new();
    // Wednesday 18 November 2026, 13:00 in Toronto: the 8:30 went by.
    system.set_clock("2026-11-18T18:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();

    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    let (path, _) = &orbs::run_files(&fixture.root)[0];
    let trigger = workspace_format::orb::Trigger::parse("schedule 30 8 * * 1-5").unwrap();
    let key = workspace_format::orb::trigger_key(MEETINGS, &trigger, "2026-11-18T13:30:00Z");
    assert_eq!(runs[0].id, app_core::trigger_run_id(&key));
    assert!(path.ends_with(&format!("/{}.md", runs[0].id)), "{path}");
    // Another device that fires the same key names the same run.
    assert_eq!(
        app_core::trigger_run_id(&key),
        workspace_format::orb::trigger_run_id(&key)
    );
}

/// A plain chat with the Tasks plugin and the AI plugin on, and Ask before
/// the AI changes your workspace off, so its calls run without asking.
struct PlainChat {
    app: App,
    provider: Arc<FakeProvider>,
    id: String,
    fixture: Fixture,
    _plugins: (plugins::PluginFolder, plugins::PluginFolder),
}

impl PlainChat {
    fn new() -> Option<Self> {
        let fixture = Fixture::new(&[]);
        let mut app = fixture.app_with(FakeSystem::new());
        let component = plugins::built("tasks_plugin")?;
        let tasks =
            plugins::PluginFolder::new(support::tasks::MANIFEST, "tasks_plugin.wasm", &component);
        plugins::install_and_enable(&mut app, tasks.path(), "tasks");
        let provider = FakeProvider::new();
        let chat = ai::with_ai(&mut app, &provider)?;
        let id = app
            .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
        app.set_ai_asks_before_changes(false).unwrap();
        support::settle(&mut app);
        Some(Self {
            app,
            provider,
            id,
            fixture,
            _plugins: (tasks, chat),
        })
    }

    /// Close the app and launch it again on the same app data, talking to
    /// a new provider.
    fn relaunch(&mut self) {
        self.app.close_window();
        self.provider = FakeProvider::new();
        let mut app = self.fixture.app_with(FakeSystem::new());
        app.set_ai_client(self.provider.clone());
        drop(std::mem::replace(&mut self.app, app));
    }

    fn tasks(&self) -> usize {
        std::fs::read_dir(self.fixture.root.join("Tasks"))
            .into_iter()
            .flatten()
            .count()
    }

    fn record(&self) -> String {
        let records = records(&self.fixture.root, "Chats");
        assert_eq!(records.len(), 1, "{records:?}");
        records[0].1.clone()
    }
}

#[test]
fn a_plain_chat_run_carries_on_after_a_quit_without_repeating_a_call() {
    for stop in [AiRunStop::AfterTool, AiRunStop::BeforeResult] {
        let Some(mut chat) = PlainChat::new() else {
            return;
        };
        chat.app.stop_ai_runs_at(Some(stop));
        ai::send(&mut chat.app, "Add a task", &chat.id);
        let provider = chat.provider.clone();
        ai::wait_until(&mut chat.app, "the request leaves", |_| {
            provider.requests().len() == 1
        });
        provider.call_tools(
            0,
            vec![AiToolCall {
                call_id: "call_1".into(),
                name: "write".into(),
                arguments: json!({
                    "path": "Tasks/Buy seeds.md",
                    "content": "---\nid: task_01jd8x3k9q2m7v4c6b1n0p5r8t\ntype: task\ntitle: Buy seeds\nstatus: todo\n---\n",
                }),
            }],
        );
        wait_for_stop(&mut chat.app);
        // The call's line and its change reached the record while the run
        // ran: `started` until the call returned, then how it ended.
        assert_eq!(chat.tasks(), 1, "{stop:?}");
        let record = chat.record();
        let ended = match stop {
            AiRunStop::AfterTool => "started",
            _ => "completed",
        };
        assert!(
            record.contains(&format!("- `write` · {ended} · key ")),
            "{stop:?}: {record}"
        );
        assert!(
            record.contains("- created `Tasks/Buy seeds.md`"),
            "{record}"
        );
        assert!(results_of(&chat.fixture.root, "write").is_empty());

        chat.relaunch();
        chat.app.check_orbs();
        let root = chat.fixture.root.clone();
        let done = |status: &str| {
            let root = root.clone();
            let status = status.to_owned();
            move |_: &App| {
                records(&root, "Chats").first().is_some_and(|(_, text)| {
                    ai::frontmatter(text, "status").as_deref() == Some(status.as_str())
                })
            }
        };
        match stop {
            // `write` is marked consequential in `target_is_consequential`,
            // so the resumed run settles it as `may_have_run` and asks the
            // model again without running the write twice.
            AiRunStop::AfterTool => {
                let provider = chat.provider.clone();
                ai::wait_until(&mut chat.app, "the model is asked again", |_| {
                    provider.requests().len() == 1
                });
                let results = results_of(&chat.fixture.root, "write");
                assert_eq!(results.len(), 1, "{results:?}");
                assert!(results[0].contains("\"may_have_run\":true"), "{results:?}");
                provider.say(0, "Added.");
                provider.finish(0);
                ai::wait_until(&mut chat.app, "the run succeeds", done("succeeded"));
            }
            // It ran and said so: its result reaches the chat without a
            // second run, and the model answers.
            _ => {
                let provider = chat.provider.clone();
                ai::wait_until(&mut chat.app, "the model is asked again", |_| {
                    provider.requests().len() == 1
                });
                assert_eq!(results_of(&chat.fixture.root, "write").len(), 1);
                provider.say(0, "Added.");
                provider.finish(0);
                ai::wait_until(&mut chat.app, "the run succeeds", done("succeeded"));
            }
        }
        assert_eq!(chat.tasks(), 1, "{stop:?}: the call never ran twice");
    }
}
