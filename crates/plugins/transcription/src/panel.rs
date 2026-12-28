//! The properties panel at the top of a Transcription's note: Start, or
//! Stop with the timer while it records, the project and the attendees,
//! then the live Transcript. Without a speech model, a button to get one
//! stands where Start would. After you stop it holds Summarize with the
//! Summary's status, the tasks it created and the project the AI suggests.

use plugin_sdk::{
    Editable, EditableStyle, Event, Icon, Node, NodeKind, Value, View,
    buttons::Icon as ButtonIcon,
    locale::{self, Lang},
    navigation::{self, SettingsSection},
    objects::{self, Object},
    speech::{self, RecordingState},
};

use crate::{
    SummaryStatus, meeting, notes, reason, record, state, summarize, turns, types::TRANSCRIPTION,
};

/// The panel's nodes for the object `id`: none for the plugin's other
/// types, whose notes show only their text.
pub(crate) fn render(id: &str) -> Vec<Node> {
    record::refresh_menu();
    let empty = || View::panel("root", None).into_nodes();
    let Ok(object) = objects::get(id) else {
        return empty();
    };
    if object.object_type != TRANSCRIPTION {
        return empty();
    }
    let mut view = View::panel(
        "root",
        Some(locale::lang().pick("Transcription", "Transcription", "Transcripción")),
    );
    let active = state().active.clone().filter(|active| active.object == id);
    if let Some(active) = active {
        let live = recording(&mut view, &active.recording, active.stopping);
        problem(&mut view, id);
        project_picker(&mut view, &object);
        attendees_field(&mut view, &object);
        // Last, over the note's text, where it grows and then scrolls.
        if let Some(live) = live {
            view.markdown(View::ROOT, "transcript", &live);
        }
        return view.into_nodes();
    }
    let recorded = meeting::transcript_of(&object)
        .is_some_and(|transcript| !turns::lines(&transcript.body).is_empty());
    if !recorded && !has_model() {
        // The button says what's missing, so a start that failed for want
        // of a model has nothing to add, here or once there is one.
        state().problems.remove(id);
        let get = locale::lang().pick(
            "Download speech model",
            "Télécharger un modèle vocal",
            "Descargar modelo de voz",
        );
        view.button(View::ROOT, "get-model", get);
    } else if !recorded {
        let start = locale::lang().pick("Start", "Démarrer", "Iniciar");
        view.button(View::ROOT, "start", start);
        problem(&mut view, id);
    }
    project_picker(&mut view, &object);
    if recorded {
        suggested_project(&mut view, &object);
    }
    attendees_field(&mut view, &object);
    if recorded {
        summary(&mut view, &object);
        problem(&mut view, id);
        tasks(&mut view, &object);
    }
    view.into_nodes()
}

/// Whether a recording has a speech model to use. Noura draws the panel
/// again when that changes.
fn has_model() -> bool {
    speech::models().map_or(true, |models| models.iter().any(|model| model.downloaded))
}

/// Why what you last did here failed.
fn problem(view: &mut View, id: &str) {
    if let Some(problem) = state().problems.get(id) {
        view.text(View::ROOT, "problem", problem);
    }
}

/// Stop with the timer, or that the recording finishes. Returns the live
/// Transcript once it holds anything.
fn recording(view: &mut View, recording: &str, stopping: bool) -> Option<String> {
    let lang = locale::lang();
    let now = speech::read_recording(recording).ok()?;
    if stopping || now.state == RecordingState::Finishing {
        view.text(
            View::ROOT,
            "status",
            lang.pick("Finishing…", "Finalisation…", "Finalizando…"),
        );
    } else {
        view.button(View::ROOT, "stop", lang.pick("Stop", "Arrêter", "Detener"));
        view.text(View::ROOT, "timer", &turns::clock(now.elapsed_ms));
    }
    let mut heard = now.segments.clone();
    heard.extend(now.pending.iter().cloned());
    Some(turns::markdown(&turns::turns(&heard))).filter(|live| !live.is_empty())
}

/// Summarize, and how the Summary went.
fn summary(view: &mut View, object: &Object) {
    let lang = locale::lang();
    view.button(
        View::ROOT,
        "summarize",
        lang.pick("Summarize", "Résumer", "Resumir"),
    );
    let added = lang.pick("Summary added", "Résumé ajouté", "Resumen agregado");
    let status = state().summaries.get(&object.id).cloned();
    match status {
        Some(SummaryStatus::Done { tasks }) => {
            view.text(View::ROOT, "summary-status", added);
            if let Some(problem) = tasks {
                view.text(View::ROOT, "tasks-problem", &problem);
            }
        }
        Some(SummaryStatus::NoProvider) => {
            view.text(
                View::ROOT,
                "summary-status",
                lang.pick(
                    "Add an AI provider to summarize.",
                    "Ajoutez un fournisseur IA pour résumer.",
                    "Agrega un proveedor de IA para resumir.",
                ),
            );
            view.button(
                View::ROOT,
                "ai-settings",
                lang.pick("AI settings", "Réglages IA", "Ajustes de IA"),
            );
        }
        Some(SummaryStatus::Failed(problem)) => {
            let msg = match lang {
                Lang::En => format!("The Summary failed: {problem}"),
                Lang::Fr => format!("Le résumé a échoué : {problem}"),
                Lang::Es => format!("El resumen falló: {problem}"),
            };
            view.text(View::ROOT, "summary-status", &msg);
        }
        None if notes::summary(&object.body).is_some() => {
            view.text(View::ROOT, "summary-status", added);
        }
        None => {}
    }
}

/// The project the AI suggests, beside the picker it fills.
fn suggested_project(view: &mut View, object: &Object) {
    let suggestion = state().suggestions.get(&object.id).cloned();
    if let Some((project, title)) = suggestion
        && meeting::project_of(object).as_deref() != Some(project.as_str())
    {
        let label = match locale::lang() {
            Lang::En => format!("Add to {title}"),
            Lang::Fr => format!("Ajouter à {title}"),
            Lang::Es => format!("Agregar a {title}"),
        };
        view.icon_button(View::ROOT, "use-project", &label, ButtonIcon::Create);
    }
}

/// The tasks whose source is the Transcription.
fn tasks(view: &mut View, object: &Object) {
    let lang = locale::lang();
    let Ok(tasks) = summarize::tasks_of(&object.id) else {
        return;
    };
    if tasks.is_empty() {
        return;
    }
    let label = lang.pick("Tasks", "Tâches", "Tareas");
    view.section_heading(View::ROOT, "tasks-heading", label, None);
    let list = view.list(View::ROOT, "tasks", label);
    view.open_on_click(list);
    for task in &tasks {
        let detail = task.done.then_some(lang.pick("Done", "Terminé", "Hecho"));
        view.item(list, &task.id, &task.title, detail);
    }
    if let Some((folder, _)) = summarize::tasks_outside(&object.path, &tasks) {
        let name = folder.rsplit('/').next().unwrap_or(&folder);
        let label = match lang {
            Lang::En => format!("Move tasks to {name}"),
            Lang::Fr => format!("Déplacer les tâches vers {name}"),
            Lang::Es => format!("Mover tareas a {name}"),
        };
        view.button(View::ROOT, "move-tasks", &label);
    }
}

fn project_picker(view: &mut View, object: &Object) {
    let lang = locale::lang();
    let projects = meeting::projects();
    let none = lang.pick("No project", "Aucun projet", "Sin proyecto");
    let mut choices: Vec<(&str, &str, Option<_>)> = vec![("none", none, None)];
    choices.extend(
        projects
            .iter()
            .map(|(id, title)| (id.as_str(), title.as_str(), None)),
    );
    let current = meeting::project_of(object);
    view.picker(
        View::ROOT,
        "project",
        lang.pick("Project", "Projet", "Proyecto"),
        &choices,
        Some(current.as_deref().unwrap_or("none")),
    );
}

/// Who takes part, as names separated by commas, saved when you leave the
/// line or press Return rather than on each key.
fn attendees_field(view: &mut View, object: &Object) {
    let names: Vec<String> = meeting::properties(object)
        .get("attendees")
        .and_then(serde_json::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_owned)
        .collect();
    let attendees = Editable {
        label: locale::lang()
            .pick("Attendees", "Participants", "Participantes")
            .to_owned(),
        value: names.join(", "),
        style: EditableStyle::Line,
        focus: false,
        icon: Some(Icon::Person),
    };
    view.add(View::ROOT, "attendees", NodeKind::Editable(attendees));
}

/// The names in the attendees line `text`: split at commas and new lines,
/// each on one line, each once whatever its case.
fn attendee_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in text.split([',', '\n']) {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if !name.is_empty()
            && !names
                .iter()
                .any(|known| known.to_lowercase() == name.to_lowercase())
        {
            names.push(name);
        }
    }
    names
}

/// Answer an event in the panel of the Transcription `id`.
pub(crate) fn handle(id: &str, event: Event) {
    let event_node = match &event {
        Event::Pressed(node) => Some(node.clone()),
        _ => None,
    };
    let outcome: Result<(), String> = match event {
        Event::Pressed(node) => match node.as_str() {
            "start" => record::start(id),
            "stop" => record::stop(),
            "get-model" => {
                navigation::open_settings(SettingsSection::Speech).map_err(|error| reason(&error))
            }
            "summarize" => {
                let status = summarize::run(id);
                state().summaries.insert(id.to_owned(), status);
                Ok(())
            }
            "use-project" => {
                let suggestion = state().suggestions.get(id).cloned();
                match suggestion {
                    Some((project, _)) => meeting::set_project(id, Some(&project))
                        .map(|()| {
                            state().suggestions.remove(id);
                        })
                        .map_err(|error| {
                            let why = reason(&error);
                            match locale::lang() {
                                Lang::En => format!("Noura couldn't set the project: {why}"),
                                Lang::Fr => format!("Noura n'a pas pu définir le projet : {why}"),
                                Lang::Es => format!("Noura no pudo asignar el proyecto: {why}"),
                            }
                        }),
                    None => Ok(()),
                }
            }
            "move-tasks" => summarize::move_tasks(id),
            "ai-settings" => {
                navigation::open_settings(SettingsSection::Ai).map_err(|error| reason(&error))
            }
            _ => Ok(()),
        },
        Event::Changed(field) if field.node == "project" => {
            let project = match &field.value {
                Value::Choice(Some(choice)) if choice != "none" => Some(choice.clone()),
                _ => None,
            };
            meeting::set_project(id, project.as_deref()).map_err(|error| {
                let why = reason(&error);
                match locale::lang() {
                    Lang::En => format!("Noura couldn't set the project: {why}"),
                    Lang::Fr => format!("Noura n'a pas pu définir le projet : {why}"),
                    Lang::Es => format!("Noura no pudo asignar el proyecto: {why}"),
                }
            })
        }
        Event::Changed(field) if field.node == "attendees" => {
            let names = match &field.value {
                Value::Text(text) => attendee_names(text),
                _ => Vec::new(),
            };
            meeting::set(id, serde_json::json!({ "attendees": names }))
                .map(|_| ())
                .map_err(|error| {
                    let why = reason(&error);
                    match locale::lang() {
                        Lang::En => format!("Noura couldn't save the attendees: {why}"),
                        Lang::Fr => {
                            format!("Noura n'a pas pu enregistrer les participants : {why}")
                        }
                        Lang::Es => format!("Noura no pudo guardar los participantes: {why}"),
                    }
                })
        }
        Event::Activated(target) if target.node == "tasks" => {
            navigation::open_object(&target.item, navigation::Placement::NewTab)
                .map_err(|error| reason(&error))
        }
        _ => Ok(()),
    };
    let mut state = state();
    match outcome {
        // Start and Stop keep the problem a recording that ended left;
        // a recording that starts clears it.
        Ok(()) if matches!(&event_node, Some(node) if node == "start" || node == "stop") => {}
        Ok(()) => {
            state.problems.remove(id);
        }
        Err(problem) => {
            state.problems.insert(id.to_owned(), problem);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::attendee_names;

    #[test]
    fn attendees_split_at_commas_and_lines_and_show_once() {
        assert_eq!(
            attendee_names(" Alice ,Bob\n  Grace   Hopper,, alice "),
            ["Alice", "Bob", "Grace Hopper"]
        );
    }
}
