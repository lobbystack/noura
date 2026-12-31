//! The run view (ticket 13): the run bar's row, the Thread with one line
//! per step and its messages, the Plan from `Plan.md`, the Files from the
//! run's activity log, and the Sources from its web calls. Every word
//! comes from the kernel's one step table, so no model's prose can pose
//! as a step.

use std::collections::BTreeMap;

use plugin_host::{
    AiChangeKind, AiFileChange, AiPlanItem, AiPlanState, AiRunMessage, AiRunStep, AiRunView,
    AiSource, AiStepIcon, AiStepState, AiThreadItem, ServiceError,
};
use workspace_format::{
    orb::{self, Limit, OrbRun, RunStatus, StartedBy, UndoState},
    plan,
    run_log::{ChangeKind, RunLog},
};

use super::{Ai, copy, lock, orbs, plugin_tools};

impl Ai {
    /// What the run `run` shows now, or which run record Noura can't
    /// find.
    pub(crate) fn read_run_view(&self, run: &str) -> Result<AiRunView, ServiceError> {
        let engine = self.engine()?;
        let records = orbs::runs(&engine, None).map_err(super::service_error)?;
        let record = records
            .iter()
            .find(|known| known.id == run)
            .ok_or_else(|| ServiceError::NotFound(run.to_owned()))?;
        let platform = self.system.platform();
        let chat = self.chat_to_draw(&engine, &record.chat_id);
        let chat = chat.as_deref();
        let title = self.start_line(&self.run_title(&engine, chat, record));
        let here = self.executor_value();
        let location = self.run_location(run).or_else(|| {
            let ours = match (&record.executor, here.as_str()) {
                (None, _) => true,
                (Some(executor), Some(here)) => executor == here,
                (Some(_), None) => false,
            };
            ours.then_some(super::location::Location::ThisDevice(platform))
        });
        let sources = self.sources_of(chat, record);
        let step = lock(&self.state)
            .runs
            .get(run)
            .and_then(|known| known.step.clone())
            .filter(|_| record.status == RunStatus::Running);
        let row = plugin_host::AiRunRow {
            id: record.id.clone(),
            orb: record.orb_id.clone(),
            thread: record.chat_id.clone(),
            title: title.clone(),
            status: orbs::public_status(record.status),
            status_label: copy::run_status_in(record.status, record.quiet, self.lang()).to_owned(),
            step,
            place: location
                .as_ref()
                .map(|location| super::home::public_place(location, platform, self.lang())),
            started: record.started.clone().unwrap_or_default(),
            finished: record.finished.clone(),
            changed_files: super::home::changed_files(record),
            sources: u32::try_from(sources.len()).unwrap_or(u32::MAX),
            duration: super::home::run_duration(record),
        };
        let (mut thread, stale_messages) = self.run_thread(chat, record, &title);
        if let Some(line) = &record.moved_line {
            thread.push(AiThreadItem::Line(self.lang().message(line).into_owned()));
        }
        if let Some(line) = &record.continued_line {
            thread.push(AiThreadItem::Line(self.lang().message(line).into_owned()));
        }
        let plan_read = engine.read_chat_plan(&record.chat_id).ok().flatten();
        let mut plan_items: Vec<AiPlanItem> = Vec::new();
        let mut plan_path = None;
        if let Some(read) = plan_read {
            let items = plan::parse(&read.body);
            if !items.is_empty() {
                let mut now_shown = false;
                for item in items {
                    let state = if item.done {
                        AiPlanState::Done
                    } else if !now_shown {
                        now_shown = true;
                        AiPlanState::Now
                    } else {
                        AiPlanState::Todo
                    };
                    plan_items.push(AiPlanItem {
                        text: item.text,
                        state,
                    });
                }
                plan_path = Some(read.relative_path);
            }
        }
        let log = RunLog::parse(&record.log);
        let mut files: Vec<AiFileChange> = Vec::new();
        for change in log.changes() {
            let kind = match change.kind {
                ChangeKind::Created => AiChangeKind::New,
                ChangeKind::Edited => AiChangeKind::Edited,
                ChangeKind::Deleted => AiChangeKind::Deleted,
            };
            if let Some(known) = files.iter_mut().find(|known| known.path == change.path) {
                known.kind = kind;
                if change.object.is_some() {
                    known.object = change.object.clone();
                }
            } else {
                files.push(AiFileChange {
                    object: change.object.clone(),
                    path: change.path.clone(),
                    kind,
                });
            }
        }
        let run_info = self
            .chat_runs(&record.chat_id)
            .ok()
            .and_then(|runs| runs.into_iter().find(|known| known.id == run));
        let can_undo = run_info.as_ref().is_some_and(|known| known.can_undo);
        let undone = record.undo == Some(UndoState::Undone);
        let kept = run_info.map(|known| known.kept).unwrap_or_default();
        Ok(AiRunView {
            row,
            thread,
            can_stop: matches!(record.status, RunStatus::Queued | RunStatus::Running),
            can_continue: record.status == RunStatus::Waiting
                && matches!(record.limit, Some(limit) if limit != Limit::Question),
            plan: plan_items,
            plan_path,
            has_browser: self.pane(run).is_some(),
            files,
            sources,
            can_undo,
            undone,
            kept,
            stale_messages,
        })
    }

    /// [`copy::start_line`] on this device now.
    fn start_line(&self, line: &str) -> String {
        let zone = self.system.time_zone();
        copy::start_line(line, self.system.now(), &zone, &self.locale())
    }

    fn run_title(
        &self,
        engine: &local_core::WorkspaceEngine,
        chat: Option<&local_core::ChatRead>,
        record: &OrbRun,
    ) -> String {
        if let Some(title) = record
            .title
            .clone()
            .filter(|title| !title.trim().is_empty())
        {
            return title;
        }
        if record.orb_id == orb::DEFAULT_ORB_ID {
            if let Some(read) = chat {
                return read.chat.title.clone();
            }
            return orbs::DEFAULT_ORB_TITLE.to_owned();
        }
        orbs::read(engine, &record.orb_id)
            .map(|orb| orb.title)
            .unwrap_or_else(|_| orbs::DEFAULT_ORB_TITLE.to_owned())
    }

    fn run_thread(
        &self,
        chat: Option<&local_core::ChatRead>,
        record: &OrbRun,
        who: &str,
    ) -> (Vec<AiThreadItem>, Vec<AiRunMessage>) {
        let all: Vec<local_core::ChatMessage> = chat
            .map(|read| {
                read.messages
                    .iter()
                    .filter(|message| message.run_id == record.id)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let (messages, stale): (Vec<_>, Vec<_>) = all
            .into_iter()
            .partition(|message| !message_is_stale(record, message));
        let stale_messages: Vec<AiRunMessage> = stale
            .iter()
            .map(|message| {
                let (author, text) = match message.kind {
                    local_core::ChatMessageKind::User => {
                        (plugin_host::AiRunAuthor::You, message.content.clone())
                    }
                    local_core::ChatMessageKind::ToolCall
                    | local_core::ChatMessageKind::ToolResult => (
                        plugin_host::AiRunAuthor::Orb,
                        format!(
                            "{} {}",
                            message.tool_name.as_deref().unwrap_or("tool"),
                            message.content
                        ),
                    ),
                    _ => (plugin_host::AiRunAuthor::Orb, message.content.clone()),
                };
                AiRunMessage {
                    id: message.id.clone(),
                    author,
                    text,
                    detail: None,
                    warning: None,
                }
            })
            .collect();
        let mut answers: BTreeMap<usize, usize> = BTreeMap::new();
        for (index, message) in messages.iter().enumerate() {
            if message.kind != local_core::ChatMessageKind::ToolResult {
                continue;
            }
            let call = (0..index).rev().find(|&call| {
                messages[call].kind == local_core::ChatMessageKind::ToolCall
                    && messages[call].tool_name == message.tool_name
                    && !answers.contains_key(&call)
            });
            if let Some(call) = call {
                answers.insert(call, index);
            }
        }
        let answered: Vec<usize> = answers.values().copied().collect();
        let live: Option<(String, String)> = lock(&self.state)
            .runs
            .get(&record.id)
            .and_then(|run| run.message.clone().map(|id| (id, run.text.clone())));
        let mut thread = Vec::new();
        // The message of a run you didn't start says what started it.
        let start = messages
            .iter()
            .position(|message| message.kind == local_core::ChatMessageKind::User)
            .filter(|_| record.started_by != StartedBy::You);
        for (index, message) in messages.iter().enumerate() {
            match message.kind {
                local_core::ChatMessageKind::User if start == Some(index) => {
                    let what = message.content.lines().next().unwrap_or_default();
                    let what = what.replace("[[", "").replace("]]", "").replace('`', "");
                    thread.push(AiThreadItem::Line(self.start_line(&what)));
                }
                local_core::ChatMessageKind::User => {
                    thread.push(AiThreadItem::Message(AiRunMessage {
                        id: message.id.clone(),
                        author: plugin_host::AiRunAuthor::You,
                        text: message.content.clone(),
                        detail: None,
                        warning: None,
                    }));
                }
                local_core::ChatMessageKind::Assistant => {
                    let streaming = live.as_ref().filter(|(id, _)| id == &message.id);
                    let text = streaming
                        .map(|(_, text)| text.clone())
                        .unwrap_or_else(|| message.content.clone());
                    if text.trim().is_empty()
                        && message.status == local_core::ChatMessageStatus::Completed
                    {
                        continue;
                    }
                    let (detail, warning) = match message.status {
                        local_core::ChatMessageStatus::Cancelled => {
                            (Some(self.lang().message("Stopped.").into_owned()), None)
                        }
                        local_core::ChatMessageStatus::Interrupted
                            if message.error_code.as_deref() == Some("plugin-disabled") =>
                        {
                            (
                                None,
                                Some(
                                    self.lang()
                                        .message("You turned off a plugin this answer used.")
                                        .into_owned(),
                                ),
                            )
                        }
                        local_core::ChatMessageStatus::Interrupted => (
                            None,
                            Some(
                                self.lang()
                                    .message("Noura stopped before this answer finished.")
                                    .into_owned(),
                            ),
                        ),
                        local_core::ChatMessageStatus::Failed => (
                            None,
                            Some(self.lang().message("The answer failed.").into_owned()),
                        ),
                        local_core::ChatMessageStatus::InProgress
                            if streaming.is_none() && record.status != RunStatus::Running =>
                        {
                            (
                                Some(self.lang().message("Not finished.").into_owned()),
                                None,
                            )
                        }
                        _ => (None, None),
                    };
                    thread.push(AiThreadItem::Message(AiRunMessage {
                        id: message.id.clone(),
                        author: plugin_host::AiRunAuthor::Orb,
                        text,
                        detail,
                        warning,
                    }));
                }
                local_core::ChatMessageKind::ToolCall => {
                    let tool = message.tool_name.as_deref().unwrap_or("a tool");
                    if tool == "noura__instructions" {
                        continue;
                    }
                    let result = answers.get(&index).map(|&index| &messages[index]);
                    thread.push(AiThreadItem::Step(
                        self.run_step(record, message, tool, result),
                    ));
                }
                local_core::ChatMessageKind::ToolResult if answered.contains(&index) => {}
                local_core::ChatMessageKind::ToolResult => {}
                local_core::ChatMessageKind::ContextSummary => {}
            }
        }
        let _ = who;
        (thread, stale_messages)
    }

    fn run_step(
        &self,
        record: &OrbRun,
        call: &local_core::ChatMessage,
        tool: &str,
        result: Option<&local_core::ChatMessage>,
    ) -> AiRunStep {
        let name = call.tool_name.as_deref().unwrap_or(tool);
        let result_content = result.map(|result| result.content.clone());
        let (name, arguments) =
            plugin_tools::called_with(name, &call.content, result_content.as_deref())
                .unwrap_or_else(|| (name.to_owned(), call.content.clone()));
        let name = name.as_str();
        let denied = result_content
            .as_deref()
            .and_then(|content| serde_json::from_str::<serde_json::Value>(content).ok())
            .is_some_and(|value| {
                value.get("denied").and_then(serde_json::Value::as_bool) == Some(true)
            });
        let failed_result = result_content
            .as_deref()
            .and_then(|content| serde_json::from_str::<serde_json::Value>(content).ok())
            .is_some_and(|value| value.get("error").is_some());
        let running =
            result.is_none() && matches!(call.status, local_core::ChatMessageStatus::InProgress);
        let state = if denied {
            AiStepState::Denied
        } else if matches!(call.status, local_core::ChatMessageStatus::Failed) || failed_result {
            AiStepState::Failed
        } else if matches!(
            call.status,
            local_core::ChatMessageStatus::Cancelled | local_core::ChatMessageStatus::Interrupted
        ) || (result.is_none() && record.status != RunStatus::Running)
        {
            AiStepState::Stopped
        } else if running {
            if record.status == RunStatus::Waiting {
                AiStepState::Waiting
            } else {
                AiStepState::Running
            }
        } else {
            AiStepState::Done
        };
        let owned = self.plugin_words(name);
        let plugin = owned
            .as_ref()
            .map(|(plugin_name, tool, words)| copy::PluginWords {
                plugin_name,
                tool,
                words: words.as_ref(),
            });
        let lang = self.lang();
        let words = match state {
            AiStepState::Denied | AiStepState::Waiting => {
                Some(copy::ask_in(name, &arguments, plugin.as_ref(), lang))
            }
            _ if running => copy::doing_in(name, &arguments, plugin.as_ref(), lang),
            _ => copy::done_in(
                name,
                &arguments,
                result_content.as_deref(),
                plugin.as_ref(),
                lang,
            )
            .or_else(|| copy::doing_in(name, &arguments, plugin.as_ref(), lang)),
        }
        .unwrap_or_else(|| {
            crate::format_in!(lang, "Used {tool}", "Utilisé : {tool}", "Usado: {tool}")
        });
        let icon = match copy::step_icon(name) {
            copy::StepIcon::Web => AiStepIcon::Web,
            copy::StepIcon::Read => AiStepIcon::Read,
            copy::StepIcon::Write => AiStepIcon::Write,
            copy::StepIcon::Edit => AiStepIcon::Edit,
            copy::StepIcon::Ask => AiStepIcon::Ask,
            copy::StepIcon::Command => AiStepIcon::Command,
            copy::StepIcon::Browser => AiStepIcon::Browser,
            copy::StepIcon::Notes => AiStepIcon::Notes,
            copy::StepIcon::Memory => AiStepIcon::Memory,
            copy::StepIcon::Plugin => AiStepIcon::Plugin,
        };
        let (input, output) = step_detail(
            name,
            &arguments,
            result_content.as_deref().filter(|_| !denied),
        );
        let note = match state {
            AiStepState::Denied => Some(
                self.lang()
                    .message("You denied this call, so it didn't run.")
                    .into_owned(),
            ),
            AiStepState::Failed if matches!(call.status, local_core::ChatMessageStatus::Failed) => {
                Some(self.lang().message("This call failed.").into_owned())
            }
            AiStepState::Stopped => Some(
                self.lang()
                    .message("Noura stopped before this call finished and won't rerun it.")
                    .into_owned(),
            ),
            _ => None,
        };
        AiRunStep {
            id: call.id.clone(),
            words,
            icon,
            state,
            input,
            output,
            note,
            web: matches!(name, "web_search" | "web_fetch"),
        }
    }

    fn sources_of(&self, chat: Option<&local_core::ChatRead>, record: &OrbRun) -> Vec<AiSource> {
        let Some(read) = chat else {
            return Vec::new();
        };
        let messages: Vec<&local_core::ChatMessage> = read
            .messages
            .iter()
            .filter(|message| message.run_id == record.id && !message_is_stale(record, message))
            .collect();
        let mut sources: Vec<AiSource> = Vec::new();
        let mut add = |title: Option<&str>, url: &str| {
            let key = url.trim_end_matches('/');
            if sources
                .iter()
                .any(|known| known.url.trim_end_matches('/') == key)
            {
                return;
            }
            let host = host_of(url);
            let title = title
                .map(str::trim)
                .filter(|title| !title.is_empty() && *title != url)
                .map(str::to_owned)
                .unwrap_or_else(|| host.clone());
            sources.push(AiSource {
                title,
                url: url.to_owned(),
                host,
            });
        };
        for (index, message) in messages.iter().enumerate() {
            if message.kind != local_core::ChatMessageKind::ToolResult {
                continue;
            }
            let Some(tool) = message.tool_name.as_deref() else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&message.content) else {
                continue;
            };
            match tool {
                "web_search" => {
                    for found in value
                        .get("results")
                        .and_then(serde_json::Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        if let Some(url) = found.get("url").and_then(serde_json::Value::as_str) {
                            add(found.get("title").and_then(serde_json::Value::as_str), url);
                        }
                    }
                }
                "web_fetch" | "browser_open" => {
                    if let Some(url) = value.get("url").and_then(serde_json::Value::as_str) {
                        let title = value.get("title").and_then(serde_json::Value::as_str);
                        add(title, url);
                    } else if let Some(call) = messages[..index].iter().rev().find(|call| {
                        call.kind == local_core::ChatMessageKind::ToolCall
                            && call.tool_name.as_deref() == Some(tool)
                    }) && let Ok(arguments) =
                        serde_json::from_str::<serde_json::Value>(&call.content)
                        && let Some(url) = arguments.get("url").and_then(serde_json::Value::as_str)
                    {
                        add(None, url);
                    }
                }
                _ => {}
            }
        }
        sources
    }
}

/// Whether `message` came from an epoch the run record doesn't list, as a
/// message another device wrote before a takeover.
fn message_is_stale(record: &OrbRun, message: &local_core::ChatMessage) -> bool {
    message.epoch.is_some_and(|epoch| {
        epoch != 0 && !record.step_epochs.contains(&epoch) && record.epoch != epoch
    })
}

/// The arguments and result a step shows when opened: indented JSON, with
/// the text a browser `type` call wrote hidden so a password never shows.
pub fn step_detail(tool: &str, arguments: &str, output: Option<&str>) -> (String, Option<String>) {
    let browser_type = tool == "browser_type" || tool.ends_with("__browser_type");
    let input = pretty_json(&redact_browser_text(arguments, browser_type));
    let output = output.map(|content| pretty_json(&redact_browser_text(content, browser_type)));
    (input, output)
}

fn pretty_json(text: &str) -> String {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| text.to_owned())
}

/// Hide the text a browser `type` call wrote, so a password never shows
/// in the expanded step.
fn redact_browser_text(text: &str, browser_type: bool) -> String {
    if !browser_type {
        return text.to_owned();
    }
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(text) else {
        return text.to_owned();
    };
    if let Some(object) = value.as_object_mut()
        && object.contains_key("text")
    {
        object.insert(
            "text".to_owned(),
            serde_json::Value::String("[hidden]".to_owned()),
        );
    }
    value.to_string()
}

fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_owned))
        .map(|host| {
            host.strip_prefix("www.")
                .unwrap_or(&host)
                .to_ascii_lowercase()
        })
        .unwrap_or_else(|| crate::approvals::host_of(url))
}
