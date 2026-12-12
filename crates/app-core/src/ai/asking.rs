//! Whether a chat asks before the AI changes your workspace. On, as it
//! starts, Noura asks before each call to a tool that may change the
//! workspace; a tool whose manifest says it only reads, and that you
//! approved as one, never asks. Off, the model's tool calls run as it asks
//! for them. This device keeps the choice in its app data beside the
//! providers, as it keeps the other AI settings.

use std::{
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// Where the choice lives in the app data.
const FILE: &str = "ai/chats.json";

#[derive(Debug, Serialize, Deserialize)]
struct Stored {
    #[serde(default = "on")]
    ask_before_changes: bool,
}

impl Default for Stored {
    fn default() -> Self {
        Self {
            ask_before_changes: on(),
        }
    }
}

fn on() -> bool {
    true
}

/// The choice and the file that holds it.
pub(crate) struct Asking {
    file: PathBuf,
    ask_before_changes: bool,
}

impl Asking {
    /// The choice `app_data` holds, or on when it holds none or it can't
    /// be read.
    pub(crate) fn load(app_data: &Path) -> Self {
        let file = app_data.join(FILE);
        let stored: Stored = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            file,
            ask_before_changes: stored.ask_before_changes,
        }
    }

    pub(crate) fn ask_before_changes(&self) -> bool {
        self.ask_before_changes
    }

    /// Keep `on`, once its bytes are on disk.
    pub(crate) fn set_ask_before_changes(&mut self, on: bool) -> std::io::Result<()> {
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let stored = Stored {
            ask_before_changes: on,
        };
        let bytes = serde_json::to_vec_pretty(&stored).map_err(std::io::Error::other)?;
        let partial = self.file.with_extension("json.partial");
        let mut written = std::fs::File::create(&partial)?;
        written.write_all(&bytes)?;
        written.sync_all()?;
        drop(written);
        std::fs::rename(&partial, &self.file)?;
        self.ask_before_changes = on;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_starts_on_and_reopens_as_it_was_saved() {
        let app_data = tempfile::tempdir().unwrap();
        let mut asking = Asking::load(app_data.path());
        assert!(asking.ask_before_changes());
        asking.set_ask_before_changes(false).unwrap();
        assert!(!Asking::load(app_data.path()).ask_before_changes());
        asking.set_ask_before_changes(true).unwrap();
        assert!(Asking::load(app_data.path()).ask_before_changes());
    }

    #[test]
    fn an_unreadable_file_counts_as_on() {
        let app_data = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(app_data.path().join("ai")).unwrap();
        std::fs::write(app_data.path().join(FILE), b"not json").unwrap();
        assert!(Asking::load(app_data.path()).ask_before_changes());
        std::fs::write(app_data.path().join(FILE), b"{}").unwrap();
        assert!(Asking::load(app_data.path()).ask_before_changes());
    }
}
