//! The real provider client, `GenAiStreamer`, behind `AiFoundation` against
//! a provider on this computer that speaks each provider's HTTP streaming
//! format. The request carries the key from the credential store, the
//! messages and the tools. Answers come back as frames, in order, and Stop
//! ends the request.

use std::{sync::Arc, time::Duration};

use local_core::{
    AiContentPart, AiFoundation, AiModelFacts, AiModelRef, AiProviderConfig, AiReasoning,
    AiStopReason, AiStreamEvent, AiStreamInput, AiStreamOperation, AiStreamer, AiToolCall,
    AiToolDefinition, AiTransportMessage, AiUsage, GenAiStreamer, MemoryCredentials,
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
    task::JoinHandle,
};

pub(crate) const OPERATION: &str = "01890a5d-ac96-7000-8000-000000000001";
pub(crate) const KEY: &str = "sk-local-test-key";
pub(crate) const PATIENCE: Duration = Duration::from_secs(20);

/// What the provider heard.
pub(crate) struct Heard {
    /// The request line, such as `POST /v1/chat/completions HTTP/1.1`.
    pub(crate) request_line: String,
    /// Header lines, with lowercase names.
    pub(crate) headers: Vec<String>,
    pub(crate) body: Value,
}

impl Heard {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        let prefix = format!("{name}: ");
        self.headers
            .iter()
            .find_map(|line| line.strip_prefix(&prefix))
    }
}

/// How the provider answers one request.
pub(crate) enum Answer {
    /// A status line and a body, then the connection closes.
    Status(&'static str, &'static str),
    /// These server-sent events, then the connection closes.
    Events(Vec<Value>),
    /// These events, then the connection stays open. The second value of
    /// the provider's result says whether the client closed it.
    EventsThenWait(Vec<Value>),
}

/// A provider on this computer that answers one request.
pub(crate) struct LocalProvider {
    pub(crate) endpoint: String,
    answered: JoinHandle<(Heard, bool)>,
}

impl LocalProvider {
    pub(crate) async fn start(answer: Answer) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}/v1/", listener.local_addr().unwrap());
        let answered = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let heard = read_request(&mut socket).await;
            let closed = answer_request(&mut socket, answer).await;
            (heard, closed)
        });
        Self { endpoint, answered }
    }

    pub(crate) async fn heard(self) -> (Heard, bool) {
        tokio::time::timeout(PATIENCE, self.answered)
            .await
            .expect("the provider heard nothing")
            .unwrap()
    }
}

pub(crate) async fn read_request(socket: &mut TcpStream) -> Heard {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            break end;
        }
        let read = socket.read(&mut chunk).await.unwrap();
        assert_ne!(read, 0, "the client closed before its request ended");
        bytes.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8(bytes[..head_end].to_vec()).unwrap();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap().to_owned();
    let headers: Vec<String> = lines
        .map(|line| {
            let (name, value) = line.split_once(':').unwrap();
            format!("{}: {}", name.to_lowercase(), value.trim())
        })
        .collect();
    let length: usize = headers
        .iter()
        .find_map(|line| line.strip_prefix("content-length: "))
        .map_or(0, |length| length.parse().unwrap());
    let body_start = head_end + 4;
    while bytes.len() < body_start + length {
        let read = socket.read(&mut chunk).await.unwrap();
        assert_ne!(read, 0, "the client closed before its request ended");
        bytes.extend_from_slice(&chunk[..read]);
    }
    Heard {
        request_line,
        headers,
        // A GET has none.
        body: match length {
            0 => Value::Null,
            _ => serde_json::from_slice(&bytes[body_start..body_start + length]).unwrap(),
        },
    }
}

/// Whether the client closed the connection while the provider waited.
async fn answer_request(socket: &mut TcpStream, answer: Answer) -> bool {
    const STREAM: &str = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\
                          cache-control: no-cache\r\nconnection: close\r\n\r\n";
    let send_events = |events: Vec<Value>| {
        events
            .into_iter()
            .map(|event| match event.as_str() {
                Some(line) => format!("{line}\n\n"),
                None => {
                    let name = event.get("type").and_then(Value::as_str);
                    let name = name.map_or(String::new(), |name| format!("event: {name}\n"));
                    format!("{name}data: {event}\n\n")
                }
            })
            .collect::<String>()
    };
    match answer {
        Answer::Status(status, body) => {
            let response = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
                 connection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            false
        }
        Answer::Events(events) => {
            let response = format!("{STREAM}{}", send_events(events));
            socket.write_all(response.as_bytes()).await.unwrap();
            socket.shutdown().await.unwrap();
            false
        }
        Answer::EventsThenWait(events) => {
            let response = format!("{STREAM}{}", send_events(events));
            socket.write_all(response.as_bytes()).await.unwrap();
            let mut byte = [0u8; 1];
            let read = tokio::time::timeout(PATIENCE, socket.read(&mut byte)).await;
            matches!(read, Ok(Ok(0) | Err(_)))
        }
    }
}

/// Noura's AI settings with the provider at `endpoint` and its key in the
/// credential store.
pub(crate) struct Settings {
    pub(crate) _folder: tempfile::TempDir,
    pub(crate) ai: AiFoundation,
}

pub(crate) fn settings(kind: &str, endpoint: &str) -> Settings {
    let folder = tempfile::tempdir().unwrap();
    let ai = AiFoundation::open_with(
        folder.path().join("providers.json"),
        Arc::new(MemoryCredentials::new()),
    )
    .unwrap();
    ai.save_provider(AiProviderConfig {
        id: "local".into(),
        kind: kind.into(),
        display_name: "Local".into(),
        model: "test-model".into(),
        endpoint: Some(endpoint.to_owned()),
        credential_ref: None,
        enabled: true,
        context_window: None,
        shown_models: Vec::new(),
        hidden_models: Vec::new(),
        key_state: None,
    })
    .unwrap();
    ai.set_credential("local", KEY).unwrap();
    Settings {
        _folder: folder,
        ai,
    }
}

pub(crate) fn text(role: &str, text: &str) -> AiTransportMessage {
    AiTransportMessage {
        role: role.into(),
        content: vec![AiContentPart::Text { text: text.into() }],
    }
}

pub(crate) fn add_task() -> AiToolDefinition {
    AiToolDefinition {
        name: "add_task".into(),
        description: Some("Add a task.".into()),
        input_schema: json!({
            "type": "object",
            "properties": { "title": { "type": "string" } },
            "required": ["title"],
        }),
    }
}

pub(crate) fn stream(ai: &AiFoundation, messages: Vec<AiTransportMessage>) -> AiStreamOperation {
    ai.start_stream(AiStreamInput {
        operation_id: OPERATION.into(),
        model: AiModelRef {
            provider_id: "local".into(),
            model: "test-model".into(),
        },
        messages,
        tools: Some(vec![add_task()]),
        reasoning: None,
        facts: AiModelFacts::default(),
        cache_after: None,
        conversation: None,
    })
    .unwrap()
}

/// The next frame's event, after checking it carries the next sequence
/// number.
pub(crate) async fn next(operation: &mut AiStreamOperation, sequence: &mut u64) -> AiStreamEvent {
    let frame = tokio::time::timeout(PATIENCE, operation.receiver.recv())
        .await
        .expect("no frame arrived")
        .expect("the stream ended without a last frame");
    assert_eq!(frame.sequence, *sequence);
    *sequence += 1;
    frame.event
}

/// Every event until the stream ends.
pub(crate) async fn events(mut operation: AiStreamOperation) -> Vec<AiStreamEvent> {
    let mut sequence = 1;
    let mut events = Vec::new();
    loop {
        let event = next(&mut operation, &mut sequence).await;
        let last = matches!(
            event,
            AiStreamEvent::Completed { .. }
                | AiStreamEvent::Cancelled
                | AiStreamEvent::Error { .. }
        );
        events.push(event);
        if last {
            return events;
        }
    }
}

pub(crate) fn answer_text(events: &[AiStreamEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            AiStreamEvent::TextDelta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

pub(crate) fn tool_calls(events: &[AiStreamEvent]) -> Vec<AiToolCall> {
    events
        .iter()
        .filter_map(|event| match event {
            AiStreamEvent::ToolCall { call } => Some(call.clone()),
            _ => None,
        })
        .collect()
}

pub(crate) fn openai_delta(delta: Value, finish_reason: Value) -> Value {
    json!({
        "id": "chatcmpl-1",
        "object": "chat.completion.chunk",
        "model": "test-model",
        "choices": [{ "index": 0, "delta": delta, "finish_reason": finish_reason }],
    })
}

fn openai_answer() -> Vec<Value> {
    vec![
        openai_delta(
            json!({ "role": "assistant", "content": "Adding " }),
            Value::Null,
        ),
        openai_delta(json!({ "content": "it." }), Value::Null),
        openai_delta(
            json!({ "tool_calls": [{
                "index": 0,
                "id": "call_1",
                "type": "function",
                "function": { "name": "add_task", "arguments": "" },
            }] }),
            Value::Null,
        ),
        openai_delta(
            json!({ "tool_calls": [{ "index": 0, "function": { "arguments": "{\"title\":" } }] }),
            Value::Null,
        ),
        openai_delta(
            json!({ "tool_calls": [{ "index": 0, "function": { "arguments": "\"Plant\"}" } }] }),
            Value::Null,
        ),
        openai_delta(json!({}), json!("tool_calls")),
        json!({
            "id": "chatcmpl-1",
            "object": "chat.completion.chunk",
            "model": "test-model",
            "choices": [],
            "usage": { "prompt_tokens": 11, "completion_tokens": 7, "total_tokens": 18 },
        }),
        json!("data: [DONE]"),
    ]
}

/// Chats with an Ollama server whose address ends with `path`, and gives
/// back the request line it heard.
async fn asked_of_ollama(path: &str) -> String {
    const ANSWER: &str = "{\"message\":{\"content\":\"Hello.\"}}\n\
                          {\"done\":true,\"done_reason\":\"stop\"}\n";
    let provider = LocalProvider::start(Answer::Status("200 OK", ANSWER)).await;
    let server = provider.endpoint.strip_suffix("/v1/").unwrap();
    let settings = settings("ollama", &format!("{server}{path}"));
    let events = events(stream(&settings.ai, vec![text("user", "Hi")])).await;
    assert_eq!(answer_text(&events), "Hello.", "{path}: {events:?}");
    provider.heard().await.0.request_line
}

/// Settings fill in Ollama's address with the `/v1/` of its OpenAI-style
/// interface, which its own API doesn't have.
#[tokio::test(flavor = "multi_thread")]
async fn ollama_s_own_api_leaves_out_the_address_s_v1() {
    for path in ["/v1/", "/v1"] {
        assert_eq!(
            asked_of_ollama(path).await,
            "POST /api/chat HTTP/1.1",
            "{path}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn ollama_behind_a_proxy_keeps_the_rest_of_its_path() {
    for path in ["/ollama/v1/", "/ollama/"] {
        assert_eq!(
            asked_of_ollama(path).await,
            "POST /ollama/api/chat HTTP/1.1",
            "{path}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn ollama_s_address_works_without_v1() {
    for path in ["/", ""] {
        assert_eq!(
            asked_of_ollama(path).await,
            "POST /api/chat HTTP/1.1",
            "{path}"
        );
    }
}

/// An Ollama server that answers each request with the first of `answers`
/// left whose path it asks for. Gives back the window Noura found for the
/// model `gemma4` and the paths it asked, in order.
async fn window_of_ollama(answers: &[(&'static str, &'static str)]) -> (Option<u32>, Vec<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/v1/", listener.local_addr().unwrap());
    let paths = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (asked, mut answers) = (paths.clone(), answers.to_vec());
    let server = tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let heard = read_request(&mut socket).await;
            let path = heard.request_line.split(' ').nth(1).unwrap().to_owned();
            let next = answers.iter().position(|(at, _)| *at == path);
            let answer = next.map_or(Answer::Status("404 Not Found", "{}"), |next| {
                Answer::Status("200 OK", answers.remove(next).1)
            });
            asked.lock().unwrap().push(path);
            answer_request(&mut socket, answer).await;
        }
    });
    let provider = AiProviderConfig {
        id: "local".into(),
        kind: "ollama".into(),
        display_name: "Local".into(),
        model: "gemma4".into(),
        endpoint: Some(endpoint),
        credential_ref: None,
        enabled: true,
        context_window: None,
        shown_models: Vec::new(),
        hidden_models: Vec::new(),
        key_state: None,
    };
    let window = GenAiStreamer.context_window(&provider).await;
    server.abort();
    let paths = paths.lock().unwrap().clone();
    (window, paths)
}

/// The answers of `/api/ps`, with and without the model, and of
/// `/api/show`, as <https://docs.ollama.com/api> has them. The model holds
/// 131,072 tokens at most and Ollama runs it with 32,768.
const RUNNING: &str = r#"{"models":[{"model":"other:latest","context_length":4096},
    {"name":"gemma4:latest","model":"gemma4:latest","context_length":32768}]}"#;
const IDLE: &str = r#"{"models":[]}"#;
const SHOWN: &str = r#"{"model_info":{"gemma4.context_length":131072}}"#;

#[tokio::test(flavor = "multi_thread")]
async fn ollama_says_how_many_tokens_it_runs_a_model_with() {
    let loaded = window_of_ollama(&[("/api/ps", RUNNING)]).await;
    assert_eq!(loaded, (Some(32_768), vec!["/api/ps".to_owned()]));

    // Ollama picks the size when it loads the model, never its maximum.
    let (window, asked) = window_of_ollama(&[
        ("/api/ps", IDLE),
        ("/api/show", SHOWN),
        ("/api/generate", r#"{"done":true,"done_reason":"load"}"#),
        ("/api/ps", RUNNING),
    ])
    .await;
    assert_eq!(window, Some(32_768));
    assert_eq!(asked, ["/api/ps", "/api/show", "/api/generate", "/api/ps"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_in_ollama_s_cloud_runs_with_its_maximum_and_isn_t_loaded() {
    let cloud = r#"{"remote_host":"https://ollama.com:443",
        "model_info":{"gemma4.embedding_length":2560,"gemma4.context_length":262144}}"#;
    let (window, asked) = window_of_ollama(&[("/api/ps", IDLE), ("/api/show", cloud)]).await;
    assert_eq!(window, Some(262_144));
    assert_eq!(asked, ["/api/ps", "/api/show"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ollama_that_doesn_t_say_the_size_reports_none() {
    // An older Ollama leaves the size out.
    let old = r#"{"models":[{"model":"gemma4:latest"}]}"#;
    let load = r#"{"done":true}"#;
    let answers = [
        ("/api/ps", old),
        ("/api/show", SHOWN),
        ("/api/generate", load),
        ("/api/ps", old),
    ];
    assert_eq!(window_of_ollama(&answers).await.0, None);
    assert_eq!(window_of_ollama(&[]).await.0, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_openai_style_provider_streams_an_answer_and_a_tool_call() {
    let provider = LocalProvider::start(Answer::Events(openai_answer())).await;
    let settings = settings("openai", &provider.endpoint);

    let events = events(stream(
        &settings.ai,
        vec![
            text("system", "Be brief."),
            text("user", "Add a task to plant."),
        ],
    ))
    .await;

    assert!(matches!(&events[0], AiStreamEvent::Started { model } if model.model == "test-model"));
    assert_eq!(answer_text(&events), "Adding it.");
    assert_eq!(
        tool_calls(&events),
        [AiToolCall {
            call_id: "call_1".into(),
            name: "add_task".into(),
            arguments: json!({ "title": "Plant" }),
        }]
    );
    let Some(AiStreamEvent::Completed { summary }) = events.last() else {
        panic!("the stream didn't complete: {events:?}");
    };
    assert_eq!(
        summary.usage,
        Some(AiUsage {
            prompt_tokens: Some(11),
            completion_tokens: Some(7),
            total_tokens: Some(18),
        })
    );
    assert!(
        matches!(summary.stop_reason, Some(AiStopReason::ToolCall { .. })),
        "{summary:?}"
    );

    let (heard, _) = provider.heard().await;
    assert_eq!(heard.request_line, "POST /v1/chat/completions HTTP/1.1");
    assert_eq!(
        heard.header("authorization"),
        Some(format!("Bearer {KEY}").as_str())
    );
    assert_eq!(heard.body["model"], "test-model");
    assert_eq!(heard.body["stream"], true);
    let roles: Vec<&str> = heard.body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|message| message["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, ["system", "user"]);
    let sent = heard.body["messages"].to_string();
    assert!(sent.contains("Add a task to plant."), "{sent}");
    assert_eq!(heard.body["tools"][0]["function"]["name"], "add_task");
    assert_eq!(
        heard.body["tools"][0]["function"]["parameters"]["required"],
        json!(["title"])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_anthropic_provider_streams_an_answer_and_a_tool_call() {
    let answer = vec![
        json!({
            "type": "message_start",
            "message": {
                "id": "msg_1",
                "type": "message",
                "role": "assistant",
                "model": "test-model",
                "content": [],
                "stop_reason": null,
                "usage": { "input_tokens": 11, "output_tokens": 0 },
            },
        }),
        json!({
            "type": "content_block_start",
            "index": 0,
            "content_block": { "type": "text", "text": "" },
        }),
        json!({
            "type": "content_block_delta",
            "index": 0,
            "delta": { "type": "text_delta", "text": "Adding " },
        }),
        json!({
            "type": "content_block_delta",
            "index": 0,
            "delta": { "type": "text_delta", "text": "it." },
        }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({
            "type": "content_block_start",
            "index": 1,
            "content_block": { "type": "tool_use", "id": "toolu_1", "name": "add_task", "input": {} },
        }),
        json!({
            "type": "content_block_delta",
            "index": 1,
            "delta": { "type": "input_json_delta", "partial_json": "{\"title\":" },
        }),
        json!({
            "type": "content_block_delta",
            "index": 1,
            "delta": { "type": "input_json_delta", "partial_json": "\"Plant\"}" },
        }),
        json!({ "type": "content_block_stop", "index": 1 }),
        json!({
            "type": "message_delta",
            "delta": { "stop_reason": "tool_use", "stop_sequence": null },
            "usage": { "output_tokens": 7 },
        }),
        json!({ "type": "message_stop" }),
    ];
    let provider = LocalProvider::start(Answer::Events(answer)).await;
    let settings = settings("anthropic", &provider.endpoint);

    let events = events(stream(
        &settings.ai,
        vec![
            text("system", "Be brief."),
            text("user", "Add a task to plant."),
        ],
    ))
    .await;

    assert_eq!(answer_text(&events), "Adding it.");
    assert_eq!(
        tool_calls(&events),
        [AiToolCall {
            call_id: "toolu_1".into(),
            name: "add_task".into(),
            arguments: json!({ "title": "Plant" }),
        }]
    );
    let Some(AiStreamEvent::Completed { summary }) = events.last() else {
        panic!("the stream didn't complete: {events:?}");
    };
    assert!(
        matches!(summary.stop_reason, Some(AiStopReason::ToolCall { .. })),
        "{summary:?}"
    );
    let usage = summary.usage.as_ref().unwrap();
    assert_eq!(
        (usage.prompt_tokens, usage.completion_tokens),
        (Some(11), Some(7))
    );

    let (heard, _) = provider.heard().await;
    assert_eq!(heard.request_line, "POST /v1/messages HTTP/1.1");
    assert_eq!(heard.header("x-api-key"), Some(KEY));
    assert!(heard.header("anthropic-version").is_some());
    assert_eq!(heard.body["stream"], true);
    assert_eq!(heard.body["system"], "Be brief.");
    assert_eq!(heard.body["tools"][0]["name"], "add_task");
}

#[tokio::test(flavor = "multi_thread")]
async fn anthropic_gets_one_cache_mark_and_the_images_of_a_user_message() {
    let answer = vec![
        json!({
            "type": "message_start",
            "message": {
                "id": "msg_1", "type": "message", "role": "assistant", "model": "test-model",
                "content": [], "stop_reason": null,
                "usage": { "input_tokens": 11, "output_tokens": 0 },
            },
        }),
        json!({ "type": "content_block_start", "index": 0,
                "content_block": { "type": "text", "text": "" } }),
        json!({ "type": "content_block_delta", "index": 0,
                "delta": { "type": "text_delta", "text": "A garden." } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "message_delta",
                "delta": { "stop_reason": "end_turn", "stop_sequence": null },
                "usage": { "output_tokens": 3 } }),
        json!({ "type": "message_stop" }),
    ];
    let provider = LocalProvider::start(Answer::Events(answer)).await;
    let settings = settings("anthropic", &provider.endpoint);
    let mut input = AiStreamInput {
        operation_id: OPERATION.into(),
        model: AiModelRef {
            provider_id: "local".into(),
            model: "test-model".into(),
        },
        messages: vec![
            text("system", "<identity>\nYou are Noura.\n</identity>"),
            text("system", "<environment>\nToday: 2026-11-16\n</environment>"),
            AiTransportMessage {
                role: "user".into(),
                content: vec![
                    AiContentPart::Text {
                        text: "What's in it?".into(),
                    },
                    AiContentPart::Image {
                        media_type: "image/png".into(),
                        data: "iVBORw0KGgo=".into(),
                    },
                ],
            },
        ],
        tools: None,
        reasoning: None,
        facts: AiModelFacts::default(),
        cache_after: Some(0),
        conversation: None,
    };
    let events = events(settings.ai.start_stream(input.clone()).unwrap()).await;
    assert_eq!(answer_text(&events), "A garden.");

    let (heard, _) = provider.heard().await;
    let body = &heard.body;
    assert_eq!(
        body.to_string().matches("\"cache_control\"").count(),
        1,
        "{body}"
    );
    assert_eq!(
        body["system"][0]["cache_control"]["type"], "ephemeral",
        "{body}"
    );
    assert_eq!(body["system"][1].get("cache_control"), None, "{body}");
    let image = &body["messages"][0]["content"][1];
    assert_eq!(image["type"], "image", "{body}");
    assert_eq!(image["source"]["media_type"], "image/png");
    assert_eq!(image["source"]["data"], "iVBORw0KGgo=");

    // An image of a type no provider takes never leaves.
    input.cache_after = None;
    let AiContentPart::Image { media_type, .. } = &mut input.messages[2].content[1] else {
        unreachable!();
    };
    *media_type = "image/tiff".into();
    let refused = settings.ai.start_stream(input).err().expect("refused");
    assert_eq!(refused.code, "message_content_invalid");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gemini_provider_streams_an_answer_and_a_tool_call() {
    let chunk = |parts: Value, finish: Option<&str>| {
        let mut candidate = json!({ "content": { "role": "model", "parts": parts }, "index": 0 });
        if let Some(finish) = finish {
            candidate["finishReason"] = json!(finish);
        }
        json!({ "candidates": [candidate], "modelVersion": "test-model" })
    };
    let mut last = chunk(
        json!([{ "functionCall": { "name": "add_task", "args": { "title": "Plant" } } }]),
        Some("STOP"),
    );
    last["usageMetadata"] =
        json!({ "promptTokenCount": 11, "candidatesTokenCount": 7, "totalTokenCount": 18 });
    let provider = LocalProvider::start(Answer::Events(vec![
        chunk(json!([{ "text": "Adding " }]), None),
        chunk(json!([{ "text": "it." }]), None),
        last,
    ]))
    .await;
    let settings = settings("gemini", &provider.endpoint);

    let events = events(stream(
        &settings.ai,
        vec![
            text("system", "Be brief."),
            text("user", "Add a task to plant."),
        ],
    ))
    .await;

    assert_eq!(answer_text(&events), "Adding it.");
    let calls = tool_calls(&events);
    assert_eq!(calls.len(), 1, "{events:?}");
    assert_eq!(calls[0].name, "add_task");
    assert_eq!(calls[0].arguments, json!({ "title": "Plant" }));
    assert!(matches!(
        events.last(),
        Some(AiStreamEvent::Completed { .. })
    ));
    let (heard, _) = provider.heard().await;
    assert_eq!(
        heard.request_line,
        "POST /v1/models/test-model:streamGenerateContent?alt=sse HTTP/1.1"
    );
    assert_eq!(heard.header("x-goog-api-key"), Some(KEY));
    let sent = heard.body.to_string();
    assert!(sent.contains("Be brief."), "{sent}");
    assert!(sent.contains("add_task"), "{sent}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_openai_responses_provider_streams_an_answer_and_a_tool_call() {
    let call = json!({
        "type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "add_task",
        "arguments": "{\"title\":\"Plant\"}", "status": "completed",
    });
    let provider = LocalProvider::start(Answer::Events(vec![
        json!({ "type": "response.created", "response": { "id": "resp_1", "status": "in_progress", "model": "test-model", "output": [] } }),
        json!({ "type": "response.output_text.delta", "output_index": 0, "content_index": 0, "delta": "Adding " }),
        json!({ "type": "response.output_text.delta", "output_index": 0, "content_index": 0, "delta": "it." }),
        json!({ "type": "response.output_item.done", "output_index": 1, "item": call }),
        json!({
            "type": "response.completed",
            "response": {
                "id": "resp_1", "status": "completed", "model": "test-model",
                "output": [
                    { "type": "message", "id": "msg_1", "role": "assistant", "status": "completed",
                      "content": [{ "type": "output_text", "text": "Adding it.", "annotations": [] }] },
                    call,
                ],
                "usage": { "input_tokens": 11, "output_tokens": 7, "total_tokens": 18 },
            },
        }),
    ]))
    .await;
    let settings = settings("openai_resp", &provider.endpoint);

    let events = events(stream(
        &settings.ai,
        vec![text("user", "Add a task to plant.")],
    ))
    .await;

    assert_eq!(answer_text(&events), "Adding it.");
    let calls = tool_calls(&events);
    assert_eq!(calls.len(), 1, "{events:?}");
    assert_eq!(calls[0].call_id, "call_1");
    assert_eq!(calls[0].arguments, json!({ "title": "Plant" }));
    assert!(matches!(
        events.last(),
        Some(AiStreamEvent::Completed { .. })
    ));
    let (heard, _) = provider.heard().await;
    assert_eq!(heard.request_line, "POST /v1/responses HTTP/1.1");
    assert_eq!(
        heard.header("authorization"),
        Some(format!("Bearer {KEY}").as_str())
    );
    assert_eq!(heard.body["store"], false);
    assert_eq!(heard.body["stream"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_next_request_carries_the_tool_call_and_its_result() {
    let provider = LocalProvider::start(Answer::Events(vec![
        openai_delta(
            json!({ "role": "assistant", "content": "Done." }),
            Value::Null,
        ),
        openai_delta(json!({}), json!("stop")),
        json!("data: [DONE]"),
    ]))
    .await;
    let settings = settings("openai", &provider.endpoint);

    let events = events(stream(
        &settings.ai,
        vec![
            text("user", "Add a task to plant."),
            AiTransportMessage {
                role: "assistant".into(),
                content: vec![AiContentPart::ToolCall {
                    call_id: "call_1".into(),
                    name: "add_task".into(),
                    arguments: json!({ "title": "Plant" }),
                }],
            },
            AiTransportMessage {
                role: "tool".into(),
                content: vec![AiContentPart::ToolResult {
                    call_id: "call_1".into(),
                    name: Some("add_task".into()),
                    content: "Added.".into(),
                }],
            },
        ],
    ))
    .await;

    assert_eq!(answer_text(&events), "Done.");
    assert!(matches!(
        events.last(),
        Some(AiStreamEvent::Completed { summary })
            if matches!(summary.stop_reason, Some(AiStopReason::Completed { .. }))
    ));
    let (heard, _) = provider.heard().await;
    let messages = heard.body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 3, "{messages:?}");
    let call = &messages[1]["tool_calls"][0];
    assert_eq!(call["id"], "call_1");
    assert_eq!(call["function"]["name"], "add_task");
    let arguments: Value =
        serde_json::from_str(call["function"]["arguments"].as_str().unwrap()).unwrap();
    assert_eq!(arguments, json!({ "title": "Plant" }));
    assert_eq!(messages[2]["role"], "tool");
    assert_eq!(messages[2]["tool_call_id"], "call_1");
    assert_eq!(messages[2]["content"], "Added.");
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_ends_the_stream_and_closes_the_connection_to_the_provider() {
    let provider = LocalProvider::start(Answer::EventsThenWait(vec![openai_delta(
        json!({ "role": "assistant", "content": "A long" }),
        Value::Null,
    )]))
    .await;
    let settings = settings("openai", &provider.endpoint);
    let mut operation = stream(&settings.ai, vec![text("user", "Write a lot.")]);
    let mut sequence = 1;
    assert!(matches!(
        next(&mut operation, &mut sequence).await,
        AiStreamEvent::Started { .. }
    ));
    let first = next(&mut operation, &mut sequence).await;
    assert!(
        matches!(&first, AiStreamEvent::TextDelta { text } if text == "A long"),
        "{first:?}"
    );

    assert!(settings.ai.cancel_stream(OPERATION).unwrap().cancelled);

    assert!(matches!(
        next(&mut operation, &mut sequence).await,
        AiStreamEvent::Cancelled
    ));
    let (_, closed) = provider.heard().await;
    assert!(closed, "the request kept running after Stop");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_key_reaches_you_as_a_plain_error_without_the_providers_details() {
    let provider = LocalProvider::start(Answer::Status(
        "401 Unauthorized",
        r#"{"error":{"message":"bad key, ask support-internal-detail"}}"#,
    ))
    .await;
    let settings = settings("openai", &provider.endpoint);

    let events = events(stream(&settings.ai, vec![text("user", "Hello.")])).await;

    let Some(AiStreamEvent::Error { error }) = events.last() else {
        panic!("the stream didn't fail: {events:?}");
    };
    assert_eq!(error.code, "provider_auth_failed");
    let shown = serde_json::to_string(error).unwrap();
    assert!(!shown.contains("support-internal-detail"), "{shown}");
    assert!(!shown.contains(KEY), "{shown}");
    provider.heard().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_that_breaks_mid_answer_fails_the_stream_and_keeps_what_arrived() {
    let (gone, cut) = oneshot::channel::<()>();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/v1/", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        read_request(&mut socket).await;
        // A chunked body that ends without its last chunk reads as a broken
        // connection, which a server that crashes leaves behind.
        let event = format!(
            "data: {}\n\n",
            openai_delta(
                json!({ "role": "assistant", "content": "Half" }),
                Value::Null
            )
        );
        let response = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\
             transfer-encoding: chunked\r\n\r\n{:x}\r\n{event}\r\n",
            event.len()
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        cut.await.ok();
    });
    let settings = settings("openai", &endpoint);
    let mut operation = stream(&settings.ai, vec![text("user", "Hello.")]);
    let mut sequence = 1;
    next(&mut operation, &mut sequence).await;
    let first = next(&mut operation, &mut sequence).await;
    assert!(
        matches!(&first, AiStreamEvent::TextDelta { text } if text == "Half"),
        "{first:?}"
    );

    drop(gone);
    server.await.unwrap();

    let last = next(&mut operation, &mut sequence).await;
    let AiStreamEvent::Error { error } = last else {
        panic!("the stream didn't fail: {last:?}");
    };
    assert_eq!(error.code, "provider_connection_lost");
}

/// The body of a request to a provider of `kind` for `model`.
async fn sent(kind: &str, model: &str, reasoning: AiReasoning, facts: AiModelFacts) -> Value {
    let provider = LocalProvider::start(Answer::Status("400 Bad Request", "{}")).await;
    let settings = settings(kind, &provider.endpoint);
    let operation = settings
        .ai
        .start_stream(AiStreamInput {
            operation_id: OPERATION.into(),
            model: AiModelRef {
                provider_id: "local".into(),
                model: model.into(),
            },
            messages: vec![text("user", "Hello.")],
            tools: None,
            reasoning: Some(reasoning),
            facts,
            cache_after: None,
            conversation: None,
        })
        .unwrap();
    events(operation).await;
    provider.heard().await.0.body
}

/// A model `genai` has no rules for still gets the level by its name.
#[tokio::test(flavor = "multi_thread")]
async fn each_level_reaches_a_model_nothing_here_knows() {
    let facts = AiModelFacts {
        named_levels: true,
        max_output: Some(128_000),
    };
    for (reasoning, level) in [
        (AiReasoning::Low, "low"),
        (AiReasoning::High, "high"),
        (AiReasoning::XHigh, "xhigh"),
        (AiReasoning::Max, "max"),
    ] {
        for model in ["claude-sonnet-7", "claude-quill-1"] {
            let body = sent("anthropic", model, reasoning, facts).await;
            assert_eq!(body["model"], model);
            assert_eq!(body["output_config"], json!({ "effort": level }), "{body}");
            assert_eq!(body["thinking"]["type"], "adaptive", "{body}");
            assert_eq!(body["thinking"].get("budget_tokens"), None);
            assert_eq!(body["max_tokens"], 128_000);
        }
        let body = sent("openai", "quill-1", reasoning, facts).await;
        assert_eq!(body["reasoning_effort"], level, "{body}");
        let body = sent("openai_resp", "quill-1", reasoning, facts).await;
        assert_eq!(body["reasoning"]["effort"], level, "{body}");
        let body = sent("gemini", "gemini-quill", reasoning, facts).await;
        assert_eq!(
            body["generationConfig"]["thinkingConfig"],
            json!({ "thinkingLevel": level.to_uppercase(), "includeThoughts": true }),
            "{body}"
        );
    }
    let body = sent("anthropic", "claude-quill-1", AiReasoning::Zero, facts).await;
    assert_eq!(body["thinking"], json!({ "type": "disabled" }));
    assert_eq!(body.get("output_config"), None);
}

/// `genai` reads an effort off the end of a model's name when a request
/// asks for none, which would ask for another model.
#[tokio::test(flavor = "multi_thread")]
async fn a_model_whose_name_ends_like_a_level_keeps_its_name() {
    for (kind, model) in [
        ("openai", "qwen4-max"),
        ("openai", "gpt-5.1-codex-max"),
        ("openai_resp", "fugu-max"),
        ("anthropic", "qwen4-max"),
    ] {
        let provider = LocalProvider::start(Answer::Status("400 Bad Request", "{}")).await;
        let settings = settings(kind, &provider.endpoint);
        let operation = settings
            .ai
            .start_stream(AiStreamInput {
                operation_id: OPERATION.into(),
                model: AiModelRef {
                    provider_id: "local".into(),
                    model: model.into(),
                },
                messages: vec![text("user", "Hello.")],
                tools: None,
                reasoning: None,
                facts: AiModelFacts::default(),
                cache_after: None,
                conversation: None,
            })
            .unwrap();
        events(operation).await;
        let body = provider.heard().await.0.body;
        assert_eq!(body["model"], model, "{body}");
        assert_eq!(body.get("reasoning_effort"), None, "{body}");
        assert_eq!(body["reasoning"].get("effort"), None, "{body}");
        assert_eq!(body.get("thinking"), None, "{body}");
        assert_eq!(body.get("output_config"), None, "{body}");
    }
}

#[test]
fn lm_studio_normalizes_endpoints_and_rejects_non_local_http() {
    use local_core::{
        LM_STUDIO_DEFAULT_ENDPOINT, LM_STUDIO_KIND, normalize_lm_studio_endpoint,
        validate_lm_studio_endpoint,
    };

    for (raw, expected) in [
        (None, LM_STUDIO_DEFAULT_ENDPOINT),
        (Some(""), LM_STUDIO_DEFAULT_ENDPOINT),
        (Some("   "), LM_STUDIO_DEFAULT_ENDPOINT),
        (Some("http://localhost:1234"), "http://localhost:1234/v1/"),
        (Some("http://localhost:1234/"), "http://localhost:1234/v1/"),
        (
            Some("http://localhost:1234/v1"),
            "http://localhost:1234/v1/",
        ),
        (
            Some("http://localhost:1234/v1/"),
            "http://localhost:1234/v1/",
        ),
        (Some("http://127.0.0.1:1234"), "http://127.0.0.1:1234/v1/"),
        (Some("http://[::1]:1234/v1"), "http://[::1]:1234/v1/"),
        (
            Some("https://lm.example.com/proxy"),
            "https://lm.example.com/proxy/v1/",
        ),
        (
            Some("https://lm.example.com/proxy/v1"),
            "https://lm.example.com/proxy/v1/",
        ),
    ] {
        assert_eq!(
            normalize_lm_studio_endpoint(raw, "test").unwrap(),
            expected,
            "{raw:?}"
        );
        assert_eq!(
            validate_lm_studio_endpoint(raw, "test").unwrap(),
            expected,
            "{raw:?}"
        );
    }

    for insecure in ["http://192.168.1.20:1234", "http://api.example.com/v1"] {
        let error = validate_lm_studio_endpoint(Some(insecure), "test").unwrap_err();
        assert_eq!(error.code, "endpoint_insecure", "{insecure}");
    }
    for invalid in ["not-a-url", "ftp://localhost:1234"] {
        let error = validate_lm_studio_endpoint(Some(invalid), "test").unwrap_err();
        assert_eq!(error.code, "endpoint_invalid", "{invalid}");
    }

    // Saving an LM Studio provider normalizes its endpoint and persists cleanly.
    let folder = tempfile::tempdir().unwrap();
    let config = folder.path().join("providers.json");
    let ai = AiFoundation::open_with(&config, Arc::new(MemoryCredentials::new())).unwrap();
    ai.save_provider(AiProviderConfig {
        id: "lm".into(),
        kind: LM_STUDIO_KIND.into(),
        display_name: "LM Studio".into(),
        model: "qwen2.5-7b-instruct".into(),
        endpoint: Some("http://localhost:1234".into()),
        credential_ref: None,
        enabled: true,
        context_window: None,
        shown_models: Vec::new(),
        hidden_models: Vec::new(),
        key_state: None,
    })
    .unwrap();
    drop(ai);
    let reopened = AiFoundation::open_with(&config, Arc::new(MemoryCredentials::new())).unwrap();
    let saved = reopened.list_providers().unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].kind, LM_STUDIO_KIND);
    assert_eq!(
        saved[0].endpoint.as_deref(),
        Some(LM_STUDIO_DEFAULT_ENDPOINT)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn lm_studio_lists_models_without_and_with_an_optional_key() {
    use local_core::LM_STUDIO_KIND;

    let body = r#"{"object":"list","data":[
        {"id":"qwen2.5-7b-instruct","object":"model"},
        {"id":"llama-3.2-3b-instruct","object":"model"},
        {"id":"qwen2.5-7b-instruct","object":"model"},
        {"id":"   ","object":"model"},
        {"id":"bad\nmodel","object":"model"}
    ]}"#;

    // Without an API key, with an endpoint lacking `/v1`.
    let server = LocalProvider::start(Answer::Status("200 OK", body)).await;
    let bare_endpoint = server.endpoint.strip_suffix("/v1/").unwrap().to_owned();
    let provider = AiProviderConfig {
        id: "lm".into(),
        kind: LM_STUDIO_KIND.into(),
        display_name: "LM Studio".into(),
        model: "qwen2.5-7b-instruct".into(),
        endpoint: Some(bare_endpoint),
        credential_ref: None,
        enabled: true,
        context_window: None,
        shown_models: Vec::new(),
        hidden_models: Vec::new(),
        key_state: None,
    };
    let listed = GenAiStreamer.list_models(&provider, None).await.unwrap();
    assert_eq!(listed, ["qwen2.5-7b-instruct", "llama-3.2-3b-instruct"]);
    let (heard, _) = server.heard().await;
    assert_eq!(heard.request_line, "GET /v1/models HTTP/1.1");
    assert_eq!(heard.header("authorization"), None);

    // With an optional API key.
    let server = LocalProvider::start(Answer::Status("200 OK", body)).await;
    let authed_provider = AiProviderConfig {
        endpoint: Some(server.endpoint.clone()),
        ..provider.clone()
    };
    let listed = GenAiStreamer
        .list_models(&authed_provider, Some("lm-secret"))
        .await
        .unwrap();
    assert_eq!(listed, ["qwen2.5-7b-instruct", "llama-3.2-3b-instruct"]);
    let (heard, _) = server.heard().await;
    assert_eq!(heard.request_line, "GET /v1/models HTTP/1.1");
    assert_eq!(heard.header("authorization"), Some("Bearer lm-secret"));

    // An unauthorized server surfaces provider_auth_failed.
    let server = LocalProvider::start(Answer::Status(
        "401 Unauthorized",
        r#"{"error":{"message":"invalid token"}}"#,
    ))
    .await;
    let err = GenAiStreamer
        .list_models(
            &AiProviderConfig {
                endpoint: Some(server.endpoint.clone()),
                ..provider.clone()
            },
            Some("wrong"),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, "provider_auth_failed");
    server.heard().await;

    // A stopped local server surfaces provider_not_running.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let err = GenAiStreamer
        .list_models(
            &AiProviderConfig {
                endpoint: Some(dead),
                ..provider
            },
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, "provider_not_running");
}

#[tokio::test(flavor = "multi_thread")]
async fn lm_studio_streams_without_a_key_and_with_an_optional_key() {
    use local_core::LM_STUDIO_KIND;

    // Without a key, with a bare address missing `/v1`.
    let provider = LocalProvider::start(Answer::Events(openai_answer())).await;
    let bare = provider.endpoint.strip_suffix("/v1/").unwrap().to_owned();
    let folder = tempfile::tempdir().unwrap();
    let ai = AiFoundation::open_with(
        folder.path().join("providers.json"),
        Arc::new(MemoryCredentials::new()),
    )
    .unwrap();
    ai.save_provider(AiProviderConfig {
        id: "local".into(),
        kind: LM_STUDIO_KIND.into(),
        display_name: "LM Studio".into(),
        model: "test-model".into(),
        endpoint: Some(bare),
        credential_ref: None,
        enabled: true,
        context_window: None,
        shown_models: Vec::new(),
        hidden_models: Vec::new(),
        key_state: None,
    })
    .unwrap();

    let received = events(stream(&ai, vec![text("user", "Add a task to plant.")])).await;
    assert_eq!(answer_text(&received), "Adding it.");
    assert_eq!(tool_calls(&received).len(), 1);
    let (heard, _) = provider.heard().await;
    assert_eq!(heard.request_line, "POST /v1/chat/completions HTTP/1.1");
    assert_eq!(heard.header("authorization"), None);

    // With an optional key set, Bearer authorization is sent.
    let provider = LocalProvider::start(Answer::Events(openai_answer())).await;
    ai.save_provider(AiProviderConfig {
        id: "local".into(),
        kind: LM_STUDIO_KIND.into(),
        display_name: "LM Studio".into(),
        model: "test-model".into(),
        endpoint: Some(provider.endpoint.clone()),
        credential_ref: None,
        enabled: true,
        context_window: None,
        shown_models: Vec::new(),
        hidden_models: Vec::new(),
        key_state: None,
    })
    .unwrap();
    ai.set_credential("local", KEY).unwrap();

    let received = events(stream(&ai, vec![text("user", "Add a task to plant.")])).await;
    assert_eq!(answer_text(&received), "Adding it.");
    let (heard, _) = provider.heard().await;
    assert_eq!(heard.request_line, "POST /v1/chat/completions HTTP/1.1");
    assert_eq!(
        heard.header("authorization"),
        Some(format!("Bearer {KEY}").as_str())
    );
}
