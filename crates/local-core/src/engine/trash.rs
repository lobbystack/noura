//! Deleted files go to the operating system trash, where the user restores
//! them like any other file. When the system has no trash or refuses the
//! move, they go to `.noura/trash/<timestamp>/<original relative path>`.

use super::*;

/// Moves one file or directory to the operating system trash.
pub type SystemTrash = Arc<dyn Fn(&Path) -> std::io::Result<()> + Send + Sync>;

/// This computer's trash: the macOS Trash, the Windows Recycle Bin, or the
/// freedesktop.org trash on Linux. `None` where the platform has none.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn os_trash() -> Option<SystemTrash> {
    Some(Arc::new(|path: &Path| {
        #[allow(unused_mut)]
        let mut context = ::trash::TrashContext::default();
        // The default Finder method asks for permission to control Finder.
        #[cfg(target_os = "macos")]
        ::trash::macos::TrashContextExtMacos::set_delete_method(
            &mut context,
            ::trash::macos::DeleteMethod::NsFileManager,
        );
        context.delete(path).map_err(std::io::Error::other)
    }))
}

#[cfg(any(target_os = "ios", target_os = "android"))]
pub fn os_trash() -> Option<SystemTrash> {
    None
}

/// A file kept while it goes to the trash, so
/// [`WorkspaceEngine::restore_file`] can put it back. Neither trash gives
/// it back: a sandbox or a permission can keep Noura out of the system's,
/// and macOS doesn't say where the file went.
#[derive(Debug)]
pub struct KeptFile {
    relative_path: String,
    permissions: std::fs::Permissions,
    /// The open file, which still reads wherever the trash put it. Rust opens
    /// files on Windows so that they can still move and go.
    held: File,
}

impl KeptFile {
    /// Where the file was in the workspace.
    pub fn relative_path(&self) -> &str {
        &self.relative_path
    }

    /// Whether the file is still in a folder, such as the trash's, as far as
    /// the system tells: not once the trash was emptied.
    pub fn is_on_disk(&self) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            self.held.metadata().is_ok_and(|file| file.nlink() > 0)
        }
        #[cfg(not(unix))]
        false
    }
}

impl WorkspaceEngine {
    /// Keep the file at `relative_path` as it is, before it goes to the
    /// trash. None for a folder, a file this device hasn't downloaded from
    /// the cloud, or one it can't keep.
    pub fn keep_file(&self, relative_path: &str) -> Option<KeptFile> {
        const OPERATION: &str = "file_keep";
        let path = resolve_for_write(&self.root, relative_path, OPERATION).ok()?;
        ensure_downloaded(&path, relative_path, OPERATION).ok()?;
        let metadata = std::fs::symlink_metadata(&path).ok()?;
        if !metadata.is_file() {
            return None;
        }
        let held = File::open(&path).ok()?;
        Some(KeptFile {
            relative_path: relative_path.to_owned(),
            permissions: metadata.permissions(),
            held,
        })
    }

    /// Put `kept` back where it was, with the same bytes and so the same
    /// stable ID. Refuses with `path_exists` when something took its place,
    /// and with `object_exists` when another file holds its ID by now. The
    /// file is durable before this returns. What the trash holds stays
    /// there. The bytes go straight from one file to the other, which takes a
    /// while for a large one.
    pub fn restore_file(&self, kept: &KeptFile) -> Result<()> {
        use std::io::{Read, Seek};

        const OPERATION: &str = "file_restore";
        let relative_path = &kept.relative_path;
        let failed = |error| CoreError::io(error, OPERATION, Some(relative_path));
        let mut held = &kept.held;
        // An earlier try may have read some of it.
        held.rewind().map_err(failed)?;
        if is_markdown_path(relative_path) {
            let mut bytes = Vec::new();
            held.read_to_end(&mut bytes).map_err(failed)?;
            held.rewind().map_err(failed)?;
            if let ParsedMarkdown::Managed(object) = markdown::parse_markdown(relative_path, &bytes)
                && self.read_object(&object.id).is_ok()
            {
                return Err(CoreError::new(
                    "object_exists",
                    ErrorCategory::Conflict,
                    "Another file in the workspace has the same ID",
                    OPERATION,
                ));
            }
        }
        let path = resolve_for_write(&self.root, relative_path, OPERATION)?;
        if let Some(parent) = path.parent() {
            create_folders_in(&self.root, parent, OPERATION)?;
        }
        self.write_new_file(relative_path, &mut held, OPERATION)?;
        if let Err(error) = std::fs::set_permissions(path, kept.permissions.clone()) {
            tracing::warn!(%error, "a restored file has other permissions than before");
        }
        self.reconcile_after_change(OPERATION, Some(std::slice::from_ref(relative_path)));
        self.announce_own_change(&[relative_path]);
        Ok(())
    }

    /// Choose where deletions go. Without a system trash, which is the
    /// default, they go to `.noura/trash`.
    pub fn set_system_trash(&self, trash: Option<SystemTrash>) {
        if let Ok(mut current) = self.system_trash.write() {
            *current = trash;
        }
    }

    /// Move `source` out of the workspace. Returns the `.noura/trash` path
    /// when the file went there instead of the system trash. The removal,
    /// and in `.noura/trash` every folder created for the item and the item
    /// itself, are durable before this returns.
    pub(super) fn discard(
        &self,
        source: &Path,
        relative_path: &str,
        operation: &str,
    ) -> Result<Option<String>> {
        let system = self
            .system_trash
            .read()
            .ok()
            .and_then(|trash| trash.clone());
        if let Some(system) = system {
            match system(source) {
                Ok(()) => {
                    sync_parent(source, operation)?;
                    return Ok(None);
                }
                // A failed move that still removed the source can't fall
                // back, so report it instead of guessing where it went.
                Err(error) if std::fs::symlink_metadata(source).is_err() => {
                    return Err(CoreError::io(error, operation, Some(relative_path)));
                }
                Err(error) => {
                    tracing::warn!(%error, operation, "system trash unavailable, using .noura/trash");
                }
            }
        }
        let timestamp = now_rfc3339().replace([':', '.'], "-");
        let trash_relative = format!("{WORKSPACE_TRASH}/{timestamp}/{relative_path}");
        let trash = resolve_for_write(&self.root, &trash_relative, "trash_write")?;
        if std::fs::symlink_metadata(&trash).is_ok() {
            return Err(CoreError::new(
                "trash_destination_exists",
                ErrorCategory::Conflict,
                "Something already exists at the trash destination",
                operation,
            ));
        }
        if let Some(parent) = trash.parent() {
            create_folders(parent, operation)?;
        }
        std::fs::rename(source, &trash)
            .map_err(|error| CoreError::io(error, operation, Some(relative_path)))?;
        sync_rename_parents(source, &trash, operation)?;
        Ok(Some(trash_relative))
    }
}

const WORKSPACE_TRASH: &str = ".noura/trash";
