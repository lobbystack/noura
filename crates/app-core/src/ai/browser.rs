//! Browser runtime state for Orb runs (pane, waits, and Chrome floor checks).
//!
//! AI runs no longer receive `browser_*` tool schemas; when browser automation
//! is needed, `bash` calls a browser CLI directly.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::ai::RunBlobSite;
use local_core::egress_proxy::ProxyPass;
use orb_runtime::browser::{BrowserRun, OrbBrowser, Pages};
use orb_runtime::toolchains::Tool;
use sync_protocol::records::Card;

use super::{Ai, lock};

/// What a run's browser starts with.
#[derive(Debug, Clone)]
pub struct BrowserNeed {
    pub orb_id: String,
    pub run: String,
    /// The run's scratch folder; downloads land in `downloads/` inside it.
    pub scratch: PathBuf,
    /// The run's pass through the egress proxy in browser mode.
    pub proxy_url: String,
}

/// Makes a run's pages, as a test's fake browser does.
pub type MakePages = Arc<dyn Fn(&BrowserNeed) -> Result<Arc<dyn Pages>, String> + Send + Sync>;

/// Where Orbs' browsers come from. The desktop app uses Chrome for
/// Testing from the toolchains; tests give a Chrome of their own or a
/// fake.
#[derive(Clone, Default)]
pub struct BrowserHost {
    /// Chrome's executable, or none to install the one the toolchain
    /// manifest pins.
    pub chrome: Option<PathBuf>,
    /// Makes each run's pages in place of Chrome.
    pub pages: Option<MakePages>,
}

impl BrowserHost {
    /// Chrome for Testing from the toolchains.
    pub fn system() -> Self {
        Self::default()
    }

    /// The Chrome at `chrome`.
    pub fn with_chrome(chrome: impl Into<PathBuf>) -> Self {
        Self {
            chrome: Some(chrome.into()),
            pages: None,
        }
    }

    /// Pages `make` makes, in place of a browser.
    pub fn fake(make: MakePages) -> Self {
        Self {
            chrome: None,
            pages: Some(make),
        }
    }
}

/// One run's browser.
pub(super) struct RunBrowser {
    /// The run's pass through the proxy's URL, for a restart that keeps it.
    proxy_url: String,
    /// The Orb's browser, when it's Chrome.
    pub(super) browser: Option<Arc<OrbBrowser>>,
    /// The run's pass through the proxy, which closes when the run ends.
    _pass: Option<ProxyPass>,
    scratch: PathBuf,
    /// The Orb whose browser state this run saves.
    orb_id: String,
    /// Where browser-state blobs travel, while the workspace syncs.
    blob_site: Option<RunBlobSite>,
    /// Active executor cards the envelopes wrap for.
    recipients: Vec<Card>,
    /// The task watching cookies for sign-ins.
    watch: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl Drop for RunBrowser {
    fn drop(&mut self) {
        if let Some(task) = lock(&self.watch).take() {
            task.abort();
        }
    }
}

/// Every run's browser on this device.
#[derive(Default)]
pub(crate) struct Browsers {
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    host: Mutex<BrowserHost>,
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    orbs: Mutex<HashMap<String, Arc<OrbBrowser>>>,
    runs: Mutex<HashMap<String, Arc<RunBrowser>>>,
}

impl Browsers {
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_host(&self, host: BrowserHost) {
        *lock(&self.host) = host;
        lock(&self.runs).clear();
        lock(&self.orbs).clear();
    }

    pub(super) fn run(&self, run: &str) -> Option<Arc<RunBrowser>> {
        lock(&self.runs).get(run).cloned()
    }
}

/// A sign-in or payment a run waits for you to finish in its browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiBrowserWait {
    pub run: String,
    /// The model's call that waits.
    pub call: String,
    /// The Orb's ID and name, and the run's chat's title.
    pub orb: String,
    pub orb_title: String,
    pub run_title: String,
    /// The site to finish on.
    pub site: String,
    /// A payment rather than a sign-in.
    pub pays: bool,
    pub since: jiff::Timestamp,
}

impl AiBrowserWait {
    /// "Sign in to example.com" or "Pay on example.com".
    pub fn title(&self) -> String {
        if self.pays {
            format!("Pay on {}", self.site)
        } else {
            format!("Sign in to {}", self.site)
        }
    }

    /// The button that takes over the browser: Pay or Sign in.
    pub fn action(&self) -> &'static str {
        if self.pays { "Pay" } else { "Sign in" }
    }
}

/// A browser wait in a run's state, with the way to end it.
pub(crate) struct WaitState {
    pub(crate) wait: AiBrowserWait,
    pub(crate) done: std::sync::mpsc::Sender<bool>,
}

impl Ai {
    /// Use `host` for Orbs' browsers from now on.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_browser_host(&self, host: BrowserHost) {
        self.browsers.set_host(host);
    }

    /// The Orb's Chrome while the run `run` keeps one open.
    pub(crate) fn run_browser(&self, run: &str) -> Option<Arc<OrbBrowser>> {
        self.browsers
            .run(run)
            .and_then(|found| found.browser.clone())
    }

    /// Exports the Orb's browser state at the end of a run and saves it.
    fn save_browser_state(&self, run: &str, found: &RunBrowser) {
        let (Some(browser), Some(site)) = (&found.browser, &found.blob_site) else {
            return;
        };
        if !browser.is_running() {
            return;
        }
        let state = match self.commands.runtime().block_on(browser.export_state()) {
            Ok(state) => state,
            Err(error) => {
                tracing::warn!(%error, "a run's browser state didn't export");
                return;
            }
        };
        match site.upload_browser_state(&found.orb_id, &state, &found.recipients) {
            Ok(hash) => {
                self.set_run_record_field(run, "browser_state", serde_json::Value::String(hash));
            }
            Err(error) => tracing::warn!(%error, "a run's browser state didn't upload"),
        }
    }

    /// At a step boundary of the run `run`: when its Orb's Chrome runs a
    /// build older than the toolchain manifest's `min_chrome`, exports
    /// its sign-ins and tabs and restarts it on the newest build, then
    /// imports them. A build at or above the floor keeps running.
    pub(crate) fn upgrade_browser_if_below_floor(&self, run: &str) {
        let Some(found) = self.browsers.run(run) else {
            return;
        };
        let Some(browser) = &found.browser else {
            return;
        };
        let Some(client) = self.commands.toolchain_client() else {
            return;
        };
        let Some(floor) = client
            .manifest()
            .map(|manifest| manifest.min_chrome.clone())
        else {
            return;
        };
        if !browser.below_floor(&floor) {
            return;
        }
        if client.refresh_due()
            && let Err(error) = self.commands.runtime().block_on(client.refresh())
        {
            tracing::debug!(%error, "the toolchain manifest didn't refresh");
        }
        let floor = client
            .manifest()
            .map_or(floor, |manifest| manifest.min_chrome.clone());
        let installed = match self
            .commands
            .runtime()
            .block_on(client.open_run().ensure(Tool::Chrome))
        {
            Ok(installed) => installed,
            Err(error) => {
                tracing::warn!(%error, "the newest Chrome isn't available to replace an old build");
                return;
            }
        };
        let next = BrowserRun {
            run_id: run.to_owned(),
            chrome: installed.executable,
            proxy_url: found.proxy_url.clone(),
            scratch: found.scratch.clone(),
        };
        match self
            .commands
            .runtime()
            .block_on(browser.restart_below_floor(&floor, next))
        {
            Ok(true) => {
                tracing::info!("an Orb's browser restarted on a build newer than the floor")
            }
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(%error, "an Orb's browser didn't restart on a newer build")
            }
        }
    }

    /// The run `run` ended: its browser's network pass closes. The Orb's
    /// Chrome stays open until it idles.
    pub(crate) fn end_browser(&self, run: &str) {
        if let Some(found) = lock(&self.browsers.runs).remove(run) {
            self.save_browser_state(run, &found);
        }
        self.close_pane(run);
        let ended = {
            let mut state = lock(&self.state);
            state.browser_waits.retain(|waiting| waiting != run);
            state
                .runs
                .get_mut(run)
                .and_then(|found| found.browser_wait.take())
        };
        if let Some(wait) = ended {
            let _ = wait.done.send(false);
        }
    }

    /// Every sign-in or payment a run waits for, the newest first.
    pub(crate) fn browser_waits(&self) -> Vec<AiBrowserWait> {
        let state = lock(&self.state);
        let mut waits: Vec<AiBrowserWait> = state
            .browser_waits
            .iter()
            .filter_map(|run| {
                state
                    .runs
                    .get(run)?
                    .browser_wait
                    .as_ref()
                    .map(|wait| wait.wait.clone())
            })
            .collect();
        #[cfg(feature = "test-hooks")]
        waits.extend(lock(&self.test_browser_waits).iter().cloned());
        waits.sort_by_key(|wait| std::cmp::Reverse(wait.since));
        waits
    }

    /// You finished the sign-in or payment the run `run` waits for.
    pub(crate) fn finish_browser_wait(&self, run: &str) {
        #[cfg(feature = "test-hooks")]
        lock(&self.test_browser_waits).retain(|wait| wait.run != run);
        let state = lock(&self.state);
        if let Some(wait) = state
            .runs
            .get(run)
            .and_then(|known| known.browser_wait.as_ref())
        {
            let _ = wait.done.send(true);
        }
    }
}
