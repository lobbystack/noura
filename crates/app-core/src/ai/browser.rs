//! The browser tools (ADR 0011): an Orb with `browser: true`, or a plain
//! chat with Browser turned on, reads pages in its own browser as snapshots
//! with references, and acts on them by reference.
//!
//! The kernel's rules for the browser live here and in the call's gate:
//!
//! - Opening a page follows ADR 0009's web-read rules. An address seen
//!   verbatim in your messages, your files or a trusted tool's result
//!   opens without asking; another asks once the run is tainted.
//! - The first action on a site asks. A click, typing, a pick, a key or
//!   an upload on a site, by registrable domain, asks unless the Orb's
//!   `network` holds the site or an approval of yours covers it. Always
//!   adds the site to `network` with a new grant.
//! - Sensitive fields stay hidden. Snapshots carry no password, card or
//!   one-time-code value and screenshots black those fields out
//!   (`orb_runtime::browser::page`). Typing into one, picking in one or
//!   sending keys to one ends the call waiting for you: "Sign in to
//!   example.com" or "Pay on example.com", until you take over the
//!   browser and hand it back. Payments always wait, even with Full access.
//! - Every result of a browser tool is untrusted and taints the run.
//!   Downloads land in the scratch folder and show in the result of the
//!   call that caused them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::ai::RunBlobSite;
use local_core::egress_proxy::ProxyPass;
use orb_runtime::browser::{
    Action, BrowserConfig, BrowserRun, Direction, OrbBrowser, PageError, PageInfo, PageTools,
    Pages, Sensitive, SnapshotOptions, TabId, site_of,
};
use orb_runtime::toolchains::Tool;
use plugin_host::{AiToolCall, AiToolDefinition};
use serde_json::{Value, json};
use sync_protocol::records::Card;
use workspace_format::orb::{self, Orb};

use super::{Ai, lock, tools::Settled};

pub(crate) const OPEN: &str = "browser_open";
pub(crate) const SNAPSHOT: &str = "browser_snapshot";
pub(crate) const CLICK: &str = "browser_click";
pub(crate) const TYPE: &str = "browser_type";
pub(crate) const SELECT: &str = "browser_select";
pub(crate) const PRESS: &str = "browser_press";
pub(crate) const SCROLL: &str = "browser_scroll";
pub(crate) const BACK: &str = "browser_back";
pub(crate) const TABS: &str = "browser_tabs";
pub(crate) const SCREENSHOT: &str = "browser_screenshot";
pub(crate) const UPLOAD: &str = "browser_upload";

/// Every browser tool, by its bare name.
pub(crate) const TOOLS: &[&str] = &[
    OPEN, SNAPSHOT, CLICK, TYPE, SELECT, PRESS, SCROLL, BACK, TABS, SCREENSHOT, UPLOAD,
];

/// How often a call that waits for you looks for Stop.
const WAIT_LOOK: Duration = Duration::from_millis(500);

/// The largest file an upload takes.
const MAX_UPLOAD: u64 = 100 * 1024 * 1024;

/// Whether `tool`, one of Noura's own, is a browser tool.
pub(crate) fn is_browser_tool(tool: &str) -> bool {
    TOOLS.contains(&tool)
}

/// Whether `tool` acts on a site, so its first use there asks.
pub(crate) fn acts_on_site(tool: &str) -> bool {
    matches!(tool, CLICK | TYPE | SELECT | PRESS | UPLOAD)
}

fn tool(name: &str, description: &str, schema: Value) -> AiToolDefinition {
    AiToolDefinition {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema: schema.to_string(),
    }
}

/// The browser tools, as the model sees them.
pub(crate) fn definitions() -> Vec<AiToolDefinition> {
    let reference = json!({ "type": "string", "pattern": "^@?e[0-9]+$" });
    vec![
        tool(
            OPEN,
            "Open a web page in your browser and wait for it to load. Give `new_tab` to keep \
             the current page open in its tab.",
            json!({
                "type": "object",
                "properties": {
                    "url": { "type": "string", "minLength": 1 },
                    "new_tab": { "type": "boolean" }
                },
                "required": ["url"],
                "additionalProperties": false
            }),
        ),
        tool(
            SNAPSHOT,
            "Read the open page as an accessibility tree, with a reference such as e12 on each \
             element you can act on. A reference works until its page changes; then take a new \
             snapshot. Give `interactive_only` for just the elements you can act on. Password, \
             card and code fields show without their values, and only the person fills them.",
            json!({
                "type": "object",
                "properties": { "interactive_only": { "type": "boolean" } },
                "additionalProperties": false
            }),
        ),
        tool(
            CLICK,
            "Click the element with this reference.",
            json!({
                "type": "object",
                "properties": { "ref": reference },
                "required": ["ref"],
                "additionalProperties": false
            }),
        ),
        tool(
            TYPE,
            "Type into a field, replacing what it holds. Give `submit` to press Enter after.",
            json!({
                "type": "object",
                "properties": {
                    "ref": reference,
                    "text": { "type": "string" },
                    "submit": { "type": "boolean" }
                },
                "required": ["ref", "text"],
                "additionalProperties": false
            }),
        ),
        tool(
            SELECT,
            "Pick an option of a list by its value or label.",
            json!({
                "type": "object",
                "properties": {
                    "ref": reference,
                    "value": { "type": "string" }
                },
                "required": ["ref", "value"],
                "additionalProperties": false
            }),
        ),
        tool(
            PRESS,
            "Press a key where the focus is, such as Enter, Tab, Escape, ArrowDown or Control+A.",
            json!({
                "type": "object",
                "properties": { "key": { "type": "string", "minLength": 1, "maxLength": 40 } },
                "required": ["key"],
                "additionalProperties": false
            }),
        ),
        tool(
            SCROLL,
            "Scroll the page, or the element with this reference.",
            json!({
                "type": "object",
                "properties": {
                    "direction": { "type": "string", "enum": ["up", "down", "left", "right"] },
                    "ref": reference
                },
                "required": ["direction"],
                "additionalProperties": false
            }),
        ),
        tool(
            BACK,
            "Go back to the previous page in this tab.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        ),
        tool(
            TABS,
            "List your browser's tabs, switch to one or close one.",
            json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "switch", "close"] },
                    "tab": { "type": "integer", "minimum": 1 }
                },
                "required": ["action"],
                "additionalProperties": false
            }),
        ),
        tool(
            SCREENSHOT,
            "Take a picture of the page, or of the element with this reference.",
            json!({
                "type": "object",
                "properties": { "ref": reference },
                "additionalProperties": false
            }),
        ),
        tool(
            UPLOAD,
            "Put a file from your scratch folder in a file field.",
            json!({
                "type": "object",
                "properties": {
                    "ref": reference,
                    "path": { "type": "string", "minLength": 1 }
                },
                "required": ["ref", "path"],
                "additionalProperties": false
            }),
        ),
    ]
}

// ---- Where a run's browser comes from -------------------------------------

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

/// What the kernel learned of one reference from the snapshot that
/// showed it.
#[derive(Debug, Clone)]
struct RefFacts {
    site: Option<String>,
    role: String,
    name: String,
    sensitive: Option<Sensitive>,
    /// Where a link goes, made absolute against its page.
    href: Option<String>,
}

/// One run's browser.
pub(super) struct RunBrowser {
    pages: Arc<dyn Pages>,
    /// The run's pass through the proxy's URL, for a restart that keeps it.
    proxy_url: String,
    /// The Orb's browser, when it's Chrome.
    pub(super) browser: Option<Arc<OrbBrowser>>,
    /// The run's pass through the proxy, which closes when the run ends.
    _pass: Option<ProxyPass>,
    scratch: PathBuf,
    refs: Mutex<HashMap<String, RefFacts>>,
    /// The active page as the last call left it.
    page: Mutex<Option<PageInfo>>,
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

/// Writes one property of the run record `run`, if its file is there.
fn write_run_property(
    engine: &local_core::WorkspaceEngine,
    run: &str,
    hint: Option<&str>,
    name: &str,
    value: Value,
) {
    let written = engine.run_record_path(run, hint).and_then(|path| {
        engine.update_run_record(run, Some(&path), |record| {
            record.properties.insert(name.to_owned(), value);
        })
    });
    if let Err(error) = written {
        tracing::warn!(code = %error.code, "a run record missed its {name}");
    }
}

/// Every run's browser on this device.
#[derive(Default)]
pub(crate) struct Browsers {
    host: Mutex<BrowserHost>,
    /// Each Orb's browser on this device: one Chrome per Orb.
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

fn failed(code: &'static str, message: impl Into<String>) -> Settled {
    Settled::Failed {
        code,
        message: message.into(),
    }
}

fn refused(error: &PageError) -> Settled {
    let mut details = json!({});
    if let PageError::NoOption { options, .. } = error {
        details["options"] = json!(options);
    }
    Settled::Refused {
        code: error.code().to_owned(),
        message: error.message(),
        details,
    }
}

fn reference_of(arguments: &Value) -> Option<String> {
    arguments
        .get("ref")
        .and_then(Value::as_str)
        .map(|reference| reference.trim().trim_start_matches('@').to_owned())
}

/// Whether the Orb's `network` holds the site.
pub(crate) fn site_granted(orb: Option<&Orb>, site: &str) -> bool {
    orb.is_some_and(|orb| network_covers(&orb.network, site))
}

fn network_covers(network: &[String], site: &str) -> bool {
    network.iter().any(|entry| orb::host_covers(entry, site))
}

/// A page's address with the scratch folder written as `$NOURA_SCRATCH`.
fn scratch_relative(text: &str, scratch: &Path) -> String {
    let folder = scratch.to_string_lossy();
    text.replace(folder.as_ref(), "$NOURA_SCRATCH")
}

fn page_value(page: &PageInfo) -> Value {
    let mut value = json!({
        "tab": page.tab.0,
        "url": page.url,
        "title": page.title,
    });
    if page.loading {
        value["loading"] = json!(true);
    }
    value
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

    /// The site and sensitivity of what a call of the run `run` to `tool`
    /// with `arguments` acts on, from the snapshot that showed its
    /// reference, or the page the last call left.
    pub(crate) fn browser_target(
        &self,
        run: &str,
        tool: &str,
        arguments: &Value,
    ) -> (Option<String>, Option<Sensitive>, Option<String>) {
        let Some(found) = self.browsers.run(run) else {
            return (None, None, None);
        };
        let page_site = lock(&found.page)
            .as_ref()
            .and_then(|page| site_of(&page.url));
        if tool == PRESS {
            return (page_site, None, None);
        }
        let Some(reference) = reference_of(arguments) else {
            return (page_site, None, None);
        };
        match lock(&found.refs).get(&reference) {
            Some(facts) => (
                facts.site.clone().or(page_site),
                facts.sensitive,
                Some(format!("{} \"{}\"", facts.role, facts.name)),
            ),
            None => (page_site, None, None),
        }
    }

    /// The text of the file a `browser_upload` call would upload: read
    /// from the run's scratch folder, when the file is there and text.
    pub(crate) fn browser_upload_text(&self, run: &str, arguments: &Value) -> Option<String> {
        let found = self.browsers.run(run)?;
        let path = arguments.get("path").and_then(Value::as_str)?;
        let file = scratch_file(&found.scratch, path).ok()?;
        let bytes = std::fs::read(file).ok()?;
        String::from_utf8(bytes).ok()
    }

    /// The address a browser click on a reference navigates to, when the
    /// snapshot that gave the reference saw a link's destination.
    pub(crate) fn browser_click_url(&self, run: &str, arguments: &Value) -> Option<String> {
        let found = self.browsers.run(run)?;
        let reference = reference_of(arguments)?;
        lock(&found.refs).get(&reference)?.href.clone()
    }

    /// The step a call of the run `run` to the browser tool `name` shows,
    /// with the element it acts on by the name its snapshot gave it.
    pub(crate) fn browser_step(
        &self,
        run: &str,
        name: &str,
        arguments: &str,
        done: bool,
    ) -> Option<String> {
        if !is_browser_tool(name) {
            return None;
        }
        let parsed: Value = serde_json::from_str(arguments).unwrap_or_default();
        let element = reference_of(&parsed).and_then(|reference| {
            let found = self.browsers.run(run)?;
            let refs = lock(&found.refs);
            refs.get(&reference).map(|facts| facts.name.clone())
        });
        let lang = self.lang();
        if done {
            super::copy::browser_done_in(name, arguments, element.as_deref(), lang)
        } else {
            super::copy::browser_doing_in(name, arguments, element.as_deref(), lang)
        }
    }

    /// What the approval of a browser action says, in the kernel's words.
    pub(crate) fn browser_ask(&self, run: &str, tool: &str, arguments: &Value) -> Option<String> {
        let (site, _, element) = self.browser_target(run, tool, arguments);
        let site = site?;
        let label = |element: Option<String>| {
            element
                .and_then(|element| {
                    let start = element.find('"')?;
                    Some(element[start..].to_owned())
                })
                .unwrap_or_else(|| "an element".to_owned())
        };
        let text = |key: &str| {
            arguments
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        Some(match tool {
            CLICK => format!("Click {} on {site}", label(element)),
            TYPE => format!("Type in {} on {site}", label(element)),
            SELECT => format!("Pick \"{}\" in {} on {site}", text("value"), label(element)),
            PRESS => format!("Press {} on {site}", text("key")),
            UPLOAD => format!(
                "Upload {} to {site}",
                Path::new(&text("path"))
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ),
            _ => format!("Use {site}"),
        })
    }

    /// The run `run`'s browser, started on its first browser call.
    fn open_browser(&self, run: &str, orb: Option<&Orb>) -> Result<Arc<RunBrowser>, String> {
        if let Some(found) = self.browsers.run(run) {
            return Ok(found);
        }
        let orb_id = orb.map_or_else(|| orb::DEFAULT_ORB_ID.to_owned(), |orb| orb.id.clone());
        let network = orb.map(|orb| orb.network.clone()).unwrap_or_default();
        let commands = self.commands.open_run(run, &network)?;
        let scratch = commands.folders.scratch().to_owned();
        let pass = match &commands.proxy {
            Some(proxy) => Some(proxy.open_browser().map_err(|error| error.to_string())?),
            None => None,
        };
        let need = BrowserNeed {
            orb_id: orb_id.clone(),
            run: run.to_owned(),
            scratch: scratch.clone(),
            proxy_url: pass.as_ref().map(ProxyPass::proxy_url).unwrap_or_default(),
        };
        let blob_site = self.run_blob_site();
        let recipients = blob_site
            .as_ref()
            .map(|site| self.run_blob_recipients(site, &orb_id))
            .unwrap_or_default();
        let host = lock(&self.browsers.host).clone();
        let (pages, browser): (Arc<dyn Pages>, Option<Arc<OrbBrowser>>) = match &host.pages {
            Some(make) => (make(&need)?, None),
            None => {
                if pass.is_none() {
                    return Err("The browser's network didn't start.".to_owned());
                }
                let chrome = match &host.chrome {
                    Some(chrome) => chrome.clone(),
                    None => {
                        let toolchains = commands.toolchains.as_ref().ok_or_else(|| {
                            "Noura can't fetch its browser on this computer.".to_owned()
                        })?;
                        self.commands
                            .runtime()
                            .block_on(toolchains.ensure(Tool::Chrome))
                            .map_err(|error| format!("The browser isn't available: {error}"))?
                            .executable
                    }
                };
                let browser = {
                    let mut orbs = lock(&self.browsers.orbs);
                    match orbs.get(&orb_id) {
                        Some(browser) => browser.clone(),
                        None => {
                            let _inside = self.commands.runtime().enter();
                            let browser = Arc::new(
                                OrbBrowser::open(BrowserConfig::new(&self.app_data, &orb_id))
                                    .map_err(|error| error.to_string())?,
                            );
                            orbs.insert(orb_id.clone(), browser.clone());
                            browser
                        }
                    }
                };
                self.commands
                    .runtime()
                    .block_on(browser.use_run(BrowserRun {
                        run_id: run.to_owned(),
                        chrome,
                        proxy_url: need.proxy_url.clone(),
                        scratch: scratch.clone(),
                    }))
                    .map_err(|error| error.to_string())?;
                // A fresh profile starts signed in to the Orb's saved sites.
                if browser.version().is_none()
                    && let Some(site) = blob_site.as_ref()
                {
                    self.load_browser_state(run, &orb_id, site, &browser);
                }
                (Arc::new(PageTools::new(browser.clone())), Some(browser))
            }
        };
        let opened = Arc::new(RunBrowser {
            pages,
            proxy_url: need.proxy_url.clone(),
            browser,
            _pass: pass,
            scratch,
            refs: Mutex::new(HashMap::new()),
            page: Mutex::new(None),
            orb_id: orb_id.clone(),
            blob_site: blob_site.clone(),
            recipients: recipients.clone(),
            watch: Mutex::new(None),
        });
        // Watch for sign-ins so the Orb's browser state follows them.
        if let (Some(browser), Some(site)) = (&opened.browser, blob_site) {
            let events = browser.events();
            let watch_browser = browser.clone();
            let engine = self.engine().ok();
            let hint = self.record_path(run).and_then(|path| path);
            let watch_run = run.to_owned();
            let task = self.commands.runtime().spawn(async move {
                let mut events = events;
                loop {
                    match events.recv().await {
                        Ok(orb_runtime::browser::BrowserEvent::CookiesChanged { .. }) => {
                            let Ok(state) = watch_browser.export_state().await else {
                                continue;
                            };
                            let site = site.clone();
                            let recipients = recipients.clone();
                            let orb_id = orb_id.clone();
                            let run = watch_run.clone();
                            let engine = engine.clone();
                            let hint = hint.clone();
                            let _ = tokio::task::spawn_blocking(move || {
                                if let Ok(hash) =
                                    site.upload_browser_state(&orb_id, &state, &recipients)
                                    && let Some(engine) = engine.as_ref()
                                {
                                    write_run_property(
                                        engine,
                                        &run,
                                        hint.as_deref(),
                                        "browser_state",
                                        Value::String(hash),
                                    );
                                }
                            })
                            .await;
                        }
                        Ok(_) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
            *lock(&opened.watch) = Some(task);
        }
        lock(&self.browsers.runs).insert(run.to_owned(), opened.clone());
        self.changed();
        self.redraw_run(run);
        Ok(opened)
    }

    /// Imports the Orb's saved browser state into a fresh profile on this
    /// device, checking the run record's hash when one is recorded.
    fn load_browser_state(
        &self,
        run: &str,
        orb_id: &str,
        site: &RunBlobSite,
        browser: &Arc<OrbBrowser>,
    ) {
        let expected = self
            .engine()
            .ok()
            .and_then(|engine| engine.read_object(run).ok())
            .and_then(|object| workspace_format::orb::read_orb_run(&object).ok())
            .and_then(|record| record.browser_state);
        let downloaded = match site.download_browser_state(orb_id) {
            Ok(Some(found)) => found,
            Ok(None) => return,
            Err(error) => {
                tracing::debug!(%error, "a saved browser state didn't download");
                return;
            }
        };
        let (bytes, hash) = downloaded;
        if let Some(expected) = &expected
            && expected != &hash
        {
            tracing::warn!("a browser state's hash differs from the run record; leaving it out");
            return;
        }
        let state: orb_runtime::browser::StorageState = match serde_json::from_slice(&bytes) {
            Ok(state) => state,
            Err(error) => {
                tracing::warn!(%error, "a saved browser state didn't parse");
                return;
            }
        };
        match self
            .commands
            .runtime()
            .block_on(browser.import_state(&state))
        {
            Ok(()) => {
                if expected.as_deref() != Some(hash.as_str()) {
                    self.set_run_record_field(run, "browser_state", Value::String(hash));
                }
            }
            Err(error) => tracing::warn!(%error, "a saved browser state didn't import"),
        }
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
                self.set_run_record_field(run, "browser_state", Value::String(hash));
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

    /// Run a call to one of the browser tools.
    pub(super) fn browser_call(&self, run: &str, tool: &str, call: &AiToolCall) -> Settled {
        let Some(workspace) = self.workspace() else {
            return failed(super::tools::TOOL_FAILED, "No workspace is open.");
        };
        let engine = workspace.shared_engine();
        let arguments: Value = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
        let orb_id = lock(&self.state)
            .runs
            .get(run)
            .and_then(|known| known.orb.as_ref().map(|job| job.orb_id.clone()));
        let orb = orb_id.and_then(|id| super::orbs::read(&engine, &id).ok());
        match &orb {
            Some(orb) if !orb.browser => {
                return failed(
                    super::tools::TOOL_NOT_FOUND,
                    "This Orb doesn't have a browser.",
                );
            }
            None if !self.default_orb_browser() => {
                return failed(
                    super::tools::TOOL_NOT_FOUND,
                    "This chat doesn't have a browser.",
                );
            }
            _ => {}
        }
        let found = match self.open_browser(run, orb.as_ref()) {
            Ok(found) => found,
            Err(message) => return failed("browser_unavailable", message),
        };
        let outcome = self.browser_tool(run, tool, call, &arguments, &found);
        // What happened meanwhile, such as a download that finished,
        // joins the result of the call that set it off.
        let notes: Vec<String> = found
            .pages
            .notes()
            .iter()
            .map(|note| scratch_relative(note, &found.scratch))
            .collect();
        match outcome {
            Ok(mut value) => {
                if !notes.is_empty() {
                    value["notes"] = json!(notes);
                }
                Settled::Answered(value.to_string())
            }
            Err(Settled::Refused {
                code,
                message,
                mut details,
            }) => {
                if !notes.is_empty() {
                    details["notes"] = json!(notes);
                }
                Settled::Refused {
                    code,
                    message,
                    details,
                }
            }
            Err(other) => other,
        }
    }

    fn browser_tool(
        &self,
        run: &str,
        tool: &str,
        call: &AiToolCall,
        arguments: &Value,
        found: &Arc<RunBrowser>,
    ) -> Result<Value, Settled> {
        let invalid = |message: &str| failed("invalid_arguments", message);
        let pages = found.pages.clone();
        let remember_page = |page: &PageInfo| {
            *lock(&found.page) = Some(page.clone());
        };
        match tool {
            OPEN => {
                let url = arguments
                    .get("url")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|url| !url.is_empty())
                    .ok_or_else(|| invalid("Give the page's address."))?;
                let new_tab = arguments
                    .get("new_tab")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let page = self
                    .on_page(pages.open(url, new_tab))
                    .map_err(|error| refused(&error))?;
                remember_page(&page);
                Ok(page_value(&page))
            }
            SNAPSHOT => {
                let options = SnapshotOptions {
                    interactive_only: arguments
                        .get("interactive_only")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                    max_chars: None,
                };
                let snapshot = self
                    .on_page(pages.snapshot(options))
                    .map_err(|error| refused(&error))?;
                remember_page(&snapshot.page);
                let site = site_of(&snapshot.page.url);
                {
                    let mut refs = lock(&found.refs);
                    for reference in &snapshot.refs {
                        let href = reference.href.as_ref().map(|href| {
                            url::Url::parse(&snapshot.page.url)
                                .ok()
                                .and_then(|base| base.join(href).ok())
                                .map(|url| url.to_string())
                                .unwrap_or_else(|| href.clone())
                        });
                        refs.insert(
                            reference.id.clone(),
                            RefFacts {
                                site: site.clone(),
                                role: reference.role.clone(),
                                name: reference.name.clone(),
                                sensitive: reference.sensitive,
                                href,
                            },
                        );
                    }
                }
                let mut value = page_value(&snapshot.page);
                value["snapshot"] = json!(snapshot.text);
                if snapshot.left_out > 0 {
                    value["left_out"] = json!(snapshot.left_out);
                }
                Ok(value)
            }
            CLICK | TYPE | SELECT | PRESS | SCROLL | BACK | UPLOAD => {
                let action = self.browser_action(tool, arguments, &found.scratch)?;
                let (site, sensitive, _) = self.browser_target(run, tool, arguments);
                // A sensitive field is the person's to fill, with or without Full access.
                if matches!(tool, TYPE | SELECT)
                    && let Some(kind) = sensitive
                {
                    return Err(self.wait_for_you(run, &call.id, found, kind, site));
                }
                let gated = acts_on_site(tool).then_some(site.clone()).flatten();
                match self.on_page(pages.act(action, gated)) {
                    Ok(acted) => {
                        remember_page(&acted.page);
                        let mut value = page_value(&acted.page);
                        if acted.navigated {
                            value["navigated"] = json!(true);
                        }
                        if let Some(selected) = acted.selected {
                            value["selected"] = json!(selected);
                        }
                        Ok(value)
                    }
                    Err(PageError::Sensitive { kind, .. }) => {
                        Err(self.wait_for_you(run, &call.id, found, kind, site))
                    }
                    Err(error) => Err(refused(&error)),
                }
            }
            TABS => {
                let action = arguments
                    .get("action")
                    .and_then(Value::as_str)
                    .unwrap_or("list");
                let tab = arguments
                    .get("tab")
                    .and_then(Value::as_u64)
                    .and_then(|tab| u32::try_from(tab).ok())
                    .map(TabId);
                let listed = match (action, tab) {
                    ("list", _) => self.on_page(pages.tabs()),
                    ("switch", Some(tab)) => {
                        let page = self
                            .on_page(pages.switch_tab(tab))
                            .map_err(|error| refused(&error))?;
                        remember_page(&page);
                        self.on_page(pages.tabs())
                    }
                    ("close", Some(tab)) => self.on_page(pages.close_tab(tab)),
                    _ => return Err(invalid("Name the tab to switch to or close.")),
                }
                .map_err(|error| refused(&error))?;
                let tabs: Vec<Value> = listed
                    .iter()
                    .map(|tab| {
                        json!({
                            "tab": tab.tab.0,
                            "url": tab.url,
                            "title": tab.title,
                            "active": tab.active,
                        })
                    })
                    .collect();
                Ok(json!({ "tabs": tabs }))
            }
            SCREENSHOT => {
                let reference = reference_of(arguments);
                let png = self
                    .on_page(pages.screenshot(reference))
                    .map_err(|error| refused(&error))?;
                /// Most bytes of a screenshot passed to a provider: its base64
                /// stays within the 5 MB per-image limit providers enforce.
                const MAX_SCREENSHOT_BYTES: u64 = 3_750_000;
                if png.len() as u64 > MAX_SCREENSHOT_BYTES {
                    return Err(failed(
                        super::tools::TOOL_FAILED,
                        "The screenshot is larger than 3.75 MB. Take one of an element.",
                    ));
                }
                let folder = found.scratch.join(".screenshots");
                std::fs::create_dir_all(&folder)
                    .map_err(|error| failed(super::tools::TOOL_FAILED, error.to_string()))?;
                let name = format!("{}.png", file_name(&call.id));
                std::fs::write(folder.join(&name), &png)
                    .map_err(|error| failed(super::tools::TOOL_FAILED, error.to_string()))?;
                let page = self.on_page(pages.current()).ok().flatten();
                let mut value = page.as_ref().map(page_value).unwrap_or_else(|| json!({}));
                value["screenshot"] = json!(format!("$NOURA_SCRATCH/.screenshots/{name}"));
                value["image"] = json!({ "media_type": "image/png" });
                Ok(value)
            }
            _ => Err(failed(
                super::tools::TOOL_NOT_FOUND,
                "This chat offers no tool by this name.",
            )),
        }
    }

    fn on_page<T>(
        &self,
        future: orb_runtime::browser::page::PageFuture<'_, T>,
    ) -> Result<T, PageError> {
        self.commands.runtime().block_on(future)
    }

    /// The action a call asks for, with an upload's path checked: a file
    /// in the scratch folder.
    fn browser_action(
        &self,
        tool: &str,
        arguments: &Value,
        scratch: &Path,
    ) -> Result<Action, Settled> {
        let invalid = |message: &str| failed("invalid_arguments", message);
        let reference = || {
            reference_of(arguments)
                .ok_or_else(|| invalid("Give the element's reference, such as e12."))
        };
        let text = |key: &str| {
            arguments
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        Ok(match tool {
            CLICK => Action::Click {
                reference: reference()?,
            },
            TYPE => Action::Type {
                reference: reference()?,
                text: text("text").ok_or_else(|| invalid("Give the text to type."))?,
                submit: arguments
                    .get("submit")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            },
            SELECT => Action::Select {
                reference: reference()?,
                value: text("value").ok_or_else(|| invalid("Give the option to pick."))?,
            },
            PRESS => Action::Press {
                key: text("key").ok_or_else(|| invalid("Give the key to press."))?,
            },
            SCROLL => Action::Scroll {
                direction: match text("direction").as_deref() {
                    Some("up") => Direction::Up,
                    Some("down") => Direction::Down,
                    Some("left") => Direction::Left,
                    Some("right") => Direction::Right,
                    _ => return Err(invalid("Scroll up, down, left or right.")),
                },
                reference: reference_of(arguments),
            },
            BACK => Action::Back,
            _ => {
                let path = text("path").ok_or_else(|| invalid("Give the file's path."))?;
                Action::Upload {
                    reference: reference()?,
                    files: vec![scratch_file(scratch, &path)?],
                }
            }
        })
    }

    /// Wait, inside the call, for you to finish a sign-in or a payment in
    /// the browser: until you take over and hand it back, end the wait,
    /// or stop the run.
    fn wait_for_you(
        &self,
        run: &str,
        call: &str,
        found: &Arc<RunBrowser>,
        kind: Sensitive,
        site: Option<String>,
    ) -> Settled {
        let site = site.unwrap_or_else(|| "this site".to_owned());
        let pays = kind.pays();
        let Some(workspace) = self.workspace() else {
            return failed(super::tools::TOOL_FAILED, "No workspace is open.");
        };
        let engine = workspace.shared_engine();
        let policy = self.policy(run, &engine);
        let started = self.system.now();
        // Made before the wait shows, so a takeover that ends at once
        // still counts.
        let handed_back = found.pages.handed_back();
        let (sender, answers) = std::sync::mpsc::channel();
        {
            let mut state = lock(&self.state);
            let Some(known) = state.runs.get_mut(run) else {
                return Settled::Denied;
            };
            if known.stopping {
                return Settled::Denied;
            }
            known.browser_wait = Some(WaitState {
                wait: AiBrowserWait {
                    run: run.to_owned(),
                    call: call.to_owned(),
                    orb: policy.orb_id.clone(),
                    orb_title: policy.orb_title().to_owned(),
                    run_title: policy.run_title().to_owned(),
                    site: site.clone(),
                    pays,
                    since: started,
                },
                done: sender.clone(),
            });
            known.status = plugin_host::AiRunStatus::WaitingForApproval;
            state.browser_waits.push(run.to_owned());
        }
        self.changed();
        self.redraw_run(run);
        let watcher = self.commands.runtime().spawn(async move {
            if handed_back.await.is_ok() {
                let _ = sender.send(true);
            }
        });
        let finished = loop {
            match answers.recv_timeout(WAIT_LOOK) {
                Ok(finished) => break finished,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break false,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
            let waiting = lock(&self.state)
                .runs
                .get(run)
                .is_some_and(|known| !known.stopping && known.browser_wait.is_some());
            if !waiting {
                break false;
            }
        };
        watcher.abort();
        let waited = self.system.now().duration_since(started);
        {
            let mut state = lock(&self.state);
            state.browser_waits.retain(|waiting| waiting != run);
            if let Some(known) = state.runs.get_mut(run) {
                known.browser_wait = None;
                if known.status == plugin_host::AiRunStatus::WaitingForApproval
                    && known.asking.is_none()
                {
                    known.status = plugin_host::AiRunStatus::Streaming;
                }
                known.paused_millis = known
                    .paused_millis
                    .saturating_add(u64::try_from(waited.as_millis()).unwrap_or(0));
            }
        }
        self.changed();
        self.redraw_run(run);
        let what = if pays { "pay" } else { "sign in" };
        let message = if finished {
            format!(
                "Noura doesn't fill password, card or code fields. The person took over the \
                 browser to {what} on {site} and handed it back. Take a new snapshot to see the \
                 page now."
            )
        } else {
            format!(
                "Noura doesn't fill password, card or code fields, and the person didn't {what} \
                 on {site}."
            )
        };
        Settled::Refused {
            code: "sensitive_field".to_owned(),
            message,
            details: json!({ "waited_for_you": finished }),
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

    /// The screenshot a `browser_screenshot` result names, as base64 PNG.
    pub(crate) fn browser_image(&self, run: &str, content: &str) -> Option<(String, String)> {
        use base64::Engine as _;
        let result: Value = serde_json::from_str(content).ok()?;
        let name = result
            .get("screenshot")?
            .as_str()?
            .strip_prefix("$NOURA_SCRATCH/.screenshots/")?;
        if name.contains(['/', '\\']) || name.starts_with('.') {
            return None;
        }
        let folders = orb_runtime::RunFolders::create(&self.app_data, run).ok()?;
        let bytes = std::fs::read(folders.scratch().join(".screenshots").join(name)).ok()?;
        Some((
            "image/png".to_owned(),
            base64::engine::general_purpose::STANDARD.encode(bytes),
        ))
    }
}

/// A file the model names for an upload: in the scratch folder, as a path
/// inside it or under `$NOURA_SCRATCH`, with no `..` and no link out.
fn scratch_file(scratch: &Path, path: &str) -> Result<PathBuf, Settled> {
    let refuse = |message: &str| failed("path_not_allowed", message);
    let relative = path
        .strip_prefix("$NOURA_SCRATCH/")
        .or_else(|| path.strip_prefix("$NOURA_SCRATCH\\"))
        .unwrap_or(path);
    let candidate = Path::new(relative);
    let joined = if candidate.is_absolute() {
        candidate.to_owned()
    } else {
        if candidate
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
        {
            return Err(refuse("Give a path inside your scratch folder."));
        }
        scratch.join(candidate)
    };
    let real = joined
        .canonicalize()
        .map_err(|_| refuse("No file in your scratch folder has that path."))?;
    let root = scratch
        .canonicalize()
        .map_err(|_| refuse("Your scratch folder isn't there."))?;
    if !real.starts_with(&root) {
        return Err(refuse("Uploads come from your scratch folder only."));
    }
    let metadata = std::fs::metadata(&real)
        .map_err(|_| refuse("No file in your scratch folder has that path."))?;
    if !metadata.is_file() {
        return Err(refuse("That's a folder. Upload a file."));
    }
    if metadata.len() > MAX_UPLOAD {
        return Err(refuse("The file is larger than 100 MB."));
    }
    Ok(real)
}

/// A call ID as a file name.
fn file_name(call: &str) -> String {
    let name: String = call
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(100)
        .collect();
    if name.is_empty() {
        "call".to_owned()
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uploads_come_from_the_scratch_folder() {
        let scratch = tempfile::tempdir().unwrap();
        std::fs::write(scratch.path().join("report.pdf"), b"%PDF").unwrap();
        std::fs::create_dir(scratch.path().join("out")).unwrap();
        assert!(scratch_file(scratch.path(), "report.pdf").is_ok());
        assert!(scratch_file(scratch.path(), "$NOURA_SCRATCH/report.pdf").is_ok());
        assert!(scratch_file(scratch.path(), "../secret").is_err());
        assert!(scratch_file(scratch.path(), "/etc/hosts").is_err());
        assert!(scratch_file(scratch.path(), "out").is_err());
        assert!(scratch_file(scratch.path(), "missing.pdf").is_err());
    }

    #[test]
    fn a_site_is_granted_by_its_entry_or_a_pattern() {
        let network = ["example.com".to_owned(), "*.shop.example".to_owned()];
        assert!(network_covers(&network, "example.com"));
        assert!(network_covers(&network, "a.shop.example"));
        assert!(!network_covers(&network, "other.com"));
        assert!(!site_granted(None, "example.com"));
    }

    #[test]
    fn notes_name_the_scratch_folder_by_its_variable() {
        assert_eq!(
            scratch_relative(
                "Downloaded /data/runs/r/scratch/downloads/a.pdf (3 bytes).",
                Path::new("/data/runs/r/scratch")
            ),
            "Downloaded $NOURA_SCRATCH/downloads/a.pdf (3 bytes)."
        );
    }
}
