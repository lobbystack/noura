//! The workspace service: create, open and reopen workspaces.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use local_core::{ManifestUpdateInput, WORKSPACE_MANIFEST_PATH, WorkspaceEngine};

use crate::{
    AppError, NoSystem, System,
    error::Access,
    onboarding::{FolderKind, can_write, cannot_save},
    recents::{RecentStore, RecentWorkspace},
};

/// An open workspace. Every window of the app shares it.
pub struct Workspace {
    /// Shared with the threads that save notes and other background work.
    engine: Arc<WorkspaceEngine>,
    system: Arc<dyn System>,
    id: String,
    root: String,
}

impl Workspace {
    pub(crate) fn new(engine: WorkspaceEngine, system: Arc<dyn System>) -> Result<Self, AppError> {
        let manifest = engine.manifest();
        let root = engine
            .root()
            .to_str()
            .ok_or_else(AppError::unsupported_path)?
            .to_owned();
        // Deleted items go to the system trash when there is one, and to
        // the workspace's trash folder when it has none or refuses.
        if system.has_trash() {
            let trash = system.clone();
            engine.set_system_trash(Some(Arc::new(move |path: &Path| trash.trash(path))));
        }
        Ok(Self {
            engine: Arc::new(engine),
            system,
            id: manifest.id,
            root,
        })
    }

    /// The stable workspace ID from the manifest.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The workspace's name, which is always its folder's name.
    pub fn name(&self) -> String {
        folder_name(Path::new(&self.root))
    }

    /// The square that stands for the workspace beside its name: see
    /// [`workspace_mark`].
    pub fn mark(&self) -> WorkspaceMark {
        workspace_mark(&self.name())
    }

    /// The workspace folder's absolute path.
    pub fn root(&self) -> &str {
        &self.root
    }

    pub(crate) fn engine(&self) -> &WorkspaceEngine {
        &self.engine
    }

    /// Whether its folder still holds it, and not another workspace or none.
    pub fn is_there(&self) -> bool {
        self.engine.is_there()
    }

    /// The engine, for background work that outlives a borrow, such as
    /// a thread that saves a note.
    pub(crate) fn shared_engine(&self) -> Arc<WorkspaceEngine> {
        self.engine.clone()
    }

    /// Add the plugin `id` to the manifest's enabled plugins list, or take
    /// it out. Returns once the new manifest is on disk; a list that
    /// already says so is left as it is.
    pub(crate) fn set_plugin_enabled(&self, id: &str, enabled: bool) -> Result<(), AppError> {
        let (manifest, revision) = self
            .engine
            .read_manifest_revision()
            .map_err(|error| AppError::from_change(error, WORKSPACE_MANIFEST_PATH))?;
        let mut list = manifest.enabled_plugins;
        let listed = list.iter().any(|known| known == id);
        match (enabled, listed) {
            (true, false) => list.push(id.to_owned()),
            (false, true) => list.retain(|known| known != id),
            _ => return Ok(()),
        }
        self.engine
            .manifest_update(ManifestUpdateInput {
                enabled_plugins: Some(list),
                expected_revision: Some(revision),
                ..ManifestUpdateInput::default()
            })
            .map_err(|error| AppError::from_change(error, WORKSPACE_MANIFEST_PATH))?;
        Ok(())
    }

    pub(crate) fn system(&self) -> &dyn System {
        self.system.as_ref()
    }

    fn recent(&self) -> RecentWorkspace {
        RecentWorkspace::new(self.id.clone(), self.root.clone())
    }
}

#[cfg(feature = "test-hooks")]
impl Workspace {
    /// Test hook: make the native watcher fail from now on. While the watch
    /// thread still polls the watcher, this returns once it has applied
    /// every event the watcher heard before. A late event of the platform's
    /// would otherwise start a walk that finds what the test changes next,
    /// as if the failed watcher had reported it.
    pub fn force_watch_fault(&self, fault: crate::WatchFault) {
        self.engine.force_watch_fault(fault);
        if fault != crate::WatchFault::Unavailable
            && !self
                .engine
                .wait_for_watch_poll(std::time::Duration::from_secs(30))
        {
            tracing::warn!("the watch thread didn't poll the watcher after a forced fault");
        }
    }

    /// Test hook: deliver one native watcher event that names these
    /// workspace-relative paths, as the platform would.
    pub fn inject_watch_event(&self, relative_paths: &[impl AsRef<Path>]) {
        let root = self.engine.root();
        self.engine
            .inject_watch_event(relative_paths.iter().map(|path| root.join(path)).collect());
    }

    /// Test hook: deliver one native watcher event that asks for a full
    /// rescan, as the platform would.
    pub fn inject_watch_rescan_request(&self) {
        self.engine.inject_watch_rescan_request();
    }

    /// Test hook: fail the next `times` writes of a chat change's `target`
    /// file, `chat` or `message`, as a crash between a chat change's two
    /// files would stop it.
    pub fn fail_chat_writes(&self, target: &str, times: usize) {
        self.engine
            .fail_chat_mutation_write_for_testing(target, times);
    }
}

/// Creates and opens workspaces, and keeps the recent list. Per-device
/// state, such as the indexes and the recent list, lives under the app
/// data folder and never in a workspace.
pub struct WorkspaceService {
    app_data: PathBuf,
    recents: RecentStore,
    system: Arc<dyn System>,
}

impl WorkspaceService {
    /// A service whose workspaces use no operating system services:
    /// deleted items go to each workspace's trash folder.
    pub fn new(app_data: impl Into<PathBuf>) -> Self {
        Self::with_system(app_data, Arc::new(NoSystem))
    }

    /// A service whose workspaces use `system` for the trash, the file
    /// manager, terminals and the clipboard.
    pub fn with_system(app_data: impl Into<PathBuf>, system: Arc<dyn System>) -> Self {
        let app_data = app_data.into();
        Self {
            recents: RecentStore::new(&app_data),
            app_data,
            system,
        }
    }

    /// Recent workspaces, most recent first.
    pub fn recents(&self) -> Vec<RecentWorkspace> {
        self.recents.load()
    }

    /// Drop a workspace from the recent list. Its folder stays as it is.
    pub fn remove_recent(&self, workspace_id: &str) -> Result<Vec<RecentWorkspace>, AppError> {
        self.recents.remove(workspace_id)
    }

    /// Create a workspace in `folder`, named after the folder. Files
    /// already in the folder keep their bytes, and a folder that already
    /// holds a workspace stays unchanged.
    pub fn create(&self, folder: &Path) -> Result<Workspace, AppError> {
        let path = representable(folder)?;
        check_links(folder, path)?;
        let engine = WorkspaceEngine::create_with_app_data(folder, &self.app_data)
            .map_err(|error| AppError::from_core(error, path, Access::SetUpWorkspace))?;
        self.opened(engine)
    }

    /// What `folder` holds, without opening it or writing anything. Fails
    /// for a folder Noura couldn't open or set up.
    pub fn look_at(&self, folder: &Path) -> Result<FolderKind, AppError> {
        let path = representable(folder)?;
        check_folder(folder, path)?;
        check_links(folder, path)?;
        match folder.join(WORKSPACE_MANIFEST_PATH).try_exists() {
            Ok(true) => Ok(FolderKind::Workspace),
            Ok(false) if can_write(folder) => Ok(FolderKind::Plain),
            Ok(false) => Err(AppError::new("folder_read_only", cannot_save(path))),
            Err(error) => Err(unreadable(&error, path)),
        }
    }

    /// Create a workspace in the new folder `folder` when `new`, or make
    /// the plain folder `folder` one, with exactly `plugins` on.
    pub(crate) fn set_up(
        &self,
        folder: &Path,
        plugins: &[String],
        new: bool,
    ) -> Result<Workspace, AppError> {
        let path = representable(folder)?;
        let engine = if new {
            WorkspaceEngine::create_new_folder(folder, &self.app_data, plugins)
        } else {
            check_folder(folder, path)?;
            check_links(folder, path)?;
            WorkspaceEngine::set_up(folder, &self.app_data, plugins)
        };
        self.opened(
            engine.map_err(|error| AppError::from_core(error, path, Access::SetUpWorkspace))?,
        )
    }

    /// Open the workspace in `folder`, whichever workspace it holds now. A
    /// plain folder becomes a new workspace with a new ID, and its files
    /// keep their bytes. The recent list never lends
    /// a folder an identity because of its path. An invalid manifest opens
    /// nothing and stays as it is.
    pub fn open_folder(&self, folder: &Path) -> Result<Workspace, AppError> {
        let path = representable(folder)?;
        check_folder(folder, path)?;
        check_links(folder, path)?;
        let access = match folder.join(WORKSPACE_MANIFEST_PATH).try_exists() {
            Ok(true) => Access::ReadWorkspace,
            Ok(false) => Access::SetUpWorkspace,
            Err(error) => return Err(unreadable(&error, path)),
        };
        let engine =
            WorkspaceEngine::open_or_initialize_with_app_data(folder, None, &self.app_data)
                .map_err(|error| AppError::from_core(error, path, access))?;
        self.opened(engine)
    }

    /// Open the workspace in `folder` for a tool outside Noura, such as an
    /// AI tool through MCP. The folder must hold a workspace already, and
    /// the recent list stays as it is.
    pub fn open_existing(&self, folder: &Path) -> Result<Workspace, AppError> {
        let path = representable(folder)?;
        check_folder(folder, path)?;
        check_links(folder, path)?;
        check_manifest(folder, path)?;
        let engine = WorkspaceEngine::open_with_app_data(folder, &self.app_data)
            .map_err(|error| AppError::from_core(error, path, Access::ReadWorkspace))?;
        Workspace::new(engine, self.system.clone())
    }

    /// Open a workspace from the recent list. The entry stays listed when
    /// the workspace fails to open, so it can be removed.
    pub fn open_recent(&self, workspace_id: &str) -> Result<Workspace, AppError> {
        let recent = self
            .recents
            .load()
            .into_iter()
            .find(|recent| recent.workspace_id == workspace_id)
            .ok_or_else(|| {
                AppError::new(
                    "recent_not_found",
                    "That workspace isn't in the recent list anymore.",
                )
            })?;
        self.open_saved(&recent)
    }

    /// Reopen the most recent workspace. Returns `None` when the list is
    /// empty. Never opens an older entry instead, and never creates the
    /// folder.
    pub fn restore_last(&self) -> Result<Option<Workspace>, AppError> {
        match self.recents.load().first() {
            Some(last) => self.open_saved(last).map(Some),
            None => Ok(None),
        }
    }

    /// Open a saved entry. The path locates the folder and the manifest ID
    /// must match, so a different workspace at a reused path never opens in
    /// its place. A folder without a manifest opens nothing and stays as it
    /// is: Noura can't tell it is the saved workspace, so Open folder makes
    /// it a new one.
    fn open_saved(&self, recent: &RecentWorkspace) -> Result<Workspace, AppError> {
        let folder = Path::new(&recent.path);
        check_folder(folder, &recent.path)?;
        check_links(folder, &recent.path)?;
        check_manifest(folder, &recent.path)?;
        let engine = WorkspaceEngine::open_with_app_data(folder, &self.app_data)
            .map_err(|error| AppError::from_core(error, &recent.path, Access::ReadWorkspace))?;
        check_identity(&engine, &recent.workspace_id, &recent.path)?;
        self.opened(engine)
    }

    /// Put `workspace` first in the recent list.
    pub(crate) fn remember(&self, workspace: &Workspace) -> Result<Vec<RecentWorkspace>, AppError> {
        self.recents.record(workspace.recent())
    }

    fn opened(&self, engine: WorkspaceEngine) -> Result<Workspace, AppError> {
        let workspace = Workspace::new(engine, self.system.clone())?;
        // The workspace is open either way; a stale recent list is not
        // worth failing for.
        if let Err(error) = self.recents.record(workspace.recent()) {
            tracing::warn!(code = %error.code, "the workspace opened but recents were not saved");
        }
        Ok(workspace)
    }
}

/// The folder as UTF-8, or the unsupported-path error. Noura never stores
/// or shows a lossy copy of a path.
fn representable(folder: &Path) -> Result<&str, AppError> {
    folder.to_str().ok_or_else(AppError::unsupported_path)
}

/// Explain a folder that is gone, unreadable or not a folder before
/// `local-core` turns it into a generic filesystem error.
pub(crate) fn check_folder(folder: &Path, path: &str) -> Result<(), AppError> {
    match std::fs::metadata(folder) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(AppError::new(
            "not_a_folder",
            format!("{path} isn't a folder."),
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(AppError::new(
            "folder_missing",
            format!("{path} isn't there. Connect its drive and try again."),
        )),
        Err(error) => Err(unreadable(&error, path)),
    }
}

/// A folder Noura couldn't check. Only a permission error says
/// "permission"; the details go to the log.
fn unreadable(error: &std::io::Error, path: &str) -> AppError {
    tracing::warn!(%error, "a workspace folder could not be checked");
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        AppError::new(
            "folder_unreadable",
            format!("Noura doesn't have permission to read {path}."),
        )
    } else {
        AppError::new("folder_unavailable", format!("Noura couldn't open {path}."))
    }
}

/// Refuse a `.noura` folder or settings file that is a link. `local-core`
/// reads the settings file through a link, so a linked one would lend this
/// folder another workspace's ID, recent list entry and index.
fn check_links(folder: &Path, path: &str) -> Result<(), AppError> {
    let linked = [
        (".noura", format!("The .noura folder in {path} is a link")),
        (
            WORKSPACE_MANIFEST_PATH,
            format!("The settings file .noura/workspace.yaml in {path} is a link"),
        ),
    ];
    for (relative, what) in linked {
        match std::fs::symlink_metadata(folder.join(relative)) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(AppError::new(
                    "symlink_escape",
                    format!("{what}, so Noura won't use it."),
                ));
            }
            Ok(_) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) => {}
            Err(error) => return Err(unreadable(&error, path)),
        }
    }
    Ok(())
}

/// Refuse a saved folder whose manifest is gone instead of writing the
/// saved ID into whatever folder now sits at the path.
fn check_manifest(folder: &Path, path: &str) -> Result<(), AppError> {
    match folder.join(WORKSPACE_MANIFEST_PATH).try_exists() {
        Ok(true) => Ok(()),
        Ok(false) => Err(AppError::new(
            "workspace_manifest_missing",
            format!(
                "{path} has no .noura/workspace.yaml. Choose Open folder to make it a new workspace."
            ),
        )),
        Err(error) => Err(unreadable(&error, path)),
    }
}

fn check_identity(engine: &WorkspaceEngine, saved_id: &str, path: &str) -> Result<(), AppError> {
    if engine.manifest().id == saved_id {
        return Ok(());
    }
    Err(identity_changed(path))
}

/// A saved folder at `path` holds a workspace other than the saved one.
pub(crate) fn identity_changed(path: &str) -> AppError {
    AppError::new(
        "workspace_identity_changed",
        format!("A different workspace is now at {path}."),
    )
}

/// A workspace's name: its folder's name.
pub(crate) fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("Workspace")
        .to_owned()
}

/// The square that stands for a workspace: its initial, in white on its
/// color. Every client draws the same one for the same name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceMark {
    /// The name's first letter or digit, in capitals.
    pub initial: String,
    pub color: crate::PluginColor,
}

/// The colors a workspace's mark takes: the Orb avatars' six, since
/// yellow and gray read poorly behind white text.
const MARK_COLORS: [crate::PluginColor; 6] = [
    crate::PluginColor::Blue,
    crate::PluginColor::Purple,
    crate::PluginColor::Green,
    crate::PluginColor::Orange,
    crate::PluginColor::Red,
    crate::PluginColor::Brown,
];

/// The mark of the workspace named `name`. The name picks the color, so a
/// workspace keeps its color on every device and in every list.
pub fn workspace_mark(name: &str) -> WorkspaceMark {
    let initial = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .or_else(|| name.chars().find(|c| !c.is_whitespace()))
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    let sum = name.bytes().fold(0usize, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(usize::from(byte))
    });
    WorkspaceMark {
        initial,
        color: MARK_COLORS[sum % MARK_COLORS.len()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PluginColor;

    #[test]
    fn a_name_always_gives_the_same_mark() {
        for name in ["Studio", "Personal", "Course notes", "Garden"] {
            assert_eq!(workspace_mark(name), workspace_mark(name));
        }
        assert_eq!(workspace_mark("Studio").initial, "S");
        assert_eq!(workspace_mark("course notes").initial, "C");
        assert_eq!(workspace_mark("2026 Taxes").initial, "2");
        assert_eq!(workspace_mark("\u{e9}t\u{e9}").initial, "\u{c9}");
        assert_eq!(workspace_mark("  _notes").initial, "N");
        assert_eq!(workspace_mark("").initial, "");
    }

    #[test]
    fn marks_take_the_orb_colors_and_differ_by_name() {
        let names = [
            "Studio",
            "Personal",
            "Course notes",
            "Garden",
            "Work",
            "Home",
        ];
        let colors: Vec<PluginColor> = names
            .iter()
            .map(|name| workspace_mark(name).color)
            .collect();
        for color in &colors {
            assert!(MARK_COLORS.contains(color), "{color:?}");
        }
        let mut distinct = colors.clone();
        distinct.dedup();
        assert!(distinct.len() > 1, "{colors:?}");
    }
}
