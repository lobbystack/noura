//! The selected task in the Tasks page's right pane, edited in place: its
//! due date, status and priority in a row, its title, its description,
//! its subtasks, its project and its assignee. Each change writes the task's file
//! against the revision the pane drew, so an edit made elsewhere since
//! isn't overwritten.
//!
//! Subtasks are the checklist that ends the task's body ([`crate::body`]),
//! so the file reads the same without Noura.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use jiff::civil::{Date, Time};
use plugin_sdk::{
    Color, Editable, EditableStyle, Error, Event, Icon, NodeKind, Value, View,
    buttons::Icon as ButtonIcon,
    controls::{self as ui_controls, ChipIcon},
    locale::{self, Lang},
    navigation::{self, Placement},
    objects::{self, Changes, Object},
};
use repeats::{
    reminder::{self, Kind as ReminderKind, Reminder},
    when::When,
};
use serde_json::{Value as Json, json};

use crate::{
    State,
    body::{Body, Subtask},
    links, menus, reason,
    repeat::{self, Ask},
    repeating::{self, Change, Repeating},
    settings, state,
    task::{self, PRIORITIES, STATUSES, Task},
};

/// What the pane's node IDs start with, apart from the page's own.
pub(crate) const PREFIX: &str = "selected-";

/// The subtasks' list, without the prefix.
const SUBTASKS: &str = "subtasks";

/// What the ID of the name field a subtask shows while you rename it
/// starts with.
const SUBTASK_NAME: &str = "subtask-name:";

/// The color of each priority's flag.
const FLAGS: [(&str, Color); 4] = [
    ("low", Color::Blue),
    ("medium", Color::Yellow),
    ("high", Color::Orange),
    ("urgent", Color::Red),
];

pub(crate) fn node(name: &str) -> String {
    format!("{PREFIX}{name}")
}

/// The ID of the field `name` you type in for the task `id`. It names the
/// task, so your text goes to the task you typed it in, whichever one the
/// pane shows by the time the text arrives.
pub(crate) fn field(name: &str, id: &str) -> String {
    format!("{PREFIX}{name}:{id}")
}

/// The ID of the field that renames the subtask at `index` of the task
/// `id`, which reads `text`. It names both, so the name never goes to
/// another subtask.
fn subtask_field(id: &str, index: usize, text: &str) -> String {
    let mut hash = DefaultHasher::new();
    text.hash(&mut hash);
    format!("{SUBTASK_NAME}{index}:{:016x}:{id}", hash.finish())
}

/// Draw the task `id` under `pane`, giving its title the keyboard when
/// `focus` is set.
pub(crate) fn render(
    view: &mut View,
    pane: u32,
    id: &str,
    projects: &[(String, String)],
    root: &str,
    lists: &[String],
    state: &mut State,
) {
    let lang = locale::lang();
    let object = match objects::get(id) {
        Ok(object) => object,
        Err(error) => {
            let why = reason(&error);
            let msg = match lang {
                Lang::En => format!("Noura couldn't read the task: {why}"),
                Lang::Fr => format!("Noura n'a pas pu lire la tâche : {why}"),
                Lang::Es => format!("Noura no pudo leer la tarea: {why}"),
            };
            view.text(pane, &node("problem"), &msg);
            return;
        }
    };
    let task = Task::of(&object);
    state.panels.insert(task.id.clone(), task.revision.clone());

    // Unified Schedule chip (Date + Time + Reminder + Repeat popover),
    // status and priority share the top row, with More at its end.
    let now = crate::views::Now::read();
    let properties = repeat::properties(&object);
    let raw_due = properties.get("due").and_then(Json::as_str);
    let raw_zone = properties.get("time_zone").and_then(Json::as_str);
    let raw_reminder = properties.get("reminder").and_then(Json::as_str);
    let due_when = raw_due.and_then(|value| When::parse(value, raw_zone, &now.zone));
    let due_day = due_when.as_ref().map(|when| when.day().to_string());
    let due_node = node("due");
    view.date_picker(
        pane,
        &due_node,
        lang.pick("Due date", "Échéance", "Fecha límite"),
        due_day.as_deref(),
    );
    let repeating = Repeating::read(&object);
    if let Some(when) = &due_when {
        let time_detail = match when {
            When::At(at) => {
                let local = at.with_time_zone(now.zone.clone());
                Some(locale::time(local.hour(), local.minute()))
            }
            When::Day(_) => None,
        };
        let active_reminder = Reminder::resolve(raw_reminder, ReminderKind::Task, when);
        let mut marks = Vec::new();
        if repeating.is_repeating() {
            marks.push(ChipIcon::Repeat);
        }
        if active_reminder != Reminder::None {
            marks.push(ChipIcon::Reminder);
        }
        if time_detail.is_some() || !marks.is_empty() {
            ui_controls::set_chip(&due_node, None, time_detail.as_deref(), &marks);
        }
        // TickTick-style Time, Reminder, and Repeat rows embedded inside the
        // Date & Repeat popover (no card box in the details pane).
        let extras_id = node("schedule-extras");
        let extras = view.add(pane, &extras_id, NodeKind::Panel(None));
        ui_controls::attach_popover(&due_node, &extras_id);

        time_picker(view, extras, when, &now.zone, lang);
        reminder::picker(view, extras, &node(reminder::PICKER), active_reminder, when);
        repeating.picker(view, extras, &task.id);
        if repeating.unreadable() {
            view.text(
                extras,
                &node("repeat-problem-popover"),
                &crate::invalid("repeat", lang),
            );
        }
        if state.repeat_rows || repeating.wordless() {
            repeating.rows(view, extras, &task.id);
        }
    }
    let statuses: Vec<(&str, &str, Option<Color>)> = STATUSES
        .iter()
        .map(|(id, _)| (*id, task::status_label(id, lang), None))
        .collect();
    // A repeating task's names its date, as its row does.
    let status_node = match task.stands {
        Some(_) => field("status", &task.row()),
        None => node("status"),
    };
    view.picker(
        pane,
        &status_node,
        lang.pick("Status", "Statut", "Estado"),
        &statuses,
        STATUSES
            .iter()
            .any(|(id, _)| *id == task.status)
            .then_some(task.status.as_str()),
    );
    let priorities: Vec<(&str, &str, Option<Color>)> = PRIORITIES
        .iter()
        .map(|(id, _)| {
            let flag = FLAGS.iter().find(|(flag, _)| flag == id).map(|(_, c)| *c);
            (*id, task::priority_label(id, lang), flag)
        })
        .collect();
    view.picker(
        pane,
        &node("priority"),
        lang.pick("Priority", "Priorité", "Prioridad"),
        &priorities,
        PRIORITIES
            .iter()
            .any(|(id, _)| *id == task.priority)
            .then_some(task.priority.as_str()),
    );
    let more = view.icon_button(
        pane,
        &node("more"),
        lang.pick("More", "Plus", "Más"),
        ButtonIcon::More,
    );
    let menu = view.menu(
        more,
        &node("more-menu"),
        lang.pick(
            "Task actions",
            "Actions sur la tâche",
            "Acciones de la tarea",
        ),
    );
    view.menu_item(
        menu,
        &node("open"),
        lang.pick(
            "Open in editor",
            "Ouvrir dans l'éditeur",
            "Abrir en el editor",
        ),
        true,
    );
    if task.stands.is_some() {
        view.menu_item(
            menu,
            &field("skip", &task.row()),
            menus::skip_label(lang),
            true,
        );
    }
    view.menu_item(
        menu,
        &node("trash"),
        lang.pick(
            "Move to Trash",
            "Mettre à la corbeille",
            "Mover a la papelera",
        ),
        true,
    );

    let problem = object.problem.as_ref();
    let problem_row = problem.map_or(ProblemRow::Bottom, |problem| {
        ProblemRow::of(&problem.property)
    });
    let show_problem = |view: &mut View| {
        if let Some(problem) = problem {
            let msg = crate::invalid(&problem.property, lang);
            view.text(pane, &node("schema-problem"), &msg);
        }
    };
    if problem_row == ProblemRow::Top {
        show_problem(view);
    }
    if repeating.unreadable() {
        view.text(
            pane,
            &node("repeat-problem"),
            &crate::invalid("repeat", lang),
        );
    }
    if let Some(notice) = state.panel_notices.get(&task.id) {
        view.text(pane, &node("notice"), notice);
    }
    let focus = state.focus_title.as_deref() == Some(task.id.as_str());
    view.editable(
        pane,
        &field("title", &task.id),
        lang.pick("Title", "Titre", "Título"),
        &task.title,
        EditableStyle::Title,
        focus,
    );
    let body = Body::parse(&object.body);
    view.editable(
        pane,
        &field("description", &task.id),
        lang.pick("Description", "Description", "Descripción"),
        body.description(),
        EditableStyle::Body,
        false,
    );
    let _ = plugin_sdk::navigation::links_from(&field("description", &task.id), &task.path);
    if !body.subtasks.is_empty() {
        let list = view.list(
            pane,
            &node(SUBTASKS),
            lang.pick("Subtasks", "Sous-tâches", "Subtareas"),
        );
        for (index, subtask) in body.subtasks.iter().enumerate() {
            let item = view.checkbox_item(
                list,
                &format!("subtask-{index}"),
                &subtask.text,
                None,
                subtask.done,
            );
            if state.renaming_subtask == Some(index) {
                view.name_field(
                    item,
                    &subtask_field(&task.id, index, &subtask.text),
                    lang.pick("Subtask", "Sous-tâche", "Subtarea"),
                    &subtask.text,
                );
            } else {
                let actions = match lang {
                    Lang::En => format!("Actions for {}", subtask.text),
                    Lang::Fr => format!("Actions pour {}", subtask.text),
                    Lang::Es => format!("Acciones para {}", subtask.text),
                };
                let menu = view.menu(item, &format!("subtask-menu-{index}"), &actions);
                view.menu_item(
                    menu,
                    &format!("subtask-rename:{index}"),
                    lang.pick("Rename\u{2026}", "Renommer\u{2026}", "Renombrar\u{2026}"),
                    true,
                );
                view.menu_item(
                    menu,
                    &format!("subtask-delete:{index}"),
                    lang.pick("Delete", "Supprimer", "Eliminar"),
                    true,
                );
            }
        }
    }
    view.editable(
        pane,
        &field("add-subtask", &task.id),
        lang.pick("Add subtask", "Ajouter une sous-tâche", "Agregar subtarea"),
        "",
        EditableStyle::Add,
        false,
    );

    list_picker(view, pane, &task, root, lists);
    project_picker(view, pane, &task, projects);
    if problem_row == ProblemRow::Middle {
        show_problem(view);
    }
    // Who does the task, after a person as the due date sits after a
    // calendar.
    let assignee = Editable {
        label: lang
            .pick("Assignee", "Responsable", "Responsable")
            .to_owned(),
        value: task.assignee.clone().unwrap_or_default(),
        style: EditableStyle::Line,
        focus: false,
        icon: Some(Icon::Person),
    };
    view.add(
        pane,
        &field("assignee", &task.id),
        NodeKind::Editable(assignee),
    );

    if problem_row == ProblemRow::Bottom {
        show_problem(view);
    }
    repeating.past(view, pane, state.past_shown);
}

/// The row of a task's details that shows its problem: the one under the
/// control to fix it with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ProblemRow {
    /// Due date, status and priority.
    Top,
    /// List and project.
    Middle,
    /// Assignee, and what no control shows.
    Bottom,
}

impl ProblemRow {
    fn of(property: &str) -> Self {
        match property {
            "due" | "status" | "priority" => Self::Top,
            "project" => Self::Middle,
            _ => Self::Bottom,
        }
    }
}

/// The subfolder list the task belongs to, as a picker.
fn list_picker(view: &mut View, pane: u32, task: &Task, root: &str, lists: &[String]) {
    let lang = locale::lang();
    let current = settings::list_of_path(&task.path, root);
    let mut options: Vec<(String, String)> = vec![(
        "none".to_owned(),
        lang.pick("No list", "Aucune liste", "Sin lista").to_owned(),
    )];
    for list in lists {
        options.push((format!("is:{list}"), list.clone()));
    }
    let chosen = current.map_or_else(|| "none".to_owned(), |name| format!("is:{name}"));
    if !options.iter().any(|(id, _)| *id == chosen)
        && let Some(name) = current
    {
        options.push((chosen.clone(), name.to_owned()));
    }
    let options: Vec<(&str, &str, Option<Color>)> = options
        .iter()
        .map(|(id, name)| (id.as_str(), name.as_str(), None))
        .collect();
    view.picker(
        pane,
        &node("list"),
        lang.pick("List", "Liste", "Lista"),
        &options,
        Some(&chosen),
    );
}

/// The project the task belongs to, as a picker. A link that leads to no
/// project, as after you delete the project, shows as an unknown one
/// until you pick another.
fn project_picker(view: &mut View, pane: u32, task: &Task, projects: &[(String, String)]) {
    let lang = locale::lang();
    let mut options: Vec<(String, String)> = vec![(
        "none".to_owned(),
        lang.pick("No project", "Aucun projet", "Sin proyecto")
            .to_owned(),
    )];
    options.extend(projects.iter().cloned());
    let chosen = match (&task.project, &task.project_link) {
        (Some(id), _) => id.clone(),
        (None, Some(_)) => "unknown".to_owned(),
        (None, None) => "none".to_owned(),
    };
    if !options.iter().any(|(id, _)| *id == chosen) {
        options.push((
            chosen.clone(),
            lang.pick("Unknown project", "Projet inconnu", "Proyecto desconocido")
                .to_owned(),
        ));
    }
    let options: Vec<(&str, &str, Option<Color>)> = options
        .iter()
        .map(|(id, name)| (id.as_str(), name.as_str(), None))
        .collect();
    view.picker(
        pane,
        &node("project"),
        lang.pick("Project", "Projet", "Proyecto"),
        &options,
        Some(&chosen),
    );
}

/// Write the text you typed in one of the pane's fields to the task the
/// field names. Returns false when the event holds no such text.
pub(crate) fn handle_text(event: &Event) -> bool {
    match event {
        Event::Changed(changed) => {
            let named = changed.node.strip_prefix(PREFIX);
            let Some((name, id)) = named.and_then(|named| named.split_once(':')) else {
                return false;
            };
            change(id, name, changed.value.clone());
        }
        Event::Named(naming) => {
            let Some(rest) = naming.node.strip_prefix(SUBTASK_NAME) else {
                return false;
            };
            state().renaming_subtask = None;
            let mut parts = rest.splitn(3, ':');
            let index = parts.next().and_then(|index| index.parse().ok());
            if let (Some(index), Some(id)) = (index, parts.nth(1)) {
                let text = naming.name.trim().to_owned();
                edit_subtasks(id, |subtasks| {
                    if let Some(subtask) = subtasks.get_mut(index)
                        && subtask_field(id, index, &subtask.text) == naming.node
                    {
                        subtask.text = text;
                    }
                });
            }
        }
        Event::Cancelled(node) if node.starts_with(SUBTASK_NAME) => {
            state().renaming_subtask = None;
        }
        _ => return false,
    }
    true
}

/// Handle what happened in the pane of the selected task `id`. Returns
/// false when the event isn't the pane's.
pub(crate) fn handle(id: &str, event: &Event) -> bool {
    match event {
        Event::Changed(field) if field.node.starts_with(PREFIX) => {
            change(id, &field.node[PREFIX.len()..], field.value.clone());
        }
        Event::Checked(check) if check.node == node(SUBTASKS) => {
            if let Some(index) = subtask_index(&check.item, "subtask-") {
                let done = check.checked;
                edit_subtasks(id, |subtasks| {
                    if let Some(subtask) = subtasks.get_mut(index) {
                        subtask.done = done;
                    }
                });
            }
        }
        Event::Selected(target) | Event::Activated(target) if target.node == node(SUBTASKS) => {}
        Event::Pressed(pressed) if *pressed == node(repeating::PAST) => {
            let mut state = state();
            state.past_shown = !state.past_shown;
        }
        Event::Chosen(item) if item.starts_with(&node("skip:")) => {
            ask(&item[node("skip:").len()..], Ask::Skip);
        }
        Event::Chosen(item) if *item == node("open") => {
            if let Err(error) = navigation::open_object(id, Placement::Preview) {
                let why = reason(&error);
                notice(
                    id,
                    match locale::lang() {
                        Lang::En => format!("Couldn't open the task: {why}"),
                        Lang::Fr => format!("Impossible d'ouvrir la tâche : {why}"),
                        Lang::Es => format!("No se pudo abrir la tarea: {why}"),
                    },
                );
            }
        }
        Event::Chosen(item) if *item == node("trash") => {
            if let Err(error) = navigation::trash_object(id) {
                let why = reason(&error);
                notice(
                    id,
                    match locale::lang() {
                        Lang::En => format!("Couldn't move the task to the trash: {why}"),
                        Lang::Fr => {
                            format!("Impossible de mettre la tâche à la corbeille : {why}")
                        }
                        Lang::Es => format!("No se pudo mover la tarea a la papelera: {why}"),
                    },
                );
            }
        }
        Event::Chosen(item) if item.starts_with("subtask-rename:") => {
            state().renaming_subtask = subtask_index(item, "subtask-rename:");
        }
        Event::Chosen(item) if item.starts_with("subtask-delete:") => {
            if let Some(index) = subtask_index(item, "subtask-delete:") {
                state().renaming_subtask = None;
                edit_subtasks(id, |subtasks| {
                    if index < subtasks.len() {
                        subtasks.remove(index);
                    }
                });
            }
        }
        _ => return false,
    }
    true
}

fn subtask_index(node: &str, prefix: &str) -> Option<usize> {
    node.strip_prefix(prefix)?.parse().ok()
}

/// A change to the pane's field `field`, written to the task `id`.
fn change(id: &str, field: &str, value: Value) {
    let typed = matches!(field, "title" | "description");
    if typed {
        state().panel_notices.remove(id);
    }
    match (field, value) {
        ("title", Value::Text(name)) => {
            if let Err(problem) = menus::rename_task(id, &name) {
                notice(id, problem);
            }
        }
        ("description", Value::Multiline(text) | Value::Text(text)) => {
            edit_body(id, |body| body.with_description(&text));
        }
        // An empty name clears the assignee.
        ("assignee", Value::Text(name)) => {
            let name = name.trim();
            let change = if name.is_empty() {
                (json!({}), vec!["assignee".to_owned()])
            } else {
                (json!({ "assignee": name }), Vec::new())
            };
            write_properties(id, change);
        }
        ("add-subtask", Value::Text(text)) if !text.trim().is_empty() => {
            edit_subtasks(id, |subtasks| {
                subtasks.push(Subtask {
                    text: text.trim().to_owned(),
                    done: false,
                });
            });
        }
        ("list", Value::Choice(Some(choice))) => {
            move_to_list(id, &choice);
        }
        ("status", Value::Choice(Some(status))) => ask(id, Ask::Status(&status)),
        ("time", Value::Choice(Some(choice))) => set_time(id, &choice),
        (reminder::PICKER, Value::Choice(Some(choice))) => set_reminder(id, &choice),
        (repeating::PICKER, Value::Choice(Some(choice))) => {
            let rows = choice == repeating::CUSTOM;
            state().repeat_rows = rows;
            repeat_by(id, |repeating| repeating.choose(&choice));
        }
        (field, value) if field.starts_with(repeating::ROW) => {
            repeat_by(id, |repeating| repeating.change(field, &value));
        }
        (field, value) => set_property(id, field, value),
    }
    if typed {
        let mut state = state();
        let failed = state.panel_notices.contains_key(id);
        state.unsaved = failed.then(|| id.to_owned());
    }
}

/// Do what `ask` says to the task `row` stands for, as the pane drew it.
fn ask(row: &str, ask: Ask) {
    let id = task::of_row(row);
    let Some(revision) = state().panels.get(id).cloned() else {
        return;
    };
    match repeat::act(row, &revision, ask) {
        // Someone handled that date already.
        Ok(None) => {}
        Ok(Some(task)) => after_write(id, Ok(task)),
        Err(error) => after_write(id, Err(error)),
    }
}

/// Have the task `id`, as the pane drew it, repeat as `change` says. It
/// stays as it is when `change` gives nothing.
fn repeat_by(id: &str, change: impl FnOnce(&Repeating) -> Option<Change>) {
    match objects::get(id) {
        // A rule worked out from a file that changed since doesn't go in:
        // the write names the revision the pane drew.
        Ok(object) => {
            if let Some(change) = change(&Repeating::read(&object)) {
                write_properties(id, change);
            }
        }
        Err(error) => after_write(id, Err(error)),
    }
}

/// Rewrite the task's subtasks with `edit`.
fn edit_subtasks(id: &str, edit: impl FnOnce(&mut Vec<Subtask>)) {
    edit_body(id, |body| {
        let mut subtasks = body.subtasks.clone();
        edit(&mut subtasks);
        body.with_subtasks(&subtasks)
    });
}

/// Write the body `edit` makes of the task's body, as the pane drew it.
fn edit_body(id: &str, edit: impl FnOnce(&Body) -> String) {
    let Some(revision) = state().panels.get(id).cloned() else {
        return;
    };
    let object = match objects::get(id) {
        Ok(object) => object,
        Err(error) => {
            let why = reason(&error);
            notice(
                id,
                match locale::lang() {
                    Lang::En => format!("Couldn't change the task: {why}"),
                    Lang::Fr => format!("Impossible de modifier la tâche : {why}"),
                    Lang::Es => format!("No se pudo modificar la tarea: {why}"),
                },
            );
            return;
        }
    };
    if object.revision != revision {
        notice(id, crate::changed_elsewhere().to_owned());
        return;
    }
    let body = edit(&Body::parse(&object.body));
    if body == object.body {
        return;
    }
    write(
        &object,
        &Changes {
            body: Some(body),
            properties: "{}".to_owned(),
            remove: Vec::new(),
        },
    );
}

/// Set or clear the task field a status, priority, due date or project
/// pick names.
fn set_property(id: &str, field: &str, value: Value) {
    let (set, remove) = match (field, value) {
        ("priority", Value::Choice(Some(priority))) => {
            (json!({ "priority": priority }), Vec::new())
        }
        ("due", Value::Date(Some(day)) | Value::DateTime(Some(day))) => {
            // Preserve the task's due time when picking another date.
            if day.len() == 10
                && let Ok(object) = objects::get(id)
                && let Ok(picked_day) = day.parse::<Date>()
            {
                let props = repeat::properties(&object);
                let raw_due = props.get("due").and_then(Json::as_str);
                let raw_zone = props.get("time_zone").and_then(Json::as_str);
                let now = crate::views::Now::read();
                if let Some(When::At(at)) =
                    raw_due.and_then(|v| When::parse(v, raw_zone, &now.zone))
                    && let Some(moved) = When::At(at).on(picked_day)
                {
                    write_properties(id, (json!({ "due": moved.text() }), Vec::new()));
                    return;
                }
            }
            (json!({ "due": day }), Vec::new())
        }
        ("due", Value::Date(None) | Value::DateTime(None)) => (json!({}), vec!["due".to_owned()]),
        ("project", Value::Choice(Some(project))) if project == "unknown" => return,
        ("project", Value::Choice(Some(project))) if project == "none" => {
            (json!({}), vec!["project".to_owned()])
        }
        ("project", Value::Choice(Some(project))) => match links::link_for(&project) {
            Ok(link) => (json!({ "project": link }), Vec::new()),
            Err(error) => {
                let why = reason(&error);
                notice(
                    id,
                    match locale::lang() {
                        Lang::En => format!("Couldn't change the project. {why}"),
                        Lang::Fr => format!("Impossible de modifier le projet. {why}"),
                        Lang::Es => format!("No se pudo cambiar el proyecto. {why}"),
                    },
                );
                return;
            }
        },
        _ => return,
    };
    write_properties(id, (set, remove));
}

/// Move the task `id` into the chosen list subfolder (or back to the tasks
/// root folder for `"none"`).
fn move_to_list(id: &str, choice: &str) {
    let Some(revision) = state().panels.get(id).cloned() else {
        return;
    };
    let object = match objects::get(id) {
        Ok(object) => object,
        Err(error) => {
            let why = reason(&error);
            notice(
                id,
                match locale::lang() {
                    Lang::En => format!("Couldn't move the task. {why}"),
                    Lang::Fr => format!("Impossible de déplacer la tâche. {why}"),
                    Lang::Es => format!("No se pudo mover la tarea. {why}"),
                },
            );
            return;
        }
    };
    let (root, _) = settings::discover_lists();
    let name = settings::file_name(&object.path);
    let destination = if choice == "none" {
        format!("{root}/{name}")
    } else if let Some(list) = choice.strip_prefix("is:") {
        format!("{root}/{list}/{name}")
    } else {
        return;
    };
    if destination == object.path {
        return;
    }
    let moved = objects::move_to(id, &revision, &destination);
    after_write(id, moved);
}

/// Set and clear fields of the task `id`, against the revision the pane
/// drew.
fn write_properties(id: &str, (set, remove): (serde_json::Value, Vec<String>)) {
    let Some(revision) = state().panels.get(id).cloned() else {
        return;
    };
    let written = objects::update(
        id,
        &revision,
        &Changes {
            body: None,
            properties: set.to_string(),
            remove,
        },
    );
    after_write(id, written);
}

fn write(object: &Object, changes: &Changes) {
    let written = objects::update(&object.id, &object.revision, changes);
    after_write(&object.id, written);
}

/// Note the revision a write left, or say why it failed.
fn after_write(id: &str, written: Result<Object, Error>) {
    let mut state = state();
    match written {
        Ok(task) => {
            state.panels.insert(task.id.clone(), task.revision.clone());
            state.panel_notices.remove(id);
        }
        Err(Error::RevisionConflict(_)) => {
            state
                .panel_notices
                .insert(id.to_owned(), crate::changed_elsewhere().to_owned());
        }
        Err(error) => {
            let why = reason(&error);
            state.panel_notices.insert(
                id.to_owned(),
                match locale::lang() {
                    Lang::En => format!("Couldn't change the task: {why}"),
                    Lang::Fr => format!("Impossible de modifier la tâche : {why}"),
                    Lang::Es => format!("No se pudo modificar la tarea: {why}"),
                },
            );
        }
    }
}

fn notice(id: &str, text: String) {
    state().panel_notices.insert(id.to_owned(), text);
}

/// Time picker row embedded in the task's Date & Repeat popover: `None` plus
/// every 15-minute slot in the day, localized to the device's clock.
fn time_picker(view: &mut View, pane: u32, when: &When, zone: &jiff::tz::TimeZone, lang: Lang) {
    const STEP: i64 = 15;
    let current = match when {
        When::At(at) => {
            let local = at.with_time_zone(zone.clone()).time();
            Some(
                local
                    .with()
                    .second(0)
                    .subsec_nanosecond(0)
                    .build()
                    .unwrap_or(local),
            )
        }
        When::Day(_) => None,
    };
    let mut times: Vec<Time> = (0..24 * 60 / STEP)
        .filter_map(|step| {
            let mins = step * STEP;
            Time::new((mins / 60) as i8, (mins % 60) as i8, 0, 0).ok()
        })
        .collect();
    if let Some(own) = current
        && !times.contains(&own)
    {
        times.push(own);
        times.sort();
    }
    let mut entries: Vec<(String, String)> = vec![(
        "none".to_owned(),
        lang.pick("None", "Aucune", "Ninguna").to_owned(),
    )];
    for time in times {
        entries.push((
            time.strftime("%H:%M").to_string(),
            locale::time(time.hour(), time.minute()),
        ));
    }
    let chosen = current
        .map(|t| t.strftime("%H:%M").to_string())
        .unwrap_or_else(|| "none".to_owned());
    let options: Vec<(&str, &str, Option<Color>)> = entries
        .iter()
        .map(|(id, label)| (id.as_str(), label.as_str(), None))
        .collect();
    let id = node("time");
    view.picker(
        pane,
        &id,
        lang.pick("Time", "Heure", "Hora"),
        &options,
        Some(&chosen),
    );
    ui_controls::set_chip(&id, Some(ChipIcon::Clock), None, &[]);
}

/// Set or clear the due time of task `id`, preserving its due day and keeping
/// `time_zone` when the task repeats.
fn set_time(id: &str, choice: &str) {
    let object = match objects::get(id) {
        Ok(object) => object,
        Err(error) => {
            after_write(id, Err(error));
            return;
        }
    };
    let now = crate::views::Now::read();
    let props = repeat::properties(&object);
    let raw_due = props.get("due").and_then(Json::as_str);
    let raw_zone = props.get("time_zone").and_then(Json::as_str);
    let Some(when) = raw_due.and_then(|value| When::parse(value, raw_zone, &now.zone)) else {
        return;
    };
    let day = when.day();
    if choice == "none" {
        write_properties(
            id,
            (
                json!({ "due": day.to_string() }),
                vec!["time_zone".to_owned()],
            ),
        );
        return;
    }
    let Ok(time) = choice.parse::<Time>() else {
        return;
    };
    let Ok(zoned) = day.to_datetime(time).to_zoned(now.zone.clone()) else {
        return;
    };
    let formatted = When::At(zoned).text();
    let mut set = json!({ "due": formatted });
    if props.get("repeat").is_some()
        && !props.get("time_zone").is_some_and(Json::is_string)
        && let Some(zone_name) = now.zone.iana_name()
    {
        set["time_zone"] = json!(zone_name);
    }
    write_properties(id, (set, Vec::new()));
}

/// Set or clear the `reminder` property of task `id`.
fn set_reminder(id: &str, choice: &str) {
    let Some(chosen) = reminder::choose(choice) else {
        return;
    };
    let object = match objects::get(id) {
        Ok(object) => object,
        Err(error) => {
            after_write(id, Err(error));
            return;
        }
    };
    let now = crate::views::Now::read();
    let props = repeat::properties(&object);
    let raw_due = props.get("due").and_then(Json::as_str);
    let raw_zone = props.get("time_zone").and_then(Json::as_str);
    let Some(when) = raw_due.and_then(|value| When::parse(value, raw_zone, &now.zone)) else {
        return;
    };
    let change = match chosen.property_value(ReminderKind::Task, &when) {
        Some(value) => (json!({ "reminder": value }), Vec::new()),
        None => (json!({}), vec!["reminder".to_owned()]),
    };
    write_properties(id, change);
}
