//! The writes a run's file tools make, and the paths they may never
//! reach.
//!
//! `noura__write` and `noura__edit` change text files only through these
//! calls, and so will the write-back of commands that run in a stage
//! (ADR 0011): both share one refusal list and one revision check.
//!
//! **Refusals.** [`WorkspaceEngine::check_agent_write`] refuses, with
//! `path_not_writable` and a `reason` in the error's details:
//!
//! - an empty, absolute or non-normal path, or one with `..`, a
//!   backslash or a control character (`invalid`, `absolute`,
//!   `traversal`)
//! - any part that starts with a dot, so `.agents`, `.noura`, `.git` and
//!   every other hidden folder (`hidden`), and the generated folders
//!   `node_modules` and `target` at the top (`reserved`)
//! - the `Chats` folder, which holds chats, their plans and their run
//!   records (`chat`)
//! - `AGENTS.md` and `AGENTS.override.md` at any level, in any letter
//!   case (`agents_md`)
//! - a file that isn't Markdown or plain text (`file_type`)
//! - a path through a symlink, or a folder (`symlink`, `folder`)
//! - a file the workspace's Ignored files list hides (`ignored`)
//! - a file, or new text, whose frontmatter declares an Orb, a run
//!   record, a chat or a chat message, even when the rest of the
//!   frontmatter is malformed (`protected_type`)
//!
//! Whether a path lies inside an Orb's `writes` is the caller's question:
//! the kernel asks you first for a write outside them.
//!
//! **Revisions.** A write names the revision of the file it last read, or
//! none for a file that doesn't exist yet. A file whose bytes no longer
//! hold that revision, one that appeared, or one that went, fails with
//! `file_changed` and the file's current revision, or `null`, in the
//! details' `currentRevision`, and nothing changes. The check runs again
//! as the new bytes replace the old ones, so an edit from another app
//! between the two still wins.
//!
//! **Identity.** A managed note keeps its stable ID and type: text
//! without frontmatter replaces only its body; frontmatter that leaves
//! out `id` or `type` gets the note's own; and a write or an edit that
//! names another ID or type fails with `identity_changed`, or with
//! `frontmatter_invalid` when the new frontmatter isn't valid. A new file
//! may not take an ID another file holds (`duplicate_id`).
//!
//! Each write logs its change in the run's activity log first, when a run
//! scope is open on the thread, and returns once the bytes are on disk.

use super::*;
use workspace_format::text_edit::{EditError, TextEdit, apply_edits};

const OPERATION: &str = "agent_write";

/// The error code of a path a run's file tools may not write.
pub const PATH_NOT_WRITABLE: &str = "path_not_writable";

/// The object types no file tool writes.
const PROTECTED_TYPES: &[&str] = &["orb", "orb-run", "chat", "chat-message"];

/// What a write left on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextWritten {
    pub relative_path: String,
    /// The file's revision now.
    pub revision: String,
    /// The write created the file.
    pub created: bool,
    /// The stable ID of the object the file holds, when it holds one.
    pub object_id: Option<String>,
}

pub(super) fn not_writable(reason: &str, message: &str) -> CoreError {
    let mut error = CoreError::new(
        PATH_NOT_WRITABLE,
        ErrorCategory::Permission,
        message,
        OPERATION,
    );
    error.details = Some(serde_json::json!({ "reason": reason }));
    error
}

fn file_changed(current: Option<String>) -> CoreError {
    let mut error = CoreError::new(
        "file_changed",
        ErrorCategory::Conflict,
        "The file changed since it was last read",
        OPERATION,
    );
    error.details = Some(serde_json::json!({ "currentRevision": current }));
    error
}

fn edit_error(error: &EditError) -> CoreError {
    let mut details = serde_json::json!({});
    if let Some(edit) = error.edit() {
        details["edit"] = serde_json::json!(edit);
    }
    if let EditError::NotUnique { count, .. } = error {
        details["count"] = serde_json::json!(count);
    }
    let mut core = CoreError::new(
        error.code(),
        ErrorCategory::Validation,
        error.to_string(),
        OPERATION,
    );
    core.details = Some(details);
    core
}

/// Why the name rules refuse `relative`, as the reason code and words,
/// before any file is looked at.
pub fn agent_path_refusal(relative: &str) -> Option<(&'static str, &'static str)> {
    if relative.is_empty() {
        return Some(("invalid", "Name a file."));
    }
    if relative.chars().any(|ch| ch.is_control() || ch == '\\') {
        return Some(("invalid", "That path holds characters a file name can't."));
    }
    let drive = relative.as_bytes().get(1) == Some(&b':');
    if relative.starts_with('/') || drive {
        return Some((
            "absolute",
            "Name a file inside the workspace, not an absolute path.",
        ));
    }
    let parts: Vec<&str> = relative.split('/').collect();
    if parts.iter().any(|part| matches!(*part, "" | "." | "..")) {
        return Some(("traversal", "Name a file inside the workspace."));
    }
    if parts.iter().any(|part| part.starts_with('.')) {
        return Some((
            "hidden",
            "Hidden folders such as .agents and .noura can't be written.",
        ));
    }
    // The names as a disk that ignores case compares them.
    let first = workspace_format::name_key(parts[0]);
    if matches!(first.as_str(), "node_modules" | "target") {
        return Some(("reserved", "That folder holds generated files."));
    }
    if parts.len() > 1 && first == "chats" {
        return Some(("chat", "Chats and their plans can't be written."));
    }
    if workspace_format::is_instruction_path(relative) {
        return Some(("agents_md", "AGENTS.md files are your instructions."));
    }
    if !crate::text_files::is_markdown_text(relative) && !crate::is_plain_text_path(relative) {
        return Some(("file_type", "Only Markdown and text files can be written."));
    }
    None
}

/// Whether `bytes` declare a type no file tool writes.
pub(super) fn protected(bytes: &[u8]) -> bool {
    workspace_format::declared_type(bytes)
        .is_some_and(|declared| PROTECTED_TYPES.contains(&declared.as_str()))
}

impl WorkspaceEngine {
    /// Whether a run's file tools may write `relative`: `Ok` or
    /// `path_not_writable` with its reason, as the module explains.
    pub fn check_agent_write(&self, relative: &str) -> Result<()> {
        if let Some((reason, message)) = agent_path_refusal(relative) {
            return Err(not_writable(reason, message));
        }
        crate::path::validate_relative(relative, OPERATION)
            .map_err(|_| not_writable("reserved", "That folder can't be written."))?;
        let path = resolve_for_write(&self.root, relative, OPERATION)
            .map_err(|_| not_writable("symlink", "That path goes through a symlink."))?;
        if path.is_dir() {
            return Err(not_writable("folder", "That path is a folder."));
        }
        if !self.is_visible_file(relative)? {
            return Err(not_writable(
                "ignored",
                "The workspace's Ignored files list hides that file.",
            ));
        }
        if std::fs::symlink_metadata(&path).is_ok()
            && read_downloaded(&path, relative, OPERATION).is_ok_and(|bytes| protected(&bytes))
        {
            return Err(not_writable(
                "protected_type",
                "Orbs, run records and chats can't be written.",
            ));
        }
        Ok(())
    }

    /// Replace the text file `relative` with `text`, given with LF line
    /// endings, or create it. `expected` is the revision the caller last
    /// read, or none for a file that doesn't exist yet. An existing file
    /// keeps its byte-order mark and the line endings of its unchanged
    /// lines, and a managed note its identity, as the module explains.
    pub fn write_text_checked(
        &self,
        relative: &str,
        text: &str,
        expected: Option<&str>,
    ) -> Result<TextWritten> {
        self.check_agent_write(relative)?;
        let path = resolve_for_write(&self.root, relative, OPERATION)?;
        let guard = self.write_lock(OPERATION)?;
        let current = current_bytes(&path, relative)?;
        check_expected(current.as_deref(), expected)?;
        let next = match &current {
            Some(bytes) => replaced(relative, bytes, text)?,
            None => text.replace("\r\n", "\n").into_bytes(),
        };
        let next = self.settle_identity(relative, current.as_deref(), next, true)?;
        self.commit_text(relative, current.as_deref(), &next, guard)
    }

    /// Apply `edits` to the text file `relative`, whose revision the
    /// caller last read as `expected`. Each old text must match exactly
    /// once; every byte outside the replaced ranges stays as it was.
    pub fn edit_text_checked(
        &self,
        relative: &str,
        edits: &[TextEdit],
        expected: &str,
    ) -> Result<TextWritten> {
        self.check_agent_write(relative)?;
        let path = resolve_for_write(&self.root, relative, OPERATION)?;
        let guard = self.write_lock(OPERATION)?;
        let current = current_bytes(&path, relative)?;
        check_expected(current.as_deref(), Some(expected))?;
        let Some(bytes) = current else {
            return Err(file_changed(None));
        };
        let next = apply_edits(&bytes, edits).map_err(|error| edit_error(&error))?;
        let next = self.settle_identity(relative, Some(&bytes), next, false)?;
        self.commit_text(relative, Some(&bytes), &next, guard)
    }

    /// `after`, the new bytes of `relative`, once they keep the identity
    /// of the note `before` holds: with its `id` and `type` added when
    /// `fill` allows and the frontmatter leaves them out. Fails when they
    /// name another identity, a protected type or an ID another file
    /// holds.
    pub(super) fn settle_identity(
        &self,
        relative: &str,
        before: Option<&[u8]>,
        after: Vec<u8>,
        fill: bool,
    ) -> Result<Vec<u8>> {
        if protected(&after) {
            return Err(not_writable(
                "protected_type",
                "Orbs, run records and chats can't be written.",
            ));
        }
        if !crate::text_files::is_markdown_text(relative) {
            return Ok(after);
        }
        let identity_changed = || {
            CoreError::new(
                "identity_changed",
                ErrorCategory::Identity,
                "A write can't change a note's id or type",
                OPERATION,
            )
        };
        let old = before.and_then(|bytes| match markdown::parse_markdown(relative, bytes) {
            ParsedMarkdown::Managed(object) => Some(object),
            _ => None,
        });
        match (old, markdown::parse_markdown(relative, &after)) {
            (Some(old), ParsedMarkdown::Managed(new)) => {
                if new.id == old.id && new.object_type == old.object_type {
                    Ok(after)
                } else {
                    Err(identity_changed())
                }
            }
            (Some(old), parsed) => {
                // An id or a type the new frontmatter names, valid or not.
                let named = |key: &str, held: &str| {
                    workspace_format::declared_property(&after, key)
                        .is_some_and(|value| value != held)
                };
                if named("id", &old.id) || named("type", &old.object_type) {
                    return Err(identity_changed());
                }
                let filled = fill
                    .then(|| with_identity(&after, &old.id, &old.object_type))
                    .flatten();
                match filled
                    .as_deref()
                    .map(|bytes| markdown::parse_markdown(relative, bytes))
                {
                    Some(ParsedMarkdown::Managed(new))
                        if new.id == old.id && new.object_type == old.object_type =>
                    {
                        Ok(filled.unwrap_or_default())
                    }
                    Some(ParsedMarkdown::Malformed { .. }) => Err(CoreError::new(
                        "frontmatter_invalid",
                        ErrorCategory::Parse,
                        "The new frontmatter isn't valid, so the note would lose its id",
                        OPERATION,
                    )),
                    _ if matches!(parsed, ParsedMarkdown::Malformed { .. }) => Err(CoreError::new(
                        "frontmatter_invalid",
                        ErrorCategory::Parse,
                        "The new frontmatter isn't valid, so the note would lose its id",
                        OPERATION,
                    )),
                    _ => Err(identity_changed()),
                }
            }
            (None, ParsedMarkdown::Managed(new)) => {
                let elsewhere = self
                    .read_object(&new.id)
                    .is_ok_and(|held| held.relative_path != relative);
                if elsewhere {
                    let mut error = CoreError::new(
                        "duplicate_id",
                        ErrorCategory::Identity,
                        "Another file holds that id",
                        OPERATION,
                    );
                    error.object_id = Some(new.id);
                    return Err(error);
                }
                Ok(after)
            }
            (None, _) => {
                if workspace_format::declared_property(&after, "id").is_none()
                    && let Some(object_type) = workspace_format::declared_type(&after)
                        .filter(|declared| valid_object_type(declared))
                {
                    let id = format!(
                        "{object_type}_{}",
                        ulid::Ulid::new().to_string().to_lowercase()
                    );
                    if let Some(filled) = with_identity(&after, &id, &object_type)
                        && matches!(
                            markdown::parse_markdown(relative, &filled),
                            ParsedMarkdown::Managed(object) if object.id == id
                        )
                    {
                        return Ok(filled);
                    }
                }
                Ok(after)
            }
        }
    }

    /// Log the change of `relative` from `before` to `after`, write
    /// `after` once the file still holds `before`, and index it.
    fn commit_text(
        &self,
        relative: &str,
        before: Option<&[u8]>,
        after: &[u8],
        guard: WorkspaceLock<'_>,
    ) -> Result<TextWritten> {
        let revision = markdown::revision(after);
        let expected = before.map(markdown::revision);
        let logged = self.log_change(relative, before, Some(after))?;
        self.expect_own_write(relative, Some(&revision));
        atomic_write_checked(
            &self.root,
            Path::new(relative),
            after,
            expected.as_deref(),
            OPERATION,
        )
        .inspect_err(|_| {
            self.forget_own_write(relative);
            self.unlog_change(logged);
        })?;
        self.wrote_typed(relative);
        let created = before.is_none();
        if created {
            drop(guard);
            self.reconcile_after_change(OPERATION, Some(&[relative.to_owned()]));
            self.announce_own_change(&[relative]);
        } else {
            self.reindex_raw_markdown(relative, after, OPERATION)?;
            drop(guard);
            self.emit(
                "file:changed",
                EventSource::Application,
                serde_json::json!({ "paths": [relative] }),
            );
            self.emit(
                "search:index-updated",
                EventSource::Application,
                serde_json::json!({ "paths": [relative] }),
            );
        }
        let object_id = match markdown::parse_markdown(relative, after) {
            ParsedMarkdown::Managed(object) => Some(object.id),
            _ => None,
        };
        Ok(TextWritten {
            relative_path: relative.to_owned(),
            revision,
            created,
            object_id,
        })
    }
}

/// The bytes at `path`, or none when nothing is there.
fn current_bytes(path: &Path, relative: &str) -> Result<Option<Vec<u8>>> {
    ensure_downloaded(path, relative, OPERATION)?;
    match std::fs::symlink_metadata(path) {
        Ok(_) => read_downloaded(path, relative, OPERATION).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(CoreError::io(error, OPERATION, Some(relative))),
    }
}

/// Whether the file, holding `current`, is the one the caller read as
/// `expected`.
fn check_expected(current: Option<&[u8]>, expected: Option<&str>) -> Result<()> {
    let revision = current.map(markdown::revision);
    if revision.as_deref() == expected {
        Ok(())
    } else {
        Err(file_changed(revision))
    }
}

/// What kind of instruction or agent file a review-gated proposal touches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposalKind {
    Skill { name: String },
    AgentsMd,
    Orb { folder: String },
}

impl WorkspaceEngine {
    /// Classify a path for review-gated self-extension proposals.
    /// Accepts only `.agents/skills/<name>/...`, `AGENTS.md` /
    /// `AGENTS.override.md` (outside hidden folders and `Chats/`), and
    /// `Orbs/<name>/<name>.md` (or its `Memory.md` / `Heartbeat.md`).
    /// Never accepts `.noura/`, `.git/`, `Chats/`, symlinks, or traversal.
    pub fn classify_proposal_path(&self, relative: &str) -> Result<ProposalKind> {
        let relative = relative.trim();
        if relative.is_empty() || relative.chars().any(|ch| ch.is_control() || ch == '\\') {
            return Err(not_writable("invalid", "Name a file inside the workspace."));
        }
        let drive = relative.as_bytes().get(1) == Some(&b':');
        if relative.starts_with('/') || drive {
            return Err(not_writable(
                "absolute",
                "Name a file inside the workspace.",
            ));
        }
        let parts: Vec<&str> = relative.split('/').collect();
        if parts.iter().any(|part| matches!(*part, "" | "." | "..")) {
            return Err(not_writable(
                "traversal",
                "Name a file inside the workspace.",
            ));
        }
        let _ = resolve_for_write(&self.root, relative, OPERATION)?;
        let kind = if parts.len() >= 4
            && parts[0] == ".agents"
            && parts[1] == "skills"
            && workspace_format::skill::valid_skill_name(parts[2])
            && !parts[3..].iter().any(|part| part.starts_with('.'))
        {
            ProposalKind::Skill {
                name: parts[2].to_owned(),
            }
        } else if !parts.iter().any(|part| part.starts_with('.'))
            && !(parts.len() > 1 && parts[0].eq_ignore_ascii_case("Chats"))
            && !matches!(parts[0], "node_modules" | "target")
            && parts.last().is_some_and(|name| {
                name.eq_ignore_ascii_case("AGENTS.md")
                    || name.eq_ignore_ascii_case("AGENTS.override.md")
            })
        {
            ProposalKind::AgentsMd
        } else if parts.len() == 3
            && parts[0] == workspace_format::orb::ORBS_FOLDER
            && !parts[1].starts_with('.')
            && (parts[2] == format!("{}.md", parts[1])
                || parts[2] == workspace_format::orb::MEMORY_FILE
                || parts[2] == workspace_format::orb::HEARTBEAT_FILE)
        {
            ProposalKind::Orb {
                folder: format!("{}/{}", parts[0], parts[1]),
            }
        } else {
            return Err(not_writable(
                "proposal_disallowed",
                "Proposals can only update skills in .agents/skills, AGENTS.md, or Orbs.",
            ));
        };
        Ok(kind)
    }

    /// Read the current UTF-8 text and revision of a proposal target, if it
    /// exists. Refuses symlinks and disallowed proposal paths.
    pub fn read_proposal_target(
        &self,
        relative: &str,
    ) -> Result<(ProposalKind, Option<(String, String)>)> {
        let kind = self.classify_proposal_path(relative)?;
        let target = resolve_for_write(&self.root, relative, OPERATION)?;
        let existing = match current_bytes(&target, relative)? {
            Some(bytes) => {
                let text = String::from_utf8(bytes).map_err(|_| {
                    CoreError::new(
                        "not_text",
                        ErrorCategory::Validation,
                        "That file isn't UTF-8 text",
                        OPERATION,
                    )
                })?;
                let revision = markdown::revision(text.as_bytes());
                Some((text, revision))
            }
            None => None,
        };
        Ok((kind, existing))
    }

    /// Atomically apply a user-approved self-extension proposal, refusing
    /// stale revisions, symlinks, invalid skills, or invalid Orb files. The
    /// run that wrote it read `sources`: the approval says nothing about
    /// who else reads the file, so it waits for that answer.
    pub fn apply_proposal_write(
        &self,
        relative: &str,
        content: &str,
        expected_revision: Option<&str>,
        sources: &[Source],
    ) -> Result<(ProposalKind, TextWritten)> {
        let kind = self.classify_proposal_path(relative)?;
        let guard = self.write_lock(OPERATION)?;
        let target = resolve_for_write(&self.root, relative, OPERATION)?;
        let before = current_bytes(&target, relative)?;
        let current_revision = before.as_deref().map(markdown::revision);
        if current_revision.as_deref() != expected_revision {
            return Err(file_changed(current_revision));
        }
        let mut after = content.as_bytes().to_vec();
        match &kind {
            ProposalKind::Skill { name } if relative.ends_with("/SKILL.md") => {
                workspace_format::skill::parse_skill(name, &after).map_err(|problem| {
                    CoreError::validation(
                        "skill_invalid",
                        format!("Invalid SKILL.md ({problem})"),
                        relative,
                    )
                })?;
            }
            ProposalKind::Orb { folder } => {
                let is_orb_file =
                    relative == format!("{folder}/{}.md", folder.rsplit('/').next().unwrap_or(""));
                if is_orb_file {
                    if let Some(before_bytes) = before.as_deref()
                        && let ParsedMarkdown::Managed(old) =
                            markdown::parse_markdown(relative, before_bytes)
                        && workspace_format::declared_property(&after, "id").is_none()
                    {
                        if let Some(filled) = with_identity(&after, &old.id, &old.object_type) {
                            after = filled;
                        }
                    } else if workspace_format::declared_property(&after, "id").is_none()
                        && workspace_format::declared_type(&after).as_deref()
                            == Some(workspace_format::orb::ORB_TYPE)
                    {
                        let id = format!(
                            "{}_{}",
                            workspace_format::orb::ORB_TYPE,
                            ulid::Ulid::new().to_string().to_lowercase()
                        );
                        if let Some(filled) =
                            with_identity(&after, &id, workspace_format::orb::ORB_TYPE)
                        {
                            after = filled;
                        }
                    }
                    match markdown::parse_markdown(relative, &after) {
                        ParsedMarkdown::Managed(object) => {
                            workspace_format::orb::read_orb(&object).map_err(|problem| {
                                CoreError::validation(
                                    "orb_invalid",
                                    format!("Invalid Orb file ({problem})"),
                                    relative,
                                )
                            })?;
                        }
                        _ => {
                            return Err(CoreError::validation(
                                "orb_invalid",
                                "An Orb file must declare id and type: orb.",
                                relative,
                            ));
                        }
                    }
                } else if workspace_format::declared_property(&after, "id").is_none() {
                    let object_type = "note";
                    let id = format!(
                        "{object_type}_{}",
                        ulid::Ulid::new().to_string().to_lowercase()
                    );
                    if let Some(filled) = with_identity(&after, &id, object_type) {
                        after = filled;
                    } else {
                        after = format!("---\nid: {id}\ntype: {object_type}\n---\n{content}")
                            .into_bytes();
                    }
                }
            }
            _ => {}
        }
        self.mark_run_text(relative, &after, sources)?;
        let revision = markdown::revision(&after);
        self.expect_own_write(relative, Some(&revision));
        atomic_write_checked(
            &self.root,
            Path::new(relative),
            &after,
            expected_revision,
            OPERATION,
        )
        .inspect_err(|_| {
            self.forget_own_write(relative);
        })?;
        self.wrote_typed(relative);
        let created = before.is_none();
        if matches!(kind, ProposalKind::Orb { .. }) {
            if created {
                drop(guard);
                self.reconcile_after_change(OPERATION, Some(&[relative.to_owned()]));
                self.announce_own_change(&[relative]);
            } else {
                self.reindex_raw_markdown(relative, &after, OPERATION)?;
                drop(guard);
                self.emit(
                    "file:changed",
                    EventSource::Application,
                    serde_json::json!({ "paths": [relative] }),
                );
            }
        } else {
            drop(guard);
            self.emit(
                "file:changed",
                EventSource::Application,
                serde_json::json!({ "paths": [relative] }),
            );
        }
        let object_id = match markdown::parse_markdown(relative, &after) {
            ParsedMarkdown::Managed(object) => Some(object.id),
            _ => None,
        };
        Ok((
            kind,
            TextWritten {
                relative_path: relative.to_owned(),
                revision,
                created,
                object_id,
            },
        ))
    }
}

/// The bytes that replace `current` with `text`: the same byte-order mark
/// and line endings for the lines that stay, and for a managed note whose
/// new text has no frontmatter, its frontmatter as it was.
pub(super) fn replaced(relative: &str, current: &[u8], text: &str) -> Result<Vec<u8>> {
    let (old, layout) = split_raw_bytes(current)?;
    let text = text.replace("\r\n", "\n");
    let managed = crate::text_files::is_markdown_text(relative)
        && matches!(
            markdown::parse_markdown(relative, current),
            ParsedMarkdown::Managed(_)
        );
    let next = match workspace_format::frontmatter_end(&old) {
        Some(end) if managed && workspace_format::frontmatter_end(&text).is_none() => {
            format!("{}{text}", &old[..end])
        }
        _ => text,
    };
    Ok(compose_raw_bytes(&next, &layout))
}

/// `bytes`, a Markdown file whose frontmatter leaves out `id` or `type`,
/// with the missing ones added at its top, in the file's line ending.
/// None when the file has no frontmatter to add them to.
pub(super) fn with_identity(bytes: &[u8], id: &str, object_type: &str) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let (bom, text) = match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    };
    let ending = if text.starts_with("---\r\n") {
        "\r\n"
    } else if text.starts_with("---\n") {
        "\n"
    } else {
        return None;
    };
    let rest = &text[3 + ending.len()..];
    let close = format!("{ending}---");
    let frontmatter = rest
        .find(&close)
        .map_or(rest, |end| &rest[..end + ending.len()]);
    let has = |key: &str| {
        frontmatter
            .lines()
            .any(|line| line.starts_with(&format!("{key}:")))
    };
    let mut added = String::new();
    if !has("id") {
        added.push_str(&format!("id: {id}{ending}"));
    }
    if !has("type") {
        added.push_str(&format!("type: {object_type}{ending}"));
    }
    if added.is_empty() {
        return None;
    }
    Some(format!("{bom}---{ending}{added}{rest}").into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_rules_follow_the_shared_fixture() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../docs/workspace-format/fixtures/agent-files-v1.json"
        ))
        .unwrap();
        for case in fixture["refusals"].as_array().unwrap() {
            let path = case["path"].as_str().unwrap();
            assert_eq!(
                agent_path_refusal(path).map(|(reason, _)| reason),
                case["reason"].as_str(),
                "{path:?}"
            );
        }
    }

    #[test]
    fn missing_identity_joins_the_frontmatter() {
        let filled =
            with_identity(b"---\r\ntitle: x\r\n---\r\nBody\r\n", "note_1", "note").unwrap();
        assert_eq!(
            filled,
            b"---\r\nid: note_1\r\ntype: note\r\ntitle: x\r\n---\r\nBody\r\n"
        );
        assert_eq!(with_identity(b"Body\n", "note_1", "note"), None);
    }
}
