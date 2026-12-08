//! Plugins' reads of the open workspace, through `local-core`.

use std::{ops::Range, path::Path, sync::Arc};

use local_core::{CoreError, ParsedMarkdown, WorkspaceEntryKind, WorkspaceObject, parse_markdown};
use plugin_host::{
    Backlink, Entry, EntryKind, FileRead, IncomingLink, LinkPlace, Listed, MentioningFile,
    MentioningFiles, ObjectRead, OutgoingLink, ServiceError, Snippet, TextRange, UnlinkedMention,
    WorkspacePath, WorkspaceReads,
};

use super::active_file::ActiveFileReads;
use crate::{Workspace, link_report};

/// The largest file a plugin may read.
const MAX_READ_BYTES: u64 = 16 << 20;

/// Reads the open workspace for plugins through `local-core`, which keeps
/// every path inside the workspace, and the links around a file through
/// [`link_report`].
pub(super) struct WorkspaceReader(pub(super) Arc<Workspace>, pub(super) ActiveFileReads);

impl WorkspaceReads for WorkspaceReader {
    fn list_entries(&self) -> Result<Vec<Listed>, ServiceError> {
        let (entries, unsupported) = self
            .0
            .engine()
            .list_workspace_entries_counting_unsupported()
            .map_err(|error| service_error(&error, ""))?;
        let mut listed = Vec::with_capacity(entries.len() + unsupported);
        for entry in entries {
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
                object_id: entry.object_id,
                object_type: entry.object_type,
                revision: entry.revision,
            }));
        }
        listed.extend(std::iter::repeat_n(Listed::Unsupported, unsupported));
        Ok(listed)
    }

    fn read_file(&self, path: &WorkspacePath) -> Result<FileRead, ServiceError> {
        let (bytes, revision) = self
            .0
            .engine()
            .read_file(path.as_str(), MAX_READ_BYTES)
            .map_err(|error| service_error(&error, path.as_str()))?;
        Ok(FileRead {
            path: path.clone(),
            bytes,
            revision,
        })
    }

    fn read_object(&self, id: &str) -> Result<ObjectRead, ServiceError> {
        let object = self
            .0
            .engine()
            .get_object(id)
            .map_err(|error| service_error(&error, id))?
            .ok_or_else(|| ServiceError::NotFound(id.to_owned()))?;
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

    fn resolve_link(
        &self,
        link: &str,
        from: Option<&WorkspacePath>,
    ) -> Result<Option<ObjectRead>, ServiceError> {
        let engine = self.0.engine();
        let Some(path) = engine
            .resolve_link(from.map(WorkspacePath::as_str), link)
            .map_err(|error| service_error(&error, link))?
        else {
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

    fn backlinks(&self, path: &WorkspacePath) -> Result<Vec<Backlink>, ServiceError> {
        let files = link_report::backlinks(self.0.engine(), path.as_str())
            .map_err(|error| service_error(&error, path.as_str()))?;
        Ok(files
            .into_iter()
            .map(|file| Backlink {
                path: file.path,
                title: file.title,
                revision: file.revision,
                links: file
                    .links
                    .into_iter()
                    .map(|link| IncomingLink {
                        place: place(link.place),
                        range: link.range.map(text_range),
                        snippet: link.snippet.map(snippet),
                    })
                    .collect(),
            })
            .collect())
    }

    fn outgoing_links(&self, path: &WorkspacePath) -> Result<Vec<OutgoingLink>, ServiceError> {
        let links = link_report::outgoing_links(self.0.engine(), path.as_str())
            .map_err(|error| service_error(&error, path.as_str()))?;
        Ok(links
            .into_iter()
            .map(|link| OutgoingLink {
                target: link.target,
                fragment: link.fragment,
                path: link.path,
                title: link.title,
                embed: link.embed,
                place: place(link.place),
                range: link.range.map(text_range),
            })
            .collect())
    }

    fn unlinked_mentions(&self, path: &WorkspacePath) -> Result<MentioningFiles, ServiceError> {
        let found = link_report::unlinked_mentions(self.0.engine(), path.as_str())
            .map_err(|error| service_error(&error, path.as_str()))?;
        let files = found
            .files
            .into_iter()
            .map(|file| MentioningFile {
                path: file.path,
                title: file.title,
                revision: file.revision,
                mentions: file
                    .mentions
                    .into_iter()
                    .map(|mention| UnlinkedMention {
                        range: text_range(mention.range),
                        text: mention.text,
                        snippet: mention.snippet.map(snippet),
                    })
                    .collect(),
            })
            .collect();
        Ok(MentioningFiles {
            files,
            complete: found.complete,
        })
    }

    fn active_file(&self) -> Result<Option<WorkspacePath>, ServiceError> {
        self.1
            .read()
            .map(|path| WorkspacePath::new(&path).map_err(|_| ServiceError::UnsupportedPath))
            .transpose()
    }
}

fn place(place: local_core::LinkPlace) -> LinkPlace {
    match place {
        local_core::LinkPlace::Body => LinkPlace::Body,
        local_core::LinkPlace::Property(name) => LinkPlace::Property(name),
    }
}

/// A range as it crosses the boundary. Plugins read files of at most
/// 16 MB, so an offset past `u32::MAX` never reaches one.
fn text_range(range: Range<usize>) -> TextRange {
    let offset = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
    TextRange {
        start: offset(range.start),
        end: offset(range.end),
    }
}

fn snippet(snippet: link_report::Snippet) -> Snippet {
    Snippet {
        before: snippet.before,
        highlight: snippet.highlight,
        after: snippet.after,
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
