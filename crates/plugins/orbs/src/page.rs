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
    locale::{self, Lang},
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
        let lang = locale::lang();
        view.waiting(View::ROOT, "orb-waiting");
        let empty = view.empty_state(
            View::ROOT,
            "orbs-empty",
            lang.pick(
                "Create your first Orb",
                "Créez votre premier Orb",
                "Crea tu primer Orb",
            ),
            Some(lang.pick(
                "An Orb runs on a schedule or when events happen in your workspace.",
                "Un Orb s'exécute selon un horaire ou lors d'événements dans votre espace.",
                "Un Orb se ejecuta según un horario o cuando ocurren eventos en tu espacio.",
            )),
            None,
        );
        view.button(
            empty,
            NEW_ORB_EMPTY,
            lang.pick("New orb", "Nouvel Orb", "Nuevo Orb"),
        );
        if providers.is_empty() {
            let connect = view.empty_state(
                View::ROOT,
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
                connect,
                CHATGPT,
                lang.pick(
                    "Sign in with ChatGPT",
                    "Se connecter avec ChatGPT",
                    "Iniciar sesión con ChatGPT",
                ),
            );
            view.button(
                connect,
                OTHER_PROVIDERS,
                lang.pick(
                    "Other providers",
                    "Autres fournisseurs",
                    "Otros proveedores",
                ),
            );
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
    let lang = locale::lang();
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
        if look::provider_of(&orb, &providers).is_some_and(|provider| provider.kind == "chatgpt") {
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
        let placeholder = match lang {
            Lang::En => format!("Message {}", orb.title),
            Lang::Fr => format!("Écrire à {}", orb.title),
            Lang::Es => format!("Escribir a {}", orb.title),
        };
        let composer = view.composer(
            talk,
            COMPOSER,
            &placeholder,
            &state.draft,
            lang.pick("Send", "Envoyer", "Enviar"),
        );
        if busy {
            view.stop(composer, lang.pick("Stop", "Arrêter", "Detener"));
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
    let lang = locale::lang();
    view.section_heading(
        View::ROOT,
        "home-heading",
        lang.pick("Home", "Accueil", "Inicio"),
        None,
    );
    view.waiting(View::ROOT, "orb-waiting");
    if providers.is_empty() {
        let connect = view.empty_state(
            View::ROOT,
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
            connect,
            CHATGPT,
            lang.pick(
                "Sign in with ChatGPT",
                "Se connecter avec ChatGPT",
                "Iniciar sesión con ChatGPT",
            ),
        );
        view.button(
            connect,
            OTHER_PROVIDERS,
            lang.pick(
                "Other providers",
                "Autres fournisseurs",
                "Otros proveedores",
            ),
        );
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
        let section = view.section(
            View::ROOT,
            "home-running",
            lang.pick("Running", "En cours", "En ejecución"),
            count,
            None,
        );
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
        let scheduled_label = lang.pick("Scheduled", "Planifiés", "Programados");
        let section = view.section(
            View::ROOT,
            "home-scheduled-section",
            scheduled_label,
            count,
            None,
        );
        let list = view.list(section, SCHEDULED_LIST, scheduled_label);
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
                lang.pick(
                    "Routine options",
                    "Options de la routine",
                    "Opciones de la rutina",
                ),
            );
            view.menu_item(
                menu,
                &format!("{ROUTINE_RUN}{}", row.orb),
                lang.pick("Run now", "Exécuter", "Ejecutar ahora"),
                true,
            );
            view.menu_item(
                menu,
                &format!("{ROUTINE_PAUSE}{}", row.orb),
                lang.pick("Pause", "Mettre en pause", "Pausar"),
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
        let section = view.section(
            View::ROOT,
            "home-suggested",
            lang.pick("Suggested", "Suggestions", "Sugerencias"),
            count,
            None,
        );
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
                lang.pick("Start", "Démarrer", "Iniciar"),
            );
            view.button(
                section,
                &format!("{HIDE_SUGGESTION}{}", suggestion.id),
                lang.pick("Hide", "Masquer", "Ocultar"),
            );
        }
        if home.suggested_more && !state.suggestion_open {
            view.button(
                section,
                SHOW_ALL,
                lang.pick("Show all", "Tout afficher", "Ver todo"),
            );
        }
    }
    let done: Vec<&RunRow> = home
        .done
        .iter()
        .filter(|row| row.orb != look::DEFAULT_ORB)
        .collect();
    if !done.is_empty() {
        let count = u32::try_from(done.len()).ok();
        let section = view.section(
            View::ROOT,
            "home-activity",
            lang.pick("Activity", "Activité", "Actividad"),
            count,
            None,
        );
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
    let lang = locale::lang();
    let files = match run.changed_files {
        0 => None,
        1 => Some(lang.pick("1 file", "1 fichier", "1 archivo").to_owned()),
        files => Some(match lang {
            Lang::En => format!("{files} files"),
            Lang::Fr => format!("{files} fichiers"),
            Lang::Es => format!("{files} archivos"),
        }),
    };
    let sources = match run.sources {
        0 => None,
        1 => Some(lang.pick("1 source", "1 source", "1 fuente").to_owned()),
        sources => Some(match lang {
            Lang::En => format!("{sources} sources"),
            Lang::Fr => format!("{sources} sources"),
            Lang::Es => format!("{sources} fuentes"),
        }),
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
                .unwrap_or_else(|| lang.pick("Run", "Exécution", "Ejecución").to_owned()),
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
            let shown = view.message(talk, &message.id, MessageAuthor::Other, who, text);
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
        Some(sources::Shown::Page) | None => {}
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
