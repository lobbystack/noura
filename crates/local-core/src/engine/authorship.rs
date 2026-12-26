//! Who last wrote each file on this device, as the sync journal knows it:
//! device state rebuilt from the signed records, used by the Rule of Two to
//! tell a file another member edited (or one whose author can't be
//! established in a shared workspace) from one this account wrote.

use std::{collections::HashMap, sync::Arc};

/// One member of a synced workspace, with the label people see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub account: String,
    pub label: String,
}

/// What the engine knows of a file's author at a revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthorRecord {
    /// The journal has an entry for this exact revision.
    Known { account: Option<String> },
    /// The journal has no entry for the file.
    NoEntry,
    /// The file changed after the journal's last entry: your edit, or
    /// another app's.
    Changed,
}

/// The restricted folder a file belongs to, as the sync journal has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestrictedObject {
    /// The folder's domain, in hex.
    pub domain: String,
    /// Where the folder is, or `None` when sync lost track of it.
    pub folder: Option<String>,
}

/// The authorship state of one open workspace.
#[derive(Debug, Clone, Default)]
pub(crate) struct AuthorshipState {
    pub(crate) synced: bool,
    pub(crate) own: Option<String>,
    pub(crate) members: Vec<Person>,
    pub(crate) domains: HashMap<String, Vec<Person>>,
    pub(crate) files: HashMap<String, (String, Option<String>)>,
    /// The files of restricted folders, or none before anyone asked.
    pub(crate) restricted: Option<Arc<super::still_restricted::Known>>,
}

impl AuthorshipState {
    pub(crate) fn shared(&self) -> bool {
        self.members
            .iter()
            .any(|member| Some(&member.account) != self.own.as_ref())
    }

    pub(crate) fn label(&self, account: &str) -> String {
        self.members
            .iter()
            .find(|member| member.account == account)
            .map(|member| member.label.clone())
            .unwrap_or_else(|| {
                let short: String = account.chars().take(8).collect();
                format!("Account {short}")
            })
    }
}
