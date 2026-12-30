//! The `genai` adapter: provider clients, and conversion between our
//! transport messages and the library's chat types.

use super::*;

pub struct GenAiStreamer;

impl AiStreamer for GenAiStreamer {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        Box::pin(async move {
            if request.provider.kind == chatgpt::CHATGPT_KIND {
                return chatgpt_stream::stream(request).await;
            }
            if request.provider.kind == "ollama" {
                return ollama_stream::stream(request).await;
            }
            let headers = opencode_headers(&request.provider, request.conversation.as_deref());
            Self::send(request, headers).await
        })
    }

    fn check_key<'a>(
        &'a self,
        provider: &'a AiProviderConfig,
        key: &'a str,
    ) -> Pin<Box<dyn Future<Output = AiKeyCheck> + Send + 'a>> {
        Box::pin(super::key_check::check(provider, key))
    }

    fn context_window<'a>(
        &'a self,
        provider: &'a AiProviderConfig,
    ) -> Pin<Box<dyn Future<Output = Option<u32>> + Send + 'a>> {
        Box::pin(async move {
            if provider.kind != "ollama" {
                return None;
            }
            ollama_stream::context_window(provider).await
        })
    }

    fn list_models<'a>(
        &'a self,
        provider: &'a AiProviderConfig,
        key: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>>> + Send + 'a>> {
        Box::pin(async move {
            if provider.kind != LM_STUDIO_KIND {
                return Ok(Vec::new());
            }
            list_lm_studio_models(provider, key).await
        })
    }
}

/// Cap on an LM Studio `/v1/models` response body so a misbehaving server
/// cannot exhaust memory.
const MAX_MODELS_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const MODELS_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const MODELS_REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

async fn list_lm_studio_models(
    provider: &AiProviderConfig,
    key: Option<&str>,
) -> Result<Vec<String>> {
    let endpoint = validate_lm_studio_endpoint(provider.endpoint.as_deref(), "ai_list_models")?;
    let base = url::Url::parse(&endpoint).map_err(|_| {
        CoreError::validation(
            "endpoint_invalid",
            "The provider endpoint must be a valid URL",
            "ai_list_models",
        )
    })?;
    let models_url = base.join("models").map_err(|_| {
        CoreError::validation(
            "endpoint_invalid",
            "The provider endpoint must be a valid URL",
            "ai_list_models",
        )
    })?;
    let http = reqwest::Client::builder()
        .connect_timeout(MODELS_CONNECT_TIMEOUT)
        .timeout(MODELS_REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| failures::failure_error(failures::PROVIDER_UNREACHABLE, "ai_list_models"))?;
    let mut request = http.get(models_url);
    if let Some(token) = key.map(str::trim).filter(|value| !value.is_empty()) {
        request = request.bearer_auth(token);
    }
    let mut response = request.send().await.map_err(|error| {
        failures::of_reqwest(&error).into_error(LM_STUDIO_KIND, "ai_list_models")
    })?;
    let status = response.status();
    if !status.is_success() {
        let mut error_bytes = Vec::new();
        while let Ok(Some(chunk)) = response.chunk().await {
            let remaining = 8192usize.saturating_sub(error_bytes.len());
            if remaining == 0 {
                break;
            }
            error_bytes.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
        }
        let body = String::from_utf8_lossy(&error_bytes);
        return Err(
            failures::ProviderFailure::from_http(status.as_u16(), &body, None)
                .into_error(LM_STUDIO_KIND, "ai_list_models"),
        );
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| {
        failures::of_reqwest(&error).into_error(LM_STUDIO_KIND, "ai_list_models")
    })? {
        if bytes.len() + chunk.len() > MAX_MODELS_RESPONSE_BYTES {
            return Err(CoreError::new(
                "provider_response_too_large",
                ErrorCategory::Provider,
                "The AI provider returned too many models",
                "ai_list_models",
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    parse_openai_models(&bytes)
}

/// Extract validated, unique model IDs from an OpenAI-compatible `/v1/models`
/// JSON response (`{"data": [{"id": "..."}]}`).
fn parse_openai_models(bytes: &[u8]) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct ModelsResponse {
        #[serde(default)]
        data: Vec<ModelEntry>,
    }
    #[derive(Deserialize)]
    struct ModelEntry {
        #[serde(default)]
        id: String,
    }
    let parsed: ModelsResponse = serde_json::from_slice(bytes).map_err(|_| {
        CoreError::new(
            "provider_response_invalid",
            ErrorCategory::Parse,
            "The AI provider returned an unreadable model list",
            "ai_list_models",
        )
    })?;
    let mut models = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for entry in parsed.data {
        let id = entry.id.trim();
        if validate_model(id, "ai_list_models").is_err() {
            continue;
        }
        if seen.insert(id.to_owned()) {
            models.push(id.to_owned());
            if models.len() >= MAX_MODEL_CHOICES {
                break;
            }
        }
    }
    Ok(models)
}

impl GenAiStreamer {
    /// Send `request` through `genai`, with `headers` beside its own.
    async fn send(
        request: ResolvedAiStreamRequest,
        headers: Option<Vec<(String, String)>>,
    ) -> Result<AiProviderEventStream> {
        let kind = request.provider.kind.clone();
        if request.credential.is_none() && needs_key(&request.provider) {
            return Err(failures::ProviderFailure {
                error_type: Some("missing_key".into()),
                ..failures::ProviderFailure::default()
            }
            .into_error(&kind, "ai_stream"));
        }
        let client = provider_client(
            &request.provider,
            request.credential.as_deref(),
            "ai_stream",
        )?;
        let messages = chat_messages(request.messages, request.cache_after, &kind)?;
        let tools: Vec<Tool> = request
            .tools
            .into_iter()
            .map(tool_from_definition)
            .collect();
        let mut options = chat_options(&request.provider, request.reasoning, request.facts);
        if let Some(headers) = headers {
            options = options.with_extra_headers(headers);
        }
        let response = client
            .exec_chat_stream(
                request.provider.model,
                ChatRequest::new(messages).with_tools(tools),
                Some(&options),
            )
            .await
            .map_err(|error| failures::of_genai(&error).into_error(&kind, "ai_stream"))?;
        let stream = response.stream.flat_map(move |event| {
            let events = match event {
                Ok(ChatStreamEvent::Chunk(chunk)) => {
                    vec![Ok(AiProviderStreamEvent::TextDelta(chunk.content))]
                }
                Ok(ChatStreamEvent::ReasoningChunk(chunk)) if !chunk.content.is_empty() => {
                    vec![Ok(AiProviderStreamEvent::ThoughtDelta(chunk.content))]
                }
                Ok(ChatStreamEvent::End(end)) => {
                    let tool_calls: Vec<AiToolCall> = end
                        .captured_tool_calls()
                        .unwrap_or_default()
                        .into_iter()
                        .map(tool_call_from_genai)
                        .collect();
                    // Reasoning matters to the provider only when it
                    // comes back with the tool results.
                    let thoughts = if tool_calls.is_empty() {
                        Vec::new()
                    } else {
                        thoughts_of(end.captured_content.as_ref(), &kind)
                    };
                    vec![
                        Ok(AiProviderStreamEvent::Thoughts(thoughts)),
                        Ok(AiProviderStreamEvent::Completed {
                            usage: end.captured_usage.map(|usage| AiUsage {
                                prompt_tokens: usage.prompt_tokens,
                                completion_tokens: usage.completion_tokens,
                                total_tokens: usage.total_tokens,
                            }),
                            stop_reason: end.captured_stop_reason.map(stop_reason),
                            tool_calls,
                        }),
                    ]
                }
                Ok(_) => Vec::new(),
                Err(error) => vec![Err(
                    failures::of_genai(&error).into_error(&kind, "ai_stream")
                )],
            };
            futures::stream::iter(events)
        });
        let stream: AiProviderEventStream = Box::pin(stream);
        Ok(stream)
    }
}

/// The `genai` messages for `messages`, to a provider of `kind`, with a
/// cache mark on the message at `cache_after`. Anthropic writes it as
/// that block's `cache_control`; providers that cache a stable prefix by
/// themselves, as OpenAI and Gemini do, ignore it.
pub(super) fn chat_messages(
    messages: Vec<AiTransportMessage>,
    cache_after: Option<usize>,
    kind: &str,
) -> Result<Vec<ChatMessage>> {
    messages
        .into_iter()
        .enumerate()
        .map(|(index, message)| {
            let message = message_from_parts(message, kind, "ai_stream")?;
            Ok(if cache_after == Some(index) {
                message.with_options(genai::chat::CacheControl::Ephemeral)
            } else {
                message
            })
        })
        .collect()
}

/// Whether a request to `provider` goes nowhere without a key: a hosted
/// provider at its own address. Ollama, LM Studio, and a server you named
/// may take none.
fn needs_key(provider: &AiProviderConfig) -> bool {
    provider.endpoint.is_none() && !matches!(provider.kind.as_str(), "ollama" | LM_STUDIO_KIND)
}

fn provider_client(
    provider: &AiProviderConfig,
    credential: Option<&str>,
    operation: &str,
) -> Result<Client> {
    let adapter = if at_openai(provider) {
        Some(AdapterKind::OpenAIResp)
    } else if provider.kind == LM_STUDIO_KIND {
        Some(AdapterKind::OpenAI)
    } else {
        AdapterKind::from_lower_str(&provider.kind)
    };
    let adapter = adapter.ok_or_else(|| {
        CoreError::validation(
            "provider_kind_invalid",
            "The AI provider kind is not supported",
            operation,
        )
    })?;
    let endpoint = if provider.kind == LM_STUDIO_KIND {
        Some(validate_lm_studio_endpoint(
            provider.endpoint.as_deref(),
            operation,
        )?)
    } else {
        provider.endpoint.clone()
    };
    let keyless_openai_url = if credential.is_none() && adapter == AdapterKind::OpenAI {
        endpoint.as_deref().and_then(|base| {
            let mut url = url::Url::parse(base).ok()?;
            if !url.path().ends_with('/') {
                url.set_path(&format!("{}/", url.path()));
            }
            url.join("chat/completions").ok().map(String::from)
        })
    } else {
        None
    };
    let credential = credential.map(str::to_owned);
    let resolver = ServiceTargetResolver::from_resolver_fn(move |target: ServiceTarget| {
        let model = ModelIden::new(adapter, target.model.model_name);
        let endpoint = endpoint
            .as_ref()
            .map_or(target.endpoint, |value| Endpoint::from_owned(value.clone()));
        let auth = match (&credential, &keyless_openai_url) {
            (Some(value), _) => AuthData::from_single(value.clone()),
            (None, Some(url)) => AuthData::RequestOverride {
                url: url.clone(),
                headers: genai::Headers::default(),
            },
            (None, None) => AuthData::None,
        };
        Ok(ServiceTarget {
            endpoint,
            auth,
            model,
        })
    });
    Client::builder()
        .with_service_target_resolver(resolver)
        .build()
        .map_err(|_| provider_error(operation))
}

/// What OpenCode asks of every client, for its Go plan and its Console
/// models (https://opencode.ai/docs/go/): a user agent of its own, and an
/// ID that stays the same for the whole conversation. Go refuses a message
/// without one. No other provider gets either.
///
/// The ID is a hash of the conversation's, so it says nothing about the
/// chat, the workspace or you, and is the same after a restart.
pub(super) fn opencode_headers(
    provider: &AiProviderConfig,
    conversation: Option<&str>,
) -> Option<Vec<(String, String)>> {
    let address = url::Url::parse(provider.endpoint.as_deref()?).ok()?;
    if address.host_str() != Some("opencode.ai") {
        return None;
    }
    Some(headers_for_opencode(conversation))
}

/// [`opencode_headers`] for a request that goes to OpenCode.
fn headers_for_opencode(conversation: Option<&str>) -> Vec<(String, String)> {
    let session = match conversation {
        Some(id) => {
            use sha2::Digest as _;
            let hash = sha2::Sha256::digest(format!("noura-opencode-session:{id}"));
            uuid::Builder::from_random_bytes(hash[..16].try_into().expect("16 bytes")).into_uuid()
        }
        None => uuid::Uuid::new_v4(),
    };
    vec![
        ("x-opencode-session".to_owned(), session.to_string()),
        (
            "user-agent".to_owned(),
            concat!("Noura/", env!("CARGO_PKG_VERSION")).to_owned(),
        ),
    ]
}

/// Whether requests to `provider` go to OpenAI's own address with a key.
/// They use its Responses API: OpenAI's Chat Completions refuses tools for
/// GPT-6 models that reason, and Noura offers tools with every message.
/// Other servers that speak OpenAI's language get Chat Completions, the
/// part they all have.
fn at_openai(provider: &AiProviderConfig) -> bool {
    provider.kind == "openai" && provider.endpoint.is_none()
}

/// What a request to `provider`'s model asks for beside its messages.
pub(super) fn chat_options(
    provider: &AiProviderConfig,
    reasoning: Option<AiReasoning>,
    facts: AiModelFacts,
) -> ChatOptions {
    let mut options = ChatOptions::default()
        .with_capture_usage(true)
        .with_capture_tool_calls(true)
        // The signed reasoning an answer's tool calls need sent back.
        .with_capture_reasoning_content(true);
    let kind = provider.kind.as_str();
    match reasoning {
        Some(reasoning) => {
            options = options.with_reasoning_effort(reasoning_effort(reasoning));
        }
        // `genai` reads an effort off the end of a model's name, so
        // `qwen3-max` would go out as `qwen3`. An effort that writes
        // nothing keeps the name whole.
        None if ReasoningEffort::from_model_name(&provider.model)
            .0
            .is_some() =>
        {
            options = options.with_reasoning_effort(match kind {
                "anthropic" => ReasoningEffort::Zero,
                _ => ReasoningEffort::Budget(0),
            });
        }
        None => {}
    }
    if kind == "anthropic"
        && let Some(max) = facts.max_output
    {
        options = options.with_max_tokens(max);
    }
    match written_level(provider, reasoning, facts) {
        Some(body) => options.with_extra_body(body),
        None => options,
    }
}

/// The part of a request's body that asks for `reasoning`, where `genai`
/// would write it otherwise than the provider documents. It replaces what
/// `genai` wrote.
fn written_level(
    provider: &AiProviderConfig,
    reasoning: Option<AiReasoning>,
    facts: AiModelFacts,
) -> Option<serde_json::Value> {
    use serde_json::json;
    let level = |reasoning| match reasoning {
        AiReasoning::Zero => "none",
        AiReasoning::Minimal => "minimal",
        AiReasoning::Low => "low",
        AiReasoning::Medium => "medium",
        AiReasoning::High => "high",
        AiReasoning::XHigh => "xhigh",
        AiReasoning::Max => "max",
    };
    if at_openai(provider) {
        // OpenAI refuses the summary `genai` asks for with a key whose
        // organization it hasn't verified, and encrypted reasoning for a
        // model that doesn't reason. It returns the latter unasked.
        let effort = reasoning.map(|reasoning| json!({ "effort": level(reasoning) }));
        return Some(json!({ "reasoning": effort, "include": [] }));
    }
    let reasoning = reasoning.filter(|_| facts.named_levels)?;
    match (provider.kind.as_str(), reasoning) {
        ("anthropic", AiReasoning::Zero) => Some(json!({ "thinking": { "type": "disabled" } })),
        ("anthropic", reasoning) => Some(json!({
            "output_config": { "effort": level(reasoning) },
            "thinking": { "type": "adaptive", "display": "summarized" },
        })),
        // `genai` lowers `xhigh` to `HIGH`, and takes a budget for a model
        // with no number after `gemini-`.
        ("gemini", AiReasoning::Zero) => None,
        ("gemini", reasoning) => Some(json!({
            "generationConfig": { "thinkingConfig": {
                "thinkingLevel": level(reasoning).to_uppercase(),
                "includeThoughts": true,
            } },
        })),
        _ => None,
    }
}

/// The thought parts in an answer's captured content, in the order they
/// came: each signed block with its text and each block kept whole. A
/// signature that belongs to a tool call, as Gemini's do, stays bound to
/// that call. `genai` also copies Anthropic's signatures onto the first
/// call, but Anthropic's blocks belong to the whole answer, in order.
pub(super) fn thoughts_of(content: Option<&MessageContent>, kind: &str) -> Vec<AiContentPart> {
    let Some(content) = content else {
        return Vec::new();
    };
    let thought = |signature, text, block, call_id| AiContentPart::Thought {
        kind: kind.to_owned(),
        signature,
        text,
        block,
        call_id,
    };
    let mut thoughts: Vec<AiContentPart> = Vec::new();
    for part in content.parts() {
        match part {
            ContentPart::ThoughtSignature(signature) => {
                thoughts.push(thought(Some(signature.clone()), None, None, None));
            }
            ContentPart::ReasoningContent(reasoning) => match thoughts.last_mut() {
                Some(AiContentPart::Thought {
                    signature: Some(_),
                    text: text @ None,
                    block: None,
                    ..
                }) => *text = Some(reasoning.clone()),
                _ => thoughts.push(thought(None, Some(reasoning.clone()), None, None)),
            },
            ContentPart::Custom(custom) => {
                thoughts.push(thought(None, None, Some(custom.data.clone()), None));
            }
            _ => {}
        }
    }
    if kind == "anthropic" {
        return thoughts;
    }
    for call in content.tool_calls() {
        for signature in call.thought_signatures.iter().flatten() {
            let loose = thoughts.iter_mut().find_map(|part| match part {
                AiContentPart::Thought {
                    signature: Some(found),
                    call_id: call_id @ None,
                    ..
                } if found == signature => Some(call_id),
                _ => None,
            });
            match loose {
                Some(call_id) => *call_id = Some(call.call_id.clone()),
                None => thoughts.push(thought(
                    Some(signature.clone()),
                    None,
                    None,
                    Some(call.call_id.clone()),
                )),
            }
        }
    }
    thoughts
}

/// The `genai` parts for a thought sent back to a provider of `kind`.
/// Anthropic takes a signed block only with its text beside it, even when
/// the text is empty.
fn thought_parts(
    kind: &str,
    signature: Option<String>,
    text: Option<String>,
    block: Option<serde_json::Value>,
) -> Vec<ContentPart> {
    let mut parts = Vec::new();
    if let Some(block) = block {
        parts.push(ContentPart::Custom(genai::chat::CustomPart {
            model_iden: None,
            data: block,
        }));
    }
    let signed = signature.is_some();
    if let Some(signature) = signature {
        parts.push(ContentPart::ThoughtSignature(signature));
    }
    match text {
        Some(text) => parts.push(ContentPart::ReasoningContent(text)),
        None if signed && kind == "anthropic" => {
            parts.push(ContentPart::ReasoningContent(String::new()))
        }
        None => {}
    }
    parts
}

/// The `genai` message for `message`, to a provider of `kind`. Thoughts
/// another kind of provider wrote are dropped. A thought bound to a tool
/// call goes just before that call, where Gemini looks for it.
fn message_from_parts(
    message: AiTransportMessage,
    kind: &str,
    operation: &str,
) -> Result<ChatMessage> {
    let mut bound: Vec<(String, Vec<ContentPart>)> = Vec::new();
    let mut loose: Vec<AiContentPart> = Vec::new();
    for part in message.content {
        match part {
            AiContentPart::Thought { kind: wrote, .. } if wrote != kind => {}
            AiContentPart::Thought {
                signature,
                text,
                block,
                call_id: Some(call_id),
                ..
            } => bound.push((call_id, thought_parts(kind, signature, text, block))),
            other => loose.push(other),
        }
    }
    let parts = loose
        .into_iter()
        .flat_map(|part| match part {
            AiContentPart::Thought {
                signature,
                text,
                block,
                ..
            } => thought_parts(kind, signature, text, block),
            AiContentPart::ToolCall {
                call_id,
                name,
                arguments,
            } => {
                let mut parts: Vec<ContentPart> = bound
                    .iter()
                    .filter(|(bound_to, _)| *bound_to == call_id)
                    .flat_map(|(_, parts)| parts.clone())
                    .collect();
                parts.push(ContentPart::ToolCall(ToolCall {
                    call_id,
                    fn_name: sent_name(name),
                    fn_arguments: object_arguments(arguments),
                    thought_signatures: None,
                }));
                parts
            }
            AiContentPart::Text { text } => vec![ContentPart::Text(text)],
            AiContentPart::Image { media_type, data } => vec![ContentPart::Binary(
                genai::chat::Binary::from_base64(media_type, data, None),
            )],
            AiContentPart::ToolResult {
                call_id,
                name,
                content,
            } => vec![ContentPart::ToolResponse(ToolResponse {
                call_id,
                fn_name: name.map(sent_name),
                content,
            })],
        })
        .collect::<Vec<_>>();
    let content = MessageContent::from_parts(parts);
    match message.role.as_str() {
        "system" => Ok(ChatMessage::system(content)),
        "assistant" => Ok(ChatMessage::assistant(content)),
        "user" => Ok(ChatMessage::user(content)),
        "tool" => Ok(ChatMessage::tool(content)),
        _ => Err(CoreError::validation(
            "message_role_invalid",
            "The AI message role is not supported",
            operation,
        )),
    }
}

/// Noura's web search, and the name a request has for it. `genai` takes a
/// tool named `web_search` for the provider's own search and sends that
/// instead to Anthropic and the OpenAI Responses API. It would run on the
/// provider's servers, where Noura can't ask you first, show the search or
/// keep it in the chat, and the model's next answer would deny it ran.
const WEB_SEARCH: &str = "web_search";
const SENT_WEB_SEARCH: &str = "noura_web_search";

/// The name a request has for the tool `name`.
pub(super) fn sent_name(name: String) -> String {
    if name == WEB_SEARCH {
        SENT_WEB_SEARCH.to_owned()
    } else {
        name
    }
}

/// The tool a model calls by `name`, the other way around.
pub(super) fn called_name(name: &str) -> String {
    if name == SENT_WEB_SEARCH {
        WEB_SEARCH.to_owned()
    } else {
        name.to_owned()
    }
}

/// A saved call's `arguments` as a request carries them. An answer cut off
/// at its length limit can leave a call with half its arguments, kept as
/// text, and Anthropic and Gemini refuse a request where they aren't an
/// object.
pub(super) fn object_arguments(arguments: serde_json::Value) -> serde_json::Value {
    if arguments.is_object() {
        arguments
    } else {
        serde_json::json!({})
    }
}

fn tool_from_definition(tool: AiToolDefinition) -> Tool {
    let mut defined = Tool::new(sent_name(tool.name)).with_schema(tool.input_schema);
    defined.description = tool.description;
    defined
}

/// The `genai` effort for `reasoning`, which each adapter writes as its
/// provider's parameter.
pub(super) fn reasoning_effort(reasoning: AiReasoning) -> ReasoningEffort {
    match reasoning {
        AiReasoning::Zero => ReasoningEffort::Zero,
        AiReasoning::Minimal => ReasoningEffort::Minimal,
        AiReasoning::Low => ReasoningEffort::Low,
        AiReasoning::Medium => ReasoningEffort::Medium,
        AiReasoning::High => ReasoningEffort::High,
        AiReasoning::XHigh => ReasoningEffort::XHigh,
        AiReasoning::Max => ReasoningEffort::Max,
    }
}

fn tool_call_from_genai(call: &ToolCall) -> AiToolCall {
    AiToolCall {
        call_id: call.call_id.clone(),
        name: called_name(&call.fn_name),
        arguments: call.fn_arguments.clone(),
    }
}

fn stop_reason(reason: StopReason) -> AiStopReason {
    match reason {
        StopReason::Completed(raw) => AiStopReason::Completed { raw },
        StopReason::MaxTokens(raw) => AiStopReason::MaxTokens { raw },
        StopReason::ToolCall(raw) => AiStopReason::ToolCall { raw },
        StopReason::ContentFilter(raw) => AiStopReason::ContentFilter { raw },
        StopReason::StopSequence(raw) => AiStopReason::StopSequence { raw },
        StopReason::Other(raw) => AiStopReason::Other { raw },
    }
}

#[cfg(test)]
mod tests {
    use tokio::{
        io::{AsyncReadExt as _, AsyncWriteExt as _},
        net::TcpListener,
    };

    use super::*;

    const CHAT: &str = "0199f3a2-7c11-7c55-9a3e-2d1f0c9b8a70";

    fn provider(endpoint: Option<&str>) -> AiProviderConfig {
        AiProviderConfig {
            id: "go".into(),
            kind: "openai".into(),
            display_name: "OpenCode Go".into(),
            model: "kimi-k3.2-flash".into(),
            endpoint: endpoint.map(str::to_owned),
            credential_ref: None,
            enabled: true,
            context_window: None,
            shown_models: Vec::new(),
            hidden_models: Vec::new(),
            key_state: None,
        }
    }

    fn session(endpoint: &str, chat: Option<&str>) -> Option<String> {
        let headers = opencode_headers(&provider(Some(endpoint)), chat)?;
        let (_, id) = headers
            .into_iter()
            .find(|(name, _)| name == "x-opencode-session")?;
        Some(id)
    }

    #[test]
    fn a_chat_with_opencode_keeps_one_session_that_says_nothing_about_it() {
        let go = "https://opencode.ai/inference/go/openai/v1/";
        let id = session(go, Some(CHAT)).expect("Go gets a session");
        assert_eq!(session(go, Some(CHAT)).as_ref(), Some(&id));
        assert!(uuid::Uuid::parse_str(&id).is_ok(), "{id}");
        assert_ne!(id, CHAT);
        assert_ne!(session(go, Some("another chat")).as_ref(), Some(&id));
        // A request outside a chat has a session of its own.
        assert_ne!(session(go, None), session(go, None));
        assert!(session("https://opencode.ai/inference/openai/v1/", Some(CHAT)).is_some());
    }

    #[test]
    fn no_other_provider_gets_a_session() {
        for other in [
            "https://api.moonshot.ai/v1/",
            "https://opencode.ai.example.com/v1/",
            "https://example.com/opencode.ai/v1/",
            "http://localhost:1234/v1/",
        ] {
            assert_eq!(session(other, Some(CHAT)), None, "{other}");
        }
        assert_eq!(opencode_headers(&provider(None), Some(CHAT)), None);
    }

    /// A stand-in for Go: it turns down a message without a session or
    /// from a client that doesn't say its name, as Go does.
    #[tokio::test]
    async fn go_answers_a_message_with_its_session_and_our_name() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}/v1/", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut heard = Vec::new();
                let mut chunk = [0; 4096];
                while !heard.ends_with(b"}") {
                    let read = socket.read(&mut chunk).await.unwrap();
                    assert_ne!(read, 0);
                    heard.extend_from_slice(&chunk[..read]);
                }
                let heard = String::from_utf8(heard).unwrap().to_lowercase();
                let known = heard.contains("\r\nx-opencode-session: ")
                    && heard.contains(concat!("\r\nuser-agent: noura/", env!("CARGO_PKG_VERSION")));
                let answer = if known {
                    "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n\
                     data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Hello\"}}]}\n\n\
                     data: [DONE]\n\n"
                } else {
                    "HTTP/1.1 400 Bad Request\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                };
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        let request = ResolvedAiStreamRequest {
            provider: provider(Some(&endpoint)),
            credential: Some("sk-test".into()),
            messages: vec![AiTransportMessage {
                role: "user".into(),
                content: vec![AiContentPart::Text { text: "Hi".into() }],
            }],
            tools: Vec::new(),
            reasoning: None,
            facts: AiModelFacts::default(),
            cache_after: None,
            conversation: Some(CHAT.into()),
        };
        let mut said = Vec::new();
        for headers in [Some(headers_for_opencode(Some(CHAT))), None] {
            let text = match GenAiStreamer::send(request.clone(), headers).await {
                Ok(events) => {
                    events
                        .filter_map(|event| async {
                            match event {
                                Ok(AiProviderStreamEvent::TextDelta(text)) => Some(text),
                                _ => None,
                            }
                        })
                        .collect::<String>()
                        .await
                }
                Err(_) => String::new(),
            };
            said.push(text);
        }
        server.await.unwrap();
        assert_eq!(said, ["Hello", ""]);
    }
}
