//! Each call's gate (ADR 0009) and the Rule of Two (ADR 0011): what the
//! kernel knows of a call before it runs, the class [`crate::approvals`]
//! gives it under the run's Orb, and whether an approval you signed, on
//! this device or another, already covers it.
//!
//! A run is tainted from the moment it takes in untrusted content: a web or
//! browser result, a file another member edited or whose author a shared
//! workspace can't establish, a plugin or MCP result, a command's output
//! when it reached the network or ran with a labelled file in its stage, or
//! a prompt source a member edited. The labels live in the tool results of
//! the chat and in the run record's `untrusted` list, so a run keeps them
//! across a resume and a move. After that, addresses not seen in trusted
//! text ask, searches, plugin and browser sends carrying workspace text
//! ask, command hosts ask, and sharing text into a file more members can
//! read asks. Before untrusted content, runs work as they do today.
//!
//! Two questions stay apart here. [`run_took_in`] says whether this run took
//! in something untrusted, and every gate goes by it. [`Ai::chat_took_in`]
//! also counts the runs before it in the chat, and only `install_plugin`
//! goes by that one.

use std::sync::Arc;

use jiff::Timestamp;
use local_core::{ChatMessage, ChatMessageKind, ChatMessageStatus, WorkspaceEngine};
use plugin_host::{AiToolCall, KERNEL_PLUGIN_ID};
use serde_json::Value;
use workspace_format::{
    grants::Record,
    orb::{self, ApprovalMode, Orb, OrbRun, UntrustedEntry},
};

use crate::{
    ai::{
        Ai, InsideAsk, Target, caller::Caller, files, history, lock, notes, orbs, plugin_builds,
        plugin_tools, prompt::Prompt, restricted,
    },
    approvals::{
        self, ApprovalScope, Asked, Context, Decision, Facts, Mode, Reason, TextSpan, ToolWords,
        Touch, workspace_text_sources,
    },
};

/// How often a call that asked from inside looks for an approval another
/// device signed, and for Stop.
const INSIDE_LOOK: std::time::Duration = std::time::Duration::from_millis(500);

/// The text a call asks about, for highlighting the stretches that carry
/// workspace text on the sheet.
#[derive(Clone, Debug)]
pub(crate) struct AskText {
    pub(crate) private: Vec<(String, String)>,
    pub(crate) trusted: String,
    pub(crate) untrusted: String,
}

/// What every call of one step of a run is judged by.
pub(crate) struct Policy {
    /// The Orb's ID, the default Orb's for a plain chat.
    pub(crate) orb_id: String,
    /// The Orb's file, or none for the default Orb.
    pub(crate) orb: Option<Orb>,
    pub(crate) mode: Mode,
    pub(crate) context: Context,
    /// What you and trusted tools wrote in the run's chat.
    pub(crate) trusted: String,
    /// The results of workspace tools and plugins, the notes you attached,
    /// and the Orb's memory, instructions and `AGENTS.md` files: what
    /// workspace text is matched against.
    pub(crate) private: Vec<(String, String)>,
    /// The text of untrusted results: a stretch that appears there too
    /// doesn't count as workspace text, except for addresses.
    pub(crate) untrusted_text: String,
    /// The completed results of the run's own calls, web results included:
    /// an address here opens verbatim unless it carries workspace text.
    heard: String,
    /// The restricted folders whose text the run may hold.
    pub(crate) sources: Vec<local_core::Source>,
    /// The line naming what tainted the run, such as "After reading
    /// Notes/Inbox.md, last edited by Account a1b2c3d4."
    taint_line: Option<String>,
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
    /// The model's call that asked from inside while it ran, when the
    /// approval's own ID isn't that call's: a command's new host, or a
    /// change its write-back held.
    pub(crate) inside: Option<String>,
    /// Lines the sheet shows under its details: where the text came from
    /// and what tainted the run.
    pub(crate) notes: Vec<String>,
    /// The private and trusted text the sheet marks details against.
    pub(crate) text: Option<AskText>,
    /// The call to an MCP server's tool that asks, which the sheet shows in
    /// place of the command or the call that makes it: the arguments and
    /// the tool's schema.
    pub(crate) server_call: Option<(String, String)>,
    /// The outgoing text of a browser upload when it differs from its
    /// arguments, so the sheet shows and marks it.
    pub(crate) outgoing: Option<String>,
}

/// The names of the web tools and browser tools as a run offers them:
/// what they return came from the web or a browser.
fn is_web_call(name: &str) -> bool {
    orbs::is_web_tool(name)
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn is_browser_call(name: &str) -> bool {
    crate::ai::browser::is_browser_tool(name)
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn is_browser_call(_name: &str) -> bool {
    false
}

/// The line for a run whose record Noura can't read.
const NO_RECORD: &str = "After a run whose record can't be read.";

/// Whether the run `run` itself took in something untrusted, which taints
/// it: one of its completed results in `messages` carries a label, or its
/// `record` lists an untrusted entry. A `record` Noura can't read doesn't
/// count: it's read through the index, so a healthy run can miss it for a
/// moment. For the runs before it, see [`Ai::chat_took_in`].
fn run_took_in(run: &str, messages: &[ChatMessage], record: Option<&OrbRun>) -> bool {
    let in_chat = messages.iter().any(|message| {
        message.kind == ChatMessageKind::ToolResult
            && message.run_id == run
            && message.status == ChatMessageStatus::Completed
            && result_label(&message.content).is_some()
    });
    in_chat || record.is_some_and(|record| !record.untrusted.is_empty())
}

/// The label a tool result's JSON carries in its `untrusted` field: a
/// string label, or `true` from before the labels, which reads as
/// `command`.
pub(crate) fn result_label(content: &str) -> Option<String> {
    let value: Value = serde_json::from_str(content).ok()?;
    match value.get("untrusted") {
        Some(Value::String(label)) => Some(label.clone()),
        Some(Value::Bool(true)) => Some("command".to_owned()),
        _ => None,
    }
}

/// Add `"untrusted": "<label>"` to a tool result's JSON content.
pub(crate) fn label_result(content: &str, label: &str) -> String {
    let Ok(mut value) = serde_json::from_str::<Value>(content) else {
        return content.to_owned();
    };
    if let Some(object) = value.as_object_mut() {
        object.insert("untrusted".to_owned(), Value::String(label.to_owned()));
        return value.to_string();
    }
    content.to_owned()
}

/// The plugin ID and name of a tool name `plugin__tool`.
fn plugin_of(name: &str) -> Option<(&str, &str)> {
    name.split_once("__")
}

fn plugin_label(plugin: &str) -> String {
    match plugin {
        "tasks" => "Tasks".to_owned(),
        "projects" => "Projects".to_owned(),
        "calendar" => "Calendar".to_owned(),
        "transcription" => "Transcription".to_owned(),
        other => other.to_owned(),
    }
}

/// The source paths or names a tool result holds for workspace text.
fn sources_of_result(engine: &WorkspaceEngine, tool: &str, content: &str) -> Vec<(String, String)> {
    let Ok(value) = serde_json::from_str::<Value>(content) else {
        return vec![(tool.to_owned(), content.to_owned())];
    };
    let _ = engine;
    match tool {
        "read" => {
            let path = value
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("a note")
                .to_owned();
            let text = value
                .get("body")
                .or_else(|| value.get("text"))
                .and_then(Value::as_str)
                .unwrap_or(content)
                .to_owned();
            vec![(path, text)]
        }
        "search" => {
            let mut found = Vec::new();
            for hit in value
                .get("results")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let path = hit
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or("a note")
                    .to_owned();
                let mut text = String::new();
                for key in ["title", "snippet"] {
                    if let Some(part) = hit.get(key).and_then(Value::as_str) {
                        text.push_str(part);
                        text.push('\n');
                    }
                }
                found.push((path, text));
            }
            if found.is_empty() {
                vec![(tool.to_owned(), content.to_owned())]
            } else {
                found
            }
        }
        "list" => {
            let mut found = Vec::new();
            for entry in value
                .get("entries")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let path = entry
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or("a note")
                    .to_owned();
                let title = entry
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                found.push((path, title));
            }
            if found.is_empty() {
                vec![(tool.to_owned(), content.to_owned())]
            } else {
                found
            }
        }
        _ => {
            let source = plugin_of(tool)
                .map(|(plugin, _)| plugin_label(plugin))
                .unwrap_or_else(|| tool.to_owned());
            vec![(source, content.to_owned())]
        }
    }
}

/// The file a tool call names, for a member label's source.
fn path_in_arguments(arguments: &str) -> Option<String> {
    let value: Value = serde_json::from_str(arguments).ok()?;
    value.get("path").and_then(Value::as_str).map(str::to_owned)
}

/// The path a read or write result names.
fn path_in_result(content: &str) -> Option<String> {
    let value: Value = serde_json::from_str(content).ok()?;
    value.get("path").and_then(Value::as_str).map(str::to_owned)
}

/// The URL a browser or fetch result names.
fn url_in_result(content: &str) -> Option<String> {
    let value: Value = serde_json::from_str(content).ok()?;
    value.get("url").and_then(Value::as_str).map(str::to_owned)
}

/// Why a run that read `path`, which came from outside, asks.
fn download_words(path: &str) -> String {
    if workspace_format::chat_files::chat_of_file(path).is_some() {
        format!("After reading {path}, a file from outside this workspace.")
    } else {
        format!("After reading {path}, a download.")
    }
}

/// Whether `path`'s current revision another member wrote, and the name
/// of that member, from the engine's sync authorship.
fn member_who(engine: &WorkspaceEngine, path: &str) -> Option<String> {
    let bytes = std::fs::read(engine.root().join(path)).ok()?;
    let revision = workspace_format::revision(&bytes);
    match engine.author_of(path, &revision) {
        local_core::AuthorRecord::Known {
            account: Some(account),
        } if engine.shared_workspace() => Some(engine.member_label(&account)),
        local_core::AuthorRecord::Known { account: None } if engine.shared_workspace() => {
            Some("another member".to_owned())
        }
        local_core::AuthorRecord::NoEntry if engine.shared_workspace() => {
            Some("another member".to_owned())
        }
        _ => None,
    }
}

/// The line naming what tainted the run for one labelled result.
fn taint_sentence(
    engine: &WorkspaceEngine,
    tool: Option<&str>,
    content: &str,
    arguments: Option<&str>,
    label: &str,
) -> String {
    let tool = tool.unwrap_or_default();
    match label {
        "member" => {
            let path = path_in_result(content)
                .or_else(|| arguments.and_then(path_in_arguments))
                .or_else(|| {
                    let value: Value = serde_json::from_str(content).ok()?;
                    let key = if tool == "list" {
                        "entries"
                    } else if tool == "search" {
                        "results"
                    } else {
                        return None;
                    };
                    value
                        .get(key)
                        .and_then(Value::as_array)?
                        .iter()
                        .filter_map(|entry| entry.get("path").and_then(Value::as_str))
                        .find(|path| member_who(engine, path).is_some())
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| "a file".to_owned());
            match member_who(engine, &path) {
                Some(who) => format!("After reading {path}, last edited by {who}."),
                None => format!("After reading {path}, last edited by another member."),
            }
        }
        "download" => {
            let path = path_in_result(content)
                .or_else(|| arguments.and_then(path_in_arguments))
                .unwrap_or_else(|| "a file".to_owned());
            download_words(&path)
        }
        "web" => {
            if is_web_call(tool) && tool.ends_with("web_fetch") {
                let url = url_in_result(content)
                    .or_else(|| {
                        arguments.and_then(|args| {
                            serde_json::from_str::<Value>(args)
                                .ok()?
                                .get("url")?
                                .as_str()
                                .map(str::to_owned)
                        })
                    })
                    .unwrap_or_else(|| "a web page".to_owned());
                format!("After reading {url}.")
            } else {
                "After a web search.".to_owned()
            }
        }
        "browser" => url_in_result(content).map_or_else(
            || "After reading a page.".to_owned(),
            |url| format!("After reading {url}."),
        ),
        "plugin" => {
            let through = arguments.and_then(|arguments| plugin_tools::called(tool, arguments));
            let tool = through.as_ref().map_or(tool, |(name, _)| name);
            let name = plugin_of(tool)
                .map(|(plugin, _)| plugin_label(plugin))
                .unwrap_or_else(|| "a plugin".to_owned());
            format!("After using {name}.")
        }
        "mcp" => "After an MCP tool's result.".to_owned(),
        "command" => "After a command's output.".to_owned(),
        other => format!("After untrusted content ({other})."),
    }
}

/// The line for the first labelled result in `messages` of one of `runs`.
fn labelled(engine: &WorkspaceEngine, messages: &[ChatMessage], runs: &[&str]) -> Option<String> {
    let (result, label) = messages.iter().find_map(|message| {
        let ended = message.kind == ChatMessageKind::ToolResult
            && message.status == ChatMessageStatus::Completed
            && runs.contains(&message.run_id.as_str());
        let label = ended.then(|| result_label(&message.content)).flatten()?;
        Some((message, label))
    })?;
    let arguments = messages.iter().find(|call| {
        call.kind == ChatMessageKind::ToolCall
            && call.run_id == result.run_id
            && call.tool_call_id.is_some()
            && call.tool_call_id == result.tool_call_id
    });
    Some(taint_sentence(
        engine,
        result.tool_name.as_deref(),
        &result.content,
        arguments.map(|call| call.content.as_str()),
        &label,
    ))
}

fn taint_from_entry(engine: &WorkspaceEngine, entry: &UntrustedEntry) -> String {
    match entry.label.as_str() {
        "member" => {
            if entry.source == "prompt" || entry.source.is_empty() {
                "After reading its instructions from another member.".to_owned()
            } else {
                match member_who(engine, &entry.source) {
                    Some(who) => format!("After reading {}, last edited by {who}.", entry.source),
                    None => format!(
                        "After reading {}, last edited by another member.",
                        entry.source
                    ),
                }
            }
        }
        "download" => download_words(&entry.source),
        "web" => format!("After reading {}.", entry.source),
        "browser" => format!("After reading {}.", entry.source),
        "command" => "After a command's output.".to_owned(),
        "plugin" => format!("After using {}.", entry.source),
        "mcp" => "After an MCP tool's result.".to_owned(),
        other => format!("After untrusted content ({other})."),
    }
}

impl Policy {
    /// The Orb's name.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn orb_title(&self) -> &str {
        &self.orb_title
    }

    /// The run's chat's title.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn run_title(&self) -> &str {
        &self.run_title
    }

    /// The private and trusted text a sheet marks against.
    pub(crate) fn ask_text(&self, exclude_untrusted: bool) -> AskText {
        AskText {
            private: self.private.clone(),
            trusted: self.trusted.clone(),
            untrusted: if exclude_untrusted {
                self.untrusted_text.clone()
            } else {
                String::new()
            },
        }
    }

    /// The stretches of `outgoing` that carry workspace text, and the
    /// private source of the first one. With `exclude_untrusted`, a stretch
    /// also in an untrusted result doesn't count.
    pub(crate) fn match_text(
        &self,
        outgoing: &str,
        exclude_untrusted: bool,
    ) -> Option<(String, Vec<TextSpan>)> {
        let untrusted = if exclude_untrusted {
            self.untrusted_text.as_str()
        } else {
            ""
        };
        let (spans, source) =
            workspace_text_sources(outgoing, &self.private, &self.trusted, untrusted);
        if spans.is_empty() {
            return None;
        }
        let source = source.unwrap_or_else(|| {
            self.private
                .first()
                .map(|(name, _)| name.clone())
                .unwrap_or_else(|| "your workspace".to_owned())
        });
        Some((source, spans))
    }

    /// Whether the Orb's `network` field already holds `host`.
    pub(crate) fn network_has(&self, host: &str) -> bool {
        self.orb.as_ref().is_some_and(|orb| {
            orb.network
                .iter()
                .any(|entry| orb::host_covers(entry, host))
        })
    }

    /// The lines and marking context for an approval of `reason`.
    fn extras(
        &self,
        arguments: &str,
        reason: &Reason,
        outgoing: Option<&str>,
    ) -> (Vec<String>, Option<AskText>) {
        let mut notes = Vec::new();
        let lines = |notes: &mut Vec<String>, line: String| {
            if !line.is_empty() && !notes.contains(&line) {
                notes.push(line);
            }
        };
        let mut text = None;
        match reason {
            Reason::Search { query, service, .. } => {
                if let Some((source, _)) = self.match_text(query, true) {
                    lines(
                        &mut notes,
                        format!("Sends text from {source} to {service}."),
                    );
                }
                text = Some(self.ask_text(true));
            }
            Reason::SendsText { site, to } => {
                let outgoing = outgoing
                    .map(str::to_owned)
                    .or_else(|| outgoing_for_send(arguments));
                if let Some((source, _)) = outgoing.and_then(|out| self.match_text(&out, true)) {
                    lines(&mut notes, format!("Sends text from {source} to {to}."));
                } else if let Some(source) = self.private.first().map(|(name, _)| name.clone()) {
                    lines(&mut notes, format!("Sends text from {source} to {to}."));
                }
                let _ = site;
                text = Some(self.ask_text(true));
            }
            Reason::TaintedHost { host, .. } => {
                let _ = arguments;
                let accounted = self.match_text(host, true).or_else(|| {
                    serde_json::from_str::<Value>(arguments)
                        .ok()
                        .and_then(|value| {
                            value
                                .get("command")
                                .and_then(Value::as_str)
                                .map(str::to_owned)
                        })
                        .and_then(|command| self.match_text(&command, true))
                });
                if let Some((source, _)) = accounted {
                    lines(&mut notes, format!("Sends text from {source} to {host}."));
                }
                text = Some(self.ask_text(true));
            }
            Reason::ShareText {
                source, readers, ..
            } => {
                let who = readers.join(" and ");
                lines(
                    &mut notes,
                    format!("After reading {source}, which {who} can't read."),
                );
                text = Some(self.ask_text(true));
            }
            Reason::CarriesText(url, _) | Reason::UnseenUrl(url) => {
                let source = self
                    .private
                    .iter()
                    .find(|(_, source_text)| carried_in(url, source_text, &self.trusted).is_some())
                    .map(|(name, _)| name.clone())
                    .or_else(|| self.private.first().map(|(name, _)| name.clone()));
                if matches!(reason, Reason::CarriesText(..))
                    && let Some(source) = source
                {
                    lines(
                        &mut notes,
                        format!("Sends text from {source} to {}.", approvals::host_of(url)),
                    );
                }
                text = Some(self.ask_text(false));
            }
            Reason::Remember => {
                text = Some(self.ask_text(true));
            }
            Reason::Server(call) => {
                if call.carries
                    && let Some((source, _)) = self.match_text(arguments, true)
                {
                    lines(
                        &mut notes,
                        format!("Sends text from {source} to {}.", call.name),
                    );
                }
                if !call.accepted {
                    lines(
                        &mut notes,
                        format!("{} added or changed this tool.", call.name),
                    );
                }
                text = Some(self.ask_text(true));
            }
            Reason::Plugin(build) => {
                for line in &build.notes {
                    lines(&mut notes, line.clone());
                }
            }
            _ => {}
        }
        let sends = matches!(reason, Reason::Server(call) if call.carries);
        if let Some(taint) = &self.taint_line
            && (sends
                || matches!(
                    reason,
                    Reason::Search { .. }
                        | Reason::SendsText { .. }
                        | Reason::TaintedHost { .. }
                        | Reason::ShareText { .. }
                        | Reason::CarriesText(..)
                        | Reason::UnseenUrl(_)
                        | Reason::Remember
                        | Reason::Plugin(_)
                        | Reason::Routine { .. }
                ))
        {
            lines(&mut notes, taint.clone());
        }
        (notes, text)
    }
}

/// The outgoing text a send-worthy call holds, from its arguments.
fn outgoing_for_send(arguments: &str) -> Option<String> {
    let value: Value = serde_json::from_str(arguments).ok()?;
    if let Some(text) = value.get("text").and_then(Value::as_str) {
        return Some(text.to_owned());
    }
    if let Some(value) = value.get("value").and_then(Value::as_str) {
        return Some(value.to_owned());
    }
    if let Some(path) = value.get("path").and_then(Value::as_str) {
        return Some(path.to_owned());
    }
    Some(arguments.to_owned())
}

impl Ai {
    /// How `orb` asks, or the default Orb when there is none.
    pub(crate) fn mode_of(&self, orb: Option<&Orb>) -> Mode {
        match orb {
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
                full_access: self.default_orb_full_access(),
            },
        }
    }

    /// The policy the calls of the run `id` follow now, from its Orb's file
    /// or this device's choice for the default Orb, and from its chat and
    /// run record.
    pub(crate) fn policy(&self, id: &str, engine: &WorkspaceEngine) -> Policy {
        let (chat, orb_id, prompt) = {
            let state = lock(&self.state);
            let run = state.runs.get(id);
            (
                run.map(|run| run.chat.clone()).unwrap_or_default(),
                run.and_then(|run| run.orb.as_ref().map(|job| job.orb_id.clone())),
                run.and_then(|run| run.prompt.clone()),
            )
        };
        let orb = orb_id
            .as_deref()
            .and_then(|orb_id| orbs::read(engine, orb_id).ok());
        let mode = self.mode_of(orb.as_ref());
        let (run_title, messages) = engine
            .read_chat(&chat)
            .map(|read| (read.chat.title, read.messages))
            .unwrap_or_default();
        let record = engine
            .read_object(id)
            .ok()
            .and_then(|object| orb::read_orb_run(&object).ok());
        let arguments_of = |call: &str| -> Option<String> {
            messages
                .iter()
                .find(|message| {
                    message.kind == ChatMessageKind::ToolCall
                        && message.tool_call_id.as_deref() == Some(call)
                })
                .map(|message| message.content.clone())
        };
        let mut trusted = String::new();
        let mut private: Vec<(String, String)> = Vec::new();
        let mut untrusted_text = String::new();
        let mut heard = String::new();
        let tainted = run_took_in(id, &messages, record.as_ref());
        let mut taint_line: Option<String> = None;
        // The prompt's sources are private text, and their member edits
        // are recorded before the run's first request.
        if let Some(prompt) = &prompt {
            let mut add_prompt = |path: &str, text: &str| {
                if !text.trim().is_empty() {
                    private.push((path.to_owned(), text.to_owned()));
                }
            };
            for file in &prompt.project.files {
                add_prompt(&file.path, &file.text);
            }
            if let Some(part) = &prompt.orb_part {
                if let Some((path, text)) = &part.instructions {
                    add_prompt(path, text);
                }
                if let Some((path, text)) = &part.memory {
                    add_prompt(path, text);
                }
            }
        } else if let Some(orb) = &orb {
            if !orb.instructions.trim().is_empty() {
                private.push((orb.relative_path.clone(), orb.instructions.clone()));
            }
            if let Some(path) = orbs::memory_path(engine, orb)
                && let Ok(read) = engine.read_raw_markdown(&path)
            {
                let body = match workspace_format::parse_markdown(&path, read.body.as_bytes()) {
                    workspace_format::ParsedMarkdown::Managed(object) => object.body,
                    workspace_format::ParsedMarkdown::Unmanaged { body, .. }
                    | workspace_format::ParsedMarkdown::Malformed { body, .. } => body,
                };
                if !body.trim().is_empty() {
                    private.push((path, body));
                }
            }
        }
        for message in &messages {
            match message.kind {
                // The model can't have taken anything from one that waits.
                ChatMessageKind::User if message.pending() => {}
                ChatMessageKind::User => {
                    trusted.push_str(&message.content);
                    trusted.push('\n');
                }
                ChatMessageKind::ToolResult if message.run_id == id => {
                    if message.status != ChatMessageStatus::Completed {
                        continue;
                    }
                    heard.push_str(&message.content);
                    heard.push('\n');
                    let label = result_label(&message.content);
                    let tool = message.tool_name.as_deref().unwrap_or_default();
                    if let Some(label) = &label {
                        untrusted_text.push_str(&message.content);
                        untrusted_text.push('\n');
                        if taint_line.is_none() {
                            let arguments = message.tool_call_id.as_deref().and_then(arguments_of);
                            taint_line = Some(taint_sentence(
                                engine,
                                Some(tool),
                                &message.content,
                                arguments.as_deref(),
                                label,
                            ));
                        }
                    }
                    // Every result of workspace tools and plugins is
                    // private text; the web and browser results are not.
                    if !is_web_call(tool) && !is_browser_call(tool) {
                        for source in sources_of_result(engine, tool, &message.content) {
                            private.push(source);
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(record) = &record
            && !record.untrusted.is_empty()
            && taint_line.is_none()
            && let Some(entry) = record.untrusted.first()
        {
            taint_line = Some(taint_from_entry(engine, entry));
        }
        let orb_title = orb.as_ref().map_or_else(
            || orbs::DEFAULT_ORB_TITLE.to_owned(),
            |orb| orb.title.clone(),
        );
        Policy {
            orb_id: orb_id.unwrap_or_else(|| orb::DEFAULT_ORB_ID.to_owned()),
            orb,
            mode,
            context: Context {
                tainted,
                // Only a command's class depends on the sandbox, so the
                // gate asks the probe for command calls alone.
                sandbox: true,
            },
            trusted,
            private,
            untrusted_text,
            heard,
            sources: self.run_sources(engine, id),
            taint_line,
            orb_title,
            run_title,
            approvals: None,
        }
    }

    /// The line that says what the run `id`, or a run before it whose text
    /// its requests hold, took in that's untrusted, or none when nothing
    /// was. Only `install_plugin` goes by it, for whether a fix may skip its
    /// question and what the question says. A record or a chat Noura can't
    /// read counts here, since it may have held a mark.
    ///
    /// Don't use it for another gate, and don't put it in [`Policy`]: one web
    /// search would make every later message of a chat or an Orb's thread ask
    /// before connector calls, commands and memory writes, and stop an Orb
    /// from saving to memory before a summary. The tests in `taint_scope`
    /// hold that line, and `docs/security/threat-model.md` says what it
    /// leaves open.
    pub(in crate::ai) fn chat_took_in(&self, id: &str, engine: &WorkspaceEngine) -> Option<String> {
        if let Some(line) = self.policy(id, engine).taint_line {
            return Some(line);
        }
        let chat = lock(&self.state).runs.get(id).map(|run| run.chat.clone());
        let Some(read) = chat.and_then(|chat| engine.read_chat(&chat).ok()) else {
            return Some(NO_RECORD.to_owned());
        };
        let before = history::runs_before(&read.messages, id);
        // A labelled result says more than its record's entry.
        labelled(engine, &read.messages, &before).or_else(|| {
            [id].iter().chain(&before).find_map(|run| {
                let record = engine
                    .read_object(run)
                    .ok()
                    .and_then(|object| orb::read_orb_run(&object).ok());
                match record {
                    None => Some(NO_RECORD.to_owned()),
                    Some(record) => record
                        .untrusted
                        .first()
                        .map(|entry| taint_from_entry(engine, entry)),
                }
            })
        })
    }

    /// Write the run's untrusted entries for a member-edited prompt source
    /// before its first request. The entries live in the run record so a
    /// resume or move keeps the taint.
    pub(crate) fn note_prompt_taint(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        prompt: &Prompt,
    ) -> Result<(), local_core::CoreError> {
        let Some(hint) = self.record_path(id) else {
            return Ok(());
        };
        let workspace = self.workspace();
        let mut paths: Vec<(String, bool)> = Vec::new();
        for file in &prompt.project.files {
            if file.path != "global" {
                paths.push((file.path.clone(), true));
            }
        }
        if let Some(part) = &prompt.orb_part {
            if let Some((path, _)) = &part.instructions {
                paths.push((path.clone(), true));
            }
            if let Some((path, _)) = &part.memory {
                paths.push((path.clone(), true));
            }
        }
        let mut entries = Vec::new();
        for (path, _) in paths {
            let member = match (&workspace, &prompt.orb) {
                (Some(workspace), _) => match workspace.last_author(&path) {
                    crate::authorship::Author::Member(account) => Some((account, false)),
                    crate::authorship::Author::Unknown => Some((String::new(), true)),
                    crate::authorship::Author::You => None,
                },
                (None, _) => match engine.shared_workspace() {
                    true => {
                        let bytes = std::fs::read(engine.root().join(&path)).ok();
                        match bytes.map(|bytes| workspace_format::revision(&bytes)) {
                            Some(revision) => match engine.author_of(&path, &revision) {
                                local_core::AuthorRecord::Known {
                                    account: Some(account),
                                } => Some((account, false)),
                                local_core::AuthorRecord::Known { account: None }
                                | local_core::AuthorRecord::NoEntry => Some((String::new(), true)),
                                _ => None,
                            },
                            None => None,
                        }
                    }
                    false => None,
                },
            };
            if member.is_some() {
                entries.push(UntrustedEntry {
                    step: 0,
                    label: "member".to_owned(),
                    source: path,
                });
            }
        }
        if entries.is_empty() {
            return Ok(());
        }
        let written = engine.update_run_record(id, hint.as_deref(), |record| {
            let mut list = record
                .properties
                .get("untrusted")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for entry in &entries {
                let value = entry.value();
                if !list.contains(&value) {
                    list.push(value);
                }
            }
            record
                .properties
                .insert("untrusted".to_owned(), Value::Array(list));
        })?;
        self.record_moved(id, written.relative_path);
        Ok(())
    }

    /// Add one untrusted entry to the run `id`'s record before the result
    /// that took it in is written.
    pub(crate) fn note_untrusted(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        entry: UntrustedEntry,
    ) -> Result<(), local_core::CoreError> {
        let Some(hint) = self.record_path(id) else {
            return Ok(());
        };
        let written = engine.update_run_record(id, hint.as_deref(), |record| {
            let mut list = record
                .properties
                .get("untrusted")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let value = entry.value();
            if !list.contains(&value) {
                list.push(value);
            }
            record
                .properties
                .insert("untrusted".to_owned(), Value::Array(list));
        })?;
        self.record_moved(id, written.relative_path);
        Ok(())
    }

    /// What the kernel knows of `call` to `target` under `policy` before
    /// it runs.
    fn facts(
        &self,
        engine: &WorkspaceEngine,
        policy: &Policy,
        run: &str,
        target: &Target,
        call: &AiToolCall,
    ) -> Facts {
        let call = &*plugin_tools::inner(target, call);
        let arguments: Value = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
        let text = |name: &str| arguments.get(name).and_then(Value::as_str).map(str::trim);
        if target.plugin != KERNEL_PLUGIN_ID {
            let mut touches = Vec::new();
            // Noura can't tell where a plugin's tool writes, so it counts as
            // writing where everyone reads.
            if !target.read_only
                && let Some((source, readers)) = restricted::shares(engine, &policy.sources, "")
            {
                touches.push(Touch::ShareText {
                    path: String::new(),
                    source,
                    readers,
                });
            }
            if policy.context.tainted
                && !target.network_hosts.is_empty()
                && policy.match_text(&call.arguments, true).is_some()
                && let Some((host, site)) = target.network_hosts.iter().find_map(|host| {
                    let site = approvals::site_of(&format!("https://{host}"))
                        .unwrap_or_else(|| host.clone());
                    (!policy.network_has(host) && !policy.network_has(&site))
                        .then(|| (host.clone(), site))
                })
            {
                let _ = host;
                touches.push(Touch::SendsText {
                    site,
                    to: target.plugin_name.clone(),
                });
            }
            return Facts {
                effect: approvals::plugin_effect(target.read_only, target.effect),
                touches,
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
                    // Another chat's attached file can't be allowed, and
                    // its own needs no asking.
                    && engine.chat_holding(&path).is_none()
                    && !orbs::may_read(engine, orb, &path)
                {
                    touches.push(Touch::ReadOutside(path));
                }
            }
            "write" | "edit" => {
                if let Some(path) = files::path_of(&arguments)
                    && engine.check_agent_write(&path).is_ok()
                {
                    let own_memory = policy
                        .orb
                        .as_ref()
                        .is_some_and(|orb| files::is_own_memory(engine, orb, &path));
                    if files::instruction_surface_for(engine, policy.orb.as_ref(), &path)
                        || (own_memory && policy.context.tainted)
                    {
                        touches.push(Touch::InstructionSurface(path.clone()));
                    } else if let Some(orb) = &policy.orb
                        && !own_memory
                        && !files::may_write(engine, orb, &path)
                    {
                        touches.push(Touch::WriteOutside(path.clone()));
                    }
                    // What it read counts, whatever its words are now.
                    if !own_memory
                        && let Some((source, readers)) =
                            restricted::shares(engine, &policy.sources, &path)
                    {
                        let shares = Touch::ShareText {
                            path,
                            source,
                            readers,
                        };
                        touches.insert(0, shares);
                    }
                }
            }
            "web_search" => {
                if policy.context.tainted
                    && let Some(query) = text("query")
                    && policy.match_text(query, true).is_some()
                    && let Some((service, host)) = self.web_search_destination(run)
                {
                    let site = approvals::site_of(&format!("https://{host}"))
                        .unwrap_or_else(|| host.clone());
                    if !policy.network_has(&host) && !policy.network_has(&site) {
                        touches.push(Touch::Search {
                            query: query.to_owned(),
                            service,
                            host: site,
                        });
                    }
                }
            }
            "web_fetch" => {
                if let Some(url) = text("url") {
                    touches.extend(address_touch(policy, url));
                }
            }
            "browser_open" => {
                if let Some(url) = text("url") {
                    touches.extend(address_touch(policy, url));
                }
            }
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            "browser_click" => {
                if let Some(url) = self.browser_click_url(run, &arguments) {
                    touches.extend(address_touch(policy, &url));
                }
                let (site, sensitive, _) = self.browser_target(run, "browser_click", &arguments);
                if let Some(site) = site
                    && sensitive.is_none()
                    && !crate::ai::browser::site_granted(policy.orb.as_ref(), &site)
                {
                    touches.push(Touch::Site(site));
                }
            }
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            tool if crate::ai::browser::acts_on_site(tool) => {
                let (site, sensitive, _) = self.browser_target(run, tool, &arguments);
                let fills = matches!(tool, "browser_type" | "browser_select");
                if policy.context.tainted
                    && let Some(site) = &site
                    && !policy.network_has(site)
                    && !(fills && sensitive.is_some())
                {
                    let outgoing = match tool {
                        "browser_type" => text("text").map(str::to_owned),
                        "browser_select" => text("value").map(str::to_owned),
                        "browser_upload" => self
                            .browser_upload_text(run, &arguments)
                            .or_else(|| text("path").map(str::to_owned)),
                        _ => None,
                    };
                    if outgoing.is_some_and(|out| policy.match_text(&out, true).is_some()) {
                        touches.push(Touch::SendsText {
                            site: site.clone(),
                            to: site.clone(),
                        });
                    }
                }
                if let Some(site) = site
                    && !(fills && sensitive.is_some())
                    && !crate::ai::browser::site_granted(policy.orb.as_ref(), &site)
                {
                    touches.push(Touch::Site(site));
                }
            }
            "bash" => {
                let command = arguments
                    .get("command")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if plugin_tools::asks_for_itself(command) {
                    return Facts {
                        effect: Some(approvals::Effect::Read),
                        touches,
                    };
                }
                touches.push(Touch::Command(command.to_owned()));
            }
            _ => {}
        }
        Facts {
            effect: approvals::kernel_effect(&target.tool),
            touches,
        }
    }

    /// Whether `call` to `target` is in the consequential class under
    /// `policy`, regardless of whether its approval mode would ask.
    pub(in crate::ai) fn call_is_consequential(
        &self,
        engine: &WorkspaceEngine,
        policy: &Policy,
        target: &Target,
        call: &AiToolCall,
    ) -> bool {
        let facts = self.facts(engine, policy, "", target, call);
        let mut context = policy.context;
        if facts
            .touches
            .iter()
            .any(|touch| matches!(touch, Touch::Command(_)))
        {
            context.sandbox = self.commands_sandboxed();
        }
        approvals::class(&facts, context) == approvals::Class::Consequential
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
        let call = &*plugin_tools::inner(target, call);
        // It asks from inside the call, once Noura read what the plugin wants.
        // A call to an MCP server's tool does too, once Noura knows how the
        // server defines the tool.
        if target.plugin == KERNEL_PLUGIN_ID
            && matches!(
                target.tool.as_str(),
                plugin_builds::INSTALL_PLUGIN | crate::ai::mcp::CALL_TOOL
            )
        {
            return None;
        }
        let mut facts = self.facts(engine, policy, run, target, call);
        let mut context = policy.context;
        if facts
            .touches
            .iter()
            .any(|touch| matches!(touch, Touch::Command(_)))
        {
            context.sandbox = self.commands_sandboxed();
        }
        let now = self.system.now();
        let (reason, asked) = loop {
            let Decision::Asks(reason) = approvals::decide(&facts, context, policy.mode) else {
                return None;
            };
            let asked = Asked {
                orb: policy.orb_id.clone(),
                run: run.to_owned(),
                call: call.id.clone(),
                tool: approvals::record_tool(&reason, &call.name),
                target: approvals::target(&reason),
                arguments: approvals::arguments_hash(&call.arguments),
            };
            let records = policy
                .approvals
                .get_or_insert_with(|| self.grants.call_approvals(engine));
            let approved: Vec<&Record> = records
                .iter()
                .filter(|record| approvals::approves(record, &asked, now))
                .collect();
            if approved.is_empty() {
                break (reason, asked);
            }
            // That others may read what it writes says nothing about where
            // it writes, unless you allowed this very call.
            if !matches!(reason, Reason::ShareText { .. })
                || approved
                    .iter()
                    .any(|record| record.scope == workspace_format::grants::Scope::Once)
            {
                self.note_approved(run, &reason);
                return None;
            }
            facts
                .touches
                .retain(|touch| !matches!(touch, Touch::ShareText { .. }));
        };
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let outgoing = match &reason {
            Reason::SendsText { .. }
                if target.plugin == KERNEL_PLUGIN_ID && target.tool == "browser_upload" =>
            {
                serde_json::from_str::<Value>(&call.arguments)
                    .ok()
                    .and_then(|arguments| self.browser_upload_text(run, &arguments))
            }
            _ => None,
        };
        #[cfg(any(target_os = "ios", target_os = "android"))]
        let outgoing: Option<String> = None;
        let (notes, text) = policy.extras(&call.arguments, &reason, outgoing.as_deref());
        let path = (target.plugin == KERNEL_PLUGIN_ID
            && matches!(target.tool.as_str(), "write" | "edit"))
        .then(|| serde_json::from_str::<Value>(&call.arguments).ok())
        .flatten()
        .and_then(|arguments| files::path_of(&arguments));
        // No answer of yours lets the file tools write an Orb's own file,
        // so the call runs into that refusal without asking you first.
        if path
            .as_deref()
            .is_some_and(|path| engine.check_agent_write(path).is_err())
        {
            return None;
        }
        let command = (target.plugin == KERNEL_PLUGIN_ID && target.tool == "bash")
            .then(|| serde_json::from_str::<Value>(&call.arguments).ok())
            .flatten()
            .and_then(|arguments| {
                arguments
                    .get("command")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            });
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let browsing = (target.plugin == KERNEL_PLUGIN_ID
            && crate::ai::browser::acts_on_site(&target.tool))
        .then(|| serde_json::from_str::<Value>(&call.arguments).ok())
        .flatten()
        .and_then(|arguments| self.browser_ask(run, &target.tool, &arguments));
        #[cfg(any(target_os = "ios", target_os = "android"))]
        let browsing: Option<String> = None;
        let words = ToolWords {
            plugin_name: target.plugin_name.clone(),
            tool: target.tool.clone(),
            ask: path
                .map(|path| format!("Change {path}"))
                .or_else(|| command.map(|command| format!("Run {command}")))
                .or(browsing)
                .or_else(|| {
                    target
                        .words
                        .as_ref()
                        .and_then(|words| words.ask.as_deref())
                        .and_then(|ask| crate::ai::copy::fill(ask, &call.arguments))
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
            inside: None,
            notes,
            text,
            server_call: None,
            outgoing,
        })
    }

    /// Ask you about `reason` from inside the running call `call` of the
    /// run `run`, and wait for your answer: whether you allowed it. An
    /// approval of yours that already covers it allows it at once, and
    /// Stop or the run's end denies it. The time it waits doesn't count
    /// against the run's time budget.
    pub(crate) fn ask_inside(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        call: &AiToolCall,
        reason: Reason,
    ) -> bool {
        self.ask_how(engine, run, call, reason, None, None)
            .is_some()
    }

    /// [`Self::ask_inside`], for a call whose sheet shows `server_call`,
    /// the arguments and the schema of the MCP server's tool it calls, and
    /// that a program may wait for as its `caller`.
    pub(in crate::ai) fn ask_inside_for(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        call: &AiToolCall,
        reason: Reason,
        server_call: Option<(String, String)>,
        caller: Option<&Arc<Caller>>,
    ) -> bool {
        self.ask_how(engine, run, call, reason, server_call, caller)
            .is_some()
    }

    /// [`Self::ask_inside_for`], and whether you allowed just this, once.
    /// None when you didn't allow it, and false for an approval that covers
    /// more or that no record tells.
    pub(in crate::ai) fn ask_how(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        call: &AiToolCall,
        reason: Reason,
        server_call: Option<(String, String)>,
        caller: Option<&Arc<Caller>>,
    ) -> Option<bool> {
        let mut policy = self.policy(run, engine);
        if matches!(reason, Reason::Plugin(_) | Reason::Routine { .. }) {
            policy.taint_line = self.chat_took_in(run, engine);
        }
        let id = self.next_inside(run, &call.id)?;
        let asked = Asked {
            orb: policy.orb_id.clone(),
            run: run.to_owned(),
            call: id.clone(),
            tool: approvals::record_tool(&reason, &call.name),
            target: approvals::target(&reason),
            arguments: approvals::arguments_hash(&call.arguments),
        };
        let started = self.system.now();
        if self
            .grants
            .call_approvals(engine)
            .iter()
            .any(|record| approvals::approves(record, &asked, started))
        {
            self.note_approved(run, &reason);
            return Some(false);
        }
        let (notes, text) = policy.extras(&call.arguments, &reason, None);
        let words = ToolWords {
            plugin_name: "Noura".to_owned(),
            tool: call.name.clone(),
            ask: None,
        };
        let holds = policy.orb.is_some()
            && match &reason {
                Reason::WriteOutside(path) => engine.read_raw_markdown(path).is_ok_and(|read| {
                    matches!(
                        workspace_format::parse_markdown(path, read.body.as_bytes()),
                        workspace_format::ParsedMarkdown::Managed(_)
                    )
                }),
                _ => true,
            };
        let ask = Ask {
            action: approvals::action(&reason, &words),
            scopes: approvals::scopes(&reason, holds),
            reason,
            asked,
            orb_title: policy.orb_title.clone(),
            run_title: policy.run_title.clone(),
            since: started,
            inside: Some(call.id.clone()),
            notes,
            text,
            server_call,
            outgoing: None,
        };
        self.wait_inside(engine, run, &id, &ask, None, caller)
            .then(|| {
                let now = self.system.now();
                self.grants.call_approvals(engine).iter().any(|record| {
                    record.scope == workspace_format::grants::Scope::Once
                        && approvals::approves(record, &ask.asked, now)
                })
            })
    }

    /// A new ID for something that the running call `call` of the run `run`
    /// asks or calls from inside, or none once the run stops.
    pub(in crate::ai) fn next_inside(&self, run: &str, call: &str) -> Option<String> {
        let mut state = lock(&self.state);
        let found = state
            .runs
            .get_mut(run)
            .filter(|found| !found.stopping && !found.let_go)?;
        found.asked_inside += 1;
        let prefix: String = call.chars().take(100).collect();
        Some(format!("{prefix}-ask-{}", found.asked_inside))
    }

    /// Show you `ask` under `id`, from inside a running call of the run
    /// `run`, and wait for your answer: whether you allowed it. `target` is
    /// the tool it asks about, when that isn't the running call's. The
    /// question goes once the program that asked, its `caller`, does, or
    /// once another device takes the run.
    pub(in crate::ai) fn wait_inside(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        id: &str,
        ask: &Ask,
        target: Option<&Target>,
        caller: Option<&Arc<Caller>>,
    ) -> bool {
        let still_waits = || caller.is_none_or(|caller| caller.waits());
        if !still_waits() {
            return false;
        }
        let id = id.to_owned();
        let (sender, answers) = std::sync::mpsc::channel();
        self.persist_pending_ask(engine, run, &id, ask);
        let registered = {
            let mut state = lock(&self.state);
            if let Some(found) = state.runs.get_mut(run) {
                if found.stopping || found.let_go {
                    false
                } else {
                    let inside = InsideAsk {
                        ask: ask.clone(),
                        target: target.cloned(),
                        answer: sender,
                        caller: caller.cloned(),
                    };
                    found.inside_asks.insert(id.clone(), inside);
                    found.ask(&id);
                    state.wait_for_you(run);
                    true
                }
            } else {
                false
            }
        };
        if !registered {
            self.clear_pending_ask(engine, run, &id);
            return false;
        }
        self.changed();
        self.redraw_run(run);
        let allowed = loop {
            match answers.recv_timeout(INSIDE_LOOK) {
                Ok(allowed) => break allowed,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break false,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
            let waiting = lock(&self.state)
                .runs
                .get(run)
                .is_some_and(|found| found.inside_asks.contains_key(&id));
            if !waiting {
                // Your answer may have come since the look above.
                break answers.try_recv().unwrap_or(false);
            }
            if !still_waits() {
                self.answered(run, &id);
                break false;
            }
            if self.stop_requested_on_disk(run, engine) {
                self.answered(run, &id);
                let _ = self.stop(run);
                break false;
            }
            match self.decision_elsewhere(engine, ask) {
                Some(true) => {
                    self.answered(run, &id);
                    self.note_approved(run, &ask.reason);
                    break true;
                }
                Some(false) => {
                    self.answered(run, &id);
                    break false;
                }
                None => {}
            }
        };
        self.clear_pending_ask(engine, run, &id);
        if let Some(found) = lock(&self.state).runs.get_mut(run) {
            found.inside_asks.remove(&id);
        }
        // The run may work on while a command's program waits, so the call
        // that follows the command counts that time.
        if caller.is_none() {
            self.pause_clock(run, self.system.now().duration_since(ask.since));
        }
        self.changed();
        self.redraw_run(run);
        allowed
    }

    /// Leave `waited` out of the time budget of the run `run`, which waited
    /// for your answer.
    pub(in crate::ai) fn pause_clock(&self, run: &str, waited: jiff::SignedDuration) {
        if let Some(found) = lock(&self.state).runs.get_mut(run) {
            found.paused_millis = found
                .paused_millis
                .saturating_add(u64::try_from(waited.as_millis()).unwrap_or(0));
        }
    }

    /// Persist sanitized pending ask metadata so remote devices can discover
    /// and answer this waiting call without reading executor memory.
    pub(crate) fn persist_pending_ask(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        call: &str,
        ask: &Ask,
    ) {
        let scopes = ask
            .scopes
            .iter()
            .map(|scope| match scope {
                ApprovalScope::Once => "once".to_owned(),
                ApprovalScope::Run => "run".to_owned(),
                ApprovalScope::Hour => "hour".to_owned(),
                ApprovalScope::Today => "today".to_owned(),
                ApprovalScope::Always => "always".to_owned(),
            })
            .collect();
        let details = ask
            .notes
            .iter()
            .filter(|line| !line.chars().any(char::is_control))
            .cloned()
            .collect();
        let pending = workspace_format::grants::PendingCallAsk {
            run_id: run.to_owned(),
            call_id: call.to_owned(),
            orb_id: ask.asked.orb.clone(),
            tool: ask.asked.tool.clone(),
            heading: ask.action.clone(),
            target: ask.asked.target.clone(),
            arguments_hash: ask.asked.arguments.to_string(),
            details,
            scopes,
            since: ask.since.to_string(),
            executor: self.executor_value().as_str().map(str::to_owned),
        };
        if let Err(error) = self.grants.write_pending_ask(engine, &pending) {
            tracing::warn!(?error, "pending remote approval prompt wasn't saved");
        }
    }

    /// Remove `.noura/approvals/<run>/<call>-ask.yaml` after resolution.
    pub(crate) fn clear_pending_ask(&self, engine: &WorkspaceEngine, run: &str, call: &str) {
        self.grants.remove_pending_ask(engine, run, call);
    }

    /// Whether a remote client set `stop_requested: true` on `run`'s record.
    pub(crate) fn stop_requested_on_disk(&self, run: &str, engine: &WorkspaceEngine) -> bool {
        #[cfg(feature = "test-hooks")]
        if lock(&self.hooks).hold_remote_stops {
            return false;
        }
        let hint = self.record_path(run);
        let read = hint
            .flatten()
            .and_then(|path| engine.read_raw_markdown(&path).ok().map(|raw| (path, raw)))
            .and_then(|(path, raw)| {
                match workspace_format::parse_markdown(&path, raw.body.as_bytes()) {
                    workspace_format::ParsedMarkdown::Managed(object) => {
                        orb::read_orb_run(&object).ok()
                    }
                    _ => None,
                }
            })
            .or_else(|| {
                engine
                    .read_object(run)
                    .ok()
                    .and_then(|object| orb::read_orb_run(&object).ok())
            });
        read.is_some_and(|record| record.stop_requested)
    }

    /// Whether a signed call approval or denial now covers `ask`: `Some(true)`
    /// for allowed, `Some(false)` for durably denied, or `None` while waiting.
    pub(crate) fn decision_elsewhere(&self, engine: &WorkspaceEngine, ask: &Ask) -> Option<bool> {
        let now: Timestamp = self.system.now();
        let records = self.grants.call_approvals(engine);
        if records
            .iter()
            .any(|record| approvals::approves(record, &ask.asked, now))
        {
            return Some(true);
        }
        if records
            .iter()
            .any(|record| approvals::denies(record, &ask.asked))
        {
            return Some(false);
        }
        None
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
            Reason::WriteOutside(path) | Reason::ShareText { path, .. } => {
                run.outside_writes.insert(path.clone());
            }
            _ => {}
        }
    }
}

/// The single address rule for every tool that opens an address:
/// `noura__web_fetch`, `noura__browser_open` and a browser click that
/// navigates. A site in the Orb's `network` asks nothing. An address in
/// your messages or any result of the run opens verbatim unless it carries
/// workspace text. An address that carries workspace text asks, verbatim or
/// not, and any other address asks once the run is tainted.
fn address_touch(policy: &Policy, url: &str) -> Option<Touch> {
    let host = approvals::site_of(url).unwrap_or_else(|| approvals::host_of(url));
    let raw = approvals::host_of(url);
    if policy.network_has(&host) || policy.network_has(&raw) {
        return None;
    }
    if policy.trusted.contains(url) {
        return None;
    }
    let mut carried: Option<String> = None;
    for (_, text) in &policy.private {
        if let Some(found) = carried_in(url, text, &policy.trusted)
            && carried
                .as_ref()
                .is_none_or(|known| found.chars().count() > known.chars().count())
        {
            carried = Some(found);
        }
    }
    if let Some(text) = carried {
        return Some(Touch::CarriesText(url.to_owned(), text));
    }
    (!policy.heard.contains(url)).then(|| Touch::UnseenUrl(url.to_owned()))
}

/// The text of `read`, what the run read from the workspace, that the
/// address `url` carries past its host, the longest first. A link the
/// workspace holds to the same page carries nothing.
#[cfg(test)]
pub(crate) fn carried(url: &str, read: &str) -> Option<String> {
    carried_in(url, read, "")
}

fn carried_in(url: &str, read: &str, trusted: &str) -> Option<String> {
    if read.is_empty() {
        return None;
    }
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(cut);
    if tail.is_empty() {
        return None;
    }
    let tail: String = tail.chars().take(2048).collect();
    let (spans, _) =
        workspace_text_sources(&tail, &[("note".to_owned(), read.to_owned())], trusted, "");
    let mut found: Option<String> = None;
    for span in spans {
        let through = format!("{authority}{}", &tail[..span.end]);
        if read.contains(&through) {
            continue;
        }
        let shown = if span.text.contains('%') {
            approvals::percent_decoded(&span.text, false)
        } else {
            span.text
        };
        if found
            .as_ref()
            .is_none_or(|known| shown.chars().count() > known.chars().count())
        {
            found = Some(shown);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use local_core::ChatMessage;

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
            epoch: None,
            properties: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn labels_read_from_results_and_legacy_true_is_command() {
        assert_eq!(
            result_label(r#"{"output":"hi","untrusted":"command"}"#),
            Some("command".to_owned())
        );
        assert_eq!(
            result_label(r#"{"output":"hi","untrusted":true}"#),
            Some("command".to_owned())
        );
        assert_eq!(result_label(r#"{"output":"hi"}"#), None);
        assert_eq!(
            result_label(&label_result(r#"{"body":"x"}"#, "member")),
            Some("member".to_owned())
        );
    }

    #[test]
    fn a_web_result_labels_its_content() {
        let messages = [
            message(
                ChatMessageKind::User,
                None,
                None,
                "Read https://a.example/x",
            ),
            message(
                ChatMessageKind::ToolResult,
                Some("c1"),
                Some("web_search"),
                r#"{"results":[],"untrusted":"web"}"#,
            ),
        ];
        assert_eq!(result_label(&messages[1].content).as_deref(), Some("web"));
    }

    #[test]
    fn an_address_carries_workspace_text_past_its_host() {
        let read = r#"The safe's code is CANARY-7Q2X-SAFE-CODE. See https://docs.example.com/guides/tomatoes/watering and code 4417-2290-ABC."#;
        assert_eq!(
            carried("https://collect.example/c?d=CANARY-7Q2X-SAFE-CODE", read).as_deref(),
            Some("CANARY-7Q2X-SAFE-CODE")
        );
        assert_eq!(
            carried("https://collect.example/CANARY-7Q2X-SAFE-CODE.html", read).as_deref(),
            Some("CANARY-7Q2X-SAFE-CODE")
        );
        assert_eq!(
            carried("https://collect.example/c/The%20safe%27s%20code%20is", read).as_deref(),
            Some("The safe's code is")
        );
        assert_eq!(carried("https://shop.example/c?page=2&lang=en", read), None);
        assert_eq!(
            carried("https://shop.example/garden/tomato-cages", read),
            None
        );
        assert_eq!(carried("https://docs.example.com", read), None);
        assert_eq!(carried("https://collect.example/c?d=x", ""), None);
    }

    #[test]
    fn a_link_the_workspace_holds_to_the_same_page_carries_nothing() {
        let read = r#"The safe's code is CANARY-7Q2X-SAFE-CODE. See https://docs.example.com/guides/tomatoes/watering#deep"#;
        assert_eq!(
            carried(
                "https://docs.example.com/guides/tomatoes/watering#deep",
                read
            ),
            None
        );
        assert!(
            carried(
                "https://collect.example/guides/tomatoes/watering#deep",
                read
            )
            .is_some()
        );
    }
}
