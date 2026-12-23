//! The prompt every request of a run starts with: seven sections in a
//! fixed order, the first five in a system message the prompt cache ends
//! after, the Orb and the environment in a second. The requests of the
//! Default Orb and of an Orb match fixtures under `tests/it/prompt/`, so
//! a change to the prompt shows as a fixture diff in review. Set
//! `UPDATE_PROMPT_FIXTURES=1` to write them again.

use crate::support;
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    sync::{Arc, Mutex},
};

use app_core::{App, PluginEvent, PluginPlace};
use orb_runtime::SandboxStatus;
use serde_json::{Value, json};
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider, Request},
    commands::{self, Fake, FakeNet, Script},
    orbs::{self, MEETINGS, MEMORY_FILE, Reply, Scripted},
    plugins,
};

fn fixture_with(files: &[(String, Vec<u8>)]) -> Fixture {
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    Fixture::new(&files)
}

fn system() -> Arc<FakeSystem> {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    system
}

/// The app on `fixture`, talking to `provider` through a provider of
/// `kind` and `model`.
fn app_with(
    fixture: &Fixture,
    provider: Arc<dyn local_core::AiStreamer>,
    kind: &str,
    model: &str,
) -> App {
    let mut app = fixture.app_with(system());
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", kind, model, None))
        .unwrap();
    app
}

/// The Meetings Orb, running `tools`, with its memory file.
fn meetings(tools: &[&str]) -> Fixture {
    fixture_with(&orbs::meetings(tools, &[], "2026-11-01T10:00:00Z"))
}

/// What a request starts with, as a fixture holds it: where the cache
/// mark goes, each system message, then the tools it offers. The
/// workspace's folder name, which a test can't choose, reads
/// `{workspace}`.
fn shown(request: &Request, root: &Path) -> String {
    let name = root.file_name().unwrap().to_str().unwrap();
    let text = format!(
        "cache after message {}\n\n=== system 1 ===\n{}\n\n=== system 2 ===\n{}\n\n=== tools ===\n{}\n",
        request.cache_after.map_or("none".to_owned(), |at| at.to_string()),
        request.system[0],
        request.system[1],
        request.tools.join("\n"),
    )
    .replace(name, "{workspace}");
    text.lines()
        .map(|line| {
            if line.starts_with("Docs: ") {
                "Docs: {docs}".to_owned()
            } else if line.starts_with("OS: ") {
                "OS: {os}".to_owned()
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// Compare `actual` with the fixture `name`, or write the fixture when
/// `UPDATE_PROMPT_FIXTURES` is set.
fn matches_fixture(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/it/prompt/{name}"));
    if std::env::var_os("UPDATE_PROMPT_FIXTURES").is_some() {
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("no fixture {name}: run with UPDATE_PROMPT_FIXTURES=1"));
    assert_eq!(
        actual, expected,
        "the prompt changed: run with UPDATE_PROMPT_FIXTURES=1 and review the diff"
    );
}

#[test]
fn default_orb_prompt_matches_its_fixture() {
    let fixture = Fixture::new(&[("AGENTS.md", b"Answer in French.\n")]);
    let system = system();
    let mut app = fixture.app_with(system.clone());
    // A computer that sandboxes commands, whatever this one does.
    let fake = Fake::new(&system, |_| Script::prints("", 0));
    app.set_command_host(fake.host(SandboxStatus::Sandboxed, &FakeNet::new("")));
    let provider = FakeProvider::new();
    let Some(_plugin) = ai::with_ai(&mut app, &provider) else {
        return;
    };
    let id = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    support::settle(&mut app);
    ai::chat_once(&mut app, &provider, &id, "Plan the garden", "Plant garlic.");

    let asked = provider.requests();
    matches_fixture("default-orb.txt", &shown(&asked[0], &fixture.root));
}

#[test]
fn orb_prompt_matches_its_fixture() {
    let mut files = orbs::meetings(&["read", "edit"], &[], "2026-11-01T10:00:00Z");
    // Two skills on, listed by name whatever order the folder holds them
    // in, and one left off.
    for (name, description) in [
        ("pdf-forms", "Fill PDF forms from notes."),
        (
            "brand-voice",
            "Write in the studio's voice for client emails.",
        ),
        ("drafts", "Keep drafts short."),
    ] {
        files.push((
            format!(".agents/skills/{name}/SKILL.md"),
            format!("---\nname: {name}\ndescription: {description}\n---\nSteps.\n").into_bytes(),
        ));
    }
    // It runs code on a computer that can't sandbox it, so its
    // environment says each command asks.
    for (path, bytes) in &mut files {
        if path == orbs::MEETINGS_FILE {
            let text = String::from_utf8(bytes.clone()).unwrap().replace(
                "memory: '[[Memory]]'\n",
                "memory: '[[Memory]]'\ncode: true\n",
            );
            *bytes = text.into_bytes();
        }
    }
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|_| Reply::Text("Noted.".to_owned()));
    let mut app = app_with(&fixture, provider.clone(), "ollama", "llama3");
    let fake = Fake::new(&system(), |_| Script::prints("", 0));
    app.set_command_host(fake.host(commands::unavailable(), &FakeNet::new("")));
    app.set_skill_on("pdf-forms", true).unwrap();
    app.set_skill_on("brand-voice", true).unwrap();

    app.send_to_orb(MEETINGS, "Ada will send the deck on Friday.")
        .unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    let asked = provider.requests();
    matches_fixture("orb.txt", &shown(&asked[0], &fixture.root));
}

#[test]
fn the_fixed_sections_stay_small() {
    let fixture = meetings(&["*"]);
    let provider = Scripted::new(|_| Reply::Text("Noted.".to_owned()));
    let mut app = app_with(&fixture, provider.clone(), "ollama", "llama3");

    app.send_to_orb(MEETINGS, "What's due?").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    let asked = &provider.requests()[0];
    assert!(asked.tools.iter().any(|tool| tool == "read"));
    assert!(asked.tools.iter().any(|tool| tool == "write"));
    assert!(asked.tools.iter().any(|tool| tool == "edit"));
    assert!(!asked.tools.iter().any(|tool| tool.contains("__")));
    let first = &asked.system[0];
    let fixed = &first[..first.find("</rules>").unwrap() + "</rules>".len()];
    let tokens = app_core::estimate_tokens(fixed);
    assert!(tokens < 1_000, "{tokens} tokens:\n{fixed}");
}

#[test]
fn an_orb_sees_only_its_tools() {
    let fixture = meetings(&["read", "write"]);
    let provider = Scripted::new(|_| Reply::Text("Noted.".to_owned()));
    let mut app = app_with(&fixture, provider.clone(), "ollama", "llama3");

    app.send_to_orb(MEETINGS, "Read the plan.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    let asked = &provider.requests()[0];
    let section = orbs::section(asked, "tools").unwrap();
    let listed: Vec<&str> = section
        .lines()
        .map(|line| line.trim_start_matches("- ").split(':').next().unwrap())
        .collect();
    assert_eq!(listed, ["read", "write"], "{section}");
    let mut offered = asked.tools.clone();
    offered.sort();
    assert_eq!(offered, listed);
}

#[test]
fn memory_loads_once_per_run() {
    let fixture = meetings(&["read", "edit"]);
    let provider = Scripted::new(|request| {
        let asked = request.messages.join("\n");
        let results = request
            .messages
            .iter()
            .filter(|line| line.starts_with("tool: result"))
            .count();
        if asked.contains("Remember") && results == 0 {
            Reply::Call("read".to_owned(), json!({ "path": MEMORY_FILE }))
        } else if asked.contains("Remember") && results == 1 {
            Reply::Call(
                "edit".to_owned(),
                json!({
                    "path": MEMORY_FILE,
                    "edits": [{ "oldText": "- Ada owns the deck.", "newText": "- Ada owns the deck.\n- Ada prefers Fridays." }]
                }),
            )
        } else {
            Reply::Text("Noted.".to_owned())
        }
    });
    let mut app = app_with(&fixture, provider.clone(), "ollama", "llama3");

    app.send_to_orb(MEETINGS, "Remember that Ada prefers Fridays.")
        .unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    let memory = String::from_utf8(fixture.read(MEMORY_FILE)).unwrap();
    assert!(memory.ends_with("- Ada prefers Fridays.\n"), "{memory}");
    app.send_to_orb(MEETINGS, "What day suits Ada?").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);

    let asked = provider.requests();
    assert_eq!(asked.len(), 4, "{asked:?}");
    let memory = |request: &Request| orbs::section(request, "orb").unwrap();
    assert!(!memory(&asked[0]).contains("Ada prefers Fridays"));
    assert!(
        !memory(&asked[2]).contains("Ada prefers Fridays"),
        "a line the run remembered waits for the next run"
    );
    assert_eq!(asked[0].system, asked[1].system);
    assert_eq!(asked[0].system, asked[2].system);
    assert!(memory(&asked[3]).contains("- Ada prefers Fridays."));
}

#[test]
fn completions_use_their_own_prompt() {
    let fixture = Fixture::new(&[]);
    let provider = Scripted::new(|_| Reply::Text("A short summary.".to_owned()));
    let mut app = app_with(&fixture, provider.clone(), "ollama", "llama3");
    let Some(probe) = plugins::folder_for(
        "probe_plugin",
        "probe",
        &["name = \"views\"", "name = \"ai\""],
    ) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");
    app.send_plugin_event(
        &PluginPlace::Page("plugin:probe:hello".to_owned()),
        &PluginEvent::Pressed("ai:complete:Summarize the meeting.".to_owned()),
    );
    support::settle(&mut app);
    plugins::wait_until(&mut app, "the completion is asked for", |_| {
        !provider.requests().is_empty()
    });

    let asked = &provider.requests()[0];
    assert_eq!(asked.system.len(), 1, "{asked:?}");
    let instructions = &asked.system[0];
    assert!(
        instructions.starts_with("You do one task for Noura"),
        "{instructions}"
    );
    assert!(!instructions.contains("<rules>"), "{instructions}");
    assert!(!instructions.contains("<identity>"), "{instructions}");
    assert_eq!(asked.cache_after, None);
    assert!(asked.tools.is_empty());
}

/// The pixels of a 1 by 1 PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
    0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The messages after the system ones of the request that answers an
/// Orb's read of `Pictures/Garden.png`, with a model of `kind`.
fn after_reading_an_image(kind: &str, model: &str) -> Vec<String> {
    let mut files = orbs::meetings(&["read"], &[], "2026-11-01T10:00:00Z");
    files.push(("Pictures/Garden.png".to_owned(), PNG.to_vec()));
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("A garden.".to_owned())
        } else {
            Reply::Call("read".to_owned(), json!({ "path": "Pictures/Garden.png" }))
        }
    });
    let mut app = app_with(&fixture, provider.clone(), kind, model);
    app.send_to_orb(MEETINGS, "What's in the picture?").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    let asked = provider.requests();
    assert_eq!(asked.len(), 2, "{asked:?}");
    asked[1].messages.clone()
}

#[test]
fn images_reach_models_that_take_them() {
    let seen = after_reading_an_image("anthropic", "claude-sonnet-5-5");
    assert!(seen[2].starts_with("tool: result call_1"), "{seen:?}");
    assert!(seen[2].contains("\"media_type\":\"image/png\""), "{seen:?}");
    let encoded = PNG.len().div_ceil(3) * 4;
    assert_eq!(seen[3], format!("user: image image/png {encoded} bytes"));
    assert_eq!(seen.len(), 4, "{seen:?}");

    // Each provider that starts on a model that takes images, by the
    // catalog, gets the picture on that model.
    let openai = app_core::ai_provider_catalog()
        .iter()
        .find(|entry| entry.id == "openai")
        .unwrap();
    let seen = after_reading_an_image("openai", &openai.model);
    assert_eq!(seen[3], format!("user: image image/png {encoded} bytes"));

    let seen = after_reading_an_image("ollama", "llama3");
    assert_eq!(
        seen[3],
        "user: [1 image from the tool results above. This model doesn't take images.]"
    );
}

/// A provider on this computer that speaks Anthropic's streaming API,
/// answering each request as `answers` says in turn, and the body of
/// each request it heard.
struct LocalAnthropic {
    endpoint: String,
    bodies: Arc<Mutex<Vec<Value>>>,
}

impl LocalAnthropic {
    fn start(answers: Vec<Vec<Value>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/v1/", listener.local_addr().unwrap());
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let heard = bodies.clone();
        std::thread::spawn(move || {
            for answer in answers {
                let Ok((mut socket, _)) = listener.accept() else {
                    return;
                };
                heard.lock().unwrap().push(read_body(&mut socket));
                let events: String = answer
                    .into_iter()
                    .map(|event| {
                        format!(
                            "event: {}\ndata: {event}\n\n",
                            event["type"].as_str().unwrap()
                        )
                    })
                    .collect();
                let _ = socket.write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\
                         connection: close\r\n\r\n{events}"
                    )
                    .as_bytes(),
                );
            }
        });
        Self { endpoint, bodies }
    }

    fn bodies(&self) -> Vec<Value> {
        self.bodies.lock().unwrap().clone()
    }
}

fn read_body(socket: &mut std::net::TcpStream) -> Value {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let read = socket.read(&mut chunk).unwrap();
        assert_ne!(read, 0, "the client closed before its request ended");
        bytes.extend_from_slice(&chunk[..read]);
        let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") else {
            continue;
        };
        let head = String::from_utf8_lossy(&bytes[..end]).to_lowercase();
        let length: usize = head
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        if bytes.len() >= end + 4 + length {
            return serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap();
        }
    }
}

fn anthropic_answer(blocks: Vec<Value>, deltas: Vec<Value>, stop: &str) -> Vec<Value> {
    let mut events = vec![json!({
        "type": "message_start",
        "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-sonnet-5-5",
            "content": [], "stop_reason": null,
            "usage": { "input_tokens": 10, "output_tokens": 0 },
        },
    })];
    for (index, (block, delta)) in blocks.into_iter().zip(deltas).enumerate() {
        events
            .push(json!({ "type": "content_block_start", "index": index, "content_block": block }));
        events.push(json!({ "type": "content_block_delta", "index": index, "delta": delta }));
        events.push(json!({ "type": "content_block_stop", "index": index }));
    }
    events.push(json!({ "type": "message_delta",
        "delta": { "stop_reason": stop, "stop_sequence": null },
        "usage": { "output_tokens": 5 } }));
    events.push(json!({ "type": "message_stop" }));
    events
}

#[test]
fn the_prefix_stays_stable_within_a_run() {
    let local = LocalAnthropic::start(vec![
        anthropic_answer(
            vec![json!({ "type": "tool_use", "id": "toolu_1", "name": "list", "input": {} })],
            vec![json!({ "type": "input_json_delta", "partial_json": "{}" })],
            "tool_use",
        ),
        anthropic_answer(
            vec![json!({ "type": "text", "text": "" })],
            vec![json!({ "type": "text_delta", "text": "Nothing yet." })],
            "end_turn",
        ),
    ]);
    let fixture = meetings(&["list"]);
    let mut app = fixture.app_with(system());
    let mut input = ai::provider("Claude", "anthropic", "claude-sonnet-5-5", Some("sk-local"));
    input.endpoint = Some(local.endpoint.clone());
    app.save_ai_provider(input).unwrap();

    app.send_to_orb(MEETINGS, "What notes are there?").unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(
        runs[0].status,
        app_core::AiOrbRunStatus::Succeeded,
        "{runs:?}"
    );

    let bodies = local.bodies();
    assert_eq!(bodies.len(), 2);
    for body in &bodies {
        let marks = body.to_string().matches("\"cache_control\"").count();
        assert_eq!(marks, 1, "one cache mark: {body}");
        let system = body["system"].as_array().expect("the system is in blocks");
        assert!(system[0]["cache_control"].is_object(), "{body}");
        let first = system[0]["text"].as_str().unwrap();
        assert!(first.starts_with("<identity>"), "{first}");
        assert!(first.trim_end().ends_with("</rules>"), "{first}");
    }
    assert_eq!(bodies[0]["system"], bodies[1]["system"]);
    assert_eq!(bodies[0]["tools"], bodies[1]["tools"]);
    // The second request repeats the first one's messages before its own.
    assert_eq!(
        bodies[0]["messages"][0], bodies[1]["messages"][0],
        "{}",
        bodies[1]
    );
}

#[test]
fn an_orbs_thread_sends_only_the_files_its_reads_allow() {
    let mut files = orbs::meetings(&["read"], &[], "2026-11-01T10:00:00Z");
    let (_, orb) = files
        .iter_mut()
        .find(|(path, _)| path == orbs::MEETINGS_FILE)
        .unwrap();
    let text = String::from_utf8(orb.clone()).unwrap();
    *orb = text
        .replace(
            "memory:",
            "reads:\n- '[[Pictures/Allowed.png]]'\n- '[[Garden]]'\nmemory:",
        )
        .into_bytes();
    for path in ["Pictures/Allowed.png", "Pictures/Other.png"] {
        files.push((path.to_owned(), PNG.to_vec()));
    }
    for path in ["Notes/Garden.md", "Notes/Secret.md"] {
        files.push((path.to_owned(), b"Beds.\n".to_vec()));
    }
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|_| Reply::Text("Seen.".to_owned()));
    let mut app = app_with(&fixture, provider.clone(), "anthropic", "claude-sonnet-5-5");
    let said = "![[Other.png]] [[Allowed.png]] [[Garden]] [[Secret]]";
    app.send_to_orb(MEETINGS, said).unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(
        provider.requests()[0].messages,
        [format!(
            "user: {said}\n\n[Files the person mentioned in this message: Notes/Garden.md]"
        )]
    );
}
