//! Noura's tools reach every provider as Noura defines them. Some
//! providers have tools of their own that run on their servers, and one of
//! those in place of Noura's would run with no approval, no step in the
//! chat and nothing in the chat's file for the next answer to read.

use local_core::{
    AI_PROVIDER_KINDS, AiContentPart, AiModelRef, AiStreamInput, AiStreamOperation,
    AiToolDefinition, AiTransportMessage,
};
use serde_json::{Value, json};

use super::ai_provider::{
    Answer, LocalProvider, OPERATION, Settings, events, settings, text, tool_calls,
};

const DESCRIPTION: &str = "Search the web from Noura.";

/// A request that offers `web_search`, after a turn that called it.
fn ask(settings: &Settings) -> AiStreamOperation {
    ask_after(settings, json!({ "query": "latest Rust" }))
}

/// The same request, when the earlier call had `arguments`.
fn ask_after(settings: &Settings, arguments: Value) -> AiStreamOperation {
    let messages = vec![
        text("user", "What's the latest Rust?"),
        AiTransportMessage {
            role: "assistant".into(),
            content: vec![AiContentPart::ToolCall {
                call_id: "call_1".into(),
                name: "web_search".into(),
                arguments,
            }],
        },
        AiTransportMessage {
            role: "tool".into(),
            content: vec![AiContentPart::ToolResult {
                call_id: "call_1".into(),
                name: Some("web_search".into()),
                content: "Rust 1.100.1".into(),
            }],
        },
        text("assistant", "It's 1.100.1."),
        text("user", "Did you search?"),
    ];
    let input = AiStreamInput {
        operation_id: OPERATION.into(),
        model: AiModelRef {
            provider_id: "local".into(),
            model: "test-model".into(),
        },
        messages,
        tools: Some(vec![AiToolDefinition {
            name: "web_search".into(),
            description: Some(DESCRIPTION.into()),
            input_schema: json!({
                "type": "object",
                "properties": { "query": { "type": "string" } },
                "required": ["query"],
            }),
        }]),
        reasoning: None,
        facts: local_core::AiModelFacts::default(),
        cache_after: None,
        conversation: None,
    };
    settings.ai.start_stream(input).unwrap()
}

/// What a provider of `kind` gets, and the name it has for the tool.
async fn sent(kind: &str) -> (Value, String) {
    let provider = LocalProvider::start(Answer::Status("400 Bad Request", "{}")).await;
    let settings = settings(kind, &provider.endpoint);
    events(ask(&settings)).await;
    let (heard, _) = provider.heard().await;
    let tool = find(&heard.body["tools"], &|value| {
        value["description"] == DESCRIPTION && value["name"].is_string()
    })
    .unwrap_or_else(|| panic!("{kind} never got Noura's tool: {}", heard.body["tools"]));
    let name = tool["name"].as_str().unwrap().to_owned();
    assert!(
        tool.to_string().contains(r#""query""#),
        "{kind} got no schema: {tool}"
    );
    (heard.body, name)
}

/// The first object in `value`, however deep, that `is` accepts.
fn find<'a>(value: &'a Value, is: &dyn Fn(&Value) -> bool) -> Option<&'a Value> {
    match value {
        Value::Object(fields) => is(value)
            .then_some(value)
            .or_else(|| fields.values().find_map(|value| find(value, is))),
        Value::Array(values) => values.iter().find_map(|value| find(value, is)),
        _ => None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_provider_gets_noura_s_own_web_search() {
    // `genai` sends Cohere no tools at all.
    let kinds = AI_PROVIDER_KINDS
        .iter()
        .filter(|(kind, _)| *kind != "cohere");
    for (kind, _) in kinds {
        let (body, name) = sent(kind).await;
        assert_eq!(
            body["tools"].as_array().map(Vec::len),
            Some(1),
            "{kind}: {}",
            body["tools"]
        );
        // The earlier call goes by the name the tool has in this request.
        let called = find(&body, &|value| {
            value["name"] == name.as_str() && value["description"].is_null()
        });
        assert!(called.is_some(), "{kind} lost the earlier search: {body}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_provider_s_call_comes_back_by_noura_s_name() {
    let (_, name) = sent("anthropic").await;
    let anthropic = vec![
        json!({ "type": "message_start", "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": "test-model",
            "content": [], "stop_reason": null,
            "usage": { "input_tokens": 11, "output_tokens": 0 },
        } }),
        json!({ "type": "content_block_start", "index": 0, "content_block": {
            "type": "tool_use", "id": "call_2", "name": name, "input": {},
        } }),
        json!({ "type": "content_block_delta", "index": 0, "delta": {
            "type": "input_json_delta", "partial_json": r#"{"query":"Rust"}"#,
        } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "message_delta",
                "delta": { "stop_reason": "tool_use", "stop_sequence": null },
                "usage": { "output_tokens": 30 } }),
        json!({ "type": "message_stop" }),
    ];
    let provider = LocalProvider::start(Answer::Events(anthropic)).await;
    let settings = settings("anthropic", &provider.endpoint);
    let calls = tool_calls(&events(ask(&settings)).await);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].name, "web_search");
    assert_eq!(calls[0].arguments, json!({ "query": "Rust" }));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_by_the_old_name_still_reaches_noura_s_search() {
    let anthropic = vec![
        json!({ "type": "message_start", "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": "test-model",
            "content": [], "stop_reason": null,
            "usage": { "input_tokens": 11, "output_tokens": 0 },
        } }),
        json!({ "type": "content_block_start", "index": 0, "content_block": {
            "type": "tool_use", "id": "call_2", "name": "web_search", "input": {},
        } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "message_delta",
                "delta": { "stop_reason": "tool_use", "stop_sequence": null },
                "usage": { "output_tokens": 30 } }),
        json!({ "type": "message_stop" }),
    ];
    let provider = LocalProvider::start(Answer::Events(anthropic)).await;
    let settings = settings("anthropic", &provider.endpoint);
    let calls = tool_calls(&events(ask(&settings)).await);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].name, "web_search");
}

/// An answer that hits its length limit can leave a call with half its
/// arguments, which the chat keeps as text.
#[tokio::test(flavor = "multi_thread")]
async fn a_saved_call_without_whole_arguments_goes_back_with_an_object() {
    for arguments in [json!(r#"{"query":"lat"#), Value::Null] {
        for (kind, field) in [("anthropic", "input"), ("gemini", "args")] {
            let provider = LocalProvider::start(Answer::Status("400 Bad Request", "{}")).await;
            let settings = settings(kind, &provider.endpoint);
            events(ask_after(&settings, arguments.clone())).await;
            let (heard, _) = provider.heard().await;
            let call = find(&heard.body, &|value| {
                value["name"] == "noura_web_search" && value.get(field).is_some()
            })
            .unwrap_or_else(|| panic!("{kind} lost the call: {}", heard.body));
            assert_eq!(call[field], json!({}), "{kind}, {arguments}");
        }
    }
}
