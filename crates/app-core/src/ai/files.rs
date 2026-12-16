//! The tools that change things: `noura__write` creates or replaces a
//! text file, `noura__edit` replaces exact text in one, `noura__plan`
//! rewrites the chat's plan, and `noura__ask` asks you a question and
//! ends the run waiting for your answer.
//!
//! Writes and edits go through `local-core`'s revision-checked writes
//! ([`local_core::WorkspaceEngine::write_text_checked`]), which refuse
//! the paths no tool may write and log each change in the run's activity
//! log. Each sends the revision the run last saw of the file: the latest
//! result of `noura__read`, `noura__write` or `noura__edit` in the chat
//! that names the path. A file changed since then fails with
//! `file_changed` and its new revision, so the model reads it again.
//!
//! An Orb writes inside its `writes`; a write outside them asks you first
//! (ADR 0009), and runs only once you allow it. A plain chat's run writes
//! anywhere a tool may, asking first while you keep Ask before changes
//! on.

use local_core::{ChatMessage, ChatMessageKind, ChatMessageStatus, CoreError, WorkspaceEngine};
use plugin_host::{AiToolDefinition, KERNEL_PLUGIN_ID};
use serde_json::{Value, json};
use workspace_format::{
    orb::{self, EVERYTHING, Orb},
    plan::{self, PlanItem},
    text_edit::TextEdit,
};

use super::tools::{self, Settled};

/// The tool that creates or replaces a file.
pub(super) const WRITE: &str = "write";
/// The tool that replaces exact text in a file.
pub(super) const EDIT: &str = "edit";
/// The tool that rewrites the chat's plan.
pub(super) const PLAN: &str = "plan";
/// The tool that asks you a question.
pub(super) const ASK: &str = "ask";

/// The most edits one `noura__edit` call makes.
const MAX_EDITS: usize = 50;
/// The most choices a question offers.
pub(crate) const MAX_CHOICES: usize = 4;
/// The most characters of a question and of a choice.
const MAX_QUESTION_CHARS: usize = 1_000;
const MAX_CHOICE_CHARS: usize = 60;

/// Whether `tool`, one of Noura's own, is one of this module's.
pub(super) fn is_own(tool: &str) -> bool {
    matches!(tool, WRITE | EDIT | PLAN | ASK)
}

/// The tools, as the model sees them.
pub(super) fn definitions() -> Vec<AiToolDefinition> {
    let tool = |name: &str, description: &str, schema: Value| AiToolDefinition {
        name: format!("{KERNEL_PLUGIN_ID}__{name}"),
        description: description.to_owned(),
        input_schema: schema.to_string(),
    };
    vec![
        tool(
            WRITE,
            "Create or replace a Markdown or text file in the workspace. Read a file before \
             you replace it. For a note, content without frontmatter replaces its body and keeps \
             its properties. Returns the file's path and new revision.",
            json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "minLength": 1,
                        "description": "The file's path in the workspace, such as Notes/Ideas.md."
                    },
                    "content": { "type": "string" }
                },
                "required": ["path", "content"],
                "additionalProperties": false
            }),
        ),
        tool(
            EDIT,
            "Replace exact text in a file you read. Each oldText must appear exactly once in \
             the file, and every other byte stays as it was. Returns the file's new revision.",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "minLength": 1 },
                    "edits": {
                        "type": "array",
                        "minItems": 1,
                        "maxItems": MAX_EDITS,
                        "items": {
                            "type": "object",
                            "properties": {
                                "oldText": { "type": "string", "minLength": 1 },
                                "newText": { "type": "string" }
                            },
                            "required": ["oldText", "newText"],
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["path", "edits"],
                "additionalProperties": false
            }),
        ),
        tool(
            PLAN,
            "Rewrite your plan for this chat, a checklist Noura shows you at the end of each \
             request. Send every item, done or not, in order.",
            json!({
                "type": "object",
                "properties": {
                    "items": {
                        "type": "array",
                        "maxItems": plan::MAX_ITEMS,
                        "items": {
                            "type": "object",
                            "properties": {
                                "text": {
                                    "type": "string",
                                    "minLength": 1,
                                    "maxLength": plan::MAX_ITEM_CHARS
                                },
                                "done": { "type": "boolean" }
                            },
                            "required": ["text", "done"],
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["items"],
                "additionalProperties": false
            }),
        ),
        tool(
            ASK,
            "Ask the person a question when you can't go on without their answer, then stop. \
             Their answer comes as their next message.",
            json!({
                "type": "object",
                "properties": {
                    "question": {
                        "type": "string",
                        "minLength": 1,
                        "maxLength": MAX_QUESTION_CHARS
                    },
                    "choices": {
                        "type": "array",
                        "maxItems": MAX_CHOICES,
                        "items": {
                            "type": "string",
                            "minLength": 1,
                            "maxLength": MAX_CHOICE_CHARS
                        }
                    }
                },
                "required": ["question"],
                "additionalProperties": false
            }),
        ),
    ]
}

/// The path a write or an edit names, as the workspace writes it.
pub(super) fn path_of(arguments: &Value) -> Option<String> {
    let path = arguments.get("path")?.as_str()?.trim();
    let path = path.strip_prefix("./").unwrap_or(path);
    (!path.is_empty()).then(|| path.to_owned())
}

/// The revision of `path` the chat's `messages` last showed the model:
/// the latest completed result of a read, a write or an edit that names
/// it.
pub(super) fn known_revision(messages: &[ChatMessage], path: &str) -> Option<String> {
    let tools = [
        format!("{KERNEL_PLUGIN_ID}__read"),
        format!("{KERNEL_PLUGIN_ID}__{WRITE}"),
        format!("{KERNEL_PLUGIN_ID}__{EDIT}"),
    ];
    messages.iter().rev().find_map(|message| {
        if message.kind != ChatMessageKind::ToolResult
            || message.status != ChatMessageStatus::Completed
            || !message
                .tool_name
                .as_deref()
                .is_some_and(|name| tools.iter().any(|tool| tool == name))
        {
            return None;
        }
        let result: Value = serde_json::from_str(&message.content).ok()?;
        (result.get("path")?.as_str()? == path)
            .then(|| result.get("revision")?.as_str().map(str::to_owned))
            .flatten()
    })
}

/// Whether the Orb may change the file at `path`: its `writes` hold
/// `'*'`, link to the file, to the folder it sits in, or to an object
/// whose file is named after the folder it sits in, such as a project's.
pub(super) fn may_write(engine: &WorkspaceEngine, orb: &Orb, path: &str) -> bool {
    orb.writes.iter().any(|link| {
        if link == EVERYTHING {
            return true;
        }
        let inside = |folder: &str| !folder.is_empty() && path.starts_with(&format!("{folder}/"));
        match engine.resolve_link(Some(&orb.relative_path), link) {
            Ok(Some(target)) => {
                if target == path {
                    return true;
                }
                let folder = orb::orb_home(&target);
                let named_after = std::path::Path::new(&target)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .is_some_and(|stem| folder.rsplit('/').next() == Some(stem));
                named_after && inside(folder)
            }
            // A link that leads to no file names a folder.
            _ => {
                let folder = workspace_format::links::property_link(link)
                    .unwrap_or(link)
                    .trim_matches('/');
                engine.root().join(folder).is_dir() && inside(folder)
            }
        }
    })
}

/// Whether `path` is an Orb's memory or heartbeat, which change what an
/// Orb does: a write there asks first.
pub(super) fn instruction_surface(engine: &WorkspaceEngine, path: &str) -> bool {
    let Ok(listed) = super::orbs::list(engine) else {
        return false;
    };
    listed.iter().any(|listed| {
        let super::orbs::Listed::Orb(orb, _) = listed else {
            return false;
        };
        orb::beside(&orb.relative_path, orb::HEARTBEAT_FILE) == path
            || orb::beside(&orb.relative_path, orb::MEMORY_FILE) == path
            || super::orbs::memory_path(engine, orb).as_deref() == Some(path)
    })
}

/// What a run's file tools may write beyond the refusal list.
pub(super) enum Writer<'a> {
    /// A plain chat's run, the default Orb's: anywhere.
    Anywhere,
    /// An Orb's run: inside the Orb's `writes`, the files you let it
    /// change outside them, or anywhere with Full access.
    Orb {
        orb: &'a Orb,
        allowed: &'a dyn Fn(&str) -> bool,
    },
}

/// Run `noura__write` or `noura__edit` with the model's `arguments` for
/// `writer`, in the chat whose `messages` hold what the run read.
pub(super) fn call(
    engine: &WorkspaceEngine,
    writer: &Writer<'_>,
    messages: &[ChatMessage],
    tool: &str,
    arguments: &Value,
) -> Settled {
    let Some(path) = path_of(arguments) else {
        return failed(tools::TOOL_FAILED, "Name the file's path.");
    };
    if let Err(error) = engine.check_agent_write(&path) {
        return refused(&error);
    }
    if let Writer::Orb { orb, allowed } = writer
        && !orb.full_access
        && !may_write(engine, orb, &path)
        && !allowed(&path)
    {
        return Settled::Refused {
            code: local_core::PATH_NOT_WRITABLE.to_owned(),
            message: "That file is outside what this Orb may change.".to_owned(),
            details: json!({ "reason": "outside_writes" }),
        };
    }
    // The Default Orb writes `Orbs/Suggested.md` whole, with the hidden
    // titles it read itself: its base is the file as it stands now, so an
    // edit from another app between this read and the write still fails.
    let known = known_revision(messages, &path).or_else(|| {
        (path == workspace_format::suggestions::SUGGESTED_PATH)
            .then(|| {
                engine
                    .read_raw_markdown(&path)
                    .ok()
                    .map(|read| read.revision)
            })
            .flatten()
    });
    let written = match tool {
        WRITE => {
            let Some(content) = arguments.get("content").and_then(Value::as_str) else {
                return failed(tools::TOOL_FAILED, "Give the file's content.");
            };
            let owned;
            let content = if path == workspace_format::suggestions::SUGGESTED_PATH {
                match super::suggestions::canonical_content(content) {
                    Ok(canonical) => {
                        owned = canonical;
                        owned.as_str()
                    }
                    Err(problem) => return failed(tools::TOOL_FAILED, &problem),
                }
            } else {
                content
            };
            engine.write_text_checked(&path, content, known.as_deref())
        }
        _ => {
            let Some(known) = known else {
                return Settled::Refused {
                    code: "file_changed".to_owned(),
                    message: "Read the file before you edit it.".to_owned(),
                    details: json!({ "currentRevision": Value::Null }),
                };
            };
            let edits: Vec<TextEdit> = arguments
                .get("edits")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|edit| {
                    Some(TextEdit {
                        old_text: edit.get("oldText")?.as_str()?.to_owned(),
                        new_text: edit.get("newText")?.as_str()?.to_owned(),
                    })
                })
                .collect();
            if edits.len() > MAX_EDITS {
                return failed(tools::TOOL_FAILED, "Make at most 50 edits at a time.");
            }
            engine.edit_text_checked(&path, &edits, &known)
        }
    };
    match written {
        Ok(written) => {
            let mut answer = json!({
                "path": written.relative_path,
                "revision": written.revision,
            });
            if tool == WRITE {
                answer["created"] = json!(written.created);
            }
            Settled::Answered(answer.to_string())
        }
        Err(error) => refused(&error),
    }
}

/// Rewrite the plan of `chat` with the model's `arguments`.
pub(super) fn plan(engine: &WorkspaceEngine, chat: &str, arguments: &Value) -> Settled {
    let Some(items) = arguments.get("items").and_then(Value::as_array) else {
        return failed(tools::TOOL_FAILED, "Send the plan's items.");
    };
    let items: Vec<PlanItem> = items
        .iter()
        .map(|item| PlanItem {
            text: item
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            done: item.get("done").and_then(Value::as_bool).unwrap_or(false),
        })
        .collect();
    let text = match plan::serialize(&items) {
        Ok(text) => text,
        Err(problem) => {
            return Settled::Refused {
                code: problem.code().to_owned(),
                message: match problem {
                    plan::PlanProblem::TooManyItems => "A plan holds at most 50 items.".to_owned(),
                    plan::PlanProblem::InvalidItem(index) => {
                        format!("Item {index} needs one line of text, at most 500 characters.")
                    }
                },
                details: json!({}),
            };
        }
    };
    match engine.write_chat_plan(chat, &text) {
        Ok(path) => Settled::Answered(json!({ "path": path, "items": items.len() }).to_string()),
        Err(_) => failed(tools::TOOL_FAILED, "Noura couldn't write the plan."),
    }
}

/// A question `noura__ask` asks, read from the call's arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Asked {
    pub(super) question: String,
    pub(super) choices: Vec<String>,
}

/// The question the arguments of a `noura__ask` call hold, when they hold
/// a valid one: one to 1,000 characters, and at most four choices of one
/// line each.
pub(super) fn asked(arguments: &Value) -> Option<Asked> {
    let question = arguments.get("question")?.as_str()?.trim();
    if question.is_empty() || question.chars().count() > MAX_QUESTION_CHARS {
        return None;
    }
    let mut choices: Vec<String> = Vec::new();
    for choice in arguments
        .get("choices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let choice = choice.as_str()?.trim();
        if choice.is_empty()
            || choice.chars().count() > MAX_CHOICE_CHARS
            || choice.chars().any(char::is_control)
        {
            return None;
        }
        if !choices.iter().any(|known| known == choice) {
            choices.push(choice.to_owned());
        }
    }
    if choices.len() > MAX_CHOICES {
        return None;
    }
    Some(Asked {
        question: question.to_owned(),
        choices,
    })
}

/// Run `noura__ask`: the call answers at once, and the run ends waiting
/// for your answer once its step's calls settle.
pub(super) fn ask(arguments: &Value) -> Settled {
    match asked(arguments) {
        Some(_) => Settled::Answered(json!({ "asked": true }).to_string()),
        None => failed(
            tools::TOOL_FAILED,
            "Ask one question of at most 1,000 characters, with at most 4 short choices.",
        ),
    }
}

fn failed(code: &'static str, message: &str) -> Settled {
    Settled::Failed {
        code,
        message: message.to_owned(),
    }
}

/// A refusal from `local-core`, with its code and what the model needs.
fn refused(error: &CoreError) -> Settled {
    let message = match error.code.as_str() {
        "file_changed" => "The file changed since you last read it. Read it again.".to_owned(),
        "text_not_found" => "An oldText appears nowhere in the file. Nothing changed.".to_owned(),
        "text_not_unique" => {
            "An oldText appears more than once. Add context so it matches once. Nothing changed."
                .to_owned()
        }
        "edits_overlap" => "Two edits overlap. Nothing changed.".to_owned(),
        "identity_changed" => "A write can't change a note's id or type.".to_owned(),
        "frontmatter_invalid" => {
            "The frontmatter isn't valid YAML, so the note would lose its id.".to_owned()
        }
        "duplicate_id" => "Another file has that id. Leave id out of a new file.".to_owned(),
        "not_text" => "That file isn't UTF-8 text.".to_owned(),
        _ => error.message.clone(),
    };
    Settled::Refused {
        code: error.code.clone(),
        message,
        details: error.details.clone().unwrap_or_else(|| json!({})),
    }
}
