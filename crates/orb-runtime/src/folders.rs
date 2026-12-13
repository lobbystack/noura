//! Each run's folders in the app data folder.
//!
//! ```text
//! <app data>/runs/<run-id>/
//!     scratch/          $NOURA_SCRATCH, the working folder
//!         .home/        $HOME
//!         .tmp/         $TMPDIR, and TEMP and TMP on Windows
//! ```
//!
//! The scratch folder is the only place a sandboxed command can write. It
//! belongs to the device: a run that moves carries it as an archive
//! (ADR 0013), and nothing in it is a workspace file.

use std::path::{Path, PathBuf};

use crate::error::RuntimeError;

/// The longest run ID the runtime accepts.
pub const MAX_RUN_ID_LEN: usize = 64;

/// The folders of one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFolders {
    run_id: String,
    root: PathBuf,
    scratch: PathBuf,
    home: PathBuf,
    tmp: PathBuf,
}

impl RunFolders {
    /// Creates the run's folders under `app_data`, or reuses them when they
    /// exist, as they do when a run resumes.
    pub fn create(app_data: &Path, run_id: &str) -> Result<Self, RuntimeError> {
        if !valid_run_id(run_id) {
            return Err(RuntimeError::InvalidRunId(run_id.to_owned()));
        }
        let root = app_data.join("runs").join(run_id);
        let scratch = root.join("scratch");
        for folder in [scratch.join(".home"), scratch.join(".tmp")] {
            std::fs::create_dir_all(&folder)
                .map_err(RuntimeError::io("couldn't create the run's folders"))?;
        }
        // The sandboxes match real paths, so the folder is resolved first:
        // macOS's /var is /private/var, and a Windows path can hold short
        // 8.3 names such as RUNNER~1 that ProcessContainer's grants don't
        // match.
        let root =
            real_path(&root).map_err(RuntimeError::io("couldn't resolve the run's folder"))?;
        let scratch = root.join("scratch");
        Ok(Self {
            run_id: run_id.to_owned(),
            home: scratch.join(".home"),
            tmp: scratch.join(".tmp"),
            scratch,
            root,
        })
    }

    /// The run's ID.
    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    /// `runs/<run-id>` in the app data folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The scratch folder: `$NOURA_SCRATCH` and the working folder.
    pub fn scratch(&self) -> &Path {
        &self.scratch
    }

    /// `$HOME` inside the scratch folder.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The temporary folder inside the scratch folder.
    pub fn tmp(&self) -> &Path {
        &self.tmp
    }
}

/// The path with symlinks and short names resolved. On Windows,
/// `canonicalize` returns a `\\?\` path, which ProcessContainer's grants
/// don't take, so the prefix goes when the path fits without it.
pub(crate) fn real_path(path: &Path) -> std::io::Result<PathBuf> {
    let real = std::fs::canonicalize(path)?;
    #[cfg(windows)]
    {
        let text = real.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return Ok(PathBuf::from(format!(r"\\{rest}")));
        }
        if let Some(rest) = text.strip_prefix(r"\\?\")
            && rest.as_bytes().get(1) == Some(&b':')
        {
            return Ok(PathBuf::from(rest));
        }
    }
    Ok(real)
}

/// Whether an ID can name a folder: 1 to 64 ASCII letters, digits, `-`
/// or `_`. Run IDs and Orb IDs follow it.
pub(crate) fn valid_id(id: &str) -> bool {
    valid_run_id(id)
}

fn valid_run_id(run_id: &str) -> bool {
    !run_id.is_empty()
        && run_id.len() <= MAX_RUN_ID_LEN
        && run_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::valid_run_id;

    #[test]
    fn run_ids_cant_leave_the_runs_folder() {
        assert!(valid_run_id("01JF0Z8K2Q-run_1"));
        for bad in ["", "..", "a/b", "a\\b", ".", "é", &"a".repeat(65)] {
            assert!(!valid_run_id(bad), "{bad:?}");
        }
    }
}
