//! A fake web provider for the AI's web search: it records every search
//! and page read it gets, and the provider search each call was made
//! with, and answers from a script. Nothing leaves the computer.

use std::sync::{Arc, Mutex};

use app_core::web_client::{
    NativeSearch, NativeSearchApi, WebAccessFuture, WebAccessProvider, WebClient, WebFetchRequest,
    WebFetchResponse, WebSearchRequest, WebSearchResponse, WebSearchResult,
};
use local_core::{CoreError, ErrorCategory};

/// What a failing search's error carries: what a search service answered
/// and a key, neither of which may reach a plugin, a chat file or the log.
pub const RAW_WEB_FAILURE: &str =
    "HTTP 429 {\"error\":\"free quota exhausted\"} authorization: Bearer sk-raw-search-key";

/// What the fake web provider got, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebCall {
    Search(String),
    Fetch(String),
}

#[derive(Default)]
pub struct FakeWeb {
    /// The provider search each call was made with: its API, model and
    /// credential.
    natives: Mutex<Vec<Option<(NativeSearchApi, String, String)>>>,
    calls: Mutex<Vec<WebCall>>,
}

impl FakeWeb {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The provider search each call was made with, as its API, model and
    /// credential, or `None` for the keyless services.
    pub fn natives(&self) -> Vec<Option<(NativeSearchApi, String, String)>> {
        self.natives.lock().unwrap().clone()
    }

    /// Every search and page read so far.
    pub fn calls(&self) -> Vec<WebCall> {
        self.calls.lock().unwrap().clone()
    }
}

/// A client that makes `web`'s provider.
pub struct FakeWebClient(pub Arc<FakeWeb>);

impl WebClient for FakeWebClient {
    fn provider(&self, native: Option<NativeSearch>) -> Arc<dyn WebAccessProvider> {
        self.0.natives.lock().unwrap().push(native.map(|native| {
            (
                native.api,
                native.model.clone(),
                native.credential.to_string(),
            )
        }));
        Arc::new(Provider(self.0.clone()))
    }
}

struct Provider(Arc<FakeWeb>);

/// A provider's failure with `code`, carrying the raw answer a careless
/// adapter might pass along.
fn raw_failure(code: &str, category: ErrorCategory) -> CoreError {
    let mut error = CoreError::new(code, category, RAW_WEB_FAILURE, "web_search");
    error.details = Some(serde_json::json!({ "body": RAW_WEB_FAILURE }));
    error
}

impl WebAccessProvider for Provider {
    /// Finds two results for any query, and fails for the queries
    /// `rate limited` and `broken` as the search services do.
    fn search(&self, request: WebSearchRequest) -> WebAccessFuture<'_, WebSearchResponse> {
        self.0
            .calls
            .lock()
            .unwrap()
            .push(WebCall::Search(request.query.clone()));
        Box::pin(async move {
            match request.query.as_str() {
                "rate limited" => Err(raw_failure(
                    "web_search_rate_limited",
                    ErrorCategory::Transient,
                )),
                "broken" => Err(raw_failure("web_search_failed", ErrorCategory::Provider)),
                query => Ok(WebSearchResponse {
                    results: vec![
                        WebSearchResult {
                            title: format!("{query} guide"),
                            url: "https://garden.example.com/tomatoes".into(),
                            snippet: "Water and feed tomatoes weekly.".into(),
                        },
                        WebSearchResult {
                            title: "Pruning".into(),
                            url: "https://www.notes.example.com/prune".into(),
                            snippet: "Pinch the suckers.".into(),
                        },
                    ],
                    response_bytes: 512,
                }),
            }
        })
    }

    fn fetch(&self, request: WebFetchRequest) -> WebAccessFuture<'_, WebFetchResponse> {
        let url = request.url.to_string();
        self.0
            .calls
            .lock()
            .unwrap()
            .push(WebCall::Fetch(url.clone()));
        Box::pin(async move {
            Ok(WebFetchResponse {
                url,
                status: 200,
                content_type: Some("text/html".into()),
                content: "Growing tomatoes\n\nPlant them in full sun.".into(),
                response_bytes: 2048,
                truncated: false,
            })
        })
    }
}
