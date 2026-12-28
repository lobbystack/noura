//! Duplicating a file. The copy of a note, task or project gets a new ID so
//! both files keep their own identity; any other file is copied byte for byte.

use super::*;

impl WorkspaceEngine {
    /// Copy the file at `from` to `to`, which must not exist yet. A file
    /// this device hasn't downloaded from the cloud fails with
    /// `file_not_downloaded`, unread.
    ///
    /// A managed object's copy is a new object with a fresh ID, the same
    /// properties and body, and a title that follows the new file name. Any
    /// other file, including idless Markdown, is copied byte for byte. What
    /// waits for your answer in the file waits in the copy too. The copy
    /// is durable before this returns, and an index that can't follow
    /// catches up on the next read instead of failing the copy.
    pub fn copy_file(&self, from: &str, to: &str) -> Result<()> {
        let operation = "file_copy";
        let source = resolve_for_write(&self.root, from, operation)?;
        let destination = resolve_for_write(&self.root, to, operation)?;
        // Reading a file that lives only in the cloud would start a
        // download and block.
        ensure_downloaded(&source, from, operation)?;
        let metadata = std::fs::symlink_metadata(&source)
            .map_err(|error| CoreError::io(error, operation, Some(from)))?;
        if !metadata.is_file() {
            return Err(CoreError::validation(
                "file_not_found",
                "The source is not a file in this workspace",
                operation,
            ));
        }
        if std::fs::symlink_metadata(&destination).is_ok() {
            return Err(copy_destination_exists(operation));
        }
        let bytes = read_downloaded(&source, from, operation)?;
        if let ParsedMarkdown::Managed(object) = markdown::parse_markdown(from, &bytes) {
            let title = file_stem(to);
            let waits = self.note_copy(from, to)?;
            self.create_object(CreateObjectInput {
                object_type: object.object_type,
                title: if title.trim().is_empty() {
                    object.title
                } else {
                    title
                },
                body: object.body,
                relative_path: Some(to.to_owned()),
                properties: object.properties,
            })?;
            if waits {
                self.wrote_typed(to);
            }
            return Ok(());
        }
        // Held until the walk below has indexed the copy.
        let _changes = self.hold_changes();
        let guard = self.write_lock(operation)?;
        // Checked again under the lock so a concurrent writer can't be
        // overwritten between the first check and the write.
        if std::fs::symlink_metadata(&destination).is_ok() {
            return Err(copy_destination_exists(operation));
        }
        let relative = destination.strip_prefix(&self.root).map_err(|_| {
            CoreError::validation(
                "unsafe_path",
                "The destination is outside the workspace",
                operation,
            )
        })?;
        let copy = normalized_relative_path(&self.root, &destination, operation)?;
        let waits = self.note_copy(from, &copy)?;
        self.expect_own_write(&copy, Some(&markdown::revision(&bytes)));
        atomic_write(&self.root, relative, &bytes, operation)
            .inspect_err(|_| self.forget_own_write(&copy))?;
        if waits {
            self.wrote_typed(&copy);
        }
        drop(guard);
        self.reconcile_after_change(operation, Some(std::slice::from_ref(&copy)));
        self.announce_own_change(&[&copy]);
        Ok(())
    }
}

fn copy_destination_exists(operation: &str) -> CoreError {
    CoreError::new(
        "path_exists",
        ErrorCategory::Conflict,
        "A file already exists at the destination",
        operation,
    )
}
