//! Web search for the AI: the switch that turns it on or off on this
//! device, and the web searches and page reads that plugins holding `ai`
//! and Orbs ask for.
//!
//! Web search is on until you turn it off and needs no key. A search goes
//! to the provider the chat uses when that provider searches itself, with
//! the chat's key or plan, and to the keyless search services otherwise or
//! when the provider's search fails. While web search is off, a search or
//! a page read fails with nothing sent. Even while it is on, a plugin's
//! search or page read goes out only to answer a call its model made: a
//! run the plugin sent completed asking for `web_search` with that query,
//! or `web_fetch` with that address. The requests go out from here
//! through `local-core`'s web access boundary, so the plugin opens no
//! connection of its own, and nothing a plugin gets back holds a key or
//! what a service or a site answered.

use std::{
    future::Future,
    path::Path,
    sync::{Arc, Mutex},
};

use local_core::{
    CoreError, CredentialStore, LiveWebClient, NativeSearch, WebClient, WebFetchInput,
    WebFoundation, WebSearchInput,
};
use plugin_host::{AiFailure, AiRunStatus, AiWebPage, AiWebResult};

use super::{Ai, lock};
use crate::AppError;

/// The tools whose calls a plugin's web searches and page reads answer.
const SEARCH_TOOL: &str = "web_search";
const FETCH_TOOL: &str = "web_fetch";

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

    /// Whether the model may search the web and read pages.
    pub(super) fn web_ready(&self) -> bool {
        self.web.store().is_ok_and(WebFoundation::enabled)
    }

    /// Search the web for `query` for the plugin `plugin`, whose model
    /// asked for that search.
    pub(super) fn web_search(
        &self,
        plugin: &str,
        query: &str,
        max_results: Option<u32>,
    ) -> Result<Vec<AiWebResult>, AiFailure> {
        let (store, provider) = self.web_call(plugin, SEARCH_TOOL, "query", query)?;
        self.search_with(store, provider.as_deref(), query, max_results)
    }

    /// Read the page at `url` for the plugin `plugin`, whose model asked
    /// to read it.
    pub(super) fn web_fetch(&self, plugin: &str, url: &str) -> Result<AiWebPage, AiFailure> {
        let (store, _) = self.web_call(plugin, FETCH_TOOL, "url", url)?;
        self.fetch_with(store, url)
    }

    /// Search the web for `query` for the Orb run `run`, whose model asked
    /// for it. Noura makes the call itself, so no plugin's run is
    /// involved.
    pub(super) fn kernel_web_search(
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

    /// Read the page at `url` for an Orb's run, whose model asked to read
    /// it.
    pub(super) fn kernel_web_fetch(&self, url: &str) -> Result<AiWebPage, AiFailure> {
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
        let found = self
            .block_on(async {
                let native = match provider {
                    Some(provider) => self.native_search(provider).await,
                    None => None,
                };
                store.search(client.as_ref(), native, input).await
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

    /// The search the provider `provider` answers itself, if it does.
    async fn native_search(&self, provider: &str) -> Option<NativeSearch> {
        self.store
            .as_ref()
            .ok()?
            .native_search(provider, None)
            .await
    }

    /// The web settings, and the provider of the run that asked, for a web
    /// call the plugin `plugin` makes in the open workspace to answer its
    /// model's call to `tool` with `argument` set to `value`. While web
    /// search is off the call fails as it always does, and a call that
    /// answers no call of the model's fails with nothing sent.
    fn web_call(
        &self,
        plugin: &str,
        tool: &str,
        argument: &str,
        value: &str,
    ) -> Result<(&WebFoundation, Option<String>), AiFailure> {
        let store = self.kernel_web_call()?;
        let Some(provider) = self.model_asked(plugin, tool, argument, value) else {
            tracing::warn!(%plugin, %tool, "a plugin's web call answered no call of its model's");
            return Err(web_failure_code("web_call_not_requested"));
        };
        Ok((store, Some(provider)))
    }

    /// The provider of a run the plugin `plugin` sent that completed asking
    /// for `tool` with `argument` set to `value`, so the call waits for its
    /// answer.
    fn model_asked(&self, plugin: &str, tool: &str, argument: &str, value: &str) -> Option<String> {
        lock(&self.state)
            .runs
            .values()
            .find(|run| {
                run.plugin == plugin
                    && run.status == AiRunStatus::Completed
                    && run.tool_calls.iter().any(|call| {
                        call.name == tool
                            && serde_json::from_str::<serde_json::Value>(&call.arguments)
                                .ok()
                                .and_then(|arguments| {
                                    arguments
                                        .get(argument)?
                                        .as_str()
                                        .map(|asked| asked == value)
                                })
                                .unwrap_or(false)
                    })
            })
            .map(|run| run.provider.clone())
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

fn web_message<'a>(code: &str, error: Option<&'a CoreError>) -> &'a str {
    match code {
        "workspace_not_open" => "Open a workspace first.",
        "web_search_off" => "Web search is off. Turn it on in Settings > AI.",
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
