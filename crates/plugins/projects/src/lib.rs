//! The Projects plugin. It registers the `project` object type with
//! today's statuses and adds the Projects page, with projects listed in
//! the sidebar and the chosen project shown full-page with a status
//! picker, a Board | List | Files view switcher, and quick access to its
//! overview note. Opening a project's Markdown file directly in the note
//! editor shows a lightweight inspector panel beside the overview.
//!
//! Projects reads and changes tasks only through the Tasks plugin's
//! commands, which keep each card's place in its task's file. Other
//! plugins create and change projects through its `create` and `update`
//! commands, which [`commands`] documents, and AI assistants list, create
//! and change them through its tools, which [`tools`] lists.
//!
//! Build it with `crates/plugin-sdk/build-plugins.sh`, then install the
//! folder holding `plugin.toml` and the built `projects_plugin.wasm`.

mod commands;
mod dates;
mod names;
mod order;
mod panel;
mod project;
mod tasks;
mod tools;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
};

use plugin_sdk::{
    Command, Error, Event, Icon, Node, ObjectType, Page, Plugin, Tool, View, objects,
};
use serde_json::{Map, json};

use panel::ProjectTab;
use project::{PLANNED, PROJECT, Project, SCHEMA, status_color};

/// The Projects page.
pub(crate) const PAGE: &str = "projects";

/// What a page or a panel shows when a write met a file that changed
/// since.
const CHANGED_ELSEWHERE: &str = "It changed elsewhere. Showing the latest version.";

/// What the Projects page shows, between calls.
struct State {
    /// The name field for a new project is open.
    naming: bool,
    /// Why the last create failed, while the field stays open.
    naming_problem: Option<String>,
    /// The project shown on the Projects page, by stable ID.
    selected: Option<String>,
    /// The active tab on the Projects page (`Board` | `List` | `Files`).
    tab: ProjectTab,
    /// What each project's view remembers, by stable ID.
    panels: BTreeMap<String, panel::Remembered>,
}

static STATE: Mutex<State> = Mutex::new(State {
    naming: false,
    naming_problem: None,
    selected: None,
    tab: ProjectTab::Board,
    panels: BTreeMap::new(),
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|error| error.into_inner())
}

struct Projects;

impl Plugin for Projects {
    fn object_types() -> Vec<ObjectType> {
        vec![ObjectType {
            name: PROJECT.into(),
            schema: SCHEMA.into(),
        }]
    }

    fn pages() -> Vec<Page> {
        vec![Page {
            id: PAGE.into(),
            title: "Projects".into(),
        }]
    }

    fn sidebar(_page: String) -> Vec<Node> {
        sidebar()
    }

    fn render(_page: String) -> Vec<Node> {
        page()
    }

    fn handle_event(_page: String, event: Event) {
        handle(event);
    }

    fn render_panel(object: String) -> Vec<Node> {
        panel::render_inspector(&object)
    }

    fn handle_panel_event(object: String, event: Event) {
        panel::handle(&object, event);
    }

    fn commands() -> Vec<Command> {
        let offered = |id: &str, title: &str| Command {
            id: id.into(),
            title: title.into(),
            palette: false,
            plugins: true,
        };
        vec![
            offered("create", "Create a project"),
            offered("update", "Update a project"),
        ]
    }

    fn run_command(id: String, input: String) -> Result<String, String> {
        commands::run(&id, &input)
    }

    fn tools() -> Vec<Tool> {
        tools::tools()
    }

    fn call_tool(name: String, arguments: String) -> Result<String, String> {
        tools::call(&name, &arguments)
    }
}

/// Every project in the workspace, by title, then stable ID, then path,
/// each stable ID once: two items with one node ID would stop the page
/// from drawing.
fn projects() -> Result<Vec<Project>, Error> {
    let mut projects: Vec<Project> = objects::list(PROJECT)?.iter().map(Project::of).collect();
    projects.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.id.cmp(&b.id))
            .then_with(|| a.path.cmp(&b.path))
    });
    let mut seen = BTreeSet::new();
    projects.retain(|project| seen.insert(project.id.clone()));
    Ok(projects)
}

/// `count` tasks, in words.
pub(crate) fn task_count(count: usize) -> String {
    match count {
        1 => "1 task".to_owned(),
        count => format!("{count} tasks"),
    }
}

/// Pick the active project: the user's current choice when it still exists,
/// or else the first active project, or else the first project.
fn active_project(list: &[Project]) -> Option<String> {
    let mut state = state();
    if let Some(selected) = state
        .selected
        .as_ref()
        .filter(|selected| list.iter().any(|project| project.id == **selected))
    {
        return Some(selected.clone());
    }
    let chosen = list
        .iter()
        .find(|project| project.status == "active")
        .or_else(|| list.first())
        .map(|project| project.id.clone());
    state.selected.clone_from(&chosen);
    chosen
}

/// The Projects sidebar section: every project with its status color dot
/// and open task count, plus New project. Returns nothing when there are
/// no projects yet, so the empty Projects page stays uncluttered.
fn sidebar() -> Vec<Node> {
    let Ok(list) = projects() else {
        return Vec::new();
    };
    if list.is_empty() {
        return Vec::new();
    }
    let mut view = View::panel("sidebar", Some("Projects"));
    let selected = active_project(&list);
    let counts = tasks::list(None).ok().map(|tasks| {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for task in tasks {
            if let Some(project) = task.project {
                *counts.entry(project).or_default() += 1;
            }
        }
        counts
    });

    let items = view.list(View::ROOT, "sidebar-projects", "Projects");
    for project in &list {
        let detail = counts
            .as_ref()
            .and_then(|counts| counts.get(&project.id).copied())
            .filter(|&count| count > 0)
            .map(|count| count.to_string());
        let row = view.item(items, &project.id, &project.title, detail.as_deref());
        view.color(row, status_color(&project.status));
    }
    if let Some(selected) = selected.as_deref() {
        view.select(items, selected);
    }
    view.button(View::ROOT, "sidebar-new-project", "New project");
    let state = state();
    if state.naming {
        view.name_field(
            View::ROOT,
            "sidebar-new-project-name",
            "New project name",
            "",
        );
        if let Some(problem) = &state.naming_problem {
            view.text(View::ROOT, "sidebar-new-project-problem", problem);
        }
    }
    view.into_nodes()
}

/// The Projects page: shows the selected project full-page, or a calm
/// empty state when the workspace has no projects yet.
fn page() -> Vec<Node> {
    let list = match projects() {
        Ok(list) => list,
        Err(error) => {
            let mut view = View::panel("root", Some("Projects"));
            view.text(
                View::ROOT,
                "problem",
                &format!("Noura couldn't list the projects: {}", reason(&error)),
            );
            return view.into_nodes();
        }
    };
    let Some(selected) = active_project(&list) else {
        let mut view = View::panel("root", Some("Projects"));
        let heading = view.page_heading(View::ROOT, "title", "Projects", None, Some(Icon::Folder));
        view.button(heading, "new-project", "New project");
        let state = state();
        if state.naming {
            view.name_field(View::ROOT, "new-project-name", "New project name", "");
            if let Some(problem) = &state.naming_problem {
                view.text(View::ROOT, "new-project-problem", problem);
            }
        }
        view.empty_state(
            View::ROOT,
            "empty",
            "No projects",
            Some("Create a project to organize tasks, notes, and files."),
            Some(Icon::Folder),
        );
        return view.into_nodes();
    };
    let tab = state().tab;
    panel::render_workspace(&selected, tab)
}

/// Open the name field for a new project.
fn start_naming() {
    let mut state = state();
    state.naming = true;
    state.naming_problem = None;
}

fn stop_naming() {
    let mut state = state();
    state.naming = false;
    state.naming_problem = None;
}

fn handle(event: Event) {
    match &event {
        Event::Pressed(node) if matches!(node.as_str(), "new-project" | "sidebar-new-project") => {
            start_naming();
            return;
        }
        // A name reaches the field's plugin once; another for a field
        // that closed names nothing.
        Event::Named(naming)
            if matches!(
                naming.node.as_str(),
                "new-project-name" | "sidebar-new-project-name"
            ) =>
        {
            if !naming.name.trim().is_empty() && state().naming {
                create(naming.name.trim());
            } else {
                stop_naming();
            }
            return;
        }
        Event::Cancelled(node)
            if matches!(
                node.as_str(),
                "new-project-name" | "sidebar-new-project-name"
            ) =>
        {
            stop_naming();
            return;
        }
        Event::Selected(target) | Event::Activated(target) if target.node == "sidebar-projects" => {
            state().selected = Some(target.item.clone());
            return;
        }
        _ => {}
    }

    let selected = state().selected.clone();
    if let Some(project) = selected {
        panel::handle(&project, event);
    }
}

/// Create a project named `name` in a folder of its own, planned, and
/// select it in the Projects workspace. A failed create keeps the field
/// open and says why.
fn create(name: &str) {
    let mut properties = Map::new();
    properties.insert("status".to_owned(), json!(PLANNED));
    let created = match commands::new_project(name, "", properties) {
        Ok(created) => created,
        Err(error) => {
            state().naming_problem = Some(format!(
                "Couldn't create \u{201c}{name}\u{201d}. {}",
                reason(&error)
            ));
            return;
        }
    };
    let mut state = state();
    state.naming = false;
    state.naming_problem = None;
    state.selected = Some(created.id);
    state.tab = ProjectTab::Board;
}

/// Why a call failed, in words.
fn reason(error: &Error) -> String {
    match error {
        Error::RevisionConflict(_) => CHANGED_ELSEWHERE.to_owned(),
        Error::InvalidProperty(problem) => format!(
            "{} doesn't fit the project fields: {}.",
            problem.property, problem.code
        ),
        Error::AlreadyExists(path) => format!("{path} already exists."),
        Error::NotFound(_) => "It isn't in the workspace anymore.".to_owned(),
        Error::Failed(message) => message.clone(),
        Error::CapabilityNotDeclared(capability) => {
            format!("Projects isn't allowed the {capability} capability.")
        }
        Error::IdentityConflict(_) => "More than one file holds this project's ID.".to_owned(),
        _ => "Noura couldn't finish it.".to_owned(),
    }
}

plugin_sdk::export!(Projects);
