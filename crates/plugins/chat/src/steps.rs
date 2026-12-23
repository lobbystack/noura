//! The lines between a conversation's messages: what the model thought
//! and the tools it called, rolled into one row that opens on them. Noura
//! groups and words them (`ai::chat_flow`); this only draws them. The
//! Orbs plugin draws its threads with this file too.

use plugin_sdk::{
    ActivityState, View,
    ai::{FlowStep, FlowSteps, Message, MessageKind, MessageStatus, StepState},
    locale::{self, Lang},
};

use crate::sources;

const INSTRUCTIONS_TOOL: &str = "noura__instructions";

/// Draw `steps` as a row of `talk`. One step opens on its own details, and
/// several open on a row for each.
pub(crate) fn draw(view: &mut View, talk: u32, steps: &FlowSteps, messages: &[Message]) {
    let row = view.activity(talk, &steps.id, &steps.words, state(steps.state));
    if let [only] = steps.steps.as_slice() {
        details(view, row, only, messages);
        return;
    }
    for step in &steps.steps {
        let inside = view.activity(row, &step.id, &step.words, state(step.state));
        details(view, inside, step, messages);
    }
}

fn state(state: StepState) -> ActivityState {
    match state {
        StepState::Waiting => ActivityState::Waiting,
        StepState::Running => ActivityState::Running,
        StepState::Done => ActivityState::Done,
        StepState::Failed => ActivityState::Failed,
        StepState::Denied => ActivityState::Denied,
        StepState::Stopped => ActivityState::Stopped,
    }
}

/// What `step` shows once open: the thought, or what the call sent and
/// got back.
fn details(view: &mut View, row: u32, step: &FlowStep, messages: &[Message]) {
    if let Some(thought) = &step.thought {
        view.markdown(row, &format!("{}-text", step.id), thought);
        return;
    }
    let find = |id: &str| messages.iter().find(|message| message.id == id);
    let Some(message) = find(&step.id) else {
        return;
    };
    // An older chat can hold a result whose call is gone.
    let (call, result) = match message.kind {
        MessageKind::ToolResult => (None, Some(message)),
        _ => (Some(message), step.result.as_deref().and_then(find)),
    };
    if message.tool_name.as_deref() == Some(INSTRUCTIONS_TOOL) {
        if let Some(result) = result {
            instructions(view, row, &message.id, &result.content);
        }
        return;
    }
    let denied = step.state == StepState::Denied;
    if let Some(note) = note(call, denied) {
        view.text(row, &format!("{}-status", message.id), note);
    }
    if sources::is_web_call(message) {
        if let Some(shown) = result.and_then(|result| sources::shown_result(&result.content)) {
            web_result(view, row, &message.id, shown);
        }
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

/// Why a call didn't run or finish.
fn note(call: Option<&Message>, denied: bool) -> Option<&'static str> {
    let lang = locale::lang();
    let status = call.map_or(MessageStatus::Completed, |call| call.status);
    match status {
        MessageStatus::Interrupted
            if call.and_then(|call| call.error_code.as_deref()) == Some("plugin-disabled") =>
        {
            Some(lang.pick(
                "You turned off this tool's plugin, so the call didn't run.",
                "Vous avez désactivé l'extension de cet outil, l'appel ne s'est pas exécuté.",
                "Desactivaste el complemento de esta herramienta y la llamada no se ejecutó.",
            ))
        }
        MessageStatus::Interrupted => Some(lang.pick(
            "Noura stopped before this call finished and won't rerun it.",
            "Noura a cessé de fonctionner avant la fin de cet appel et ne le relancera pas.",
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
    }
}

/// What the row's title leaves out about the `AGENTS.md` files a run
/// loaded: the ones cut to fit, and the ones left out.
fn instructions(view: &mut View, row: u32, id: &str, content: &str) {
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
    let cut: Vec<String> = record["loaded"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|file| file["cut"] == true)
        .filter_map(|file| file["path"].as_str().map(shown))
        .collect();
    let dropped: Vec<String> = record["dropped"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|path| path.as_str().map(shown))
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

fn web_result(view: &mut View, row: u32, id: &str, shown: sources::Shown) {
    let lang = locale::lang();
    let id = format!("{id}-web");
    match shown {
        sources::Shown::Sources(sources) if sources.is_empty() => {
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
        sources::Shown::Sources(sources) => {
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
        sources::Shown::Failed(reason) => {
            let text = match lang {
                Lang::En => format!("The web call failed: {reason}"),
                Lang::Fr => format!("L'appel web a échoué : {reason}"),
                Lang::Es => format!("La llamada web falló: {reason}"),
            };
            view.text(row, &id, &text);
        }
        _ => {}
    }
}

/// The sources the web searches found for the answer at `answer`: those
/// since your message or the answer before it.
pub(crate) fn sources_for(messages: &[Message], answer: usize) -> Vec<(String, String)> {
    let start = messages[..answer]
        .iter()
        .rposition(|message| {
            message.kind == MessageKind::User
                || (message.kind == MessageKind::Assistant
                    && message.status == MessageStatus::Completed
                    && !message.content.trim().is_empty())
        })
        .map_or(0, |before| before + 1);
    messages[start..answer]
        .iter()
        .filter(|message| message.kind == MessageKind::ToolResult && sources::is_web_call(message))
        .filter_map(|message| match sources::shown_result(&message.content) {
            Some(sources::Shown::Sources(found)) => Some(found),
            _ => None,
        })
        .flatten()
        .collect()
}
