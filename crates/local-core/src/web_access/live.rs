//! The web as the AI reaches it: a search goes to the provider you chat
//! with when it searches itself, and to the keyless search services when
//! it doesn't or when its search fails, unless it's the only one that may
//! search; a page read goes to the page's own host.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use super::{
    NativeSearch, SEARCH_TIMEOUT, WebAccessFuture, WebAccessLimits, WebAccessProvider,
    WebFetchRequest, WebFetchResponse, WebSearchRequest, WebSearchResponse, WebSearchResult,
    WebTransport, host_requests::https_transport, native_search, pages,
    search_services::KeylessPool,
};
use crate::{CoreError, ErrorCategory, Result};

/// The longest the provider you chat with may take to search before the
/// keyless services search instead.
const NATIVE_TIMEOUT: Duration = Duration::from_secs(16);

/// Searches and page reads for one call.
pub struct LiveWeb {
    transport: Arc<dyn WebTransport>,
    pool: Arc<KeylessPool>,
    native: Option<NativeSearch>,
}

impl LiveWeb {
    /// The web over `transport`, searching with `native` first when there
    /// is one and with `pool` otherwise.
    pub fn new(
        transport: Arc<dyn WebTransport>,
        pool: Arc<KeylessPool>,
        native: Option<NativeSearch>,
    ) -> Self {
        Self {
            transport,
            pool,
            native,
        }
    }

    /// The web over HTTPS on this device's network.
    pub fn https(pool: Arc<KeylessPool>, native: Option<NativeSearch>) -> Self {
        Self::new(https_transport(), pool, native)
    }

    async fn run_search(&self, request: WebSearchRequest) -> Result<WebSearchResponse> {
        // The pool's search ends just before the boundary's timeout would.
        let deadline = Instant::now() + SEARCH_TIMEOUT.saturating_sub(Duration::from_millis(500));
        if let Some(native) = &self.native {
            let limits = WebAccessLimits {
                request_timeout: NATIVE_TIMEOUT,
                ..request.limits
            };
            let found = tokio::time::timeout(
                NATIVE_TIMEOUT,
                native_search::search(self.transport.clone(), limits, native, &request),
            )
            .await;
            match found {
                Ok(Ok(results)) => return Ok(response(results)),
                Ok(Err(error)) if native.only => return Err(error),
                Err(_) if native.only => return Err(timed_out()),
                Ok(Err(error)) => tracing::warn!(
                    provider = native.api.name(),
                    code = %error.code,
                    "a provider's own web search failed, so the keyless services search"
                ),
                Err(_) => tracing::warn!(
                    provider = native.api.name(),
                    "a provider's own web search took too long, so the keyless services search"
                ),
            }
        }
        let (results, service) = self
            .pool
            .search(self.transport.clone(), &request, deadline)
            .await?;
        tracing::debug!(service = service.name(), "a keyless web search answered");
        Ok(response(results))
    }
}

fn timed_out() -> CoreError {
    CoreError::new(
        "web_request_timeout",
        ErrorCategory::Transient,
        "The provider's web search took too long",
        "web_search",
    )
}

fn response(results: Vec<WebSearchResult>) -> WebSearchResponse {
    let response_bytes = results
        .iter()
        .map(|result| result.title.len() + result.url.len() + result.snippet.len())
        .sum();
    WebSearchResponse {
        results,
        response_bytes,
    }
}

impl WebAccessProvider for LiveWeb {
    fn search(&self, request: WebSearchRequest) -> WebAccessFuture<'_, WebSearchResponse> {
        Box::pin(self.run_search(request))
    }

    fn fetch(&self, request: WebFetchRequest) -> WebAccessFuture<'_, WebFetchResponse> {
        Box::pin(pages::fetch(self.transport.clone(), request))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use zeroize::Zeroizing;

    use super::*;
    use crate::web_access::{
        KeylessService, NativeSearchApi, TransportResponse, WebAccessProviderConfig,
        WebAccessService, WebSearchInput, test_server::FakeServer,
    };

    fn service(server: &Arc<FakeServer>, native: Option<NativeSearch>) -> WebAccessService {
        let pool = Arc::new(KeylessPool::new(
            KeylessService::ALL.to_vec(),
            Arc::new(Instant::now),
            false,
        ));
        let mut service = WebAccessService::new(WebAccessLimits::default()).unwrap();
        service
            .configure(
                WebAccessProviderConfig {
                    id: "web".into(),
                    user_consent_granted: true,
                },
                Arc::new(LiveWeb::new(server.clone(), pool, native)),
            )
            .unwrap();
        service
    }

    fn input() -> WebSearchInput {
        WebSearchInput {
            query: "tokio".into(),
            max_results: Some(3),
        }
    }

    fn json_answer(status: u16, body: &Value) -> TransportResponse {
        TransportResponse {
            status,
            headers: vec![("content-type".into(), "application/json".into())],
            body: body.to_string().into_bytes(),
        }
    }

    fn tavily() -> (&'static str, TransportResponse) {
        (
            "https://api.tavily.com/search",
            json_answer(
                200,
                &json!({ "results": [
                    { "title": "Tokio", "url": "https://tokio.rs/", "content": "Async Rust." }
                ]}),
            ),
        )
    }

    fn anthropic() -> NativeSearch {
        NativeSearch {
            api: NativeSearchApi::Anthropic,
            model: "claude-sonnet-5-5".into(),
            credential: Zeroizing::new("sk-ant-secret".into()),
            base: None,
            only: false,
        }
    }

    #[tokio::test]
    async fn the_providers_own_search_answers_when_it_finds_sources() {
        let server = FakeServer::new(vec![
            (
                "https://api.anthropic.com/v1/messages",
                json_answer(
                    200,
                    &json!({ "content": [{
                        "type": "web_search_tool_result",
                        "content": [{ "type": "web_search_result", "url": "https://docs.rs/tokio/", "title": "tokio" }]
                    }]}),
                ),
            ),
            tavily(),
        ]);

        let found = service(&server, Some(anthropic()))
            .search(input())
            .await
            .unwrap();

        assert_eq!(found.results[0].url, "https://docs.rs/tokio/");
        assert_eq!(server.hops().len(), 1);
    }

    #[tokio::test]
    async fn the_keyless_services_search_when_the_providers_search_fails_or_there_is_none() {
        for native in [Some(anthropic()), None] {
            let server = FakeServer::new(vec![
                (
                    "https://api.anthropic.com/v1/messages",
                    json_answer(
                        400,
                        &json!({ "error": { "message": "web search is not enabled" } }),
                    ),
                ),
                ("https://mcp.exa.ai/mcp", json_answer(429, &json!({}))),
                ("https://mcp.parallel.ai/mcp", json_answer(503, &json!({}))),
                tavily(),
            ]);
            let asked_provider = native.is_some();

            let found = service(&server, native).search(input()).await.unwrap();

            assert_eq!(found.results[0].url, "https://tokio.rs/");
            let hosts: Vec<String> = server
                .hops()
                .iter()
                .map(|hop| hop.url.host_str().unwrap().to_owned())
                .collect();
            let mut expected = vec!["mcp.exa.ai", "mcp.parallel.ai", "api.tavily.com"];
            if asked_provider {
                expected.insert(0, "api.anthropic.com");
            }
            assert_eq!(hosts, expected);
        }
    }

    #[tokio::test]
    async fn no_other_service_gets_the_query_when_only_the_provider_may_search() {
        let server = FakeServer::new(vec![
            (
                "https://api.anthropic.com/v1/messages",
                json_answer(
                    400,
                    &json!({ "error": { "message": "web search is not enabled" } }),
                ),
            ),
            tavily(),
        ]);
        let only = NativeSearch {
            only: true,
            ..anthropic()
        };

        let error = service(&server, Some(only))
            .search(input())
            .await
            .unwrap_err();

        assert_eq!(error.code, "web_search_failed");
        let hosts: Vec<String> = server
            .hops()
            .iter()
            .map(|hop| hop.url.host_str().unwrap().to_owned())
            .collect();
        assert_eq!(hosts, ["api.anthropic.com"]);
    }

    #[tokio::test]
    async fn a_page_read_goes_to_the_pages_host_with_no_key() {
        let server = FakeServer::new(vec![(
            "https://garden.example.com/",
            crate::web_access::test_server::page("text/plain", "Stake them early."),
        )]);

        let page = service(&server, Some(anthropic()))
            .fetch(crate::web_access::WebFetchInput {
                url: "https://garden.example.com/".into(),
            })
            .await
            .unwrap();

        assert_eq!(page.content, "Stake them early.");
        let hops = server.hops();
        assert_eq!(hops.len(), 1);
        assert!(
            hops[0]
                .headers
                .iter()
                .all(|(_, value)| !value.contains("sk-ant-secret"))
        );
    }
}
