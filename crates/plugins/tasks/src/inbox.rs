//! The Due today section Tasks adds to the Inbox: how many tasks not
//! marked done are due by the end of today, overdue included, and the
//! first six of them in the Tasks list order. One click opens a task, its
//! checkbox completes it against the revision the section drew, All tasks
//! opens the Tasks page, and a field adds a task due on this device's
//! date.

use plugin_sdk::{
    Event, Icon, InboxSection, Node, Value, View,
    locale::{self, Lang},
    navigation::{self, Placement},
    objects::{self, NewObject},
};
use serde_json::json;

use crate::{
    PAGE, cache, reason,
    repeat::Ask,
    state,
    task::{self, TASK},
    views::{self, Choice, Now},
};

/// The section's ID.
pub(crate) const SECTION: &str = "due-today";

/// The most tasks the section shows.
const MOST_SHOWN: usize = 6;

/// The list of tasks due.
const LIST: &str = "due";

/// The button that opens the Tasks page.
const ALL_TASKS: &str = "all-tasks";

/// The form that adds a task due today.
const ADD: &str = "add-today";

pub(crate) fn sections() -> Vec<InboxSection> {
    let lang = locale::lang();
    vec![InboxSection {
        id: SECTION.into(),
        title: lang
            .pick("Due today", "Pour aujourd'hui", "Para hoy")
            .into(),
    }]
}

/// The section: the count and the tasks due by tonight, or a line that
/// says nothing is due.
pub(crate) fn render() -> Vec<Node> {
    let lang = locale::lang();
    let title = lang.pick("Due today", "Pour aujourd'hui", "Para hoy");
    let now = Now::read();
    let mut view = View::panel("due-today", Some(title));
    let read = cache::read();
    let all = match &read.tasks {
        Ok(tasks) => tasks,
        Err(error) => {
            let why = reason(error);
            let msg = match lang {
                Lang::En => format!("Noura couldn't list the tasks: {why}"),
                Lang::Fr => format!("Noura n'a pas pu lister les tâches : {why}"),
                Lang::Es => format!("Noura no pudo listar las tareas: {why}"),
            };
            view.text(View::ROOT, "problem", &msg);
            return view.into_nodes();
        }
    };
    let mut due: Vec<_> = all
        .iter()
        .filter(|task| views::holds(&Choice::Today, task, &now, ""))
        .collect();
    views::order(&mut due, &now);
    let shown = &due[..due.len().min(MOST_SHOWN)];
    let mut state = state();
    state.due_listed = shown
        .iter()
        .map(|task| (task.id.clone(), task.revision.clone()))
        .collect();
    if let Some(notice) = &state.due_notice {
        view.text(View::ROOT, "due-notice", notice);
    }
    drop(state);
    let state = self::state();
    let form = view.form(
        View::ROOT,
        ADD,
        lang.pick(
            "Add a task for today",
            "Ajouter une tâche pour aujourd'hui",
            "Agregar una tarea para hoy",
        ),
        lang.pick("Add", "Ajouter", "Agregar"),
    );
    // Each task added starts a new field, so the field you typed in
    // clears; one that failed keeps what you typed.
    let input = format!("today-name-{}", state.added);
    view.input(
        form,
        &input,
        lang.pick(
            "Add a task for today\u{2026}",
            "Ajouter une tâche pour aujourd'hui\u{2026}",
            "Agregar una tarea para hoy\u{2026}",
        ),
        Value::Text(String::new()),
    );
    view.require(form, &input);
    if let Some(problem) = &state.add_problem {
        view.text(View::ROOT, "add-problem", problem);
    }
    drop(state);
    let heading = view.section_heading(View::ROOT, "due-heading", title, Some(Icon::Done));
    view.button(
        heading,
        ALL_TASKS,
        lang.pick("All tasks", "Toutes les tâches", "Todas las tareas"),
    );
    let card = view.add_panel(View::ROOT, "due-card", None);
    if due.is_empty() {
        view.text(
            card,
            "nothing-due",
            lang.pick(
                "Nothing due today.",
                "Rien pour aujourd'hui.",
                "Nada para hoy.",
            ),
        );
    } else {
        view.text(card, "due-count", &count(due.len()));
        let list = view.list(card, LIST, title);
        view.open_on_click(list);
        for &task in shown {
            let due = task.due.map(|due| views::due_label(due, &now));
            let item = view.checkbox_item(list, &task.row(), &task.title, due.as_deref(), false);
            if views::overdue(task, &now) {
                view.warn(item, lang.pick("Overdue", "En retard", "Atrasada"));
            }
        }
    }
    view.into_nodes()
}

/// Something you did in the section.
pub(crate) fn handle(event: Event) {
    let lang = locale::lang();
    match event {
        Event::Activated(target) if target.node == LIST => {
            if let Err(error) =
                navigation::open_object(task::of_row(&target.item), Placement::Preview)
            {
                let why = reason(&error);
                state().due_notice = Some(match lang {
                    Lang::En => format!("Couldn't open the task: {why}"),
                    Lang::Fr => format!("Impossible d'ouvrir la tâche : {why}"),
                    Lang::Es => format!("No se pudo abrir la tarea: {why}"),
                });
            }
        }
        Event::Pressed(node) if node == ALL_TASKS => {
            if let Err(error) = navigation::open_page(PAGE) {
                let why = reason(&error);
                state().due_notice = Some(match lang {
                    Lang::En => format!("Couldn't open Tasks: {why}"),
                    Lang::Fr => format!("Impossible d'ouvrir Tâches : {why}"),
                    Lang::Es => format!("No se pudo abrir Tareas: {why}"),
                });
            }
        }
        Event::Submitted(submission) if submission.node == ADD => {
            let name = submission
                .fields
                .iter()
                .find_map(|field| match &field.value {
                    Value::Text(text) => Some(text.trim().to_owned()),
                    _ => None,
                });
            if let Some(name) = name.filter(|name| !name.is_empty()) {
                add(&name);
            }
        }
        Event::Checked(check) if check.node == LIST => {
            let id = task::of_row(&check.item);
            let Some(revision) = state().due_listed.get(id).cloned() else {
                return;
            };
            let status = if check.checked { "done" } else { "todo" };
            let notice = crate::ask(&check.item, &revision, Ask::Status(status));
            state().due_notice = notice;
        }
        _ => {}
    }
}

/// Create a task named `name` due on this device's date today. A create
/// that failed says why and keeps the field as you left it.
fn add(name: &str) {
    let today = Now::read().today;
    let created = objects::create(&NewObject {
        object_type: TASK.to_owned(),
        title: name.to_owned(),
        path: crate::settings::default_task_path(name),
        body: String::new(),
        properties: json!({ "due": today.to_string() }).to_string(),
    });
    let mut state = state();
    match created {
        Ok(_) => {
            state.added += 1;
            state.add_problem = None;
        }
        Err(error) => {
            let why = reason(&error);
            state.add_problem = Some(match locale::lang() {
                Lang::En => format!("Couldn't add \u{201c}{name}\u{201d}. {why}"),
                Lang::Fr => format!("Impossible d'ajouter «\u{a0}{name}\u{a0}». {why}"),
                Lang::Es => format!("No se pudo agregar «{name}». {why}"),
            });
        }
    }
}

/// "1 task" or "7 tasks".
fn count(tasks: usize) -> String {
    let lang = locale::lang();
    if tasks == 1 {
        lang.pick("1 task", "1 tâche", "1 tarea").to_owned()
    } else {
        match lang {
            Lang::En => format!("{tasks} tasks"),
            Lang::Fr => format!("{tasks} tâches"),
            Lang::Es => format!("{tasks} tareas"),
        }
    }
}
