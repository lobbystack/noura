//! The search services that answer without an account or a key: Exa and
//! Parallel over MCP, and Tavily over its JSON API. Each takes the query
//! and answers with titles, addresses and excerpts. They limit how often
//! one address may search, so the pool keeps one service while it answers
//! and moves to another when one fails. A service that says its limit is
//! reached rests for as long as it asks, a minute at most, and one whose
//! free quota is used up rests 15 minutes.
//! Each request goes through the host request boundary to the service's
//! one host. Exa refuses requests that reach it over IPv6, so its
//! requests use IPv4.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::{
    HostRequest, HostRequests, WebAccessLimits, WebMethod, WebSearchRequest, WebSearchResult,
    WebTransport, mcp, parse_https_url,
};
use crate::{CoreError, ErrorCategory};

const OPERATION: &str = "web_search";

/// How long a service that says it is busy rests when it doesn't say.
const BUSY_REST: Duration = Duration::from_secs(60);

/// The longest a service rests for what its `retry-after` header asks,
/// as long as the sync client sits out a rate limit, so no header can
/// keep a service away for good or overflow the clock.
const LONGEST_RETRY_AFTER: Duration = Duration::from_secs(60);

/// The longest one service may take to answer before the pool tries
/// another.
const SERVICE_TIMEOUT: Duration = Duration::from_secs(10);

/// The most bytes of one result's excerpt the model gets.
pub(crate) const MAX_SNIPPET_BYTES: usize = 1200;

/// Why a search service failed, and how long it rests, if it does.
#[derive(Debug)]
pub(crate) struct ServiceFailure {
    pub(crate) error: CoreError,
    pub(crate) rest: Option<Duration>,
}

impl ServiceFailure {
    /// A service that answered the call with an error, as when its free
    /// quota is used up.
    pub(crate) fn quota() -> Self {
        Self {
            error: rate_limited(),
            rest: Some(mcp::QUOTA_REST),
        }
    }
}

impl From<CoreError> for ServiceFailure {
    fn from(mut error: CoreError) -> Self {
        error.operation = OPERATION.to_owned();
        Self { error, rest: None }
    }
}

/// What a service refusing with `status` means, and how long it rests: a
/// 429 for as long as its `retry-after` header says, up to a minute, or a
/// minute when it says nothing, and a 402 or 432, which say a quota is
/// used up, for 15 minutes.
pub(crate) fn refused_for_status(status: u16, headers: &[(String, String)]) -> ServiceFailure {
    tracing::warn!(status, "a web search service refused a search");
    match status {
        429 => ServiceFailure {
            error: rate_limited(),
            rest: Some(
                header(headers, "retry-after")
                    .and_then(retry_after)
                    .unwrap_or(BUSY_REST),
            ),
        },
        402 | 432 => ServiceFailure::quota(),
        _ => {
            let mut error = failed();
            error.retryable = status >= 500;
            ServiceFailure { error, rest: None }
        }
    }
}

/// How long a `retry-after` header asks to wait, a number of seconds or
/// until an HTTP date, up to [`LONGEST_RETRY_AFTER`].
fn retry_after(value: &str) -> Option<Duration> {
    let value = value.trim();
    let wait = match value.parse::<u64>() {
        Ok(seconds) => Duration::from_secs(seconds),
        Err(_) => {
            let until = jiff::fmt::rfc2822::parse(value).ok()?.timestamp();
            let wait = until.duration_since(jiff::Timestamp::now());
            Duration::try_from(wait).unwrap_or(Duration::ZERO)
        }
    };
    Some(wait.min(LONGEST_RETRY_AFTER))
}

/// When a service that rests `rest` from `now` is free again: a rest the
/// clock can't hold ends after [`LONGEST_RETRY_AFTER`].
fn rested_until(now: Instant, rest: Duration) -> Instant {
    now.checked_add(rest)
        .or_else(|| now.checked_add(LONGEST_RETRY_AFTER))
        .unwrap_or(now)
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

pub(crate) fn rate_limited() -> CoreError {
    let mut error = CoreError::new(
        "web_search_rate_limited",
        ErrorCategory::Transient,
        "The web search services are busy",
        OPERATION,
    );
    error.retryable = true;
    error
}

pub(crate) fn failed() -> CoreError {
    CoreError::new(
        "web_search_failed",
        ErrorCategory::Provider,
        "The web search service couldn't answer",
        OPERATION,
    )
}

pub(crate) fn unreadable() -> ServiceFailure {
    tracing::warn!("a web search service answered with something Noura can't read");
    ServiceFailure {
        error: CoreError::new(
            "web_search_response_invalid",
            ErrorCategory::Provider,
            "The web search service answered with something Noura can't read",
            OPERATION,
        ),
        rest: None,
    }
}

/// A search service that answers without a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeylessService {
    Exa,
    Parallel,
    Tavily,
}

impl KeylessService {
    /// Every keyless service, in the order the pool knows them.
    pub const ALL: [Self; 3] = [Self::Exa, Self::Parallel, Self::Tavily];

    /// The service's name, as Noura shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Exa => "Exa",
            Self::Parallel => "Parallel",
            Self::Tavily => "Tavily",
        }
    }

    /// The one host the service's searches go to.
    pub fn host(self) -> &'static str {
        match self {
            Self::Exa => "mcp.exa.ai",
            Self::Parallel => "mcp.parallel.ai",
            Self::Tavily => "api.tavily.com",
        }
    }

    fn endpoint(self) -> &'static str {
        match self {
            Self::Exa => "https://mcp.exa.ai/mcp",
            Self::Parallel => "https://mcp.parallel.ai/mcp",
            Self::Tavily => "https://api.tavily.com/search",
        }
    }

    /// Search with `request` over `transport`, within `limits`. `key`, if
    /// you have one for the service, raises its limits; without one the
    /// service answers as it does for anyone.
    pub(crate) async fn search(
        self,
        transport: Arc<dyn WebTransport>,
        limits: WebAccessLimits,
        request: &WebSearchRequest,
        key: Option<&str>,
    ) -> Result<Vec<WebSearchResult>, ServiceFailure> {
        let mut requests = HostRequests::new(transport, limits)?;
        if self == Self::Exa {
            requests = requests.ipv4_only();
        }
        let count = request.max_results;
        let bearer = |key: &str| vec![("authorization".to_owned(), format!("Bearer {key}"))];
        let found = match self {
            Self::Exa => {
                let headers = key
                    .map(|key| vec![("x-api-key".to_owned(), key.to_owned())])
                    .unwrap_or_default();
                let result = mcp::call_tool(
                    &requests,
                    self.endpoint(),
                    self.host(),
                    "web_search_exa",
                    json!({ "query": request.query, "numResults": count }),
                    headers,
                )
                .await?;
                exa_results(&result)
            }
            Self::Parallel => {
                let result = mcp::call_tool(
                    &requests,
                    self.endpoint(),
                    self.host(),
                    "web_search",
                    json!({ "objective": request.query, "search_queries": [request.query] }),
                    key.map(bearer).unwrap_or_default(),
                )
                .await?;
                parallel_results(&result)
            }
            Self::Tavily => {
                let mut headers = vec![
                    ("content-type".to_owned(), "application/json".to_owned()),
                    ("accept".to_owned(), "application/json".to_owned()),
                    ("user-agent".to_owned(), "Noura".to_owned()),
                ];
                match key {
                    Some(key) => headers.extend(bearer(key)),
                    None => headers.push(("x-tavily-access-mode".to_owned(), "keyless".to_owned())),
                }
                let body = json!({
                    "query": request.query,
                    "search_depth": "basic",
                    "max_results": count,
                });
                let response = requests
                    .send(
                        HostRequest {
                            method: WebMethod::Post,
                            url: self.endpoint().to_owned(),
                            headers,
                            body: body.to_string().into_bytes(),
                        },
                        &[self.host().to_owned()],
                    )
                    .await
                    .map_err(ServiceFailure::from)?;
                if !(200..300).contains(&response.status) {
                    return Err(refused_for_status(response.status, &response.headers));
                }
                let answer: Value =
                    serde_json::from_slice(&response.body).map_err(|_| unreadable())?;
                tavily_results(&answer)
            }
        };
        let found = found.ok_or_else(unreadable)?;
        Ok(clean_results(found, count))
    }
}

/// Exa's answer: blocks of `Title:`, `URL:` and `Highlights:` or `Text:`
/// lines, between `---` lines.
fn exa_results(result: &Value) -> Option<Vec<WebSearchResult>> {
    let content = result.get("content")?.as_array()?;
    let text = content
        .iter()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n\n---\n\n");
    let field = |block: &str, name: &str| {
        block.lines().find_map(|line| {
            line.strip_prefix(name)
                .and_then(|rest| rest.strip_prefix(':'))
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty() && value != "N/A")
        })
    };
    Some(
        text.split("\n---\n")
            .filter_map(|block| {
                let url = field(block, "URL")?;
                let excerpt = block
                    .find("\nHighlights:")
                    .or_else(|| block.find("\nText:"))
                    .map(|start| {
                        let rest = &block[start + 1..];
                        rest.split_once(':').map_or("", |(_, text)| text)
                    })
                    .unwrap_or_default();
                Some(WebSearchResult {
                    title: field(block, "Title").unwrap_or_default(),
                    url,
                    snippet: excerpt.to_owned(),
                })
            })
            .collect(),
    )
}

/// Parallel's answer: its results with their excerpts, in the call's
/// structured content or as JSON in its text.
fn parallel_results(result: &Value) -> Option<Vec<WebSearchResult>> {
    let structured = result.get("structuredContent").cloned().or_else(|| {
        let text = result
            .get("content")?
            .as_array()?
            .iter()
            .find_map(|part| part.get("text").and_then(Value::as_str))?;
        serde_json::from_str(text).ok()
    })?;
    let results = structured.get("results")?.as_array()?;
    Some(
        results
            .iter()
            .filter_map(|item| {
                let excerpts = item
                    .get("excerpts")
                    .and_then(Value::as_array)
                    .map(|excerpts| {
                        excerpts
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default();
                Some(WebSearchResult {
                    title: text(item, "title"),
                    url: item.get("url")?.as_str()?.to_owned(),
                    snippet: excerpts,
                })
            })
            .collect(),
    )
}

/// Tavily's answer: its results with their content.
fn tavily_results(answer: &Value) -> Option<Vec<WebSearchResult>> {
    let results = answer.get("results")?.as_array()?;
    Some(
        results
            .iter()
            .filter_map(|item| {
                Some(WebSearchResult {
                    title: text(item, "title"),
                    url: item.get("url")?.as_str()?.to_owned(),
                    snippet: text(item, "content"),
                })
            })
            .collect(),
    )
}

fn text(item: &Value, field: &str) -> String {
    item.get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// `found` with each result's address checked and its text on one line,
/// each address once, and at most `count` of them. A result without an
/// HTTPS address on a public host is left out.
pub(crate) fn clean_results(found: Vec<WebSearchResult>, count: usize) -> Vec<WebSearchResult> {
    let mut seen = HashSet::new();
    found
        .into_iter()
        .filter_map(|result| {
            let url = clean_url(&result.url)?;
            seen.insert(url.clone()).then(|| WebSearchResult {
                title: one_line(&result.title, 300),
                url,
                snippet: one_line(&result.snippet, MAX_SNIPPET_BYTES),
            })
        })
        .take(count)
        .collect()
}

/// `url` checked as a public HTTPS address, without the `utm_` tracking
/// parameters some services add.
pub(crate) fn clean_url(url: &str) -> Option<String> {
    let mut url = parse_https_url(url.trim(), OPERATION).ok()?;
    let kept: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(name, _)| !name.starts_with("utm_"))
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect();
    if url.query().is_some() {
        if kept.is_empty() {
            url.set_query(None);
        } else {
            url.query_pairs_mut().clear().extend_pairs(kept);
        }
    }
    Some(url.into())
}

/// `text` with its runs of white space as single spaces, cut to at most
/// `limit` bytes at a character boundary.
pub(crate) fn one_line(text: &str, limit: usize) -> String {
    let mut line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.len() > limit {
        let mut end = limit;
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        line.truncate(end);
        line.push('…');
    }
    line
}

/// The current time, as the pool reads it. Tests move it by hand.
pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// The keyless search services, with which one answers now and which
/// rest.
pub struct KeylessPool {
    services: Vec<KeylessService>,
    state: Mutex<PoolState>,
    clock: Clock,
    /// Whether a search with no service in use picks one at random, so
    /// searches from many devices spread across the services.
    shuffle: bool,
}

#[derive(Default)]
struct PoolState {
    /// The service that answered last, which the next search tries first.
    current: Option<KeylessService>,
    /// The services that rest, each until when.
    resting: HashMap<KeylessService, Instant>,
}

impl Default for KeylessPool {
    fn default() -> Self {
        Self::new(KeylessService::ALL.to_vec(), Arc::new(Instant::now), true)
    }
}

impl KeylessPool {
    /// A pool of `services`, with time from `clock`, which picks the first
    /// service at random when `shuffle` says so and in order otherwise.
    pub fn new(services: Vec<KeylessService>, clock: Clock, shuffle: bool) -> Self {
        Self {
            services,
            state: Mutex::new(PoolState::default()),
            clock,
            shuffle,
        }
    }

    /// The service the next search tries first, if one is free.
    pub fn current(&self) -> Option<KeylessService> {
        self.next(&HashSet::new())
    }

    /// The service the next search will go to, remembered so the search
    /// actually goes there.
    pub fn pin(&self) -> Option<KeylessService> {
        let chosen = self.next(&HashSet::new())?;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.current.is_none() {
            state.current = Some(chosen);
        }
        Some(state.current.unwrap_or(chosen))
    }

    /// Search with `request` over `transport` by `deadline`: with the
    /// service in use while it answers, or else each free service in turn
    /// until one answers. Returns the results and the service that found
    /// them.
    pub(crate) async fn search(
        &self,
        transport: Arc<dyn WebTransport>,
        request: &WebSearchRequest,
        deadline: Instant,
    ) -> crate::Result<(Vec<WebSearchResult>, KeylessService)> {
        let mut tried = HashSet::new();
        let mut last = None;
        while let Some(service) = self.next(&tried) {
            tried.insert(service);
            let left = deadline.saturating_duration_since(Instant::now());
            if left < Duration::from_millis(500) {
                break;
            }
            let timeout = left.min(SERVICE_TIMEOUT);
            let limits = WebAccessLimits {
                request_timeout: timeout,
                ..request.limits
            };
            let answer = tokio::time::timeout(
                timeout,
                service.search(transport.clone(), limits, request, None),
            )
            .await
            .unwrap_or_else(|_| Err(ServiceFailure::from(super::timeout_error(OPERATION))));
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            match answer {
                Ok(results) => {
                    state.current = Some(service);
                    return Ok((results, service));
                }
                Err(failure) => {
                    tracing::warn!(
                        service = service.name(),
                        code = %failure.error.code,
                        "a web search service failed, so Noura tries another"
                    );
                    if let Some(rest) = failure.rest {
                        state
                            .resting
                            .insert(service, rested_until((self.clock)(), rest));
                    }
                    if state.current == Some(service) {
                        state.current = None;
                    }
                    last = Some(failure.error);
                }
            }
        }
        Err(last.unwrap_or_else(rate_limited))
    }

    /// The service to try next, among those not in `tried`: the one in use
    /// while it doesn't rest, or else a free one.
    fn next(&self, tried: &HashSet<KeylessService>) -> Option<KeylessService> {
        let now = (self.clock)();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.resting.retain(|_, until| *until > now);
        let free = |service: &KeylessService| {
            !state.resting.contains_key(service) && !tried.contains(service)
        };
        if let Some(current) = state.current.filter(free) {
            return Some(current);
        }
        let available: Vec<KeylessService> = self.services.iter().copied().filter(free).collect();
        if available.is_empty() {
            return None;
        }
        let index = if self.shuffle {
            usize::try_from(uuid::Uuid::new_v4().as_u128() % available.len() as u128).unwrap_or(0)
        } else {
            0
        };
        Some(available[index])
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::web_access::{
        TransportResponse,
        test_server::{FakeServer, PUBLIC},
    };

    const EXA: &str = "https://mcp.exa.ai/mcp";
    const PARALLEL: &str = "https://mcp.parallel.ai/mcp";
    const TAVILY: &str = "https://api.tavily.com/search";

    fn request(query: &str, max_results: usize) -> WebSearchRequest {
        WebSearchRequest {
            query: query.into(),
            max_results,
            limits: WebAccessLimits::default(),
        }
    }

    fn json_answer(status: u16, body: &Value) -> TransportResponse {
        TransportResponse {
            status,
            headers: vec![("content-type".into(), "application/json".into())],
            body: body.to_string().into_bytes(),
        }
    }

    fn events(message: &Value) -> TransportResponse {
        TransportResponse {
            status: 200,
            headers: vec![("content-type".into(), "text/event-stream".into())],
            body: format!("event: message\ndata: {message}\n\n").into_bytes(),
        }
    }

    fn status(status: u16, headers: &[(&str, &str)]) -> TransportResponse {
        TransportResponse {
            status,
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            body: b"{\"error\":\"raw detail\"}".to_vec(),
        }
    }

    /// Exa's answer as its MCP server sends it, recorded on 2026-12-12.
    fn exa_answer() -> TransportResponse {
        let text = "Title: Tokio - An asynchronous Rust runtime\nURL: https://tokio.rs/\n\
                    Published: N/A\nAuthor: N/A\nHighlights:\n## Tokio is an asynchronous \
                    runtime for the Rust programming language.\n\n...\n\nIt provides the \
                    building blocks.\n\n---\n\nTitle: tokio::runtime - Rust\n\
                    URL: https://docs.rs/tokio/latest/tokio/runtime/\nPublished: N/A\n\
                    Author: N/A\nHighlights:\nAsynchronous applications require runtime \
                    support.\n\n---\n\nTitle: Plain\nURL: http://old.example.com/\n\
                    Highlights:\nNot over HTTPS";
        events(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": { "content": [{ "type": "text", "text": text }] }
        }))
    }

    /// Parallel's answer as its MCP server sends it, recorded on
    /// 2026-12-12 and cut short.
    fn parallel_answer() -> TransportResponse {
        let structured = json!({
            "search_id": "search_1",
            "results": [
                {
                    "url": "https://tokio.rs/",
                    "title": "Tokio - An asynchronous Rust runtime",
                    "publish_date": null,
                    "excerpts": ["Build reliable network applications", "without compromising speed."]
                },
                {
                    "url": "https://github.com/tokio-rs/tokio?utm_source=parallel",
                    "title": "GitHub - tokio-rs/tokio",
                    "publish_date": null,
                    "excerpts": []
                }
            ],
            "warnings": null
        });
        events(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "content": [{ "type": "text", "text": structured.to_string() }],
                "isError": false,
                "structuredContent": structured
            }
        }))
    }

    /// Tavily's answer, recorded on 2026-12-12 and cut short.
    fn tavily_answer() -> TransportResponse {
        json_answer(
            200,
            &json!({
                "query": "rust tokio runtime",
                "answer": null,
                "results": [
                    {
                        "url": "https://tokio.rs?ref=blog.example.com",
                        "title": "Tokio - An asynchronous Rust runtime",
                        "score": 0.83,
                        "content": "# Tracing\n## Unified insight into the application.",
                        "raw_content": null
                    }
                ]
            }),
        )
    }

    async fn search_with(
        service: KeylessService,
        server: &Arc<FakeServer>,
        query: &str,
    ) -> Result<Vec<WebSearchResult>, ServiceFailure> {
        service
            .search(
                server.clone(),
                WebAccessLimits::default(),
                &request(query, 2),
                None,
            )
            .await
    }

    #[tokio::test]
    async fn exa_is_called_over_mcp_on_ipv4_and_its_text_answer_is_read() {
        let server = FakeServer::new(vec![(EXA, exa_answer())]);

        let results = search_with(KeylessService::Exa, &server, "rust tokio runtime")
            .await
            .unwrap();

        assert_eq!(
            results,
            [
                WebSearchResult {
                    title: "Tokio - An asynchronous Rust runtime".into(),
                    url: "https://tokio.rs/".into(),
                    snippet: "## Tokio is an asynchronous runtime for the Rust programming \
                              language. ... It provides the building blocks."
                        .into(),
                },
                WebSearchResult {
                    title: "tokio::runtime - Rust".into(),
                    url: "https://docs.rs/tokio/latest/tokio/runtime/".into(),
                    snippet: "Asynchronous applications require runtime support.".into(),
                },
            ]
        );
        let hops = server.hops();
        assert_eq!(hops.len(), 1);
        assert_eq!(hops[0].method, WebMethod::Post);
        // mcp.exa.ai resolves to an IPv6 address too, which isn't used.
        assert!(hops[0].addresses.iter().all(|address| address.is_ipv4()));
        assert!(!hops[0].addresses.is_empty());
        let body: Value = serde_json::from_slice(&hops[0].body).unwrap();
        assert_eq!(
            body,
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": "web_search_exa",
                    "arguments": { "query": "rust tokio runtime", "numResults": 2 }
                }
            })
        );
        assert!(hops[0].headers.contains(&(
            "accept".into(),
            "application/json, text/event-stream".into()
        )));
    }

    #[tokio::test]
    async fn parallel_is_called_over_mcp_and_its_structured_answer_is_read() {
        let server = FakeServer::new(vec![(PARALLEL, parallel_answer())]);

        let results = search_with(KeylessService::Parallel, &server, "tokio")
            .await
            .unwrap();

        assert_eq!(
            results,
            [
                WebSearchResult {
                    title: "Tokio - An asynchronous Rust runtime".into(),
                    url: "https://tokio.rs/".into(),
                    snippet: "Build reliable network applications without compromising speed."
                        .into(),
                },
                WebSearchResult {
                    title: "GitHub - tokio-rs/tokio".into(),
                    url: "https://github.com/tokio-rs/tokio".into(),
                    snippet: String::new(),
                },
            ]
        );
        let body: Value = serde_json::from_slice(&server.hops()[0].body).unwrap();
        assert_eq!(
            body["params"],
            json!({
                "name": "web_search",
                "arguments": { "objective": "tokio", "search_queries": ["tokio"] }
            })
        );
    }

    #[tokio::test]
    async fn tavily_is_called_keyless_and_its_json_answer_is_read() {
        let server = FakeServer::new(vec![(TAVILY, tavily_answer())]);

        let results = search_with(KeylessService::Tavily, &server, "tokio")
            .await
            .unwrap();

        assert_eq!(
            results,
            [WebSearchResult {
                title: "Tokio - An asynchronous Rust runtime".into(),
                url: "https://tokio.rs/?ref=blog.example.com".into(),
                snippet: "# Tracing ## Unified insight into the application.".into(),
            }]
        );
        let hop = &server.hops()[0];
        assert!(
            hop.headers
                .contains(&("x-tavily-access-mode".into(), "keyless".into()))
        );
        assert!(hop.headers.iter().all(|(name, _)| name != "authorization"));
        let body: Value = serde_json::from_slice(&hop.body).unwrap();
        assert_eq!(
            body,
            json!({ "query": "tokio", "search_depth": "basic", "max_results": 2 })
        );
    }

    #[tokio::test]
    async fn a_service_with_a_key_sends_it_in_place_of_the_keyless_header() {
        let server = FakeServer::new(vec![(TAVILY, tavily_answer())]);

        KeylessService::Tavily
            .search(
                server.clone(),
                WebAccessLimits::default(),
                &request("tokio", 2),
                Some("tvly-key"),
            )
            .await
            .unwrap();

        let hop = &server.hops()[0];
        assert!(
            hop.headers
                .contains(&("authorization".into(), "Bearer tvly-key".into()))
        );
        assert!(
            hop.headers
                .iter()
                .all(|(name, _)| name != "x-tavily-access-mode")
        );
    }

    #[tokio::test]
    async fn refusals_set_how_long_a_service_rests() {
        for (answer, code, rest) in [
            (
                status(429, &[("retry-after", "45")]),
                "web_search_rate_limited",
                Some(Duration::from_secs(45)),
            ),
            (
                status(429, &[("retry-after", "120")]),
                "web_search_rate_limited",
                Some(Duration::from_secs(60)),
            ),
            (
                status(429, &[]),
                "web_search_rate_limited",
                Some(Duration::from_secs(60)),
            ),
            (
                status(402, &[]),
                "web_search_rate_limited",
                Some(Duration::from_secs(900)),
            ),
            (
                status(432, &[]),
                "web_search_rate_limited",
                Some(Duration::from_secs(900)),
            ),
            (
                events(&json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "result": {
                        "isError": true,
                        "content": [{ "type": "text", "text": "free quota exhausted" }]
                    }
                })),
                "web_search_rate_limited",
                Some(Duration::from_secs(900)),
            ),
            (status(403, &[]), "web_search_failed", None),
            (status(503, &[]), "web_search_failed", None),
            (
                json_answer(200, &json!({ "unexpected": true })),
                "web_search_response_invalid",
                None,
            ),
        ] {
            let server = FakeServer::new(vec![(EXA, answer)]);

            let failure = search_with(KeylessService::Exa, &server, "tokio")
                .await
                .unwrap_err();

            assert_eq!(failure.error.code, code);
            assert_eq!(failure.rest, rest, "{code}");
            assert!(
                !serde_json::to_string(&failure.error)
                    .unwrap()
                    .contains("raw detail")
            );
        }
    }

    #[test]
    fn a_retry_after_date_waits_until_then() {
        let later = jiff::Timestamp::now() + jiff::SignedDuration::from_secs(300);
        let header = jiff::fmt::rfc2822::DateTimePrinter::new()
            .timestamp_to_rfc9110_string(&later)
            .unwrap();
        assert_eq!(retry_after(&header), Some(LONGEST_RETRY_AFTER));
        let soon = jiff::Timestamp::now() + jiff::SignedDuration::from_secs(40);
        let header = jiff::fmt::rfc2822::DateTimePrinter::new()
            .timestamp_to_rfc9110_string(&soon)
            .unwrap();
        let wait = retry_after(&header).unwrap();
        assert!(wait > Duration::from_secs(30) && wait <= Duration::from_secs(40));
        assert_eq!(retry_after("soon"), None);
    }

    /// The last instant an HTTP date can name, as a `retry-after` header.
    fn far_future() -> String {
        jiff::fmt::rfc2822::DateTimePrinter::new()
            .timestamp_to_rfc9110_string(&jiff::Timestamp::MAX)
            .unwrap()
    }

    #[test]
    fn no_retry_after_waits_past_a_minute_or_overflows_the_clock() {
        assert_eq!(
            retry_after("18446744073709551615"),
            Some(LONGEST_RETRY_AFTER)
        );
        assert_eq!(retry_after(&far_future()), Some(LONGEST_RETRY_AFTER));
        assert_eq!(
            retry_after("Mon, 01 Jan 2001 00:00:00 GMT"),
            Some(Duration::ZERO)
        );
        assert_eq!(retry_after("99999999999999999999999"), None);
        assert_eq!(retry_after("whenever you like"), None);
        let now = Instant::now();
        assert_eq!(rested_until(now, Duration::MAX), now + LONGEST_RETRY_AFTER);
    }

    /// Whatever a `retry-after` says, a huge number, a far date, a past
    /// date or nothing Noura can read, the search goes on with another
    /// service, and the one that asked rests a minute at most.
    #[tokio::test]
    async fn a_service_rests_a_minute_at_most_for_its_retry_after() {
        let far = far_future();
        for (value, rests) in [
            ("18446744073709551615", true),
            ("99999999999999999999999", true),
            (far.as_str(), true),
            ("Mon, 01 Jan 2001 00:00:00 GMT", false),
            ("whenever you like", true),
        ] {
            let (clock, seconds) = clock();
            let services = vec![KeylessService::Exa, KeylessService::Parallel];
            let pool = KeylessPool::new(services, clock, false);
            let busy = FakeServer::new(vec![
                (EXA, status(429, &[("retry-after", value)])),
                (PARALLEL, parallel_answer()),
            ]);
            let (_, service) = pool
                .search(busy, &request("tokio", 2), deadline())
                .await
                .unwrap();
            assert_eq!(service, KeylessService::Parallel, "{value}");
            let others = HashSet::from([KeylessService::Parallel]);
            seconds.store(59, Ordering::SeqCst);
            assert_eq!(
                pool.next(&others),
                (!rests).then_some(KeylessService::Exa),
                "{value}"
            );
            seconds.store(61, Ordering::SeqCst);
            assert_eq!(pool.next(&others), Some(KeylessService::Exa), "{value}");
        }
    }

    /// A clock tests move by hand.
    fn clock() -> (Clock, Arc<AtomicU64>) {
        let start = Instant::now();
        let seconds = Arc::new(AtomicU64::new(0));
        let read = seconds.clone();
        let clock: Clock =
            Arc::new(move || start + Duration::from_secs(read.load(Ordering::SeqCst)));
        (clock, seconds)
    }

    fn deadline() -> Instant {
        Instant::now() + Duration::from_secs(25)
    }

    #[tokio::test]
    async fn the_pool_keeps_the_service_that_answers_and_moves_on_when_it_is_limited() {
        let (clock, seconds) = clock();
        let pool = KeylessPool::new(KeylessService::ALL.to_vec(), clock, false);
        let busy = FakeServer::new(vec![
            (EXA, status(429, &[("retry-after", "30")])),
            (PARALLEL, parallel_answer()),
            (TAVILY, tavily_answer()),
        ]);

        let (_, service) = pool
            .search(busy.clone(), &request("tokio", 2), deadline())
            .await
            .unwrap();
        assert_eq!(service, KeylessService::Parallel);
        let hosts: Vec<String> = busy
            .hops()
            .iter()
            .map(|hop| hop.url.host_str().unwrap().to_owned())
            .collect();
        assert_eq!(hosts, ["mcp.exa.ai", "mcp.parallel.ai"]);

        // Parallel stays in use while it answers.
        let (_, service) = pool
            .search(busy.clone(), &request("tokio", 2), deadline())
            .await
            .unwrap();
        assert_eq!(service, KeylessService::Parallel);
        assert_eq!(busy.hops().len(), 3);

        // Parallel's quota runs out: Exa still rests, so Tavily answers,
        // and Parallel rests for 15 minutes.
        let spent = FakeServer::new(vec![
            (EXA, exa_answer()),
            (PARALLEL, status(402, &[])),
            (TAVILY, tavily_answer()),
        ]);
        let (_, service) = pool
            .search(spent.clone(), &request("tokio", 2), deadline())
            .await
            .unwrap();
        assert_eq!(service, KeylessService::Tavily);
        assert_eq!(pool.current(), Some(KeylessService::Tavily));

        // Once Exa's 30 seconds pass, it is free again but Tavily stays in
        // use; once Tavily fails, Exa answers and Parallel still rests.
        seconds.store(31, Ordering::SeqCst);
        let failing = FakeServer::new(vec![
            (EXA, exa_answer()),
            (PARALLEL, parallel_answer()),
            (TAVILY, status(500, &[])),
        ]);
        let (_, service) = pool
            .search(failing.clone(), &request("tokio", 2), deadline())
            .await
            .unwrap();
        assert_eq!(service, KeylessService::Exa);
        let hosts: Vec<String> = failing
            .hops()
            .iter()
            .map(|hop| hop.url.host_str().unwrap().to_owned())
            .collect();
        assert_eq!(hosts, ["api.tavily.com", "mcp.exa.ai"]);

        // Fifteen minutes on, Parallel is free again.
        seconds.store(31 + 15 * 60, Ordering::SeqCst);
        let all_limited = FakeServer::new(vec![
            (EXA, status(429, &[])),
            (PARALLEL, parallel_answer()),
            (TAVILY, status(429, &[])),
        ]);
        let (_, service) = pool
            .search(all_limited, &request("tokio", 2), deadline())
            .await
            .unwrap();
        assert_eq!(service, KeylessService::Parallel);
    }

    #[tokio::test]
    async fn when_every_service_rests_a_search_fails_without_a_request() {
        let (clock, _) = clock();
        let pool = KeylessPool::new(KeylessService::ALL.to_vec(), clock, true);
        let limited = FakeServer::new(vec![
            (EXA, status(429, &[])),
            (PARALLEL, status(402, &[])),
            (TAVILY, status(432, &[])),
        ]);

        let error = pool
            .search(limited.clone(), &request("tokio", 2), deadline())
            .await
            .unwrap_err();
        assert_eq!(error.code, "web_search_rate_limited");
        assert_eq!(limited.hops().len(), 3);

        let error = pool
            .search(limited.clone(), &request("tokio", 2), deadline())
            .await
            .unwrap_err();
        assert_eq!(error.code, "web_search_rate_limited");
        assert_eq!(limited.hops().len(), 3, "no service was asked again");
        assert_eq!(pool.current(), None);
    }

    /// Each keyless service answers a real search over this computer's
    /// network, Exa over IPv4. Run it by hand with `--ignored`: it reaches
    /// the live services and spends some of this address's free searches.
    #[tokio::test]
    #[ignore = "reaches the live keyless search services"]
    async fn each_keyless_service_answers_a_live_search() {
        let transport = crate::web_access::host_requests::https_transport();
        for service in KeylessService::ALL {
            let started = Instant::now();
            let found = service
                .search(
                    transport.clone(),
                    WebAccessLimits::default(),
                    &request("rust tokio runtime", 5),
                    None,
                )
                .await
                .unwrap_or_else(|failure| {
                    panic!("{} failed: {}", service.name(), failure.error.code)
                });
            println!(
                "{}: {} results in {:?}, first {:?}",
                service.name(),
                found.len(),
                started.elapsed(),
                found.first().map(|result| &result.url)
            );
            assert!(!found.is_empty(), "{} found nothing", service.name());
            assert!(
                found
                    .iter()
                    .all(|result| result.url.starts_with("https://"))
            );
        }
    }

    #[test]
    fn results_are_checked_cleaned_and_counted() {
        let found = vec![
            WebSearchResult {
                title: "  Tokio\n runtime ".into(),
                url: "https://tokio.rs/?utm_source=openai".into(),
                snippet: "a".repeat(MAX_SNIPPET_BYTES + 10),
            },
            WebSearchResult {
                title: "Again".into(),
                url: "https://tokio.rs/".into(),
                snippet: String::new(),
            },
            WebSearchResult {
                title: "Local".into(),
                url: format!("https://{PUBLIC}.nip.invalid/"),
                snippet: String::new(),
            },
            WebSearchResult {
                title: "Private".into(),
                url: "https://10.0.0.1/".into(),
                snippet: String::new(),
            },
            WebSearchResult {
                title: "Kept".into(),
                url: "https://docs.rs/tokio?page=2&utm_medium=x".into(),
                snippet: "ok".into(),
            },
        ];

        let cleaned = clean_results(found, 3);

        assert_eq!(cleaned.len(), 3);
        assert_eq!(cleaned[0].title, "Tokio runtime");
        assert_eq!(cleaned[0].url, "https://tokio.rs/");
        assert!(cleaned[0].snippet.len() <= MAX_SNIPPET_BYTES + '…'.len_utf8());
        assert_eq!(cleaned[2].url, "https://docs.rs/tokio?page=2");
    }
}
