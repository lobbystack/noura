//! What the browser tools do in an Orb's browser (ticket 27): open a
//! page, read it as a snapshot with references, act on an element by its
//! reference, take a screenshot and upload a file.
//!
//! [`Pages`] is the interface the kernel's tools call; [`PageTools`] is
//! its implementation over an [`OrbBrowser`], and tests give the kernel a
//! fake. Every call waits while you have control of the browser.
//!
//! The rules that protect you live here where only the browser can check
//! them: a reference works only in the tab and the document it came from,
//! and only while its element keeps the role and name the model saw; the
//! model never types into, selects in or sends keys to a password, card or
//! one-time-code field; and screenshots black out those fields and frames
//! from other sites. Which site an action may touch, and when it asks,
//! is the kernel's.

use std::collections::HashSet;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::{Value, json};

use super::snapshot::{self, Clickable, Element, RefMap, RefProblem, Sensitive, SnapshotOptions};
use super::types::{BrowserEvent, Control, DownloadState, Input, KeyKind, Modifiers, TabId};
use super::{BrowserError, Inner, OrbBrowser, Session};

pub use super::snapshot::SnapshotRef;

/// A call that finishes later.
pub type PageFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, PageError>> + Send + 'a>>;

/// How long a page may take to load.
const LOAD_TIMEOUT: Duration = Duration::from_secs(30);

/// How long after an action a navigation or a download may start and
/// still count as the action's.
const NAVIGATION_WINDOW: Duration = Duration::from_millis(500);

/// How long a download the action started may take to finish before the
/// call returns without it.
const DOWNLOAD_WAIT: Duration = Duration::from_secs(60);

/// What went wrong, with a stable code and a message for the model.
#[derive(Debug, thiserror::Error)]
pub enum PageError {
    #[error(transparent)]
    Browser(#[from] BrowserError),
    /// No snapshot handed out this reference.
    #[error("no element has the reference {0}")]
    UnknownRef(String),
    /// The reference's page or element changed since the snapshot.
    #[error("{reference} is stale: {why}")]
    StaleRef { reference: String, why: String },
    /// The model may not type into, select in or send keys to this field.
    #[error("the field is a {} field", .kind.word())]
    Sensitive {
        reference: Option<String>,
        kind: Sensitive,
    },
    /// The element can't take the action.
    #[error("{0}")]
    NotActionable(String),
    /// No tab is open.
    #[error("no page is open")]
    NoPage,
    /// The active page is on another site than the action was approved
    /// for.
    #[error("the page moved to {url}")]
    PageChanged { url: String },
    #[error("{0} isn't a key the browser knows")]
    InvalidKey(String),
    #[error("the list has no option {value}")]
    NoOption { value: String, options: Vec<String> },
    /// The keyboard focus is in a frame Noura can't read.
    #[error("the focus is in an embedded frame")]
    FrameFocused,
    #[error("there's no earlier page in this tab")]
    NoHistory,
    /// The page navigated while the snapshot was taken.
    #[error("the page changed while the snapshot was taken")]
    Changing,
}

impl PageError {
    /// A stable code for tool results.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Browser(error) => error.code(),
            Self::UnknownRef(_) => "unknown_ref",
            Self::StaleRef { .. } => "stale_ref",
            Self::Sensitive { .. } => "sensitive_field",
            Self::NotActionable(_) => "not_actionable",
            Self::NoPage => "no_page",
            Self::PageChanged { .. } => "page_changed",
            Self::InvalidKey(_) => "invalid_key",
            Self::NoOption { .. } => "no_option",
            Self::FrameFocused => "frame_focused",
            Self::NoHistory => "no_history",
            Self::Changing => "page_changing",
        }
    }

    /// What the model reads.
    pub fn message(&self) -> String {
        match self {
            Self::Browser(error) => format!("{error}."),
            Self::UnknownRef(reference) => format!(
                "No snapshot showed {reference}. Take a snapshot and use a reference from it."
            ),
            Self::StaleRef { reference, why } => {
                format!("{reference} is stale: {why}. Take a new snapshot and use its references.")
            }
            Self::Sensitive { kind, .. } => format!(
                "That's a {} field. Noura never fills these; the person does, in the live view.",
                kind.word()
            ),
            Self::NotActionable(why) => format!("{why}."),
            Self::NoPage => "No page is open. Open one first.".to_owned(),
            Self::PageChanged { url } => {
                format!("The page moved to {url} since your last snapshot. Take a new snapshot.")
            }
            Self::InvalidKey(key) => format!(
                "{key} isn't a key. Use a name such as Enter, Tab, Escape, ArrowDown or \
                 Backspace, a single character, or a combination such as Control+A."
            ),
            Self::NoOption { value, options } => format!(
                "The list has no option {value}. Its options: {}.",
                options.join(", ")
            ),
            Self::FrameFocused => "The keyboard focus is in an embedded frame, which Noura \
                                   doesn't send keys to. Click a field of the page first."
                .to_owned(),
            Self::NoHistory => "This tab has no earlier page.".to_owned(),
            Self::Changing => {
                "The page changed while the snapshot was taken. Take it again.".to_owned()
            }
        }
    }
}

/// A tab and the page it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageInfo {
    pub tab: TabId,
    pub url: String,
    pub title: String,
    /// The page was still loading when the call returned.
    pub loading: bool,
}

/// An open tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabInfo {
    pub tab: TabId,
    pub url: String,
    pub title: String,
    pub active: bool,
}

/// A page as the model reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub page: PageInfo,
    /// The accessibility tree as text, with a reference on each element
    /// the model can act on.
    pub text: String,
    /// The references the text shows.
    pub refs: Vec<SnapshotRef>,
    /// How many lines the cap left out.
    pub left_out: usize,
}

/// Which way to scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// What the model does on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Click {
        reference: String,
    },
    /// Types `text` into a field in place of what it holds, then presses
    /// Enter when `submit`.
    Type {
        reference: String,
        text: String,
        submit: bool,
    },
    /// Picks the option of a list whose value or label is `value`.
    Select {
        reference: String,
        value: String,
    },
    /// Presses a key, such as `Enter` or `Control+A`, where the focus is.
    Press {
        key: String,
    },
    Scroll {
        direction: Direction,
        reference: Option<String>,
    },
    Back,
    /// Puts files in a file field. The kernel checks the paths.
    Upload {
        reference: String,
        files: Vec<PathBuf>,
    },
}

impl Action {
    /// The reference the action names.
    pub fn reference(&self) -> Option<&str> {
        match self {
            Self::Click { reference }
            | Self::Type { reference, .. }
            | Self::Select { reference, .. }
            | Self::Upload { reference, .. } => Some(reference),
            Self::Scroll { reference, .. } => reference.as_deref(),
            Self::Press { .. } | Self::Back => None,
        }
    }
}

/// What an action did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acted {
    /// The page afterwards.
    pub page: PageInfo,
    /// The action loaded another document.
    pub navigated: bool,
    /// What a list showed after `select`.
    pub selected: Option<String>,
}

/// An Orb's browser as the tools use it.
pub trait Pages: Send + Sync {
    /// Opens `url` in the active tab, or in a new one, and waits for it to
    /// load.
    fn open(&self, url: &str, new_tab: bool) -> PageFuture<'_, PageInfo>;
    /// The active tab's page as a snapshot.
    fn snapshot(&self, options: SnapshotOptions) -> PageFuture<'_, Snapshot>;
    /// Acts on the active tab, on a page of `site` when one is given: the
    /// site the kernel approved the action for.
    fn act(&self, action: Action, site: Option<String>) -> PageFuture<'_, Acted>;
    fn tabs(&self) -> PageFuture<'_, Vec<TabInfo>>;
    fn switch_tab(&self, tab: TabId) -> PageFuture<'_, PageInfo>;
    fn close_tab(&self, tab: TabId) -> PageFuture<'_, Vec<TabInfo>>;
    /// The active tab's page, or one element of it, as PNG, with
    /// sensitive fields and frames from other sites blacked out.
    fn screenshot(&self, reference: Option<String>) -> PageFuture<'_, Vec<u8>>;
    /// The active tab's page, without waiting for it.
    fn current(&self) -> PageFuture<'_, Option<PageInfo>>;
    /// The sensitive kind of the field `reference` names, as its snapshot
    /// said, when the reference is known.
    fn sensitive(&self, reference: &str) -> Option<Sensitive>;
    /// Lines for the model about what happened since the last call:
    /// reloads, downloads, tabs a page opened.
    fn notes(&self) -> Vec<String>;
    /// Resolves once you took over the browser and handed it back, or
    /// once you hand it back when you hold it already.
    fn handed_back(&self) -> PageFuture<'_, ()>;
}

/// [`Pages`] over an Orb's browser.
pub struct PageTools {
    browser: Arc<OrbBrowser>,
    refs: Mutex<RefMap>,
    /// The CDP sessions whose domains are on.
    ready: Mutex<HashSet<String>>,
}

/// One tab's CDP session, for one call.
struct Target {
    tab: TabId,
    session: Arc<Session>,
    id: String,
}

impl PageTools {
    pub fn new(browser: Arc<OrbBrowser>) -> Self {
        Self {
            browser,
            refs: Mutex::new(RefMap::default()),
            ready: Mutex::new(HashSet::new()),
        }
    }

    /// The browser the tools drive.
    pub fn browser(&self) -> &Arc<OrbBrowser> {
        &self.browser
    }

    fn inner(&self) -> &Arc<Inner> {
        &self.browser.inner
    }

    /// The active tab's session, after waiting while you have control.
    async fn active(&self) -> Result<Target, PageError> {
        let session = self.inner().for_orb().await?;
        let tab = (*self.inner().active.borrow()).ok_or(PageError::NoPage)?;
        self.target(session, tab).await
    }

    async fn target(&self, session: Arc<Session>, tab: TabId) -> Result<Target, PageError> {
        let id = self.inner().tab_session(&session, tab).await?;
        let fresh = self.ready.lock().expect("ready").insert(id.clone());
        let target = Target { tab, session, id };
        if fresh {
            for domain in ["Page.enable", "DOM.enable", "Accessibility.enable"] {
                if let Err(error) = self.send(&target, domain, json!({})).await {
                    self.ready.lock().expect("ready").remove(&target.id);
                    return Err(error);
                }
            }
        }
        Ok(target)
    }

    async fn send(&self, target: &Target, method: &str, params: Value) -> Result<Value, PageError> {
        target
            .session
            .cdp
            .call(method, params, Some(&target.id))
            .await
            .map_err(|error| PageError::Browser(BrowserError::cdp(method)(error)))
    }

    /// Runs `expression` in the page and returns its value.
    async fn evaluate(&self, target: &Target, expression: &str) -> Result<Value, PageError> {
        let result = self
            .send(
                target,
                "Runtime.evaluate",
                json!({"expression": expression, "returnByValue": true}),
            )
            .await?;
        Ok(result["result"]["value"].clone())
    }

    /// Calls `function` with the element as `this`.
    async fn call_on(
        &self,
        target: &Target,
        object: &str,
        function: &str,
        arguments: Vec<Value>,
    ) -> Result<Value, PageError> {
        let arguments: Vec<Value> = arguments
            .into_iter()
            .map(|value| json!({"value": value}))
            .collect();
        let result = self
            .send(
                target,
                "Runtime.callFunctionOn",
                json!({
                    "objectId": object,
                    "functionDeclaration": function,
                    "arguments": arguments,
                    "returnByValue": true,
                    "awaitPromise": true,
                }),
            )
            .await?;
        Ok(result["result"]["value"].clone())
    }

    /// The main frame's ID and the loader of its document.
    async fn document(&self, target: &Target) -> Result<(String, String), PageError> {
        let tree = self.send(target, "Page.getFrameTree", json!({})).await?;
        let frame = &tree["frameTree"]["frame"];
        Ok((
            frame["id"].as_str().unwrap_or_default().to_owned(),
            frame["loaderId"].as_str().unwrap_or_default().to_owned(),
        ))
    }

    async fn page_info(&self, target: &Target) -> Result<PageInfo, PageError> {
        let value = self
            .evaluate(
                target,
                "({url: location.href, title: document.title, ready: document.readyState})",
            )
            .await?;
        Ok(PageInfo {
            tab: target.tab,
            url: value["url"].as_str().unwrap_or_default().to_owned(),
            title: value["title"].as_str().unwrap_or_default().to_owned(),
            loading: value["ready"] != "complete",
        })
    }

    /// Waits until the tab's document finished loading: one that isn't
    /// `about:blank` unless `blank` says the tab opened on it.
    async fn wait_loaded(&self, target: &Target, blank: bool) -> Result<PageInfo, PageError> {
        let started = Instant::now();
        loop {
            let info = match self.page_info(target).await {
                Ok(info) => Some(info),
                // A document that swaps out mid-call answers nothing.
                Err(PageError::Browser(BrowserError::Protocol { .. })) => None,
                Err(error) => return Err(error),
            };
            if let Some(info) = info {
                let arrived = blank || info.url != "about:blank";
                if arrived && !info.loading {
                    return Ok(info);
                }
                if started.elapsed() > LOAD_TIMEOUT {
                    return Ok(PageInfo {
                        loading: true,
                        ..info
                    });
                }
            } else if started.elapsed() > LOAD_TIMEOUT {
                return self.page_info(target).await;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Waits until the page stops adding elements, for up to two
    /// seconds, so a page that draws a table after it loads shows it.
    async fn wait_quiet(&self, target: &Target) {
        let started = Instant::now();
        let mut last = None;
        let mut same = 0;
        while started.elapsed() < Duration::from_secs(2) {
            let count = self
                .evaluate(
                    target,
                    "document.readyState === 'complete' ? document.getElementsByTagName('*').length : -1",
                )
                .await
                .ok()
                .and_then(|value| value.as_i64());
            if count.is_some_and(|count| count >= 0) && count == last {
                same += 1;
                if same >= 2 {
                    return;
                }
            } else {
                same = 0;
            }
            last = count;
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    }

    /// Runs `act` on the tab, then waits for what it set off: a page load
    /// that starts within half a second, or a download, which joins the
    /// browser's notes.
    async fn settle<F>(&self, target: &Target, act: F) -> Result<bool, PageError>
    where
        F: Future<Output = Result<(), PageError>>,
    {
        let (frame, before) = self.document(target).await?;
        let session = target.id.clone();
        let mut loads = target.session.cdp.subscribe(move |event| {
            event.session.as_deref() == Some(session.as_str())
                && ((event.method == "Network.requestWillBeSent"
                    && event.params["type"] == "Document"
                    && event.params["frameId"].as_str() == Some(frame.as_str()))
                    || (event.method == "Page.frameNavigated"
                        && event.params["frame"]["parentId"].is_null()))
        });
        let mut events = self.browser.events();
        act.await?;
        let mut navigating = false;
        let mut downloading = 0usize;
        let window = tokio::time::sleep(NAVIGATION_WINDOW);
        tokio::pin!(window);
        loop {
            tokio::select! {
                () = &mut window => break,
                Some(_) = loads.recv() => { navigating = true; break; }
                event = events.recv() => {
                    if let Ok(BrowserEvent::Download(download)) = event
                        && download.state == DownloadState::Started
                    {
                        downloading += 1;
                    }
                }
            }
        }
        if navigating {
            let started = Instant::now();
            while started.elapsed() < LOAD_TIMEOUT {
                match self.document(target).await {
                    Ok((_, now)) if now != before => break,
                    // The tab went: a page that closed itself.
                    Err(PageError::Browser(BrowserError::UnknownTab(_))) => return Ok(true),
                    _ => tokio::time::sleep(Duration::from_millis(100)).await,
                }
            }
            self.wait_loaded(target, true).await?;
        }
        // A download that started finishes into the notes before the call
        // returns, when it's quick.
        let started = Instant::now();
        while downloading > 0 && started.elapsed() < DOWNLOAD_WAIT {
            match tokio::time::timeout(Duration::from_millis(500), events.recv()).await {
                Ok(Ok(BrowserEvent::Download(download))) => match download.state {
                    DownloadState::Started => downloading += 1,
                    DownloadState::Finished { .. } | DownloadState::Cancelled { .. } => {
                        downloading -= 1;
                    }
                },
                Ok(Err(tokio::sync::broadcast::error::RecvError::Closed)) => break,
                _ => {}
            }
        }
        if !navigating {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Ok(navigating)
    }

    /// The element `reference` names, checked: from the active tab's
    /// current document, still there, with the role and name the model
    /// saw. Returns its backend node and a handle to it.
    async fn resolve(
        &self,
        target: &Target,
        reference: &str,
    ) -> Result<(i64, String, snapshot::RefEntry), PageError> {
        let stale = |why: &str| PageError::StaleRef {
            reference: reference.to_owned(),
            why: why.to_owned(),
        };
        let entry = match self.refs.lock().expect("refs").get(reference) {
            Ok(entry) => entry.clone(),
            Err(RefProblem::Unknown) => return Err(PageError::UnknownRef(reference.to_owned())),
            Err(RefProblem::Stale) => return Err(stale("its page changed")),
        };
        if entry.tab != target.tab {
            return Err(stale(&format!(
                "it belongs to {}, not the active tab",
                entry.tab
            )));
        }
        let (_, loader) = self.document(target).await?;
        if loader != entry.loader {
            return Err(stale("its page changed"));
        }
        let resolved = self
            .send(
                target,
                "DOM.resolveNode",
                json!({"backendNodeId": entry.backend, "objectGroup": "noura"}),
            )
            .await
            .map_err(|_| stale("its element is gone"))?;
        let object = resolved["object"]["objectId"]
            .as_str()
            .ok_or_else(|| stale("its element is gone"))?
            .to_owned();
        let connected = self
            .call_on(
                target,
                &object,
                "function() { return this.isConnected; }",
                Vec::new(),
            )
            .await?;
        if connected != Value::Bool(true) {
            return Err(stale("its element is gone"));
        }
        // The element must still be what the model saw, so a page can't
        // swap what a click hits after it was approved.
        let partial = self
            .send(
                target,
                "Accessibility.getPartialAXTree",
                json!({"backendNodeId": entry.backend, "fetchRelatives": false}),
            )
            .await?;
        if let Some((role, name)) = snapshot::first_role_and_name(&partial)
            && (role != entry.role || squash(&name) != squash(&entry.name))
        {
            return Err(stale("its element changed"));
        }
        Ok((entry.backend, object, entry))
    }

    /// The element's tag and attributes now.
    async fn element(&self, target: &Target, backend: i64) -> Result<Element, PageError> {
        let described = self
            .send(
                target,
                "DOM.describeNode",
                json!({"backendNodeId": backend}),
            )
            .await?;
        Ok(Element::of(&described["node"]))
    }

    /// Refuses a sensitive field.
    fn refuse_sensitive(
        reference: Option<&str>,
        entry: Option<&snapshot::RefEntry>,
        element: &Element,
    ) -> Result<(), PageError> {
        if let Some(kind) = element
            .sensitive()
            .or_else(|| entry.and_then(|entry| entry.sensitive))
        {
            return Err(PageError::Sensitive {
                reference: reference.map(str::to_owned),
                kind,
            });
        }
        Ok(())
    }

    /// The point to click the element at, in the viewport, after
    /// scrolling it into view, and a refusal when something else covers
    /// it there.
    async fn point(
        &self,
        target: &Target,
        backend: i64,
        object: &str,
    ) -> Result<(f64, f64), PageError> {
        let _ = self
            .send(
                target,
                "DOM.scrollIntoViewIfNeeded",
                json!({"backendNodeId": backend}),
            )
            .await;
        let quads = self
            .send(
                target,
                "DOM.getContentQuads",
                json!({"backendNodeId": backend}),
            )
            .await
            .map_err(|_| PageError::NotActionable("It isn't shown on the page".into()))?;
        let quad: Vec<f64> = quads["quads"]
            .as_array()
            .and_then(|quads| quads.first())
            .and_then(Value::as_array)
            .map(|points| points.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default();
        if quad.len() < 8 {
            return Err(PageError::NotActionable(
                "It isn't shown on the page".into(),
            ));
        }
        let x = (quad[0] + quad[2] + quad[4] + quad[6]) / 4.0;
        let y = (quad[1] + quad[3] + quad[5] + quad[7]) / 4.0;
        let covered = self
            .call_on(target, object, COVERED_BY, vec![json!(x), json!(y)])
            .await?;
        if let Some(cover) = covered.as_str().filter(|cover| !cover.is_empty()) {
            return Err(PageError::NotActionable(format!(
                "Another element covers it: {cover}"
            )));
        }
        Ok((x, y))
    }

    async fn input(&self, target: &Target, input: Input) -> Result<(), PageError> {
        self.browser.input(target.tab, input).await?;
        Ok(())
    }

    async fn click(&self, target: &Target, x: f64, y: f64) -> Result<(), PageError> {
        let moved = Input::Mouse {
            kind: super::types::MouseKind::Moved,
            x,
            y,
            button: super::types::MouseButton::None,
            clicks: 0,
            modifiers: Modifiers::NONE,
        };
        self.input(target, moved).await?;
        for event in Input::click(x, y) {
            self.input(target, event).await?;
        }
        Ok(())
    }

    async fn key(&self, target: &Target, key: &Key) -> Result<(), PageError> {
        let down = Input::Key {
            kind: if key.text.is_some() {
                KeyKind::Down
            } else {
                KeyKind::RawDown
            },
            key: key.key.clone(),
            code: key.code.clone(),
            text: key.text.clone(),
            key_code: key.key_code,
            modifiers: key.modifiers,
        };
        self.input(target, down).await?;
        let up = Input::Key {
            kind: KeyKind::Up,
            key: key.key.clone(),
            code: key.code.clone(),
            text: None,
            key_code: key.key_code,
            modifiers: key.modifiers,
        };
        self.input(target, up).await
    }

    /// Refuses keys while the focus is in a sensitive field or a frame.
    async fn check_focus(&self, target: &Target) -> Result<(), PageError> {
        let focused = self
            .send(
                target,
                "Runtime.evaluate",
                json!({"expression": DEEP_FOCUS, "returnByValue": false}),
            )
            .await?;
        let Some(object) = focused["result"]["objectId"].as_str() else {
            return Ok(());
        };
        let described = self
            .send(target, "DOM.describeNode", json!({"objectId": object}))
            .await?;
        let element = Element::of(&described["node"]);
        if matches!(element.tag.as_str(), "iframe" | "frame") {
            return Err(PageError::FrameFocused);
        }
        Self::refuse_sensitive(None, None, &element)
    }

    async fn check_site(&self, target: &Target, site: Option<&str>) -> Result<(), PageError> {
        let Some(site) = site else {
            return Ok(());
        };
        let info = self.page_info(target).await?;
        if super::site::site_of(&info.url).as_deref() != Some(site) {
            return Err(PageError::PageChanged { url: info.url });
        }
        Ok(())
    }

    async fn run_action(&self, action: Action, site: Option<String>) -> Result<Acted, PageError> {
        let target = self.active().await?;
        self.check_site(&target, site.as_deref()).await?;
        let mut selected = None;
        let navigated = match &action {
            Action::Click { reference } => {
                let (backend, object, _) = self.resolve(&target, reference).await?;
                let (x, y) = self.point(&target, backend, &object).await?;
                self.settle(&target, self.click(&target, x, y)).await?
            }
            Action::Type {
                reference,
                text,
                submit,
            } => {
                let (backend, object, entry) = self.resolve(&target, reference).await?;
                let element = self.element(&target, backend).await?;
                Self::refuse_sensitive(Some(reference), Some(&entry), &element)?;
                let editable = matches!(element.tag.as_str(), "input" | "textarea")
                    || element.attributes.contains_key("contenteditable")
                    || matches!(
                        entry.role.as_str(),
                        "textbox" | "searchbox" | "combobox" | "spinbutton"
                    );
                if !editable {
                    return Err(PageError::NotActionable(format!(
                        "{reference} is a {} and takes no text",
                        entry.role
                    )));
                }
                let _ = self
                    .send(
                        &target,
                        "DOM.scrollIntoViewIfNeeded",
                        json!({"backendNodeId": backend}),
                    )
                    .await;
                self.send(&target, "DOM.focus", json!({"backendNodeId": backend}))
                    .await
                    .map_err(|_| PageError::NotActionable("It can't take the focus".into()))?;
                let focused = self
                    .call_on(&target, &object, SELECT_ALL, Vec::new())
                    .await?;
                if focused != Value::Bool(true) {
                    return Err(PageError::NotActionable(
                        "The page moved the focus elsewhere".into(),
                    ));
                }
                if text.is_empty() {
                    self.key(&target, &Key::parse("Delete").expect("a known key"))
                        .await?;
                } else {
                    self.input(&target, Input::Text(text.clone())).await?;
                }
                if *submit {
                    let enter = Key::parse("Enter").expect("a known key");
                    self.settle(&target, self.key(&target, &enter)).await?
                } else {
                    false
                }
            }
            Action::Select { reference, value } => {
                let (backend, object, entry) = self.resolve(&target, reference).await?;
                let element = self.element(&target, backend).await?;
                Self::refuse_sensitive(Some(reference), Some(&entry), &element)?;
                if element.tag != "select" {
                    return Err(PageError::NotActionable(format!(
                        "{reference} isn't a list. Click it, then click the option"
                    )));
                }
                let outcome = Mutex::new(Value::Null);
                let navigated = self
                    .settle(&target, async {
                        let answer = self
                            .call_on(&target, &object, SELECT_OPTION, vec![json!(value)])
                            .await?;
                        *outcome.lock().expect("outcome") = answer;
                        Ok(())
                    })
                    .await?;
                let outcome = outcome.into_inner().expect("outcome");
                if let Some(label) = outcome["selected"].as_str() {
                    selected = Some(label.to_owned());
                } else if outcome["error"] == "disabled" {
                    return Err(PageError::NotActionable(format!(
                        "The option {value} is turned off"
                    )));
                } else {
                    return Err(PageError::NoOption {
                        value: value.clone(),
                        options: outcome["options"]
                            .as_array()
                            .map(|options| {
                                options
                                    .iter()
                                    .filter_map(|option| option.as_str().map(str::to_owned))
                                    .collect()
                            })
                            .unwrap_or_default(),
                    });
                }
                navigated
            }
            Action::Press { key } => {
                let parsed = Key::parse(key).ok_or_else(|| PageError::InvalidKey(key.clone()))?;
                self.check_focus(&target).await?;
                self.settle(&target, self.key(&target, &parsed)).await?
            }
            Action::Scroll {
                direction,
                reference,
            } => {
                let viewport = self
                    .evaluate(&target, "({w: innerWidth, h: innerHeight})")
                    .await?;
                let width = viewport["w"].as_f64().unwrap_or(1280.0);
                let height = viewport["h"].as_f64().unwrap_or(800.0);
                let (x, y) = match reference {
                    Some(reference) => {
                        let (backend, _, _) = self.resolve(&target, reference).await?;
                        let quads = self
                            .send(
                                &target,
                                "DOM.getContentQuads",
                                json!({"backendNodeId": backend}),
                            )
                            .await
                            .map_err(|_| {
                                PageError::NotActionable("It isn't shown on the page".into())
                            })?;
                        let quad: Vec<f64> = quads["quads"][0]
                            .as_array()
                            .map(|points| points.iter().filter_map(Value::as_f64).collect())
                            .unwrap_or_default();
                        if quad.len() < 8 {
                            return Err(PageError::NotActionable(
                                "It isn't shown on the page".into(),
                            ));
                        }
                        (
                            ((quad[0] + quad[4]) / 2.0).clamp(1.0, width - 1.0),
                            ((quad[1] + quad[5]) / 2.0).clamp(1.0, height - 1.0),
                        )
                    }
                    None => (width / 2.0, height / 2.0),
                };
                let (delta_x, delta_y) = match direction {
                    Direction::Up => (0.0, -height * 0.8),
                    Direction::Down => (0.0, height * 0.8),
                    Direction::Left => (-width * 0.8, 0.0),
                    Direction::Right => (width * 0.8, 0.0),
                };
                self.input(
                    &target,
                    Input::Wheel {
                        x,
                        y,
                        delta_x,
                        delta_y,
                        modifiers: Modifiers::NONE,
                    },
                )
                .await?;
                tokio::time::sleep(Duration::from_millis(300)).await;
                false
            }
            Action::Back => {
                let history = self
                    .send(&target, "Page.getNavigationHistory", json!({}))
                    .await?;
                let current = history["currentIndex"].as_i64().unwrap_or(0);
                if current <= 0 {
                    return Err(PageError::NoHistory);
                }
                let entry = history["entries"][(current - 1) as usize]["id"].clone();
                self.settle(&target, async {
                    self.send(
                        &target,
                        "Page.navigateToHistoryEntry",
                        json!({"entryId": entry}),
                    )
                    .await
                    .map(|_| ())
                })
                .await?;
                true
            }
            Action::Upload { reference, files } => {
                let (backend, _, _) = self.resolve(&target, reference).await?;
                let element = self.element(&target, backend).await?;
                let file_field = element.tag == "input"
                    && element
                        .attributes
                        .get("type")
                        .is_some_and(|kind| kind.eq_ignore_ascii_case("file"));
                if !file_field {
                    return Err(PageError::NotActionable(format!(
                        "{reference} isn't a file field"
                    )));
                }
                let files: Vec<String> = files
                    .iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect();
                self.settle(&target, async {
                    self.browser
                        .call(
                            target.tab,
                            "DOM.setFileInputFiles",
                            json!({"files": files, "backendNodeId": backend}),
                        )
                        .await
                        .map(|_| ())
                        .map_err(PageError::from)
                })
                .await?
            }
        };
        // The action may have closed the tab, or opened another that
        // became active.
        let page = match self.active().await {
            Ok(now) => self.page_info(&now).await?,
            Err(error) => return Err(error),
        };
        Ok(Acted {
            page,
            navigated,
            selected,
        })
    }

    async fn take_snapshot(&self, options: SnapshotOptions) -> Result<Snapshot, PageError> {
        let target = self.active().await?;
        self.wait_loaded(&target, true).await?;
        self.wait_quiet(&target).await;
        let (_, loader) = self.document(&target).await?;
        let tree = self
            .send(&target, "Accessibility.getFullAXTree", json!({}))
            .await?;
        let document = self
            .send(
                &target,
                "DOM.getDocument",
                json!({"depth": -1, "pierce": true}),
            )
            .await?;
        let clickables = self.clickables(&target).await;
        let (_, after) = self.document(&target).await?;
        if after != loader {
            return Err(PageError::Changing);
        }
        let nodes = snapshot::ax_nodes(&tree);
        let elements = snapshot::elements(&document);
        let page = self.page_info(&target).await?;
        let rendered = {
            let mut refs = self.refs.lock().expect("refs");
            snapshot::render(
                &nodes,
                &elements,
                &clickables,
                &mut refs,
                target.tab,
                &loader,
                options,
            )
        };
        Ok(Snapshot {
            page,
            text: rendered.text,
            refs: rendered.refs,
            left_out: rendered.left_out,
        })
    }

    /// The elements a page made clickable without a role, by backend node.
    async fn clickables(&self, target: &Target) -> Vec<Clickable> {
        let scanned = self
            .send(
                target,
                "Runtime.evaluate",
                json!({
                    "expression": snapshot::CLICKABLE_SCAN,
                    "returnByValue": false,
                    "objectGroup": "noura-scan",
                }),
            )
            .await;
        let found = async {
            let result = scanned.ok()?;
            let object = result["result"]["objectId"].as_str()?.to_owned();
            let infos = self
                .call_on(
                    target,
                    &object,
                    "function() { return this.infos; }",
                    Vec::new(),
                )
                .await
                .ok()?;
            let infos = infos.as_array()?.clone();
            if infos.is_empty() {
                return Some(Vec::new());
            }
            let list = self
                .send(
                    target,
                    "Runtime.callFunctionOn",
                    json!({
                        "objectId": object,
                        "functionDeclaration": "function() { return this.els; }",
                        "returnByValue": false,
                    }),
                )
                .await
                .ok()?;
            let list = list["result"]["objectId"].as_str()?.to_owned();
            let properties = self
                .send(
                    target,
                    "Runtime.getProperties",
                    json!({"objectId": list, "ownProperties": true}),
                )
                .await
                .ok()?;
            let mut objects: Vec<(usize, String)> = properties["result"]
                .as_array()?
                .iter()
                .filter_map(|entry| {
                    let index = entry["name"].as_str()?.parse::<usize>().ok()?;
                    Some((index, entry["value"]["objectId"].as_str()?.to_owned()))
                })
                .collect();
            objects.sort_by_key(|(index, _)| *index);
            let mut found = Vec::new();
            let mut tasks = tokio::task::JoinSet::new();
            for (index, object) in objects {
                let cdp = target.session.cdp.clone();
                let session = target.id.clone();
                tasks.spawn(async move {
                    let described = cdp
                        .call(
                            "DOM.describeNode",
                            json!({"objectId": object}),
                            Some(&session),
                        )
                        .await
                        .ok()?;
                    Some((index, described["node"]["backendNodeId"].as_i64()?))
                });
            }
            while let Some(done) = tasks.join_next().await {
                if let Ok(Some((index, backend))) = done
                    && let Some(info) = infos.get(index)
                {
                    found.push(Clickable {
                        backend,
                        kind: info["kind"].as_str().unwrap_or("clickable").to_owned(),
                        text: info["text"].as_str().unwrap_or_default().to_owned(),
                    });
                }
            }
            Some(found)
        }
        .await
        .unwrap_or_default();
        let _ = self
            .send(
                target,
                "Runtime.releaseObjectGroup",
                json!({"objectGroup": "noura-scan"}),
            )
            .await;
        found
    }

    async fn take_screenshot(&self, reference: Option<String>) -> Result<Vec<u8>, PageError> {
        let target = self.active().await?;
        self.wait_loaded(&target, true).await?;
        let crop =
            match &reference {
                Some(reference) => {
                    let (backend, object, _) = self.resolve(&target, reference).await?;
                    let _ = self
                        .send(
                            &target,
                            "DOM.scrollIntoViewIfNeeded",
                            json!({"backendNodeId": backend}),
                        )
                        .await;
                    let _ = object;
                    Some(self.box_of(&target, backend).await.ok_or_else(|| {
                        PageError::NotActionable("It isn't shown on the page".into())
                    })?)
                }
                None => None,
            };
        // Every box to black out: sensitive fields, and frames from other
        // sites, whose fields Noura can't read.
        let document = self
            .send(
                &target,
                "DOM.getDocument",
                json!({"depth": -1, "pierce": true}),
            )
            .await?;
        let page = self.page_info(&target).await?;
        let site = super::site::site_of(&page.url);
        let hidden: Vec<i64> = snapshot::elements(&document)
            .into_iter()
            .filter(|(_, element)| {
                element.sensitive().is_some()
                    || (matches!(
                        element.tag.as_str(),
                        "iframe" | "frame" | "embed" | "object"
                    ) && foreign_frame(element, site.as_deref()))
            })
            .map(|(backend, _)| backend)
            .collect();
        let mut boxes = Vec::new();
        for backend in hidden {
            if let Some(found) = self.box_of(&target, backend).await {
                boxes.push(found);
            }
        }
        let metrics = self
            .send(&target, "Page.getLayoutMetrics", json!({}))
            .await?;
        let css_width = metrics["cssVisualViewport"]["clientWidth"]
            .as_f64()
            .unwrap_or(1280.0);
        let shot = self
            .send(
                &target,
                "Page.captureScreenshot",
                json!({"format": "png", "fromSurface": true}),
            )
            .await?;
        let png = base64::engine::general_purpose::STANDARD
            .decode(shot["data"].as_str().unwrap_or_default())
            .map_err(|_| PageError::NotActionable("The screenshot didn't decode".into()))?;
        mask(&png, css_width, &boxes, crop)
            .map_err(|why| PageError::NotActionable(format!("The screenshot failed: {why}")))
    }

    /// An element's border box in the viewport, in CSS pixels.
    async fn box_of(&self, target: &Target, backend: i64) -> Option<Rect> {
        let model = self
            .send(target, "DOM.getBoxModel", json!({"backendNodeId": backend}))
            .await
            .ok()?;
        let quad: Vec<f64> = model["model"]["border"]
            .as_array()?
            .iter()
            .filter_map(Value::as_f64)
            .collect();
        if quad.len() < 8 {
            return None;
        }
        let xs = [quad[0], quad[2], quad[4], quad[6]];
        let ys = [quad[1], quad[3], quad[5], quad[7]];
        let left = xs.iter().copied().fold(f64::INFINITY, f64::min);
        let right = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let top = ys.iter().copied().fold(f64::INFINITY, f64::min);
        let bottom = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Some(Rect {
            left,
            top,
            right,
            bottom,
        })
    }

    async fn open_page(&self, url: &str, new_tab: bool) -> Result<PageInfo, PageError> {
        let session = self.inner().for_orb().await?;
        let active = *self.inner().active.borrow();
        let tab = match active {
            Some(tab) if !new_tab => {
                self.browser.navigate(tab, url).await?;
                tab
            }
            _ => self.browser.open_tab(url).await?,
        };
        let target = self.target(session, tab).await?;
        let blank = url.trim() == "about:blank";
        self.wait_loaded(&target, blank).await
    }
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a frame's address is on another site than the page's.
fn foreign_frame(element: &Element, site: Option<&str>) -> bool {
    let source = element
        .attributes
        .get("src")
        .or_else(|| element.attributes.get("data"))
        .map(String::as_str)
        .unwrap_or_default();
    if source.is_empty() || source.starts_with("about:") {
        return false;
    }
    if !source.contains("://") {
        // Relative: the page's own site.
        return false;
    }
    super::site::site_of(source).as_deref() != site
}

impl Pages for PageTools {
    fn open(&self, url: &str, new_tab: bool) -> PageFuture<'_, PageInfo> {
        let url = url.to_owned();
        Box::pin(async move { self.open_page(&url, new_tab).await })
    }

    fn snapshot(&self, options: SnapshotOptions) -> PageFuture<'_, Snapshot> {
        Box::pin(self.take_snapshot(options))
    }

    fn act(&self, action: Action, site: Option<String>) -> PageFuture<'_, Acted> {
        Box::pin(self.run_action(action, site))
    }

    fn tabs(&self) -> PageFuture<'_, Vec<TabInfo>> {
        Box::pin(async move {
            Ok(self
                .browser
                .tabs()
                .await?
                .into_iter()
                .map(|tab| TabInfo {
                    tab: tab.id,
                    url: tab.url,
                    title: tab.title,
                    active: tab.active,
                })
                .collect())
        })
    }

    fn switch_tab(&self, tab: TabId) -> PageFuture<'_, PageInfo> {
        Box::pin(async move {
            self.browser.switch_tab(tab).await?;
            let target = self.active().await?;
            self.page_info(&target).await
        })
    }

    fn close_tab(&self, tab: TabId) -> PageFuture<'_, Vec<TabInfo>> {
        Box::pin(async move {
            self.browser.close_tab(tab).await?;
            self.refs.lock().expect("refs").forget_tab(tab);
            self.tabs().await
        })
    }

    fn screenshot(&self, reference: Option<String>) -> PageFuture<'_, Vec<u8>> {
        Box::pin(self.take_screenshot(reference))
    }

    fn current(&self) -> PageFuture<'_, Option<PageInfo>> {
        Box::pin(async move {
            let tabs = self.browser.tabs().await?;
            Ok(tabs.into_iter().find(|tab| tab.active).map(|tab| PageInfo {
                tab: tab.id,
                url: tab.url,
                title: tab.title,
                loading: false,
            }))
        })
    }

    fn sensitive(&self, reference: &str) -> Option<Sensitive> {
        self.refs
            .lock()
            .expect("refs")
            .get(reference)
            .ok()
            .and_then(|entry| entry.sensitive)
    }

    fn notes(&self) -> Vec<String> {
        self.browser
            .take_notes()
            .iter()
            .map(super::types::Note::text)
            .collect()
    }

    fn handed_back(&self) -> PageFuture<'_, ()> {
        Box::pin(async move {
            let mut control = self.inner().control.subscribe();
            let _ = control.wait_for(|control| *control == Control::You).await;
            let _ = control.wait_for(|control| *control == Control::Orb).await;
            Ok(())
        })
    }
}

// ---- Keys ----------------------------------------------------------------

struct Key {
    key: String,
    code: String,
    text: Option<String>,
    key_code: u32,
    modifiers: Modifiers,
}

impl Key {
    /// `Enter`, `a`, `Shift+Tab`, `Control+A` and the like.
    fn parse(name: &str) -> Option<Self> {
        let mut parts: Vec<&str> = name.split('+').map(str::trim).collect();
        if name.ends_with("++") || name == "+" {
            // `Control++` presses plus.
            parts.retain(|part| !part.is_empty());
            parts.push("+");
        }
        let last = parts.pop()?;
        let mut modifiers = 0u8;
        for part in parts {
            modifiers |= match part.to_ascii_lowercase().as_str() {
                "alt" | "option" => Modifiers::ALT.0,
                "control" | "ctrl" => Modifiers::CTRL.0,
                "meta" | "command" | "cmd" => Modifiers::META.0,
                "shift" => Modifiers::SHIFT.0,
                _ => return None,
            };
        }
        let named: &[(&str, &str, u32, Option<&str>)] = &[
            ("Enter", "Enter", 13, Some("\r")),
            ("Tab", "Tab", 9, None),
            ("Escape", "Escape", 27, None),
            ("Backspace", "Backspace", 8, None),
            ("Delete", "Delete", 46, None),
            ("ArrowUp", "ArrowUp", 38, None),
            ("ArrowDown", "ArrowDown", 40, None),
            ("ArrowLeft", "ArrowLeft", 37, None),
            ("ArrowRight", "ArrowRight", 39, None),
            ("Home", "Home", 36, None),
            ("End", "End", 35, None),
            ("PageUp", "PageUp", 33, None),
            ("PageDown", "PageDown", 34, None),
            (" ", "Space", 32, Some(" ")),
        ];
        let wanted = match last.to_ascii_lowercase().as_str() {
            "esc" => "Escape".to_owned(),
            "space" => " ".to_owned(),
            "return" => "Enter".to_owned(),
            "up" => "ArrowUp".to_owned(),
            "down" => "ArrowDown".to_owned(),
            "left" => "ArrowLeft".to_owned(),
            "right" => "ArrowRight".to_owned(),
            _ => last.to_owned(),
        };
        let has_command =
            modifiers & (Modifiers::CTRL.0 | Modifiers::META.0 | Modifiers::ALT.0) != 0;
        if let Some((key, code, key_code, text)) = named
            .iter()
            .find(|(key, ..)| key.eq_ignore_ascii_case(&wanted))
        {
            return Some(Self {
                key: (*key).to_owned(),
                code: (*code).to_owned(),
                text: text.filter(|_| !has_command).map(str::to_owned),
                key_code: *key_code,
                modifiers: Modifiers(modifiers),
            });
        }
        let mut chars = wanted.chars();
        let ch = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        let (code, key_code) = if ch.is_ascii_alphabetic() {
            (
                format!("Key{}", ch.to_ascii_uppercase()),
                ch.to_ascii_uppercase() as u32,
            )
        } else if ch.is_ascii_digit() {
            (format!("Digit{ch}"), ch as u32)
        } else {
            (String::new(), 0)
        };
        Some(Self {
            key: ch.to_string(),
            code,
            text: (!has_command).then(|| ch.to_string()),
            key_code,
            modifiers: Modifiers(modifiers),
        })
    }
}

// ---- Page scripts --------------------------------------------------------

/// What covers the element at the point, as `tag "text"`, or an empty
/// string when the point reaches the element.
const COVERED_BY: &str = r#"function(x, y) {
    var hit = document.elementFromPoint(x, y);
    while (hit && hit.shadowRoot) {
        var inner = hit.shadowRoot.elementFromPoint(x, y);
        if (!inner || inner === hit) break;
        hit = inner;
    }
    if (!hit) return 'nothing at that point';
    if (hit === this || this.contains(hit)) return '';
    var root = this.getRootNode && this.getRootNode();
    if (root && root.host && (hit === root.host || hit.contains(root.host))) return '';
    if (this.labels) {
        for (var i = 0; i < this.labels.length; i++) {
            if (this.labels[i] === hit || this.labels[i].contains(hit)) return '';
        }
    }
    var text = (hit.innerText || hit.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 60);
    return hit.tagName.toLowerCase() + (text ? ' "' + text + '"' : '');
}"#;

/// Selects what a field holds, so typed text replaces it, and says
/// whether the field has the focus.
const SELECT_ALL: &str = r#"function() {
    var active = document.activeElement;
    while (active && active.shadowRoot && active.shadowRoot.activeElement) {
        active = active.shadowRoot.activeElement;
    }
    if (active !== this) return false;
    if (typeof this.select === 'function') {
        this.select();
    } else {
        var range = document.createRange();
        range.selectNodeContents(this);
        var selection = getSelection();
        selection.removeAllRanges();
        selection.addRange(range);
    }
    return true;
}"#;

/// Picks the option whose value or label is the argument.
const SELECT_OPTION: &str = r#"function(value) {
    var options = Array.prototype.slice.call(this.options);
    var wanted = String(value).trim();
    var option = options.find(function(o) { return o.value === wanted; })
        || options.find(function(o) { return o.label.trim() === wanted; })
        || options.find(function(o) { return o.label.trim().toLowerCase() === wanted.toLowerCase(); });
    if (!option) {
        return { error: 'no_option', options: options.slice(0, 40).map(function(o) { return o.label.trim(); }) };
    }
    if (option.disabled) return { error: 'disabled' };
    this.value = option.value;
    option.selected = true;
    this.dispatchEvent(new Event('input', { bubbles: true }));
    this.dispatchEvent(new Event('change', { bubbles: true }));
    return { selected: option.label.trim() };
}"#;

/// The element with the keyboard focus, through shadow roots.
const DEEP_FOCUS: &str = r#"(function() {
    var active = document.activeElement;
    while (active && active.shadowRoot && active.shadowRoot.activeElement) {
        active = active.shadowRoot.activeElement;
    }
    return active === document.body ? null : active;
})()"#;

// ---- Screenshots ---------------------------------------------------------

/// A box in the viewport, in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// `png` with each box painted black, cut to `crop` when given. Boxes and
/// the crop are in CSS pixels of a viewport `css_width` wide.
pub(crate) fn mask(
    png_bytes: &[u8],
    css_width: f64,
    boxes: &[Rect],
    crop: Option<Rect>,
) -> Result<Vec<u8>, String> {
    let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "the image is too large".to_owned())?;
    let mut pixels = vec![0u8; size];
    let info = reader
        .next_frame(&mut pixels)
        .map_err(|error| error.to_string())?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err("an unexpected bit depth".to_owned());
    }
    let channels = info.color_type.samples();
    let (width, height) = (info.width as usize, info.height as usize);
    let stride = info.line_size;
    let scale = if css_width > 0.0 {
        width as f64 / css_width
    } else {
        1.0
    };
    let to_pixels = |rect: &Rect| {
        let left = ((rect.left * scale).floor().max(0.0) as usize).min(width);
        let right = ((rect.right * scale).ceil().max(0.0) as usize).min(width);
        let top = ((rect.top * scale).floor().max(0.0) as usize).min(height);
        let bottom = ((rect.bottom * scale).ceil().max(0.0) as usize).min(height);
        (left, top, right, bottom)
    };
    for rect in boxes {
        let (left, top, right, bottom) = to_pixels(rect);
        for row in top..bottom {
            for column in left..right {
                let at = row * stride + column * channels;
                for channel in 0..channels {
                    // Alpha stays opaque.
                    pixels[at + channel] = if channel == 3 { 255 } else { 0 };
                }
            }
        }
    }
    let (left, top, right, bottom) = match crop {
        Some(rect) => to_pixels(&rect),
        None => (0, 0, width, height),
    };
    let (out_width, out_height) = (right.saturating_sub(left), bottom.saturating_sub(top));
    if out_width == 0 || out_height == 0 {
        return Err("the element has no size".to_owned());
    }
    let mut out = Vec::with_capacity(out_width * out_height * channels);
    for row in top..bottom {
        let start = row * stride + left * channels;
        out.extend_from_slice(&pixels[start..start + out_width * channels]);
    }
    let mut encoded = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut encoded, out_width as u32, out_height as u32);
        encoder.set_color(info.color_type);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
        writer
            .write_image_data(&out)
            .map_err(|error| error.to_string())?;
    }
    Ok(encoded)
}

/// Every sensitive field a document holds, by backend node, for tests.
#[cfg(test)]
pub(crate) fn sensitive_fields(document: &Value) -> std::collections::HashMap<i64, Sensitive> {
    snapshot::elements(document)
        .into_iter()
        .filter_map(|(backend, element)| Some((backend, element.sensitive()?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white_png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![255u8; (width * height * 4) as usize])
            .unwrap();
        drop(writer);
        bytes
    }

    fn pixels(png_bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(png_bytes))
            .read_info()
            .unwrap();
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buffer).unwrap();
        (info.width, info.height, buffer)
    }

    #[test]
    fn masks_black_out_boxes_at_the_device_scale() {
        // A 20-pixel-wide image of a 10-CSS-pixel viewport: scale 2.
        let shot = white_png(20, 20);
        let boxes = [Rect {
            left: 2.0,
            top: 2.0,
            right: 4.0,
            bottom: 4.0,
        }];
        let (width, _, data) = pixels(&mask(&shot, 10.0, &boxes, None).unwrap());
        let at = |x: usize, y: usize| data[(y * width as usize + x) * 4];
        assert_eq!(at(4, 4), 0);
        assert_eq!(at(7, 7), 0);
        assert_eq!(at(8, 8), 255);
        assert_eq!(at(3, 3), 255);
        let cropped = mask(
            &shot,
            10.0,
            &boxes,
            Some(Rect {
                left: 1.0,
                top: 1.0,
                right: 6.0,
                bottom: 6.0,
            }),
        )
        .unwrap();
        let (width, height, data) = pixels(&cropped);
        assert_eq!((width, height), (10, 10));
        assert_eq!(data[(2 * 10 + 2) * 4], 0);
        assert_eq!(data[0], 255);
    }

    #[test]
    fn keys_parse_names_characters_and_combinations() {
        let enter = Key::parse("Enter").unwrap();
        assert_eq!((enter.key.as_str(), enter.key_code), ("Enter", 13));
        assert_eq!(enter.text.as_deref(), Some("\r"));
        let select_all = Key::parse("Control+A").unwrap();
        assert_eq!(select_all.modifiers, Modifiers::CTRL);
        assert_eq!(select_all.text, None);
        assert_eq!(select_all.code, "KeyA");
        let back_tab = Key::parse("Shift+Tab").unwrap();
        assert_eq!(back_tab.modifiers, Modifiers::SHIFT);
        assert_eq!(Key::parse("x").unwrap().text.as_deref(), Some("x"));
        assert!(Key::parse("Hyper+Q").is_none());
        assert!(Key::parse("Enterprise").is_none());
    }

    #[test]
    fn frames_from_other_sites_count_as_foreign() {
        let frame = |src: &str| Element {
            tag: "iframe".into(),
            attributes: [("src".to_owned(), src.to_owned())].into_iter().collect(),
        };
        assert!(foreign_frame(
            &frame("https://js.stripe.com/v3/"),
            Some("shop.example")
        ));
        assert!(!foreign_frame(
            &frame("https://cdn.shop.example/x"),
            Some("shop.example")
        ));
        assert!(!foreign_frame(&frame("/embed"), Some("shop.example")));
        assert!(!foreign_frame(&frame(""), Some("shop.example")));
    }

    #[test]
    fn documents_list_their_sensitive_fields() {
        let document = json!({"root": {"nodeType": 9, "backendNodeId": 1, "children": [
            {"nodeType": 1, "localName": "input", "backendNodeId": 2,
             "attributes": ["type", "password", "name", "pw"]},
            {"nodeType": 1, "localName": "input", "backendNodeId": 3,
             "attributes": ["autocomplete", "cc-csc"]},
            {"nodeType": 1, "localName": "input", "backendNodeId": 4,
             "attributes": ["name", "q"]},
        ]}});
        let found = sensitive_fields(&document);
        assert_eq!(found.get(&2), Some(&Sensitive::Password));
        assert_eq!(found.get(&3), Some(&Sensitive::Card));
        assert_eq!(found.get(&4), None);
    }
}
