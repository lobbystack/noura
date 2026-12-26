//! The Chat page: an interactive conversation thread with streaming
//! replies, tool/command/browser steps, sources, Undo run, Resume,
//! Continue, and the composer with Stop.

use plugin_sdk::{
    ActivityState, Event, MessageAuthor, Node, Submission, View,
    ai::{
        self, Chat, ChatRun, FlowItem, Message, MessageKind, MessageStatus, Orb, Request, Run,
        RunStatus,
    },
    locale::{self, Lang},
    navigation::{self, SettingsSection},
};

use crate::{State, failures, look, model, reason, sources, steps};

/// The ID of this device as a place.
const THIS_DEVICE: &str = "this-device";
const TITLE: &str = "chat-title";
const ACCESS: &str = "chat-access";
const CHATGPT: &str = "chat-chatgpt";
pub(crate) const OTHER_PROVIDERS: &str = "chat-other-providers";
const CONVERSATION: &str = "conversation";
const COMPOSER: &str = "composer";
const RESUME: &str = "resume";
/// Opens the settings where you change a key its provider refused.
const CHANGE_KEY: &str = "change-key";
const UNDO_RUN: &str = "undo-run:";
const RUN_LIMIT: &str = "run_limit_";
const SUMMARY_PREFIX: &str = "Another language model started to solve this problem";
const CHOICE: &str = "choice:";
const ASK_TOOL: &str = "ask";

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

/// The box you write to the shown chat in. Each chat has its own, so what
/// you wrote in one stays there.
pub(crate) fn box_of(state: &State) -> String {
    match state.chat.as_ref().filter(|_| !state.new_chat) {
        Some(chat) => state.boxes.get(chat).unwrap_or(chat).clone(),
        None => format!("new-{}", state.started),
    }
}

/// The ID of the composer `composer` for the box `name`.
pub(crate) fn composer_id(composer: &str, name: &str) -> String {
    format!("{composer}:{name}")
}

/// Whether `node` is the composer `composer`, whichever its box.
pub(crate) fn is_composer(node: &str, composer: &str) -> bool {
    node.split(':').next() == Some(composer)
}

/// What you wrote in the composer `composer` of a submission.
pub(crate) fn written(submission: Submission, composer: &str) -> String {
    submission
        .fields
        .into_iter()
        .find(|field| is_composer(&field.node, composer))
        .and_then(|field| match field.value {
            plugin_sdk::Value::Multiline(text) => Some(text),
            _ => None,
        })
        .unwrap_or_default()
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

/// Whether the run `run` works on another device or moves to one, which is
/// all its location is worth a line for.
fn elsewhere(run: &str) -> bool {
    ai::read_run_view(run).is_ok_and(|view| away(&view))
}

/// Whether the run `view` shows is on another device or on its way there.
pub(crate) fn away(view: &ai::RunView) -> bool {
    let place = view.row.place.as_ref();
    place.is_some_and(|place| place.id != THIS_DEVICE)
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
    view.section_heading(View::ROOT, TITLE, chat_title, None);
    let runs = chat
        .as_ref()
        .and_then(|chat| ai::chat_runs(&chat.id).ok())
        .unwrap_or_default();
    let working = runs
        .iter()
        .rfind(|run| run.status == ai::OrbRunStatus::Running);
    if let Some(away) = working.filter(|run| elsewhere(&run.id)) {
        view.run_location(View::ROOT, "run-location", &away.id);
    }
    let unconnected_box = providers.is_empty() && !busy;
    let connects = unconnected_box && messages.is_empty();
    // What waits in this chat, which its message box names.
    if !connects {
        view.waiting(View::ROOT, "orb-waiting");
    }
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
    let flow = chat
        .as_ref()
        .and_then(|chat| ai::chat_flow(&chat.id, &locale::current()).ok())
        .unwrap_or_default();
    let pending = pending_messages(chat.as_ref());
    state.choices.clear();
    draw_messages(
        &mut view,
        talk,
        (&messages, &runs, &pending),
        run.as_ref(),
        &flow,
        &providers,
    );
    if let Some(active) = &run
        && ai::read_run_view(&active.id).is_ok_and(|shown| shown.has_browser)
    {
        view.browser_pane(talk, "chat-browser", &active.id);
    }
    if !busy && let Some((id, choices)) = open_question(&messages, &pending) {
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
            state.drafts.insert(box_of(state), message);
        }
        draw_run_status(&mut view, talk, run, &providers);
    }
    if let Some(notice) = &state.notice {
        view.text(talk, "notice", notice);
    }
    if connects {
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
        if !busy && !unconnected_box && failures::not_running(&messages, run.as_ref()) {
            view.button(
                talk,
                RESUME,
                lang.pick("Try again", "Réessayer", "Reintentar"),
            );
        } else if !busy
            && !unconnected_box
            && (stopped_before_answering(&messages, working.is_some())
                || waits(run.as_ref(), &pending))
        {
            view.button(talk, RESUME, lang.pick("Resume", "Reprendre", "Reanudar"));
        }
        if !busy && key_refused(&messages, run.as_ref()) {
            view.button(
                talk,
                CHANGE_KEY,
                lang.pick("Change key", "Changer la clé", "Cambiar clave"),
            );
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
        let name = box_of(state);
        let box_id = composer_id(COMPOSER, &name);
        attach(state, &box_id);
        let composer = view.composer(
            talk,
            &box_id,
            if unconnected_box {
                unconnected()
            } else {
                lang.pick(
                    "Ask anything",
                    "Posez votre question",
                    "Pregunta lo que quieras",
                )
            },
            state.drafts.get(&name).map_or("", String::as_str),
            lang.pick("Send", "Envoyer", "Enviar"),
        );
        if busy {
            view.stop(composer, lang.pick("Stop", "Arrêter", "Detener"));
        }
        // An Orb's chat keeps its Orb's access and model, set in Orbs.
        if unconnected_box {
            connect_button(&mut view, composer);
        } else if chat.as_ref().is_none_or(|chat| chat.orb.is_none()) {
            view.orb_capabilities(composer, ACCESS, look::DEFAULT_ORB);
            model::draw(&mut view, composer, &handle);
        }
    }
    view.into_nodes()
}

/// The button that connects a provider from the message box, in the place
/// of what the box otherwise holds.
pub(crate) fn connect_button(view: &mut View, composer: u32) {
    view.button(
        composer,
        OTHER_PROVIDERS,
        locale::lang().pick(
            "Connect a provider",
            "Connecter un fournisseur",
            "Conectar un proveedor",
        ),
    );
}

/// What an empty message box says while no provider is connected.
pub(crate) fn unconnected() -> &'static str {
    locale::lang().pick(
        "No provider connected",
        "Aucun fournisseur connecté",
        "Ningún proveedor conectado",
    )
}

/// Open the settings that connect a provider.
pub(crate) fn connect(state: &mut State) {
    state.notice = navigation::open_settings(SettingsSection::Ai)
        .err()
        .map(|error| reason(&error));
}

/// Beside a message of yours that the model hasn't read yet.
pub(crate) fn pending_note(lang: Lang) -> &'static str {
    lang.pick("Pending", "En attente", "Pendiente")
}

/// The question that waits for your answer, and its choices.
fn open_question(messages: &[Message], pending: &[String]) -> Option<(String, Vec<String>)> {
    let at = messages.iter().rposition(|message| {
        message.kind == MessageKind::ToolCall && message.tool_name.as_deref() == Some(ASK_TOOL)
    })?;
    if messages[at + 1..]
        .iter()
        .any(|message| message.kind == MessageKind::User && !pending.contains(&message.id))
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

/// The messages of `chat` that the model hasn't read yet.
fn pending_messages(chat: Option<&Chat>) -> Vec<String> {
    chat.and_then(|chat| ai::pending_messages(&chat.id).ok())
        .unwrap_or_default()
}

/// Whether messages wait that no run is about to take: a run that ends any
/// other way has another follow it.
fn waits(run: Option<&Run>, pending: &[String]) -> bool {
    !pending.is_empty() && run.is_none_or(|run| run.status == RunStatus::Interrupted)
}

fn busy(run: &Run) -> bool {
    matches!(
        run.status,
        RunStatus::Streaming | RunStatus::WaitingForApproval
    )
}

/// Whether the last answer failed as its provider refused the key.
fn key_refused(messages: &[Message], run: Option<&Run>) -> bool {
    const REFUSED: Option<&str> = Some("provider_auth_failed");
    let failure = run.and_then(|run| run.failure.as_ref());
    failure.map(|failure| failure.code.as_str()) == REFUSED
        || messages
            .last()
            .is_some_and(|message| message.error_code.as_deref() == REFUSED)
}

/// Whether the answer to your last message was cut off, which Resume goes on
/// from. While a run a quit `left` hasn't been taken up, its messages stay in
/// progress.
fn stopped_before_answering(messages: &[Message], left: bool) -> bool {
    let Some(last) = messages
        .iter()
        .rposition(|message| message.kind == MessageKind::User)
    else {
        return false;
    };
    let after = &messages[last + 1..];
    let Some(cut) = after.iter().rposition(|message| match message.status {
        MessageStatus::Interrupted => message.error_code.is_none(),
        MessageStatus::InProgress => left,
        _ => false,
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
    (messages, runs, pending): (&[Message], &[ChatRun], &[String]),
    run: Option<&Run>,
    flow: &[FlowItem],
    providers: &[ai::Provider],
) {
    // What a run changed shows once its last message has.
    let mut changed = 0;
    let mut draw_changed = |view: &mut View, before: usize| {
        while let Some(message) = messages[..before].get(changed) {
            for run in runs
                .iter()
                .filter(|run| run.last_message.as_deref() == Some(message.id.as_str()))
            {
                draw_changes(view, talk, run);
            }
            changed += 1;
        }
    };
    // What waits goes under all the run does, its line included.
    let waits = |item: &&FlowItem| matches!(item, FlowItem::Message(id) if pending.contains(id));
    let (waiting, shown): (Vec<_>, Vec<_>) = flow.iter().partition(waits);
    for item in shown.into_iter().chain(waiting) {
        let (id, details) = match item {
            FlowItem::Steps(steps) => {
                steps::draw(view, talk, steps, messages);
                continue;
            }
            FlowItem::Message(id) => (id, None),
            FlowItem::Answer(answer) => (&answer.message, Some(answer.details.as_str())),
        };
        let Some(index) = messages.iter().position(|message| &message.id == id) else {
            continue;
        };
        let message = &messages[index];
        if message.kind == MessageKind::User {
            draw_changed(view, index);
        }
        let Some(shown) = draw_message(view, talk, message, pending, run, providers) else {
            continue;
        };
        draw_sources(view, shown, messages, index);
        if let Some(details) = details {
            view.message_details(shown, &format!("{}-details", message.id), details);
        }
    }
    draw_changed(view, messages.len());
}

/// The pages the answer at `index` drew on, under its text once it's
/// done, as part of it: `shown` is its message node.
fn draw_sources(view: &mut View, shown: u32, messages: &[Message], index: usize) {
    let answer = &messages[index];
    if answer.kind == MessageKind::Assistant
        && answer.status == MessageStatus::Completed
        && let found = steps::sources_for(messages, index)
        && let Some(sources) = sources::sources_markdown(&found, &answer.content)
    {
        view.message_markdown(shown, &format!("{}-sources", answer.id), &sources);
    }
}

fn draw_changes(view: &mut View, talk: u32, changed: &ChatRun) {
    let lang = locale::lang();
    // A run that only installed a plugin has something to undo too.
    if changed.changes == 0 && !changed.can_undo && !changed.undone {
        return;
    }
    if changed.can_undo {
        view.button(
            talk,
            &format!("{UNDO_RUN}{}", changed.id),
            lang.pick(
                "Undo run",
                "Défaire les modifications",
                "Deshacer ejecución",
            ),
        );
    } else if changed.undone {
        view.text(
            talk,
            &format!("undone-{}", changed.id),
            lang.pick("Undone", "Modifications défaites", "Deshecho"),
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
    pending: &[String],
    run: Option<&Run>,
    providers: &[ai::Provider],
) -> Option<u32> {
    let lang = locale::lang();
    match message.kind {
        MessageKind::User => {
            let shown = view.message(
                talk,
                &message.id,
                MessageAuthor::You,
                lang.pick("You", "Vous", "Tú"),
                &message.content,
            );
            if pending.contains(&message.id) {
                view.note(shown, pending_note(lang));
            }
        }
        MessageKind::Assistant => {
            let streaming = run.filter(|run| run.message.as_deref() == Some(message.id.as_str()));
            let text = match (message.status, streaming) {
                (MessageStatus::InProgress, Some(run)) => run.text.as_str(),
                _ => message.content.as_str(),
            };
            // Until its first word, the line below says what the run does.
            let answers = message.status == MessageStatus::InProgress && streaming.is_some();
            if text.trim().is_empty() && (answers || message.status == MessageStatus::Completed) {
                return None;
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
                            "Vous avez désactivé une extension utilisée par cette réponse.",
                            "Desactivaste un complemento que usó esta respuesta.",
                        ),
                    );
                }
                MessageStatus::Interrupted => {
                    view.note(
                        shown,
                        lang.pick(
                            "Noura stopped before this answer finished.",
                            "Noura a cessé de fonctionner avant la fin de cette réponse.",
                            "Noura se detuvo antes de terminar esta respuesta.",
                        ),
                    );
                }
                MessageStatus::Failed => {
                    let code = message.error_code.as_deref();
                    let provider =
                        failures::provider_name(code, message.provider.as_deref(), providers);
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
            return Some(shown);
        }
        // The steps' lines show every other call.
        MessageKind::ToolCall => {
            if let Ok(arguments) = serde_json::from_str::<serde_json::Value>(&message.content)
                && let Some(question) = arguments["question"].as_str()
            {
                view.markdown(talk, &format!("{}-question", message.id), question);
            }
        }
        MessageKind::ToolResult => {}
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
    None
}

fn summary_text(content: &str) -> &str {
    if content.starts_with(SUMMARY_PREFIX) {
        content.split_once('\n').map_or("", |(_, summary)| summary)
    } else {
        content
    }
}

fn draw_run_status(view: &mut View, talk: u32, run: &Run, providers: &[ai::Provider]) {
    let lang = locale::lang();
    // Waiting for you says where it stopped, and has its Continue.
    if waiting(run) {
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
                let provider =
                    failures::provider_name(Some(&failure.code), Some(&run.provider), providers);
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
                "Vous avez désactivé une extension utilisée par cette réponse, elle s'est arrêtée.",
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

/// Whether `run` reached a limit and waits for you to let it go on.
fn waiting(run: &Run) -> bool {
    run.status == RunStatus::Interrupted
        && run
            .failure
            .as_ref()
            .is_some_and(|failure| failure.code.starts_with(RUN_LIMIT))
}

pub(crate) fn handle(state: &mut State, event: Event) {
    if state.run.is_some() {
        crate::run::handle(state, event);
        return;
    }
    match event {
        Event::Pressed(node) if node == CHATGPT => {
            state.notice = ai::sign_in_with_chatgpt().err().map(|error| reason(&error));
        }
        Event::Pressed(node) if node == OTHER_PROVIDERS || node == CHANGE_KEY => connect(state),
        Event::Pressed(node) if is_composer(&node, COMPOSER) => stop(state),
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
        Event::Submitted(submission) if is_composer(&submission.node, COMPOSER) => {
            send(state, written(submission, COMPOSER));
        }
        event => {
            if !crate::sidebar::handle(state, &event) {
                model::handle(state, &event);
            }
        }
    }
}

/// The provider your next message asks. Without one, it opens the settings
/// that connect one, or asks for another model when the chosen one's
/// provider is gone.
fn asks(state: &mut State) -> Option<ai::Provider> {
    state.notice = None;
    let providers = ai::providers().unwrap_or_default();
    let provider = look::provider_of(&chat_handle(), &providers);
    if providers.is_empty() {
        connect(state);
    } else if provider.is_none() {
        state.notice = Some(
            locale::lang()
                .pick(
                    "Choose a model to continue.",
                    "Choisissez un modèle pour continuer.",
                    "Elige un modelo para continuar.",
                )
                .to_owned(),
        );
    }
    provider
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
    let Some(provider) = asks(state) else {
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
    let Some(provider) = asks(state) else {
        return;
    };
    match ai::resume(&chat, &provider.id, &[]) {
        Ok(run) => {
            state.runs.insert(chat, run.id);
        }
        Err(error) => state.notice = Some(reason(&error)),
    }
}

/// Where the message you're writing goes, for its files: the open chat, or
/// the default Orb while there's none.
fn recipient(state: &State) -> &str {
    let chat = state.chat.as_deref().filter(|_| !state.new_chat);
    chat.unwrap_or(look::DEFAULT_ORB)
}

/// Let the composer `composer` attach files to the message you're writing.
pub(crate) fn attach(state: &State, composer: &str) {
    // Without it, the box takes text alone.
    let _ = ai::attach_to(composer, recipient(state));
}

/// Whether `message` says something, or has files.
pub(crate) fn says_something(state: &State, message: &str) -> bool {
    !message.trim().is_empty()
        || ai::attachments(recipient(state)).is_ok_and(|files| !files.is_empty())
}

pub(crate) fn send(state: &mut State, message: String) {
    if !says_something(state, &message) {
        return;
    }
    let name = box_of(state);
    let Some(provider) = asks(state) else {
        state.drafts.insert(name, message);
        return;
    };
    let chat = match state.chat.clone().filter(|_| !state.new_chat) {
        Some(chat) => chat,
        None => match ai::create_chat() {
            Ok(chat) => {
                state.boxes.insert(chat.id.clone(), name.clone());
                state.started += 1;
                chat.id
            }
            Err(error) => {
                state.notice = Some(reason(&error));
                state.drafts.insert(name, message);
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
    match ai::send_along(&request) {
        Ok(run) => {
            if !run.message_written {
                state.unsent.insert(run.id.clone(), message);
            }
            state.runs.insert(chat, run.id);
            state.drafts.remove(&name);
        }
        Err(error) => {
            state.notice = Some(reason(&error));
            state.drafts.insert(name, message);
        }
    }
}
