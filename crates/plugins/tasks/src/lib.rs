//! The Tasks plugin. It registers the `task` object type with today's v1
//! fields, and adds the Tasks page: the views Today, Next 7 days, All and
//! Completed and one per project and per folder in the sidebar, with how
//! many open tasks each holds; filters; a New task action that opens a
//! name field at the top of the list and adds the task as you press Return;
//! the list grouped into Overdue, Today, Upcoming, No date and Completed,
//! each task with a menu to open, rename, check off or trash it; and the
//! selected task beside the list, edited in place: its due date, status,
//! priority, title, description, subtasks, project and assignee.
//! The Inbox's Due today section lists what is due by tonight and adds a
//! task due today in one step. Other plugins list and change tasks through
//! its `create`, `update`, `complete`, `reopen` and `list` commands, which
//! [`commands`] documents, and AI assistants through its `list`, `create`,
//! `update` and `complete` tools, which [`tools`] lists.
//!
//! Build it with `crates/plugin-sdk/build-plugins.sh`, then install the
//! folder holding `plugin.toml` and the built `tasks_plugin.wasm`.

mod body;
mod cache;
mod commands;
mod details;
mod inbox;
mod links;
mod menus;
mod repeat;
mod repeating;
mod settings;
mod task;
mod tools;
mod views;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
};

use jiff::{Timestamp, civil::Date};
use plugin_sdk::{
    Command, Error, Event, Heading, HeadingLevel, Icon, InboxSection, Node, NodeKind, ObjectType,
    Page, Plugin, Reminder as HostReminder, ReminderAction, Tool, Value, View,
    buttons::Icon as ButtonIcon,
    config::{self, Scope as ConfigScope},
    controls::{self as ui_controls, ItemIcon},
    locale::{self, Lang},
    navigation,
    objects::{self, NewObject},
    workspace::Entry,
};
use repeats::{
    reminder::{Kind as ReminderKind, Reminder as Trigger},
    when::When,
};
use serde_json::{Value as Json, json};

use repeat::Ask;
use settings::{
    COLOR_LIST_ITEM, DEFAULT_LIST_ITEM, DELETE_LIST_ITEM, MY_LISTS, NEW_LIST, NEW_LIST_NAME,
    PALETTE, RENAME_LIST_ITEM, RENAME_LIST_NAME, Settings,
};
use task::{PRIORITIES, SCHEMA, STATUSES, TASK, Task, label};
use views::{AssigneeFilter, Choice, Filters, ListFilter, Now, ProjectFilter, Section, VIEWS};

/// The Tasks page.
const PAGE: &str = "tasks";

/// What a list shows when a write met a file that changed since.
pub(crate) fn changed_elsewhere() -> &'static str {
    locale::lang().pick(
        "It changed elsewhere. Showing the latest version.",
        "Cet élément a été modifié ailleurs. Affichage de la dernière version.",
        "Cambió en otro lugar. Mostrando la última versión.",
    )
}

/// The most tasks one list draws. A view holds at most 10,000 nodes, and
/// each task's row takes nine with its menu.
const MOST_SHOWN: usize = 1_000;

/// The name field for a new task, shown while adding one.
const NEW_TASK_NAME: &str = "new-task-name";

/// What the page and the panels show, between calls.
struct State {
    choice: Choice,
    filters: Filters,
    /// The name field for a new task is open.
    naming: bool,
    /// Why the last create failed, while the field stays open.
    create_problem: Option<String>,
    /// What the page says about the last change from a list.
    notice: Option<String>,
    /// The task the list shows selected, whose details show beside it.
    selected: Option<String>,
    /// The selected task's title takes the keyboard the next time the
    /// page draws, as after Return on a task in the list.
    focus_title: Option<String>,
    /// The revision of each task as the list drew it, which a check
    /// writes against.
    listed: BTreeMap<String, String>,
    /// The revision of each task as its details drew it.
    panels: BTreeMap<String, String>,
    /// What each task's details say about its last change.
    panel_notices: BTreeMap<String, String>,
    /// The task that didn't take the text you typed in it last, which the
    /// page says while you're elsewhere.
    unsaved: Option<String>,
    /// The revision of each task as the Inbox's Due today drew it.
    due_listed: BTreeMap<String, String>,
    /// What Due today says about the last change from it.
    due_notice: Option<String>,
    /// The task whose row shows the rename field.
    renaming: Option<String>,
    /// Why the last rename didn't go in, while the field stays open.
    rename_problem: Option<String>,
    /// The subtask of the selected task that shows the rename field.
    renaming_subtask: Option<usize>,
    /// The rows that make a repeat rule of your own show in the details.
    repeat_rows: bool,
    /// The past dates of the selected task show.
    past_shown: bool,
    /// How many tasks Due today's field added, which names its next field.
    added: u32,
    /// Why the last task the field added couldn't be created.
    add_problem: Option<String>,
    /// The filters show under the heading.
    filters_shown: bool,
    /// The name field for a new list is open in the sidebar.
    naming_list: bool,
    /// The list whose row shows the rename field in the sidebar.
    renaming_list: Option<String>,
    /// Why the last list action failed, shown under My lists.
    list_problem: Option<String>,
}

impl State {
    /// Another task's details show from now on, or none.
    fn leave_details(&mut self) {
        self.renaming_subtask = None;
        self.repeat_rows = false;
        self.past_shown = false;
    }
}

static STATE: Mutex<State> = Mutex::new(State {
    choice: Choice::Today,
    filters: Filters::NONE,
    naming: false,
    create_problem: None,
    notice: None,
    selected: None,
    focus_title: None,
    listed: BTreeMap::new(),
    panels: BTreeMap::new(),
    panel_notices: BTreeMap::new(),
    unsaved: None,
    due_listed: BTreeMap::new(),
    due_notice: None,
    renaming: None,
    rename_problem: None,
    renaming_subtask: None,
    repeat_rows: false,
    past_shown: false,
    added: 0,
    add_problem: None,
    filters_shown: false,
    naming_list: false,
    renaming_list: None,
    list_problem: None,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|error| error.into_inner())
}

struct Tasks;

impl Plugin for Tasks {
    fn object_types() -> Vec<ObjectType> {
        vec![ObjectType {
            name: TASK.into(),
            schema: SCHEMA.into(),
        }]
    }

    fn pages() -> Vec<Page> {
        vec![Page {
            id: PAGE.into(),
            title: locale::lang().pick("Tasks", "Tâches", "Tareas").into(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        page()
    }

    fn sidebar(_page: String) -> Vec<Node> {
        sidebar()
    }

    fn handle_event(_page: String, event: Event) {
        handle(event);
    }

    fn render_panel(object: String) -> Vec<Node> {
        panel(&object)
    }

    fn handle_panel_event(object: String, event: Event) {
        panel_event(&object, event);
    }

    fn commands() -> Vec<Command> {
        let lang = locale::lang();
        let offered = |id: &str, title: &str| Command {
            id: id.into(),
            title: title.into(),
            palette: false,
            plugins: true,
        };
        vec![
            Command {
                id: "new-task".into(),
                title: lang
                    .pick("New task", "Nouvelle tâche", "Nueva tarea")
                    .into(),
                palette: true,
                plugins: false,
            },
            offered(
                "create",
                lang.pick("Create a task", "Créer une tâche", "Crear una tarea"),
            ),
            offered(
                "update",
                lang.pick(
                    "Update a task",
                    "Mettre à jour une tâche",
                    "Actualizar una tarea",
                ),
            ),
            offered(
                "complete",
                lang.pick(
                    "Complete a task",
                    "Terminer une tâche",
                    "Completar una tarea",
                ),
            ),
            offered(
                "reopen",
                lang.pick("Reopen a task", "Rouvrir une tâche", "Reabrir una tarea"),
            ),
            offered(
                "list",
                lang.pick("List tasks", "Lister les tâches", "Listar tareas"),
            ),
        ]
    }

    fn inbox_sections() -> Vec<InboxSection> {
        inbox::sections()
    }

    fn render_inbox_section(_section: String) -> Vec<Node> {
        inbox::render()
    }

    fn handle_inbox_event(_section: String, event: Event) {
        inbox::handle(event);
    }

    fn run_command(id: String, input: String) -> Result<String, String> {
        if id == "new-task" {
            start_adding();
            navigation::open_page(PAGE).map_err(|error| reason(&error))?;
            return Ok(String::new());
        }
        commands::run(&id, &input)
    }

    fn tools() -> Vec<Tool> {
        tools::tools()
    }

    fn call_tool(name: String, arguments: String, _key: Option<String>) -> Result<String, String> {
        tools::call(&name, &arguments)
    }

    fn settings_page() -> Option<String> {
        Some(locale::lang().pick("Tasks", "Tâches", "Tareas").to_owned())
    }

    fn render_settings() -> Vec<Node> {
        let lang = locale::lang();
        let mut view = View::panel(
            "tasks-settings",
            Some(lang.pick("Tasks", "Tâches", "Tareas")),
        );
        view.input(
            View::ROOT,
            "reminders-enabled",
            lang.pick("Reminders", "Rappels", "Recordatorios"),
            Value::Checkbox(reminders_enabled()),
        );
        view.into_nodes()
    }

    fn handle_settings_event(event: Event) {
        if let Event::Changed(field) = event
            && field.node == "reminders-enabled"
            && let Value::Checkbox(on) = field.value
        {
            set_reminders_enabled(on);
        }
    }

    fn upcoming_reminders(from: String, to: String) -> Vec<HostReminder> {
        upcoming_task_reminders(&from, &to)
    }

    fn reminder_acted(id: String, object: String, action: Option<String>) {
        handle_reminder_action(&id, &object, action.as_deref());
    }
}

/// Device-scoped Tasks reminders switch (defaults to on).
fn reminders_enabled() -> bool {
    let Ok(Some(raw)) = config::load(ConfigScope::Device) else {
        return true;
    };
    let Ok(value) = serde_json::from_str::<Json>(&raw) else {
        return true;
    };
    value
        .get("reminders")
        .and_then(Json::as_bool)
        .unwrap_or(true)
}

fn set_reminders_enabled(on: bool) {
    let mut map = config::load(ConfigScope::Device)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<serde_json::Map<String, Json>>(&raw).ok())
        .unwrap_or_default();
    map.insert("reminders".to_owned(), json!(on));
    let _ = config::save(ConfigScope::Device, &Json::Object(map).to_string());
}

fn upcoming_task_reminders(from: &str, to: &str) -> Vec<HostReminder> {
    if !reminders_enabled() {
        return Vec::new();
    }
    let (Ok(from), Ok(to)) = (from.parse::<Timestamp>(), to.parse::<Timestamp>()) else {
        return Vec::new();
    };
    let Ok(objects) = objects::list(TASK) else {
        return Vec::new();
    };
    let now = Now::read();
    let lang = locale::lang();
    let mut out = Vec::new();
    for object in objects {
        let props = repeat::properties(&object);
        let text = |key: &str| props.get(key).and_then(Json::as_str);
        if matches!(text("status"), Some("done" | "cancelled")) {
            continue;
        }
        let Some(raw_due) = text("due") else {
            continue;
        };
        let Some(when) = When::parse(raw_due, text("time_zone"), &now.zone) else {
            continue;
        };
        let trigger = Trigger::resolve(text("reminder"), ReminderKind::Task, &when);
        let Some(fire_at) = trigger.fire_at(&when, &now.zone) else {
            continue;
        };
        if fire_at < from || fire_at >= to {
            continue;
        }
        let body = task::Due::parse(raw_due)
            .map(|due| views::due_label(due, &now))
            .unwrap_or_default();
        out.push(HostReminder {
            id: format!("{}@{raw_due}", object.id),
            at: fire_at.to_string(),
            title: object.title,
            body,
            object: object.id,
            actions: vec![
                ReminderAction {
                    id: "done".to_owned(),
                    label: lang.pick("Done", "Terminé", "Hecho").to_owned(),
                },
                ReminderAction {
                    id: "snooze".to_owned(),
                    label: lang.pick("Snooze", "Rappeler", "Posponer").to_owned(),
                },
            ],
        });
    }
    out
}

fn handle_reminder_action(id: &str, object: &str, action: Option<&str>) {
    match action {
        Some("done") => {
            if let Ok(found) = objects::get(object) {
                let _ = repeat::act(id, &found.revision, Ask::Status("done"));
            }
        }
        None => {
            let mut state = state();
            state.choice = Choice::All;
            state.filters = Filters::NONE;
            state.selected = Some(object.to_owned());
            drop(state);
            let _ = navigation::open_page(PAGE);
        }
        _ => {}
    }
}

/// Every task, read from its file.
fn tasks() -> Result<Vec<Task>, Error> {
    let mut resolver = links::Resolver::default();
    Ok(objects::list(TASK)?
        .iter()
        .map(|object| Task::read(object, &mut resolver))
        .collect())
}

/// Every project among the workspace's `entries`, as (stable ID, title), by title. Two
/// files with one ID, as after copying a project's folder outside Noura,
/// show as one project, under the title that sorts first.
fn projects(entries: &[Entry]) -> Vec<(String, String)> {
    let mut projects: Vec<(String, String)> = entries
        .iter()
        .filter(|entry| entry.object_type.as_deref() == Some("project"))
        .filter_map(|entry| {
            let id = entry.object_id.clone()?;
            let name = entry.path.rsplit('/').next().unwrap_or(&entry.path);
            let title = name.strip_suffix(".md").unwrap_or(name).to_owned();
            Some((id, title))
        })
        .collect();
    projects.sort_by(|a, b| {
        a.1.to_lowercase()
            .cmp(&b.1.to_lowercase())
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.0.cmp(&b.0))
    });
    let mut seen = BTreeSet::new();
    projects.retain(|(id, _)| seen.insert(id.clone()));
    projects
}

/// The names tasks are assigned to, each once whatever its case, sorted
/// without case. Of two spellings, the one that sorts first shows, so
/// `Alice` wins over `alice` whichever file the list reads first.
fn assignees(tasks: &[Task]) -> Vec<String> {
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for name in tasks.iter().filter_map(|task| task.assignee.as_deref()) {
        let shown = names
            .entry(name.to_lowercase())
            .or_insert_with(|| name.to_owned());
        if name < shown.as_str() {
            name.clone_into(shown);
        }
    }
    names.into_values().collect()
}

/// The name of the view `choice` shows.
fn view_name(choice: &Choice, projects: &[(String, String)], lang: Lang) -> String {
    match choice {
        Choice::Project(id) => projects
            .iter()
            .find(|(project, _)| project == id)
            .map_or_else(
                || lang.pick("Project", "Projet", "Proyecto").to_owned(),
                |(_, title)| title.clone(),
            ),
        Choice::List(list) => list.clone(),
        other => views::view_label(other, lang)
            .unwrap_or_else(|| lang.pick("Tasks", "Tâches", "Tareas"))
            .to_owned(),
    }
}

/// The button that shows and hides the filters.
const FILTERS_TOGGLE: &str = "toggle-filters";

/// How wide the list pane is. The details take the rest.
const LIST_WIDTH: u32 = 440;

/// The Tasks page: its heading with the view's name, New task and the
/// filters' button, the filters while they show, then the list (with the
/// new task's name field while adding) beside the selected task.
fn page() -> Vec<Node> {
    let lang = locale::lang();
    let now = Now::read();
    let read = cache::read();
    let (projects, root) = (&read.projects, read.root.as_str());
    let ordered_lists = Settings::read().ordered_lists(&read.lists);
    let mut view = View::panel("root", Some(lang.pick("Tasks", "Tâches", "Tareas")));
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
    let mut state = state();
    let name = view_name(&state.choice, projects, lang);
    let heading = view.page_heading(View::ROOT, "view", &name, None, Some(Icon::Tasks));
    view.icon_button(
        heading,
        "new-task",
        lang.pick("New task", "Nouvelle tâche", "Nueva tarea"),
        ButtonIcon::Create,
    );
    // Filters that narrow the view stay in sight.
    let shown = state.filters_shown || state.filters.active();
    let toggle = if shown {
        lang.pick("Hide filters", "Masquer les filtres", "Ocultar filtros")
    } else {
        lang.pick("Filters", "Filtres", "Filtros")
    };
    view.button(heading, FILTERS_TOGGLE, toggle);
    if let Some(notice) = &state.notice {
        view.text(View::ROOT, "notice", notice);
    }
    let unsaved = state.unsaved.as_ref();
    let unsaved = unsaved.filter(|id| state.selected.as_ref() != Some(id));
    if let Some(task) = unsaved.and_then(|id| all.iter().find(|task| task.id == *id)) {
        let title = &task.title;
        let msg = match lang {
            Lang::En => format!("\u{201c}{title}\u{201d} wasn't saved."),
            Lang::Fr => format!("«\u{a0}{title}\u{a0}» n'a pas été enregistré."),
            Lang::Es => format!("«{title}» no se guardó."),
        };
        view.text(View::ROOT, "unsaved", &msg);
    }
    if let Some(problem) = &state.rename_problem {
        view.text(View::ROOT, "rename-problem", problem);
    }
    if shown {
        let people = assignees(all);
        filters(&mut view, &state.filters, projects, &people, &ordered_lists);
    }
    let mut shown: Vec<&Task> = all
        .iter()
        .filter(|task| {
            views::holds(&state.choice, task, &now, root) && state.filters.keep(task, &now, root)
        })
        .collect();
    views::order(&mut shown, &now);
    state.listed = shown
        .iter()
        .map(|task| (task.id.clone(), task.revision.clone()))
        .collect();
    // A rename ends when its task leaves the list.
    if let Some(renaming) = &state.renaming
        && !shown
            .iter()
            .take(MOST_SHOWN)
            .any(|task| task.id == *renaming)
    {
        state.renaming = None;
        state.rename_problem = None;
    }
    let (list_pane, detail_pane) = view.split(View::ROOT, "panes", LIST_WIDTH);
    if state.naming {
        view.name_field(
            list_pane,
            NEW_TASK_NAME,
            lang.pick(
                "New task name",
                "Nom de la nouvelle tâche",
                "Nombre de la nueva tarea",
            ),
            "",
        );
        if let Some(problem) = &state.create_problem {
            view.text(list_pane, "add-problem", problem);
        }
    }
    let selected = state.selected.clone().filter(|selected| {
        shown
            .iter()
            .take(MOST_SHOWN)
            .any(|task| task.id == *selected)
    });
    if selected.is_none() {
        state.leave_details();
    }
    if let Some(id) = &selected {
        details::render(
            &mut view,
            detail_pane,
            id,
            projects,
            root,
            &ordered_lists,
            &mut state,
        );
    }
    state.focus_title = None;
    if shown.is_empty() {
        view.empty_state(
            list_pane,
            "empty",
            lang.pick("No tasks here", "Aucune tâche ici", "No hay tareas aquí"),
            None,
            Some(Icon::Tasks),
        );
        return view.into_nodes();
    }
    let in_project = match &state.choice {
        Choice::Project(id) => Some(id.as_str()),
        _ => None,
    };
    let mut sections: BTreeMap<Section, Vec<&Task>> = BTreeMap::new();
    for task in shown.iter().copied().take(MOST_SHOWN) {
        sections
            .entry(views::section(task, &now))
            .or_default()
            .push(task);
    }
    for section in Section::ALL {
        let Some(tasks) = sections.get(&section) else {
            continue;
        };
        // A section alone and named like the view, as Today in Today with
        // nothing overdue, needs no title.
        if sections.len() > 1 || section.title() != name {
            view.add(
                list_pane,
                &format!("section-{}", section.key()),
                NodeKind::Heading(Heading {
                    text: section.title().to_owned(),
                    level: HeadingLevel::Section,
                    detail: Some(tasks.len().to_string()),
                    icon: None,
                }),
            );
        }
        let list = view.list(
            list_pane,
            &format!("{LIST_PREFIX}{}", section.key()),
            section.title(),
        );
        for task in tasks {
            let (detail, overdue) = detail(task, &now, projects, in_project);
            let row_id = task.row();
            let item = view.checkbox_item(
                list,
                &row_id,
                &task.title,
                detail.as_deref(),
                task.done(),
            );
            if task.stands.is_some() {
                ui_controls::set_item_icon(&row_id, ItemIcon::Repeat);
            }
            if let Some(overdue) = overdue {
                view.warn(item, &overdue);
            }
            let renaming = state.renaming.as_deref() == Some(task.id.as_str());
            menus::add(&mut view, item, task, renaming);
        }
        if let Some(selected) = selected
            .as_deref()
            .and_then(|selected| tasks.iter().find(|task| task.id == selected))
        {
            view.select(list, &selected.row());
        }
    }
    if shown.len() > MOST_SHOWN {
        let msg = match lang {
            Lang::En => {
                format!("Showing the first {MOST_SHOWN} tasks. Narrow the list with the filters.")
            }
            Lang::Fr => format!(
                "Affichage des {MOST_SHOWN} premières tâches. Affinez la liste avec les filtres."
            ),
            Lang::Es => format!(
                "Mostrando las primeras {MOST_SHOWN} tareas. Usa los filtros para acotar la lista."
            ),
        };
        view.text(list_pane, "more", &msg);
    }
    view.into_nodes()
}

/// What the node IDs of the page's task lists start with, before their
/// section's key.
const LIST_PREFIX: &str = "tasks-";

/// A task's quieter detail: that it's cancelled, its due date unless it's
/// overdue, its assignee, its priority unless it is medium, and its
/// project unless the list is that project's. A row short of room cuts its
/// detail from the end, so the project gives way first. An overdue task's
/// due date comes second, to show as a warning.
fn detail(
    task: &Task,
    now: &Now,
    projects: &[(String, String)],
    in_project: Option<&str>,
) -> (Option<String>, Option<String>) {
    let mut parts = Vec::new();
    // Its box is empty, so the row says why it's among the closed ones.
    if task.status == "cancelled" {
        parts.push(label(&STATUSES, &task.status));
    }
    let overdue = views::overdue(task, now);
    if let Some(due) = task.due
        && !overdue
    {
        parts.push(views::due_label(due, now));
    }
    if let Some(assignee) = &task.assignee {
        parts.push(assignee.clone());
    }
    if task.priority != "medium" {
        parts.push(label(&PRIORITIES, &task.priority));
    }
    if let Some(project) = task
        .project
        .as_deref()
        .filter(|project| Some(*project) != in_project)
        && let Some((_, title)) = projects.iter().find(|(id, _)| id == project)
    {
        parts.push(title.clone());
    }
    let detail = (!parts.is_empty()).then(|| parts.join(" \u{b7} "));
    let warning = task
        .due
        .filter(|_| overdue)
        .map(|due| views::due_label(due, now));
    (detail, warning)
}

/// The filters for status, project, assignee, list and due date.
fn filters(
    view: &mut View,
    filters: &Filters,
    projects: &[(String, String)],
    assignees: &[String],
    lists: &[String],
) {
    let lang = locale::lang();
    let panel = view.add_panel(
        View::ROOT,
        "filters",
        Some(lang.pick("Filters", "Filtres", "Filtros")),
    );
    let mut statuses = vec![(
        "any".to_owned(),
        lang.pick("Any status", "Tous les statuts", "Cualquier estado")
            .to_owned(),
    )];
    statuses.extend(
        STATUSES
            .iter()
            .map(|(id, _)| ((*id).to_owned(), task::status_label(id, lang).to_owned())),
    );
    let status = filters.status.clone().unwrap_or_else(|| "any".to_owned());
    choice(
        view,
        panel,
        "filter-status",
        lang.pick("Status", "Statut", "Estado"),
        statuses,
        &status,
    );

    let mut project_choices = vec![
        (
            "any".to_owned(),
            lang.pick("Any project", "Tous les projets", "Cualquier proyecto")
                .to_owned(),
        ),
        (
            "none".to_owned(),
            lang.pick("No project", "Aucun projet", "Sin proyecto")
                .to_owned(),
        ),
    ];
    project_choices.extend(
        projects
            .iter()
            .map(|(id, title)| (format!("is:{id}"), title.clone())),
    );
    let project = match &filters.project {
        ProjectFilter::Any => "any".to_owned(),
        ProjectFilter::Without => "none".to_owned(),
        ProjectFilter::Is(id) => format!("is:{id}"),
    };
    choice(
        view,
        panel,
        "filter-project",
        lang.pick("Project", "Projet", "Proyecto"),
        project_choices,
        &project,
    );

    let mut assignee_choices = vec![
        (
            "any".to_owned(),
            lang.pick("Anyone", "Tout le monde", "Cualquiera")
                .to_owned(),
        ),
        (
            "none".to_owned(),
            lang.pick("No one", "Personne", "Nadie").to_owned(),
        ),
    ];
    assignee_choices.extend(
        assignees
            .iter()
            .map(|name| (format!("is:{name}"), name.clone())),
    );
    let assignee = match &filters.assignee {
        AssigneeFilter::Any => "any".to_owned(),
        AssigneeFilter::Without => "none".to_owned(),
        AssigneeFilter::Is(name) => format!("is:{name}"),
    };
    choice(
        view,
        panel,
        "filter-assignee",
        lang.pick("Assignee", "Responsable", "Responsable"),
        assignee_choices,
        &assignee,
    );

    let mut list_choices = vec![
        (
            "any".to_owned(),
            lang.pick("Any list", "Toutes les listes", "Cualquier lista")
                .to_owned(),
        ),
        (
            "none".to_owned(),
            lang.pick("No list", "Aucune liste", "Sin lista").to_owned(),
        ),
    ];
    list_choices.extend(
        lists
            .iter()
            .map(|list| (format!("is:{list}"), list.clone())),
    );
    let list = match &filters.list {
        ListFilter::Any => "any".to_owned(),
        ListFilter::Without => "none".to_owned(),
        ListFilter::Is(name) => format!("is:{name}"),
    };
    choice(
        view,
        panel,
        "filter-list",
        lang.pick("List", "Liste", "Lista"),
        list_choices,
        &list,
    );

    view.input(
        panel,
        "filter-due",
        lang.pick(
            "Due on or before",
            "Échéance au plus tard le",
            "Vence hasta el",
        ),
        Value::Date(filters.due_by.map(|day| day.to_string())),
    );
}

/// A choice input with `choices`, choosing `chosen`, which joins the
/// choices when they don't hold it, so the view stays valid.
fn choice(
    view: &mut View,
    parent: u32,
    id: &str,
    label: &str,
    mut choices: Vec<(String, String)>,
    chosen: &str,
) {
    if !choices.iter().any(|(choice, _)| choice == chosen) {
        choices.push((chosen.to_owned(), chosen.to_owned()));
    }
    let pairs: Vec<(&str, &str)> = choices
        .iter()
        .map(|(id, name)| (id.as_str(), name.as_str()))
        .collect();
    view.choice_input(parent, id, label, &pairs, Some(chosen));
}

/// The sidebar section: reorderable Views, Projects, and subfolder-backed
/// My lists with open task counts, colors, inline rename, and New list.
fn sidebar() -> Vec<Node> {
    let lang = locale::lang();
    let now = Now::read();
    let read = cache::read();
    let (projects, root) = (&read.projects, read.root.as_str());
    let tasks = read.tasks.as_deref().unwrap_or_default();
    let settings = Settings::read();
    let ordered_lists = settings.ordered_lists(&read.lists);
    let state = state();
    let open = |choice: &Choice| {
        tasks
            .iter()
            .filter(|task| !task.closed() && views::holds(choice, task, &now, root))
            .count()
    };
    let count = |count: usize| (count > 0).then(|| count.to_string());
    let mut view = View::panel(
        "task-views",
        Some(lang.pick("Task views", "Vues des tâches", "Vistas de tareas")),
    );
    let views = view.reorderable_list(View::ROOT, "views", lang.pick("Views", "Vues", "Vistas"));
    for id in settings.ordered_views() {
        let Some((choice, node_id, fallback)) = VIEWS.iter().find(|(_, known, _)| *known == id)
        else {
            continue;
        };
        let name = views::view_label(choice, lang).unwrap_or(fallback);
        let shown = match choice {
            Choice::Completed => None,
            choice => count(open(choice)),
        };
        view.item(views, node_id, name, shown.as_deref());
        if *choice == state.choice {
            view.select(views, node_id);
        }
    }
    if !projects.is_empty() {
        let projects_label = lang.pick("Projects", "Projets", "Proyectos");
        view.text(View::ROOT, "projects-heading", projects_label);
        let list = view.list(View::ROOT, "projects", projects_label);
        for (id, title) in projects {
            let node = format!("project:{id}");
            let shown = count(open(&Choice::Project(id.clone())));
            view.item(list, &node, title, shown.as_deref());
            if state.choice == Choice::Project(id.clone()) {
                view.select(list, &node);
            }
        }
    }
    let lists_label = lang.pick("My lists", "Mes listes", "Mis listas");
    view.text(View::ROOT, "lists-heading", lists_label);
    let lists = view.reorderable_list(View::ROOT, MY_LISTS, lists_label);
    let default_list = settings.default_list(&ordered_lists);
    for name in &ordered_lists {
        let node = format!("list:{name}");
        let shown = open(&Choice::List(name.clone())).to_string();
        let color = settings.color_for(name, &ordered_lists);
        let item = view.item(lists, &node, name, Some(&shown));
        view.color(item, color);
        if state.choice == Choice::List(name.clone()) {
            view.select(lists, &node);
        }
        if state.renaming_list.as_deref() == Some(name.as_str()) {
            view.name_field(
                item,
                &format!("{RENAME_LIST_NAME}{name}"),
                lang.pick("List name", "Nom de la liste", "Nombre de la lista"),
                name,
            );
            // An item holds one thing, so the menu waits for the name.
            continue;
        }
        let is_default = default_list == Some(name.as_str());
        let menu = view.menu(
            item,
            &format!("list-menu:{name}"),
            lang.pick("List", "Liste", "Lista"),
        );
        view.menu_item(
            menu,
            &format!("{RENAME_LIST_ITEM}{name}"),
            lang.pick("Rename\u{2026}", "Renommer\u{2026}", "Renombrar\u{2026}"),
            true,
        );
        view.menu_item(
            menu,
            &format!("{DEFAULT_LIST_ITEM}{name}"),
            if is_default {
                lang.pick("Default list", "Liste par défaut", "Lista predeterminada")
            } else {
                lang.pick(
                    "Set as default",
                    "Définir par défaut",
                    "Usar como predeterminada",
                )
            },
            !is_default,
        );
        view.separator(menu, &format!("list-colors:{name}"));
        for (palette_color, id) in PALETTE {
            view.menu_item(
                menu,
                &format!("{COLOR_LIST_ITEM}{id}:{name}"),
                lang.color_name(id),
                palette_color != color,
            );
        }
        view.separator(menu, &format!("list-end:{name}"));
        view.menu_item(
            menu,
            &format!("{DELETE_LIST_ITEM}{name}"),
            lang.pick("Delete", "Supprimer", "Eliminar"),
            true,
        );
    }
    if state.naming_list {
        view.name_field(
            View::ROOT,
            NEW_LIST_NAME,
            lang.pick("List name", "Nom de la liste", "Nombre de la lista"),
            "",
        );
    }
    view.icon_button(
        View::ROOT,
        NEW_LIST,
        lang.pick("New list", "Nouvelle liste", "Nueva lista"),
        ButtonIcon::Create,
    );
    if let Some(problem) = &state.list_problem {
        view.text(View::ROOT, "list-problem", problem);
    }
    view.into_nodes()
}

/// Open the name field for a new task.
fn start_adding() {
    let mut state = state();
    state.naming = true;
    state.create_problem = None;
}

fn stop_adding() {
    let mut state = state();
    state.naming = false;
    state.create_problem = None;
}

fn handle(event: Event) {
    if details::handle_text(&event) {
        return;
    }
    let selected = state().selected.clone();
    if let Some(id) = &selected
        && details::handle(id, &event)
    {
        return;
    }
    match event {
        Event::Pressed(node) if node == "new-task" => start_adding(),
        Event::Pressed(node) if node == NEW_LIST => {
            let mut state = state();
            state.naming_list = true;
            state.renaming_list = None;
            state.list_problem = None;
        }
        Event::Pressed(node) if node == FILTERS_TOGGLE => {
            let mut state = state();
            if state.filters_shown || state.filters.active() {
                state.filters_shown = false;
                state.filters = Filters::NONE;
            } else {
                state.filters_shown = true;
            }
        }
        Event::Named(naming) if naming.node == NEW_LIST_NAME => create_list(&naming.name),
        Event::Cancelled(node) if node == NEW_LIST_NAME => {
            let mut state = state();
            state.naming_list = false;
            state.list_problem = None;
        }
        Event::Named(naming) if naming.node.starts_with(RENAME_LIST_NAME) => {
            rename_list(&naming.node[RENAME_LIST_NAME.len()..], &naming.name);
        }
        Event::Cancelled(node) if node.starts_with(RENAME_LIST_NAME) => {
            let mut state = state();
            state.renaming_list = None;
            state.list_problem = None;
        }
        Event::Named(naming) if naming.node == NEW_TASK_NAME => {
            if !naming.name.trim().is_empty() && state().naming {
                create(naming.name.trim());
            } else {
                stop_adding();
            }
        }
        Event::Cancelled(node) if node == NEW_TASK_NAME => stop_adding(),
        Event::Named(naming) if naming.node.starts_with(menus::RENAME) => {
            menus::rename(&naming.node[menus::RENAME.len()..], &naming.name);
        }
        Event::Cancelled(node) if node.starts_with(menus::RENAME) => menus::stop_renaming(),
        Event::Chosen(node) if handle_list_menu(&node) => {}
        Event::Chosen(node) => menus::choose(&node),
        Event::Moved(moved) if moved.node == "views" => {
            if let Err(error) = Settings::move_view(&moved.item, moved.position as usize) {
                state().list_problem = Some(match locale::lang() {
                    Lang::En => format!("Couldn't save order. {error}"),
                    Lang::Fr => format!("Impossible d'enregistrer l'ordre. {error}"),
                    Lang::Es => format!("No se pudo guardar el orden. {error}"),
                });
            }
        }
        Event::Moved(moved) if moved.node == MY_LISTS => {
            if let Some(name) = moved.item.strip_prefix("list:") {
                let (_, live) = settings::discover_lists();
                if let Err(error) = Settings::move_list(name, moved.position as usize, &live) {
                    state().list_problem = Some(match locale::lang() {
                        Lang::En => format!("Couldn't save order. {error}"),
                        Lang::Fr => format!("Impossible d'enregistrer l'ordre. {error}"),
                        Lang::Es => format!("No se pudo guardar el orden. {error}"),
                    });
                }
            }
        }
        Event::Selected(target) | Event::Activated(target)
            if !target.node.starts_with(LIST_PREFIX) =>
        {
            choose(&target.item);
        }
        Event::Selected(target) => select(task::of_row(&target.item).to_owned()),
        // Return on a task edits its title.
        Event::Activated(target) => {
            let id = task::of_row(&target.item).to_owned();
            select(id.clone());
            state().focus_title = Some(id);
        }
        Event::Checked(check) if check.node.starts_with(LIST_PREFIX) => {
            complete(&check.item, check.checked);
        }
        Event::Changed(field) => filter(&field.node, field.value),
        _ => {}
    }
}

fn handle_list_menu(node: &str) -> bool {
    if let Some(name) = node.strip_prefix(RENAME_LIST_ITEM) {
        let mut state = state();
        state.renaming_list = Some(name.to_owned());
        state.naming_list = false;
        state.list_problem = None;
        return true;
    }
    if let Some(name) = node.strip_prefix(DEFAULT_LIST_ITEM) {
        if let Err(error) = Settings::set_default_list(name) {
            state().list_problem = Some(match locale::lang() {
                Lang::En => format!("Couldn't set the default list. {error}"),
                Lang::Fr => format!("Impossible de définir la liste par défaut. {error}"),
                Lang::Es => format!("No se pudo fijar la lista predeterminada. {error}"),
            });
        } else {
            state().list_problem = None;
        }
        return true;
    }
    if let Some(name) = node.strip_prefix(DELETE_LIST_ITEM) {
        delete_list(name);
        return true;
    }
    if let Some(rest) = node.strip_prefix(COLOR_LIST_ITEM)
        && let Some((color_id, name)) = rest.split_once(':')
        && let Some(color) = settings::color_named(color_id)
    {
        if let Err(error) = Settings::set_color(name, color) {
            state().list_problem = Some(match locale::lang() {
                Lang::En => format!("Couldn't change the color. {error}"),
                Lang::Fr => format!("Impossible de changer la couleur. {error}"),
                Lang::Es => format!("No se pudo cambiar el color. {error}"),
            });
        } else {
            state().list_problem = None;
        }
        return true;
    }
    false
}

fn create_list(raw: &str) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        let mut state = state();
        state.naming_list = false;
        state.list_problem = None;
        return;
    }
    let name = match settings::check_list_name(trimmed) {
        Ok(name) => name,
        Err(problem) => {
            state().list_problem = Some(problem.to_owned());
            return;
        }
    };
    let (root, live) = settings::discover_lists();
    let ordered = Settings::read().ordered_lists(&live);
    let color = Settings::read().next_color(&ordered);
    let path = format!("{root}/{name}");
    match objects::create_folder(&path) {
        Ok(()) => {
            let _ = Settings::set_color(&name, color);
            let mut state = state();
            state.naming_list = false;
            state.list_problem = None;
            state.choice = Choice::List(name);
        }
        Err(Error::AlreadyExists(_)) => {
            state().list_problem = Some(match locale::lang() {
                Lang::En => format!("A list named \u{201c}{name}\u{201d} already exists."),
                Lang::Fr => format!("Une liste nommée «\u{a0}{name}\u{a0}» existe déjà."),
                Lang::Es => format!("Ya existe una lista llamada «{name}»."),
            });
        }
        Err(error) => {
            let why = reason(&error);
            state().list_problem = Some(match locale::lang() {
                Lang::En => format!("Couldn't create \u{201c}{name}\u{201d}. {why}"),
                Lang::Fr => format!("Impossible de créer «\u{a0}{name}\u{a0}». {why}"),
                Lang::Es => format!("No se pudo crear «{name}». {why}"),
            });
        }
    }
}

fn rename_list(old: &str, raw: &str) {
    let old = old.to_owned();
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == old {
        let mut state = state();
        state.renaming_list = None;
        state.list_problem = None;
        return;
    }
    let new = match settings::check_list_name(trimmed) {
        Ok(name) => name,
        Err(problem) => {
            state().list_problem = Some(problem.to_owned());
            return;
        }
    };
    let (root, _) = settings::discover_lists();
    let from = format!("{root}/{old}");
    let to = format!("{root}/{new}");
    match objects::rename_folder(&from, &to) {
        Ok(()) => {
            let _ = Settings::rename_list(&old, &new);
            let mut state = state();
            state.renaming_list = None;
            state.list_problem = None;
            if state.choice == Choice::List(old.clone()) {
                state.choice = Choice::List(new.clone());
            }
            if state.filters.list == ListFilter::Is(old) {
                state.filters.list = ListFilter::Is(new);
            }
        }
        Err(Error::AlreadyExists(_)) => {
            state().list_problem = Some(match locale::lang() {
                Lang::En => format!("A list named \u{201c}{new}\u{201d} already exists."),
                Lang::Fr => format!("Une liste nommée «\u{a0}{new}\u{a0}» existe déjà."),
                Lang::Es => format!("Ya existe una lista llamada «{new}»."),
            });
        }
        Err(error) => {
            let why = reason(&error);
            state().list_problem = Some(match locale::lang() {
                Lang::En => format!("Couldn't rename \u{201c}{old}\u{201d}. {why}"),
                Lang::Fr => format!("Impossible de renommer «\u{a0}{old}\u{a0}». {why}"),
                Lang::Es => format!("No se pudo renombrar «{old}». {why}"),
            });
        }
    }
}

fn delete_list(name: &str) {
    let (root, _) = settings::discover_lists();
    let path = format!("{root}/{name}");
    match objects::delete_folder(&path) {
        Ok(()) => {
            let _ = Settings::remove_list(name);
            let mut state = state();
            state.renaming_list = None;
            state.list_problem = None;
            if state.choice == Choice::List(name.to_owned()) {
                state.choice = Choice::Today;
            }
            if state.filters.list == ListFilter::Is(name.to_owned()) {
                state.filters.list = ListFilter::Any;
            }
        }
        Err(error) => {
            let why = reason(&error);
            state().list_problem = Some(match locale::lang() {
                Lang::En => format!("Couldn't delete \u{201c}{name}\u{201d}. {why}"),
                Lang::Fr => format!("Impossible de supprimer «\u{a0}{name}\u{a0}». {why}"),
                Lang::Es => format!("No se pudo eliminar «{name}». {why}"),
            });
        }
    }
}

/// Show the task `id` in the details.
fn select(id: String) {
    let mut state = state();
    if state.selected.as_deref() != Some(id.as_str()) {
        state.leave_details();
    }
    // Its details say why, beside your text.
    state.unsaved.take_if(|unsaved| *unsaved == id);
    state.selected = Some(id);
}

/// Switch the list to the view a sidebar item names.
fn choose(item: &str) {
    let choice = if let Some(id) = item.strip_prefix("project:") {
        Choice::Project(id.to_owned())
    } else if let Some(list) = item.strip_prefix("list:") {
        Choice::List(list.to_owned())
    } else if let Some((choice, _, _)) = VIEWS.iter().find(|(_, id, _)| *id == item) {
        choice.clone()
    } else {
        return;
    };
    let mut state = state();
    state.choice = choice;
    state.notice = None;
    state.naming = false;
    state.create_problem = None;
}

/// Change a filter from its input's new value.
fn filter(node: &str, value: Value) {
    let mut state = state();
    match (node, value) {
        ("filter-status", Value::Choice(chosen)) => {
            state.filters.status = chosen.filter(|chosen| chosen != "any");
        }
        ("filter-project", Value::Choice(chosen)) => {
            state.filters.project = match chosen.as_deref() {
                Some("none") => ProjectFilter::Without,
                Some(chosen) => chosen
                    .strip_prefix("is:")
                    .map_or(ProjectFilter::Any, |id| ProjectFilter::Is(id.to_owned())),
                None => ProjectFilter::Any,
            };
        }
        ("filter-assignee", Value::Choice(chosen)) => {
            state.filters.assignee = match chosen.as_deref() {
                Some("none") => AssigneeFilter::Without,
                Some(chosen) => chosen
                    .strip_prefix("is:")
                    .map_or(AssigneeFilter::Any, |name| {
                        AssigneeFilter::Is(name.to_owned())
                    }),
                None => AssigneeFilter::Any,
            };
        }
        ("filter-list", Value::Choice(chosen)) => {
            state.filters.list = match chosen.as_deref() {
                Some("none") => ListFilter::Without,
                Some(chosen) => chosen
                    .strip_prefix("is:")
                    .map_or(ListFilter::Any, |name| ListFilter::Is(name.to_owned())),
                None => ListFilter::Any,
            };
        }
        ("filter-due", Value::Date(day)) => {
            state.filters.due_by = day.and_then(|day| day.parse::<Date>().ok());
        }
        _ => {}
    }
}

/// Create a task named `name`, in the list it was named in: in a project
/// view it joins the project, and in Today or Next 7 days it's due today.
/// It shows selected, with its details beside the list, and the list shows
/// All when the view or the filters would hide it. The page stays where it
/// is. A failed create keeps the field open and says why under it.
fn create(name: &str) {
    let now = Now::read();
    let choice = state().choice.clone();
    let (root, _) = settings::discover_lists();
    let mut properties = serde_json::Map::new();
    if let Choice::Project(id) = &choice {
        match links::link_for(id) {
            Ok(link) => {
                properties.insert("project".to_owned(), json!(link));
            }
            Err(error) => {
                let why = reason(&error);
                state().create_problem = Some(match locale::lang() {
                    Lang::En => format!("Couldn't create \u{201c}{name}\u{201d}. {why}"),
                    Lang::Fr => format!("Impossible de créer «\u{a0}{name}\u{a0}». {why}"),
                    Lang::Es => format!("No se pudo crear «{name}». {why}"),
                });
                return;
            }
        }
    }
    if matches!(choice, Choice::Today | Choice::Week) {
        properties.insert("due".to_owned(), json!(now.today.to_string()));
    }
    let path = settings::target_path_for_new_task(&choice, name);
    let created = objects::create(&NewObject {
        object_type: TASK.to_owned(),
        title: name.to_owned(),
        path,
        body: String::new(),
        properties: serde_json::Value::Object(properties).to_string(),
    });
    let created = match created {
        Ok(created) => created,
        Err(error) => {
            let why = reason(&error);
            state().create_problem = Some(match locale::lang() {
                Lang::En => format!("Couldn't create \u{201c}{name}\u{201d}. {why}"),
                Lang::Fr => format!("Impossible de créer «\u{a0}{name}\u{a0}». {why}"),
                Lang::Es => format!("No se pudo crear «{name}». {why}"),
            });
            return;
        }
    };
    let task = Task::of(&created);
    let mut state = state();
    state.naming = false;
    state.create_problem = None;
    state.notice = None;
    if !views::holds(&state.choice, &task, &now, &root) {
        state.choice = Choice::All;
    }
    if !state.filters.keep(&task, &now, &root) {
        state.filters = Filters::NONE;
    }
    state.leave_details();
    state.selected = Some(task.id);
}

/// Mark the task `row` stands for done, or back to todo, against the
/// revision the list drew it at.
fn complete(row: &str, done: bool) {
    ask_listed(row, Ask::Status(if done { "done" } else { "todo" }));
}

/// Do what `ask` says to the task `row` stands for, against the revision
/// the list drew it at.
fn ask_listed(row: &str, ask: Ask) {
    let Some(revision) = state().listed.get(task::of_row(row)).cloned() else {
        return;
    };
    let notice = self::ask(row, &revision, ask);
    state().notice = notice;
}

/// Do what `ask` says to the task `row` stands for, against `revision`, and
/// say what the list should tell you: nothing when it worked.
fn ask(row: &str, revision: &str, ask: Ask) -> Option<String> {
    match repeat::act(row, revision, ask) {
        Ok(_) => None,
        Err(Error::RevisionConflict(_)) => Some(changed_elsewhere().to_owned()),
        Err(error) => {
            let why = reason(&error);
            Some(match locale::lang() {
                Lang::En => format!("Couldn't change the task: {why}"),
                Lang::Fr => format!("Impossible de modifier la tâche : {why}"),
                Lang::Es => format!("No se pudo modificar la tarea: {why}"),
            })
        }
    }
}

/// A task opened from Files opens as a normal note with an Open task
/// button that jumps straight to it in Tasks.
fn panel(id: &str) -> Vec<Node> {
    let lang = locale::lang();
    let mut view = View::panel("task", Some(lang.pick("Task", "Tâche", "Tarea")));
    if objects::get(id).is_ok() {
        view.button(
            View::ROOT,
            "open-task",
            lang.pick("Open task", "Ouvrir la tâche", "Abrir tarea"),
        );
    }
    view.into_nodes()
}

/// Clicking Open task selects that task in Tasks and opens the Tasks page.
fn panel_event(id: &str, event: Event) {
    if matches!(event, Event::Pressed(ref node) if node == "open-task") {
        let completed = objects::get(id).ok().is_some_and(|object| {
            let mut resolver = links::Resolver::default();
            matches!(
                Task::read(&object, &mut resolver).status.as_str(),
                "done" | "cancelled"
            )
        });
        let mut state = state();
        state.choice = if completed {
            Choice::Completed
        } else {
            Choice::All
        };
        state.filters = Filters::NONE;
        state.selected = Some(id.to_owned());
        drop(state);
        let _ = navigation::open_page(PAGE);
    }
}

/// Why a file's `property` can't be used and how to fix it: with the
/// control that shows it, or in the file when none does.
pub(crate) fn invalid(property: &str, lang: Lang) -> String {
    let said = match property {
        "due" => lang.pick(
            "The due date can't be read. Pick a new one.",
            "L'échéance est illisible. Choisissez-en une autre.",
            "No se puede leer la fecha límite. Elige otra.",
        ),
        "status" => lang.pick(
            "The status can't be read. Pick a new one.",
            "Le statut est illisible. Choisissez-en un autre.",
            "No se puede leer el estado. Elige otro.",
        ),
        "priority" => lang.pick(
            "The priority can't be read. Pick a new one.",
            "La priorité est illisible. Choisissez-en une autre.",
            "No se puede leer la prioridad. Elige otra.",
        ),
        "project" => lang.pick(
            "The project can't be read. Pick a new one.",
            "Le projet est illisible. Choisissez-en un autre.",
            "No se puede leer el proyecto. Elige otro.",
        ),
        "repeat" => repeats::controls::unreadable(lang),
        "assignee" => lang.pick(
            "The assignee can't be read. Enter a new one.",
            "Le nom du responsable est illisible. Saisissez-en un autre.",
            "No se puede leer el responsable. Escribe otro.",
        ),
        _ => {
            return match lang {
                Lang::En => {
                    format!("\u{201c}{property}\u{201d} can't be read. Fix it in the file.")
                }
                Lang::Fr => format!(
                    "«\u{a0}{property}\u{a0}» est illisible. Corrigez cette valeur dans le fichier."
                ),
                Lang::Es => {
                    format!("No se puede leer «{property}». Corrígelo en el archivo.")
                }
            };
        }
    };
    said.to_owned()
}

/// Why a call failed, in words.
fn reason(error: &Error) -> String {
    let lang = locale::lang();
    match error {
        Error::RevisionConflict(_) => changed_elsewhere().to_owned(),
        Error::InvalidProperty(problem) => invalid(&problem.property, lang),
        Error::AlreadyExists(path) => match lang {
            Lang::En => format!("{path} already exists."),
            Lang::Fr => format!("{path} existe déjà."),
            Lang::Es => format!("{path} ya existe."),
        },
        Error::NotFound(_) => lang
            .pick(
                "It isn't in the workspace anymore.",
                "Cet élément n'est plus dans l'espace.",
                "Ya no está en el espacio.",
            )
            .to_owned(),
        Error::Failed(message) => message.clone(),
        Error::CapabilityNotDeclared(_) => lang
            .pick(
                "Noura doesn't have permission for that.",
                "Noura n'a pas l'autorisation pour cela.",
                "Noura no tiene permiso para eso.",
            )
            .to_owned(),
        _ => lang
            .pick(
                "Noura couldn't finish that. Try again.",
                "Noura n'a pas pu terminer cette action. Réessayez.",
                "Noura no pudo completar eso. Inténtalo de nuevo.",
            )
            .to_owned(),
    }
}

plugin_sdk::export!(Tasks);

#[cfg(test)]
mod tests {
    use plugin_sdk::locale::Lang;

    use super::invalid;

    #[test]
    fn an_invalid_value_names_its_field_and_what_to_do() {
        assert_eq!(
            invalid("due", Lang::En),
            "The due date can't be read. Pick a new one."
        );
        assert_eq!(
            invalid("due", Lang::Fr),
            "L'échéance est illisible. Choisissez-en une autre."
        );
        assert_eq!(
            invalid("due", Lang::Es),
            "No se puede leer la fecha límite. Elige otra."
        );
        // No control shows it, so the file is where to fix it.
        assert_eq!(
            invalid("created", Lang::En),
            "\u{201c}created\u{201d} can't be read. Fix it in the file."
        );
    }
}
