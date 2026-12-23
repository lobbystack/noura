//! The messages each provider gets when you write while a run works: the
//! real client against a provider on this computer that speaks each
//! provider's own format. A provider refuses a request that puts anything
//! between a tool call and its result, or gives one without the other, so
//! these compare the whole chat it gets, message by message.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};

use local_core::GenAiStreamer;
use plugin_host::AiRequest;
use serde_json::{Value, json};

use super::chat_pending::HoldPaths;
use crate::support::{self, FakeSystem, Fixture, ai};

const GARDEN: &str = "Notes/Garden.md";
const SHED: &str = "Notes/Shed.md";
const PATIENCE: Duration = Duration::from_secs(60);

/// What the provider does next with a request it holds open.
#[derive(Clone)]
enum Part {
    Text(&'static str),
    /// Tool calls, as (ID, tool, arguments), then the answer ends.
    Calls(Vec<(&'static str, &'static str, Value)>),
    End,
    /// Refuse the request before it answers.
    Refuse,
}

#[derive(Default)]
struct Script {
    heard: Vec<Value>,
    /// By request: what the test told the provider to do.
    parts: Vec<Vec<Part>>,
}

/// A provider on this computer that holds each request until the test says
/// how it goes on.
struct Provider {
    kind: &'static str,
    endpoint: String,
    script: Arc<(Mutex<Script>, Condvar)>,
}

impl Provider {
    fn start(kind: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/v1/", listener.local_addr().unwrap());
        let script: Arc<(Mutex<Script>, Condvar)> = Arc::default();
        let shared = script.clone();
        // The thread ends with the test's process.
        std::thread::spawn(move || {
            while let Ok((socket, _)) = listener.accept() {
                let script = shared.clone();
                std::thread::spawn(move || answer(kind, socket, &script));
            }
        });
        Self {
            kind,
            endpoint,
            script,
        }
    }

    fn does(&self, request: usize, part: Part) {
        let mut script = self.script.0.lock().unwrap();
        while script.parts.len() <= request {
            script.parts.push(Vec::new());
        }
        script.parts[request].push(part);
        self.script.1.notify_all();
    }

    /// The chat in request `index`, once it came, without its prompt.
    fn heard(&self, index: usize) -> Vec<Value> {
        let script = self.script.0.lock().unwrap();
        let (script, _) = self
            .script
            .1
            .wait_timeout_while(script, PATIENCE, |script| script.heard.len() <= index)
            .unwrap();
        assert_eq!(
            script.heard.len(),
            index + 1,
            "{} got another number of requests",
            self.kind
        );
        let list = match self.kind {
            "gemini" => "contents",
            "openai_resp" => "input",
            _ => "messages",
        };
        let messages = script.heard[index][list].as_array().unwrap();
        messages
            .iter()
            .filter(|message| !matches!(message["role"].as_str(), Some("system" | "developer")))
            .cloned()
            .collect()
    }
}

/// Read one request, or none when the client closed the connection.
fn read_request(reader: &mut BufReader<TcpStream>) -> Option<Value> {
    let mut length = 0;
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let head = line.trim().to_lowercase();
        if head.is_empty() {
            break;
        }
        if let Some(value) = head.strip_prefix("content-length:") {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

fn answer(kind: &str, mut socket: TcpStream, script: &(Mutex<Script>, Condvar)) {
    let mut reader = BufReader::new(socket.try_clone().unwrap());
    let Some(body) = read_request(&mut reader) else {
        return;
    };
    let index = {
        let mut script = script.0.lock().unwrap();
        script.heard.push(body);
        script.heard.len() - 1
    };
    script.1.notify_all();
    let mut done = 0;
    let mut said = String::new();
    loop {
        let part = {
            let held = script.0.lock().unwrap();
            let next = |script: &Script| {
                script
                    .parts
                    .get(index)
                    .and_then(|parts| parts.get(done))
                    .cloned()
            };
            let (held, _) = script
                .1
                .wait_timeout_while(held, PATIENCE, |script| next(script).is_none())
                .unwrap();
            let Some(part) = next(&held) else { return };
            part
        };
        if matches!(part, Part::Refuse) {
            let body = r#"{"error":{"message":"no"}}"#;
            let _ = write!(
                socket,
                "HTTP/1.1 401 Unauthorized\r\ncontent-type: application/json\r\n\
                 content-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            return;
        }
        if done == 0 {
            let format = if kind == "ollama" {
                "application/x-ndjson"
            } else {
                "text/event-stream"
            };
            let _ = write!(
                socket,
                "HTTP/1.1 200 OK\r\ncontent-type: {format}\r\nconnection: close\r\n\r\n"
            );
            for event in opening(kind) {
                send(kind, &mut socket, &event);
            }
        }
        done += 1;
        let last = !matches!(part, Part::Text(_));
        for event in events(kind, &part, &mut said) {
            send(kind, &mut socket, &event);
        }
        if last {
            let _ = socket.shutdown(std::net::Shutdown::Both);
            return;
        }
    }
}

fn send(kind: &str, socket: &mut TcpStream, event: &Value) {
    // A client that stopped reading is what a test asked for.
    let _ = match (kind, event["type"].as_str()) {
        ("ollama", _) => writeln!(socket, "{event}"),
        ("anthropic" | "openai_resp", Some(name)) => {
            write!(socket, "event: {name}\ndata: {event}\n\n")
        }
        _ => {
            let line = event.as_str().map_or(event.to_string(), str::to_owned);
            write!(socket, "data: {line}\n\n")
        }
    };
    let _ = socket.flush();
}

fn opening(kind: &str) -> Vec<Value> {
    match kind {
        "anthropic" => vec![
            json!({ "type": "message_start", "message": {
                "id": "msg_1", "type": "message", "role": "assistant", "model": "test-model",
                "content": [], "stop_reason": null,
                "usage": { "input_tokens": 11, "output_tokens": 0 },
            } }),
            json!({ "type": "content_block_start", "index": 0,
                "content_block": { "type": "text", "text": "" } }),
        ],
        "openai_resp" => vec![json!({ "type": "response.created", "response": {
            "id": "resp_1", "status": "in_progress", "model": "test-model", "output": [] } })],
        _ => Vec::new(),
    }
}

/// `part` in the format of the provider `kind`, which said `said` so far.
fn events(kind: &str, part: &Part, said: &mut String) -> Vec<Value> {
    let calls: &[(&str, &str, Value)] = match part {
        Part::Calls(calls) => calls,
        _ => &[],
    };
    if let Part::Text(text) = part {
        said.push_str(text);
        return vec![match kind {
            "anthropic" => json!({ "type": "content_block_delta", "index": 0,
                "delta": { "type": "text_delta", "text": text } }),
            "openai_resp" => json!({ "type": "response.output_text.delta",
                "output_index": 0, "content_index": 0, "delta": text }),
            "openai" => chunk(json!({ "role": "assistant", "content": text }), Value::Null),
            "gemini" => candidate(json!([{ "text": text }]), None),
            _ => json!({ "model": "test-model",
                "message": { "role": "assistant", "content": text }, "done": false }),
        }];
    }
    let mut events = Vec::new();
    match kind {
        "anthropic" => {
            events.push(json!({ "type": "content_block_stop", "index": 0 }));
            for (index, (id, tool, arguments)) in calls.iter().enumerate() {
                let index = index + 1;
                events.push(json!({ "type": "content_block_start", "index": index,
                    "content_block": { "type": "tool_use", "id": id, "name": tool, "input": {} } }));
                events.push(json!({ "type": "content_block_delta", "index": index,
                    "delta": { "type": "input_json_delta",
                        "partial_json": arguments.to_string() } }));
                events.push(json!({ "type": "content_block_stop", "index": index }));
            }
            let reason = if calls.is_empty() {
                "end_turn"
            } else {
                "tool_use"
            };
            events.push(json!({ "type": "message_delta",
                "delta": { "stop_reason": reason, "stop_sequence": null },
                "usage": { "output_tokens": 7 } }));
            events.push(json!({ "type": "message_stop" }));
        }
        "openai_resp" => {
            let mut output = vec![json!({ "type": "message", "id": "msg_1",
                "role": "assistant", "status": "completed",
                "content": [{ "type": "output_text", "text": said, "annotations": [] }] })];
            for (index, (id, tool, arguments)) in calls.iter().enumerate() {
                let call = json!({ "type": "function_call", "id": format!("fc_{id}"),
                    "call_id": id, "name": tool, "arguments": arguments.to_string(),
                    "status": "completed" });
                events.push(json!({ "type": "response.output_item.done",
                    "output_index": index + 1, "item": call }));
                output.push(call);
            }
            events.push(json!({ "type": "response.completed", "response": {
                "id": "resp_1", "status": "completed", "model": "test-model",
                "output": output,
                "usage": { "input_tokens": 11, "output_tokens": 7, "total_tokens": 18 } } }));
        }
        "openai" => {
            for (index, (id, tool, arguments)) in calls.iter().enumerate() {
                events.push(chunk(
                    json!({ "tool_calls": [{ "index": index, "id": id, "type": "function",
                        "function": { "name": tool, "arguments": arguments.to_string() } }] }),
                    Value::Null,
                ));
            }
            let reason = if calls.is_empty() {
                "stop"
            } else {
                "tool_calls"
            };
            events.push(chunk(json!({}), json!(reason)));
            events.push(json!("[DONE]"));
        }
        "gemini" => {
            let parts: Vec<Value> = calls
                .iter()
                .map(|(id, tool, arguments)| gemini_call(id, tool, arguments))
                .collect();
            events.push(candidate(json!(parts), Some("STOP")));
        }
        _ => {
            let calls: Vec<Value> = calls
                .iter()
                .map(|(id, tool, arguments)| {
                    json!({ "id": id, "function": { "name": tool, "arguments": arguments } })
                })
                .collect();
            events.push(json!({ "model": "test-model",
                "message": { "role": "assistant", "content": "", "tool_calls": calls },
                "done": true, "done_reason": "stop" }));
        }
    }
    events
}

/// A call as Gemini writes it. Only its newer models give one an ID.
fn gemini_call(id: &str, tool: &str, arguments: &Value) -> Value {
    let mut call = json!({ "name": tool, "args": arguments });
    if !id.is_empty() {
        call["id"] = json!(id);
    }
    json!({ "functionCall": call })
}

fn chunk(delta: Value, finish: Value) -> Value {
    json!({ "id": "chatcmpl-1", "object": "chat.completion.chunk", "model": "test-model",
        "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }] })
}

fn candidate(parts: Value, finish: Option<&str>) -> Value {
    let mut candidate = json!({ "content": { "role": "model", "parts": parts }, "index": 0 });
    if let Some(finish) = finish {
        candidate["finishReason"] = json!(finish);
    }
    json!({ "candidates": [candidate], "modelVersion": "test-model" })
}

/// One message of the chat, in no provider's format.
enum Turn {
    You(&'static str),
    Model(&'static str, Calls),
    /// The results of the calls before, as (ID, tool, content).
    Results(Vec<(&'static str, &'static str, &'static str)>),
}

type Calls = Vec<(&'static str, &'static str, Value)>;

/// `turns` in the format of the provider `kind`.
fn wire(kind: &str, turns: &[Turn]) -> Vec<Value> {
    turns
        .iter()
        .flat_map(|turn| wire_turn(kind, turn))
        .collect()
}

fn wire_turn(kind: &str, turn: &Turn) -> Vec<Value> {
    match (turn, kind) {
        (Turn::You(text), "gemini") => {
            vec![json!({ "role": "user", "parts": [{ "text": format!("{TIMED}{text}") }] })]
        }
        (Turn::You(text), _) => {
            vec![json!({ "role": "user", "content": format!("{TIMED}{text}") })]
        }
        (Turn::Model(text, calls), "openai_resp") => {
            let said = json!({ "type": "message", "role": "assistant",
                "content": [{ "type": "output_text", "text": text }] });
            let calls = calls.iter().map(|(id, tool, arguments)| {
                json!({ "type": "function_call", "call_id": id, "name": tool,
                    "arguments": arguments.to_string() })
            });
            std::iter::once(said).chain(calls).collect()
        }
        (Turn::Model(text, calls), "gemini") => {
            let calls = calls
                .iter()
                .map(|(id, tool, arguments)| gemini_call(id, tool, arguments));
            let parts: Vec<Value> = std::iter::once(json!({ "text": text }))
                .chain(calls)
                .collect();
            vec![json!({ "role": "model", "parts": parts })]
        }
        (Turn::Model(text, calls), _) if calls.is_empty() => {
            vec![json!({ "role": "assistant", "content": text })]
        }
        (Turn::Model(text, calls), "anthropic") => {
            let calls = calls.iter().map(|(id, tool, arguments)| {
                json!({ "type": "tool_use", "id": id, "name": tool, "input": arguments })
            });
            let content: Vec<Value> = std::iter::once(json!({ "type": "text", "text": text }))
                .chain(calls)
                .collect();
            vec![json!({ "role": "assistant", "content": content })]
        }
        (Turn::Model(text, calls), kind) => {
            let calls: Vec<Value> = calls
                .iter()
                .map(|(id, tool, arguments)| {
                    if kind == "openai" {
                        json!({ "type": "function", "id": id, "function": {
                            "name": tool, "arguments": arguments.to_string() } })
                    } else {
                        json!({ "id": id, "function": { "name": tool, "arguments": arguments } })
                    }
                })
                .collect();
            vec![json!({ "role": "assistant", "content": text, "tool_calls": calls })]
        }
        (Turn::Results(results), "gemini") => {
            let parts: Vec<Value> = results
                .iter()
                .map(|(id, tool, content)| {
                    let mut result = json!({ "name": tool,
                        "response": { "name": tool, "content": content } });
                    if !id.is_empty() {
                        result["id"] = json!(id);
                    }
                    json!({ "functionResponse": result })
                })
                .collect();
            vec![json!({ "role": "user", "parts": parts })]
        }
        (Turn::Results(results), kind) => results
            .iter()
            .map(|(id, tool, content)| match kind {
                "anthropic" => json!({ "role": "user", "content": [
                    { "type": "tool_result", "content": content, "tool_use_id": id }] }),
                "openai_resp" => {
                    json!({ "type": "function_call_output", "call_id": id, "output": content })
                }
                "openai" => json!({ "role": "tool", "content": content, "tool_call_id": id }),
                _ => json!({ "role": "tool", "content": content, "tool_call_id": id,
                    "tool_name": tool }),
            })
            .collect(),
    }
}

/// Stands for the line that says when you sent a message.
const TIMED: &str = "(time) ";

/// What the model reads of each note, by its body, as the rest of a read's
/// result isn't this test's business, and [`TIMED`] for each time.
fn plain(value: &mut Value) {
    match value {
        Value::String(text) => {
            let timed = text
                .strip_prefix("[Sent ")
                .and_then(|text| text.split_once(" America/Toronto]\n"))
                .map(|(_, said)| format!("{TIMED}{said}"));
            if let Some(timed) = timed {
                *text = timed;
            }
            for (body, name) in [("Beds.", "the garden"), ("Tools.", "the shed")] {
                if text.contains(&format!("\"body\":\"{body}")) {
                    name.clone_into(text);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(plain),
        Value::Object(fields) => fields.values_mut().for_each(plain),
        _ => {}
    }
}

fn check(model: &Provider, index: usize, turns: &[Turn]) {
    let mut heard = json!(model.heard(index));
    plain(&mut heard);
    let expected = json!(wire(model.kind, turns));
    assert!(
        expected == heard,
        "{} got, in request {index}: {heard:#}\ninstead of: {expected:#}",
        model.kind
    );
}

#[test]
fn anthropic_gets_each_message_after_the_results() {
    scenario("anthropic");
}

#[test]
fn openai_responses_gets_each_message_after_the_results() {
    scenario("openai_resp");
}

#[test]
fn an_openai_style_chat_gets_each_message_after_the_results() {
    scenario("openai");
}

#[test]
fn gemini_gets_each_message_after_the_results() {
    scenario("gemini");
}

#[test]
fn a_gemini_that_gives_no_ids_gets_each_message_after_the_results() {
    scenario_with("gemini", ["", "", ""]);
}

#[test]
fn ollama_gets_each_message_after_the_results() {
    scenario("ollama");
}

fn scenario(kind: &'static str) {
    scenario_with(kind, ["call_1", "call_2", "call_3"]);
}

/// Write to a model that gives its calls `ids` at each point of its work.
fn scenario_with(kind: &'static str, ids: [&'static str; 3]) {
    let fixture = Fixture::new(&[(GARDEN, b"Beds.\n"), (SHED, b"Tools.\n")]);
    let system = FakeSystem::new();
    system.set_clock("2026-12-20T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_ai_client(Arc::new(GenAiStreamer));
    let model = Provider::start(kind);
    let mut input = ai::provider("Local", kind, "test-model", Some("sk-local"));
    input.endpoint = Some(model.endpoint.clone());
    let provider = app.save_ai_provider(input).unwrap();
    app.set_ai_asks_before_changes(true).unwrap();
    let hold = Arc::new(HoldPaths::default());
    app.set_ai_call_gate(Some(hold.gate()));
    support::settle(&mut app);
    let chats = app.ai_chats("chat");
    let chat = chats.create_chat().unwrap().id;
    let request = |message: &str| AiRequest {
        chat: chat.clone(),
        provider: provider.clone(),
        message: message.to_owned(),
        tools: Vec::new(),
    };
    let mut turns = vec![Turn::You("What's in my notes?")];
    chats.send(request("What's in my notes?")).unwrap();
    check(&model, 0, &turns);

    // Twice in a row, during two calls at once to one tool, the second of
    // which ends first.
    let reads = vec![
        (ids[0], "read", json!({ "path": GARDEN })),
        (ids[1], "read", json!({ "path": SHED })),
    ];
    model.does(0, Part::Text("Looking."));
    model.does(0, Part::Calls(reads.clone()));
    hold.wait_for(2);
    chats.send_along(request("Only the garden.")).unwrap();
    chats.send_along(request("In French.")).unwrap();
    hold.release(SHED);
    ai::wait_until(&mut app, "the second call ends first", |_| {
        let messages = chats.read_chat(&chat).unwrap().1;
        messages
            .iter()
            .any(|message| message.content.contains("Tools."))
    });
    let messages = chats.read_chat(&chat).unwrap().1;
    assert!(
        !messages
            .iter()
            .any(|message| message.content.contains("Beds."))
    );
    hold.release(GARDEN);
    // Nothing else reads here, and a write asks first.
    hold.release("Notes/New.md");
    turns.extend([
        Turn::Model("Looking.", reads),
        Turn::Results(vec![
            (ids[0], "read", "the garden"),
            (ids[1], "read", "the shed"),
        ]),
        Turn::You("Only the garden."),
        Turn::You("In French."),
    ]);
    check(&model, 1, &turns);

    // During the text of the last answer: the next run answers it.
    model.does(1, Part::Text("Des carrés."));
    let run = chats.send_along(request("And the shed?")).unwrap();
    model.does(1, Part::End);
    turns.extend([
        Turn::Model("Des carrés.", Vec::new()),
        Turn::You("And the shed?"),
    ]);
    check(&model, 2, &turns);

    // At Stop.
    model.does(2, Part::Text("Spades."));
    let next = chats.send_along(request("Note that.")).unwrap();
    assert_ne!(next.id, run.id);
    ai::wait_until(&mut app, "the answer shows", |_| {
        chats.read_run(&next.id).unwrap().text == "Spades."
    });
    chats.stop(&next.id).unwrap();
    turns.extend([Turn::Model("Spades.", Vec::new()), Turn::You("Note that.")]);
    check(&model, 3, &turns);

    // While an approval waits.
    let write = vec![(
        ids[2],
        "write",
        json!({ "path": "Notes/New.md", "content": "Shed." }),
    )];
    model.does(3, Part::Text("Noting."));
    model.does(3, Part::Calls(write.clone()));
    let prompt = ai::tool_prompt(&mut app);
    chats.send_along(request("Yes.")).unwrap();
    app.answer_ai_tool(&prompt, false);
    turns.extend([
        Turn::Model("Noting.", write),
        Turn::Results(vec![(ids[2], "write", r#"{"denied":true}"#)]),
        Turn::You("Yes."),
    ]);
    check(&model, 4, &turns);

    // To a run that then fails.
    chats.send_along(request("Well?")).unwrap();
    model.does(4, Part::Refuse);
    turns.push(Turn::You("Well?"));
    check(&model, 5, &turns);
    model.does(5, Part::Text("Done."));
    model.does(5, Part::End);
    ai::wait_until(&mut app, "the chat ends", |_| {
        chats.pending_messages(&chat).unwrap().is_empty()
    });
}
