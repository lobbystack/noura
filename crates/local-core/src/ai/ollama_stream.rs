//! Chats with Ollama through its own API
//! (<https://docs.ollama.com/api/chat>). `genai` speaks it too, but leaves
//! out what pairs a tool's result with its call: the call's ID on both, and
//! the tool's name on the result. Without them, a model that calls one tool
//! twice has only the order to go by. Also how many tokens it runs a model
//! with, which `genai` doesn't ask.

use serde_json::json;

use super::genai_streamer::{called_name, object_arguments, sent_name};
use super::*;

/// Where Ollama listens when the provider names no address.
const LOCAL: &str = "http://localhost:11434";

/// Where the Ollama server at `endpoint` takes requests of the kind `path`.
/// Settings fill in the address of its OpenAI-style interface, which ends
/// with `/v1/`; its own API sits beside that.
fn address(endpoint: &str, path: &str) -> String {
    let server = endpoint.trim_end_matches('/');
    let server = server.strip_suffix("/v1").unwrap_or(server);
    format!("{}/api/{path}", server.trim_end_matches('/'))
}

/// How long the server may take to say what it knows of a model.
const PATIENCE: Duration = Duration::from_secs(15);

/// How many tokens the Ollama server of `provider` runs its model with.
///
/// That is often much less than the model's maximum: Ollama picks a size
/// from the computer's memory unless you set one, and knows it only once
/// the model is loaded (<https://docs.ollama.com/context-length>). A model
/// that isn't gets loaded, as the next message would do. A model in Ollama's
/// cloud always runs with its maximum.
pub(super) async fn context_window(provider: &AiProviderConfig) -> Option<u32> {
    let endpoint = provider.endpoint.as_deref().unwrap_or(LOCAL);
    let http = reqwest::Client::builder()
        .connect_timeout(PATIENCE)
        .build()
        .ok()?;
    if let Some(window) = loaded_window(&http, endpoint, &provider.model).await {
        return Some(window);
    }
    let model = json!({ "model": provider.model, "stream": false });
    let asked = |path: &str| http.post(address(endpoint, path)).json(&model);
    let shown = read(asked("show").timeout(PATIENCE)).await?;
    if shown.get("remote_host").is_some() {
        return shown
            .get("model_info")?
            .as_object()?
            .iter()
            .find_map(|(key, value)| key.ends_with(".context_length").then(|| tokens(value))?);
    }
    // Without a prompt, Ollama only loads the model.
    read(asked("generate")).await?;
    loaded_window(&http, endpoint, &provider.model).await
}

/// The size `model` runs with, if the server has it loaded and says.
async fn loaded_window(http: &reqwest::Client, endpoint: &str, model: &str) -> Option<u32> {
    let running = read(http.get(address(endpoint, "ps")).timeout(PATIENCE)).await?;
    let models = running.get("models")?.as_array()?;
    let latest = format!("{model}:latest");
    let found = models.iter().find(|running| {
        let name = running.get("model").or_else(|| running.get("name"));
        name.and_then(Value::as_str).is_some_and(|name| {
            name.eq_ignore_ascii_case(model) || name.eq_ignore_ascii_case(&latest)
        })
    })?;
    tokens(found.get("context_length")?)
}

async fn read(request: reqwest::RequestBuilder) -> Option<Value> {
    let response = request.send().await.ok()?.error_for_status().ok()?;
    response.json().await.ok()
}

fn tokens(value: &Value) -> Option<u32> {
    let tokens = u32::try_from(value.as_u64()?).ok()?;
    (tokens > 0).then_some(tokens)
}

/// Stream an answer from the Ollama server `request`'s provider names.
pub(super) async fn stream(request: ResolvedAiStreamRequest) -> Result<AiProviderEventStream> {
    let kind = request.provider.kind.clone();
    let endpoint = request.provider.endpoint.as_deref().unwrap_or(LOCAL);
    let http = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| failures::failure_error(failures::PROVIDER_UNREACHABLE, "ai_stream"))?;
    let response = http
        .post(address(endpoint, "chat"))
        .json(&request_body(&request))
        .send()
        .await
        .map_err(|error| failures::of_reqwest(&error).into_error(&kind, "ai_stream"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let mut failure = serde_json::from_str(&body)
            .map(|body| failure_of(&body))
            .unwrap_or_default();
        failure.status = Some(status.as_u16());
        return Err(failure.into_error(&kind, "ai_stream"));
    }
    let state = Parser {
        kind,
        buffer: Vec::new(),
        calls: Vec::new(),
        done: false,
    };
    let bytes = response.bytes_stream();
    let stream = futures::stream::unfold((bytes, state), |(mut bytes, mut state)| async move {
        if state.done {
            return None;
        }
        let events = match bytes.next().await {
            Some(Ok(chunk)) => state.take(&chunk),
            Some(Err(error)) => {
                state.done = true;
                let error = failures::of_reqwest(&error).into_error(&state.kind, "ai_stream");
                vec![Err(error)]
            }
            None => {
                // The last line may come without its line break.
                let events = state.take(b"\n");
                state.done = true;
                events
            }
        };
        Some((futures::stream::iter(events), (bytes, state)))
    })
    .flatten();
    Ok(Box::pin(stream))
}

/// What an error body of Ollama's, `{"error": "…"}`, describes.
fn failure_of(body: &Value) -> failures::ProviderFailure {
    match body.get("error").and_then(Value::as_str) {
        Some(message) => failures::ProviderFailure::from_body(&json!({ "message": message })),
        None => failures::ProviderFailure::from_body(body),
    }
}

/// The request body: the model, the conversation and the tools.
pub(super) fn request_body(request: &ResolvedAiStreamRequest) -> Value {
    let messages: Vec<Value> = request.messages.iter().map(message).collect();
    let mut body = json!({
        "model": request.provider.model,
        "stream": true,
        "messages": messages,
    });
    if !request.tools.is_empty() {
        let tools = request.tools.iter().map(|tool| {
            let mut function = json!({
                "name": sent_name(tool.name.clone()),
                "parameters": tool.input_schema,
            });
            if let Some(description) = &tool.description {
                function["description"] = json!(description);
            }
            json!({ "type": "function", "function": function })
        });
        body["tools"] = tools.collect();
    }
    if let Some(reasoning) = request.reasoning {
        body["think"] = match reasoning {
            AiReasoning::Zero => json!(false),
            AiReasoning::Minimal | AiReasoning::Low => json!("low"),
            AiReasoning::Medium => json!("medium"),
            AiReasoning::High | AiReasoning::XHigh | AiReasoning::Max => json!("high"),
        };
    }
    body
}

fn message(message: &AiTransportMessage) -> Value {
    let mut written = json!({ "role": message.role });
    let mut text = String::new();
    let mut images = Vec::new();
    let mut calls = Vec::new();
    for part in &message.content {
        match part {
            AiContentPart::Text { text: more } => text.push_str(more),
            AiContentPart::Image { data, .. } => images.push(json!(data)),
            AiContentPart::ToolCall {
                call_id,
                name,
                arguments,
            } => calls.push(json!({
                "id": call_id,
                "function": {
                    "name": sent_name(name.clone()),
                    "arguments": object_arguments(arguments.clone()),
                },
            })),
            AiContentPart::ToolResult {
                call_id,
                name,
                content,
            } => {
                text.push_str(content);
                written["tool_call_id"] = json!(call_id);
                if let Some(name) = name {
                    written["tool_name"] = json!(sent_name(name.clone()));
                }
            }
            // Ollama takes no reasoning back.
            AiContentPart::Thought { .. } => {}
        }
    }
    if !text.is_empty() {
        written["content"] = json!(text);
    }
    if !images.is_empty() {
        written["images"] = json!(images);
    }
    if !calls.is_empty() {
        written["tool_calls"] = json!(calls);
    }
    written
}

/// The answer, one JSON object a line.
struct Parser {
    kind: String,
    /// The start of a line whose end hasn't come.
    buffer: Vec<u8>,
    calls: Vec<AiToolCall>,
    done: bool,
}

impl Parser {
    /// The events of the lines that `chunk` completes.
    fn take(&mut self, chunk: &[u8]) -> Vec<Result<AiProviderStreamEvent>> {
        self.buffer.extend_from_slice(chunk);
        let mut events = Vec::new();
        while !self.done
            && let Some(end) = self.buffer.iter().position(|byte| *byte == b'\n')
        {
            let line: Vec<u8> = self.buffer.drain(..=end).collect();
            if line.trim_ascii().is_empty() {
                continue;
            }
            match serde_json::from_slice(&line) {
                Ok(line) => self.line(&line, &mut events),
                Err(_) => {
                    self.done = true;
                    let failure = failures::ProviderFailure::default();
                    events.push(Err(failure.into_error(&self.kind, "ai_stream")));
                }
            }
        }
        events
    }

    fn line(&mut self, line: &Value, events: &mut Vec<Result<AiProviderStreamEvent>>) {
        if line.get("error").is_some() {
            self.done = true;
            events.push(Err(failure_of(line).into_error(&self.kind, "ai_stream")));
            return;
        }
        let text = |field: &str| {
            let text = line.pointer(field).and_then(Value::as_str);
            text.filter(|text| !text.is_empty()).map(str::to_owned)
        };
        if let Some(thought) =
            text("/message/thinking").or_else(|| text("/message/reasoning_content"))
        {
            events.push(Ok(AiProviderStreamEvent::ThoughtDelta(thought)));
        }
        if let Some(text) = text("/message/content") {
            events.push(Ok(AiProviderStreamEvent::TextDelta(text)));
        }
        let calls = line
            .pointer("/message/tool_calls")
            .and_then(Value::as_array);
        for call in calls.into_iter().flatten() {
            let Some(name) = call.pointer("/function/name").and_then(Value::as_str) else {
                continue;
            };
            let given = call.get("id").and_then(Value::as_str);
            self.calls.push(AiToolCall {
                // Older versions of Ollama give a call no ID.
                call_id: given
                    .filter(|id| !id.is_empty())
                    .map_or_else(|| crate::new_object_id("call"), str::to_owned),
                name: called_name(name),
                arguments: call
                    .pointer("/function/arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({})),
            });
        }
        if line.get("done").and_then(Value::as_bool) != Some(true) {
            return;
        }
        self.done = true;
        let count = |field: &str| {
            let count = line.get(field).and_then(Value::as_i64);
            count.and_then(|count| i32::try_from(count).ok())
        };
        let (prompt, completion) = (count("prompt_eval_count"), count("eval_count"));
        events.push(Ok(AiProviderStreamEvent::Completed {
            usage: Some(AiUsage {
                prompt_tokens: prompt,
                completion_tokens: completion,
                total_tokens: prompt
                    .zip(completion)
                    .and_then(|(prompt, completion)| prompt.checked_add(completion)),
            }),
            stop_reason: line.get("done_reason").and_then(Value::as_str).map(|raw| {
                let raw = raw.to_owned();
                match raw.as_str() {
                    "stop" => AiStopReason::Completed { raw },
                    "length" => AiStopReason::MaxTokens { raw },
                    _ => AiStopReason::Other { raw },
                }
            }),
            tool_calls: std::mem::take(&mut self.calls),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parser() -> Parser {
        Parser {
            kind: "ollama".to_owned(),
            buffer: Vec::new(),
            calls: Vec::new(),
            done: false,
        }
    }

    #[test]
    fn a_line_split_inside_a_letter_reads_whole() {
        let mut parser = parser();
        let line = "{\"message\":{\"thinking\":\"Hm\",\"content\":\"Des carrés\"}}\n".as_bytes();
        let split = line.iter().position(|byte| *byte == 0xc3).unwrap() + 1;
        assert!(parser.take(&line[..split]).is_empty());
        let events = parser.take(&line[split..]);
        assert!(matches!(
            events.as_slice(),
            [
                Ok(AiProviderStreamEvent::ThoughtDelta(thought)),
                Ok(AiProviderStreamEvent::TextDelta(text)),
            ] if thought == "Hm" && text == "Des carrés"
        ));
    }

    #[test]
    fn a_call_cut_off_midway_goes_back_with_an_object() {
        let call = |arguments: Value| {
            message(&AiTransportMessage {
                role: "assistant".to_owned(),
                content: vec![AiContentPart::ToolCall {
                    call_id: "a".to_owned(),
                    name: "read".to_owned(),
                    arguments,
                }],
            })["tool_calls"][0]["function"]["arguments"]
                .clone()
        };
        assert_eq!(call(json!("{\"path\":\"A")), json!({}));
        assert_eq!(call(json!({ "path": "A.md" })), json!({ "path": "A.md" }));
    }

    #[test]
    fn calls_keep_their_ids_and_one_without_gets_one() {
        let mut parser = parser();
        parser.take(
            b"{\"message\":{\"tool_calls\":[{\"id\":\"a\",\"function\":{\"name\":\"read\",\
              \"arguments\":{\"path\":\"A.md\"}}},{\"function\":{\"name\":\"noura_web_search\"}}]}}\n",
        );
        let events = parser.take(
            b"{\"done\":true,\"done_reason\":\"length\",\"prompt_eval_count\":3,\"eval_count\":2}\n",
        );
        let [
            Ok(AiProviderStreamEvent::Completed {
                usage: Some(usage),
                stop_reason: Some(AiStopReason::MaxTokens { .. }),
                tool_calls,
            }),
        ] = events.as_slice()
        else {
            panic!("the answer ends with its calls");
        };
        assert_eq!(usage.total_tokens, Some(5));
        assert_eq!(tool_calls[0].call_id, "a");
        assert_eq!(tool_calls[1].name, "web_search");
        assert!(tool_calls[1].call_id.starts_with("call_"));
    }

    #[test]
    fn an_error_line_ends_the_answer_with_its_reason() {
        let mut parser = parser();
        let events = parser.take(b"{\"error\":\"model 'x' not found\"}\n{\"done\":true}\n");
        assert!(matches!(
            events.as_slice(),
            [Err(error)] if error.code == failures::PROVIDER_MODEL_NOT_FOUND
        ));
    }
}
