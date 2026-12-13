//! Whether the default Orb, which runs plain chats, asks before changes
//! (ADR 0009's `ask` mode) or only before consequential calls (`auto`).
//! Off, as it starts, a plain chat's reads and changes you can undo run
//! without asking, and Noura asks before anything else. On, it asks
//! before changes too. The default Orb has no file, so this device keeps
//! the choice in its app data beside the providers.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::store::JsonStore;

/// Where the choice lives in the app data.
const FILE: &str = "ai/chats.json";

#[derive(Debug, Serialize, Deserialize)]
struct Stored {
    #[serde(default = "off")]
    ask_before_changes: bool,
}

impl Default for Stored {
    fn default() -> Self {
        Self {
            ask_before_changes: off(),
        }
    }
}

/// Auto, as ADR 0009 starts every Orb.
fn off() -> bool {
    false
}

/// The choice and the file that holds it.
pub(crate) struct Asking {
    store: JsonStore<Stored>,
    ask_before_changes: bool,
}

impl Asking {
    /// The choice `app_data` holds, or off when it holds none or it
    /// can't be read.
    pub(crate) fn load(app_data: &Path) -> Self {
        let store = JsonStore::new(app_data.join(FILE), "the AI chats' choice to ask");
        let stored = store.load();
        Self {
            store,
            ask_before_changes: stored.ask_before_changes,
        }
    }

    pub(crate) fn ask_before_changes(&self) -> bool {
        self.ask_before_changes
    }

    /// Keep `on`, once its bytes are on disk.
    pub(crate) fn set_ask_before_changes(&mut self, on: bool) -> std::io::Result<()> {
        self.store.save(&Stored {
            ask_before_changes: on,
        })?;
        self.ask_before_changes = on;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_starts_off_and_reopens_as_it_was_saved() {
        let app_data = tempfile::tempdir().unwrap();
        let mut asking = Asking::load(app_data.path());
        assert!(!asking.ask_before_changes());
        asking.set_ask_before_changes(true).unwrap();
        assert!(Asking::load(app_data.path()).ask_before_changes());
        asking.set_ask_before_changes(false).unwrap();
        assert!(!Asking::load(app_data.path()).ask_before_changes());
    }

    #[test]
    fn an_unreadable_file_counts_as_off() {
        let app_data = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(app_data.path().join("ai")).unwrap();
        std::fs::write(app_data.path().join(FILE), b"not json").unwrap();
        assert!(!Asking::load(app_data.path()).ask_before_changes());
        std::fs::write(app_data.path().join(FILE), b"{}").unwrap();
        assert!(!Asking::load(app_data.path()).ask_before_changes());
    }
}
