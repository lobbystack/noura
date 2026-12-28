//! The Calendar page's sidebar section: your calendars, then the built-in
//! ones under Other, each with a checkbox in its color that shows or hides
//! its entries. Selecting one of yours makes it the calendar new events
//! go to. Its menu renames, recolors or deletes it.

use plugin_sdk::{
    Node, View,
    buttons::Icon as ButtonIcon,
    locale::{self, Lang},
};

use crate::{
    State,
    calendars::{Key, Own, PALETTE, Settings, built_in, events_of, next_color},
};

/// The list of your calendars and the list of built-in ones.
pub(crate) const MINE: &str = "calendars";
pub(crate) const OTHER: &str = "other-calendars";

/// The button that names a new calendar, and its name field.
pub(crate) const NEW: &str = "new-calendar";
pub(crate) const NEW_NAME: &str = "new-calendar-name";

/// The name field of a calendar you rename.
pub(crate) const RENAME: &str = "rename-calendar:";

/// What a calendar's menu items start with, before its ID.
pub(crate) const RENAME_ITEM: &str = "rename:";
pub(crate) const DELETE_ITEM: &str = "delete:";
/// The popover that asks before a calendar goes, and its two answers.
pub(crate) const ASK_DELETE: &str = "delete-calendar";
pub(crate) const CONFIRM_DELETE: &str = "confirm-delete";
pub(crate) const KEEP: &str = "cancel-delete";
/// A color item is `color:<color>:<ID>`.
pub(crate) const COLOR_ITEM: &str = "color:";

/// The sidebar, with `types` as the object types whose entries the
/// workspace holds, for the built-in calendars.
pub(crate) fn render(
    state: &State,
    own: &[Own],
    types: &[String],
    settings: &Settings,
) -> Vec<Node> {
    let lang = locale::lang();
    let calendars_label = lang.pick("Calendars", "Calendriers", "Calendarios");
    let mut view = View::panel("calendar-sidebar", Some(calendars_label));
    let mine = view.list(View::ROOT, MINE, calendars_label);
    for calendar in own {
        let key = Key::Own(calendar.id.clone());
        let node = key.node();
        let item = view.checkbox_item(mine, &node, &calendar.name, None, !settings.hides(&key));
        view.color(item, calendar.color);
        if state.renaming.as_deref() == Some(calendar.id.as_str()) {
            view.name_field(
                item,
                &format!("{RENAME}{}", calendar.id),
                lang.pick(
                    "Calendar name",
                    "Nom du calendrier",
                    "Nombre del calendario",
                ),
                &calendar.name,
            );
            // An item holds one thing, so the menu waits for the name.
            continue;
        }
        let menu = view.menu(
            item,
            &format!("menu:{}", calendar.id),
            lang.pick("Calendar", "Calendrier", "Calendario"),
        );
        view.menu_item(
            menu,
            &format!("{RENAME_ITEM}{}", calendar.id),
            lang.pick("Rename", "Renommer", "Renombrar"),
            true,
        );
        view.separator(menu, &format!("colors:{}", calendar.id));
        for (color, id) in PALETTE {
            view.menu_item(
                menu,
                &format!("{COLOR_ITEM}{id}:{}", calendar.id),
                lang.color_name(id),
                color != calendar.color,
            );
        }
        view.separator(menu, &format!("end:{}", calendar.id));
        view.menu_item(
            menu,
            &format!("{DELETE_ITEM}{}", calendar.id),
            lang.pick("Delete", "Supprimer", "Eliminar"),
            true,
        );
    }
    let new_label = lang.pick("New calendar", "Nouveau calendrier", "Nuevo calendario");
    if state.naming_calendar {
        let item = view.item(mine, "new-calendar-item", new_label, None);
        view.color(item, next_color(own));
        view.name_field(
            item,
            NEW_NAME,
            lang.pick(
                "Calendar name",
                "Nom du calendrier",
                "Nombre del calendario",
            ),
            "",
        );
    }
    if let Some(chosen) = state
        .calendar
        .as_ref()
        .filter(|id| own.iter().any(|calendar| calendar.id == **id))
    {
        view.select(mine, &Key::Own(chosen.clone()).node());
    }
    view.icon_button(View::ROOT, NEW, new_label, ButtonIcon::Create);
    if let Some(notice) = &state.sidebar_notice {
        view.text(View::ROOT, "calendar-notice", notice);
    }

    let mut built: Vec<(String, Key, plugin_sdk::Color)> = types
        .iter()
        .map(|object_type| {
            let (name, color) = built_in(object_type);
            (name, Key::Type(object_type.clone()), color)
        })
        .collect();
    built.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    if !built.is_empty() {
        let other = view.list(View::ROOT, OTHER, lang.pick("Other", "Autres", "Otros"));
        for (name, key, color) in built {
            let item = view.checkbox_item(other, &key.node(), &name, None, !settings.hides(&key));
            view.color(item, color);
        }
    }
    if let Some(calendar) = state
        .deleting
        .as_ref()
        .and_then(|id| own.iter().find(|calendar| calendar.id == *id))
    {
        ask_delete(&mut view, calendar, lang);
    }
    view.into_nodes()
}

/// Ask before a calendar that holds events moves to the trash, in a
/// popover beside it, so nothing on the page moves.
fn ask_delete(view: &mut View, calendar: &Own, lang: Lang) {
    let count = events_of(&calendar.id).map_or(0, |events| events.len());
    let question = match lang {
        Lang::En => format!("Delete \u{201c}{}\u{201d}?", calendar.name),
        Lang::Fr => format!("Supprimer «\u{a0}{}\u{a0}» ?", calendar.name),
        Lang::Es => format!("¿Eliminar «{}»?", calendar.name),
    };
    let anchor = Key::Own(calendar.id.clone()).node();
    let panel = view.popover(View::ROOT, ASK_DELETE, &question, &anchor);
    view.section_heading(panel, "delete-title", &question, None);
    let detail = match (lang, count) {
        (Lang::En, 1) => "Its event moves to the trash too.".to_owned(),
        (Lang::En, count) => format!("Its {count} events move to the trash too."),
        (Lang::Fr, 1) => "Son événement ira aussi à la corbeille.".to_owned(),
        (Lang::Fr, count) => format!("Ses {count} événements iront aussi à la corbeille."),
        (Lang::Es, 1) => "Su evento también se moverá a la papelera.".to_owned(),
        (Lang::Es, count) => format!("Sus {count} eventos también se moverán a la papelera."),
    };
    view.text(panel, "delete-detail", &detail);
    view.button(panel, KEEP, lang.pick("Cancel", "Annuler", "Cancelar"));
    view.button(
        panel,
        CONFIRM_DELETE,
        lang.pick("Delete", "Supprimer", "Eliminar"),
    );
}
