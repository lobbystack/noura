//! The Orbs page: the open Orb's thread as a conversation under the pill
//! with its name, which opens its side panel. Your messages and its
//! answers, the answer streaming in, the tool calls and web searches as
//! quiet rows, Undo run under each run that changed files, Resume,
//! Continue after a limit, and the box for the next message with Stop.
//! Noura runs every answer and its tool calls, and reverses a run's
//! changes; the page only draws them.

use std::collections::BTreeMap;

use plugin_sdk::{
    ActivityState, Event, MessageAuthor, Node, View,
    ai::{
        self, Chat, ChatRun, Message, MessageKind, MessageStatus, Orb, OrbState, Request, Run,
        RunStatus,
    },
    navigation::{self, SettingsSection},
};

use crate::{State, failures, look, panel, reason, sources};

/// The node IDs events name.
pub(crate) const PILL: &str = "orb-pill";
/// The empty state's buttons when no provider is connected.
const CHATGPT: &str = "orb-chatgpt";
const OTHER_PROVIDERS: &str = "orb-other-providers";
const CONVERSATION: &str = "conversation";
/// A finished run card in an Orb thread, before the run's ID.
const RUN_CARD: &str = "run-card:";
/// The message box. A press of its stop button names it too.
const COMPOSER: &str = "composer";
const RESUME: &str = "resume";
/// Undo run, before the run's ID.
const UNDO_RUN: &str = "undo-run:";
/// The button that lets a run that reached a limit go on.
const CONTINUE: &str = "continue";

/// The start of the failure code of a run that reached one of its limits,
/// which Noura shows as interrupted, with what ran out as its message.
const RUN_LIMIT: &str = "run_limit_";

/// How the line Noura puts before each summary, for the model, starts.
const SUMMARY_PREFIX: &str = "Another language model started to solve this problem";
/// A choice of the question that waits, before its call's message ID and
/// the choice's place.
const CHOICE: &str = "choice:";
/// Noura's tools whose rows the thread draws its own way.
const ASK_TOOL: &str = "noura__ask";
const PLAN_TOOL: &str = "noura__plan";

/// The Orb the page shows: the one you picked while it's still there, or
/// the default Orb, which `orbs` lists first.
pub(crate) fn open_orb(state: &mut State, orbs: &[Orb]) -> Option<Orb> {
    let picked = state
        .orb
        .as_ref()
        .and_then(|id| orbs.iter().find(|orb| &orb.id == id))
        .cloned();
    if picked.is_none() {
        state.orb = None;
    }
    picked.or_else(|| orbs.first().cloned())
}

/// Show the chat `chat`: the default Orb's plain chat, or an Orb's thread.
pub(crate) fn open_chat(state: &mut State, chat: &str) {
    state.run = None;
    let orb = ai::read_chat(chat).ok().and_then(|(chat, _)| chat.orb);
    state.orb = orb.filter(|orb| orb != look::DEFAULT_ORB);
    state.chat = Some(chat.to_owned());
    state.new_chat = false;
}

/// The default Orb's latest plain chat, which the page shows until you
/// pick another or start one.
fn latest_plain_chat() -> Option<String> {
    ai::chats()
        .ok()?
        .into_iter()
        .find(|chat| chat.orb.is_none())
        .map(|chat| chat.id)
}

/// The chat the page shows for `orb`, and its messages, or why it can't.
fn read_thread(state: &mut State, orb: &Orb) -> (Option<Chat>, Vec<Message>, Option<String>) {
    if orb.id != look::DEFAULT_ORB {
        return match ai::read_orb(&orb.id) {
            Ok((_, chat, messages)) => (chat, messages, None),
            Err(error) => (None, Vec::new(), Some(reason(&error))),
        };
    }
    if !state.new_chat && state.chat.is_none() {
        state.chat = latest_plain_chat();
    }
    let Some(id) = state.chat.clone().filter(|_| !state.new_chat) else {
        return (None, Vec::new(), None);
    };
    match ai::read_chat(&id) {
        Ok((chat, messages)) => (Some(chat), messages, None),
        Err(error) => {
            // A chat that went, as when its folder moved to the trash,
            // leaves a new chat in its place.
            if matches!(error, plugin_sdk::Error::NotFound(_)) {
                state.chat = None;
                state.new_chat = true;
            }
            (None, Vec::new(), Some(reason(&error)))
        }
    }
}

/// Where the page keeps the run of the last message you sent to `orb`:
/// under the Orb's ID, or for the default Orb under the chat's.
fn run_key(state: &State, orb: &Orb) -> Option<String> {
    if orb.id == look::DEFAULT_ORB {
        state.chat.clone().filter(|_| !state.new_chat)
    } else {
        Some(orb.id.clone())
    }
}

/// The run that works in `orb`'s thread, or last did: the last message
/// you sent it, or while the Orb works, the run a trigger started.
fn current_run(state: &State, orb: &Orb) -> Option<Run> {
    let sent = run_key(state, orb)
        .and_then(|key| state.runs.get(&key))
        .and_then(|id| ai::read_run(id).ok());
    if sent.as_ref().is_some_and(busy) {
        return sent;
    }
    if orb.id == look::DEFAULT_ORB {
        // A run Noura took up after a quit works in the chat though the
        // page didn't send it.
        let taken = state
            .chat
            .as_ref()
            .filter(|_| !state.new_chat)
            .and_then(|chat| ai::chat_runs(chat).ok())
            .and_then(|runs| {
                runs.into_iter()
                    .rev()
                    .find(|run| run.status == ai::OrbRunStatus::Running)
            })
            .and_then(|run| ai::read_run(&run.id).ok())
            .filter(busy);
        return taken.or(sent);
    }
    if orb.state != OrbState::Working {
        return sent;
    }
    ai::orb_runs(&orb.id, 1)
        .ok()
        .and_then(|runs| runs.into_iter().next())
        .filter(|run| run.status == ai::OrbRunStatus::Running)
        .and_then(|run| ai::read_run(&run.id).ok())
        .or(sent)
}

/// The page: the pill with the Orb's name, its thread as a conversation
/// with the message box at the bottom, or a way to connect a provider,
/// and its side panel while that's open.
pub(crate) fn render(state: &mut State) -> Vec<Node> {
    if let Some(run) = state.run.clone() {
        return crate::run::render(state, &run);
    }
    let _ = ai::suggestions_due();
    let mut view = View::panel("ai", Some("Orbs"));
    let providers = match ai::providers() {
        Ok(providers) => providers,
        Err(error) => {
            view.text(View::ROOT, "providers-problem", &reason(&error));
            return view.into_nodes();
        }
    };
    // Without the Orbs, as while the index can't be read, the page still
    // shows the default Orb's chats.
    let (orbs, orbs_problem) = match ai::orbs() {
        Ok(orbs) => (orbs, None),
        Err(error) => (vec![look::default_orb()], Some(reason(&error))),
    };
    let Some(orb) = open_orb(state, &orbs) else {
        return view.into_nodes();
    };
    let (chat, messages, problem) = read_thread(state, &orb);
    let run = current_run(state, &orb);
    let busy = run.as_ref().is_some_and(busy)
        || (orb.id != look::DEFAULT_ORB && orb.state == OrbState::Working);
    let plain_chat = state.in_chats && orb.id == look::DEFAULT_ORB;
    let chat_title = if state.new_chat {
        "New chat"
    } else {
        chat.as_ref().map_or("Chat", |chat| chat.title.as_str())
    };
    if plain_chat {
        view.pill(View::ROOT, PILL, chat_title, None, state.panel);
    } else {
        view.pill(
            View::ROOT,
            PILL,
            &orb.title,
            Some(look::avatar(&orb)),
            state.panel,
        );
    }
    // Noura draws Waiting for you and answers its buttons itself; it draws
    // nothing while nothing waits.
    view.waiting(View::ROOT, "orb-waiting");
    let talk = view.conversation(
        View::ROOT,
        CONVERSATION,
        if plain_chat { chat_title } else { &orb.title },
    );
    if chat
        .as_ref()
        .is_some_and(|chat| chat.retention == ai::Retention::Ephemeral)
    {
        view.text(
            talk,
            "retention",
            "This chat moves to the trash 30 days after it started.",
        );
    }
    if let Some(problem) = &orbs_problem {
        view.text(talk, "orbs-problem", problem);
    }
    if let Some(problem) = problem
        .as_ref()
        .filter(|problem| Some(*problem) != orbs_problem.as_ref())
    {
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
        // A message Noura didn't write to the chat, as when you said no or
        // the write failed, comes back to the message box.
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
        // Noura takes up an Orb's runs by itself after a quit.
        if !busy && orb.id == look::DEFAULT_ORB && stopped_before_answering(&messages) {
            view.button(talk, RESUME, "Resume");
        }
        // OpenAI asks apps to say when a request uses your ChatGPT plan,
        // with a way to manage it.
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
        let placeholder = if plain_chat {
            "Ask anything".to_owned()
        } else {
            format!("Message {}", orb.title)
        };
        let composer = view.composer(talk, COMPOSER, &placeholder, &state.draft, "Send");
        if busy {
            view.stop(composer, "Stop");
        }
    }
    if state.panel {
        panel::draw(&mut view, state, &orb, plain_chat.then_some(chat_title));
    }
    view.into_nodes()
}

/// The question that waits for your answer in `messages`, by its call's
/// message ID, with its choices: the last question asked, when no message
/// of yours came after it.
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

/// Whether a run is still at work: Noura asks you about a tool call, or
/// the answer streams in.
fn busy(run: &Run) -> bool {
    matches!(
        run.status,
        RunStatus::Streaming | RunStatus::WaitingForApproval
    )
}

/// Whether Noura stopped before your last message got its answer, as
/// after a crash or a quit: a message after it is interrupted, with no
/// code that says a plugin went, and no answer completed since.
fn stopped_before_answering(messages: &[Message]) -> bool {
    let Some(last) = messages
        .iter()
        .rposition(|message| message.kind == MessageKind::User)
    else {
        return false;
    };
    let after = &messages[last + 1..];
    let Some(cut) = after.iter().rposition(|message| {
        message.status == MessageStatus::Interrupted && message.error_code.is_none()
    }) else {
        return false;
    };
    !after[cut + 1..].iter().any(|message| {
        message.kind == MessageKind::Assistant && message.status == MessageStatus::Completed
    })
}

/// The thread's messages in the conversation at `talk`, the answers
/// named `who` for screen readers. Each tool call shows with the result
/// that answers it, which pairs with the latest call before it of the
/// same tool that has none yet.
fn draw_messages(
    view: &mut View,
    talk: u32,
    (messages, runs): (&[Message], &[ChatRun]),
    run: Option<&Run>,
    orb: &Orb,
    providers: &[ai::Provider],
) {
    let who = orb.title.as_str();
    let orb_thread = orb.id != look::DEFAULT_ORB;
    let orb_runs = if orb_thread {
        ai::orb_runs(&orb.id, 20).unwrap_or_default()
    } else {
        Vec::new()
    };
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
    // The sources the searches since your last message found, which the
    // answer that follows them shows.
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
                let shown = sources::sources_markdown(&sources, &message.content);
                if let Some(shown) = shown {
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
            if orb_thread {
                if let Some(run) = orb_runs.iter().find(|run| run.id == changed.id)
                    && run.status != ai::OrbRunStatus::Running
                {
                    draw_run_card(view, talk, run);
                }
            } else {
                draw_changes(view, talk, changed);
            }
        }
    }
}

/// A finished run in its Orb's Thread as one card that opens the run
/// view: its title, how it ended, its files and sources, where it ran and
/// how long it took.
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
        ai::OrbRunStatus::Running => ActivityState::Running,
        ai::OrbRunStatus::Succeeded => ActivityState::Done,
        ai::OrbRunStatus::Failed => ActivityState::Failed,
        ai::OrbRunStatus::Interrupted | ai::OrbRunStatus::Cancelled => ActivityState::Stopped,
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
            subtitle: Some(parts.join(" \u{b7} ")),
            state: Some(state),
            chip: run.place.as_ref().map(|place| place.name.clone()),
            detail: Some(run.duration.clone()),
        },
    );
}

/// Undo run under a run that changed files, or what its undo left.
fn draw_changes(view: &mut View, talk: u32, changed: &ChatRun) {
    if changed.changes == 0 {
        return;
    }
    if changed.can_undo {
        view.button(talk, &format!("{UNDO_RUN}{}", changed.id), "Undo run");
    } else if changed.undone {
        view.text(talk, &format!("undone-{}", changed.id), "Undone");
    }
    if changed.undone && !changed.kept.is_empty() {
        let (files, pronoun) = match changed.kept.as_slice() {
            [one] => (one.clone(), "it"),
            [rest @ .., last] => (format!("{} and {last}", rest.join(", ")), "they"),
            [] => return,
        };
        view.text(
            talk,
            &format!("kept-{}", changed.id),
            &format!("Kept {files}: {pronoun} changed after the run."),
        );
    }
}

/// One message of the thread. The answer that streams in shows the text
/// that arrived so far.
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
            // A turn that only asked for tools has no text: its calls
            // show it.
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
        // A result whose call isn't in the chat shows on its own.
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

/// A summary's own words, without the line Noura puts before each summary
/// for the model.
fn summary_text(content: &str) -> &str {
    if content.starts_with(SUMMARY_PREFIX) {
        content.split_once('\n').map_or("", |(_, summary)| summary)
    } else {
        content
    }
}

/// Whether a tool call or result message is a web search's or a page
/// read's: a plain chat's, or an Orb's through Noura's own tools.
fn is_web_call(message: &Message) -> bool {
    message
        .tool_name
        .as_deref()
        .is_some_and(|name| sources::TOOLS.contains(&name))
}

/// A tool call as a quiet row in `talk`, with the result that answers it
/// once there is one: what it asked for and what came back show when you
/// open it. `message` may be a result whose call isn't in the chat.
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
    // The plan shows in its file, and a question as the Orb's words.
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

/// The tool name of Noura's record of the `AGENTS.md` files a run loaded.
const INSTRUCTIONS_TOOL: &str = "noura__instructions";

/// Which `AGENTS.md` files a run loaded, as one row in `talk` that names
/// them, from the record's `content`. The row opens on the files Noura cut
/// to fit or left out, when there are any.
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

/// JSON text as a Markdown code block, laid out on several lines.
fn code(json: &str) -> String {
    let pretty = serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| json.to_owned());
    format!("```\n{pretty}\n```")
}

/// What a web search or a page read brought back, in its row at `row`:
/// the sources a search found, or why the call failed.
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
        Some(sources::Shown::Searched(_) | sources::Shown::Read(_) | sources::Shown::Page)
        | None => {}
    }
}

/// What the run of the last message you sent says, when the messages
/// don't: it ended early.
/// A failed run's answer message carries its provider's failure; a run
/// that failed before it wrote one, or for a reason of Noura's own, says
/// so here.
fn draw_run_status(view: &mut View, talk: u32, run: &Run, providers: &[ai::Provider]) {
    // A run that reached a limit says which, and can go on.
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
        // A question shows above, with its choices.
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

/// The failure of a run that reached one of its limits and waits for
/// Continue.
fn waiting(run: &Run) -> Option<&ai::Failure> {
    run.failure.as_ref().filter(|failure| {
        run.status == RunStatus::Interrupted && failure.code.starts_with(RUN_LIMIT)
    })
}

/// Something you did on the page, in its side panel or in its sidebar
/// section.
pub(crate) fn handle(state: &mut State, event: Event) {
    if state.run.is_some() {
        crate::run::handle(state, event);
        return;
    }
    match event {
        Event::Pressed(node) if node == PILL => {
            state.panel = !state.panel;
            state.panel_notice = None;
            if !state.panel {
                state.routine_custom = false;
                state.routine_schedule = None;
            }
        }
        Event::Pressed(node) if node.starts_with(RUN_CARD) => {
            state.run = Some(node[RUN_CARD.len()..].to_owned());
            state.notice = None;
        }
        Event::Pressed(node) if node == CHATGPT => {
            state.notice = ai::sign_in_with_chatgpt().err().map(|error| reason(&error));
        }
        Event::Pressed(node) if node == OTHER_PROVIDERS => {
            state.notice = navigation::open_settings(SettingsSection::Ai)
                .err()
                .map(|error| reason(&error));
        }
        // The message box's stop button.
        Event::Pressed(node) if node == COMPOSER => stop(state),
        Event::Pressed(node) if node == RESUME => resume(state),
        // A choice answers the question that waits, as a message of yours.
        Event::Pressed(node) if node.starts_with(CHOICE) => {
            if let Some(choice) = state.choices.get(&node).cloned() {
                send(state, choice);
            }
        }
        Event::Pressed(node) if node.starts_with(UNDO_RUN) => {
            state.notice = ai::undo_run(&node[UNDO_RUN.len()..])
                .err()
                .map(|error| reason(&error));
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

/// Stop the run of the last message you sent to the open Orb.
fn stop(state: &mut State) {
    let orbs = ai::orbs().unwrap_or_default();
    let Some(orb) = open_orb(state, &orbs) else {
        return;
    };
    if let Some(run) = current_run(state, &orb)
        && let Err(error) = ai::stop(&run.id)
    {
        state.notice = Some(reason(&error));
    }
}

/// Answer your last message in the default Orb's open chat again, with
/// its provider.
fn resume(state: &mut State) {
    let Some(chat) = state.chat.clone().filter(|_| !state.new_chat) else {
        return;
    };
    state.notice = None;
    let providers = ai::providers().unwrap_or_default();
    let orbs = ai::orbs().unwrap_or_default();
    let Some(provider) = orbs
        .first()
        .and_then(|orb| look::provider_of(orb, &providers))
    else {
        return;
    };
    match ai::resume(&chat, &provider.id, &[]) {
        Ok(run) => {
            state.runs.insert(chat, run.id);
        }
        Err(error) => state.notice = Some(reason(&error)),
    }
}

/// Let the open chat's run that reached a limit go on, with another
/// budget. Noura continues it when you ask it to answer the chat again.
pub(crate) fn go_on(state: &mut State) {
    state.notice = None;
    let orbs = ai::orbs().unwrap_or_default();
    let Some(orb) = open_orb(state, &orbs) else {
        return;
    };
    let chat = if orb.id == look::DEFAULT_ORB {
        state.chat.clone().filter(|_| !state.new_chat)
    } else {
        ai::read_orb(&orb.id)
            .ok()
            .and_then(|(_, chat, _)| chat)
            .map(|chat| chat.id)
    };
    let providers = ai::providers().unwrap_or_default();
    let (Some(chat), Some(key)) = (chat, run_key(state, &orb)) else {
        return;
    };
    let provider = look::provider_of(&orb, &providers)
        .or_else(|| providers.first().cloned())
        .map(|provider| provider.id)
        .unwrap_or_default();
    match ai::resume(&chat, &provider, &[]) {
        Ok(run) => {
            state.runs.insert(key, run.id);
        }
        Err(error) => state.notice = Some(reason(&error)),
    }
}

/// Send `message` to the open Orb: to its thread, or for the default Orb
/// to its open chat or a new one, from its provider. Noura picks the
/// tools the model may call. A message that doesn't go out comes back to
/// the message box.
pub(crate) fn send(state: &mut State, message: String) {
    if message.trim().is_empty() {
        return;
    }
    state.notice = None;
    let orbs = ai::orbs().unwrap_or_default();
    let Some(orb) = open_orb(state, &orbs) else {
        state.draft = message;
        return;
    };
    if orb.id != look::DEFAULT_ORB {
        match ai::send_to_orb(&orb.id, &message) {
            Ok(run) => {
                if !run.message_written {
                    state.unsent.insert(run.id.clone(), message);
                }
                state.runs.insert(orb.id.clone(), run.id);
                state.draft.clear();
            }
            Err(error) => {
                state.notice = Some(reason(&error));
                state.draft = message;
            }
        }
        return;
    }
    let providers = ai::providers().unwrap_or_default();
    let Some(provider) = look::provider_of(&orb, &providers) else {
        state.draft = message;
        return;
    };
    let chat = match state.chat.clone().filter(|_| !state.new_chat) {
        Some(chat) => chat,
        None => match ai::create_chat() {
            Ok(chat) => chat.id,
            Err(error) => {
                state.notice = Some(reason(&error));
                state.draft = message;
                return;
            }
        },
    };
    state.chat = Some(chat.clone());
    state.new_chat = false;
    let request = Request {
        chat: chat.clone(),
        provider: provider.id,
        message: message.clone(),
        tools: Vec::new(),
    };
    match ai::send(&request) {
        Ok(run) => {
            if !run.message_written {
                state.unsent.insert(run.id.clone(), message);
            }
            state.runs.insert(chat, run.id);
            state.draft.clear();
        }
        Err(error) => {
            state.notice = Some(reason(&error));
            state.draft = message;
        }
    }
}
