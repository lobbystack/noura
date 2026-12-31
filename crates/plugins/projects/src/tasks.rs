//! A project's tasks, which Projects reads and changes only through the
//! Tasks plugin's commands. It never writes a task file itself: the host
//! refuses Projects any write to an object of another plugin's type.

use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};

use plugin_sdk::{Error, command_calls, locale, workspace};
use serde_json::{Map, Value, json};

/// The plugin whose commands Projects calls.
const TASKS: &str = "tasks";

/// Each task status's value and the name people see, in the order the
/// board's columns show them: the statuses the Tasks plugin declares.
pub(crate) const STATUSES: [(&str, &str); 4] = [
    ("todo", "To do"),
    ("in-progress", "In progress"),
    ("done", "Done"),
    ("cancelled", "Cancelled"),
];

/// A task, as the Tasks plugin's `list` answers with it.
#[derive(Debug, Clone)]
pub(crate) struct Task {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) revision: String,
    pub(crate) status: String,
    pub(crate) priority: String,
    /// Where the board puts the task among its column's cards: its board
    /// order key, or its stable ID when its file holds none.
    pub(crate) order: String,
    pub(crate) properties: Map<String, Value>,
    /// The stable ID of the project the task's `project` link leads to,
    /// as Tasks answers.
    pub(crate) project: Option<String>,
}

impl Task {
    /// What the task's card and its menu call it: its stable ID, and for one
    /// that repeats the date it stands at, as Tasks names its rows. A move of
    /// a card some window still shows at a date already done then moves
    /// nothing.
    pub(crate) fn card(&self) -> String {
        let text = |key: &str| self.properties.get(key).and_then(Value::as_str);
        match (text("repeat"), text("due")) {
            (Some(_), Some(due)) if !matches!(&*self.status, "done" | "cancelled") => {
                format!("{}@{due}", self.id)
            }
            _ => self.id.clone(),
        }
    }

    fn of(value: &Value) -> Option<Self> {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        let properties = value
            .get("properties")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let property = |key: &str| {
            properties
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        let id = text("id")?;
        Some(Self {
            title: text("title").unwrap_or_else(|| id.clone()),
            revision: text("revision")?,
            status: property("status").unwrap_or_else(|| "todo".to_owned()),
            priority: property("priority").unwrap_or_else(|| "medium".to_owned()),
            order: property("kanban_order").unwrap_or_else(|| id.clone()),
            properties,
            project: text("project_id"),
            id,
        })
    }
}

/// The stable ID of the task a [`Task::card`] stands for.
pub(crate) fn of_card(card: &str) -> &str {
    card.split_once('@').map_or(card, |(id, _)| id)
}

/// Why a call to Tasks didn't do what Projects asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The Tasks plugin is off.
    Off,
    /// The task's file no longer holds the revision Projects read, so
    /// nothing was written.
    Changed,
    /// Anything else, in words.
    Other(String),
}

/// Run the Tasks command `command` with `input`.
fn call(command: &str, input: &Value) -> Result<Value, Refused> {
    match command_calls::call(TASKS, command, &input.to_string()) {
        Ok(answer) => Ok(serde_json::from_str(&answer).unwrap_or(Value::Null)),
        Err(Error::TargetUnavailable(_)) => Err(Refused::Off),
        Err(Error::Failed(answer)) => {
            let answer: Value = serde_json::from_str(&answer).unwrap_or(Value::Null);
            if answer["code"] == "revision_conflict" {
                return Err(Refused::Changed);
            }
            let message = answer["message"]
                .as_str()
                .unwrap_or_else(|| {
                    locale::lang().pick(
                        "Tasks couldn't finish the change.",
                        "Tâches n'a pas pu terminer la modification.",
                        "Tareas no pudo completar el cambio.",
                    )
                })
                .to_owned();
            Err(Refused::Other(message))
        }
        Err(Error::Busy(_)) => Err(Refused::Other(
            locale::lang()
                .pick(
                    "Tasks is busy. Try again in a moment.",
                    "Tâches est occupé. Réessayez dans un instant.",
                    "Tareas está ocupado. Inténtalo en un momento.",
                )
                .to_owned(),
        )),
        Err(Error::CapabilityNotDeclared(_) | Error::TargetNotDeclared(_)) => Err(Refused::Other(
            locale::lang()
                .pick(
                    "Projects isn't allowed to use the Tasks commands.",
                    "Projets n'est pas autorisé à utiliser les commandes de Tâches.",
                    "Proyectos no tiene permiso para usar los comandos de Tareas.",
                )
                .to_owned(),
        )),
        Err(_) => Err(Refused::Other(
            locale::lang()
                .pick(
                    "Tasks couldn't finish the change.",
                    "Tâches n'a pas pu terminer la modification.",
                    "Tareas no pudo completar el cambio.",
                )
                .to_owned(),
        )),
    }
}

/// The tasks as Tasks listed them last, and the workspace's revision then.
static KEPT: Mutex<Option<(u64, Arc<Vec<Task>>)>> = Mutex::new(None);

/// Every task, each stable ID once, as Tasks first lists it: two cards with
/// one node ID would stop the board from drawing. Asks Tasks only when a
/// file changed since it last did, or when Noura can't tell.
pub(crate) fn list() -> Result<Arc<Vec<Task>>, Refused> {
    // Before the call, so a change that lands meanwhile asks again.
    let revision = workspace::revision();
    let mut kept = KEPT.lock().unwrap_or_else(|error| error.into_inner());
    if let (Some(revision), Some((listed_at, tasks))) = (revision, &*kept)
        && *listed_at == revision
    {
        return Ok(tasks.clone());
    }
    // Let the old copy go first, so memory never holds both.
    *kept = None;
    let tasks = Arc::new(list_again()?);
    if let Some(revision) = revision {
        *kept = Some((revision, tasks.clone()));
    }
    Ok(tasks)
}

/// The tasks of the project with the stable ID `project`.
pub(crate) fn of_project(project: &str) -> Result<Vec<Task>, Refused> {
    Ok(list()?
        .iter()
        .filter(|task| task.project.as_deref() == Some(project))
        .cloned()
        .collect())
}

/// Every task, as Tasks lists them now.
fn list_again() -> Result<Vec<Task>, Refused> {
    let answer = call("list", &json!({}))?;
    let mut seen = BTreeSet::new();
    Ok(answer["tasks"]
        .as_array()
        .map(|tasks| {
            tasks
                .iter()
                .filter_map(Task::of)
                .filter(|task| seen.insert(task.id.clone()))
                .collect()
        })
        .unwrap_or_default())
}

/// Create a task titled `title` with `properties`.
pub(crate) fn create(title: &str, properties: Value) -> Result<(), Refused> {
    call(
        "create",
        &json!({ "title": title, "properties": properties }),
    )
    .map(|_| ())
}

/// Set `properties` of the task `id`, whose file the board read at
/// `revision`.
pub(crate) fn update(id: &str, revision: &str, properties: Value) -> Result<(), Refused> {
    call(
        "update",
        &json!({ "id": id, "expected_revision": revision, "properties": properties }),
    )
    .map(|_| ())
}

/// The name people see for a task status.
pub(crate) fn status_label(value: &str) -> String {
    let lang = locale::lang();
    match value {
        "todo" => lang.pick("To do", "À faire", "Por hacer").to_owned(),
        "in-progress" => lang.pick("In progress", "En cours", "En curso").to_owned(),
        "done" => lang.pick("Done", "Terminé", "Hecho").to_owned(),
        "cancelled" => lang.pick("Cancelled", "Annulé", "Cancelado").to_owned(),
        other => other.to_owned(),
    }
}
