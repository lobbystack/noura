//! The Orbs page: a Create your first Orb empty state when the workspace
//! has no custom Orbs yet, or an Orb's own conversation thread with its
//! pill and side panel.

use plugin_sdk::{
    Error, Event, MessageAuthor, Node, Submission, View,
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
const COMPOSER: &str = "composer";
const RUN_LIMIT: &str = "run_limit_";
const CHOICE: &str = "choice:";
const ASK_TOOL: &str = "ask";
/// How many of the latest runs a render reads for why they ended.
const RUNS_READ: u32 = 100;
/// Why a run ended when Noura hasn't read that.
const UNKNOWN: &str = "ai_request_failed";
const PLUGIN_DISABLED: &str = "plugin-disabled";
const TAKEN_OVER: &str = "run_taken_over";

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
    // An Orb that waits for Review keeps its message box, as the card that
    // has Review shows what waits in the box's Orb.
    let connects = unconnected_box && messages.is_empty() && orb.state != OrbState::Review;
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
        if let Some(line) = run_line(run, &providers) {
            view.text(talk, "run-status", &line);
        }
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
    let current = run.filter(|run| run_line(run, providers).is_some());
    let mut unanswered: Vec<(usize, &ChatRun)> = runs
        .iter()
        .filter(|ended| current.is_none_or(|run| run.id != ended.id))
        .filter_map(|ended| Some((ends_unanswered(messages, ended)?, ended)))
        .collect();
    unanswered.sort_by_key(|(last, _)| *last);
    let codes = match unanswered.is_empty() {
        true => Vec::new(),
        false => ai::orb_runs(&orb.id, RUNS_READ).unwrap_or_default(),
    };
    // A run's line shows before what came after its last message.
    let mut unanswered = unanswered.into_iter().peekable();
    let mut draw_ended = |view: &mut View, before: usize| {
        while let Some((_, ended)) = unanswered.next_if(|(last, _)| *last < before) {
            let known = codes.iter().find(|run| run.id == ended.id);
            let code = known.map_or(Some(UNKNOWN), |run| run.error_code.as_deref());
            if let Some(line) = ended_line(ended.status, code) {
                view.text(talk, &format!("{}-ended", ended.id), &line);
            }
        }
    };
    // What waits goes under all the run does, its line included.
    let waits = |item: &&FlowItem| matches!(item, FlowItem::Message(id) if pending.contains(id));
    let (waiting, shown): (Vec<_>, Vec<_>) = flow.iter().partition(waits);
    for item in shown.into_iter().chain(waiting) {
        let (id, details) = match item {
            FlowItem::Steps(steps) => {
                // A thought's ID ends in its message's. What a run does now
                // comes last.
                let first = steps.steps.first().and_then(|step| {
                    messages
                        .iter()
                        .position(|message| step.id.ends_with(&message.id))
                });
                draw_ended(view, first.unwrap_or(messages.len()));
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
        draw_ended(view, index);
        // A failed answer stays live until your next message follows it.
        let live = !messages[index + 1..]
            .iter()
            .any(|later| later.kind == MessageKind::User);
        let Some(shown) = draw_message(view, talk, message, pending, run, who, providers, live)
        else {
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

/// The index in `messages` of the last message of `run` when it ended
/// without an answer and none of its messages says so.
fn ends_unanswered(messages: &[Message], run: &ChatRun) -> Option<usize> {
    if matches!(run.status, OrbRunStatus::Running | OrbRunStatus::Succeeded) {
        return None;
    }
    let last = run.last_message.as_deref()?;
    let last = messages.iter().position(|message| message.id == last)?;
    let turn = messages[..=last]
        .iter()
        .rposition(|message| message.kind == MessageKind::User)
        .map_or(0, |yours| yours + 1);
    let turn = &messages[turn..=last];
    let says = turn.iter().any(|message| {
        message.kind == MessageKind::Assistant
            && !matches!(
                message.status,
                MessageStatus::InProgress | MessageStatus::Completed
            )
    });
    let answers = turn.last().is_some_and(|message| {
        message.kind == MessageKind::Assistant && !message.content.trim().is_empty()
    });
    (!says && !answers).then_some(last)
}

/// What stands where the answer of a run would, when it ended as `status`
/// without one.
fn ended_line(status: OrbRunStatus, code: Option<&str>) -> Option<String> {
    let lang = locale::lang();
    match status {
        OrbRunStatus::Running | OrbRunStatus::Succeeded => None,
        OrbRunStatus::Failed => Some(failures::past_line(code.or(Some(UNKNOWN)), None)),
        OrbRunStatus::Cancelled => Some(stopped(lang).to_owned()),
        OrbRunStatus::Interrupted => match code? {
            // Another device goes on with it.
            TAKEN_OVER => None,
            PLUGIN_DISABLED => Some(plugin_off(lang).to_owned()),
            _ => Some(cut_off(lang).to_owned()),
        },
    }
}

fn stopped(lang: Lang) -> &'static str {
    lang.pick("Stopped.", "Arrêté.", "Detenido.")
}

fn cut_off(lang: Lang) -> &'static str {
    lang.pick(
        "Noura stopped before this answer finished.",
        "Noura a cessé de fonctionner avant la fin de cette réponse.",
        "Noura se detuvo antes de terminar esta respuesta.",
    )
}

fn plugin_off(lang: Lang) -> &'static str {
    lang.pick(
        "You turned off a plugin this answer used.",
        "Vous avez désactivé une extension utilisée par cette réponse.",
        "Desactivaste un complemento que usó esta respuesta.",
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_message(
    view: &mut View,
    talk: u32,
    message: &Message,
    pending: &[String],
    run: Option<&Run>,
    who: &str,
    providers: &[ai::Provider],
    live: bool,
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
                    view.note(shown, stopped(lang));
                }
                MessageStatus::Interrupted
                    if message.error_code.as_deref() == Some(PLUGIN_DISABLED) =>
                {
                    view.warn(shown, plugin_off(lang));
                }
                MessageStatus::Interrupted => {
                    view.note(shown, cut_off(lang));
                }
                MessageStatus::Failed => {
                    let code = message.error_code.as_deref();
                    let provider =
                        failures::provider_name(code, message.provider.as_deref(), providers);
                    // The answer that just failed tells you what to do next;
                    // an older one in history only says what happened.
                    let line = if live {
                        failures::line(code, provider)
                    } else {
                        failures::past_line(code, provider)
                    };
                    view.warn(shown, &line);
                    if live && code == Some("provider_plan_limit") {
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
        // It's for the model: what it covers stays above.
        MessageKind::ContextSummary => {}
    }
    None
}

/// What the run of the last message you sent says under its messages.
fn run_line(run: &Run, providers: &[ai::Provider]) -> Option<String> {
    let lang = locale::lang();
    // Waiting for you says where it stopped, and has its Continue.
    if waiting(run) {
        return None;
    }
    match run.status {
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
