//! The Orbs page: a Create your first Orb empty state when the workspace
//! has no custom Orbs yet, or an Orb's own conversation thread with its
//! pill and side panel.

use plugin_sdk::{
    ActivityState, Error, Event, MessageAuthor, Node, Submission, View,
    ai::{
        self, Chat, ChatRun, FlowItem, Message, MessageKind, MessageStatus, Orb, OrbRunStatus,
        OrbState, Run, RunStatus,
    },
    buttons::Icon as ButtonIcon,
    locale::{self, Lang},
    navigation::{self, SettingsSection},
};

use crate::{State, failures, look, panel, reason, sources, steps};

/// The ID of this device as a place.
const THIS_DEVICE: &str = "this-device";
const PILL: &str = "orb-pill";
const NEW_ORB_EMPTY: &str = "new-orb-empty";
const CHATGPT: &str = "orb-chatgpt";
pub(crate) const OTHER_PROVIDERS: &str = "orb-other-providers";
const CONVERSATION: &str = "conversation";
const RUN_CARD: &str = "run-card:";
const COMPOSER: &str = "composer";
const RUN_LIMIT: &str = "run_limit_";
const SUMMARY_PREFIX: &str = "Another language model started to solve this problem";
const TRY_AGAIN: &str = "try-again";
const CHOICE: &str = "choice:";
const ASK_TOOL: &str = "ask";

pub(crate) fn open_orb(state: &mut State, orbs: &[Orb]) -> Option<Orb> {
    let picked = state
        .orb
        .as_ref()
        .and_then(|id| orbs.iter().find(|orb| &orb.id == id))
        .or_else(|| orbs.first())
        .cloned();
    state.orb = picked.as_ref().map(|orb| orb.id.clone());
    picked
}

/// The ID of the composer `composer` of the Orb `orb`. Each Orb has its
/// own, so what you wrote to one stays there.
pub(crate) fn composer_id(composer: &str, orb: &str) -> String {
    format!("{composer}:{orb}")
}

/// Whether `node` is the composer `composer`, whichever its Orb.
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
    ai::orb_runs(&orb.id, 1)
        .ok()
        .and_then(|runs| runs.into_iter().next())
        .filter(|run| run.status == OrbRunStatus::Running)
        .and_then(|run| ai::read_run(&run.id).ok())
        .filter(busy)
        .or(sent)
}

/// Whether the run `view` shows is on another device or on its way there,
/// which is all its location is worth a line for.
pub(crate) fn away(view: &ai::RunView) -> bool {
    let place = view.row.place.as_ref();
    place.is_some_and(|place| place.id != THIS_DEVICE)
}

pub(crate) fn render(state: &mut State) -> Vec<Node> {
    if let Some(run) = state.run.clone() {
        return crate::run::render(state, &run);
    }
    let mut view = View::panel("orbs", Some("Orbs"));
    let (providers, elsewhere) = match ai::providers() {
        Ok(providers) => (providers, false),
        Err(Error::NotFound(_)) => (Vec::new(), true),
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
        let empty = view.empty_state(
            View::ROOT,
            "orbs-empty",
            lang.pick(
                "Create your first Orb",
                "Créez votre premier Orb",
                "Crea tu primer Orb",
            ),
            None,
            None,
        );
        // The name goes where the button was, in front of you.
        if state.naming {
            let column = view.column(View::ROOT, "orb-naming", 320);
            crate::sidebar::name_field(&mut view, column);
        } else {
            view.icon_button(
                empty,
                NEW_ORB_EMPTY,
                lang.pick("New Orb", "Nouvel Orb", "Nuevo Orb"),
                ButtonIcon::Create,
            );
        }
        return view.into_nodes();
    }
    let Some(orb) = open_orb(state, &orbs) else {
        return view.into_nodes();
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
    if let Some(run) = run.as_ref().filter(|_| busy)
        && ai::read_run_view(&run.id).is_ok_and(|view| away(&view))
    {
        view.run_location(View::ROOT, "run-location", &run.id);
    }
    let unconnected_box = providers.is_empty() && !elsewhere && !busy;
    let connects = unconnected_box && messages.is_empty();
    // What waits for you from this Orb, which its message box names.
    if !connects {
        view.waiting(View::ROOT, "orb-waiting");
    }
    let talk = view.conversation(View::ROOT, CONVERSATION, &orb.title);
    if let Some(problem) = &problem {
        view.text(talk, "chat-problem", problem);
    }
    let runs = chat
        .as_ref()
        .and_then(|chat| ai::chat_runs(&chat.id).ok())
        .unwrap_or_default();
    let flow = chat
        .as_ref()
        .and_then(|chat| ai::chat_flow(&chat.id, &locale::current()).ok())
        .unwrap_or_default();
    let pending = chat
        .as_ref()
        .and_then(|chat| ai::pending_messages(&chat.id).ok())
        .unwrap_or_default();
    state.choices.clear();
    draw_messages(
        &mut view,
        talk,
        (&messages, &runs, &pending),
        run.as_ref(),
        &flow,
        &orb,
        &providers,
    );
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
            state.drafts.insert(orb.id.clone(), message);
        }
        draw_run_status(&mut view, talk, run, &providers);
    }
    if let Some(notice) = &state.notice {
        view.text(talk, "notice", notice);
    }
    let lang = locale::lang();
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
                TRY_AGAIN,
                lang.pick("Try again", "Réessayer", "Reintentar"),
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
        let box_id = composer_id(COMPOSER, &orb.id);
        attach(&orb, &box_id);
        let composer = view.composer(
            talk,
            &box_id,
            if unconnected_box {
                unconnected()
            } else {
                &placeholder
            },
            state.drafts.get(&orb.id).map_or("", String::as_str),
            lang.pick("Send", "Envoyer", "Enviar"),
        );
        if busy {
            view.stop(composer, lang.pick("Stop", "Arrêter", "Detener"));
        }
        if unconnected_box {
            connect_button(&mut view, composer);
        }
    }
    if state.panel {
        panel::draw(&mut view, state, &orb);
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

/// Whether an Orb needs a provider that you haven't connected. On a phone
/// it doesn't: Orbs run on a computer, with that computer's providers, and
/// Noura answers `not-found` for yours.
pub(crate) fn needs_provider() -> bool {
    ai::providers().is_ok_and(|providers| providers.is_empty())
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

fn busy(run: &Run) -> bool {
    matches!(
        run.status,
        RunStatus::Streaming | RunStatus::WaitingForApproval
    )
}

fn draw_messages(
    view: &mut View,
    talk: u32,
    (messages, runs, pending): (&[Message], &[ChatRun], &[String]),
    run: Option<&Run>,
    flow: &[FlowItem],
    orb: &Orb,
    providers: &[ai::Provider],
) {
    let who = orb.title.as_str();
    let orb_runs = ai::orb_runs(&orb.id, 100).unwrap_or_default();
    let started = started_runs(messages, &orb_runs);
    // A run's card shows once its last message has.
    let mut ended = 0;
    let mut draw_ended = |view: &mut View, before: usize| {
        while let Some(message) = messages[..before].get(ended) {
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
            ended += 1;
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
            draw_ended(view, index);
        }
        if started.contains(&message.id.as_str()) {
            draw_start(view, talk, message);
            continue;
        }
        let Some(shown) = draw_message(view, talk, message, pending, run, who, providers) else {
            continue;
        };
        draw_sources(view, shown, messages, index);
        if let Some(details) = details {
            view.message_details(shown, &format!("{}-details", message.id), details);
        }
    }
    draw_ended(view, messages.len());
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
                .map(|title| look::start_line(&title))
                .unwrap_or_else(|| lang.pick("Run", "Exécution", "Ejecución").to_owned()),
            subtitle: Some(parts.join(" · ")),
            state: Some(state),
            chip: run.place.as_ref().map(|place| place.name.clone()),
            detail: Some(run.duration.clone()),
        },
    );
}

/// The messages Noura wrote to start a run, as when a schedule's time
/// came: the first one of each run you didn't start.
fn started_runs<'a>(messages: &'a [Message], runs: &[ai::OrbRun]) -> Vec<&'a str> {
    // Without the `Z`, a time and one with more digits sort as they came.
    fn at(time: &str) -> &str {
        time.trim_end_matches('Z')
    }
    runs.iter()
        .filter(|run| run.started_by != ai::OrbStart::You)
        .filter_map(|run| {
            messages.iter().find(|message| {
                message.kind == MessageKind::User && at(&message.created) >= at(&run.started)
            })
        })
        .map(|message| message.id.as_str())
        .collect()
}

/// What started a run without you, as a line of its own. It opens on the
/// rest of what the Orb was told.
fn draw_start(view: &mut View, talk: u32, message: &Message) {
    let (what, rest) = message
        .content
        .split_once('\n')
        .unwrap_or((&message.content, ""));
    let line = view.activity(
        talk,
        &message.id,
        &look::start_line(&what.replace("[[", "").replace("]]", "").replace('`', "")),
        ActivityState::Done,
    );
    if !rest.trim().is_empty() {
        view.markdown(line, &format!("{}-text", message.id), rest.trim());
    }
}

fn draw_message(
    view: &mut View,
    talk: u32,
    message: &Message,
    pending: &[String],
    run: Option<&Run>,
    who: &str,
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
        Event::Pressed(node) if node == NEW_ORB_EMPTY => crate::sidebar::start_new_orb(state),
        Event::Pressed(node) if node == PILL => {
            state.panel = !state.panel;
            state.panel_notice = None;
        }
        Event::Pressed(node) if node.starts_with(RUN_CARD) => {
            state.run = Some(node[RUN_CARD.len()..].to_owned());
            state.notice = None;
        }
        Event::Pressed(node) if node == CHATGPT => {
            state.notice = ai::sign_in_with_chatgpt().err().map(|error| reason(&error));
        }
        Event::Pressed(node) if node == OTHER_PROVIDERS => connect(state),
        Event::Pressed(node) if is_composer(&node, COMPOSER) => stop(state),
        Event::Pressed(node) if node.starts_with(CHOICE) => {
            if let Some(choice) = state.choices.get(&node).cloned() {
                send(state, choice);
            }
        }
        Event::Pressed(node) if node == TRY_AGAIN => try_again(state),
        Event::Submitted(submission) if is_composer(&submission.node, COMPOSER) => {
            send(state, written(submission, COMPOSER));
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
    if needs_provider() {
        connect(state);
        return;
    }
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

/// Let the composer `composer` attach files to the message to `orb`.
pub(crate) fn attach(orb: &Orb, composer: &str) {
    // Without it, the box takes text alone.
    let _ = ai::attach_to(composer, &orb.id);
}

/// Send the Orb your last message again, as an Orb's failed run doesn't
/// take up where it stopped.
fn try_again(state: &mut State) {
    let Some(orb) = look::custom_orbs()
        .ok()
        .and_then(|orbs| open_orb(state, &orbs))
    else {
        return;
    };
    let asked = ai::read_orb(&orb.id).ok().and_then(|(_, _, messages)| {
        messages
            .into_iter()
            .rfind(|message| message.kind == MessageKind::User)
    });
    if let Some(asked) = asked {
        send(state, asked.content);
    }
}

/// Whether `message` says something to `orb`, or has files.
pub(crate) fn says_something(message: &str, orb: &str) -> bool {
    !message.trim().is_empty() || ai::attachments(orb).is_ok_and(|files| !files.is_empty())
}

pub(crate) fn send(state: &mut State, message: String) {
    state.notice = None;
    let Ok(orbs) = look::custom_orbs() else {
        if let Some(orb) = state.orb.clone() {
            state.drafts.insert(orb, message);
        }
        return;
    };
    let Some(orb) = open_orb(state, &orbs) else {
        return;
    };
    if !says_something(&message, &orb.id) {
        return;
    }
    if needs_provider() {
        state.drafts.insert(orb.id, message);
        connect(state);
        return;
    }
    let thread = ai::read_orb(&orb.id).ok().and_then(|(_, chat, _)| chat);
    let sent = match thread {
        // The Orb picks its own provider and tools.
        Some(chat) => ai::send_along(&ai::Request {
            chat: chat.id,
            provider: String::new(),
            message: message.clone(),
            tools: Vec::new(),
        }),
        None => ai::send_to_orb(&orb.id, &message),
    };
    match sent {
        Ok(run) => {
            if !run.message_written {
                state.unsent.insert(run.id.clone(), message);
            }
            state.drafts.remove(&orb.id);
            state.runs.insert(orb.id, run.id);
        }
        Err(error) => {
            state.notice = Some(reason(&error));
            state.drafts.insert(orb.id, message);
        }
    }
}
