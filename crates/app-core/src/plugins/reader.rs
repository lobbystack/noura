//! Plugins' reads of the open workspace, through `local-core`.

use std::{path::Path, sync::Arc};

use local_core::{CoreError, ParsedMarkdown, WorkspaceEntryKind, WorkspaceObject, parse_markdown};
use plugin_host::{
    Entry, EntryKind, FileRead, Listed, ObjectRead, ServiceError, WorkspacePath, WorkspaceReads,
};

use crate::Workspace;

/// The largest file a plugin may read.
const MAX_READ_BYTES: u64 = 16 << 20;

/// Reads the open workspace for plugins through `local-core`, which keeps
/// every path inside the workspace.
///
/// It notes for the engine what the plugin reads, since the plugin's AI
/// tools may quote it (docs/workspace-format/sync-v2.md §9).
pub(super) struct WorkspaceReader(
    pub(super) Arc<Workspace>,
    /// The plugin's ID.
    pub(super) String,
    /// How many times plugins read the links.
    #[cfg(feature = "test-hooks")]
    pub(super) Arc<std::sync::atomic::AtomicU64>,
);

impl WorkspaceReads for WorkspaceReader {
    fn list_entries(&self) -> Result<Vec<Listed>, ServiceError> {
        let listing = self
            .0
            .engine()
            .current_entries()
            .map_err(|error| service_error(&error, ""))?;
        let mut listed = Vec::with_capacity(listing.entries.len() + listing.unsupported);
        for entry in &listing.entries {
            let Ok(path) = WorkspacePath::new(&entry.relative_path) else {
                listed.push(Listed::Unsupported);
                continue;
            };
            listed.push(Listed::Entry(Entry {
                path,
                kind: match entry.kind {
                    WorkspaceEntryKind::Folder => EntryKind::Folder,
                    _ => EntryKind::File,
                },
                object_id: entry.object_id.clone(),
                object_type: entry.object_type.clone(),
                revision: entry.revision.clone(),
            }));
        }
        listed.extend(std::iter::repeat_n(
            Listed::Unsupported,
            listing.unsupported,
        ));
        Ok(listed)
    }

    fn version(&self) -> Option<u64> {
        Some(self.0.engine().files_version())
    }

    fn revision(&self) -> Option<u64> {
        self.0.engine().settled_files_version()
    }

    fn heard_from(&self, target: &str) {
        let engine = self.0.engine();
        engine.plugin_heard(&self.1, &engine.plugin_sources(target));
    }

    fn read_file(&self, path: &WorkspacePath) -> Result<FileRead, ServiceError> {
        let (bytes, revision) = self
            .0
            .engine()
            .read_file(path.as_str(), MAX_READ_BYTES)
            .map_err(|error| service_error(&error, path.as_str()))?;
        self.reads(path.as_str());
        Ok(FileRead {
            path: path.clone(),
            bytes,
            revision,
        })
    }

    fn read_object(&self, id: &str) -> Result<ObjectRead, ServiceError> {
        // From the file, not the index, which may still have the path of a
        // file that another app moved.
        let object = self
            .0
            .engine()
            .read_object(id)
            .map_err(|error| service_error(&error, id))?;
        self.reads(&object.relative_path);
        let path =
            WorkspacePath::new(&object.relative_path).map_err(|_| ServiceError::UnsupportedPath)?;
        Ok(object_read(object, path))
    }

    fn read_object_at(&self, path: &WorkspacePath) -> Result<ObjectRead, ServiceError> {
        let (bytes, revision) = self
            .0
            .engine()
            .read_file(path.as_str(), MAX_READ_BYTES)
            .map_err(|error| service_error(&error, path.as_str()))?;
        self.reads(path.as_str());
        match parse_markdown(path.as_str(), &bytes) {
            ParsedMarkdown::Managed(object) => Ok(object_read(
                WorkspaceObject { revision, ..object },
                path.clone(),
            )),
            _ => Err(ServiceError::NotFound(path.to_string())),
        }
    }

    fn link_to(&self, id: &str) -> Result<String, ServiceError> {
        self.0
            .engine()
            .link_to_object(id)
            .map_err(|error| service_error(&error, id))
    }

    fn restricted_folder(&self, path: &WorkspacePath) -> Result<Option<String>, ServiceError> {
        self.0.restricted_folder(path.as_str()).map_err(|error| {
            tracing::warn!(kind = ?error.kind(), "a folder's restriction can't be read");
            ServiceError::Failed("Noura couldn't read the workspace.".to_owned())
        })
    }

    fn link_graph(&self) -> Result<plugin_host::LinkGraph, ServiceError> {
        #[cfg(feature = "test-hooks")]
        self.2.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let graph = self
            .0
            .engine()
            .link_graph()
            .map_err(|error| service_error(&error, ""))?;
        Ok(plugin_host::LinkGraph {
            files: graph
                .files
                .into_iter()
                .map(|file| plugin_host::LinkedFile {
                    path: file.path,
                    object_id: file.object_id,
                    object_type: file.object_type,
                    missing: file.missing,
                })
                .collect(),
            links: graph.links,
            cut: false,
        })
    }

    fn resolve_link(
        &self,
        link: &str,
        from: Option<&WorkspacePath>,
    ) -> Result<Option<ObjectRead>, ServiceError> {
        let found = self
            .0
            .engine()
            .resolve_link(from.map(WorkspacePath::as_str), link)
            .map_err(|error| service_error(&error, link))?;
        self.object_at(found)
    }

    fn resolve_typed_link(
        &self,
        link: &str,
        from: Option<&WorkspacePath>,
        object_type: &str,
    ) -> Result<Option<ObjectRead>, ServiceError> {
        let found = self
            .0
            .engine()
            .resolve_typed_link(from.map(WorkspacePath::as_str), link, object_type)
            .map_err(|error| service_error(&error, link))?;
        self.object_at(found)
    }
}

impl WorkspaceReader {
    fn reads(&self, path: &str) {
        self.0.engine().plugin_read(&self.1, [path]);
    }

    /// The object in the file a link led to, if it led to one that holds
    /// an object.
    fn object_at(&self, path: Option<String>) -> Result<Option<ObjectRead>, ServiceError> {
        let Some(path) = path else {
            return Ok(None);
        };
        let Ok(path) = WorkspacePath::new(&path) else {
            return Err(ServiceError::UnsupportedPath);
        };
        match self.read_object_at(&path) {
            Ok(object) => Ok(Some(object)),
            Err(ServiceError::NotFound(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// An object as a plugin reads it, from its file at `path`.
fn object_read(object: WorkspaceObject, path: WorkspacePath) -> ObjectRead {
    // An object's title is its file name without the extension.
    let title = Path::new(path.as_str())
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_owned();
    ObjectRead {
        id: object.id,
        object_type: object.object_type,
        title,
        path,
        body: object.body,
        properties: serde_json::to_string(&object.properties).unwrap_or_else(|_| "{}".to_owned()),
        revision: object.revision,
    }
}

/// A `local-core` error as a plugin sees it, with the details logged.
fn service_error(error: &CoreError, what: &str) -> ServiceError {
    match error.code.as_str() {
        "empty_path" | "absolute_path" | "unsafe_path" | "reserved_path" | "symlink_escape" => {
            ServiceError::InvalidPath(what.to_owned())
        }
        "unsupported_path" | "non_utf8_path" => ServiceError::UnsupportedPath,
        "file_not_found" | "object_not_found" => ServiceError::NotFound(what.to_owned()),
        // More than one file holds the ID `read_object` asked for.
        "identity_conflict" => ServiceError::IdentityConflict(what.to_owned()),
        "file_too_large" => ServiceError::Failed("The file is larger than 16 MB.".to_owned()),
        "file_not_downloaded" => ServiceError::Failed(error.message.clone()),
        code => {
            tracing::warn!(code, operation = %error.operation, "a plugin's workspace read failed");
            ServiceError::Failed("Noura couldn't read the workspace.".to_owned())
        }
    }
}
