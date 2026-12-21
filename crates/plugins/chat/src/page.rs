//! The Chat page: an interactive conversation thread with streaming
//! replies, tool/command/browser steps, sources, Undo run, Resume,
//! Continue, and the composer with Stop.

use std::collections::BTreeMap;

use plugin_sdk::{
    ActivityState, Event, MessageAuthor, Node, View,
    ai::{self, Chat, ChatRun, Message, MessageKind, MessageStatus, Orb, Request, Run, RunStatus},
    locale::{self, Lang},
    navigation::{self, SettingsSection},
};

use crate::{State, failures, look, panel, reason, sources};

pub(crate) const PILL: &str = "chat-pill";
const CHATGPT: &str = "chat-chatgpt";
const OTHER_PROVIDERS: &str = "chat-other-providers";
const CONVERSATION: &str = "conversation";
const COMPOSER: &str = "composer";
const RESUME: &str = "resume";
const UNDO_RUN: &str = "undo-run:";
const CONTINUE: &str = "continue";
const RUN_LIMIT: &str = "run_limit_";
const SUMMARY_PREFIX: &str = "Another language model started to solve this problem";
const CHOICE: &str = "choice:";
const ASK_TOOL: &str = "ask";
const PLAN_TOOL: &str = "noura__plan";
const INSTRUCTIONS_TOOL: &str = "noura__instructions";

/// The internal default Orb handle that stores plain chat preferences.
pub(crate) fn chat_handle() -> Orb {
    ai::orbs()
        .ok()
        .and_then(|orbs| orbs.into_iter().find(|orb| orb.id == look::DEFAULT_ORB))
        .unwrap_or_else(look::default_orb)
}

/// Show the plain chat `chat`.
pub(crate) fn open_chat(state: &mut State, chat: &str) {
    state.run = None;
    state.chat = Some(chat.to_owned());
    state.new_chat = false;
}

fn latest_plain_chat() -> Option<String> {
    ai::chats()
        .ok()?
        .into_iter()
        .find(|chat| chat.orb.is_none())
        .map(|chat| chat.id)
}

fn read_thread(state: &mut State) -> (Option<Chat>, Vec<Message>, Option<String>) {
    if !state.new_chat && state.chat.is_none() {
        state.chat = latest_plain_chat();
    }
    let Some(id) = state.chat.clone().filter(|_| !state.new_chat) else {
        return (None, Vec::new(), None);
    };
    match ai::read_chat(&id) {
        Ok((chat, messages)) => (Some(chat), messages, None),
        Err(error) => {
            if matches!(error, plugin_sdk::Error::NotFound(_)) {
                state.chat = None;
                state.new_chat = true;
            }
            (None, Vec::new(), Some(reason(&error)))
        }
    }
}

fn current_run(state: &State) -> Option<Run> {
    let chat = state.chat.as_ref().filter(|_| !state.new_chat)?;
    let sent = state.runs.get(chat).and_then(|id| ai::read_run(id).ok());
    if sent.as_ref().is_some_and(busy) {
        return sent;
    }
    let taken = ai::chat_runs(chat)
        .ok()
        .and_then(|runs| {
            runs.into_iter()
                .rev()
                .find(|run| run.status == ai::OrbRunStatus::Running)
        })
        .and_then(|run| ai::read_run(&run.id).ok())
        .filter(busy);
    taken.or(sent)
}

pub(crate) fn render(state: &mut State) -> Vec<Node> {
    if let Some(run) = state.run.clone() {
        return crate::run::render(state, &run);
    }
    let mut view = View::panel("chat", Some("Chat"));
    let providers = match ai::providers() {
        Ok(providers) => providers,
        Err(error) => {
            view.text(View::ROOT, "providers-problem", &reason(&error));
            return view.into_nodes();
        }
    };
    let handle = chat_handle();
    let (chat, messages, problem) = read_thread(state);
    let run = current_run(state);
    let busy = run.as_ref().is_some_and(busy);
    let lang = locale::lang();
    let chat_title = if state.new_chat {
        lang.pick("New chat", "Nouveau chat", "Nuevo chat")
    } else {
        chat.as_ref().map_or("Chat", |chat| chat.title.as_str())
    };
    view.pill(View::ROOT, PILL, chat_title, None, state.panel);
    if let Some(active) = run.as_ref().filter(|run| self::busy(run)) {
        view.run_location(View::ROOT, "run-location", &active.id);
    }
    view.waiting(View::ROOT, "orb-waiting");
    let talk = view.conversation(View::ROOT, CONVERSATION, chat_title);
    if chat
        .as_ref()
        .is_some_and(|chat| chat.retention == ai::Retention::Ephemeral)
    {
        view.text(
            talk,
            "retention",
            lang.pick(
                "This chat moves to the trash 30 days after it started.",
                "Ce chat ira à la corbeille 30 jours après son ouverture.",
                "Este chat se moverá a la papelera 30 días después de iniciarse.",
            ),
        );
    }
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
        &providers,
    );
    if let Some(active) = &run
        && ai::read_run_view(&active.id).is_ok_and(|shown| shown.has_browser)
    {
        view.browser_pane(talk, "chat-browser", &active.id);
    }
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
        let empty = view.empty_state(
            talk,
            "no-providers",
            lang.pick(
                "Connect a provider",
                "Connectez un fournisseur",
                "Conecta un proveedor",
            ),
            None,
            None,
        );
        view.button(
            empty,
            CHATGPT,
            lang.pick(
                "Sign in with ChatGPT",
                "Se connecter avec ChatGPT",
                "Iniciar sesión con ChatGPT",
            ),
        );
        view.button(
            empty,
            OTHER_PROVIDERS,
            lang.pick(
                "Other providers",
                "Autres fournisseurs",
                "Otros proveedores",
            ),
        );
    } else {
        if messages.is_empty() && problem.is_none() && state.notice.is_none() {
            view.empty_state(
                talk,
                "start",
                lang.pick(
                    "How can I help?",
                    "Comment puis-je vous aider ?",
                    "¿En qué te ayudo?",
                ),
                None,
                None,
            );
        }
        if !busy && stopped_before_answering(&messages) {
            view.button(talk, RESUME, lang.pick("Resume", "Reprendre", "Reanudar"));
        }
        if look::provider_of(&handle, &providers).is_some_and(|provider| provider.kind == "chatgpt")
        {
            let plan = match lang {
                Lang::En => format!(
                    "Using ChatGPT plan · [Manage usage]({})",
                    failures::MANAGE_USAGE
                ),
                Lang::Fr => format!(
                    "Avec le forfait ChatGPT · [Gérer l'utilisation]({})",
                    failures::MANAGE_USAGE
                ),
                Lang::Es => format!(
                    "Usando el plan ChatGPT · [Administrar uso]({})",
                    failures::MANAGE_USAGE
                ),
            };
            view.markdown(talk, "chatgpt-plan", &plan);
        }
        let composer = view.composer(
            talk,
            COMPOSER,
            lang.pick(
                "Ask anything",
                "Posez votre question",
                "Pregunta lo que quieras",
            ),
            &state.draft,
            lang.pick("Send", "Envoyer", "Enviar"),
        );
        if busy {
            view.stop(composer, lang.pick("Stop", "Arrêter", "Detener"));
        }
    }
    if state.panel {
        panel::draw(&mut view, state, &handle, chat_title);
    }
    view.into_nodes()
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

fn draw_messages(
    view: &mut View,
    talk: u32,
    (messages, runs): (&[Message], &[ChatRun]),
    run: Option<&Run>,
    providers: &[ai::Provider],
) {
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
                draw_message(view, talk, message, run, providers);
            }
            MessageKind::Assistant
                if message.status == MessageStatus::Completed
                    && !message.content.trim().is_empty() =>
            {
                draw_message(view, talk, message, run, providers);
                if let Some(shown) = sources::sources_markdown(&sources, &message.content) {
                    view.markdown(talk, &format!("{}-sources", message.id), &shown);
                }
                sources.clear();
            }
            _ => draw_message(view, talk, message, run, providers),
        }
        for changed in runs
            .iter()
            .filter(|changed| changed.last_message.as_deref() == Some(message.id.as_str()))
        {
            draw_changes(view, talk, changed);
        }
    }
}

fn draw_changes(view: &mut View, talk: u32, changed: &ChatRun) {
    let lang = locale::lang();
    if changed.changes == 0 {
        return;
    }
    if changed.can_undo {
        view.button(
            talk,
            &format!("{UNDO_RUN}{}", changed.id),
            lang.pick("Undo run", "Annuler l'exécution", "Deshacer ejecución"),
        );
    } else if changed.undone {
        view.text(
            talk,
            &format!("undone-{}", changed.id),
            lang.pick("Undone", "Annulé", "Deshecho"),
        );
    }
    if changed.undone && !changed.kept.is_empty() {
        let kept = match lang {
            Lang::En => {
                let (files, pronoun) = match changed.kept.as_slice() {
                    [one] => (one.clone(), "it"),
                    [rest @ .., last] => (format!("{} and {last}", rest.join(", ")), "they"),
                    [] => return,
                };
                format!("Kept {files}: {pronoun} changed after the run.")
            }
            Lang::Fr => {
                let (files, note) = match changed.kept.as_slice() {
                    [one] => (one.clone(), "il a été modifié après l'exécution"),
                    [rest @ .., last] => (
                        format!("{} et {last}", rest.join(", ")),
                        "ils ont été modifiés après l'exécution",
                    ),
                    [] => return,
                };
                format!("Conservé : {files} ({note}).")
            }
            Lang::Es => {
                let (files, note) = match changed.kept.as_slice() {
                    [one] => (one.clone(), "cambió después de la ejecución"),
                    [rest @ .., last] => (
                        format!("{} y {last}", rest.join(", ")),
                        "cambiaron después de la ejecución",
                    ),
                    [] => return,
                };
                format!("Conservado: {files} ({note}).")
            }
        };
        view.text(talk, &format!("kept-{}", changed.id), &kept);
    }
}

fn draw_message(
    view: &mut View,
    talk: u32,
    message: &Message,
    run: Option<&Run>,
    providers: &[ai::Provider],
) {
    let lang = locale::lang();
    match message.kind {
        MessageKind::User => {
            view.message(
                talk,
                &message.id,
                MessageAuthor::You,
                lang.pick("You", "Vous", "Tú"),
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
            let shown = view.message(talk, &message.id, MessageAuthor::Other, "Noura", text);
            match message.status {
                MessageStatus::InProgress if streaming.is_none() => {
                    view.note(
                        shown,
                        lang.pick("Not finished.", "Inachevé.", "Sin terminar."),
                    );
                }
                MessageStatus::InProgress | MessageStatus::Completed => {}
                MessageStatus::Cancelled => {
                    view.note(shown, lang.pick("Stopped.", "Arrêté.", "Detenido."));
                }
                MessageStatus::Interrupted
                    if message.error_code.as_deref() == Some("plugin-disabled") =>
                {
                    view.warn(
                        shown,
                        lang.pick(
                            "You turned off a plugin this answer used.",
                            "Vous avez désactivé un module utilisé par cette réponse.",
                            "Desactivaste un complemento que usó esta respuesta.",
                        ),
                    );
                }
                MessageStatus::Interrupted => {
                    view.note(
                        shown,
                        lang.pick(
                            "Noura stopped before this answer finished.",
                            "Noura s'est arrêté avant la fin de cette réponse.",
                            "Noura se detuvo antes de terminar esta respuesta.",
                        ),
                    );
                }
                MessageStatus::Failed => {
                    let provider = failures::provider_name(message.provider.as_deref(), providers);
                    view.warn(
                        shown,
                        &failures::line(message.error_code.as_deref(), provider),
                    );
                    if message.error_code.as_deref() == Some("provider_plan_limit") {
                        let label =
                            lang.pick("Manage usage", "Gérer l'utilisation", "Administrar uso");
                        view.markdown(
                            talk,
                            &format!("{}-usage", message.id),
                            &format!("[{label}]({})", failures::MANAGE_USAGE),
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
                lang.pick(
                    "Summarized the messages above",
                    "Messages précédents résumés",
                    "Mensajes anteriores resumidos",
                ),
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
    let lang = locale::lang();
    let tool = message
        .tool_name
        .as_deref()
        .unwrap_or_else(|| lang.pick("a tool", "un outil", "una herramienta"));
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
            Some(lang.pick(
                "You turned off this tool's plugin, so the call didn't run.",
                "Vous avez désactivé le module de cet outil, l'appel ne s'est pas exécuté.",
                "Desactivaste el complemento de esta herramienta y la llamada no se ejecutó.",
            ))
        }
        MessageStatus::Interrupted => Some(lang.pick(
            "Noura stopped before this call finished and won't rerun it.",
            "Noura s'est arrêté avant la fin de cet appel et ne le relancera pas.",
            "Noura se detuvo antes de completar esta llamada y no la repetirá.",
        )),
        MessageStatus::Failed => Some(lang.pick(
            "This call failed.",
            "Cet appel a échoué.",
            "Esta llamada falló.",
        )),
        _ if denied => Some(lang.pick(
            "You denied this call, so it didn't run.",
            "Vous avez refusé cet appel, il ne s'est pas exécuté.",
            "Rechazaste esta llamada y no se ejecutó.",
        )),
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
    let lang = locale::lang();
    let record: serde_json::Value = serde_json::from_str(content).unwrap_or_default();
    let shown = |path: &str| {
        if path == "global" {
            lang.pick("Global AGENTS.md", "AGENTS.md global", "AGENTS.md global")
                .to_owned()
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
        lang.pick(
            "Read no AGENTS.md",
            "Aucun AGENTS.md lu",
            "Sin AGENTS.md leído",
        )
        .to_owned()
    } else {
        match lang {
            Lang::En => format!("Read {}", names.join(", ")),
            Lang::Fr => format!("Lu : {}", names.join(", ")),
            Lang::Es => format!("Leído: {}", names.join(", ")),
        }
    };
    let row = view.activity(talk, id, &title, ActivityState::Done);
    let cut: Vec<&str> = loaded
        .iter()
        .filter(|(_, cut)| *cut)
        .map(|(path, _)| path.as_str())
        .collect();
    if !cut.is_empty() {
        let text = match lang {
            Lang::En => format!("Cut to fit: {}", cut.join(", ")),
            Lang::Fr => format!("Tronqué pour tenir : {}", cut.join(", ")),
            Lang::Es => format!("Recortado para caber: {}", cut.join(", ")),
        };
        view.text(row, &format!("{id}-cut"), &text);
    }
    if !dropped.is_empty() {
        let text = match lang {
            Lang::En => format!("Left out, past 32 KiB: {}", dropped.join(", ")),
            Lang::Fr => format!("Ignoré (plus de 32 Kio) : {}", dropped.join(", ")),
            Lang::Es => format!("Omitido (más de 32 KiB): {}", dropped.join(", ")),
        };
        view.text(row, &format!("{id}-dropped"), &text);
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
    let lang = locale::lang();
    let id = format!("{id}-web");
    match shown {
        Some(sources::Shown::Sources(sources)) if sources.is_empty() => {
            view.text(
                row,
                &id,
                lang.pick(
                    "The search found nothing.",
                    "La recherche n'a rien donné.",
                    "La búsqueda no encontró nada.",
                ),
            );
        }
        Some(sources::Shown::Sources(sources)) => {
            let list = view.list(row, &id, lang.pick("Sources", "Sources", "Fuentes"));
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
            let text = match lang {
                Lang::En => format!("The web call failed: {reason}"),
                Lang::Fr => format!("L'appel web a échoué : {reason}"),
                Lang::Es => format!("La llamada web falló: {reason}"),
            };
            view.text(row, &id, &text);
        }
        Some(sources::Shown::Searched(_) | sources::Shown::Read(_) | sources::Shown::Page)
        | None => {}
    }
}

fn draw_run_status(view: &mut View, talk: u32, run: &Run, providers: &[ai::Provider]) {
    let lang = locale::lang();
    if let Some(failure) = waiting(run) {
        view.text(talk, "run-status", &failure.message);
        view.button(
            talk,
            CONTINUE,
            lang.pick("Continue", "Continuer", "Continuar"),
        );
        return;
    }
    let line = match run.status {
        RunStatus::Failed => run.failure.as_ref().and_then(|failure| {
            if !failures::speaks_for(&failure.code) {
                Some(match lang {
                    Lang::En => format!("The answer failed: {}", failure.message),
                    Lang::Fr => format!("La réponse a échoué : {}", failure.message),
                    Lang::Es => format!("La respuesta falló: {}", failure.message),
                })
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
        RunStatus::Interrupted => Some(
            lang.pick(
                "You turned off a plugin this answer relied on, so it stopped.",
                "Vous avez désactivé un module utilisé par cette réponse, elle s'est arrêtée.",
                "Desactivaste un complemento necesario para esta respuesta y se detuvo.",
            )
            .to_owned(),
        ),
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
        Event::Pressed(node) if node == PILL => {
            state.panel = !state.panel;
            state.panel_notice = None;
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
        Event::Pressed(node) if node == RESUME => resume(state),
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

fn stop(state: &mut State) {
    if let Some(run) = current_run(state)
        && let Err(error) = ai::stop(&run.id)
    {
        state.notice = Some(reason(&error));
    }
}

fn resume(state: &mut State) {
    let Some(chat) = state.chat.clone().filter(|_| !state.new_chat) else {
        return;
    };
    state.notice = None;
    let providers = ai::providers().unwrap_or_default();
    let handle = chat_handle();
    let Some(provider) = look::provider_of(&handle, &providers) else {
        return;
    };
    match ai::resume(&chat, &provider.id, &[]) {
        Ok(run) => {
            state.runs.insert(chat, run.id);
        }
        Err(error) => state.notice = Some(reason(&error)),
    }
}

pub(crate) fn go_on(state: &mut State) {
    state.notice = None;
    let Some(chat) = state.chat.clone().filter(|_| !state.new_chat) else {
        return;
    };
    let providers = ai::providers().unwrap_or_default();
    let handle = chat_handle();
    let provider = look::provider_of(&handle, &providers)
        .or_else(|| providers.first().cloned())
        .map(|provider| provider.id)
        .unwrap_or_default();
    match ai::resume(&chat, &provider, &[]) {
        Ok(run) => {
            state.runs.insert(chat, run.id);
        }
        Err(error) => state.notice = Some(reason(&error)),
    }
}

pub(crate) fn send(state: &mut State, message: String) {
    if message.trim().is_empty() {
        return;
    }
    state.notice = None;
    let providers = ai::providers().unwrap_or_default();
    let handle = chat_handle();
    let Some(provider) = look::provider_of(&handle, &providers) else {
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
