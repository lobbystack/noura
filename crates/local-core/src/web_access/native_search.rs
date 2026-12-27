//! Web search through the AI provider you chat with, when it searches
//! itself: one request to the provider with only its search tool, asking
//! it to search for the query, and the sources it found and cited read
//! from its answer. OpenAI, your ChatGPT plan, xAI and OpenRouter answer
//! in the Responses API's terms; Anthropic and DeepSeek in the Messages
//! API's. The request goes through the host request boundary to the
//! provider's one host, with your key or your plan's access token as it
//! goes for a chat. Each source keeps the text that cites it as its
//! excerpt.

use std::fmt;

use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::{
    HostRequest, HostRequests, WebAccessLimits, WebMethod, WebSearchRequest, WebSearchResult,
    WebTransport,
    search_services::{MAX_SNIPPET_BYTES, clean_results, clean_url, failed, one_line},
};
use crate::{CoreError, Result};

const OPERATION: &str = "web_search";

/// How many times a Messages API search goes on after the provider paused
/// its turn.
const MAX_CONTINUES: usize = 2;

/// A provider's own web search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeSearchApi {
    /// OpenAI's Responses API, with your key.
    OpenAi,
    /// The Responses API with your ChatGPT plan's access token.
    ChatGpt,
    /// Anthropic's Messages API.
    Anthropic,
    /// DeepSeek's Messages API, whose searches cost nothing.
    DeepSeek,
    /// xAI's Responses API.
    Xai,
    /// OpenRouter's Responses API with its own search tool.
    OpenRouter,
}

impl NativeSearchApi {
    /// The search a provider of `kind` answers itself, if it does, at its
    /// own address: a provider at an address you set, such as a server on
    /// this computer, searches with the keyless services. Gemini's search
    /// comes with display rules Noura can't follow, and Ollama and the
    /// other providers don't search, so they search with the keyless
    /// services too.
    pub fn for_provider(kind: &str, endpoint: Option<&str>) -> Option<Self> {
        if kind == "chatgpt" {
            return Some(Self::ChatGpt);
        }
        if endpoint.is_some() {
            return None;
        }
        match kind {
            "openai" | "openai_resp" => Some(Self::OpenAi),
            "anthropic" => Some(Self::Anthropic),
            "deepseek" => Some(Self::DeepSeek),
            "xai" => Some(Self::Xai),
            "open_router" => Some(Self::OpenRouter),
            _ => None,
        }
    }

    /// The provider's name, as Noura shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::ChatGpt => "ChatGPT",
            Self::Anthropic => "Anthropic",
            Self::DeepSeek => "DeepSeek",
            Self::Xai => "xAI",
            Self::OpenRouter => "OpenRouter",
        }
    }

    /// The host of the API address.
    pub fn host(self) -> &'static str {
        match self {
            Self::OpenAi | Self::ChatGpt => "api.openai.com",
            Self::Anthropic => "api.anthropic.com",
            Self::DeepSeek => "api.deepseek.com",
            Self::Xai => "api.x.ai",
            Self::OpenRouter => "openrouter.ai",
        }
    }

    /// The API's address, before `/responses` or `/messages`.
    fn base(self) -> &'static str {
        match self {
            Self::OpenAi | Self::ChatGpt => "https://api.openai.com/v1",
            Self::Anthropic => "https://api.anthropic.com/v1",
            Self::DeepSeek => "https://api.deepseek.com/anthropic/v1",
            Self::Xai => "https://api.x.ai/v1",
            Self::OpenRouter => "https://openrouter.ai/api/v1",
        }
    }
}

/// A search through the provider you chat with.
#[derive(Clone)]
pub struct NativeSearch {
    pub api: NativeSearchApi,
    /// The model that searches: the one you chat with.
    pub model: String,
    /// Your key, or your plan's access token.
    pub credential: Zeroizing<String>,
    /// The API's address when it isn't the provider's own, as your ChatGPT
    /// plan's is in tests.
    pub base: Option<String>,
    /// Whether this search is the only one: when it fails, the search
    /// fails, and the keyless services never get the query.
    pub only: bool,
}

impl fmt::Debug for NativeSearch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NativeSearch")
            .field("api", &self.api)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

/// What the provider is asked.
fn prompt(query: &str, count: usize) -> String {
    format!(
        "Search the web for: {query}\n\nAnswer in a few sentences from what you find, citing up \
         to {count} sources."
    )
}

/// Search with `search`'s provider for `request` over `transport`, within
/// `limits`.
pub(crate) async fn search(
    transport: std::sync::Arc<dyn WebTransport>,
    limits: WebAccessLimits,
    search: &NativeSearch,
    request: &WebSearchRequest,
) -> Result<Vec<WebSearchResult>> {
    let base = search
        .base
        .as_deref()
        .unwrap_or(search.api.base())
        .trim_end_matches('/')
        .to_owned();
    let host = url::Url::parse(&base)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .ok_or_else(failed)?;
    let requests = HostRequests::new(transport, limits)?;
    let send = |path: &str, headers: Vec<(String, String)>, body: Value| {
        let url = format!("{base}/{path}");
        let host = host.clone();
        let requests = &requests;
        async move {
            let mut all = vec![("content-type".to_owned(), "application/json".to_owned())];
            all.extend(headers);
            let response = requests
                .send(
                    HostRequest {
                        method: WebMethod::Post,
                        url,
                        headers: all,
                        body: body.to_string().into_bytes(),
                    },
                    &[host],
                )
                .await
                .map_err(|mut error| {
                    error.operation = OPERATION.to_owned();
                    error
                })?;
            if !(200..300).contains(&response.status) {
                tracing::warn!(
                    status = response.status,
                    "a provider's own web search didn't answer"
                );
                return Err(failed());
            }
            Ok::<_, CoreError>(response.body)
        }
    };
    let bearer = || {
        vec![(
            "authorization".to_owned(),
            format!("Bearer {}", search.credential.as_str()),
        )]
    };
    let text = prompt(&request.query, request.max_results);
    let found = match search.api {
        NativeSearchApi::OpenAi | NativeSearchApi::Xai | NativeSearchApi::OpenRouter => {
            let tool = match search.api {
                NativeSearchApi::OpenRouter => json!({
                    "type": "openrouter:web_search",
                    "parameters": { "max_results": request.max_results },
                }),
                _ => json!({ "type": "web_search" }),
            };
            let mut body = json!({
                "model": search.model,
                "input": text,
                "tools": [tool],
                "store": false,
            });
            if search.api == NativeSearchApi::OpenAi {
                body["tool_choice"] = json!("required");
                body["include"] = json!(["web_search_call.action.sources"]);
            }
            let answer = send("responses", bearer(), body).await?;
            let answer: Value = serde_json::from_slice(&answer).map_err(|_| failed())?;
            responses_sources(&answer)
        }
        NativeSearchApi::ChatGpt => {
            // The plan's route takes only streamed requests that store
            // nothing, with the question as an input message.
            let body = json!({
                "model": search.model,
                "instructions": "Search the web, then answer briefly with citations.",
                "input": [{
                    "type": "message",
                    "role": "user",
                    "content": [{ "type": "input_text", "text": text }],
                }],
                "tools": [{ "type": "web_search" }],
                "tool_choice": "required",
                "store": false,
                "stream": true,
            });
            let mut headers = bearer();
            headers.push(("accept".to_owned(), "text/event-stream".to_owned()));
            let answer = send("responses", headers, body).await?;
            let answer = streamed_response(&String::from_utf8_lossy(&answer))?;
            responses_sources(&answer)
        }
        NativeSearchApi::Anthropic | NativeSearchApi::DeepSeek => {
            let headers = vec![
                ("x-api-key".to_owned(), search.credential.to_string()),
                ("anthropic-version".to_owned(), "2023-06-01".to_owned()),
            ];
            let mut messages = vec![json!({ "role": "user", "content": text })];
            let mut found = Vec::new();
            for _ in 0..=MAX_CONTINUES {
                let mut body = json!({
                    "model": search.model,
                    "max_tokens": 2048,
                    "messages": messages,
                    "tools": [{
                        "type": "web_search_20250305",
                        "name": "web_search",
                        "max_uses": 1,
                    }],
                });
                if search.api == NativeSearchApi::DeepSeek {
                    body["thinking"] = json!({ "type": "disabled" });
                }
                let answer = send("messages", headers.clone(), body).await?;
                let answer: Value = serde_json::from_slice(&answer).map_err(|_| failed())?;
                found = messages_sources(&answer);
                // A paused turn goes on from where it stopped, with the
                // blocks it sent so far, until it found something.
                let paused =
                    answer.get("stop_reason").and_then(Value::as_str) == Some("pause_turn");
                if !found.is_empty() || !paused {
                    break;
                }
                messages.push(json!({
                    "role": "assistant",
                    "content": answer.get("content").cloned().unwrap_or_else(|| json!([])),
                }));
            }
            found
        }
    };
    let found = clean_results(found, request.max_results);
    if found.is_empty() {
        tracing::warn!(
            provider = search.api.name(),
            "a provider's own web search found nothing it cited"
        );
        return Err(failed());
    }
    Ok(found)
}

/// The response a streamed Responses API answer ends with: the
/// `response.completed` event's, or else the output items that finished.
fn streamed_response(events: &str) -> Result<Value> {
    let mut items = Vec::new();
    for event in events.replace("\r\n", "\n").split("\n\n") {
        let data: Vec<&str> = event
            .lines()
            .filter_map(|line| {
                line.strip_prefix("data:")
                    .map(|data| data.strip_prefix(' ').unwrap_or(data))
            })
            .collect();
        let Ok(data) = serde_json::from_str::<Value>(&data.join("\n")) else {
            continue;
        };
        match data.get("type").and_then(Value::as_str) {
            Some("response.completed") => {
                if let Some(response) = data.get("response") {
                    return Ok(response.clone());
                }
            }
            Some("response.output_item.done") => {
                if let Some(item) = data.get("item") {
                    items.push(item.clone());
                }
            }
            Some("response.failed" | "error") => return Err(failed()),
            _ => {}
        }
    }
    Ok(json!({ "output": items }))
}

/// The sources a Responses API answer cites, each with the paragraph that
/// cites it, then those its searches found that it didn't cite, in order.
pub(crate) fn responses_sources(answer: &Value) -> Vec<WebSearchResult> {
    let mut found = Vec::new();
    let items = answer
        .get("output")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    for item in items
        .iter()
        .filter(|item| item.get("type").and_then(Value::as_str) == Some("message"))
    {
        let parts = item
            .get("content")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        for part in parts {
            let text = part.get("text").and_then(Value::as_str).unwrap_or_default();
            let annotations = part
                .get("annotations")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or_default();
            for annotation in annotations {
                if annotation.get("type").and_then(Value::as_str) != Some("url_citation") {
                    continue;
                }
                // OpenRouter's chat answers nest the citation.
                let citation = annotation.get("url_citation").unwrap_or(annotation);
                let Some(url) = citation.get("url").and_then(Value::as_str) else {
                    continue;
                };
                let excerpt = citation
                    .get("content")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        let start = citation
                            .get("start_index")
                            .and_then(Value::as_u64)
                            .and_then(|index| usize::try_from(index).ok())
                            .unwrap_or(0);
                        citing_paragraph(text, start)
                    });
                found.push(WebSearchResult {
                    title: citation
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    url: url.to_owned(),
                    snippet: excerpt,
                });
            }
        }
    }
    let searched = items
        .iter()
        .filter(|item| item.get("type").and_then(Value::as_str) == Some("web_search_call"))
        .filter_map(|item| item.pointer("/action/sources").and_then(Value::as_array))
        .flatten()
        .filter_map(|source| source.get("url").and_then(Value::as_str));
    // xAI lists every address it read beside the answer.
    let listed = answer
        .get("citations")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|citation| {
            citation
                .as_str()
                .or_else(|| citation.get("url").and_then(Value::as_str))
        });
    add_uncited(&mut found, searched.chain(listed));
    merge(found)
}

/// The sources a Messages API answer cites, each with the text it quotes,
/// then those its searches found that it didn't cite, in order.
pub(crate) fn messages_sources(answer: &Value) -> Vec<WebSearchResult> {
    let blocks = answer
        .get("content")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut found = Vec::new();
    let mut searched: Vec<(String, String)> = Vec::new();
    for block in blocks {
        match block.get("type").and_then(Value::as_str) {
            Some("web_search_tool_result") => {
                let results = block
                    .get("content")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                for result in results {
                    if let Some(url) = result.get("url").and_then(Value::as_str) {
                        let title = result
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        searched.push((title.to_owned(), url.to_owned()));
                    }
                }
            }
            Some("text") => {
                let text = block
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let citations = block
                    .get("citations")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                for citation in citations {
                    let Some(url) = citation.get("url").and_then(Value::as_str) else {
                        continue;
                    };
                    let quoted = citation
                        .get("cited_text")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let snippet = if quoted.trim().is_empty() {
                        text.to_owned()
                    } else {
                        quoted.to_owned()
                    };
                    found.push(WebSearchResult {
                        title: citation
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        url: url.to_owned(),
                        snippet,
                    });
                }
            }
            _ => {}
        }
    }
    for (title, url) in searched {
        found.push(WebSearchResult {
            title,
            url,
            snippet: String::new(),
        });
    }
    merge(found)
}

/// Add each of `urls` that `found` doesn't hold yet, without a title or
/// an excerpt.
fn add_uncited<'a>(found: &mut Vec<WebSearchResult>, urls: impl Iterator<Item = &'a str>) {
    for url in urls {
        found.push(WebSearchResult {
            title: String::new(),
            url: url.to_owned(),
            snippet: String::new(),
        });
    }
}

/// `found` with each address once, at its first place, keeping the first
/// title and joining the excerpts that cite it.
fn merge(found: Vec<WebSearchResult>) -> Vec<WebSearchResult> {
    let mut merged: Vec<WebSearchResult> = Vec::new();
    for result in found {
        let key = clean_url(&result.url).unwrap_or_else(|| result.url.clone());
        let known = merged
            .iter_mut()
            .find(|known| clean_url(&known.url).unwrap_or_else(|| known.url.clone()) == key);
        match known {
            Some(known) => {
                if known.title.trim().is_empty() {
                    known.title = result.title;
                }
                let snippet = result.snippet.trim();
                if !snippet.is_empty()
                    && !known.snippet.contains(snippet)
                    && known.snippet.len() < MAX_SNIPPET_BYTES
                {
                    if !known.snippet.is_empty() {
                        known.snippet.push(' ');
                    }
                    known.snippet.push_str(snippet);
                }
            }
            None => merged.push(result),
        }
    }
    merged
}

/// The paragraph of `text` around the character at `start`, without its
/// Markdown links, which name the sources the result already carries.
fn citing_paragraph(text: &str, start: usize) -> String {
    let at = text
        .char_indices()
        .nth(start)
        .map_or(text.len(), |(index, _)| index);
    let begin = text[..at].rfind("\n\n").map_or(0, |index| index + 2);
    let end = text[at..]
        .find("\n\n")
        .map_or(text.len(), |index| at + index);
    one_line(&without_links(&text[begin..end]), MAX_SNIPPET_BYTES)
}

/// `text` with each Markdown link `[label](address)` as its label, and a
/// link in parentheses, as a citation reads, left out.
fn without_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let Some(close) = rest[open..].find("](").map(|index| open + index) else {
            break;
        };
        let Some(end) = rest[close + 2..].find(')').map(|index| close + 2 + index) else {
            break;
        };
        let label = &rest[open + 1..close];
        let before = &rest[..open];
        let wrapped = before.ends_with('(') && rest[end + 1..].starts_with(')');
        if wrapped {
            out.push_str(before.trim_end_matches('(').trim_end());
            rest = &rest[end + 2..];
        } else {
            out.push_str(before);
            out.push_str(label);
            rest = &rest[end + 1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web_access::{TransportResponse, test_server::FakeServer};

    fn request(query: &str) -> WebSearchRequest {
        WebSearchRequest {
            query: query.into(),
            max_results: 5,
            limits: WebAccessLimits::default(),
        }
    }

    fn native(api: NativeSearchApi) -> NativeSearch {
        NativeSearch {
            api,
            model: "the-model".into(),
            credential: Zeroizing::new("sk-secret".into()),
            base: None,
            only: false,
        }
    }

    fn json_answer(body: &Value) -> TransportResponse {
        TransportResponse {
            status: 200,
            headers: vec![("content-type".into(), "application/json".into())],
            body: body.to_string().into_bytes(),
        }
    }

    /// An answer from OpenAI's Responses API with web search, as its API
    /// reference shows one.
    fn openai_answer() -> Value {
        let text = "Tokio is Rust's most used async runtime. \
                    ([tokio.rs](https://tokio.rs/?utm_source=openai))\n\n\
                    Its runtime bundles a scheduler, an I/O driver and timers. \
                    ([docs.rs](https://docs.rs/tokio/latest/tokio/runtime/?utm_source=openai))";
        let second = text.find("Its runtime").unwrap();
        let second = text[..second].chars().count();
        json!({
            "id": "resp_1",
            "object": "response",
            "output": [
                {
                    "type": "web_search_call",
                    "id": "ws_1",
                    "status": "completed",
                    "action": {
                        "type": "search",
                        "query": "rust tokio runtime",
                        "sources": [
                            { "type": "url", "url": "https://tokio.rs/" },
                            { "type": "url", "url": "https://github.com/tokio-rs/tokio" }
                        ]
                    }
                },
                {
                    "type": "message",
                    "id": "msg_1",
                    "role": "assistant",
                    "status": "completed",
                    "content": [{
                        "type": "output_text",
                        "text": text,
                        "annotations": [
                            {
                                "type": "url_citation",
                                "start_index": 41,
                                "end_index": 90,
                                "url": "https://tokio.rs/?utm_source=openai",
                                "title": "Tokio - An asynchronous Rust runtime"
                            },
                            {
                                "type": "url_citation",
                                "start_index": second + 60,
                                "end_index": second + 140,
                                "url": "https://docs.rs/tokio/latest/tokio/runtime/?utm_source=openai",
                                "title": "tokio::runtime - Rust"
                            }
                        ]
                    }]
                }
            ]
        })
    }

    #[test]
    fn each_provider_kind_routes_to_its_own_search_or_the_keyless_services() {
        for (kind, endpoint, api) in [
            ("chatgpt", None, Some(NativeSearchApi::ChatGpt)),
            ("openai", None, Some(NativeSearchApi::OpenAi)),
            ("openai_resp", None, Some(NativeSearchApi::OpenAi)),
            ("anthropic", None, Some(NativeSearchApi::Anthropic)),
            ("deepseek", None, Some(NativeSearchApi::DeepSeek)),
            ("xai", None, Some(NativeSearchApi::Xai)),
            ("open_router", None, Some(NativeSearchApi::OpenRouter)),
            ("gemini", None, None),
            ("ollama", None, None),
            ("groq", None, None),
            ("together", None, None),
            ("fireworks", None, None),
            ("cohere", None, None),
            ("openai", Some("http://localhost:1234/v1"), None),
            ("anthropic", Some("https://proxy.example.com/v1"), None),
        ] {
            assert_eq!(
                NativeSearchApi::for_provider(kind, endpoint),
                api,
                "{kind} {endpoint:?}"
            );
        }
    }

    #[test]
    fn a_responses_answer_gives_its_citations_with_the_paragraph_that_cites_each() {
        let sources = clean_results(responses_sources(&openai_answer()), 5);

        assert_eq!(
            sources,
            [
                WebSearchResult {
                    title: "Tokio - An asynchronous Rust runtime".into(),
                    url: "https://tokio.rs/".into(),
                    snippet: "Tokio is Rust's most used async runtime.".into(),
                },
                WebSearchResult {
                    title: "tokio::runtime - Rust".into(),
                    url: "https://docs.rs/tokio/latest/tokio/runtime/".into(),
                    snippet: "Its runtime bundles a scheduler, an I/O driver and timers.".into(),
                },
                WebSearchResult {
                    title: String::new(),
                    url: "https://github.com/tokio-rs/tokio".into(),
                    snippet: String::new(),
                },
            ]
        );
    }

    #[test]
    fn xai_and_openrouter_answers_give_their_citations() {
        // xAI lists the addresses it read beside the answer.
        let xai = json!({
            "output": [{
                "type": "message",
                "content": [{
                    "type": "output_text",
                    "text": "Grok answers.",
                    "annotations": [{
                        "type": "url_citation",
                        "url": "https://x.example.com/post",
                        "title": "1",
                        "start_index": 0,
                        "end_index": 5
                    }]
                }]
            }],
            "citations": ["https://x.example.com/post", "https://news.example.com/story"]
        });
        let sources = clean_results(responses_sources(&xai), 5);
        assert_eq!(
            sources
                .iter()
                .map(|source| source.url.as_str())
                .collect::<Vec<_>>(),
            [
                "https://x.example.com/post",
                "https://news.example.com/story"
            ]
        );

        // OpenRouter's citations carry the excerpt its search returned.
        let openrouter = json!({
            "output": [{
                "type": "message",
                "content": [{
                    "type": "output_text",
                    "text": "Bitcoin is at $63,992.",
                    "annotations": [{
                        "type": "url_citation",
                        "url": "https://prices.example.com/btc",
                        "title": "BTC price",
                        "content": "Bitcoin (BTC) is $63,992 USD.",
                        "start_index": 0,
                        "end_index": 10
                    }]
                }]
            }]
        });
        assert_eq!(
            clean_results(responses_sources(&openrouter), 5),
            [WebSearchResult {
                title: "BTC price".into(),
                url: "https://prices.example.com/btc".into(),
                snippet: "Bitcoin (BTC) is $63,992 USD.".into(),
            }]
        );
    }

    /// An answer from Anthropic's Messages API with web search, as its
    /// documentation shows one.
    fn anthropic_answer(stop_reason: &str) -> Value {
        json!({
            "id": "msg_1",
            "type": "message",
            "role": "assistant",
            "stop_reason": stop_reason,
            "content": [
                { "type": "text", "text": "I'll search for that." },
                {
                    "type": "server_tool_use",
                    "id": "srvtoolu_1",
                    "name": "web_search",
                    "input": { "query": "rust tokio runtime" }
                },
                {
                    "type": "web_search_tool_result",
                    "tool_use_id": "srvtoolu_1",
                    "content": [
                        {
                            "type": "web_search_result",
                            "url": "https://tokio.rs/",
                            "title": "Tokio - An asynchronous Rust runtime",
                            "encrypted_content": "EqgfCioIARgB...",
                            "page_age": "December 1, 2026"
                        },
                        {
                            "type": "web_search_result",
                            "url": "https://docs.rs/tokio/",
                            "title": "tokio - Rust",
                            "encrypted_content": "EqgfCioIARgC..."
                        }
                    ]
                },
                {
                    "type": "text",
                    "text": "Tokio is an asynchronous runtime for Rust.",
                    "citations": [{
                        "type": "web_search_result_location",
                        "url": "https://tokio.rs/",
                        "title": "Tokio - An asynchronous Rust runtime",
                        "encrypted_index": "Eo8BCioIAhgB...",
                        "cited_text": "Tokio is an asynchronous runtime for the Rust programming language."
                    }]
                }
            ]
        })
    }

    #[test]
    fn a_messages_answer_gives_its_citations_then_the_other_results() {
        assert_eq!(
            clean_results(messages_sources(&anthropic_answer("end_turn")), 5),
            [
                WebSearchResult {
                    title: "Tokio - An asynchronous Rust runtime".into(),
                    url: "https://tokio.rs/".into(),
                    snippet: "Tokio is an asynchronous runtime for the Rust programming language."
                        .into(),
                },
                WebSearchResult {
                    title: "tokio - Rust".into(),
                    url: "https://docs.rs/tokio/".into(),
                    snippet: String::new(),
                },
            ]
        );
        let failed_search = json!({
            "content": [{
                "type": "web_search_tool_result",
                "tool_use_id": "srvtoolu_1",
                "content": { "type": "web_search_tool_result_error", "error_code": "too_many_requests" }
            }]
        });
        assert!(messages_sources(&failed_search).is_empty());
    }

    #[test]
    fn markdown_links_leave_the_citing_paragraph() {
        assert_eq!(
            without_links("Fast ([tokio.rs](https://tokio.rs/)) and [safe](https://a.example/)."),
            "Fast and safe."
        );
        assert_eq!(
            citing_paragraph("One.\n\nTwo. ([a](b))\n\nThree.", 7),
            "Two."
        );
    }

    #[tokio::test]
    async fn openai_gets_one_request_with_only_its_search_tool() {
        let server = FakeServer::new(vec![(
            "https://api.openai.com/v1/responses",
            json_answer(&openai_answer()),
        )]);

        let found = search(
            server.clone(),
            WebAccessLimits::default(),
            &native(NativeSearchApi::OpenAi),
            &request("rust tokio runtime"),
        )
        .await
        .unwrap();

        assert_eq!(found.len(), 3);
        let hops = server.hops();
        assert_eq!(hops.len(), 1);
        assert!(
            hops[0]
                .headers
                .contains(&("authorization".into(), "Bearer sk-secret".into()))
        );
        let body: Value = serde_json::from_slice(&hops[0].body).unwrap();
        assert_eq!(body["model"], "the-model");
        assert_eq!(body["tools"], json!([{ "type": "web_search" }]));
        assert_eq!(body["tool_choice"], "required");
        assert_eq!(body["store"], false);
        assert!(
            body["input"]
                .as_str()
                .unwrap()
                .contains("rust tokio runtime")
        );
    }

    #[tokio::test]
    async fn the_chatgpt_plan_streams_and_its_completed_response_is_read() {
        let completed = json!({ "type": "response.completed", "response": openai_answer() });
        let stream = format!(
            "event: response.created\ndata: {{\"type\":\"response.created\"}}\n\n\
             event: response.completed\ndata: {completed}\n\n"
        );
        let server = FakeServer::new(vec![(
            "https://api.openai.com/v1/responses",
            TransportResponse {
                status: 200,
                headers: vec![("content-type".into(), "text/event-stream".into())],
                body: stream.into_bytes(),
            },
        )]);

        let found = search(
            server.clone(),
            WebAccessLimits::default(),
            &native(NativeSearchApi::ChatGpt),
            &request("rust tokio runtime"),
        )
        .await
        .unwrap();

        assert_eq!(found[0].url, "https://tokio.rs/");
        let body: Value = serde_json::from_slice(&server.hops()[0].body).unwrap();
        assert_eq!(body["stream"], true);
        assert_eq!(body["store"], false);
        assert_eq!(body["tools"], json!([{ "type": "web_search" }]));
        assert_eq!(body["input"][0]["role"], "user");
    }

    #[tokio::test]
    async fn xai_and_openrouter_use_their_own_hosts_and_tools() {
        for (api, url, tool) in [
            (
                NativeSearchApi::Xai,
                "https://api.x.ai/v1/responses",
                json!({ "type": "web_search" }),
            ),
            (
                NativeSearchApi::OpenRouter,
                "https://openrouter.ai/api/v1/responses",
                json!({ "type": "openrouter:web_search", "parameters": { "max_results": 5 } }),
            ),
        ] {
            let server = FakeServer::new(vec![(url, json_answer(&openai_answer()))]);

            search(
                server.clone(),
                WebAccessLimits::default(),
                &native(api),
                &request("tokio"),
            )
            .await
            .unwrap();

            let body: Value = serde_json::from_slice(&server.hops()[0].body).unwrap();
            assert_eq!(body["tools"], json!([tool]), "{api:?}");
            assert!(body.get("tool_choice").is_none(), "{api:?}");
        }
    }

    #[tokio::test]
    async fn a_paused_messages_turn_goes_on_until_it_finds_sources() {
        let paused = json!({
            "stop_reason": "pause_turn",
            "content": [{
                "type": "server_tool_use",
                "id": "srvtoolu_1",
                "name": "web_search",
                "input": { "query": "tokio" }
            }]
        });
        let server = FakeServer::new(vec![
            (
                "https://api.anthropic.com/v1/messages",
                json_answer(&paused),
            ),
            (
                "https://api.anthropic.com/v1/messages",
                json_answer(&anthropic_answer("end_turn")),
            ),
        ]);

        let found = search(
            server.clone(),
            WebAccessLimits::default(),
            &native(NativeSearchApi::Anthropic),
            &request("tokio"),
        )
        .await
        .unwrap();

        assert_eq!(found[0].url, "https://tokio.rs/");
        let hops = server.hops();
        assert_eq!(hops.len(), 2);
        assert!(
            hops[0]
                .headers
                .contains(&("x-api-key".into(), "sk-secret".into()))
        );
        let first: Value = serde_json::from_slice(&hops[0].body).unwrap();
        assert_eq!(
            first["tools"],
            json!([{ "type": "web_search_20250305", "name": "web_search", "max_uses": 1 }])
        );
        assert!(first.get("thinking").is_none());
        let second: Value = serde_json::from_slice(&hops[1].body).unwrap();
        assert_eq!(second["messages"][1]["role"], "assistant");
        assert_eq!(second["messages"][1]["content"], paused["content"]);
    }

    #[tokio::test]
    async fn deepseek_searches_through_its_messages_api_without_thinking() {
        let server = FakeServer::new(vec![(
            "https://api.deepseek.com/anthropic/v1/messages",
            json_answer(&anthropic_answer("end_turn")),
        )]);

        search(
            server.clone(),
            WebAccessLimits::default(),
            &native(NativeSearchApi::DeepSeek),
            &request("tokio"),
        )
        .await
        .unwrap();

        let body: Value = serde_json::from_slice(&server.hops()[0].body).unwrap();
        assert_eq!(body["thinking"], json!({ "type": "disabled" }));
    }

    #[tokio::test]
    async fn a_refused_or_empty_search_fails_without_the_providers_answer() {
        for answer in [
            TransportResponse {
                status: 400,
                headers: Vec::new(),
                body: b"{\"error\":{\"message\":\"web search raw detail\"}}".to_vec(),
            },
            json_answer(&json!({ "output": [] })),
        ] {
            let server = FakeServer::new(vec![("https://api.openai.com/v1/responses", answer)]);

            let error = search(
                server.clone(),
                WebAccessLimits::default(),
                &native(NativeSearchApi::OpenAi),
                &request("tokio"),
            )
            .await
            .unwrap_err();

            assert_eq!(error.code, "web_search_failed");
            let shown = serde_json::to_string(&error).unwrap();
            assert!(!shown.contains("raw detail") && !shown.contains("sk-secret"));
        }
        let debug = format!("{:?}", native(NativeSearchApi::OpenAi));
        assert!(!debug.contains("sk-secret"), "{debug}");
    }
}
