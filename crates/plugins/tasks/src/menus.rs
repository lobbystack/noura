//! A task row's menu in the Tasks views: Open, Open in new tab, Rename…,
//! Mark as done or Mark as not done, and Move to Trash. Rename shows a
//! name field in the row and saves the name against the task's latest
//! revision; Move to Trash asks Noura to move the file to the trash as
//! the file tree does.

use plugin_sdk::{
    Error, View,
    locale::{self, Lang},
    navigation::{self, Placement},
    objects,
};

use crate::{ask_listed, complete, reason, repeat::Ask, state, task::Task};

/// The name field a row shows while you rename its task, before the task's
/// ID.
pub(crate) const RENAME: &str = "rename-task:";

/// Give the row at `item` its menu, or the rename field while you rename
/// its task.
pub(crate) fn add(view: &mut View, item: u32, task: &Task, renaming: bool) {
    let lang = locale::lang();
    if renaming {
        view.name_field(
            item,
            &format!("{RENAME}{}", task.id),
            lang.pick("Task name", "Nom de la tâche", "Nombre de la tarea"),
            &task.title,
        );
        return;
    }
    let id = &task.id;
    let menu_label = match lang {
        Lang::En => format!("Actions for {}", task.title),
        Lang::Fr => format!("Actions pour {}", task.title),
        Lang::Es => format!("Acciones para {}", task.title),
    };
    let menu = view.menu(item, &format!("menu:{id}"), &menu_label);
    view.menu_item(
        menu,
        &format!("open:{id}"),
        lang.pick("Open", "Ouvrir", "Abrir"),
        true,
    );
    view.menu_item(
        menu,
        &format!("open-new:{id}"),
        lang.pick(
            "Open in new tab",
            "Ouvrir dans un nouvel onglet",
            "Abrir en pestaña nueva",
        ),
        true,
    );
    view.separator(menu, &format!("gap-open:{id}"));
    view.menu_item(
        menu,
        &format!("rename:{id}"),
        lang.pick("Rename\u{2026}", "Renommer\u{2026}", "Renombrar\u{2026}"),
        true,
    );
    if task.done() {
        view.menu_item(
            menu,
            &format!("undone:{id}"),
            lang.pick(
                "Mark as not done",
                "Marquer comme non terminée",
                "Marcar como pendiente",
            ),
            true,
        );
    } else {
        view.menu_item(
            menu,
            &format!("done:{}", task.row()),
            lang.pick(
                "Mark as done",
                "Marquer comme terminée",
                "Marcar como hecha",
            ),
            true,
        );
        if task.stands.is_some() {
            view.menu_item(
                menu,
                &format!("skip:{}", task.row()),
                skip_label(lang),
                true,
            );
        }
    }
    view.separator(menu, &format!("gap-trash:{id}"));
    view.menu_item(
        menu,
        &format!("trash:{id}"),
        lang.pick(
            "Move to Trash",
            "Mettre à la corbeille",
            "Mover a la papelera",
        ),
        true,
    );
}

/// What passes over the date a repeating task stands at.
pub(crate) fn skip_label(lang: Lang) -> &'static str {
    lang.pick("Skip", "Passer", "Omitir")
}

/// Do what the menu item with the node ID `node` says.
pub(crate) fn choose(node: &str) {
    let Some((action, id)) = node.split_once(':') else {
        return;
    };
    match action {
        "open" => open(id, Placement::Preview),
        "open-new" => open(id, Placement::NewTab),
        "rename" => {
            let mut state = state();
            state.renaming = Some(id.to_owned());
            state.rename_problem = None;
            state.selected = Some(id.to_owned());
        }
        "done" => complete(id, true),
        "undone" => complete(id, false),
        "skip" => ask_listed(id, Ask::Skip),
        "trash" => trash(id),
        _ => {}
    }
}

fn open(id: &str, placement: Placement) {
    state().selected = Some(id.to_owned());
    if let Err(error) = navigation::open_object(id, placement) {
        let why = reason(&error);
        state().notice = Some(match locale::lang() {
            Lang::En => format!("Couldn't open the task: {why}"),
            Lang::Fr => format!("Impossible d'ouvrir la tâche : {why}"),
            Lang::Es => format!("No se pudo abrir la tarea: {why}"),
        });
    }
}

/// Ask Noura to move the task to the trash, which saves what you typed in
/// it first, closes its tabs and says where the file went.
fn trash(id: &str) {
    stop_renaming();
    if let Err(error) = navigation::trash_object(id) {
        let why = reason(&error);
        state().notice = Some(match locale::lang() {
            Lang::En => format!("Couldn't move the task to the trash: {why}"),
            Lang::Fr => format!("Impossible de mettre la tâche à la corbeille : {why}"),
            Lang::Es => format!("No se pudo mover la tarea a la papelera: {why}"),
        });
    }
}

/// Stop renaming, keeping the task's name.
pub(crate) fn stop_renaming() {
    let mut state = state();
    state.renaming = None;
    state.rename_problem = None;
}

/// Rename the task `id` to `name`, which you typed in its row. An empty or
/// unchanged name keeps the old one. A rename that fails keeps the field open
/// and says why.
pub(crate) fn rename(id: &str, name: &str) {
    let renamed = rename_task(id, name);
    let mut state = state();
    if renamed.is_ok() && state.renaming.as_deref() == Some(id) {
        state.renaming = None;
    }
    state.rename_problem = renamed.err();
}

/// Rename the task `id` to `name`, in the folder it is in, against its
/// latest revision: its file takes the name, and its stable ID stays. An
/// empty or unchanged name keeps the old one. Says why when it fails.
pub(crate) fn rename_task(id: &str, name: &str) -> Result<(), String> {
    let lang = locale::lang();
    let name = name.trim();
    let latest = objects::get(id).map_err(|error| {
        let why = reason(&error);
        match lang {
            Lang::En => format!("Couldn't rename the task: {why}"),
            Lang::Fr => format!("Impossible de renommer la tâche : {why}"),
            Lang::Es => format!("No se pudo renombrar la tarea: {why}"),
        }
    })?;
    if name.is_empty() || name == latest.title {
        return Ok(());
    }
    if let Some(problem) = refused(name) {
        return Err(problem.to_owned());
    }
    let path = match latest.path.rsplit_once('/') {
        Some((folder, _)) => format!("{folder}/{name}.md"),
        None => format!("{name}.md"),
    };
    match objects::move_to(id, &latest.revision, &path) {
        Ok(_) => Ok(()),
        Err(Error::AlreadyExists(_)) => Err(match lang {
            Lang::En => {
                format!("Something named \u{201c}{name}\u{201d} is already in this folder.")
            }
            Lang::Fr => {
                format!("Un élément nommé «\u{a0}{name}\u{a0}» existe déjà dans ce dossier.")
            }
            Lang::Es => format!("Ya hay algo llamado «{name}» en esta carpeta."),
        }),
        Err(error) => Err({
            let why = reason(&error);
            match lang {
                Lang::En => format!("Couldn't rename \u{201c}{}\u{201d}: {why}", latest.title),
                Lang::Fr => format!(
                    "Impossible de renommer «\u{a0}{}\u{a0}» : {why}",
                    latest.title
                ),
                Lang::Es => format!("No se pudo renombrar «{}»: {why}", latest.title),
            }
        }),
    }
}

/// Why `name` can't name a task's file, as the file tree says it.
pub(crate) fn refused(name: &str) -> Option<&'static str> {
    let lang = locale::lang();
    const FORBIDDEN: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
    if name.contains(FORBIDDEN) {
        Some(lang.pick(
            "Names can't contain \\ / : * ? \" < > or |.",
            "Les noms ne peuvent pas contenir \\ / : * ? \" < > ni |.",
            "Los nombres no pueden contener \\ / : * ? \" < > ni |.",
        ))
    } else if name.starts_with('.') {
        Some(lang.pick(
            "Names can't start with a dot.",
            "Les noms ne peuvent pas commencer par un point.",
            "Los nombres no pueden empezar por un punto.",
        ))
    } else if name.chars().any(char::is_control) {
        Some(lang.pick(
            "Names can't contain control characters.",
            "Les noms ne peuvent pas contenir de caractères de contrôle.",
            "Los nombres no pueden contener caracteres de control.",
        ))
    } else {
        None
    }
}
