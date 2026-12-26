//! Commands: the kernel's own, registering more, and running them from a
//! key press, a menu or the palette.

use std::{sync::Arc, time::Instant};

use super::{App, Change, SearchScope};
use crate::{
    Area, Command, CommandSource, Key, KeyPress, Layer, Menu, Overlay, Platform, Shortcut,
    ShortcutEntry, ShortcutGroup, Tab,
    commands::{Covered, KernelCommand, area_keys, command_id},
    layout::FILES_SECTION,
    menus::{self, Listed, MenuGroup},
    plugins::{COMMAND_PREFIX, PluginInput, split_page_id},
    settings::settings_section,
};

/// The icon shown beside an item in the sidebar's New menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateIcon {
    Note,
    Task,
    Project,
    Event,
    Orb,
    Chat,
    Transcription,
    Other,
}

/// An item in the sidebar's New menu: its command ID, short noun label, and
/// icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateAction {
    pub command_id: String,
    pub label: String,
    pub icon: CreateIcon,
}

/// Strip a leading `"New "` (case-insensitive) and capitalize the first
/// character so menu labels read as clean nouns.
fn create_label(title: &str) -> String {
    let trimmed = title.trim();
    let stripped = trimmed
        .get(..4)
        .filter(|prefix| prefix.eq_ignore_ascii_case("new "))
        .map_or(trimmed, |_| trimmed[4..].trim_start());
    let mut chars = stripped.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => trimmed.to_owned(),
    }
}

/// Map a plugin command suffix (`new-*`) to its menu icon.
fn create_icon(suffix: &str) -> CreateIcon {
    match suffix {
        "new-task" => CreateIcon::Task,
        "new-project" => CreateIcon::Project,
        "new-event" => CreateIcon::Event,
        "new-orb" => CreateIcon::Orb,
        "new-chat" => CreateIcon::Chat,
        "new-transcription" => CreateIcon::Transcription,
        _ => CreateIcon::Other,
    }
}

/// The kernel's commands, each declared once with its label, what it
/// runs, its default keys, its menu group, when it can act and what it
/// does while an overlay covers the window. The shortcuts list and search
/// show them in this order, and so does each menu group.
fn kernel_commands() -> [KernelCommand; 27] {
    use command_id::*;
    [
        KernelCommand::new(NEW_NOTE, "New note", |app| app.new_note(None))
            .keys(|_| vec![Shortcut::command(Key::N)])
            .menu(MenuGroup::FileNew)
            .when(App::has_workspace),
        // The new folder opens for naming in the tree.
        KernelCommand::new(NEW_FOLDER, "New folder", |app| {
            app.show_files_section();
            app.new_folder(None);
        })
        .keys(|_| vec![Shortcut::command(Key::N).with_shift()])
        .menu(MenuGroup::FileNew)
        .when(App::has_workspace),
        // Open, search closes from its key with or without a workspace.
        // Over search, search's own keys switch its filter or close it.
        KernelCommand::new(COMMAND_PALETTE, "Search…", App::toggle_palette)
            .keys(|_| vec![Shortcut::command(Key::K)])
            .menu(MenuGroup::FileSearch)
            .when(|app| app.has_workspace() || app.palette.is_some())
            .runs_under(Overlay::Palette),
        KernelCommand::new(QUICK_OPEN, "Search file names…", |app| {
            app.open_palette(SearchScope::Names);
        })
        .keys(|_| vec![Shortcut::command(Key::O)])
        .menu(MenuGroup::FileSearch)
        .when(App::has_workspace)
        .runs_under(Overlay::Palette),
        KernelCommand::new(SEARCH, "Search file contents…", |app| {
            app.open_palette(SearchScope::Contents);
        })
        .keys(|_| vec![Shortcut::command(Key::F).with_shift()])
        .menu(MenuGroup::FileSearch)
        .when(App::has_workspace)
        .runs_under(Overlay::Palette),
        KernelCommand::new(RENAME_FILE, "Rename file", App::rename_open_file)
            .keys(|_| vec![Shortcut::new(Key::F2)])
            .when(|app| app.document().is_some()),
        KernelCommand::new(SHARE_LINK, "Share note…", App::share_open_note)
            .when(App::can_share_open_note),
        KernelCommand::new(SAVE, "Save", App::save_active_note)
            .keys(|_| vec![Shortcut::command(Key::S)])
            .when(|app| {
                app.tabs
                    .active()
                    .is_some_and(|tab| app.note(tab.id()).is_some())
            }),
        KernelCommand::new(NEW_TAB, "New tab", App::new_tab)
            .keys(|_| vec![Shortcut::command(Key::T)])
            .menu(MenuGroup::FileTabs),
        // With no tab to close, Close tab closes the window.
        KernelCommand::new(CLOSE_TAB, "Close tab", App::close_active_tab)
            .keys(|_| vec![Shortcut::command(Key::W)])
            .menu(MenuGroup::FileTabs)
            .closes_overlay(),
        KernelCommand::new(NEW_WINDOW, "New window", App::open_new_window)
            .menu(MenuGroup::FileNew)
            .when(App::can_open_new_window)
            .runs_under_any_overlay(),
        KernelCommand::new(CLOSE_WINDOW, "Close window", App::close_window)
            .keys(|_| vec![Shortcut::command(Key::W).with_shift()])
            .menu(MenuGroup::FileTabs)
            .keys_without_workspace()
            .runs_under(Overlay::Palette)
            .runs_under(Overlay::Settings),
        KernelCommand::new(
            REOPEN_CLOSED_TAB,
            "Reopen closed tab",
            App::reopen_closed_tab,
        )
        .keys(|_| vec![Shortcut::command(Key::T).with_shift()])
        .menu(MenuGroup::FileTabs)
        .when(App::can_reopen_closed_tab),
        // Chrome's keys: ⌥⌘→ on macOS, Ctrl+Page Down elsewhere.
        KernelCommand::new(NEXT_TAB, "Next tab", |app| app.cycle_tab(1))
            .keys(|platform| {
                vec![
                    Shortcut::command(Key::CloseBracket).with_shift(),
                    Shortcut::ctrl(Key::Tab),
                    match platform {
                        Platform::MacOs => Shortcut::command(Key::ArrowRight).with_alt(),
                        _ => Shortcut::ctrl(Key::PageDown),
                    },
                ]
            })
            .menu(MenuGroup::WindowTabs)
            .when(App::has_tabs),
        KernelCommand::new(PREVIOUS_TAB, "Previous tab", |app| app.cycle_tab(-1))
            .keys(|platform| {
                vec![
                    Shortcut::command(Key::OpenBracket).with_shift(),
                    Shortcut::ctrl(Key::Tab).with_shift(),
                    match platform {
                        Platform::MacOs => Shortcut::command(Key::ArrowLeft).with_alt(),
                        _ => Shortcut::ctrl(Key::PageUp),
                    },
                ]
            })
            .menu(MenuGroup::WindowTabs)
            .when(App::has_tabs),
        KernelCommand::new(GO_BACK, "Back", App::go_back)
            .keys(|platform| match platform {
                Platform::MacOs => vec![Shortcut::command(Key::OpenBracket)],
                _ => vec![
                    Shortcut::command(Key::OpenBracket),
                    Shortcut::new(Key::ArrowLeft).with_alt(),
                ],
            })
            .when(App::can_go_back),
        KernelCommand::new(GO_FORWARD, "Forward", App::go_forward)
            .keys(|platform| match platform {
                Platform::MacOs => vec![Shortcut::command(Key::CloseBracket)],
                _ => vec![
                    Shortcut::command(Key::CloseBracket),
                    Shortcut::new(Key::ArrowRight).with_alt(),
                ],
            })
            .when(App::can_go_forward),
        KernelCommand::new(TOGGLE_SIDEBAR, "Toggle sidebar", App::toggle_sidebar)
            .keys(|_| vec![Shortcut::command(Key::Backslash)])
            .menu(MenuGroup::ViewPanels),
        KernelCommand::new(
            TOGGLE_SIDE_PANEL,
            "Toggle side panel",
            App::toggle_side_panel,
        )
        .keys(|_| vec![Shortcut::command(Key::Backslash).with_alt()])
        .menu(MenuGroup::ViewPanels),
        KernelCommand::new(ZOOM_IN, "Zoom in", |app| app.zoom_view(Zoom::In))
            .keys(|_| vec![Shortcut::command(Key::Plus), Shortcut::command(Key::Equals)])
            .menu(MenuGroup::ViewZoom)
            .keys_without_workspace()
            .runs_under_any_overlay(),
        KernelCommand::new(ZOOM_OUT, "Zoom out", |app| app.zoom_view(Zoom::Out))
            .keys(|_| vec![Shortcut::command(Key::Minus)])
            .menu(MenuGroup::ViewZoom)
            .keys_without_workspace()
            .runs_under_any_overlay(),
        KernelCommand::new(ZOOM_RESET, "Actual size", |app| {
            app.zoom_view(Zoom::ActualSize);
        })
        .keys(|_| vec![Shortcut::command(Key::Num0)])
        .menu(MenuGroup::ViewZoom)
        .keys_without_workspace()
        .runs_under_any_overlay(),
        // Over Settings, these show a section of it.
        KernelCommand::new(SETTINGS, "Settings…", App::open_settings)
            .keys(|_| vec![Shortcut::command(Key::Comma)])
            .menu(MenuGroup::Settings)
            .keys_without_workspace()
            .runs_under(Overlay::Settings),
        KernelCommand::new(ABOUT, "About Noura", |app| {
            app.open_settings_at(settings_section::ABOUT);
        })
        .menu(MenuGroup::About)
        .runs_under(Overlay::Settings),
        KernelCommand::new(KEYBOARD_SHORTCUTS, "Keyboard shortcuts", |app| {
            app.open_settings_at(settings_section::SHORTCUTS);
        })
        .runs_under(Overlay::Settings),
        KernelCommand::new(STOP_ALL_ORBS, "Stop all Orbs", |app| {
            if let Err(error) = app.stop_all_orbs() {
                tracing::warn!(code = %error.code, "Stop all Orbs didn't finish");
            }
        })
        .menu(MenuGroup::Settings),
        KernelCommand::new(QUIT, "Quit", App::request_quit)
            .label_on(|platform| match platform {
                Platform::MacOs => "Quit Noura",
                Platform::Windows => "Exit",
                Platform::Linux | Platform::Ios | Platform::Android => "Quit",
            })
            .keys(|_| vec![Shortcut::command(Key::Q)])
            .menu(MenuGroup::Quit)
            .keys_without_workspace()
            .runs_under_any_overlay(),
    ]
}

/// The label of the command `id` in `lang`, which is `label` in English.
fn localized_command_label(
    id: &str,
    label: &str,
    platform: Platform,
    lang: crate::i18n::Lang,
) -> Option<String> {
    if let Some(page) = id.strip_prefix(command_id::GO_TO_PAGE) {
        let page_title = match page {
            crate::FILES_PAGE => lang.pick("Files", "Fichiers", "Archivos"),
            crate::CHAT_PAGE => "Chat",
            crate::ORBS_PAGE => "Orbs",
            // A plugin names its page in your language already.
            _ => label.strip_prefix("Go to ")?,
        };
        return Some(match lang {
            crate::i18n::Lang::En => format!("Go to {page_title}"),
            crate::i18n::Lang::Fr => format!("Aller à {page_title}"),
            crate::i18n::Lang::Es => format!("Ir a {page_title}"),
        });
    }
    let label = match id {
        command_id::NEW_NOTE => lang.pick("New note", "Nouvelle note", "Nueva nota"),
        command_id::NEW_FOLDER => lang.pick("New folder", "Nouveau dossier", "Nueva carpeta"),
        command_id::COMMAND_PALETTE => lang.pick("Search…", "Rechercher…", "Buscar…"),
        command_id::QUICK_OPEN => lang.pick(
            "Search file names…",
            "Rechercher par nom de fichier…",
            "Buscar nombres de archivo…",
        ),
        command_id::SEARCH => lang.pick(
            "Search file contents…",
            "Rechercher dans les fichiers…",
            "Buscar contenido…",
        ),
        command_id::RENAME_FILE => {
            lang.pick("Rename file", "Renommer le fichier", "Renombrar archivo")
        }
        command_id::SHARE_LINK => lang.pick("Share note…", "Partager la note…", "Compartir nota…"),
        command_id::SAVE => lang.pick("Save", "Enregistrer", "Guardar"),
        command_id::NEW_TAB => lang.pick("New tab", "Nouvel onglet", "Nueva pestaña"),
        command_id::CLOSE_TAB => lang.pick("Close tab", "Fermer l'onglet", "Cerrar pestaña"),
        command_id::NEW_WINDOW => lang.pick("New window", "Nouvelle fenêtre", "Nueva ventana"),
        command_id::CLOSE_WINDOW => {
            lang.pick("Close window", "Fermer la fenêtre", "Cerrar ventana")
        }
        command_id::REOPEN_CLOSED_TAB => lang.pick(
            "Reopen closed tab",
            "Rouvrir l'onglet fermé",
            "Reabrir pestaña cerrada",
        ),
        command_id::NEXT_TAB => lang.pick("Next tab", "Onglet suivant", "Pestaña siguiente"),
        command_id::PREVIOUS_TAB => {
            lang.pick("Previous tab", "Onglet précédent", "Pestaña anterior")
        }
        command_id::GO_BACK => lang.pick("Back", "Précédent", "Atrás"),
        command_id::GO_FORWARD => lang.pick("Forward", "Suivant", "Adelante"),
        command_id::TOGGLE_SIDEBAR => lang.pick(
            "Toggle sidebar",
            "Afficher/masquer la barre latérale",
            "Mostrar/ocultar barra lateral",
        ),
        command_id::TOGGLE_SIDE_PANEL => lang.pick(
            "Toggle side panel",
            "Afficher/masquer le panneau latéral",
            "Mostrar/ocultar panel lateral",
        ),
        command_id::ZOOM_IN => lang.pick("Zoom in", "Zoom avant", "Acercar"),
        command_id::ZOOM_OUT => lang.pick("Zoom out", "Zoom arrière", "Alejar"),
        command_id::ZOOM_RESET => lang.pick("Actual size", "Taille réelle", "Tamaño real"),
        command_id::SETTINGS => lang.pick("Settings…", "Réglages…", "Ajustes…"),
        command_id::ABOUT => lang.pick("About Noura", "À propos de Noura", "Acerca de Noura"),
        command_id::KEYBOARD_SHORTCUTS => lang.pick(
            "Keyboard shortcuts",
            "Raccourcis clavier",
            "Atajos de teclado",
        ),
        command_id::STOP_ALL_ORBS => lang.pick(
            "Stop all Orbs",
            "Arrêter tous les Orbs",
            "Detener todos los Orbs",
        ),
        command_id::QUIT => match platform {
            Platform::MacOs => lang.pick("Quit Noura", "Quitter Noura", "Salir de Noura"),
            Platform::Windows => lang.pick("Exit", "Quitter", "Salir"),
            Platform::Linux | Platform::Ios | Platform::Android => {
                lang.pick("Quit", "Quitter", "Salir")
            }
        },
        _ => return None,
    };
    Some(label.to_owned())
}

impl App {
    /// Register the kernel's commands, with the default keymap's keys.
    pub(super) fn register_kernel_commands(&mut self) {
        let platform = self.platform();
        for kernel in kernel_commands() {
            if let Err(error) = self.registry.register_kernel(kernel, platform) {
                tracing::error!(id = kernel.id, %error.code, "a kernel command didn't register");
            }
        }
    }

    /// Every command: the registered ones in the order they registered,
    /// then one Go to command per rail page, then the commands running
    /// plugins add, which have no shortcuts.
    pub fn commands(&self) -> Vec<Command> {
        let lang = self.lang();
        let platform = self.platform();
        let mut commands = self.registry.list(&self.rail.ordered(), platform);
        for command in &mut commands {
            if let Some(label) =
                localized_command_label(&command.id, &command.label, platform, lang)
            {
                command.label = label;
            }
        }
        let frame = self.session.plugins().frame();
        commands.extend(
            frame
                .commands()
                .iter()
                .map(|(id, title)| Command::new(id, title, Area::Anywhere)),
        );
        commands
    }

    /// Every available action for the sidebar's New menu, ordered by page
    /// order (including hidden actions), for Settings.
    pub fn all_create_actions(&self) -> Vec<CreateAction> {
        if !self.has_workspace() {
            return Vec::new();
        }
        let mut actions = vec![CreateAction {
            command_id: command_id::NEW_NOTE.to_owned(),
            label: self.lang().pick("Note", "Note", "Nota").to_owned(),
            icon: CreateIcon::Note,
        }];
        let rail_plugins: Vec<String> = self
            .all_pages()
            .into_iter()
            .filter_map(|page| split_page_id(&page.id).map(|(plugin, _)| plugin.to_owned()))
            .collect();
        let frame = self.session.plugins().frame();
        let mut plugin_actions: Vec<(usize, CreateAction)> = frame
            .commands()
            .iter()
            .filter_map(|(id, title)| {
                let rest = id.strip_prefix(COMMAND_PREFIX)?;
                let (plugin_id, suffix) = rest.split_once(':')?;
                if !suffix.starts_with("new-") {
                    return None;
                }
                // New Orb stays in the Command Palette and inside the Orbs
                // page, keeping quick-capture New focused on everyday items.
                if plugin_id == crate::ORBS_PLUGIN && suffix == "new-orb" {
                    return None;
                }
                let rank = rail_plugins
                    .iter()
                    .position(|known| known == plugin_id)
                    .unwrap_or(usize::MAX);
                Some((
                    rank,
                    CreateAction {
                        command_id: id.clone(),
                        label: create_label(title),
                        icon: create_icon(suffix),
                    },
                ))
            })
            .collect();
        plugin_actions.sort_by_key(|(rank, _)| *rank);
        actions.extend(plugin_actions.into_iter().map(|(_, action)| action));
        actions
    }

    /// Actions shown in the sidebar's New menu. Falls back to every available
    /// action if all of them were hidden so the menu is never empty.
    pub fn create_actions(&self) -> Vec<CreateAction> {
        let all = self.all_create_actions();
        let visible: Vec<CreateAction> = all
            .iter()
            .filter(|action| self.is_create_action_visible(&action.command_id))
            .cloned()
            .collect();
        if visible.is_empty() { all } else { visible }
    }

    /// Whether `command_id` is enabled in the sidebar's New menu.
    pub fn is_create_action_visible(&self, command_id: &str) -> bool {
        !self.hidden_new_actions.iter().any(|id| id == command_id)
    }

    /// Show or hide `command_id` in the sidebar's New menu. Keeps at least
    /// one visible action so the menu always remains usable.
    pub fn set_create_action_visible(&mut self, command_id: &str, visible: bool) {
        let changed = if visible {
            let before = self.hidden_new_actions.len();
            self.hidden_new_actions.retain(|id| id != command_id);
            self.hidden_new_actions.len() != before
        } else if self.hidden_new_actions.iter().any(|id| id == command_id) {
            false
        } else {
            let visible_count = self
                .all_create_actions()
                .into_iter()
                .filter(|action| self.is_create_action_visible(&action.command_id))
                .count();
            if visible_count <= 1 {
                return;
            }
            self.hidden_new_actions.push(command_id.to_owned());
            true
        };
        if changed {
            self.listeners.emit(Change::Commands);
            self.sync_workspace_ui();
        }
    }

    /// Add a command that does `run`. Fails when another command has its
    /// ID, or uses one of its keys, or the default keymap keeps one of
    /// its keys for another command.
    pub fn register_command(
        &mut self,
        command: Command,
        run: impl Fn(&mut App) + Send + Sync + 'static,
    ) -> Result<(), crate::AppError> {
        self.registry.register(command, Arc::new(run))?;
        self.listeners.emit(Change::Commands);
        Ok(())
    }

    /// Run the command `id`, chosen at `at` from `source`. Returns whether
    /// it ran: nothing runs for an unknown ID, for a command that can't
    /// act now, or for the second report of a key press that the menu and
    /// the window both report. A key or a menu item on a window that hid
    /// as the last one shows it first, even when the command then can't
    /// act.
    pub fn run_command(&mut self, id: &str, source: CommandSource, at: Instant) -> bool {
        // A key or a menu item reaches what covers the window first. The
        // palette and buttons can't be used while something covers them.
        let from_keys = matches!(source, CommandSource::Key | CommandSource::Menu);
        if self.hidden && from_keys && id != command_id::QUIT {
            // The window hid as the last one, and a menu item shows it
            // again first, as on macOS. Shown, it is the new window, and
            // it has no tab to close.
            if [command_id::CLOSE_TAB, command_id::CLOSE_WINDOW].contains(&id) {
                return false;
            }
            self.show_window();
            if id == command_id::NEW_WINDOW {
                return true;
            }
        }
        if !self.is_command_available(id) {
            return false;
        }
        let covered = from_keys.then(|| self.overlay()).flatten();
        if id.starts_with(COMMAND_PREFIX) {
            if covered.is_some() {
                return false;
            }
            // The plugin runs it on its own thread and draws its views
            // again; the window shows them once they arrive.
            let ran = self.session.plugins().send(PluginInput::Command {
                id,
                window: self.key,
            });
            if ran {
                self.session.wake_all();
            }
            return ran;
        }
        let Some(run) = self.registry.run_of(id, &self.rail.ordered()) else {
            return false;
        };
        if !self.registry.is_new_run(id, source, at) {
            return false;
        }
        match covered.map(|overlay| self.registry.under_overlay(id, overlay)) {
            None | Some(Covered::Runs) => {
                run(self);
                true
            }
            Some(Covered::Closes) => {
                self.close_overlay();
                true
            }
            Some(Covered::Waits) => false,
        }
    }

    /// What covers the window now, the one on top of [`App::layers`]
    /// that is an overlay: a dialog that asks something, search or
    /// Settings. Keys and menu items that act on the window's tabs and
    /// files don't reach past it.
    pub fn overlay(&self) -> Option<Overlay> {
        self.layers().into_iter().find_map(Layer::overlay)
    }

    /// Close search or Settings, as Close tab does while it covers the
    /// window.
    fn close_overlay(&mut self) {
        match self.overlay() {
            Some(Overlay::Palette) => self.close_palette(),
            Some(Overlay::Settings) => self.close_settings(),
            Some(Overlay::Dialog) | None => {}
        }
    }

    /// The command a key press runs while `focus` has the keyboard: a
    /// command for anywhere, or one for that area. The keys the focused
    /// area handles itself, as the shortcuts list shows them, stay with
    /// it. While a text field or a note's text has the keyboard
    /// ([`Area::Writing`], [`Area::Note`]), so do the keys it types and
    /// edits with. While no workspace is open, only the commands that
    /// work on the chooser, such as Quit and Close window, take their
    /// keys. A command that can't act now leaves its keys to the focused
    /// area too.
    pub fn command_for_key(&self, press: &KeyPress, focus: Option<Area>) -> Option<String> {
        let id = self
            .registry
            .for_key(press, self.platform(), focus, &self.rail.ordered())?;
        let reaches = self.workspace.is_some() || self.registry.keys_without_workspace(&id);
        (reaches && self.is_command_available(&id)).then_some(id)
    }

    /// Whether the command `id` can act now. A kernel command that can't,
    /// such as Share Link with no note open, stays out of search, shows
    /// disabled in the menus, and doesn't run.
    pub(crate) fn is_command_available(&self, id: &str) -> bool {
        self.registry.is_available(id, self)
    }

    /// Run the command a key press at `at` stands for. Returns whether a
    /// command took the key, even when it was the second report of one
    /// press and didn't run again. A key whose command can't act now
    /// isn't taken, so it reaches the focused area.
    pub fn press_key(&mut self, press: &KeyPress, focus: Option<Area>, at: Instant) -> bool {
        match self.command_for_key(press, focus) {
            Some(id) => {
                self.run_command(&id, CommandSource::Key, at);
                true
            }
            None => false,
        }
    }

    /// A number that changes whenever [`Self::menu_bar`] could: a command
    /// registers, the rail's pages move, a plugin adds or drops a command,
    /// or a kernel command starts or stops being able to act. The desktop
    /// app builds the menus again only when it changes.
    pub fn menu_key(&self) -> u64 {
        use std::hash::{Hash as _, Hasher as _};
        let mut state = std::collections::hash_map::DefaultHasher::new();
        (self.platform() as u8).hash(&mut state);
        self.registry.hash_menu_state(self, &mut state);
        for page in self.rail.ordered() {
            page.id.hash(&mut state);
            page.title.hash(&mut state);
        }
        self.session.plugins().frame().commands().hash(&mut state);
        state.finish()
    }

    /// The first keys of the command `id`, as menus and tooltips show
    /// them, when it has any.
    pub fn shortcut_of(&self, id: &str) -> Option<Shortcut> {
        self.registry.shortcuts_of(id)?.first().copied()
    }

    /// The menu bar on this platform, built from the registered commands.
    /// A kernel command that can't act now shows disabled.
    pub fn menu_bar(&self) -> Vec<Menu> {
        let lang = self.lang();
        let commands = self.commands();
        let listed: Vec<Listed<'_>> = commands
            .iter()
            .map(|command| Listed {
                command,
                group: self.registry.menu_group(&command.id),
                enabled: self.is_command_available(&command.id),
            })
            .collect();
        menus::menu_bar_in(self.platform(), &listed, lang)
    }

    /// Every shortcut by area: the commands' keys, then the keys each
    /// part of the window handles while it has the keyboard.
    pub fn shortcut_groups(&self) -> Vec<ShortcutGroup> {
        let commands = self.commands();
        let areas = area_keys(self.platform());
        let lang = self.lang();
        Area::ALL
            .into_iter()
            .map(|area| {
                let from_commands = commands
                    .iter()
                    .filter(|command| command.area == area && !command.shortcuts.is_empty())
                    .map(|command| ShortcutEntry {
                        label: command.label.clone(),
                        shortcuts: command.shortcuts.clone(),
                    });
                let local = areas.iter().filter(|(local, _, _)| *local == area).map(
                    |(_, label, shortcuts)| ShortcutEntry {
                        label: lang.message(label).into_owned(),
                        shortcuts: shortcuts.clone(),
                    },
                );
                ShortcutGroup {
                    area,
                    entries: from_commands.chain(local).collect(),
                }
            })
            .filter(|group| !group.entries.is_empty())
            .collect()
    }

    /// Quit once every window's notes are saved, as Quit does. Each
    /// window saves its own, and asks when one fails; Keep editing in any
    /// of them stays.
    pub fn request_quit(&mut self) {
        self.depart(super::notes::Departure::Quit);
    }

    /// Whether Quit ran since the last call, in this window, and every
    /// window's notes are on disk. The app closes every window, and they
    /// all come back at the next launch.
    pub fn take_quit(&mut self) -> bool {
        std::mem::take(&mut self.quit)
    }

    /// Show the tab after the active one, or before it when `offset` is
    /// negative, going round from the last tab to the first.
    pub fn cycle_tab(&mut self, offset: isize) {
        let tabs = self.tabs.list();
        if tabs.is_empty() {
            return;
        }
        let active = self.tabs.active().map(Tab::id);
        let index = tabs.iter().position(|tab| Some(tab.id()) == active);
        let next = match index {
            Some(index) => (index as isize + offset).rem_euclid(tabs.len() as isize) as usize,
            None => 0,
        };
        let id = tabs[next].id();
        self.activate_tab(id);
    }

    /// Show the tab at place `number`, counting from 1, or the last tab
    /// with `None`, as Mod-1 to Mod-9 do. Nothing happens when fewer tabs
    /// are open.
    pub fn show_tab_number(&mut self, number: Option<usize>) {
        let tabs = self.tabs.list();
        let tab = match number {
            Some(number) => number.checked_sub(1).and_then(|index| tabs.get(index)),
            None => tabs.last(),
        };
        if let Some(id) = tab.map(Tab::id) {
            self.activate_tab(id);
        }
    }

    /// New window: open another window on the open workspace, which
    /// [`App::take_opened_windows`] hands the client.
    fn open_new_window(&mut self) {
        if let Some(window) = self.new_window() {
            self.opened_windows.push(window);
            self.listeners.emit(Change::Window);
        }
    }

    /// Close the active tab, or the window when only the default Files tab
    /// (or no tab) is open, as Cmd+W does in Safari and Chrome.
    fn close_active_tab(&mut self) {
        if self.tabs.list().is_empty()
            || self.tabs.is_placeholder()
            || (self.tabs.list().len() == 1
                && self
                    .tabs
                    .active()
                    .is_some_and(|tab| tab.page_id() == Some(crate::rail::FILES_PAGE)))
        {
            self.close_window();
            return;
        }
        if let Some(id) = self.tabs.active().map(Tab::id) {
            self.close_tab(id);
        }
    }

    /// Whether a workspace is open.
    fn has_workspace(&self) -> bool {
        self.workspace.is_some()
    }

    /// Whether the window has a tab open.
    fn has_tabs(&self) -> bool {
        !self.tabs.list().is_empty()
    }

    /// Start renaming the open file in the file tree, showing the tree
    /// first.
    fn rename_open_file(&mut self) {
        let Some(path) = self.document().map(|file| file.relative_path.clone()) else {
            return;
        };
        self.show_files_section();
        self.start_rename(&path);
    }

    /// Show the sidebar and unfold its Files section.
    fn show_files_section(&mut self) {
        if !self.layout.sidebar_shown {
            self.toggle_sidebar();
        }
        if self.is_section_collapsed(FILES_SECTION) {
            self.toggle_section(FILES_SECTION);
        }
    }
}

/// What Zoom in, Zoom out and Actual size do.
#[derive(Debug, Clone, Copy)]
enum Zoom {
    In,
    Out,
    ActualSize,
}

impl App {
    /// Zoom in, Zoom out and Actual size zoom the PDF or the image while
    /// its tab is active, as Preview does, and the interface anywhere
    /// else, as while Settings or search covers the tab.
    fn zoom_view(&mut self, zoom: Zoom) {
        let covered = self.overlay().is_some();
        let tab = self.active_tab().map(Tab::id).filter(|_| !covered);
        let pdf = tab.filter(|tab| self.pdf(*tab).is_some());
        let image = tab.filter(|tab| self.image(*tab).is_some());
        match (pdf, image, zoom) {
            (Some(tab), _, Zoom::In) => self.pdf_zoom_in(tab),
            (Some(tab), _, Zoom::Out) => self.pdf_zoom_out(tab),
            (Some(tab), _, Zoom::ActualSize) => self.pdf_actual_size(tab),
            (None, Some(tab), Zoom::In) => self.image_zoom_in(tab),
            (None, Some(tab), Zoom::Out) => self.image_zoom_out(tab),
            (None, Some(tab), Zoom::ActualSize) => self.image_actual_size(tab),
            (None, None, Zoom::In) => self.zoom_in(),
            (None, None, Zoom::Out) => self.zoom_out(),
            (None, None, Zoom::ActualSize) => self.actual_size(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CreateIcon, create_icon, create_label};

    #[test]
    fn create_labels_strip_leading_new_and_capitalize() {
        assert_eq!(create_label("New Orb"), "Orb");
        assert_eq!(create_label("New chat"), "Chat");
        assert_eq!(create_label("New task"), "Task");
        assert_eq!(create_label("New project"), "Project");
        assert_eq!(create_label("New event"), "Event");
        assert_eq!(create_label("New Transcription"), "Transcription");
        assert_eq!(create_label("new custom item"), "Custom item");
        assert_eq!(create_label("Quick entry"), "Quick entry");
    }

    #[test]
    fn create_icons_map_known_suffixes_and_fallback_to_other() {
        assert_eq!(create_icon("new-task"), CreateIcon::Task);
        assert_eq!(create_icon("new-project"), CreateIcon::Project);
        assert_eq!(create_icon("new-event"), CreateIcon::Event);
        assert_eq!(create_icon("new-orb"), CreateIcon::Orb);
        assert_eq!(create_icon("new-chat"), CreateIcon::Chat);
        assert_eq!(create_icon("new-transcription"), CreateIcon::Transcription);
        assert_eq!(create_icon("new-widget"), CreateIcon::Other);
    }
}
