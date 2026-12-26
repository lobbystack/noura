//! Each workspace's view state on this device: the windows open on it,
//! with each window's tabs, active tab and open folders, and the rail's
//! order. It lives in the app data folder, never in the workspace.

use std::{
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, channel},
    thread::JoinHandle,
};

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::store::JsonStore;

/// The view state format this version writes.
const VERSION: u64 = 2;

/// Where a new note is created when no folder is chosen explicitly.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum NewNoteLocation {
    #[default]
    CurrentFolder,
    WorkspaceRoot,
    Folder(String),
}

impl NewNoteLocation {
    fn key(&self) -> String {
        match self {
            Self::CurrentFolder => "current".to_owned(),
            Self::WorkspaceRoot => "root".to_owned(),
            Self::Folder(path) => format!("folder:{path}"),
        }
    }

    fn from_value(value: &Value) -> Self {
        match value.as_str() {
            Some("root") => Self::WorkspaceRoot,
            Some(raw) => match raw.strip_prefix("folder:") {
                Some(path) if !path.is_empty() => Self::Folder(path.to_owned()),
                _ => Self::CurrentFolder,
            },
            None => Self::CurrentFolder,
        }
    }
}

/// A workspace's saved view state: its windows, in the order they opened,
/// and the rail order and UI choices they share. Anything Noura can't read
/// comes back empty, and windows and tabs it can't read drop out one by one:
/// view state is a convenience, never workspace data.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "Saved", into = "Saved")]
pub(crate) struct StoredView {
    pub(crate) windows: Vec<StoredWindow>,
    /// The rail's page IDs in the order you gave them. Empty until you
    /// move a page.
    pub(crate) rail_order: Vec<String>,
    /// Page IDs hidden from the rail.
    pub(crate) hidden_rail_pages: Vec<String>,
    /// Command IDs hidden from the sidebar's New menu.
    pub(crate) hidden_new_actions: Vec<String>,
    /// Where new notes go when no folder is passed explicitly.
    pub(crate) new_note_location: NewNoteLocation,
}

/// One window's saved view state.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct StoredWindow {
    pub(crate) tabs: Vec<StoredTab>,
    /// The index of the active tab in `tabs`.
    pub(crate) active: Option<usize>,
    /// The file tree's open folders.
    pub(crate) expanded_folders: Vec<String>,
    /// The tabs you closed, the last one last, for Reopen closed tab.
    pub(crate) closed_tabs: Vec<StoredClosedTab>,
    /// The right side panel, or `None` in a view saved before windows
    /// remembered it.
    pub(crate) side_panel: Option<StoredSidePanel>,
}

/// A window's right side panel.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct StoredSidePanel {
    pub(crate) shown: bool,
    pub(crate) tabs: Vec<StoredTab>,
    /// The index of the active tab in `tabs`.
    pub(crate) active: Option<usize>,
}

/// One saved tab: a file by workspace-relative path, or a rail page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StoredTab {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) file: Option<String>,
    /// The stable ID of the managed object the file held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) object_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) page: Option<String>,
    #[serde(default)]
    pub(crate) preview: bool,
    /// Where a PDF tab was in its PDF. A value Noura can't read drops
    /// only itself, and the tab opens at the PDF's start.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient"
    )]
    pub(crate) pdf: Option<StoredPdfPlace>,
}

impl StoredTab {
    /// A saved tab for the rail page `page_id`.
    pub(crate) fn page(page_id: &str, preview: bool) -> Self {
        Self {
            file: None,
            object_id: None,
            page: Some(page_id.to_owned()),
            preview,
            pdf: None,
        }
    }
}

/// Where a PDF tab was: the page at the top of its view, from 1, how far
/// down that page the view's top was, in the page's own points, and its
/// zoom as a scale of the page's own size, or none for Fit width.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StoredPdfPlace {
    pub(crate) page: usize,
    #[serde(default)]
    pub(crate) down: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) zoom: Option<f32>,
}

/// The value at hand as a `T`, or `None` when it isn't one.
fn lenient<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// A tab you closed, and its place among the tabs when it closed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoredClosedTab {
    #[serde(flatten)]
    pub(crate) tab: StoredTab,
    pub(crate) index: usize,
}

/// The file's shape, read field by field so one bad value drops only
/// itself.
#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Saved {
    version: Value,
    windows: Vec<Value>,
    rail_order: Vec<Value>,
    hidden_rail_pages: Vec<Value>,
    hidden_new_actions: Vec<Value>,
    new_note_location: Value,
}

/// One window's shape in the file.
#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct SavedWindow {
    tabs: Vec<Value>,
    active: Value,
    expanded_folders: Vec<Value>,
    closed_tabs: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "lenient")]
    side_panel: Option<SavedSidePanel>,
}

/// A window's side panel in the file.
#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct SavedSidePanel {
    shown: bool,
    tabs: Vec<Value>,
    active: Value,
}

impl From<Saved> for StoredView {
    fn from(saved: Saved) -> Self {
        if saved.version.as_u64() != Some(VERSION) {
            tracing::warn!("a workspace's view state has an unknown version");
            return Self::default();
        }
        Self {
            // A window Noura can't read drops out as if closed.
            windows: saved
                .windows
                .into_iter()
                .filter_map(|window| serde_json::from_value::<SavedWindow>(window).ok())
                .map(StoredWindow::from)
                .collect(),
            rail_order: strings(saved.rail_order),
            hidden_rail_pages: strings(saved.hidden_rail_pages),
            hidden_new_actions: strings(saved.hidden_new_actions),
            new_note_location: NewNoteLocation::from_value(&saved.new_note_location),
        }
    }
}

impl From<SavedWindow> for StoredWindow {
    fn from(saved: SavedWindow) -> Self {
        let (tabs, active) = readable_tabs(saved.tabs, &saved.active);
        Self {
            tabs,
            active,
            expanded_folders: strings(saved.expanded_folders),
            // A closed tab Noura can't read drops out of the list.
            closed_tabs: saved
                .closed_tabs
                .into_iter()
                .filter_map(|tab| serde_json::from_value(tab).ok())
                .collect(),
            side_panel: saved.side_panel.map(|panel| {
                let was_empty = panel.tabs.is_empty();
                let (tabs, active) = readable_tabs(panel.tabs, &panel.active);
                StoredSidePanel {
                    // A panel that lost every tab stays closed.
                    shown: panel.shown && (was_empty || !tabs.is_empty()),
                    tabs,
                    active,
                }
            }),
        }
    }
}

/// The saved tabs Noura can read, and the index of the active one among
/// them. The others drop out as if closed.
fn readable_tabs(tabs: Vec<Value>, active: &Value) -> (Vec<StoredTab>, Option<usize>) {
    let tabs: Vec<Option<StoredTab>> = tabs
        .into_iter()
        .map(|tab| serde_json::from_value(tab).ok())
        .collect();
    let kept: Vec<bool> = tabs.iter().map(Option::is_some).collect();
    let active = active
        .as_u64()
        .and_then(|active| usize::try_from(active).ok())
        .and_then(|active| crate::tabs::takes_place(&kept, active));
    (tabs.into_iter().flatten().collect(), active)
}

impl From<StoredView> for Saved {
    fn from(view: StoredView) -> Self {
        Self {
            version: VERSION.into(),
            windows: view
                .windows
                .into_iter()
                .map(SavedWindow::from)
                .filter_map(|window| serde_json::to_value(window).ok())
                .collect(),
            rail_order: values(view.rail_order),
            hidden_rail_pages: values(view.hidden_rail_pages),
            hidden_new_actions: values(view.hidden_new_actions),
            new_note_location: view.new_note_location.key().into(),
        }
    }
}

impl From<StoredWindow> for SavedWindow {
    fn from(window: StoredWindow) -> Self {
        Self {
            tabs: tab_values(window.tabs),
            active: window.active.map_or(Value::Null, Into::into),
            expanded_folders: values(window.expanded_folders),
            closed_tabs: window
                .closed_tabs
                .into_iter()
                .filter_map(|tab| serde_json::to_value(tab).ok())
                .collect(),
            side_panel: window.side_panel.map(|panel| SavedSidePanel {
                shown: panel.shown,
                tabs: tab_values(panel.tabs),
                active: panel.active.map_or(Value::Null, Into::into),
            }),
        }
    }
}

fn tab_values(tabs: Vec<StoredTab>) -> Vec<Value> {
    tabs.into_iter()
        .filter_map(|tab| serde_json::to_value(tab).ok())
        .collect()
}

fn values(items: Vec<String>) -> Vec<Value> {
    items.into_iter().map(Value::String).collect()
}

/// The strings in `values`, leaving out anything else.
fn strings(values: Vec<Value>) -> Vec<String> {
    values
        .into_iter()
        .filter_map(|value| match value {
            Value::String(text) => Some(text),
            _ => None,
        })
        .collect()
}

/// Each workspace's view state, in `workspaces/<workspace ID>/view-state.json`
/// under the app data folder, next to `local-core`'s index for that
/// workspace.
///
/// Saves happen on a background thread, so a click never waits for the
/// disk. It writes only the newest state for each workspace, a load first
/// waits for the saves before it, and dropping the store waits for every
/// save.
pub(crate) struct ViewStore {
    app_data: PathBuf,
    writer: Option<Writer>,
}

/// The background thread that writes view state.
struct Writer {
    sender: Sender<Message>,
    thread: JoinHandle<()>,
}

enum Message {
    Save {
        workspace_id: String,
        view: StoredView,
    },
    /// Answer once every save sent before this is on disk.
    Flush(Sender<()>),
}

impl ViewStore {
    pub(crate) fn new(app_data: &Path) -> Self {
        Self {
            app_data: app_data.to_owned(),
            writer: None,
        }
    }

    /// The workspace's saved view state, or an empty one.
    pub(crate) fn load(&mut self, workspace_id: &str) -> StoredView {
        self.flush();
        store(&self.app_data, workspace_id)
            .map(|store| store.load())
            .unwrap_or_default()
    }

    /// Save the workspace's view state in the background. A failure goes
    /// to the log: the view still works for this session.
    pub(crate) fn save(&mut self, workspace_id: &str, view: StoredView) {
        let message = Message::Save {
            workspace_id: workspace_id.to_owned(),
            view,
        };
        let message = match self.writer() {
            Some(writer) => match writer.sender.send(message) {
                Ok(()) => return,
                Err(unsent) => unsent.0,
            },
            None => message,
        };
        // Without the thread, save here.
        self.writer = None;
        if let Message::Save { workspace_id, view } = message {
            write(&self.app_data, &workspace_id, &view);
        }
    }

    /// Wait until every save sent so far is on disk.
    pub(crate) fn flush(&mut self) {
        let Some(writer) = &self.writer else {
            return;
        };
        let (done, wait) = channel();
        if writer.sender.send(Message::Flush(done)).is_err() || wait.recv().is_err() {
            self.writer = None;
        }
    }

    /// The writer thread, started on the first save.
    fn writer(&mut self) -> Option<&Writer> {
        if self.writer.is_none() {
            let (sender, receiver) = channel();
            let app_data = self.app_data.clone();
            let spawned = std::thread::Builder::new()
                .name("view-state".into())
                .spawn(move || run_writer(&app_data, &receiver));
            match spawned {
                Ok(thread) => self.writer = Some(Writer { sender, thread }),
                Err(error) => {
                    tracing::warn!(%error, "could not start the view state thread");
                }
            }
        }
        self.writer.as_ref()
    }
}

impl Drop for ViewStore {
    fn drop(&mut self) {
        if let Some(Writer { sender, thread }) = self.writer.take() {
            // The thread writes what it has, then stops.
            drop(sender);
            if thread.join().is_err() {
                tracing::warn!("the view state thread stopped early");
            }
        }
    }
}

/// Write each batch of saves as it arrives, keeping only the newest state
/// for each workspace, until the store is dropped.
fn run_writer(app_data: &Path, receiver: &Receiver<Message>) {
    while let Ok(first) = receiver.recv() {
        let mut views: Vec<(String, StoredView)> = Vec::new();
        let mut flushes = Vec::new();
        for message in std::iter::once(first).chain(receiver.try_iter()) {
            match message {
                Message::Save { workspace_id, view } => {
                    match views.iter_mut().find(|(saved, _)| *saved == workspace_id) {
                        Some(entry) => entry.1 = view,
                        None => views.push((workspace_id, view)),
                    }
                }
                Message::Flush(done) => flushes.push(done),
            }
        }
        for (workspace_id, view) in &views {
            write(app_data, workspace_id, view);
        }
        for done in flushes {
            // The store may have stopped waiting; nothing to answer then.
            let _ = done.send(());
        }
    }
}

fn store(app_data: &Path, workspace_id: &str) -> Option<JsonStore<StoredView>> {
    workspace_file(app_data, workspace_id, "view-state.json")
        .map(|file| JsonStore::new(file, "workspace view state"))
}

/// The file `name` of the workspace `workspace_id` under the app data
/// folder.
pub(crate) fn workspace_file(app_data: &Path, workspace_id: &str, name: &str) -> Option<PathBuf> {
    // The ID comes from a manifest that `local-core` validated; this
    // check keeps a bad one from naming another folder.
    let safe = !workspace_id.is_empty()
        && workspace_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    safe.then(|| app_data.join("workspaces").join(workspace_id).join(name))
}

fn write(app_data: &Path, workspace_id: &str, view: &StoredView) {
    if let Some(store) = store(app_data, workspace_id)
        && let Err(error) = store.save(view)
    {
        tracing::warn!(%error, "a workspace's view state could not be saved");
    }
}
