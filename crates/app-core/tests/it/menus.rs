//! Seam 1: the menu bar the desktop app builds its native menus from.

use crate::support;
use std::time::Instant;

use app_core::{
    App, Area, Command, CommandSource, Key, Menu, MenuItem, MenuName, Platform, Shortcut,
    SystemItem, command_id,
};
use support::{FakeSystem, Fixture};

/// Each menu's title and its items' names: a command's label, a system
/// item's variant, or a dash for a separator.
fn outline(menus: &[Menu]) -> Vec<(String, Vec<String>)> {
    menus
        .iter()
        .map(|menu| {
            let items = menu
                .items
                .iter()
                .map(|item| match item {
                    MenuItem::Command { label, .. } => label.clone(),
                    MenuItem::Separator => "-".to_owned(),
                    MenuItem::System(system) => format!("{system:?}"),
                })
                .collect();
            (menu.title.clone(), items)
        })
        .collect()
}

fn items(menus: &[Menu], title: &str) -> Vec<String> {
    outline(menus)
        .into_iter()
        .find(|(menu, _)| menu == title)
        .unwrap_or_else(|| panic!("no {title} menu"))
        .1
}

/// The app with the Tasks page registered.
fn with_later_pages(fixture: &Fixture, platform: Platform) -> App {
    let mut app = fixture.app_with(FakeSystem::on(platform));
    app.register_page("tasks", "Tasks");
    app
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn the_macos_menu_bar_keeps_today_s_menus() {
    let fixture = Fixture::new(&[]);
    let app = with_later_pages(&fixture, Platform::MacOs);
    let menus = app.menu_bar();

    let titles: Vec<_> = menus.iter().map(|menu| menu.title.as_str()).collect();
    assert_eq!(titles, ["Noura", "File", "Edit", "View", "Window"]);
    assert_eq!(
        items(&menus, "Noura"),
        strings(&[
            "About Noura",
            "-",
            "Settings…",
            "Stop All Orbs",
            "-",
            "Services",
            "-",
            "Hide",
            "HideOthers",
            "ShowAll",
            "-",
            "Quit Noura"
        ])
    );
    assert_eq!(
        items(&menus, "File"),
        strings(&[
            "New Note",
            "New Folder",
            "New Window",
            "-",
            "Search…",
            "Search File Names…",
            "Search File Contents…",
            "-",
            "New Tab",
            "Close Tab",
            "Close Window",
            "Reopen Closed Tab"
        ])
    );
    assert_eq!(
        items(&menus, "Edit"),
        strings(&["Undo", "Redo", "-", "Cut", "Copy", "Paste", "SelectAll"])
    );
    assert_eq!(
        items(&menus, "View"),
        strings(&[
            "Toggle Sidebar",
            "Toggle Side Panel",
            "-",
            "Zoom In",
            "Zoom Out",
            "Actual Size",
            "-",
            "Go to Files",
            "Go to Tasks",
            "-",
            "FullScreen"
        ])
    );
    assert_eq!(
        items(&menus, "Window"),
        strings(&["Minimize", "Zoom", "-", "Next Tab", "Previous Tab"])
    );
}

#[test]
fn the_windows_menu_bar_puts_settings_and_exit_under_file_and_about_under_help() {
    let fixture = Fixture::new(&[]);
    let app = with_later_pages(&fixture, Platform::Windows);
    let menus = app.menu_bar();

    let titles: Vec<_> = menus.iter().map(|menu| menu.title.as_str()).collect();
    assert_eq!(titles, ["File", "Edit", "View", "Window", "Help"]);
    assert_eq!(
        items(&menus, "File"),
        strings(&[
            "New Note",
            "New Folder",
            "New Window",
            "-",
            "Search…",
            "Search File Names…",
            "Search File Contents…",
            "-",
            "New Tab",
            "Close Tab",
            "Close Window",
            "Reopen Closed Tab",
            "-",
            "Settings…",
            "Stop All Orbs",
            "-",
            "Exit"
        ])
    );
    assert_eq!(items(&menus, "Help"), strings(&["About Noura"]));
    assert!(!items(&menus, "View").contains(&"FullScreen".to_owned()));
}

#[test]
fn items_whose_command_hasn_t_registered_and_their_separators_drop_out() {
    let fixture = Fixture::new(&[]);
    let app = fixture.app_with(FakeSystem::on(Platform::MacOs));
    let menus = app.menu_bar();

    assert_eq!(
        items(&menus, "File"),
        strings(&[
            "New Note",
            "New Folder",
            "New Window",
            "-",
            "Search…",
            "Search File Names…",
            "Search File Contents…",
            "-",
            "New Tab",
            "Close Tab",
            "Close Window",
            "Reopen Closed Tab"
        ])
    );
    assert_eq!(
        items(&menus, "View"),
        strings(&[
            "Toggle Sidebar",
            "Toggle Side Panel",
            "-",
            "Zoom In",
            "Zoom Out",
            "Actual Size",
            "-",
            "Go to Files",
            "-",
            "FullScreen"
        ])
    );
}

#[test]
fn menu_items_carry_the_command_s_id_and_first_shortcut() {
    let fixture = Fixture::new(&[]);
    let app = fixture.app_with(FakeSystem::on(Platform::MacOs));
    let menus = app.menu_bar();

    let next_tab = menus
        .iter()
        .flat_map(|menu| &menu.items)
        .find_map(|item| match item {
            MenuItem::Command { id, shortcut, .. } if id == command_id::NEXT_TAB => Some(*shortcut),
            _ => None,
        })
        .expect("Next Tab is in a menu");
    assert_eq!(
        next_tab,
        Some(Shortcut::command(Key::CloseBracket).with_shift())
    );
    // Quit is a command too, so it runs from the window where no menu
    // bar takes its key.
    let quit = MenuItem::Command {
        id: command_id::QUIT.to_owned(),
        label: "Quit Noura".to_owned(),
        shortcut: Some(Shortcut::command(Key::Q)),
        enabled: true,
    };
    assert!(
        menus
            .iter()
            .flat_map(|menu| &menu.items)
            .any(|item| *item == quit)
    );
    let edit = menus.iter().find(|menu| menu.title == "Edit").unwrap();
    assert!(
        edit.items
            .contains(&MenuItem::System(SystemItem::SelectAll))
    );
}

#[test]
fn a_command_added_to_the_registry_appears_in_the_menu_it_names() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(FakeSystem::on(Platform::MacOs));
    let command = Command::new("test.ping", "Ping", Area::Anywhere)
        .with_shortcuts([Shortcut::command(Key::P).with_shift()])
        .in_menu(MenuName::File);
    app.register_command(command, |_| {}).unwrap();

    let menus = app.menu_bar();
    assert_eq!(
        items(&menus, "File"),
        strings(&[
            "New Note",
            "New Folder",
            "New Window",
            "-",
            "Search…",
            "Search File Names…",
            "Search File Contents…",
            "-",
            "New Tab",
            "Close Tab",
            "Close Window",
            "Reopen Closed Tab",
            "-",
            "Ping"
        ])
    );
    let ping = menus
        .iter()
        .flat_map(|menu| &menu.items)
        .find(|item| matches!(item, MenuItem::Command { id, .. } if id == "test.ping"));
    assert_eq!(
        ping,
        Some(&MenuItem::Command {
            id: "test.ping".to_owned(),
            label: "Ping".to_owned(),
            shortcut: Some(Shortcut::command(Key::P).with_shift()),
            enabled: true,
        })
    );

    // A command naming Help gets a Help menu on macOS too.
    let help = Command::new("test.guide", "Guide", Area::Anywhere).in_menu(MenuName::Help);
    app.register_command(help, |_| {}).unwrap();
    assert_eq!(items(&app.menu_bar(), "Help"), strings(&["Guide"]));
}

#[test]
fn choosing_a_menu_item_runs_its_command() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(FakeSystem::on(Platform::Windows));
    assert!(app.layout().sidebar_shown);

    assert!(app.run_command(
        command_id::TOGGLE_SIDEBAR,
        CommandSource::Menu,
        Instant::now()
    ));

    assert!(!app.layout().sidebar_shown);
}

/// The item `id` in `menus`, with whether it can act.
fn enabled(menus: &[Menu], id: &str) -> Option<bool> {
    menus
        .iter()
        .flat_map(|menu| &menu.items)
        .find_map(|item| match item {
            MenuItem::Command {
                id: item, enabled, ..
            } if item == id => Some(*enabled),
            _ => None,
        })
}

/// The desktop app builds its menus again only when the menu key moves,
/// so the key moves with each change the menus show: an item that starts
/// or stops being able to act, a new command and a page, and stays put
/// otherwise.
#[test]
fn the_menu_key_moves_whenever_the_menus_change() {
    let fixture = Fixture::new(&[("A.md", b"a")]);
    let mut app = fixture.app_with(FakeSystem::on(Platform::MacOs));
    let start = app.menu_key();
    assert_eq!(app.menu_key(), start, "nothing changed");
    assert_eq!(
        enabled(&app.menu_bar(), command_id::REOPEN_CLOSED_TAB),
        Some(false)
    );

    app.open_file("A.md", app_core::OpenAs::Kept);
    let tab = app.active_tab().unwrap().id();
    app.close_tab(tab);
    assert_eq!(
        enabled(&app.menu_bar(), command_id::REOPEN_CLOSED_TAB),
        Some(true)
    );
    let reopenable = app.menu_key();
    assert_ne!(reopenable, start);

    let ping = Command::new("test.ping", "Ping", Area::Anywhere).in_menu(MenuName::File);
    app.register_command(ping, |_| {}).unwrap();
    let registered = app.menu_key();
    assert_ne!(registered, reopenable);

    app.register_page("tasks", "Tasks");
    assert_ne!(app.menu_key(), registered);
}

#[test]
fn a_command_s_first_shortcut_is_what_tooltips_show() {
    let fixture = Fixture::new(&[]);
    let app = fixture.app_with(FakeSystem::on(Platform::MacOs));
    assert_eq!(
        app.shortcut_of(command_id::COMMAND_PALETTE),
        Some(Shortcut::command(Key::K))
    );
    assert_eq!(app.shortcut_of("no.such.command"), None);
}
