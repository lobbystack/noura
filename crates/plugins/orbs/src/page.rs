//! The Orbs page: a Create your first Orb empty state when the workspace
//! has no custom Orbs yet, Home (Waiting for you, Running, Scheduled,
//! Suggested, Activity) when Orbs exist, or an Orb's own conversation
//! thread with its pill and side panel.

use std::collections::BTreeMap;

use plugin_sdk::{
    ActivityState, Event, MessageAuthor, Node, View,
    ai::{
        self, Chat, ChatRun, Message, MessageKind, MessageStatus, Orb, OrbRunStatus, OrbState, Run,
        RunRow, RunStatus,
    },
    navigation::{self, SettingsSection},
};

use crate::{State, failures, look, panel, reason, sources};

pub(crate) const PILL: &str = "orb-pill";
const NEW_ORB_EMPTY: &str = "new-orb-empty";
const CHATGPT: &str = "orb-chatgpt";
const OTHER_PROVIDERS: &str = "orb-other-providers";
const CONVERSATION: &str = "conversation";
const RUN_CARD: &str = "run-card:";
const HOME_RUN: &str = "home-run:";
const SCHEDULED_LIST: &str = "home-scheduled";
const ROUTINE_RUN: &str = "home-routine-run:";
const ROUTINE_PAUSE: &str = "home-routine-pause:";
const START_SUGGESTION: &str = "home-suggestion-start:";
const HIDE_SUGGESTION: &str = "home-suggestion-hide:";
const SHOW_ALL: &str = "home-suggestions-more";
const COMPOSER: &str = "composer";
const CONTINUE: &str = "continue";
const RUN_LIMIT: &str = "run_limit_";
const SUMMARY_PREFIX: &str = "Another language model started to solve this problem";
const CHOICE: &str = "choice:";
const ASK_TOOL: &str = "ask";
const PLAN_TOOL: &str = "noura__plan";
const INSTRUCTIONS_TOOL: &str = "noura__instructions";

pub(crate) fn open_orb(state: &mut State, orbs: &[Orb]) -> Option<Orb> {
    let picked = state
        .orb
        .as_ref()
        .and_then(|id| orbs.iter().find(|orb| &orb.id == id))
        .cloned();
    if picked.is_none() {
        state.orb = None;
    }
    picked
}

fn read_thread(orb: &Orb) -> (Option<Chat>, Vec<Message>, Option<String>) {
    match ai::read_orb(&orb.id) {
        Ok((_, chat, messages)) => (chat, messages, None),
        Err(error) => (None, Vec::new(), Some(reason(&error))),
    }
}

fn current_run(state: &State, orb: &Orb) -> Option<Run> {
    let sent = state.runs.get(&orb.id).and_then(|id| ai::read_run(id).ok());
    if sent.as_ref().is_some_and(busy) {
        return sent;
    }
    if orb.state != OrbState::Working {
        return sent;
    }
    ai::orb_runs(&orb.id, 1)
        .ok()
        .and_then(|runs| runs.into_iter().next())
        .filter(|run| run.status == OrbRunStatus::Running)
        .and_then(|run| ai::read_run(&run.id).ok())
        .or(sent)
}

pub(crate) fn render(state: &mut State) -> Vec<Node> {
    if let Some(run) = state.run.clone() {
        return crate::run::render(state, &run);
    }
    let _ = ai::suggestions_due();
    let mut view = View::panel("orbs", Some("Orbs"));
    let providers = match ai::providers() {
        Ok(providers) => providers,
        Err(error) => {
            view.text(View::ROOT, "providers-problem", &reason(&error));
            return view.into_nodes();
        }
    };
    let orbs = match look::custom_orbs() {
        Ok(orbs) => orbs,
        Err(error) => {
            view.text(View::ROOT, "orbs-problem", &reason(&error));
            return view.into_nodes();
        }
    };
    if orbs.is_empty() {
        view.waiting(View::ROOT, "orb-waiting");
        let empty = view.empty_state(
            View::ROOT,
            "orbs-empty",
            "Create your first Orb",
            Some("An Orb runs on a schedule or when events happen in your workspace."),
            None,
        );
        view.button(empty, NEW_ORB_EMPTY, "New orb");
        if providers.is_empty() {
            let connect =
                view.empty_state(View::ROOT, "no-providers", "Connect a provider", None, None);
            view.button(connect, CHATGPT, "Sign in with ChatGPT");
            view.button(connect, OTHER_PROVIDERS, "Other providers");
        }
        return view.into_nodes();
    }
    let Some(orb) = open_orb(state, &orbs) else {
        state.home = true;
        return render_home(view, state, &orbs, &providers);
    };
    let (chat, messages, problem) = read_thread(&orb);
    let run = current_run(state, &orb);
    let busy = run.as_ref().is_some_and(busy) || orb.state == OrbState::Working;
    view.pill(
        View::ROOT,
        PILL,
        &orb.title,
        Some(look::avatar(&orb)),
        state.panel,
    );
    view.waiting(View::ROOT, "orb-waiting");
    let talk = view.conversation(View::ROOT, CONVERSATION, &orb.title);
    if let Some(problem) = &problem {
        view.text(talk, "chat-problem", problem);
    }
    let runs = chat
        .as_ref()
        .and_then(|chat| ai::chat_runs(&chat.id).ok())
        .unwrap_or_default();
    state.choices.clear();
    draw_messages(
        &mut view,
        talk,
        (&messages, &runs),
        run.as_ref(),
        &orb,
        &providers,
    );
    if !busy && let Some((id, choices)) = open_question(&messages) {
        for (index, choice) in choices.into_iter().enumerate() {
            let node = format!("{CHOICE}{id}:{index}");
            view.button(talk, &node, &choice);
            state.choices.insert(node, choice);
        }
    }
    if let Some(run) = &run {
        if run.message_written {
            state.unsent.remove(&run.id);
        } else if !busy && let Some(message) = state.unsent.remove(&run.id) {
            state.draft = message;
        }
        draw_run_status(&mut view, talk, run, &providers);
    }
    if let Some(notice) = &state.notice {
        view.text(talk, "notice", notice);
    }
    if providers.is_empty() && !busy {
        let empty = view.empty_state(talk, "no-providers", "Connect a provider", None, None);
        view.button(empty, CHATGPT, "Sign in with ChatGPT");
        view.button(empty, OTHER_PROVIDERS, "Other providers");
    } else {
        if messages.is_empty() && problem.is_none() && state.notice.is_none() {
            view.empty_state(talk, "start", "How can I help?", None, None);
        }
        if look::provider_of(&orb, &providers).is_some_and(|provider| provider.kind == "chatgpt") {
            view.markdown(
                talk,
                "chatgpt-plan",
                &format!(
                    "Using ChatGPT plan · [Manage usage]({})",
                    failures::MANAGE_USAGE
                ),
            );
        }
        let composer = view.composer(
            talk,
            COMPOSER,
            &format!("Message {}", orb.title),
            &state.draft,
            "Send",
        );
        if busy {
            view.stop(composer, "Stop");
        }
    }
    if state.panel {
        panel::draw(&mut view, state, &orb);
    }
    view.into_nodes()
}

fn render_home(
    mut view: View,
    state: &State,
    orbs: &[Orb],
    providers: &[ai::Provider],
) -> Vec<Node> {
    view.section_heading(View::ROOT, "home-heading", "Home", None);
    view.waiting(View::ROOT, "orb-waiting");
    if providers.is_empty() {
        let connect =
            view.empty_state(View::ROOT, "no-providers", "Connect a provider", None, None);
        view.button(connect, CHATGPT, "Sign in with ChatGPT");
        view.button(connect, OTHER_PROVIDERS, "Other providers");
    }
    if let Some(notice) = &state.notice {
        view.text(View::ROOT, "home-notice", notice);
    }
    let Ok(home) = ai::home() else {
        return view.into_nodes();
    };
    let running: Vec<&RunRow> = home
        .running
        .iter()
        .filter(|row| row.orb != look::DEFAULT_ORB)
        .collect();
    if !running.is_empty() {
        let count = u32::try_from(running.len()).ok();
        let section = view.section(View::ROOT, "home-running", "Running", count, None);
        for row in running {
            draw_home_run(&mut view, section, row);
        }
    }
    let scheduled: Vec<&ai::ScheduleRow> = home
        .scheduled
        .iter()
        .filter(|row| row.orb != look::DEFAULT_ORB)
        .collect();
    if !scheduled.is_empty() {
        let count = u32::try_from(scheduled.len()).ok();
        let section = view.section(
            View::ROOT,
            "home-scheduled-section",
            "Scheduled",
            count,
            None,
        );
        let list = view.list(section, SCHEDULED_LIST, "Scheduled");
        view.open_on_click(list);
        for (index, row) in scheduled.iter().enumerate() {
            let name = orbs
                .iter()
                .find(|orb| orb.id == row.orb)
                .map_or(row.orb.as_str(), |orb| orb.title.as_str());
            let detail = format!("{} · {}", row.words, row.next_day);
            let item = view.item(list, &format!("{index}:{}", row.orb), name, Some(&detail));
            let menu = view.menu(
                item,
                &format!("home-routine-menu-{index}"),
                "Routine options",
            );
            view.menu_item(menu, &format!("{ROUTINE_RUN}{}", row.orb), "Run now", true);
            view.menu_item(
                menu,
                &format!("{ROUTINE_PAUSE}{}", row.orb),
                "Pause",
                !row.paused,
            );
        }
    }
    let suggested = if state.suggestion_open {
        ai::suggestions().unwrap_or_default()
    } else {
        home.suggested
    };
    if !suggested.is_empty() {
        let count = u32::try_from(suggested.len()).ok();
        let section = view.section(View::ROOT, "home-suggested", "Suggested", count, None);
        for suggestion in &suggested {
            view.text(
                section,
                &format!("home-suggestion-title-{}", suggestion.id),
                &suggestion.title,
            );
            view.text(
                section,
                &format!("home-suggestion-reason-{}", suggestion.id),
                &suggestion.reason,
            );
            view.button(
                section,
                &format!("{START_SUGGESTION}{}", suggestion.id),
                "Start",
            );
            view.button(
                section,
                &format!("{HIDE_SUGGESTION}{}", suggestion.id),
                "Hide",
            );
        }
        if home.suggested_more && !state.suggestion_open {
            view.button(section, SHOW_ALL, "Show all");
        }
    }
    let done: Vec<&RunRow> = home
        .done
        .iter()
        .filter(|row| row.orb != look::DEFAULT_ORB)
        .collect();
    if !done.is_empty() {
        let count = u32::try_from(done.len()).ok();
        let section = view.section(View::ROOT, "home-activity", "Activity", count, None);
        for row in done {
            draw_home_run(&mut view, section, row);
        }
    }
    view.into_nodes()
}

fn draw_home_run(view: &mut View, section: u32, row: &RunRow) {
    let state = match row.status {
        OrbRunStatus::Running => ActivityState::Running,
        OrbRunStatus::Succeeded => ActivityState::Done,
        OrbRunStatus::Failed => ActivityState::Failed,
        OrbRunStatus::Interrupted | OrbRunStatus::Cancelled => ActivityState::Stopped,
    };
    let subtitle = row
        .step
        .as_deref()
        .filter(|step| !step.trim().is_empty())
        .unwrap_or(&row.status_label);
    view.link_row(
        section,
        &format!("{HOME_RUN}{}", row.id),
        plugin_sdk::LinkRow {
            title: row.title.clone(),
            subtitle: Some(subtitle.to_owned()),
            state: Some(state),
            chip: row.place.as_ref().map(|place| place.name.clone()),
            detail: Some(row.duration.clone()),
        },
    );
}

fn open_question(messages: &[Message]) -> Option<(String, Vec<String>)> {
    let at = messages.iter().rposition(|message| {
        message.kind == MessageKind::ToolCall && message.tool_name.as_deref() == Some(ASK_TOOL)
    })?;
    if messages[at + 1..]
        .iter()
        .any(|message| message.kind == MessageKind::User)
    {
        return None;
    }
    let call: serde_json::Value = serde_json::from_str(&messages[at].content).ok()?;
    let choices = call["choices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|choice| choice.as_str().map(str::to_owned))
        .collect();
    Some((messages[at].id.clone(), choices))
}

fn busy(run: &Run) -> bool {
    matches!(
        run.status,
        RunStatus::Streaming | RunStatus::WaitingForApproval
    )
}

fn draw_messages(
    view: &mut View,
    talk: u32,
    (messages, runs): (&[Message], &[ChatRun]),
    run: Option<&Run>,
    orb: &Orb,
    providers: &[ai::Provider],
) {
    let who = orb.title.as_str();
    let orb_runs = ai::orb_runs(&orb.id, 20).unwrap_or_default();
    let mut answers: BTreeMap<usize, usize> = BTreeMap::new();
    for (index, message) in messages.iter().enumerate() {
        if message.kind != MessageKind::ToolResult {
            continue;
        }
        let call = (0..index).rev().find(|&call| {
            messages[call].kind == MessageKind::ToolCall
                && messages[call].tool_name == message.tool_name
                && !answers.contains_key(&call)
        });
        if let Some(call) = call {
            answers.insert(call, index);
        }
    }
    let answered: Vec<usize> = answers.values().copied().collect();
    let mut sources: Vec<(String, String)> = Vec::new();
    for (index, message) in messages.iter().enumerate() {
        if message.kind == MessageKind::ToolResult
            && is_web_call(message)
            && let Some(sources::Shown::Sources(found)) = sources::shown_result(&message.content)
        {
            sources.extend(found);
        }
        match message.kind {
            MessageKind::ToolCall => {
                let result = answers.get(&index).map(|&result| &messages[result]);
                draw_tool_call(view, talk, message, result, run);
            }
            MessageKind::ToolResult if answered.contains(&index) => {}
            MessageKind::User => {
                sources.clear();
                draw_message(view, talk, message, run, who, providers);
            }
            MessageKind::Assistant
                if message.status == MessageStatus::Completed
                    && !message.content.trim().is_empty() =>
            {
                draw_message(view, talk, message, run, who, providers);
                if let Some(shown) = sources::sources_markdown(&sources, &message.content) {
                    view.markdown(talk, &format!("{}-sources", message.id), &shown);
                }
                sources.clear();
            }
            _ => draw_message(view, talk, message, run, who, providers),
        }
        for changed in runs
            .iter()
            .filter(|changed| changed.last_message.as_deref() == Some(message.id.as_str()))
        {
            if let Some(run) = orb_runs.iter().find(|run| run.id == changed.id)
                && run.status != OrbRunStatus::Running
                && !run.quiet
            {
                draw_run_card(view, talk, run);
            }
        }
    }
}

fn draw_run_card(view: &mut View, talk: u32, run: &ai::OrbRun) {
    let files = match run.changed_files {
        0 => None,
        1 => Some("1 file".to_owned()),
        files => Some(format!("{files} files")),
    };
    let sources = match run.sources {
        0 => None,
        1 => Some("1 source".to_owned()),
        sources => Some(format!("{sources} sources")),
    };
    let mut parts = vec![run.status_label.clone()];
    parts.extend(files);
    parts.extend(sources);
    let state = match run.status {
        OrbRunStatus::Running => ActivityState::Running,
        OrbRunStatus::Succeeded => ActivityState::Done,
        OrbRunStatus::Failed => ActivityState::Failed,
        OrbRunStatus::Interrupted | OrbRunStatus::Cancelled => ActivityState::Stopped,
    };
    view.link_row(
        talk,
        &format!("{RUN_CARD}{}", run.id),
        plugin_sdk::LinkRow {
            title: run
                .title
                .clone()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| "Run".to_owned()),
            subtitle: Some(parts.join(" · ")),
            state: Some(state),
            chip: run.place.as_ref().map(|place| place.name.clone()),
            detail: Some(run.duration.clone()),
        },
    );
}

fn draw_message(
    view: &mut View,
    talk: u32,
    message: &Message,
    run: Option<&Run>,
    who: &str,
    providers: &[ai::Provider],
) {
    match message.kind {
        MessageKind::User => {
            view.message(
                talk,
                &message.id,
                MessageAuthor::You,
                "You",
                &message.content,
            );
        }
        MessageKind::Assistant => {
            let streaming = run.filter(|run| run.message.as_deref() == Some(message.id.as_str()));
            let text = match (message.status, streaming) {
                (MessageStatus::InProgress, Some(run)) => run.text.as_str(),
                _ => message.content.as_str(),
            };
            if text.trim().is_empty() && message.status == MessageStatus::Completed {
                return;
            }
            let shown = view.message(talk, &message.id, MessageAuthor::Other, who, text);
            match message.status {
                MessageStatus::InProgress if streaming.is_none() => {
                    view.note(shown, "Not finished.");
                }
                MessageStatus::InProgress | MessageStatus::Completed => {}
                MessageStatus::Cancelled => view.note(shown, "Stopped."),
                MessageStatus::Interrupted
                    if message.error_code.as_deref() == Some("plugin-disabled") =>
                {
                    view.warn(shown, "You turned off a plugin this answer used.");
                }
                MessageStatus::Interrupted => {
                    view.note(shown, "Noura stopped before this answer finished.");
                }
                MessageStatus::Failed => {
                    let provider = failures::provider_name(message.provider.as_deref(), providers);
                    view.warn(
                        shown,
                        &failures::line(message.error_code.as_deref(), provider),
                    );
                    if message.error_code.as_deref() == Some("provider_plan_limit") {
                        view.markdown(
                            talk,
                            &format!("{}-usage", message.id),
                            &format!("[Manage usage]({})", failures::MANAGE_USAGE),
                        );
                    }
                }
            }
        }
        MessageKind::ToolCall | MessageKind::ToolResult => {
            draw_tool_call(view, talk, message, None, run);
        }
        MessageKind::ContextSummary => {
            let summary = view.activity(
                talk,
                &message.id,
                "Summarized the messages above",
                ActivityState::Done,
            );
            view.markdown(
                summary,
                &format!("{}-text", message.id),
                summary_text(&message.content),
            );
        }
    }
}

fn summary_text(content: &str) -> &str {
    if content.starts_with(SUMMARY_PREFIX) {
        content.split_once('\n').map_or("", |(_, summary)| summary)
    } else {
        content
    }
}

fn is_web_call(message: &Message) -> bool {
    message
        .tool_name
        .as_deref()
        .is_some_and(|name| sources::TOOLS.contains(&name))
}

fn draw_tool_call(
    view: &mut View,
    talk: u32,
    message: &Message,
    result: Option<&Message>,
    run: Option<&Run>,
) {
    let (call, result) = match message.kind {
        MessageKind::ToolResult => (None, Some(message)),
        _ => (Some(message), result),
    };
    if message.tool_name.as_deref() == Some(INSTRUCTIONS_TOOL) {
        if let Some(result) = result {
            draw_instructions(view, talk, &message.id, &result.content);
        }
        return;
    }
    match message.tool_name.as_deref() {
        Some(PLAN_TOOL) => return,
        Some(ASK_TOOL) => {
            if let Some(call) = call
                && let Ok(arguments) = serde_json::from_str::<serde_json::Value>(&call.content)
                && let Some(question) = arguments["question"].as_str()
            {
                view.markdown(talk, &format!("{}-question", call.id), question);
            }
            return;
        }
        _ => {}
    }
    let web = is_web_call(message);
    let denied = result.is_some_and(|result| {
        serde_json::from_str::<serde_json::Value>(&result.content)
            .is_ok_and(|result| result["denied"] == true)
    });
    let shown_result = result
        .filter(|_| web)
        .and_then(|result| sources::shown_result(&result.content));
    let failed_web = matches!(shown_result, Some(sources::Shown::Failed(_)));
    let tool = message.tool_name.as_deref().unwrap_or("a tool");
    let waiting = run.is_some_and(|run| run.status == RunStatus::WaitingForApproval);
    let status = call.map_or(MessageStatus::Completed, |call| call.status);
    let state = match status {
        MessageStatus::InProgress if waiting => ActivityState::Waiting,
        MessageStatus::InProgress => ActivityState::Running,
        MessageStatus::Completed if denied => ActivityState::Denied,
        MessageStatus::Completed if failed_web => ActivityState::Failed,
        MessageStatus::Completed => ActivityState::Done,
        MessageStatus::Cancelled | MessageStatus::Interrupted => ActivityState::Stopped,
        MessageStatus::Failed => ActivityState::Failed,
    };
    let arguments = call.map_or("{}", |call| call.content.as_str());
    let output = result.map(|result| result.content.as_str());
    let title = if matches!(state, ActivityState::Waiting | ActivityState::Denied) {
        ai::tool_ask(tool, arguments)
    } else {
        ai::tool_step(tool, arguments, output, result.is_some())
    }
    .unwrap_or_else(|_| tool.to_owned());
    let row = view.activity(talk, &message.id, &title, state);
    let note = match status {
        MessageStatus::Interrupted
            if call.and_then(|call| call.error_code.as_deref()) == Some("plugin-disabled") =>
        {
            Some("You turned off this tool's plugin, so the call didn't run.")
        }
        MessageStatus::Interrupted => {
            Some("Noura stopped before this call finished and won't rerun it.")
        }
        MessageStatus::Failed => Some("This call failed."),
        _ if denied => Some("You denied this call, so it didn't run."),
        _ => None,
    };
    if let Some(note) = note {
        view.text(row, &format!("{}-status", message.id), note);
    }
    if web {
        draw_web_result(view, row, &message.id, shown_result);
        return;
    }
    if let Some(call) = call {
        view.markdown(row, &format!("{}-input", message.id), &code(&call.content));
    }
    if let Some(result) = result.filter(|_| !denied) {
        view.markdown(
            row,
            &format!("{}-result", message.id),
            &code(&result.content),
        );
    }
}

fn draw_instructions(view: &mut View, talk: u32, id: &str, content: &str) {
    let record: serde_json::Value = serde_json::from_str(content).unwrap_or_default();
    let shown = |path: &str| {
        if path == "global" {
            "Global AGENTS.md".to_owned()
        } else {
            path.to_owned()
        }
    };
    let loaded: Vec<(String, bool)> = record["loaded"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|file| {
            let path = file["path"].as_str()?;
            Some((shown(path), file["cut"] == true))
        })
        .collect();
    let dropped: Vec<String> = record["dropped"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|path| path.as_str().map(shown))
        .collect();
    if loaded.is_empty() && dropped.is_empty() {
        return;
    }
    let names: Vec<&str> = loaded.iter().map(|(path, _)| path.as_str()).collect();
    let title = if names.is_empty() {
        "Read no AGENTS.md".to_owned()
    } else {
        format!("Read {}", names.join(", "))
    };
    let row = view.activity(talk, id, &title, ActivityState::Done);
    let cut: Vec<&str> = loaded
        .iter()
        .filter(|(_, cut)| *cut)
        .map(|(path, _)| path.as_str())
        .collect();
    if !cut.is_empty() {
        view.text(
            row,
            &format!("{id}-cut"),
            &format!("Cut to fit: {}", cut.join(", ")),
        );
    }
    if !dropped.is_empty() {
        view.text(
            row,
            &format!("{id}-dropped"),
            &format!("Left out, past 32 KiB: {}", dropped.join(", ")),
        );
    }
}

fn code(json: &str) -> String {
    let pretty = serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| json.to_owned());
    format!("```\n{pretty}\n```")
}

fn draw_web_result(view: &mut View, row: u32, id: &str, shown: Option<sources::Shown>) {
    let id = format!("{id}-web");
    match shown {
        Some(sources::Shown::Sources(sources)) if sources.is_empty() => {
            view.text(row, &id, "The search found nothing.");
        }
        Some(sources::Shown::Sources(sources)) => {
            let list = view.list(row, &id, "Sources");
            for (index, (title, url)) in sources.iter().enumerate() {
                view.item(
                    list,
                    &format!("{id}-{index}"),
                    title,
                    Some(&sources::domain(url)),
                );
            }
        }
        Some(sources::Shown::Failed(reason)) => {
            view.text(row, &id, &format!("The web call failed: {reason}"));
        }
        Some(sources::Shown::Page) | None => {}
    }
}

fn draw_run_status(view: &mut View, talk: u32, run: &Run, providers: &[ai::Provider]) {
    if let Some(failure) = waiting(run) {
        view.text(talk, "run-status", &failure.message);
        view.button(talk, CONTINUE, "Continue");
        return;
    }
    let line = match run.status {
        RunStatus::Failed => run.failure.as_ref().and_then(|failure| {
            if !failures::speaks_for(&failure.code) {
                Some(format!("The answer failed: {}", failure.message))
            } else if run.message.is_none() {
                let provider = failures::provider_name(Some(&run.provider), providers);
                Some(failures::line(Some(&failure.code), provider))
            } else {
                None
            }
        }),
        RunStatus::Interrupted
            if run
                .failure
                .as_ref()
                .is_some_and(|failure| failure.code == "orb_question") =>
        {
            None
        }
        RunStatus::Interrupted => {
            Some("You turned off a plugin this answer relied on, so it stopped.".to_owned())
        }
        RunStatus::Streaming
        | RunStatus::WaitingForApproval
        | RunStatus::Completed
        | RunStatus::Cancelled => None,
    };
    if let Some(line) = line {
        view.text(talk, "run-status", &line);
    }
}

fn waiting(run: &Run) -> Option<&ai::Failure> {
    run.failure.as_ref().filter(|failure| {
        run.status == RunStatus::Interrupted && failure.code.starts_with(RUN_LIMIT)
    })
}

pub(crate) fn handle(state: &mut State, event: Event) {
    if state.run.is_some() {
        crate::run::handle(state, event);
        return;
    }
    match event {
        Event::Pressed(node) if node == NEW_ORB_EMPTY => crate::sidebar::start_new_orb(state),
        Event::Pressed(node) if node == PILL => {
            state.panel = !state.panel;
            state.panel_notice = None;
            if !state.panel {
                state.routine_custom = false;
            }
        }
        Event::Pressed(node) if node.starts_with(RUN_CARD) => {
            state.run = Some(node[RUN_CARD.len()..].to_owned());
            state.notice = None;
        }
        Event::Pressed(node) if node.starts_with(HOME_RUN) => {
            state.run = Some(node[HOME_RUN.len()..].to_owned());
            state.notice = None;
        }
        Event::Activated(target) if target.node == SCHEDULED_LIST => {
            let orb_id = target
                .item
                .split_once(':')
                .map_or(target.item.as_str(), |(_, id)| id);
            state.home = false;
            state.orb = Some(orb_id.to_owned());
            state.run = None;
            state.notice = None;
        }
        Event::Chosen(node) if node.starts_with(ROUTINE_RUN) => {
            let orb_id = &node[ROUTINE_RUN.len()..];
            match ai::run_orb(orb_id) {
                Ok(run) => {
                    state.notice = None;
                    state.home = false;
                    state.orb = Some(orb_id.to_owned());
                    state.runs.insert(orb_id.to_owned(), run.id.clone());
                    state.run = Some(run.id);
                }
                Err(error) => state.notice = Some(reason(&error)),
            }
        }
        Event::Chosen(node) if node.starts_with(ROUTINE_PAUSE) => {
            let orb_id = &node[ROUTINE_PAUSE.len()..];
            if let Ok(orbs) = look::custom_orbs()
                && let Some(known) = orbs.iter().find(|known| known.id == orb_id)
            {
                let paused = !matches!(known.state, OrbState::Paused);
                state.notice = ai::set_orb_paused(orb_id, paused, &known.revision)
                    .err()
                    .map(|error| reason(&error));
            }
        }
        Event::Pressed(node) if node == SHOW_ALL => state.suggestion_open = true,
        Event::Pressed(node) if node.starts_with(START_SUGGESTION) => {
            crate::panel::start_suggestion(state, &node[START_SUGGESTION.len()..]);
        }
        Event::Pressed(node) if node.starts_with(HIDE_SUGGESTION) => {
            state.notice = ai::hide_suggestion(&node[HIDE_SUGGESTION.len()..])
                .err()
                .map(|error| reason(&error));
        }
        Event::Pressed(node) if node == CHATGPT => {
            state.notice = ai::sign_in_with_chatgpt().err().map(|error| reason(&error));
        }
        Event::Pressed(node) if node == OTHER_PROVIDERS => {
            state.notice = navigation::open_settings(SettingsSection::Ai)
                .err()
                .map(|error| reason(&error));
        }
        Event::Pressed(node) if node == COMPOSER => stop(state),
        Event::Pressed(node) if node.starts_with(CHOICE) => {
            if let Some(choice) = state.choices.get(&node).cloned() {
                send(state, choice);
            }
        }
        Event::Pressed(node) if node == CONTINUE => go_on(state),
        Event::Submitted(submission) if submission.node == COMPOSER => {
            let message = submission
                .fields
                .into_iter()
                .find(|field| field.node == COMPOSER)
                .and_then(|field| match field.value {
                    plugin_sdk::Value::Multiline(text) => Some(text),
                    _ => None,
                })
                .unwrap_or_default();
            send(state, message);
        }
        event => {
            if !crate::sidebar::handle(state, &event) {
                panel::handle(state, event);
            }
        }
    }
}

fn stop(state: &mut State) {
    let Ok(orbs) = look::custom_orbs() else {
        return;
    };
    let Some(orb) = open_orb(state, &orbs) else {
        return;
    };
    if let Some(run) = current_run(state, &orb)
        && let Err(error) = ai::stop(&run.id)
    {
        state.notice = Some(reason(&error));
    }
}

pub(crate) fn go_on(state: &mut State) {
    state.notice = None;
    let Ok(orbs) = look::custom_orbs() else {
        return;
    };
    let Some(orb) = open_orb(state, &orbs) else {
        return;
    };
    let Some(chat) = ai::read_orb(&orb.id)
        .ok()
        .and_then(|(_, chat, _)| chat)
        .map(|chat| chat.id)
    else {
        return;
    };
    let providers = ai::providers().unwrap_or_default();
    let provider = look::provider_of(&orb, &providers)
        .or_else(|| providers.first().cloned())
        .map(|provider| provider.id)
        .unwrap_or_default();
    match ai::resume(&chat, &provider, &[]) {
        Ok(run) => {
            state.runs.insert(orb.id, run.id);
        }
        Err(error) => state.notice = Some(reason(&error)),
    }
}

pub(crate) fn send(state: &mut State, message: String) {
    if message.trim().is_empty() {
        return;
    }
    state.notice = None;
    let Ok(orbs) = look::custom_orbs() else {
        state.draft = message;
        return;
    };
    let Some(orb) = open_orb(state, &orbs) else {
        state.draft = message;
        return;
    };
    match ai::send_to_orb(&orb.id, &message) {
        Ok(run) => {
            if !run.message_written {
                state.unsent.insert(run.id.clone(), message);
            }
            state.runs.insert(orb.id, run.id);
            state.draft.clear();
        }
        Err(error) => {
            state.notice = Some(reason(&error));
            state.draft = message;
        }
    }
}
