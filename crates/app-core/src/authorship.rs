//! Who wrote a workspace file, from the sync journal's device state, and
//! the Rule of Two's file facts: a member's edit, an unknown author and a
//! networked command's download.

use std::collections::{BTreeSet, HashMap};
use std::io::ErrorKind;

use local_core::{AuthorRecord, ChatMessageKind, ChatMessageStatus};
use workspace_format::{
    orb::{self},
    run_log::{ChangeState, RunLog},
};

use crate::Workspace;

/// Who last wrote a file at its current revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Author {
    /// This account wrote it, on one of its devices, or another app
    /// changed it since a member wrote it.
    You,
    /// Another member's device signed the change that set its revision.
    Member(String),
    /// The workspace has another member, and this device can't tell who
    /// wrote the file.
    Unknown,
}

impl Workspace {
    /// Who last wrote the file at `path`: this account, another member
    /// (`Member(account)`), or `Unknown` when the workspace is shared and
    /// the journal can't establish the author. A file this device's own
    /// journal doesn't know in a workspace whose only member is you is
    /// yours.
    pub fn last_author(&self, path: &str) -> Author {
        let Some(revision) = self.file_revision(path) else {
            return if self.engine().shared_workspace() {
                Author::Unknown
            } else {
                Author::You
            };
        };
        match self.engine().author_of(path, &revision) {
            AuthorRecord::Known { account } => match account {
                Some(account) => {
                    let own = self
                        .engine()
                        .domain_readers(None)
                        .into_iter()
                        .find(|p| p.label == "You")
                        .map(|p| p.account);
                    if own.as_deref() == Some(account.as_str()) {
                        Author::You
                    } else {
                        // Another account signed this revision, even when
                        // that member was later removed from the workspace.
                        Author::Member(account)
                    }
                }
                None => {
                    if self.engine().shared_workspace() {
                        Author::Unknown
                    } else {
                        Author::You
                    }
                }
            },
            // Your later edit, in Noura or another app, makes it yours
            // again.
            AuthorRecord::Changed => Author::You,
            AuthorRecord::NoEntry => {
                if self.engine().shared_workspace() {
                    Author::Unknown
                } else {
                    Author::You
                }
            }
        }
    }

    fn file_revision(&self, path: &str) -> Option<String> {
        let bytes = std::fs::read(self.engine().root().join(path)).ok()?;
        Some(workspace_format::revision(&bytes))
    }

    /// The label `account` shows as in this workspace's membership.
    pub fn member_label(&self, account: &str) -> String {
        self.engine().member_label(account)
    }

    /// Whether the file at `path` at its current revision was written by a
    /// command that reached the network, or downloaded by the Orb's
    /// browser: the run records' activity logs say which call wrote the
    /// revision, and its result says whether the command reached the
    /// network.
    pub fn is_download(&self, path: &str) -> bool {
        let Some(revision) = self.file_revision(path) else {
            return false;
        };
        let Ok(objects) = self.engine().list_objects(orb::ORB_RUN_TYPE) else {
            return false;
        };
        for object in objects {
            let Ok(run) = orb::read_orb_run(&object) else {
                continue;
            };
            let log = RunLog::parse(&run.log);
            let change = log.changes().rev().find(|change| {
                change.path == path
                    && change.after.as_deref() == Some(revision.as_str())
                    && change.state == ChangeState::Done
            });
            let Some(change) = change else {
                continue;
            };
            let Ok(read) = self.engine().read_chat(&run.chat_id) else {
                continue;
            };
            // Map each call's idempotency key to its call ID and tool.
            let mut step = 0u32;
            let mut by_key: HashMap<String, (String, String)> = HashMap::new();
            let mut results: HashMap<String, String> = HashMap::new();
            for message in &read.messages {
                if message.run_id != run.id {
                    continue;
                }
                match message.kind {
                    ChatMessageKind::Assistant
                        if matches!(
                            message.status,
                            ChatMessageStatus::Completed | ChatMessageStatus::Cancelled
                        ) =>
                    {
                        step += 1;
                    }
                    ChatMessageKind::ToolCall => {
                        if let (Some(call), Some(name)) =
                            (&message.tool_call_id, &message.tool_name)
                        {
                            by_key.insert(
                                orb::call_key(&run.id, step, call),
                                (call.clone(), name.clone()),
                            );
                        }
                    }
                    ChatMessageKind::ToolResult => {
                        if let Some(call) = &message.tool_call_id {
                            results.insert(call.clone(), message.content.clone());
                        }
                    }
                    _ => {}
                }
            }
            let Some((call, tool)) = by_key.get(&change.key) else {
                continue;
            };
            if tool != "bash" {
                continue;
            }
            let Some(result) = results.get(call) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(result) else {
                continue;
            };
            let untrusted = value.get("untrusted").and_then(serde_json::Value::as_str);
            let reached = value
                .pointer("/network/reached")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|reached| !reached.is_empty());
            if untrusted == Some("command") && reached {
                return true;
            }
        }
        false
    }

    /// Whether the workspace syncs and a file at `target` has more readers
    /// than a file at `source`: the labels of the members who gain access,
    /// or none when the target's readers are already among the source's.
    pub fn readers_gained(&self, source: &str, target: &str) -> Option<Vec<String>> {
        if !self.engine().workspace_syncs() {
            return None;
        }
        let source_readers: BTreeSet<String> = self
            .domain_readers(source)
            .into_iter()
            .map(|person| person.account)
            .collect();
        let target_readers = self.domain_readers(target);
        let gained: Vec<String> = target_readers
            .iter()
            .filter(|person| !source_readers.contains(&person.account))
            .map(|person| person.label.clone())
            .collect();
        (!gained.is_empty()).then_some(gained)
    }

    fn domain_readers(&self, path: &str) -> Vec<local_core::Person> {
        let Some(domain) = self.path_domain(path) else {
            return self.engine().domain_readers(None);
        };
        self.engine().domain_readers(Some(&domain))
    }

    /// The restricted folder `path` is in, or is. A file that left one stays
    /// in it until you confirm the move, as sync keeps the file for the
    /// folder's readers until then.
    pub(crate) fn restricted_folder(&self, path: &str) -> std::io::Result<Option<String>> {
        let marked = self.marked_folder(path)?;
        let Some(object) = self
            .object_id_at(path)
            .and_then(|id| self.engine().restricted_object(&id))
        else {
            return Ok(marked);
        };
        // The folder moved with the file, and sync hasn't looked yet.
        if marked.is_some() && self.path_domain(path).as_ref() == Some(&object.domain) {
            return Ok(marked);
        }
        match object.folder {
            Some(folder)
                if path.starts_with(&format!("{folder}/"))
                    || self.marked_folder(&folder)?.as_ref() == Some(&folder) =>
            {
                Ok(Some(folder))
            }
            _ => Err(std::io::Error::other(
                "the file's restricted folder is gone",
            )),
        }
    }

    /// The stable ID in the file at `path`, if it holds an object.
    fn object_id_at(&self, path: &str) -> Option<String> {
        if !self.engine().has_restricted_objects() {
            return None;
        }
        let (bytes, _) = self.engine().read_file(path, 16 << 20).ok()?;
        match local_core::parse_markdown(path, &bytes) {
            local_core::ParsedMarkdown::Managed(object) => Some(object.id),
            _ => None,
        }
    }

    /// The nearest folder above `path`, or `path` itself, that holds a
    /// `.noura-domain` marker. A marker nobody can parse, or one iCloud
    /// hasn't downloaded, still restricts its folder.
    fn marked_folder(&self, path: &str) -> std::io::Result<Option<String>> {
        let mut folder = path;
        loop {
            for marker in workspace_format::DOMAIN_MARKERS {
                match std::fs::symlink_metadata(self.engine().root().join(folder).join(marker)) {
                    Ok(_) => return Ok(Some(folder.to_owned())),
                    // `path` itself may be a file, or not exist yet.
                    Err(error)
                        if matches!(
                            error.kind(),
                            ErrorKind::NotFound | ErrorKind::NotADirectory
                        ) => {}
                    Err(error) => return Err(error),
                }
            }
            match folder.rsplit_once('/') {
                Some((parent, _)) => folder = parent,
                // The top of the workspace can't be restricted.
                None => return Ok(None),
            }
        }
    }

    /// The restricted domain `path` sits in, by the nearest `.noura-domain`
    /// marker above it.
    fn path_domain(&self, path: &str) -> Option<String> {
        let mut folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        loop {
            let marker = if folder.is_empty() {
                ".noura-domain".to_owned()
            } else {
                format!("{folder}/.noura-domain")
            };
            if let Ok(bytes) = std::fs::read(self.engine().root().join(marker))
                && let Some(domain) = sync_protocol::records::parse_marker(&bytes)
            {
                return Some(domain.to_hex());
            }
            if folder.is_empty() {
                return None;
            }
            folder = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
        }
    }
}
