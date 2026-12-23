//! The properties panel beside a Transcription: Start and Stop, the
//! timer, the project picker, the attendees and the live Transcript while
//! it records;
//! after you stop, the Summary's status with Summarize, the tasks it
//! created and the project the AI suggests.

use plugin_sdk::{
    Event, Node, Submission, Value, View,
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
/// types, so their body takes the editor's width.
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
    match active {
        Some(active) => recording(&mut view, &active.recording, active.stopping),
        None => stopped(&mut view, &object),
    }
    project_picker(&mut view, &object);
    attendees_field(&mut view, &object);
    if let Some(problem) = state().problems.get(id) {
        view.text(View::ROOT, "problem", problem);
    }
    view.into_nodes()
}

/// Stop, the timer and the live Transcript.
fn recording(view: &mut View, recording: &str, stopping: bool) {
    let lang = locale::lang();
    let Ok(now) = speech::read_recording(recording) else {
        return;
    };
    if stopping || now.state == RecordingState::Finishing {
        view.text(
            View::ROOT,
            "status",
            lang.pick("Finishing…", "Finalisation…", "Finalizando…"),
        );
    } else {
        view.button(View::ROOT, "stop", lang.pick("Stop", "Arrêter", "Detener"));
    }
    view.text(View::ROOT, "timer", &turns::clock(now.elapsed_ms));
    let mut heard = now.segments.clone();
    heard.extend(now.pending.iter().cloned());
    let live = turns::markdown(&turns::turns(&heard));
    if !live.is_empty() {
        view.section_heading(
            View::ROOT,
            "transcript-heading",
            lang.pick("Transcript", "Transcription", "Transcripción"),
            None,
        );
        view.markdown(View::ROOT, "transcript", &live);
    }
}

/// Start before anything is recorded; afterwards the Summary, its tasks
/// and the suggested project.
fn stopped(view: &mut View, object: &Object) {
    let lang = locale::lang();
    let transcript = meeting::transcript_of(object);
    let recorded = transcript
        .as_ref()
        .is_some_and(|transcript| !turns::lines(&transcript.body).is_empty());
    if !recorded {
        view.button(
            View::ROOT,
            "start",
            lang.pick("Start", "Démarrer", "Iniciar"),
        );
        return;
    }
    let heading = view.section_heading(
        View::ROOT,
        "summary-heading",
        lang.pick("Summary", "Résumé", "Resumen"),
        None,
    );
    view.button(
        heading,
        "summarize",
        lang.pick("Summarize", "Résumer", "Resumir"),
    );
    let status = state().summaries.get(&object.id).cloned();
    match status {
        Some(SummaryStatus::Done { tasks }) => {
            view.text(
                View::ROOT,
                "summary-status",
                lang.pick("Summary added", "Résumé ajouté", "Resumen agregado"),
            );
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
            view.text(
                View::ROOT,
                "summary-status",
                lang.pick("Summary added", "Résumé ajouté", "Resumen agregado"),
            );
        }
        None => {}
    }
    let suggestion = state().suggestions.get(&object.id).cloned();
    if let Some((project, title)) = suggestion
        && meeting::project_of(object).as_deref() != Some(project.as_str())
    {
        let label = match lang {
            Lang::En => format!("Add to {title}"),
            Lang::Fr => format!("Ajouter à {title}"),
            Lang::Es => format!("Agregar a {title}"),
        };
        view.icon_button(View::ROOT, "use-project", &label, ButtonIcon::Create);
    }
    if let Ok(tasks) = summarize::tasks_of(&object.id)
        && !tasks.is_empty()
    {
        let tasks_label = lang.pick("Tasks", "Tâches", "Tareas");
        view.section_heading(View::ROOT, "tasks-heading", tasks_label, None);
        let list = view.list(View::ROOT, "tasks", tasks_label);
        view.open_on_click(list);
        for task in &tasks {
            let detail = task.done.then_some(lang.pick("Done", "Terminé", "Hecho"));
            view.item(list, &task.id, &task.title, detail);
        }
    }
}

fn project_picker(view: &mut View, object: &Object) {
    let lang = locale::lang();
    let projects = meeting::projects();
    let mut choices: Vec<(&str, &str)> = vec![("none", lang.pick("None", "Aucun", "Ninguno"))];
    choices.extend(
        projects
            .iter()
            .map(|(id, title)| (id.as_str(), title.as_str())),
    );
    let current = meeting::project_of(object);
    view.choice_input(
        View::ROOT,
        "project",
        lang.pick("Project", "Projet", "Proyecto"),
        &choices,
        Some(current.as_deref().unwrap_or("none")),
    );
}

/// The form that names who takes part.
const ATTENDEES_FORM: &str = "attendees-form";

/// Who takes part, as names separated by commas, saved when you press
/// Save or Enter rather than on each key.
fn attendees_field(view: &mut View, object: &Object) {
    let lang = locale::lang();
    let names: Vec<String> = meeting::properties(object)
        .get("attendees")
        .and_then(serde_json::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_owned)
        .collect();
    let label = lang.pick("Attendees", "Participants", "Participantes");
    let form = view.form(
        View::ROOT,
        ATTENDEES_FORM,
        label,
        lang.pick("Save", "Enregistrer", "Guardar"),
    );
    view.input(form, "attendees", label, Value::Text(names.join(", ")));
}

/// The names a submission of the attendees form holds: split at commas
/// and new lines, each on one line, each once whatever its case.
pub(crate) fn attendee_names(submission: &Submission) -> Vec<String> {
    let text = submission
        .fields
        .iter()
        .find_map(|field| match &field.value {
            Value::Text(text) | Value::Multiline(text) => Some(text.as_str()),
            _ => None,
        })
        .unwrap_or_default();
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
        Event::Submitted(submission) if submission.node == ATTENDEES_FORM => meeting::set(
            id,
            serde_json::json!({ "attendees": attendee_names(&submission) }),
        )
        .map(|_| ())
        .map_err(|error| {
            let why = reason(&error);
            match locale::lang() {
                Lang::En => format!("Noura couldn't save the attendees: {why}"),
                Lang::Fr => format!("Noura n'a pas pu enregistrer les participants : {why}"),
                Lang::Es => format!("Noura no pudo guardar los participantes: {why}"),
            }
        }),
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
    use plugin_sdk::{Field, Submission, Value};

    use super::attendee_names;

    #[test]
    fn attendees_split_at_commas_and_lines_and_show_once() {
        let submission = Submission {
            node: "attendees-form".into(),
            fields: vec![Field {
                node: "attendees".into(),
                value: Value::Text(" Alice ,Bob\n  Grace   Hopper,, alice ".into()),
            }],
        };
        assert_eq!(
            attendee_names(&submission),
            ["Alice", "Bob", "Grace Hopper"]
        );
    }
}
