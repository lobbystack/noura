//! Attachments: reading a workspace file's bytes for a native viewer, such as
//! an image or PDF viewer on mobile, and adding a new attachment through the
//! workspace engine so it is indexed and synced like any other file.

use super::App;
use crate::AppError;

/// The largest attachment a viewer reads into memory, in bytes.
pub const MAX_ATTACHMENT_BYTES: u64 = 128 << 20;

impl App {
    /// The bytes of the workspace file at `relative_path`, when it is a
    /// regular file inside the open workspace.
    pub fn read_attachment(&self, relative_path: &str) -> Result<Vec<u8>, AppError> {
        let workspace = self
            .workspace()
            .ok_or_else(|| AppError::new("workspace_unavailable", "Open a workspace first."))?;
        workspace
            .shared_engine()
            .read_file_bytes(relative_path, MAX_ATTACHMENT_BYTES)
            .map_err(|error| {
                let message = match error.code.as_str() {
                    "file_not_found" => format!("{relative_path} isn't in this workspace anymore."),
                    "file_too_large" => "This file is too large to open in the viewer.".to_owned(),
                    "file_not_downloaded" => AppError::not_downloaded().message,
                    _ => "Noura couldn't read that file.".to_owned(),
                };
                AppError {
                    code: error.code,
                    message,
                }
            })
    }

    /// Create a new attachment named `name` in `folder` (`""` is the
    /// workspace root) with `bytes`, through the workspace engine. Returns
    /// the file's workspace-relative path.
    pub fn create_attachment(
        &mut self,
        folder: &str,
        name: &str,
        bytes: &[u8],
    ) -> Result<String, AppError> {
        let root = self
            .workspace()
            .ok_or_else(|| AppError::new("workspace_unavailable", "Open a workspace first."))?
            .shared_engine()
            .clone();
        let name = name.trim();
        if name.is_empty()
            || name == "."
            || name == ".."
            || name.contains('/')
            || name.contains('\\')
            || name.contains('\0')
        {
            return Err(AppError::new(
                "invalid_name",
                "Enter a name for the attachment without slashes.",
            ));
        }
        let folder = folder.trim().trim_matches('/');
        if std::path::Path::new(folder).components().any(|part| {
            matches!(
                part,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        }) || folder.contains('\\')
        {
            return Err(AppError::new(
                "invalid_path",
                "Noura only adds attachments inside this workspace.",
            ));
        }
        let relative = if folder.is_empty() {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        };
        root.create_file(&relative, bytes).map_err(|error| {
            let message = match error.code.as_str() {
                "path_exists" => format!("{relative} is already in this workspace."),
                "unsafe_path" | "absolute_path" | "reserved_path" => {
                    "Noura only adds attachments inside this workspace.".to_owned()
                }
                _ => "Noura couldn't add that attachment.".to_owned(),
            };
            AppError {
                code: error.code,
                message,
            }
        })?;
        self.rescan();
        self.poll();
        Ok(relative)
    }
}
