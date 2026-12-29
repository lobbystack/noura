//! Review-gated self-extension proposals (`propose_change`): lets plain Chat
//! stage changes to `.agents/skills/<name>/...`, `AGENTS.md`, or `Orbs/`
//! without weakening silent write refusals. Nothing touches disk until the
//! user chooses Approve & reload.

use jiff::Timestamp;
use local_core::{CreateObjectInput, ProposalKind, Source, WorkspaceEngine};
use plugin_host::{AiToolDefinition, ServiceError};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use workspace_format::orb;

use super::{Ai, lock, orbs, service_error, skills, tools::Settled};

/// Tool name offered to plain Chat for review-gated self-extension.
pub(super) const PROPOSE: &str = "propose_change";

/// A staged self-extension waiting for explicit user approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfExtensionProposal {
    pub id: String,
    pub run_id: String,
    pub chat_id: String,
    pub path: String,
    pub kind: ProposalKind,
    pub before: Option<String>,
    pub after: String,
    pub diff: String,
    pub expected_revision: Option<String>,
    /// What the run had read of folders that not everyone reads.
    pub sources: Vec<Source>,
    pub since: Timestamp,
}

pub(super) fn is_proposal_tool(tool: &str) -> bool {
    tool == PROPOSE
}

pub(super) fn definition() -> AiToolDefinition {
    AiToolDefinition {
        name: PROPOSE.to_owned(),
        description: "Stage a change to a skill in .agents/skills, AGENTS.md, or an Orb for \
                      user review. Nothing writes until the user approves."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "minLength": 1 },
                "content": { "type": "string" }
            },
            "required": ["path", "content"],
            "additionalProperties": false
        })
        .to_string(),
    }
}

/// A compact unified line diff for the review card.
pub(super) fn make_diff(before: Option<&str>, after: &str) -> String {
    let old_lines: Vec<&str> = before.unwrap_or_default().lines().collect();
    let new_lines: Vec<&str> = after.lines().collect();
    let mut prefix = 0;
    while prefix < old_lines.len()
        && prefix < new_lines.len()
        && old_lines[prefix] == new_lines[prefix]
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old_lines.len().saturating_sub(prefix)
        && suffix < new_lines.len().saturating_sub(prefix)
        && old_lines[old_lines.len() - 1 - suffix] == new_lines[new_lines.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let mut out = Vec::new();
    let ctx_start = prefix.saturating_sub(2);
    for line in &old_lines[ctx_start..prefix] {
        out.push(format!(" {line}"));
    }
    let old_end = old_lines.len() - suffix;
    let new_end = new_lines.len() - suffix;
    for line in &old_lines[prefix..old_end] {
        out.push(format!("-{line}"));
    }
    for line in &new_lines[prefix..new_end] {
        out.push(format!("+{line}"));
    }
    let ctx_end = (old_end + 2).min(old_lines.len());
    for line in &old_lines[old_end..ctx_end] {
        out.push(format!(" {line}"));
    }
    if out.is_empty() {
        "(no change)".to_owned()
    } else {
        out.join("\n")
    }
}

fn kind_label(kind: &ProposalKind) -> &'static str {
    match kind {
        ProposalKind::Skill { .. } => "skill",
        ProposalKind::AgentsMd => "instructions",
        ProposalKind::Orb { .. } => "orb",
    }
}

impl Ai {
    /// Handle a `propose_change` call from plain Chat. Writes nothing to disk.
    pub(super) fn propose_call(
        &self,
        run_id: &str,
        engine: &WorkspaceEngine,
        orb_id: Option<&str>,
        arguments: &Value,
    ) -> Settled {
        if orb_id.is_some() {
            return Settled::Refused {
                code: local_core::PATH_NOT_WRITABLE.to_owned(),
                message: "Only Chat can propose changes to skills, AGENTS.md, or Orbs.".to_owned(),
                details: json!({ "reason": "orb_cannot_propose" }),
            };
        }
        let Some(path) = arguments
            .get("path")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|path| !path.is_empty())
        else {
            return Settled::Failed {
                code: super::tools::TOOL_FAILED,
                message: "Name the file's path.".to_owned(),
            };
        };
        let Some(content) = arguments.get("content").and_then(Value::as_str) else {
            return Settled::Failed {
                code: super::tools::TOOL_FAILED,
                message: "Give the file's content.".to_owned(),
            };
        };
        let (kind, existing) = match engine.read_proposal_target(path) {
            Ok(read) => read,
            Err(error) => {
                return Settled::Refused {
                    code: error.code,
                    message: error.message,
                    details: error.details.unwrap_or_else(|| json!({})),
                };
            }
        };
        if let ProposalKind::Skill { name } = &kind
            && path.ends_with("/SKILL.md")
            && let Err(problem) = workspace_format::skill::parse_skill(name, content.as_bytes())
        {
            return Settled::Failed {
                code: super::tools::TOOL_FAILED,
                message: format!("Fix SKILL.md ({problem}) before proposing it."),
            };
        }
        let (before, expected_revision) = match existing {
            Some((text, rev)) => (Some(text), Some(rev)),
            None => (None, None),
        };
        let chat_id = lock(&self.state)
            .runs
            .get(run_id)
            .map(|run| run.chat.clone())
            .unwrap_or_default();
        let id = {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            format!("proposal_{}_{seq}", self.system.now().as_millisecond())
        };
        let diff = make_diff(before.as_deref(), content);
        let proposal = SelfExtensionProposal {
            id: id.clone(),
            run_id: run_id.to_owned(),
            chat_id,
            path: path.to_owned(),
            kind: kind.clone(),
            before,
            after: content.to_owned(),
            diff,
            expected_revision,
            sources: self.run_sources(engine, run_id),
            since: self.system.now(),
        };
        {
            let mut state = lock(&self.state);
            // Replace an older pending proposal for the same path.
            state.proposals.retain(|existing| existing.path != path);
            state.proposals.push(proposal);
        }
        self.changed();
        Settled::Answered(
            json!({
                "status": "pending_review",
                "id": id,
                "path": path,
                "kind": kind_label(&kind),
            })
            .to_string(),
        )
    }

    /// Stage a proposal directly from integration tests.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn stage_test_proposal(&self, path: &str, content: &str) -> String {
        let engine = self.orb_engine().unwrap();
        let settled = self.propose_call(
            "test-run",
            &engine,
            None,
            &json!({ "path": path, "content": content }),
        );
        match settled {
            Settled::Answered(body) => {
                let value: Value = serde_json::from_str(&body).unwrap();
                value["id"].as_str().unwrap().to_owned()
            }
            Settled::Failed { code, message } => {
                panic!("stage_test_proposal failed: {code}: {message}")
            }
            Settled::Refused { code, message, .. } => {
                panic!("stage_test_proposal refused: {code}: {message}")
            }
            _ => panic!("stage_test_proposal returned unexpected state"),
        }
    }

    /// Pending self-extension proposals, newest first.
    pub(crate) fn proposals(&self) -> Vec<SelfExtensionProposal> {
        let mut list = lock(&self.state).proposals.clone();
        list.sort_by_key(|proposal| std::cmp::Reverse(proposal.since));
        list
    }

    /// Approve and apply a staged proposal atomically, hash-pinning skills
    /// or signing Orb grants, and refreshing state live.
    pub(crate) fn approve_proposal(&self, id: &str) -> Result<SelfExtensionProposal, ServiceError> {
        let proposal = {
            let mut state = lock(&self.state);
            let Some(pos) = state.proposals.iter().position(|item| item.id == id) else {
                return Err(ServiceError::NotFound(id.to_owned()));
            };
            state.proposals.remove(pos)
        };
        let engine = self.orb_engine()?;
        let (kind, written) = engine
            .apply_proposal_write(
                &proposal.path,
                &proposal.after,
                proposal.expected_revision.as_deref(),
                &proposal.sources,
            )
            .map_err(service_error)?;
        match &kind {
            ProposalKind::Skill { name } => {
                // Hash-pin and activate the skill immediately.
                if proposal.path.ends_with("/SKILL.md")
                    || skills::rows(&engine)
                        .ok()
                        .is_some_and(|rows| rows.iter().any(|row| row.name == *name))
                {
                    let _ = skills::set_on(&engine, name, true);
                }
            }
            ProposalKind::AgentsMd => {}
            ProposalKind::Orb { folder } => {
                let name = folder.rsplit('/').next().unwrap_or("");
                let orb_file = format!("{folder}/{name}.md");
                if proposal.path == orb_file {
                    let memory_path = format!("{folder}/{}", orb::MEMORY_FILE);
                    if !engine.root().join(&memory_path).exists() {
                        let _ = engine.create_object_checked(
                            CreateObjectInput {
                                object_type: "note".to_owned(),
                                title: String::new(),
                                body: String::new(),
                                relative_path: Some(memory_path),
                                properties: BTreeMap::new(),
                            },
                            &orb::orb_registry(),
                        );
                    }
                    if let Some(orb_id) = written.object_id.as_deref()
                        && let Ok(orb) = orbs::read(&engine, orb_id)
                        && let Err(error) = self.grant_orb(&engine, &orb)
                    {
                        tracing::warn!(?error, "approved Orb's grant wasn't signed");
                    }
                }
            }
        }
        self.changed();
        Ok(proposal)
    }

    /// Discard a staged proposal without writing anything to disk.
    pub(crate) fn discard_proposal(&self, id: &str) -> Result<(), ServiceError> {
        let removed = {
            let mut state = lock(&self.state);
            let Some(pos) = state.proposals.iter().position(|item| item.id == id) else {
                return Err(ServiceError::NotFound(id.to_owned()));
            };
            state.proposals.remove(pos);
            true
        };
        if removed {
            self.changed();
        }
        Ok(())
    }
}
