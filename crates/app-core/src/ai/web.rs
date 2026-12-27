//! Web search for the AI: the switch that turns it on or off on this
//! device, and the [`WebBackend`] a run's `noura__web_search` and
//! `noura__web_fetch` calls go through.
//!
//! Web search is on until you turn it off and needs no key. A search goes
//! to the provider the chat uses when that provider searches itself, with
//! the chat's key or plan, and to the keyless search services otherwise or
//! when the provider's search fails. A phone names who gets your searches
//! before you connect a provider, so there a provider that searches itself
//! is the only one that does, for as long as it's connected. While web search is off, a search or
//! a page read fails with nothing sent. The requests go out from here
//! through `local-core`'s web access boundary, and nothing a run or a
//! plugin gets back holds a key or what a service or a site answered.
//!
//! Every run calls the web tools in the kernel's loop (ADR 0010), so a
//! plugin's own web search or page read answers no call of its model's
//! and fails with `web_call_not_requested`, with nothing sent.

use std::{
    future::Future,
    path::Path,
    sync::{Arc, Mutex},
};

use local_core::{
    AiProviderConfig, CoreError, CredentialStore, ErrorCategory, LiveWebClient, NativeSearch,
    NativeSearchApi, WebClient, WebFetchInput, WebFoundation, WebSearchInput,
};
use plugin_host::{AiFailure, AiWebPage, AiWebResult};
use tokio::sync::watch;

use super::{Ai, ExecutorRole, lock};
use crate::AppError;

/// Where a run's web searches and page reads go. Today's backend is the
/// live web: the search of the run's provider when it searches itself,
/// then the keyless search services.
pub(crate) trait WebBackend {
    /// Search the web for `query`, for at most `count` results.
    fn search(&self, query: &str, count: Option<u32>) -> Result<Vec<AiWebResult>, AiFailure>;

    /// Read the page at `url` as text.
    fn fetch(&self, url: &str) -> Result<AiWebPage, AiFailure>;
}

/// The live web, for the run `run`.
pub(super) struct LiveWeb<'a> {
    ai: &'a Ai,
    run: &'a str,
}

impl WebBackend for LiveWeb<'_> {
    fn search(&self, query: &str, count: Option<u32>) -> Result<Vec<AiWebResult>, AiFailure> {
        self.ai.kernel_web_search(self.run, query, count)
    }

    fn fetch(&self, url: &str) -> Result<AiWebPage, AiFailure> {
        self.ai.kernel_web_fetch(url)
    }
}

/// Where the web search settings live, under the app data folder.
const SETTINGS_FILE: &str = "ai/web.json";

/// Web search as Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSearchRow {
    /// Whether web search is on.
    pub enabled: bool,
}

pub(super) struct Web {
    /// The switch, or why it can't be read.
    store: Result<WebFoundation, AppError>,
    /// Makes the provider: the live web, or a fake in tests.
    client: Mutex<Arc<dyn WebClient>>,
    /// Moves each time a provider goes, so its searches stop.
    removed: watch::Sender<()>,
}

impl Web {
    pub(super) fn new(app_data: &Path, credentials: Arc<dyn CredentialStore>) -> Self {
        let store =
            WebFoundation::open_with(app_data.join(SETTINGS_FILE), credentials).map_err(|error| {
                tracing::warn!(code = %error.code, "the web search settings can't be read");
                AppError::new(
                    "web_settings_unreadable",
                    "Noura can't read its web search settings on this computer, so it left them as \
                 they were.",
                )
            });
        Self {
            store,
            client: Mutex::new(Arc::new(LiveWebClient::new())),
            removed: watch::Sender::new(()),
        }
    }

    fn store(&self) -> Result<&WebFoundation, AppError> {
        self.store.as_ref().map_err(Clone::clone)
    }
}

impl Ai {
    /// Why Noura can't read its web search settings, if it can't.
    pub(crate) fn web_problem(&self) -> Option<String> {
        self.web
            .store
            .as_ref()
            .err()
            .map(|error| error.message.clone())
    }

    /// Web search as Settings shows it.
    pub(crate) fn web_row(&self) -> WebSearchRow {
        WebSearchRow {
            enabled: self.web_ready(),
        }
    }

    /// Turn web search on or off.
    pub(crate) fn set_web_search(&self, enabled: bool) -> Result<(), AppError> {
        self.web
            .store()?
            .set_enabled(enabled)
            .map_err(web_settings_error)?;
        self.changed();
        Ok(())
    }

    /// Search the web and read pages through `client` from the next call
    /// on.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_web_client(&self, client: Arc<dyn WebClient>) {
        *lock(&self.web.client) = client;
    }

    // What plugins reach.

    /// Where the run `run`'s web searches and page reads go.
    pub(super) fn web_backend<'a>(&'a self, run: &'a str) -> LiveWeb<'a> {
        LiveWeb { ai: self, run }
    }

    /// Whether the model may search the web and read pages.
    pub(super) fn web_ready(&self) -> bool {
        self.web.store().is_ok_and(WebFoundation::enabled)
    }

    /// A plugin's own web search: it answers no call of its model's, since
    /// Noura runs every run's web calls, so it fails with nothing sent.
    pub(super) fn web_search(
        &self,
        plugin: &str,
        _query: &str,
        _max_results: Option<u32>,
    ) -> Result<Vec<AiWebResult>, AiFailure> {
        Err(self.web_call(plugin))
    }

    /// A plugin's own page read, which fails as [`Self::web_search`] does.
    pub(super) fn web_fetch(&self, plugin: &str, _url: &str) -> Result<AiWebPage, AiFailure> {
        Err(self.web_call(plugin))
    }

    /// Search the web for `query` for the run `run`, whose model asked for
    /// it, with the search of the run's provider first.
    fn kernel_web_search(
        &self,
        run: &str,
        query: &str,
        max_results: Option<u32>,
    ) -> Result<Vec<AiWebResult>, AiFailure> {
        let store = self.kernel_web_call()?;
        let provider = lock(&self.state)
            .runs
            .get(run)
            .map(|run| run.provider.clone());
        self.search_with(store, provider.as_deref(), query, max_results)
    }

    /// Read the page at `url` for a run whose model asked to read it.
    fn kernel_web_fetch(&self, url: &str) -> Result<AiWebPage, AiFailure> {
        let store = self.kernel_web_call()?;
        self.fetch_with(store, url)
    }

    fn kernel_web_call(&self) -> Result<&WebFoundation, AiFailure> {
        self.workspace().ok_or_else(no_workspace)?;
        let store = self
            .web
            .store()
            .map_err(|_| web_failure_code("web_settings_invalid"))?;
        store.check_ready().map_err(|error| web_failure(&error))?;
        Ok(store)
    }

    /// Search for `query` through `store`, with the search of the provider
    /// `provider` first when it searches itself.
    fn search_with(
        &self,
        store: &WebFoundation,
        provider: Option<&str>,
        query: &str,
        max_results: Option<u32>,
    ) -> Result<Vec<AiWebResult>, AiFailure> {
        let client = lock(&self.web.client).clone();
        let input = WebSearchInput {
            query: query.to_owned(),
            max_results: max_results.map(|count| usize::try_from(count).unwrap_or(usize::MAX)),
        };
        let phone = self.executor_role() == ExecutorRole::ClientOnly;
        let found = self
            .block_on(async {
                let mut removed = self.web.removed.subscribe();
                let native = match provider {
                    Some(provider) => self.native_search(provider).await,
                    None => None,
                };
                if !phone {
                    return store.search(client.as_ref(), native, input).await;
                }
                let provider = provider.ok_or_else(no_search)?;
                if native.is_none() && !self.searches_elsewhere(provider) {
                    return Err(no_search());
                }
                let native = native.map(|native| NativeSearch {
                    only: true,
                    ..native
                });
                let gone = async {
                    while removed.changed().await.is_ok() && self.connected(provider).is_some() {}
                };
                tokio::select! {
                    found = store.search(client.as_ref(), native, input) => found,
                    () = gone => Err(no_search()),
                }
            })
            .map_err(|error| web_failure(&error))?;
        Ok(found
            .results
            .into_iter()
            .map(|result| AiWebResult {
                title: result.title,
                url: result.url,
                snippet: result.snippet,
            })
            .collect())
    }

    fn fetch_with(&self, store: &WebFoundation, url: &str) -> Result<AiWebPage, AiFailure> {
        let client = lock(&self.web.client).clone();
        let input = WebFetchInput {
            url: url.to_owned(),
        };
        let page = self
            .block_on(store.fetch(client.as_ref(), input))
            .map_err(|error| web_failure(&error))?;
        Ok(AiWebPage {
            url: page.url,
            content_type: page.content_type.unwrap_or_default(),
            text: page.content,
            truncated: page.truncated,
        })
    }

    /// The service a web search of the run `run` goes to, as its display
    /// name and host, for the Rule of Two's sheet and Always.
    pub(crate) fn web_search_destination(&self, run: &str) -> Option<(String, String)> {
        let provider = lock(&self.state)
            .runs
            .get(run)
            .map(|run| run.provider.clone())?;
        let native = self.block_on(self.native_search(&provider));
        let client = lock(&self.web.client).clone();
        Some(client.search_destination(native))
    }

    /// The search the provider `provider` answers itself, if it does.
    async fn native_search(&self, provider: &str) -> Option<NativeSearch> {
        self.store
            .as_ref()
            .ok()?
            .native_search(provider, None)
            .await
    }

    /// Whether the provider `provider` is connected and leaves its chats'
    /// searches to the keyless services.
    fn searches_elsewhere(&self, provider: &str) -> bool {
        self.connected(provider).is_some_and(|provider| {
            NativeSearchApi::for_provider(&provider.kind, provider.endpoint.as_deref()).is_none()
        })
    }

    fn connected(&self, provider: &str) -> Option<AiProviderConfig> {
        let providers = self.store.as_ref().ok()?.list_providers().ok()?;
        providers.into_iter().find(|row| row.id == provider)
    }

    /// Stop the searches a phone's runs make with a provider that's gone.
    pub(super) fn provider_removed(&self) {
        self.web.removed.send_replace(());
    }

    /// Why the web call the plugin `plugin` made fails: no workspace,
    /// web search off, or no call of its model's to answer.
    fn web_call(&self, plugin: &str) -> AiFailure {
        if let Err(failure) = self.kernel_web_call() {
            return failure;
        }
        tracing::warn!(%plugin, "a plugin's web call answered no call of its model's");
        web_failure_code("web_call_not_requested")
    }

    /// Run `future` on the service's runtime and wait for it, from a
    /// thread of its own when the caller is inside a runtime already.
    pub(super) fn block_on<F>(&self, future: F) -> F::Output
    where
        F: Future + Send,
        F::Output: Send,
    {
        if tokio::runtime::Handle::try_current().is_ok() {
            std::thread::scope(|scope| {
                scope
                    .spawn(|| self.runtime.block_on(future))
                    .join()
                    .expect("a web call's thread finishes")
            })
        } else {
            self.runtime.block_on(future)
        }
    }
}

/// Why a phone's search goes nowhere: the provider it would go to is gone,
/// or its key can't be read.
fn no_search() -> CoreError {
    CoreError::new(
        "web_search_failed",
        ErrorCategory::Provider,
        "The chat's provider can't search",
        "web_search",
    )
}

fn no_workspace() -> AiFailure {
    web_failure_code("workspace_not_open")
}

fn web_failure_code(code: &str) -> AiFailure {
    AiFailure {
        code: code.to_owned(),
        message: web_message(code, None).to_owned(),
    }
}

/// A web failure as a plugin and the chat see it: a code and Noura's own
/// words, never a key or what a service or a site answered.
fn web_failure(error: &CoreError) -> AiFailure {
    tracing::warn!(code = %error.code, operation = %error.operation, "a web call failed");
    AiFailure {
        code: super::error_code(error),
        message: web_message(&error.code, Some(error)).to_owned(),
    }
}

/// The code of a web call made while web search is off.
pub(super) const WEB_SEARCH_OFF: &str = "web_search_off";

pub(super) fn web_message<'a>(code: &str, error: Option<&'a CoreError>) -> &'a str {
    match code {
        "workspace_not_open" => "Open a workspace first.",
        WEB_SEARCH_OFF => "Web search is off. Turn it on in Settings > Plugins.",
        "web_call_not_requested" => {
            "Noura searches the web or reads a page only when the model asks for that query or \
             address."
        }
        "web_search_rate_limited" => "The search services are busy. Try again in a few minutes.",
        "web_search_query_empty" => "The search needs a query.",
        "web_search_query_too_large" => "The search query is too long.",
        "web_search_result_limit_invalid" => "Ask for 1 to 10 results.",
        "web_url_not_https" => "Noura reads only pages with an HTTPS address.",
        "web_url_invalid" => "The address isn't a full HTTPS address.",
        "web_url_unsafe_host" => "Noura doesn't read pages on this computer or a private network.",
        "web_redirect_limit_exceeded" | "web_redirect_invalid" => {
            "The page sent Noura to too many other addresses."
        }
        "web_content_type_unsupported" => "Noura reads only HTML and plain-text pages.",
        "web_response_limit_exceeded" => "The page is larger than Noura reads.",
        "web_page_unavailable" | "web_page_unreadable" => match error {
            // Noura's own words, which hold at most the site's status.
            Some(error) => error.message.as_str(),
            None => "Noura couldn't read the page.",
        },
        "web_request_timeout" if error.is_some_and(|error| error.operation == "web_search") => {
            "The search took too long. Try again."
        }
        "web_request_timeout" => "The site took too long to answer. Try again.",
        "web_host_unresolved" => "Noura couldn't find the site.",
        "web_request_failed" => "Noura couldn't reach the site.",
        "web_settings_invalid" | "web_settings_error" => {
            "Noura can't read its web search settings on this computer."
        }
        "web_search_failed" | "web_search_response_invalid" | "web_host_not_allowed" => {
            "The search didn't work. Try again."
        }
        _ => "Noura couldn't search the web.",
    }
}

fn web_settings_error(error: CoreError) -> AppError {
    tracing::warn!(code = %error.code, "a web search setting wasn't saved");
    AppError::new(
        &error.code,
        "Noura couldn't save the web search setting on this computer.",
    )
}
