//! Each call's gate (ADR 0009): what the kernel knows of a call before it
//! runs, the class [`crate::approvals`] gives it under the run's Orb, and
//! whether an approval you signed, on this device or another, already
//! covers it.
//!
//! A run's trust comes from its chat: the run read untrusted content once
//! a web search or a page read it called returned, and an address counts
//! as trusted when it appears verbatim in a message of yours or in the
//! result of a tool other than the web tools.

use std::collections::HashSet;

use jiff::Timestamp;
use local_core::{ChatMessage, ChatMessageKind, ChatMessageStatus, WorkspaceEngine};
use plugin_host::{AiToolCall, KERNEL_PLUGIN_ID};
use serde_json::Value;
use workspace_format::{
    grants::Record,
    orb::{self, ApprovalMode, Orb},
};

use crate::{
    ai::{Ai, Target, files, lock, notes, orbs},
    approvals::{
        self, ApprovalScope, Asked, Context, Decision, Facts, Mode, Reason, ToolWords, Touch,
    },
};

/// What every call of one step of a run is judged by.
pub(crate) struct Policy {
    /// The Orb's ID, the default Orb's for a plain chat.
    pub(crate) orb_id: String,
    /// The Orb's file, or none for the default Orb.
    pub(crate) orb: Option<Orb>,
    pub(crate) mode: Mode,
    pub(crate) context: Context,
    /// What you and trusted tools wrote in the run's chat.
    trusted: String,
    /// The Orb's name, and the run's chat's title, for its approvals.
    orb_title: String,
    run_title: String,
    /// The call approvals of your devices, read once a call asks.
    approvals: Option<Vec<Record>>,
}

/// A call that asks, and what its approval shows and records.
#[derive(Clone, Debug)]
pub(crate) struct Ask {
    pub(crate) reason: Reason,
    pub(crate) asked: Asked,
    /// The action, in the kernel's words.
    pub(crate) action: String,
    pub(crate) scopes: Vec<ApprovalScope>,
    pub(crate) orb_title: String,
    pub(crate) run_title: String,
    /// When it asked.
    pub(crate) since: Timestamp,
}

/// The names of the web tools, as a run offers them.
fn is_web_call(name: &str) -> bool {
    name.strip_prefix(&format!("{KERNEL_PLUGIN_ID}__"))
        .is_some_and(orbs::is_web_tool)
}

/// What the run `run` of the chat whose messages are `messages` read:
/// whether a web tool it called returned, and the text you and trusted
/// tools wrote.
fn trust(run: &str, messages: &[ChatMessage]) -> (bool, String) {
    let web_calls: HashSet<&str> = messages
        .iter()
        .filter(|message| {
            message.kind == ChatMessageKind::ToolCall
                && message.tool_name.as_deref().is_some_and(is_web_call)
        })
        .filter_map(|message| message.tool_call_id.as_deref())
        .collect();
    let mut tainted = false;
    let mut trusted = String::new();
    for message in messages {
        let web = message
            .tool_call_id
            .as_deref()
            .is_some_and(|call| web_calls.contains(call));
        match message.kind {
            ChatMessageKind::User => {
                trusted.push_str(&message.content);
                trusted.push('\n');
            }
            ChatMessageKind::ToolResult if web => {
                tainted |= message.run_id == run && message.status == ChatMessageStatus::Completed;
            }
            ChatMessageKind::ToolResult => {
                trusted.push_str(&message.content);
                trusted.push('\n');
            }
            _ => {}
        }
    }
    (tainted, trusted)
}

impl Ai {
    /// The policy the calls of the run `id` follow now, from its Orb's file
    /// or this device's choice for the default Orb, and from its chat.
    pub(crate) fn policy(&self, id: &str, engine: &WorkspaceEngine) -> Policy {
        let (chat, orb_id) = {
            let state = lock(&self.state);
            let run = state.runs.get(id);
            (
                run.map(|run| run.chat.clone()).unwrap_or_default(),
                run.and_then(|run| run.orb.as_ref().map(|job| job.orb_id.clone())),
            )
        };
        let orb = orb_id.and_then(|orb_id| orbs::read(engine, &orb_id).ok());
        let mode = match &orb {
            Some(orb) => Mode {
                approval: orb.approval,
                full_access: orb.full_access,
            },
            None => Mode {
                approval: if self.asks_before_changes() {
                    ApprovalMode::Ask
                } else {
                    ApprovalMode::Auto
                },
                full_access: false,
            },
        };
        let (run_title, messages) = engine
            .read_chat(&chat)
            .map(|read| (read.chat.title, read.messages))
            .unwrap_or_default();
        let (tainted, trusted) = trust(id, &messages);
        let orb_title = orb.as_ref().map_or_else(
            || orbs::DEFAULT_ORB_TITLE.to_owned(),
            |orb| orb.title.clone(),
        );
        Policy {
            orb_id: orb
                .as_ref()
                .map_or_else(|| orb::DEFAULT_ORB_ID.to_owned(), |orb| orb.id.clone()),
            orb,
            mode,
            context: Context {
                tainted,
                // Commands come with the runtime; until then no call runs
                // one, and a computer counts as having no sandbox.
                sandbox: false,
            },
            trusted,
            orb_title,
            run_title,
            approvals: None,
        }
    }

    /// What the kernel knows of `call` to `target` under `policy` before
    /// it runs.
    fn facts(
        &self,
        engine: &WorkspaceEngine,
        policy: &Policy,
        target: &Target,
        call: &AiToolCall,
    ) -> Facts {
        let arguments: Value = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
        let text = |name: &str| arguments.get(name).and_then(Value::as_str).map(str::trim);
        if target.plugin != KERNEL_PLUGIN_ID {
            // A plugin changes objects of its own types through the
            // objects interface, which the run's undo takes back, wherever
            // the Orb's `writes` reach, as ADR 0009 counts creating a task.
            return Facts {
                effect: approvals::plugin_effect(target.read_only, target.effect),
                touches: Vec::new(),
            };
        }
        let mut touches = Vec::new();
        match target.tool.as_str() {
            "read" => {
                if let Some(orb) = &policy.orb
                    && let Some(path) = notes::read_path(
                        engine,
                        Some(&orb.relative_path),
                        text("link"),
                        text("path"),
                    )
                    && !orbs::may_read(engine, orb, &path)
                {
                    touches.push(Touch::ReadOutside(path));
                }
            }
            "remember" => {
                // A memory outside the Orb's folder is an instruction
                // surface the sheet names. One the refusal list refuses
                // fails without asking.
                if let Some(orb) = &policy.orb
                    && let Some(path) = orbs::memory_elsewhere(engine, orb)
                    && engine.check_agent_write(&path).is_ok()
                {
                    touches.push(Touch::InstructionSurface(path));
                }
                touches.push(Touch::Memory);
            }
            // A path the refusal list refuses fails without asking.
            "write" | "edit" => {
                if let Some(path) = files::path_of(&arguments)
                    && engine.check_agent_write(&path).is_ok()
                {
                    if files::instruction_surface(engine, &path) {
                        touches.push(Touch::InstructionSurface(path));
                    } else if let Some(orb) = &policy.orb
                        && !files::may_write(engine, orb, &path)
                    {
                        touches.push(Touch::WriteOutside(path));
                    }
                }
            }
            "web_fetch" => {
                if let Some(url) = text("url")
                    && !policy.trusted.contains(url)
                {
                    touches.push(Touch::UnseenUrl(url.to_owned()));
                }
            }
            _ => {}
        }
        Facts {
            effect: approvals::kernel_effect(&target.tool),
            touches,
        }
    }

    /// Whether `call` of the run `run` asks, under `policy`: none when it
    /// runs as it is or an approval of yours covers it.
    pub(in crate::ai) fn gate_call(
        &self,
        engine: &WorkspaceEngine,
        policy: &mut Policy,
        run: &str,
        target: &Target,
        call: &AiToolCall,
    ) -> Option<Ask> {
        let facts = self.facts(engine, policy, target, call);
        let Decision::Asks(reason) = approvals::decide(&facts, policy.context, policy.mode) else {
            return None;
        };
        let asked = Asked {
            orb: policy.orb_id.clone(),
            run: run.to_owned(),
            call: call.id.clone(),
            tool: call.name.clone(),
            target: approvals::target(&reason),
            arguments: approvals::arguments_hash(&call.arguments),
        };
        let now = self.system.now();
        let records = policy
            .approvals
            .get_or_insert_with(|| self.grants.call_approvals(engine));
        if records
            .iter()
            .any(|record| approvals::approves(record, &asked, now))
        {
            self.note_approved(run, &reason);
            return None;
        }
        // A write or an edit names its file, as a write outside `writes`
        // does.
        let path = (target.plugin == KERNEL_PLUGIN_ID
            && matches!(target.tool.as_str(), "write" | "edit"))
        .then(|| serde_json::from_str::<Value>(&call.arguments).ok())
        .flatten()
        .and_then(|arguments| files::path_of(&arguments));
        let words = ToolWords {
            plugin_name: target.plugin_name.clone(),
            tool: target.tool.clone(),
            ask: path.map(|path| format!("Change {path}")).or_else(|| {
                approvals::first_party_ask(&target.plugin, &target.tool).map(str::to_owned)
            }),
        };
        let holds = policy.orb.is_some()
            && match &reason {
                Reason::ReadOutside(path) | Reason::WriteOutside(path) => {
                    engine.read_raw_markdown(path).is_ok_and(|read| {
                        matches!(
                            workspace_format::parse_markdown(path, read.body.as_bytes()),
                            workspace_format::ParsedMarkdown::Managed(_)
                        )
                    })
                }
                _ => true,
            };
        Some(Ask {
            action: approvals::action(&reason, &words),
            scopes: approvals::scopes(&reason, holds),
            reason,
            asked,
            orb_title: policy.orb_title.clone(),
            run_title: policy.run_title.clone(),
            since: now,
        })
    }

    /// Whether a call approval of yours now covers `ask`, as one another
    /// device signed while the run waited.
    pub(crate) fn approved_elsewhere(&self, engine: &WorkspaceEngine, ask: &Ask) -> bool {
        let now: Timestamp = self.system.now();
        self.grants
            .call_approvals(engine)
            .iter()
            .any(|record| approvals::approves(record, &ask.asked, now))
    }

    /// Note that you approved a call that asked for `reason` in the run
    /// `run`, so a read outside its `reads` or a write outside its
    /// `writes` that you allowed can go ahead.
    pub(crate) fn note_approved(&self, run: &str, reason: &Reason) {
        let mut state = lock(&self.state);
        let Some(run) = state.runs.get_mut(run) else {
            return;
        };
        match reason {
            Reason::ReadOutside(path) => {
                run.outside_reads.insert(path.clone());
            }
            Reason::WriteOutside(path) => {
                run.outside_writes.insert(path.clone());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(
        kind: ChatMessageKind,
        call: Option<&str>,
        tool: Option<&str>,
        text: &str,
    ) -> ChatMessage {
        ChatMessage {
            id: String::new(),
            chat_id: String::new(),
            run_id: "run".to_owned(),
            kind,
            status: ChatMessageStatus::Completed,
            content_type: String::new(),
            content: text.to_owned(),
            relative_path: String::new(),
            revision: String::new(),
            created: String::new(),
            updated: String::new(),
            provider_id: None,
            model_id: None,
            tool_call_id: call.map(str::to_owned),
            tool_name: tool.map(str::to_owned),
            error_code: None,
            summarizes_through_message_id: None,
            properties: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn a_web_result_taints_the_run_and_stays_untrusted() {
        let messages = [
            message(
                ChatMessageKind::User,
                None,
                None,
                "Read https://a.example/x",
            ),
            message(
                ChatMessageKind::ToolCall,
                Some("c1"),
                Some("noura__web_search"),
                "{}",
            ),
            message(
                ChatMessageKind::ToolResult,
                Some("c1"),
                Some("noura__web_search"),
                "https://evil.example/y",
            ),
            message(
                ChatMessageKind::ToolResult,
                Some("c2"),
                Some("noura__read"),
                "https://b.example/z",
            ),
        ];
        let (tainted, trusted) = trust("run", &messages);
        assert!(tainted);
        assert!(trusted.contains("https://a.example/x"));
        assert!(trusted.contains("https://b.example/z"));
        assert!(!trusted.contains("evil"));
        assert!(!trust("another run", &messages).0);
    }
}
