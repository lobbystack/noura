use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParseStatus {
    Managed,
    Unmanaged,
    Malformed,
    Binary,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum WorkspaceEntryKind {
    File,
    Folder,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceEntry {
    pub relative_path: String,
    pub name: String,
    pub kind: WorkspaceEntryKind,
    pub parse_status: Option<ParseStatus>,
    pub object_id: Option<String>,
    pub object_type: Option<String>,
    pub revision: Option<String>,
    /// The file lives only in cloud storage (for example iCloud) and has
    /// not been downloaded to this device yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_downloaded: bool,
}

/// What a full listing shows at some paths, from a walk of those paths
/// alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedEntries {
    /// The paths the walk covered: the ones asked for, and others that name
    /// the same entries, such as a folder that went with the files asked
    /// for or an entry's own name when it was asked for by another case.
    pub covered: Vec<String>,
    /// The entries a full listing shows at and under the covered paths,
    /// with the folders that hold them, by path.
    pub entries: Vec<WorkspaceEntry>,
}

impl ScopedEntries {
    /// `listing`, a full listing sorted by path, with what it shows at the
    /// covered paths replaced by these entries, sorted by path.
    pub fn applied_to(&self, listing: &[WorkspaceEntry]) -> Vec<WorkspaceEntry> {
        let covered = |path: &str| {
            self.covered.iter().any(|covered| {
                path.strip_prefix(covered.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
        };
        let mut entries: Vec<WorkspaceEntry> = listing
            .iter()
            .filter(|entry| !covered(&entry.relative_path))
            .filter(|entry| {
                self.entries
                    .binary_search_by(|found| found.relative_path.cmp(&entry.relative_path))
                    .is_err()
            })
            .cloned()
            .chain(self.entries.iter().cloned())
            .collect();
        entries.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
        entries
    }
}

/// The workspace paths the payload of an announced file change names, as
/// often as it names them. Empty when it names none.
pub fn named_paths(payload: &serde_json::Value) -> Vec<String> {
    let mut paths = Vec::new();
    let changes = payload["changes"].as_array().into_iter().flatten();
    for value in std::iter::once(payload).chain(changes) {
        for key in ["path", "previousPath", "from", "to"] {
            paths.extend(value[key].as_str().map(str::to_owned));
        }
        let listed = value["paths"].as_array().into_iter().flatten();
        paths.extend(listed.filter_map(|path| path.as_str().map(str::to_owned)));
    }
    paths
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum WorkspacePhase {
    Idle,
    Opening,
    Scanning,
    Indexing,
    Ready,
    Rebuilding,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceState {
    pub phase: WorkspacePhase,
    pub workspace_id: Option<String>,
    pub root_path: Option<String>,
    /// Serialized as a JSON number; workspaces never approach 2^53 files.
    pub indexed_files: u64,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    pub relative_path: Option<String>,
    pub object_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IndexStatus {
    Updated,
    RepairPending,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutationResult<T> {
    pub value: T,
    pub revision: String,
    /// Always `committed`: a mutation only returns after its canonical file
    /// write completes.
    pub durability: String,
    pub index_status: IndexStatus,
    pub warnings: Vec<CoreWarning>,
    /// For chat message mutations: the chat file's revision after the
    /// commit, so a client can make its next call without re-reading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_revision: Option<String>,
}

impl<T> MutationResult<T> {
    /// A mutation whose canonical file write completed.
    pub fn committed(
        value: T,
        revision: String,
        index_status: IndexStatus,
        warnings: Vec<CoreWarning>,
    ) -> Self {
        Self {
            value,
            revision,
            durability: "committed".into(),
            index_status,
            warnings,
            chat_revision: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreWarning {
    pub code: String,
    pub message: String,
}

/// What caused a core event.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum EventSource {
    /// A mutation made through this application.
    Application,
    /// A change another program made to workspace files.
    External,
    /// An index walk that found changes already on disk.
    Reconciliation,
    /// A change pulled from managed sync.
    Sync,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreEvent {
    pub event_id: String,
    #[serde(rename = "type")]
    pub event_type: String,
    pub workspace_id: String,
    pub occurred_at: String,
    pub source: EventSource,
    pub payload: serde_json::Value,
}

pub fn new_object_id(object_type: &str) -> String {
    format!(
        "{}_{}",
        object_type,
        ulid::Ulid::new().to_string().to_lowercase()
    )
}

pub fn now_rfc3339() -> String {
    jiff::Timestamp::now().to_string()
}
