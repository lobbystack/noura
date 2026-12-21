//! The Orbs page's sidebar section: Home (when custom Orbs exist), custom
//! Orbs with avatar, status dot, and context menu, and New orb. The
//! internal default Orb is never shown here.

use plugin_sdk::{
    Event, Node, View,
    ai::{self, Orb, OrbChanges, OrbRunStatus, OrbState},
    locale,
};

use crate::{State, look, reason};

const HOME_LIST: &str = "orbs-home";
const HOME_ITEM: &str = "home";
const NEW_ORB: &str = "new-orb";
const ORB_NAME: &str = "orb-new-name";
const ORB_RENAME: &str = "orb-rename";
pub(crate) const ORBS: &str = "orbs";

const ORB_MENU_SETTINGS: &str = "orb-menu-settings:";
const ORB_MENU_RENAME: &str = "orb-menu-rename:";
const ORB_MENU_RUN: &str = "orb-menu-run:";
const ORB_MENU_REVIEW: &str = "orb-menu-review:";
const ORB_MENU_PAUSE: &str = "orb-menu-pause:";
const ORB_MENU_RESUME: &str = "orb-menu-resume:";
const ORB_MENU_DELETE: &str = "orb-menu-delete:";

fn failed(orb: &Orb) -> bool {
    ai::orb_runs(&orb.id, 1)
        .ok()
        .and_then(|runs| runs.into_iter().next())
        .is_some_and(|run| run.status == OrbRunStatus::Failed)
}

pub(crate) fn sidebar(state: &State) -> Vec<Node> {
    let lang = locale::lang();
    let mut view = View::panel("orbs-sidebar", Some("Orbs"));
    match look::custom_orbs() {
        Ok(orbs) if !orbs.is_empty() => {
            let home_list = view.list(
                View::ROOT,
                HOME_LIST,
                lang.pick("Overview", "Vue d'ensemble", "Resumen"),
            );
            view.open_on_click(home_list);
            view.item(
                home_list,
                HOME_ITEM,
                lang.pick("Home", "Accueil", "Inicio"),
                None,
            );
            if state.home && state.orb.is_none() {
                view.select(home_list, HOME_ITEM);
            }

            let list = view.list(View::ROOT, ORBS, "Orbs");
            view.open_on_click(list);
            for orb in &orbs {
                let item = view.item(list, &orb.id, &orb.title, None);
                view.avatar(item, look::avatar(orb));
                if let Some((label, color)) = look::status(orb, failed(orb)) {
                    view.status(item, label, color);
                }
                if state
                    .renaming_orb
                    .as_ref()
                    .is_some_and(|(renaming, _)| renaming == &orb.id)
                {
                    view.name_field(
                        item,
                        ORB_RENAME,
                        lang.pick("Orb name", "Nom de l'Orb", "Nombre del Orb"),
                        &orb.title,
                    );
                } else {
                    draw_orb_menu(&mut view, item, orb);
                }
            }
            if let Some(shown_orb) = state.orb.as_deref()
                && orbs.iter().any(|orb| orb.id == shown_orb)
            {
                view.select(list, shown_orb);
            }
        }
        Ok(_) => {}
        Err(error) => {
            view.text(View::ROOT, "orbs-problem", &reason(&error));
        }
    }
    if state.naming {
        view.name_field(
            View::ROOT,
            ORB_NAME,
            lang.pick("Orb name", "Nom de l'Orb", "Nombre del Orb"),
            "",
        );
    }
    view.button(
        View::ROOT,
        NEW_ORB,
        lang.pick("New orb", "Nouvel Orb", "Nuevo Orb"),
    );

    if let Some(notice) = &state.sidebar_notice {
        view.text(View::ROOT, "orbs-notice", notice);
    }
    view.into_nodes()
}

fn draw_orb_menu(view: &mut View, item: u32, orb: &Orb) {
    let lang = locale::lang();
    let menu = view.menu(
        item,
        &format!("orb-menu:{}", orb.id),
        lang.pick("Orb options", "Options de l'Orb", "Opciones del Orb"),
    );
    let with_rev = |action: &str| format!("{action}{}:{}", orb.id, orb.revision);
    view.menu_item(
        menu,
        &format!("{ORB_MENU_SETTINGS}{}", orb.id),
        lang.pick("Settings", "Réglages", "Ajustes"),
        true,
    );
    view.menu_item(
        menu,
        &with_rev(ORB_MENU_RENAME),
        lang.pick("Rename", "Renommer", "Renombrar"),
        true,
    );
    view.separator(menu, &format!("orb-separator-actions:{}", orb.id));
    if orb.state == OrbState::Review {
        view.menu_item(
            menu,
            &format!("{ORB_MENU_REVIEW}{}", orb.id),
            lang.pick("Review", "Vérifier", "Revisar"),
            true,
        );
    } else {
        view.menu_item(
            menu,
            &format!("{ORB_MENU_RUN}{}", orb.id),
            lang.pick("Run now", "Exécuter", "Ejecutar ahora"),
            orb.state != OrbState::Working && orb.state != OrbState::Problem,
        );
        if orb.state == OrbState::Paused {
            view.menu_item(
                menu,
                &with_rev(ORB_MENU_RESUME),
                lang.pick("Resume", "Reprendre", "Reanudar"),
                true,
            );
        } else {
            view.menu_item(
                menu,
                &with_rev(ORB_MENU_PAUSE),
                lang.pick("Pause", "Mettre en pause", "Pausar"),
                orb.state != OrbState::Problem,
            );
        }
    }
    view.separator(menu, &format!("orb-separator-delete:{}", orb.id));
    view.menu_item(
        menu,
        &with_rev(ORB_MENU_DELETE),
        lang.pick("Delete", "Supprimer", "Eliminar"),
        orb.state != OrbState::Working,
    );
}

pub(crate) fn handle(state: &mut State, event: &Event) -> bool {
    match event {
        Event::Pressed(node) if node == NEW_ORB => start_new_orb(state),
        Event::Named(naming) if naming.node == ORB_NAME => {
            state.naming = false;
            match ai::create_orb(&naming.name) {
                Ok(orb) => {
                    state.home = false;
                    state.orb = Some(orb.id);
                    state.routine_custom = false;
                    state.notice = None;
                    state.sidebar_notice = None;
                    state.run = None;
                    state.panel = true;
                }
                Err(error) => state.sidebar_notice = Some(reason(&error)),
            }
        }
        Event::Cancelled(node) if node == ORB_NAME => state.naming = false,
        Event::Selected(target) | Event::Activated(target) if target.node == HOME_LIST => {
            state.home = true;
            state.orb = None;
            state.panel = false;
            state.routine_custom = false;
            state.notice = None;
            state.panel_notice = None;
            state.naming = false;
            state.renaming_orb = None;
            state.run = None;
        }
        Event::Selected(target) | Event::Activated(target) if target.node == ORBS => {
            state.home = false;
            state.orb = Some(target.item.clone());
            state.routine_custom = false;
            state.notice = None;
            state.panel_notice = None;
            state.naming = false;
            state.renaming_orb = None;
            state.run = None;
        }
        Event::Chosen(node) => {
            let chosen = |action: &str| {
                node.strip_prefix(action)
                    .and_then(|rest| rest.split_once(':'))
                    .map(|(id, revision)| (id.to_owned(), revision.to_owned()))
            };
            if let Some(id) = node.strip_prefix(ORB_MENU_SETTINGS) {
                state.home = false;
                state.orb = Some(id.to_owned());
                state.run = None;
                state.panel = true;
                state.notice = None;
                state.panel_notice = None;
                state.sidebar_notice = None;
                state.naming = false;
                state.renaming_orb = None;
            } else if let Some(orb) = chosen(ORB_MENU_RENAME) {
                state.renaming_orb = Some(orb);
                state.naming = false;
            } else if let Some(id) = node.strip_prefix(ORB_MENU_RUN) {
                match ai::run_orb(id) {
                    Ok(run) => {
                        state.home = false;
                        state.orb = Some(id.to_owned());
                        state.notice = None;
                        state.panel_notice = None;
                        state.sidebar_notice = None;
                        state.runs.insert(id.to_owned(), run.id.clone());
                        state.run = Some(run.id);
                    }
                    Err(error) => state.sidebar_notice = Some(reason(&error)),
                }
            } else if let Some(id) = node.strip_prefix(ORB_MENU_REVIEW) {
                state.sidebar_notice = ai::review_orb(id).err().map(|error| reason(&error));
            } else if let Some((id, revision)) = chosen(ORB_MENU_PAUSE) {
                state.sidebar_notice = ai::set_orb_paused(&id, true, &revision)
                    .err()
                    .map(|error| reason(&error));
            } else if let Some((id, revision)) = chosen(ORB_MENU_RESUME) {
                state.sidebar_notice = ai::set_orb_paused(&id, false, &revision)
                    .err()
                    .map(|error| reason(&error));
            } else if let Some((id, revision)) = chosen(ORB_MENU_DELETE) {
                match ai::delete_orb(&id, &revision) {
                    Ok(()) => {
                        state.sidebar_notice = None;
                        if state.orb.as_deref() == Some(id.as_str()) {
                            state.orb = None;
                            state.home = true;
                            state.panel = false;
                            state.run = None;
                        }
                    }
                    Err(error) => state.sidebar_notice = Some(reason(&error)),
                }
            } else {
                return false;
            }
        }
        Event::Named(naming) if naming.node == ORB_RENAME => rename_orb(state, &naming.name),
        Event::Cancelled(node) if node == ORB_RENAME => state.renaming_orb = None,
        _ => return false,
    }
    true
}

pub(crate) fn start_new_orb(state: &mut State) {
    state.naming = true;
    state.renaming_orb = None;
    state.sidebar_notice = None;
}

fn rename_orb(state: &mut State, title: &str) {
    let Some((id, revision)) = state.renaming_orb.take() else {
        return;
    };
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return;
    }
    let changes = OrbChanges {
        title: Some(trimmed.to_owned()),
        ..crate::panel::no_changes()
    };
    state.sidebar_notice = ai::update_orb(&id, &changes, &revision)
        .err()
        .map(|error| reason(&error));
}
