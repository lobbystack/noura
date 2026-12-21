//! Who widened an Orb from this device without signing for it: a plugin
//! through `update-orb`, or one of the Orb's own runs. The review sheet
//! names them in its reason. Each note holds the capabilities the edit
//! left, by hash, so it names its author only while the Orb's file still
//! asks for exactly that. An edit from another app or another device has
//! no note, and the sheet says someone changed the Orb.
//!
//! The notes are a convenience of this device, kept in its app data; a
//! lost file only makes the sheet say "Someone".

use std::{collections::BTreeMap, path::Path};

use serde::{Deserialize, Serialize};
use sync_protocol::types::to_hex;
use workspace_format::orb::Capabilities;

use crate::{grants::Author, store::JsonStore};

/// Where the notes live in the app data.
const FILE: &str = "ai/orb-edits.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Note {
    /// BLAKE3 of the capabilities the edit left, in hex.
    capabilities: String,
    author: Author,
}

/// The notes and the file that holds them.
pub(crate) struct Edits {
    store: JsonStore<BTreeMap<String, Note>>,
}

fn key(workspace: &str, orb: &str) -> String {
    format!("{workspace}|{orb}")
}

impl Edits {
    pub(crate) fn load(app_data: &Path) -> Self {
        Self {
            store: JsonStore::new(app_data.join(FILE), "who widened each Orb"),
        }
    }

    /// Note that `author` left the Orb `orb` of `workspace` asking for
    /// `capabilities`.
    pub(crate) fn note(
        &self,
        workspace: &str,
        orb: &str,
        capabilities: &Capabilities,
        author: Author,
    ) {
        let note = Note {
            capabilities: to_hex(&capabilities.hash()),
            author,
        };
        let saved = self.store.update(|notes| {
            let key = key(workspace, orb);
            if notes.get(&key) == Some(&note) {
                return false;
            }
            notes.insert(key, note);
            true
        });
        if let Err(error) = saved {
            tracing::warn!(%error, "who widened an Orb wasn't noted");
        }
    }

    /// Who left the Orb `orb` of `workspace` asking for `capabilities`, if
    /// this device noted it.
    pub(crate) fn author(
        &self,
        workspace: &str,
        orb: &str,
        capabilities: &Capabilities,
    ) -> Option<Author> {
        let notes = self.store.load();
        let note = notes.get(&key(workspace, orb))?;
        (note.capabilities == to_hex(&capabilities.hash())).then(|| note.author.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capabilities(tools: &[&str]) -> Capabilities {
        Capabilities {
            tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
            reads: Vec::new(),
            writes: Vec::new(),
            triggers: Vec::new(),
            network: Vec::new(),
            connectors: Vec::new(),
            env: Vec::new(),
            code: false,
            browser: false,
            full_access: false,
            approval: workspace_format::orb::ApprovalMode::Auto,
            provider: None,
        }
    }

    #[test]
    fn a_note_names_its_author_only_while_the_file_asks_for_the_same() {
        let app_data = tempfile::tempdir().unwrap();
        let edits = Edits::load(app_data.path());
        let wider = capabilities(&["tasks__*"]);
        edits.note("ws", "orb_1", &wider, Author::Named("Tasks".into()));

        let reopened = Edits::load(app_data.path());
        assert_eq!(
            reopened.author("ws", "orb_1", &wider),
            Some(Author::Named("Tasks".into()))
        );
        assert_eq!(
            reopened.author("ws", "orb_1", &capabilities(&["mail__*"])),
            None
        );
        assert_eq!(reopened.author("other", "orb_1", &wider), None);
    }
}
