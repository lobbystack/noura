//! Plugins' links from mentions, through `local-core`, which checks the
//! file's revision and the mention, and writes the file durably before it
//! returns.

use std::{ops::Range, sync::Arc};

use local_core::CoreError;
use plugin_host::{MentionLinker, ServiceError, WorkspacePath};

use crate::Workspace;

const OPERATION: &str = "links_link_mention";

/// Turns mentions into links for a plugin that holds `link-mentions`.
pub(super) struct MentionLinks(pub(super) Arc<Workspace>);

impl MentionLinker for MentionLinks {
    fn link_mention(
        &self,
        source: &WorkspacePath,
        range: Range<usize>,
        expected_revision: &str,
        target: &WorkspacePath,
    ) -> Result<String, ServiceError> {
        let engine = self.0.engine();
        // A problem with the target's path names the target; the engine
        // checks it again, along with the source's.
        engine
            .resolve_managed_path(target.as_str(), OPERATION)
            .map_err(|error| link_error(&error, target, source, target))?;
        engine
            .link_mention(source.as_str(), range, expected_revision, target.as_str())
            .map_err(|error| link_error(&error, source, source, target))
    }
}

/// A `local-core` error as a plugin sees it, with the details logged. A
/// path problem names `checked`, the path the engine checked.
fn link_error(
    error: &CoreError,
    checked: &WorkspacePath,
    source: &WorkspacePath,
    target: &WorkspacePath,
) -> ServiceError {
    let failed = |message: &str| ServiceError::Failed(message.to_owned());
    match error.code.as_str() {
        "revision_conflict" => ServiceError::RevisionConflict(source.to_string()),
        "mention_changed" => failed("The text no longer names the file."),
        "mention_in_target" => failed("A file's own text can't link to it."),
        "mention_not_markdown" => failed("Only Markdown files hold mentions."),
        "links_unwritable" => failed("No link to the file can take the text's place."),
        "link_target_missing" => ServiceError::NotFound(target.to_string()),
        "file_not_found" | "raw_markdown_missing" => ServiceError::NotFound(source.to_string()),
        "empty_path" | "absolute_path" | "unsafe_path" | "reserved_path" | "symlink_escape" => {
            ServiceError::InvalidPath(checked.to_string())
        }
        "unsupported_path" | "non_utf8_path" => ServiceError::UnsupportedPath,
        "file_not_downloaded" => ServiceError::Failed(error.message.clone()),
        "invalid_utf8" => failed("The file isn't UTF-8 text."),
        code => {
            tracing::warn!(code, operation = %error.operation, "a plugin's link from a mention failed");
            failed("Noura couldn't link the mention.")
        }
    }
}
