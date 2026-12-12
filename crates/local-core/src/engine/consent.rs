//! Signed consent records: the grants in `.noura/grants/<orb-id>/` and the
//! call approvals in `.noura/approvals/<run-id>/` (docs/workspace-format/
//! v1.md, Grants). Only the kernel writes them, through these calls: the
//! objects interface, the model's file tools and the MCP server reach no
//! path under `.noura`. A record is written once and never changed, and a
//! write is durable before it returns. Sync carries both folders like any
//! workspace file.

use super::*;
use workspace_format::grants::{MAX_RECORD_BYTES, is_consent_file, is_consent_folder};

/// The operation name the reads and writes report.
pub(crate) const OPERATION: &str = "consent_record";

/// A consent record's file as it is on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsentFile {
    /// Its workspace-relative path.
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

impl WorkspaceEngine {
    /// Writes `bytes` as a new consent record at `relative_path`, a path
    /// [`is_consent_file`] accepts. Fails with `already_exists` when a file
    /// is there, so a record is never overwritten. Returns once the bytes
    /// and the folders they land in are on disk.
    pub fn write_consent_record(&self, relative_path: &str, bytes: &[u8]) -> Result<()> {
        if !is_consent_file(relative_path) {
            return Err(CoreError::validation(
                "invalid_path",
                "A consent record lives one folder down in .noura/grants or .noura/approvals",
                OPERATION,
            ));
        }
        if bytes.len() > MAX_RECORD_BYTES {
            return Err(CoreError::validation(
                "consent_record_too_large",
                "A consent record is limited to 8 KiB",
                OPERATION,
            ));
        }
        let path = resolve_for_write(&self.root, relative_path, OPERATION)?;
        let _changes = self.hold_changes();
        let guard = self.write_lock(OPERATION)?;
        if std::fs::symlink_metadata(&path).is_ok() {
            return Err(CoreError::new(
                "already_exists",
                ErrorCategory::Conflict,
                "A consent record already exists at this path",
                OPERATION,
            ));
        }
        let revision = markdown::revision(bytes);
        self.expect_own_write(relative_path, Some(&revision));
        if let Err(error) = synced::write_new(&path, relative_path, bytes) {
            self.forget_own_write(relative_path);
            return Err(error);
        }
        drop(guard);
        self.emit(
            "file:changed",
            EventSource::Application,
            serde_json::json!({ "paths": [relative_path] }),
        );
        Ok(())
    }

    /// The consent records in `folder`, such as an Orb's grants folder, by
    /// path. A missing folder holds none. Entries that aren't plain files,
    /// files above the record size and names [`is_consent_file`] refuses
    /// stay out; a file that lives only in the cloud fails with
    /// `file_not_downloaded`, so a grant never reads as missing while it
    /// downloads.
    pub fn read_consent_records(&self, folder: &str) -> Result<Vec<ConsentFile>> {
        if !is_consent_folder(folder) {
            return Err(CoreError::validation(
                "invalid_path",
                "Consent records live in .noura/grants or .noura/approvals",
                OPERATION,
            ));
        }
        let path = resolve_for_write(&self.root, folder, OPERATION)?;
        let entries = match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() => std::fs::read_dir(&path)
                .map_err(|error| CoreError::io(error, OPERATION, Some(folder)))?,
            Ok(_) => return Ok(Vec::new()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(CoreError::io(error, OPERATION, Some(folder))),
        };
        let mut records = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| CoreError::io(error, OPERATION, Some(folder)))?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if let Some(real) = placeholder_target(&name) {
                let relative = format!("{folder}/{real}");
                if is_consent_file(&relative) {
                    ensure_downloaded(&path.join(real), &relative, OPERATION)?;
                }
                continue;
            }
            let relative = format!("{folder}/{name}");
            if !is_consent_file(&relative) {
                continue;
            }
            match std::fs::symlink_metadata(entry.path()) {
                Ok(metadata) if metadata.is_file() && metadata.len() <= MAX_RECORD_BYTES as u64 => {
                    let bytes = read_downloaded(&entry.path(), &relative, OPERATION)?;
                    records.push(ConsentFile {
                        relative_path: relative,
                        bytes,
                    });
                }
                Ok(_) => {}
                Err(error) => return Err(CoreError::io(error, OPERATION, Some(&relative))),
            }
        }
        records.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
        Ok(records)
    }
}
