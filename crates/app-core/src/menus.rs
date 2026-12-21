//! The native menu bar as data. The desktop app builds macOS's and
//! Windows' menus from it and sends each choice back as a command.

use crate::{Command, Key, Platform, Shortcut, commands::command_id::GO_TO_PAGE, i18n::Lang};

/// The menus a command can name to be listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuName {
    File,
    View,
    Window,
    Help,
}

/// One menu in the menu bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    pub title: String,
    pub items: Vec<MenuItem>,
}

/// An item in a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItem {
    /// An item that runs a registered command.
    Command {
        id: String,
        label: String,
        /// The shortcut the menu shows and answers to.
        shortcut: Option<Shortcut>,
        /// Whether the command can act now. The menu shows the item
        /// disabled while it can't.
        enabled: bool,
    },
    Separator,
    /// An item the operating system or the desktop app carries out itself.
    System(SystemItem),
}

/// Menu items that aren't commands: the operating system's own, and the
/// Edit items that act on the focused text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemItem {
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    FullScreen,
    Minimize,
    /// Zoom on macOS, Maximize on Windows.
    Zoom,
}

impl SystemItem {
    /// The Edit items, which act on the focused text field.
    pub const EDIT: [Self; 6] = [
        Self::Undo,
        Self::Redo,
        Self::Cut,
        Self::Copy,
        Self::Paste,
        Self::SelectAll,
    ];

    /// The item's label in the menu (English default).
    pub fn label(self) -> &'static str {
        self.label_in(Lang::En)
    }

    /// The item's label localized for `lang`.
    pub fn label_in(self, lang: Lang) -> &'static str {
        match self {
            Self::Services => lang.pick("Services", "Services", "Servicios"),
            Self::Hide => lang.pick("Hide Noura", "Masquer Noura", "Ocultar Noura"),
            Self::HideOthers => lang.pick("Hide Others", "Masquer les autres", "Ocultar los demás"),
            Self::ShowAll => lang.pick("Show All", "Tout afficher", "Mostrar todo"),
            Self::Undo => lang.pick("Undo", "Annuler", "Deshacer"),
            Self::Redo => lang.pick("Redo", "Rétablir", "Rehacer"),
            Self::Cut => lang.pick("Cut", "Couper", "Cortar"),
            Self::Copy => lang.pick("Copy", "Copier", "Copiar"),
            Self::Paste => lang.pick("Paste", "Coller", "Pegar"),
            Self::SelectAll => lang.pick("Select All", "Tout sélectionner", "Seleccionar todo"),
            Self::FullScreen => lang.pick(
                "Enter Full Screen",
                "Activer le plein écran",
                "Activar pantalla completa",
            ),
            Self::Minimize => lang.pick("Minimize", "Réduire", "Minimizar"),
            Self::Zoom => lang.pick("Zoom", "Réduire/agrandir", "Zoom"),
        }
    }

    /// The shortcut an Edit item shows and answers to. The operating
    /// system binds its own items' keys.
    pub fn shortcut(self) -> Option<Shortcut> {
        let command = Shortcut::command;
        Some(match self {
            Self::Undo => command(Key::Z),
            Self::Redo => command(Key::Z).with_shift(),
            Self::Cut => command(Key::X),
            Self::Copy => command(Key::C),
            Self::Paste => command(Key::V),
            Self::SelectAll => command(Key::A),
            _ => return None,
        })
    }
}

/// A group of kernel commands in the menu bar, between separators. A
/// kernel command names its group where it's declared, and the group
/// lists its commands in the order they're declared. Each platform's
/// layout below puts the groups in its menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuGroup {
    /// File: what makes something new.
    FileNew,
    /// File: search.
    FileSearch,
    /// File: opening and closing tabs and windows.
    FileTabs,
    /// View: the sidebar and the side panel.
    ViewPanels,
    /// View: zoom.
    ViewZoom,
    /// Window: moving between tabs.
    WindowTabs,
    /// The app menu on macOS, Help elsewhere.
    About,
    /// The app menu on macOS, File elsewhere.
    Settings,
    /// The app menu on macOS, File elsewhere.
    Quit,
}

/// A command as the menu bar sees it: the kernel's group for it, and
/// whether it can act now.
pub(crate) struct Listed<'a> {
    pub(crate) command: &'a Command,
    pub(crate) group: Option<MenuGroup>,
    pub(crate) enabled: bool,
}

/// A slot in the menu layout.
enum Slot {
    Kernel(MenuGroup),
    /// The rail's pages, in rail order.
    Pages,
    /// Registered commands that name this menu and belong to no kernel
    /// group.
    Others(MenuName),
    System(SystemItem),
}

/// The menu bar on `platform`: today's menus on macOS, and on Windows the
/// same commands with Settings and Exit under File and About under Help.
/// About opens Settings on its About section, on both.
/// Linux shows no menu bar, and gets the Windows layout. Groups and
/// sections left without items, the separators around them and menus
/// left empty drop out. A command that can't act now shows disabled.
pub(crate) fn menu_bar_in(platform: Platform, commands: &[Listed<'_>], lang: Lang) -> Vec<Menu> {
    use MenuGroup::*;
    use Slot::{Kernel, Others, Pages, System};
    use SystemItem::*;

    let file = vec![
        vec![Kernel(FileNew)],
        vec![Kernel(FileSearch)],
        vec![Kernel(FileTabs)],
        vec![Others(MenuName::File)],
    ];
    let edit = vec![
        vec![System(Undo), System(Redo)],
        vec![System(Cut), System(Copy), System(Paste), System(SelectAll)],
    ];
    let view = vec![
        vec![Kernel(ViewPanels)],
        vec![Kernel(ViewZoom)],
        vec![Pages],
        vec![Others(MenuName::View)],
    ];
    let window = vec![
        vec![System(Minimize), System(Zoom)],
        vec![Kernel(WindowTabs)],
        vec![Others(MenuName::Window)],
    ];
    let help = vec![Others(MenuName::Help)];
    let file_title = lang.pick("File", "Fichier", "Archivo");
    let edit_title = lang.pick("Edit", "Édition", "Edición");
    let view_title = lang.pick("View", "Affichage", "Ver");
    let window_title = lang.pick("Window", "Fenêtre", "Ventana");
    let help_title = lang.pick("Help", "Aide", "Ayuda");
    let layout: Vec<(&str, Vec<Vec<Slot>>)> = match platform {
        Platform::MacOs => {
            let mut view = view;
            view.push(vec![System(FullScreen)]);
            vec![
                (
                    "Noura",
                    vec![
                        vec![Kernel(About)],
                        vec![Kernel(Settings)],
                        vec![System(Services)],
                        vec![System(Hide), System(HideOthers), System(ShowAll)],
                        vec![Kernel(Quit)],
                    ],
                ),
                (file_title, file),
                (edit_title, edit),
                (view_title, view),
                (window_title, window),
                (help_title, vec![help]),
            ]
        }
        Platform::Windows | Platform::Linux | Platform::Ios | Platform::Android => {
            let mut file = file;
            file.push(vec![Kernel(Settings)]);
            file.push(vec![Kernel(Quit)]);
            vec![
                (file_title, file),
                (edit_title, edit),
                (view_title, view),
                (window_title, window),
                (help_title, vec![help, vec![Kernel(About)]]),
            ]
        }
    };
    let item = |listed: &Listed<'_>| MenuItem::Command {
        id: listed.command.id.clone(),
        label: listed.command.label.clone(),
        shortcut: listed.command.shortcuts.first().copied(),
        enabled: listed.enabled,
    };
    let of = |keep: &dyn Fn(&Listed<'_>) -> bool| -> Vec<MenuItem> {
        commands
            .iter()
            .filter(|listed| keep(listed))
            .map(item)
            .collect()
    };
    layout
        .into_iter()
        .map(|(title, sections)| {
            let mut items = Vec::new();
            for section in sections {
                let filled: Vec<MenuItem> = section
                    .iter()
                    .flat_map(|slot| match slot {
                        Slot::Kernel(group) => of(&|listed| listed.group == Some(*group)),
                        Slot::Pages => of(&|listed| listed.command.id.starts_with(GO_TO_PAGE)),
                        Slot::Others(menu) => of(&|listed| {
                            listed.command.menu == Some(*menu) && listed.group.is_none()
                        }),
                        Slot::System(system) => vec![MenuItem::System(*system)],
                    })
                    .collect();
                if filled.is_empty() {
                    continue;
                }
                if !items.is_empty() {
                    items.push(MenuItem::Separator);
                }
                items.extend(filled);
            }
            Menu {
                title: title.to_owned(),
                items,
            }
        })
        .filter(|menu| !menu.items.is_empty())
        .collect()
}
