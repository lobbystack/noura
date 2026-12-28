//! The Projects plugin. It registers the `project` object type with
//! today's statuses and adds the Projects page, with projects listed in
//! the sidebar and the chosen project shown full-page with a status
//! picker, a Board | List | Files view switcher, and quick access to its
//! overview note. Opening a project's Markdown file directly in the note
//! editor shows Open project in the note's header.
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
    Command, Error, Event, Icon, Node, ObjectType, Page, Plugin, Tool, View,
    buttons::Icon as ButtonIcon,
    locale::{self, Lang},
    navigation, objects,
};
use serde_json::{Map, json};

use panel::ProjectTab;
use project::{PLANNED, PROJECT, Project, SCHEMA, status_color};

/// The Projects page.
pub(crate) const PAGE: &str = "projects";

/// The name field a row of the sidebar shows while you rename its project,
/// before the project's ID.
const RENAME: &str = "rename-project:";

/// What a page or a panel shows when a write met a file that changed
/// since.
pub(crate) fn changed_elsewhere() -> &'static str {
    locale::lang().pick(
        "It changed elsewhere. Showing the latest version.",
        "Cet élément a été modifié ailleurs. Affichage de la dernière version.",
        "Cambió en otro lugar. Mostrando la última versión.",
    )
}

/// What the Projects page shows, between calls.
struct State {
    /// The name field for a new project is open.
    naming: bool,
    /// Why the last create failed, while the field stays open.
    naming_problem: Option<String>,
    /// The project shown on the Projects page, by stable ID.
    selected: Option<String>,
    /// The project being renamed from the sidebar, by stable ID.
    renaming: Option<String>,
    /// The active tab on the Projects page (`Board` | `List` | `Files`).
    tab: ProjectTab,
    /// What each project's view remembers, by stable ID.
    panels: BTreeMap<String, panel::Remembered>,
}

static STATE: Mutex<State> = Mutex::new(State {
    naming: false,
    naming_problem: None,
    selected: None,
    renaming: None,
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
            title: locale::lang()
                .pick("Projects", "Projets", "Proyectos")
                .into(),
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
        let lang = locale::lang();
        let offered = |id: &str, title: &str| Command {
            id: id.into(),
            title: title.into(),
            palette: false,
            plugins: true,
        };
        vec![
            Command {
                id: "new-project".into(),
                title: lang
                    .pick("New project", "Nouveau projet", "Nuevo proyecto")
                    .into(),
                palette: true,
                plugins: false,
            },
            offered(
                "create",
                lang.pick("Create a project", "Créer un projet", "Crear un proyecto"),
            ),
            offered(
                "update",
                lang.pick(
                    "Update a project",
                    "Mettre à jour un projet",
                    "Actualizar un proyecto",
                ),
            ),
        ]
    }

    fn run_command(id: String, input: String) -> Result<String, String> {
        if id == "new-project" {
            start_naming();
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
/// and open task count, then New project. Returns nothing when there are no
/// projects yet: the empty Projects page offers New project itself.
fn sidebar() -> Vec<Node> {
    let lang = locale::lang();
    let Ok(list) = projects() else {
        return Vec::new();
    };
    if list.is_empty() {
        return Vec::new();
    }
    let projects_label = lang.pick("Projects", "Projets", "Proyectos");
    let mut view = View::panel("sidebar", Some(projects_label));
    let selected = active_project(&list);
    let counts = tasks::list().ok().map(|tasks| {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for task in tasks.iter() {
            if let Some(project) = &task.project {
                *counts.entry(project.clone()).or_default() += 1;
            }
        }
        counts
    });

    let renaming = state().renaming.clone();
    let items = view.list(View::ROOT, "sidebar-projects", projects_label);
    for project in &list {
        let detail = counts
            .as_ref()
            .and_then(|counts| counts.get(&project.id).copied())
            .filter(|&count| count > 0)
            .map(|count| count.to_string());
        let row = view.item(items, &project.id, &project.title, detail.as_deref());
        view.color(row, status_color(&project.status));
        if renaming.as_ref() == Some(&project.id) {
            view.name_field(
                row,
                &format!("{RENAME}{}", project.id),
                lang.pick("Project name", "Nom du projet", "Nombre del proyecto"),
                &project.title,
            );
        } else {
            let menu = view.menu(
                row,
                &format!("sidebar-project-menu:{}", project.id),
                lang.pick(
                    "Project options",
                    "Options du projet",
                    "Opciones del proyecto",
                ),
            );
            view.menu_item(
                menu,
                &format!("sidebar-open:{}", project.id),
                lang.pick(
                    "Open overview note",
                    "Ouvrir la note d'aperçu",
                    "Abrir nota de resumen",
                ),
                true,
            );
            view.menu_item(
                menu,
                &format!("sidebar-rename:{}", project.id),
                lang.pick("Rename", "Renommer", "Renombrar"),
                true,
            );
            view.separator(menu, &format!("sidebar-project-sep:{}", project.id));
            view.menu_item(
                menu,
                &format!("sidebar-delete:{}", project.id),
                lang.pick("Delete", "Supprimer", "Eliminar"),
                true,
            );
        }
    }
    if let Some(selected) = selected.as_deref() {
        view.select(items, selected);
    }
    new_project_field(&mut view);
    new_project_button(&mut view, View::ROOT);
    new_project_problem(&mut view);
    view.into_nodes()
}

/// New project in `parent`: the sidebar, or the empty page's heading.
fn new_project_button(view: &mut View, parent: u32) {
    view.icon_button(
        parent,
        "new-project",
        locale::lang().pick("New project", "Nouveau projet", "Nuevo proyecto"),
        ButtonIcon::Create,
    );
}

/// The new project's name field, while it is open.
fn new_project_field(view: &mut View) {
    if state().naming {
        view.name_field(
            View::ROOT,
            "new-project-name",
            locale::lang().pick(
                "New project name",
                "Nom du nouveau projet",
                "Nombre del nuevo proyecto",
            ),
            "",
        );
    }
}

/// Why the last create failed, while the name field is open.
fn new_project_problem(view: &mut View) {
    let state = state();
    if let Some(problem) = state.naming_problem.as_ref().filter(|_| state.naming) {
        view.text(View::ROOT, "new-project-problem", problem);
    }
}

/// The Projects page: shows the selected project full-page, or a calm
/// empty state that offers New project when the workspace has no projects
/// yet.
fn page() -> Vec<Node> {
    let lang = locale::lang();
    let projects_label = lang.pick("Projects", "Projets", "Proyectos");
    let list = match projects() {
        Ok(list) => list,
        Err(error) => {
            let mut view = View::panel("root", Some(projects_label));
            let why = reason(&error);
            let msg = match lang {
                Lang::En => format!("Noura couldn't list the projects: {why}"),
                Lang::Fr => format!("Noura n'a pas pu lister les projets : {why}"),
                Lang::Es => format!("Noura no pudo listar los proyectos: {why}"),
            };
            view.text(View::ROOT, "problem", &msg);
            return view.into_nodes();
        }
    };
    let Some(selected) = active_project(&list) else {
        let mut view = View::panel("root", Some(projects_label));
        let heading = view.page_heading(
            View::ROOT,
            "title",
            projects_label,
            None,
            Some(Icon::Folder),
        );
        new_project_button(&mut view, heading);
        new_project_field(&mut view);
        new_project_problem(&mut view);
        view.empty_state(
            View::ROOT,
            "empty",
            lang.pick("No projects", "Aucun projet", "No hay proyectos"),
            Some(lang.pick(
                "Create a project to organize tasks, notes, and files.",
                "Créez un projet pour organiser vos tâches, notes et fichiers.",
                "Crea un proyecto para organizar tareas, notas y archivos.",
            )),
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
        Event::Pressed(node) if node == "new-project" => {
            state().renaming = None;
            start_naming();
            return;
        }
        // A name reaches the field's plugin once; another for a field
        // that closed names nothing.
        Event::Named(naming) if naming.node == "new-project-name" => {
            if !naming.name.trim().is_empty() && state().naming {
                create(naming.name.trim());
            } else {
                stop_naming();
            }
            return;
        }
        Event::Cancelled(node) if node == "new-project-name" => {
            stop_naming();
            return;
        }
        Event::Named(naming) if naming.node.starts_with(RENAME) => {
            let id = naming.node[RENAME.len()..].to_owned();
            {
                let mut state = state();
                if state.renaming.as_ref() == Some(&id) {
                    state.renaming = None;
                }
            }
            let clean = names::file_name(naming.name.trim());
            if clean.is_empty() {
                return;
            }
            let object = match objects::get(&id) {
                Ok(object) => object,
                Err(error) => {
                    let why = reason(&error);
                    panel::set_notice(
                        &id,
                        match locale::lang() {
                            Lang::En => format!("Couldn't rename the project: {why}"),
                            Lang::Fr => format!("Impossible de renommer le projet : {why}"),
                            Lang::Es => format!("No se pudo renombrar el proyecto: {why}"),
                        },
                    );
                    return;
                }
            };
            let new_path = match object.path.rsplit_once('/') {
                Some((parent, _)) => format!("{parent}/{clean}.md"),
                None => format!("{clean}.md"),
            };
            if new_path != object.path
                && let Err(error) = objects::move_to(&id, &object.revision, &new_path)
            {
                let why = reason(&error);
                panel::set_notice(
                    &id,
                    match locale::lang() {
                        Lang::En => format!("Couldn't rename the project: {why}"),
                        Lang::Fr => format!("Impossible de renommer le projet : {why}"),
                        Lang::Es => format!("No se pudo renombrar el proyecto: {why}"),
                    },
                );
            }
            return;
        }
        Event::Cancelled(node) if node.starts_with(RENAME) => {
            state().renaming = None;
            return;
        }
        Event::Chosen(node) => {
            if let Some(id) = node.strip_prefix("sidebar-open:") {
                let _ = navigation::open_object(id, navigation::Placement::Preview);
                return;
            }
            if let Some(id) = node.strip_prefix("sidebar-rename:") {
                let mut s = state();
                s.renaming = Some(id.to_owned());
                s.naming = false;
                return;
            }
            if let Some(id) = node.strip_prefix("sidebar-delete:") {
                {
                    let mut s = state();
                    s.selected = Some(id.to_owned());
                    s.renaming = None;
                }
                panel::start_delete(id);
                return;
            }
        }
        Event::Selected(target) | Event::Activated(target) if target.node == "sidebar-projects" => {
            let mut s = state();
            s.selected = Some(target.item.clone());
            s.renaming = None;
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
            let why = reason(&error);
            state().naming_problem = Some(match locale::lang() {
                Lang::En => format!("Couldn't create \u{201c}{name}\u{201d}. {why}"),
                Lang::Fr => format!("Impossible de créer «\u{a0}{name}\u{a0}». {why}"),
                Lang::Es => format!("No se pudo crear «{name}». {why}"),
            });
            return;
        }
    };
    let mut state = state();
    state.naming = false;
    state.naming_problem = None;
    state.selected = Some(created.id);
    state.tab = ProjectTab::Board;
}

/// Why a file's `property` can't be used and how to fix it: with the
/// control that shows it, or in the file when none does.
pub(crate) fn invalid(property: &str, lang: Lang) -> String {
    let said = match property {
        "status" => lang.pick(
            "The status can't be read. Pick a new one.",
            "Le statut est illisible. Choisissez-en un autre.",
            "No se puede leer el estado. Elige otro.",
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
                "Cet élément n'est plus dans l'espace de travail.",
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
        Error::IdentityConflict(_) => lang
            .pick(
                "More than one file holds this project's ID.",
                "Plusieurs fichiers portent l'identifiant de ce projet.",
                "Más de un archivo tiene el ID de este proyecto.",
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

plugin_sdk::export!(Projects);

#[cfg(test)]
mod tests {
    use plugin_sdk::locale::Lang;

    use super::invalid;

    #[test]
    fn an_invalid_value_names_its_field_and_what_to_do() {
        assert_eq!(
            invalid("status", Lang::En),
            "The status can't be read. Pick a new one."
        );
        assert_eq!(
            invalid("status", Lang::Fr),
            "Le statut est illisible. Choisissez-en un autre."
        );
        assert_eq!(
            invalid("status", Lang::Es),
            "No se puede leer el estado. Elige otro."
        );
        // No control shows it, so the file is where to fix it.
        assert_eq!(
            invalid("created", Lang::En),
            "\u{201c}created\u{201d} can't be read. Fix it in the file."
        );
    }
}
