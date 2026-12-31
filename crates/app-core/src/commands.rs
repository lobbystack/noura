//! The command registry, and the shape of the kernel's command
//! declarations, which carry the default keymap. The palette, the key
//! handling, the native menus and the shortcuts page all read the
//! registry, so a command registered here shows up in each of them with
//! the same label and keys, and is left out or disabled in each while it
//! can't act.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use crate::{
    App, AppError, FILES_PAGE, Key, KeyPress, MenuName, Page, Platform, Shortcut, SystemItem,
    menus::MenuGroup,
};

/// The IDs of the kernel's commands.
pub mod command_id {
    pub const NEW_NOTE: &str = "new-note";
    pub const NEW_FOLDER: &str = "new-folder";
    /// Search files by name only.
    pub const QUICK_OPEN: &str = "quick-open";
    /// Search file contents only.
    pub const SEARCH: &str = "search";
    /// Search files, their contents and commands.
    pub const COMMAND_PALETTE: &str = "command-palette";
    pub const RENAME_FILE: &str = "rename-file";
    /// Share a read-only link to the open note.
    pub const SHARE_LINK: &str = "share-link";
    /// Save the open note now.
    pub const SAVE: &str = "save";
    /// Open a new tab showing the Inbox overview.
    pub const NEW_TAB: &str = "new-tab";
    pub const CLOSE_TAB: &str = "close-tab";
    /// Reopen the tab closed last.
    pub const REOPEN_CLOSED_TAB: &str = "reopen-closed-tab";
    /// Open another window on the open workspace. It has no default
    /// shortcut.
    pub const NEW_WINDOW: &str = "new-window";
    pub const CLOSE_WINDOW: &str = "close-window";
    pub const NEXT_TAB: &str = "next-tab";
    pub const PREVIOUS_TAB: &str = "previous-tab";
    pub const GO_BACK: &str = "go-back";
    pub const GO_FORWARD: &str = "go-forward";
    pub const TOGGLE_SIDEBAR: &str = "toggle-sidebar";
    pub const TOGGLE_SIDE_PANEL: &str = "toggle-side-panel";
    pub const ZOOM_IN: &str = "zoom-in";
    pub const ZOOM_OUT: &str = "zoom-out";
    pub const ZOOM_RESET: &str = "zoom-reset";
    pub const SETTINGS: &str = "settings";
    /// Settings, on its About section.
    pub const ABOUT: &str = "about";
    /// Settings, on its Keyboard shortcuts section.
    pub const KEYBOARD_SHORTCUTS: &str = "keyboard-shortcuts";
    /// Revokes every Orb's grant and stops their runs (ADR 0009).
    pub const STOP_ALL_ORBS: &str = "stop-all-orbs";
    /// Quit on macOS and Linux, Exit on Windows.
    pub const QUIT: &str = "quit";
    /// The prefix of the commands that show a rail page, followed by the
    /// page's ID.
    pub const GO_TO_PAGE: &str = "go-to-page:";
    /// The prefix of the commands that show a tab by its place, followed
    /// by its number from 1 to 8, or by [`LAST_TAB`]. Only their keys run
    /// them, as in Safari and Chrome; search doesn't list them.
    pub const GO_TO_TAB: &str = "go-to-tab:";
    /// After [`GO_TO_TAB`], the last tab, whatever its number.
    pub const LAST_TAB: &str = "last";
}

/// Where a key works: anywhere in the window, or only while one part of
/// it has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Area {
    Anywhere,
    FileTree,
    Tabs,
    /// The rail's pages.
    Pages,
    /// Text fields.
    Writing,
    /// A note's text in the editor, which formats with its own keys and
    /// types and edits like a text field.
    Note,
    /// A note's text while some of it is selected, which Mod-K links. It
    /// has the same keys as [`Self::Note`] otherwise, and the shortcuts
    /// page lists them there.
    NoteSelection,
    /// A PDF tab.
    Pdf,
}

impl Area {
    /// Every area, in the order the shortcuts page lists them.
    pub const ALL: [Self; 7] = [
        Self::Anywhere,
        Self::FileTree,
        Self::Tabs,
        Self::Pages,
        Self::Writing,
        Self::Note,
        Self::Pdf,
    ];

    /// The area's heading on the shortcuts page.
    pub fn title(self) -> &'static str {
        match self {
            Self::Anywhere => "Anywhere",
            Self::FileTree => "File tree",
            Self::Tabs => "Tabs",
            Self::Pages => "Pages",
            Self::Writing => "Writing",
            Self::Note | Self::NoteSelection => "Notes",
            Self::Pdf => "PDFs",
        }
    }
}

/// What covers the window: search, Settings or a dialog. While one shows,
/// the keys and menu items that act on the window's tabs and files don't
/// reach past it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    /// Search. Close tab closes it, as closing a panel does in Safari and
    /// VS Code.
    Palette,
    /// Settings. Close tab closes it, as Close closes the Settings window
    /// of a macOS app.
    Settings,
    /// A dialog that asks something, which only its buttons and Escape
    /// answer. As while a macOS sheet asks, Close tab and Close window
    /// wait.
    Dialog,
}

/// What a command does while an overlay covers the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Covered {
    Runs,
    /// Close the overlay instead.
    Closes,
    /// Nothing: the command would act on what the overlay covers.
    Waits,
}

/// What a kernel command does under each overlay, as its declaration
/// says. A command waits under every overlay unless it says otherwise.
#[derive(Clone, Copy)]
struct UnderOverlays {
    palette: Covered,
    settings: Covered,
    dialog: Covered,
}

impl UnderOverlays {
    const WAITS: Self = Self {
        palette: Covered::Waits,
        settings: Covered::Waits,
        dialog: Covered::Waits,
    };

    /// The same, doing `covered` under `overlay`.
    const fn with(self, overlay: Overlay, covered: Covered) -> Self {
        match overlay {
            Overlay::Palette => Self {
                palette: covered,
                ..self
            },
            Overlay::Settings => Self {
                settings: covered,
                ..self
            },
            Overlay::Dialog => Self {
                dialog: covered,
                ..self
            },
        }
    }

    fn under(self, overlay: Overlay) -> Covered {
        match overlay {
            Overlay::Palette => self.palette,
            Overlay::Settings => self.settings,
            Overlay::Dialog => self.dialog,
        }
    }
}

/// Something you can run from its shortcut, the command palette or a
/// menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub id: String,
    pub label: String,
    pub area: Area,
    /// The keys that run it, the one menus show first.
    pub shortcuts: Vec<Shortcut>,
    /// The menu that lists it, for a command the kernel's menus don't
    /// already place.
    pub menu: Option<MenuName>,
}

impl Command {
    /// A command without keys. [`Command::with_shortcuts`] gives it some.
    pub fn new(id: &str, label: &str, area: Area) -> Self {
        Self {
            id: id.to_owned(),
            label: label.to_owned(),
            area,
            shortcuts: Vec::new(),
            menu: None,
        }
    }

    /// The same command with these keys instead of the default ones.
    pub fn with_shortcuts(self, shortcuts: impl IntoIterator<Item = Shortcut>) -> Self {
        Self {
            shortcuts: shortcuts.into_iter().collect(),
            ..self
        }
    }

    /// The same command, listed in `menu`.
    pub fn in_menu(self, menu: MenuName) -> Self {
        Self {
            menu: Some(menu),
            ..self
        }
    }
}

/// Whether a command can act now. One that can't stays out of search,
/// shows disabled in the menus, and leaves its keys to the focused area.
pub(crate) type When = fn(&App) -> bool;

/// One kernel command, declared once with every fact about it: its ID,
/// label, what it runs, its default keys on each platform, its group in
/// the menu bar and when it can act. The registry derives the keymap, the
/// shortcuts list, search's commands and the kernel's menu items from
/// these declarations, in the order they're declared.
#[derive(Clone, Copy)]
pub(crate) struct KernelCommand {
    pub(crate) id: &'static str,
    label: &'static str,
    label_on: Option<fn(Platform) -> &'static str>,
    pub(crate) run: fn(&mut App),
    keys: fn(Platform) -> Vec<Shortcut>,
    pub(crate) menu: Option<MenuGroup>,
    pub(crate) when: When,
    pub(crate) keys_without_workspace: bool,
    under_overlays: UnderOverlays,
}

impl KernelCommand {
    /// A command that is always available, with no keys and no menu item,
    /// and waits while an overlay covers the window.
    pub(crate) const fn new(id: &'static str, label: &'static str, run: fn(&mut App)) -> Self {
        Self {
            id,
            label,
            label_on: None,
            run,
            keys: no_keys,
            menu: None,
            when: always,
            keys_without_workspace: false,
            under_overlays: UnderOverlays::WAITS,
        }
    }

    /// The same command with a label that depends on the platform.
    pub(crate) const fn label_on(self, label: fn(Platform) -> &'static str) -> Self {
        Self {
            label_on: Some(label),
            ..self
        }
    }

    /// The same command with these default keys on each platform, the
    /// one menus show first.
    pub(crate) const fn keys(self, keys: fn(Platform) -> Vec<Shortcut>) -> Self {
        Self { keys, ..self }
    }

    /// The same command, listed in the menu bar in `group`, after the
    /// commands declared before it in that group.
    pub(crate) const fn menu(self, group: MenuGroup) -> Self {
        Self {
            menu: Some(group),
            ..self
        }
    }

    /// The same command, available only while `when` holds.
    pub(crate) const fn when(self, when: When) -> Self {
        Self { when, ..self }
    }

    /// The same command, whose keys work while no workspace is open, as
    /// on the chooser.
    pub(crate) const fn keys_without_workspace(self) -> Self {
        Self {
            keys_without_workspace: true,
            ..self
        }
    }

    /// The same command, which runs while `overlay` covers the window, as
    /// search's own keys do over search.
    pub(crate) const fn runs_under(self, overlay: Overlay) -> Self {
        Self {
            under_overlays: self.under_overlays.with(overlay, Covered::Runs),
            ..self
        }
    }

    /// The same command, which runs under every overlay, a dialog
    /// included, since it acts on nothing an overlay covers, as Quit does.
    pub(crate) const fn runs_under_any_overlay(self) -> Self {
        self.runs_under(Overlay::Palette)
            .runs_under(Overlay::Settings)
            .runs_under(Overlay::Dialog)
    }

    /// The same command, which closes search or Settings while one covers
    /// the window, as Close tab does. It waits while a dialog asks.
    pub(crate) const fn closes_overlay(self) -> Self {
        Self {
            under_overlays: self
                .under_overlays
                .with(Overlay::Palette, Covered::Closes)
                .with(Overlay::Settings, Covered::Closes),
            ..self
        }
    }

    /// The command as lists show it on `platform`.
    pub(crate) fn command(&self, platform: Platform) -> Command {
        let label = self.label_on.map_or(self.label, |label| label(platform));
        Command::new(self.id, label, Area::Anywhere).with_shortcuts((self.keys)(platform))
    }
}

fn no_keys(_: Platform) -> Vec<Shortcut> {
    Vec::new()
}

fn always(_: &App) -> bool {
    true
}

const PLATFORMS: [Platform; 3] = [Platform::MacOs, Platform::Windows, Platform::Linux];

/// The key with the modifiers that show a rail page on `platform`: ⌃⌘ on
/// macOS, the keys Safari gives its sidebars, and Alt on Windows and
/// Linux. Mod and a digit show a tab, ⌥⌘ and a digit makes a heading in a
/// note, and ⌥⌘8 turns macOS's zoom on or off.
fn page_key(key: Key, platform: Platform) -> Shortcut {
    match platform {
        Platform::MacOs => Shortcut::command(key).with_ctrl(),
        Platform::Windows | Platform::Linux | Platform::Ios | Platform::Android => {
            Shortcut::new(key).with_alt()
        }
    }
}

/// The keys that show rail pages on `platform`: 1 Files (Inbox overview), and
/// 2 to 9 the other pages in rail order, with [`page_key`]'s modifiers.
fn page_shortcuts(pages: &[&Page], platform: Platform) -> Vec<(String, Option<Shortcut>)> {
    let mut others = Key::DIGITS[2..].iter();
    pages
        .iter()
        .map(|page| {
            let key = match page.id.as_str() {
                FILES_PAGE => Some(&Key::Num1),
                _ => others.next(),
            };
            let shortcut = key.map(|key| page_key(*key, platform));
            (page.id.clone(), shortcut)
        })
        .collect()
}

/// The keys that show a tab by its place, as in Safari, Chrome, VS Code
/// and Obsidian: Mod-1 to Mod-8 the first eight tabs, Mod-9 the last.
/// Each comes with the ID of the command it runs.
fn tab_shortcuts() -> impl Iterator<Item = (String, Shortcut)> {
    Key::DIGITS[1..].iter().enumerate().map(|(index, key)| {
        let place = if *key == Key::Num9 {
            command_id::LAST_TAB.to_owned()
        } else {
            (index + 1).to_string()
        };
        (
            format!("{}{place}", command_id::GO_TO_TAB),
            Shortcut::command(*key),
        )
    })
}

/// Keys no command takes: the Edit menu's, which act on the focused text
/// field, and Find, which the open note or PDF handles.
fn kept_keys() -> impl Iterator<Item = Shortcut> {
    SystemItem::EDIT
        .into_iter()
        .filter_map(SystemItem::shortcut)
        .chain([Shortcut::command(Key::F)])
}

/// What a command does when it runs.
pub(crate) type Run = Arc<dyn Fn(&mut App) + Send + Sync>;

/// A registered command: what lists show, what it runs, and the kernel's
/// declaration when it is one of the kernel's commands.
#[derive(Clone)]
struct Entry {
    command: Command,
    run: Run,
    kernel: Option<KernelCommand>,
}

/// The registered commands, in the order they registered.
#[derive(Default)]
pub(crate) struct Registry {
    commands: Vec<Entry>,
    /// Each command's place in `commands`, by ID.
    index: HashMap<String, usize>,
    recent: RecentRuns,
}

impl Registry {
    /// The same commands for another window, which hasn't run any yet.
    pub(crate) fn copy(&self) -> Self {
        Self {
            commands: self.commands.clone(),
            index: self.index.clone(),
            recent: RecentRuns::default(),
        }
    }

    /// Feeds `state` what the menus read from the registry: how many
    /// commands registered, which only grows, and whether each kernel
    /// command can act in `app` now.
    pub(crate) fn hash_menu_state(&self, app: &App, state: &mut impl std::hash::Hasher) {
        state.write_usize(self.commands.len());
        for entry in &self.commands {
            if let Some(kernel) = &entry.kernel {
                state.write_u8(u8::from((kernel.when)(app)));
            }
        }
    }

    fn entry(&self, id: &str) -> Option<&Entry> {
        self.index.get(id).map(|&place| &self.commands[place])
    }

    /// The keys of the command `id`, when one with that ID registered.
    pub(crate) fn shortcuts_of(&self, id: &str) -> Option<&[Shortcut]> {
        self.entry(id)
            .map(|entry| entry.command.shortcuts.as_slice())
    }

    /// Add a kernel command, with its keys on `platform`. Fails as
    /// [`Registry::register`] does.
    pub(crate) fn register_kernel(
        &mut self,
        kernel: KernelCommand,
        platform: Platform,
    ) -> Result<(), AppError> {
        let run = kernel.run;
        self.add(kernel.command(platform), Arc::new(run), Some(kernel))
    }

    /// Add a command. Fails when its ID is taken, or one of its keys
    /// belongs to another command or to the default keymap.
    pub(crate) fn register(&mut self, command: Command, run: Run) -> Result<(), AppError> {
        self.add(command, run, None)
    }

    fn add(
        &mut self,
        command: Command,
        run: Run,
        kernel: Option<KernelCommand>,
    ) -> Result<(), AppError> {
        let taken = command.id.starts_with(command_id::GO_TO_PAGE)
            || command.id.starts_with(command_id::GO_TO_TAB)
            || self.index.contains_key(&command.id);
        if taken {
            return Err(AppError::new(
                "command_exists",
                format!("The ID {} belongs to another command.", command.id),
            ));
        }
        for shortcut in &command.shortcuts {
            let in_use = self.commands.iter().any(|other| {
                other
                    .command
                    .shortcuts
                    .iter()
                    .any(|theirs| theirs.conflicts_with(shortcut))
            });
            if in_use || self.reserved(shortcut) {
                return Err(AppError::new(
                    "shortcut_taken",
                    format!(
                        "One of the shortcuts of {} belongs to another command.",
                        command.label
                    ),
                ));
            }
        }
        self.index.insert(command.id.clone(), self.commands.len());
        self.commands.push(Entry {
            command,
            run,
            kernel,
        });
        Ok(())
    }

    /// Whether `shortcut` belongs, on some platform, to a registered
    /// kernel command's default keys, to a page or a tab, or to the keys
    /// no command takes. The kernel's commands register first, so each
    /// one is checked against the ones declared before it.
    fn reserved(&self, shortcut: &Shortcut) -> bool {
        let keymap = self
            .commands
            .iter()
            .filter_map(|entry| entry.kernel)
            .flat_map(|kernel| {
                PLATFORMS
                    .into_iter()
                    .flat_map(move |platform| (kernel.keys)(platform))
            });
        let pages = Key::DIGITS[1..]
            .iter()
            .flat_map(|key| PLATFORMS.map(|platform| page_key(*key, platform)));
        let tabs = tab_shortcuts().map(|(_, shortcut)| shortcut);
        keymap
            .chain(pages)
            .chain(tabs)
            .chain(kept_keys())
            .any(|taken| taken.conflicts_with(shortcut))
    }

    /// The kernel's declaration of the command `id`, when it is one of
    /// the kernel's commands.
    fn kernel(&self, id: &str) -> Option<&KernelCommand> {
        self.entry(id).and_then(|entry| entry.kernel.as_ref())
    }

    /// Whether the command `id` can act in `app` now. Commands that
    /// plugins and pages add always can.
    pub(crate) fn is_available(&self, id: &str, app: &App) -> bool {
        self.kernel(id).is_none_or(|kernel| (kernel.when)(app))
    }

    /// Whether the keys of the command `id` work while no workspace is
    /// open.
    pub(crate) fn keys_without_workspace(&self, id: &str) -> bool {
        self.kernel(id)
            .is_some_and(|kernel| kernel.keys_without_workspace)
    }

    /// What the command `id` does while `overlay` covers the window, as
    /// its declaration says. Commands that plugins and pages add wait.
    pub(crate) fn under_overlay(&self, id: &str, overlay: Overlay) -> Covered {
        self.kernel(id).map_or(Covered::Waits, |kernel| {
            kernel.under_overlays.under(overlay)
        })
    }

    /// The menu group the kernel declared for the command `id`.
    pub(crate) fn menu_group(&self, id: &str) -> Option<MenuGroup> {
        self.kernel(id).and_then(|kernel| kernel.menu)
    }

    /// Every command: the registered ones, then one per rail page, with
    /// their keys on `platform`.
    pub(crate) fn list(&self, pages: &[&Page], platform: Platform) -> Vec<Command> {
        let mut commands: Vec<Command> = self
            .commands
            .iter()
            .map(|entry| entry.command.clone())
            .collect();
        let shortcuts = page_shortcuts(pages, platform);
        for ((page_id, shortcut), page) in shortcuts.into_iter().zip(pages) {
            commands.push(Command {
                id: format!("{}{page_id}", command_id::GO_TO_PAGE),
                label: format!("Go to {}", page.title),
                area: Area::Anywhere,
                shortcuts: shortcut.into_iter().collect(),
                menu: None,
            });
        }
        commands
    }

    /// What the command `id` does, when a command has that ID.
    pub(crate) fn run_of(&self, id: &str, pages: &[&Page]) -> Option<Run> {
        if let Some(page_id) = id.strip_prefix(command_id::GO_TO_PAGE) {
            let page_id = pages.iter().find(|page| page.id == page_id)?.id.clone();
            return Some(Arc::new(move |app: &mut App| {
                app.open_page(&page_id, crate::OpenAs::Preview)
            }));
        }
        if let Some(place) = id.strip_prefix(command_id::GO_TO_TAB) {
            let number = match place {
                command_id::LAST_TAB => None,
                number => Some(
                    number
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=8).contains(n))?,
                ),
            };
            return Some(Arc::new(move |app: &mut App| app.show_tab_number(number)));
        }
        self.entry(id).map(|entry| entry.run.clone())
    }

    /// The command a key press runs on `platform` while `focus` has the
    /// keyboard: a command for anywhere, or one for that area. Keys the
    /// focused area handles itself stay with it, and so do the keys a
    /// text field types and edits with.
    pub(crate) fn for_key(
        &self,
        press: &KeyPress,
        platform: Platform,
        focus: Option<Area>,
        pages: &[&Page],
    ) -> Option<String> {
        // Mod-K links the text selected in a note. With none selected it
        // opens search, as it does everywhere else.
        let links = focus == Some(Area::NoteSelection);
        let focus = if links { Some(Area::Note) } else { focus };
        if matches!(focus, Some(Area::Writing | Area::Note)) && press.edits_text(platform) {
            return None;
        }
        let handled_by_focus = area_keys(platform).iter().any(|(area, label, shortcuts)| {
            Some(*area) == focus
                && (links || *label != LINK)
                && shortcuts
                    .iter()
                    .any(|shortcut| shortcut.matches(press, platform))
        });
        if handled_by_focus {
            return None;
        }
        if let Some((id, _)) =
            tab_shortcuts().find(|(_, shortcut)| shortcut.matches(press, platform))
        {
            return Some(id);
        }
        let commands: Vec<Command> = self
            .list(pages, platform)
            .into_iter()
            .filter(|command| command.area == Area::Anywhere || Some(command.area) == focus)
            .collect();
        let find = |matches: fn(&Shortcut, &KeyPress, Platform) -> bool| {
            commands.iter().find(|command| {
                command
                    .shortcuts
                    .iter()
                    .any(|shortcut| matches(shortcut, press, platform))
            })
        };
        find(Shortcut::matches)
            .or_else(|| find(Shortcut::matches_by_position))
            .map(|command| command.id.clone())
    }

    /// Whether a run from `source` at `at` is a new one, and not the same
    /// key press reported a second time.
    pub(crate) fn is_new_run(&mut self, id: &str, source: CommandSource, at: Instant) -> bool {
        self.recent.is_new(id, source, at)
    }
}

/// Where a command run came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandSource {
    /// A key press in the window.
    Key,
    /// A native menu, chosen or through its shortcut.
    Menu,
    /// The command palette.
    Palette,
    /// A button, such as the rail's Search button.
    Button,
}

/// How long after a key press the menu's report of the same press can
/// arrive, or the other way around.
const SAME_PRESS: Duration = Duration::from_millis(300);

/// On macOS the menu bar and the window can both report one shortcut.
/// The second report of a pair runs nothing when it comes from the other
/// source within [`SAME_PRESS`], so pressing a shortcut twice quickly
/// still runs it twice.
#[derive(Default)]
struct RecentRuns(HashMap<String, (Instant, CommandSource)>);

impl RecentRuns {
    fn is_new(&mut self, id: &str, source: CommandSource, at: Instant) -> bool {
        if !matches!(source, CommandSource::Key | CommandSource::Menu) {
            return true;
        }
        if let Some((then, previous)) = self.0.get(id)
            && *previous != source
            && at.saturating_duration_since(*then) < SAME_PRESS
        {
            return false;
        }
        self.0.insert(id.to_owned(), (at, source));
        true
    }
}

/// One line of the shortcuts list: what the keys do. Several keys are
/// alternatives, or the two directions of one move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutEntry {
    pub label: String,
    pub shortcuts: Vec<Shortcut>,
}

/// The shortcuts that work in one area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutGroup {
    pub area: Area,
    pub entries: Vec<ShortcutEntry>,
}

/// What the shortcuts list calls Mod-K in a note.
const LINK: &str = "Link the selected text";

/// The keys the note editor handles in a note's text: the formatting
/// toolbar's commands, tasks, lists, undo, redo and find. They follow
/// `editor-core`'s keymap, and `app-ui`'s tests check that they match.
fn note_keys(platform: Platform) -> Vec<(Area, &'static str, Vec<Shortcut>)> {
    use Key::*;
    let command = Shortcut::command;
    let mut redo = vec![command(Z).with_shift()];
    if platform != Platform::MacOs {
        redo.push(command(Y));
    }
    [
        ("Bold", vec![command(B)]),
        ("Italic", vec![command(I)]),
        ("Underline", vec![command(U)]),
        ("Strikethrough", vec![command(X).with_shift()]),
        (LINK, vec![command(K)]),
        ("Inline code", vec![command(C).with_shift()]),
        ("Text", vec![command(Num0).with_alt()]),
        ("Heading 1", vec![command(Num1).with_alt()]),
        ("Heading 2", vec![command(Num2).with_alt()]),
        ("Heading 3", vec![command(Num3).with_alt()]),
        ("Quote", vec![command(Q).with_alt()]),
        ("Bulleted list", vec![command(Num8).with_shift()]),
        ("Numbered list", vec![command(Num7).with_shift()]),
        ("Checklist", vec![command(Num9).with_shift()]),
        ("Check or uncheck a task", vec![command(Enter)]),
        ("Nest a list item", vec![Shortcut::new(Tab)]),
        (
            "Lift a list item out",
            vec![Shortcut::new(Tab).with_shift()],
        ),
        ("Undo", vec![command(Z)]),
        ("Redo", redo),
        ("Find in the note", vec![command(F)]),
        (
            "Open the link at the caret",
            vec![Shortcut::new(Enter).with_alt()],
        ),
        // F2 moves from the text to the note's name field.
        ("Rename the note", vec![Shortcut::new(F2)]),
    ]
    .into_iter()
    .map(|(label, shortcuts)| (Area::Note, label, shortcuts))
    .collect()
}

/// Keys the kernel's views handle themselves on `platform` while they
/// have the keyboard, for the shortcuts list.
pub(crate) fn area_keys(platform: Platform) -> Vec<(Area, &'static str, Vec<Shortcut>)> {
    area_keys_in(platform, crate::i18n::Lang::En)
}

pub(crate) fn area_keys_in(
    platform: Platform,
    lang: crate::i18n::Lang,
) -> Vec<(Area, &'static str, Vec<Shortcut>)> {
    use Key::*;
    let key = Shortcut::new;
    let mac = platform == Platform::MacOs;
    let mut keys = vec![
        (Area::Anywhere, "Close a dialog", vec![key(Escape)]),
        // The tab commands that only their keys run.
        (
            Area::Anywhere,
            "Go to a tab by its number",
            vec![Shortcut::command(OneToEight)],
        ),
        (
            Area::Anywhere,
            "Go to the last tab",
            vec![Shortcut::command(Num9)],
        ),
        (
            Area::FileTree,
            "Move up or down",
            vec![key(ArrowUp), key(ArrowDown)],
        ),
        (
            Area::FileTree,
            "Go to the first or last item",
            vec![key(Home), key(End)],
        ),
        // On macOS Return renames and Cmd+↓ or Cmd+O opens, as in Finder
        // and VS Code; elsewhere Enter opens, as in Explorer.
        (
            Area::FileTree,
            "Open or close a folder",
            if mac {
                vec![
                    key(ArrowRight),
                    key(ArrowLeft),
                    Shortcut::command(ArrowDown),
                    key(Space),
                ]
            } else {
                vec![key(ArrowRight), key(ArrowLeft), key(Enter), key(Space)]
            },
        ),
        (
            Area::FileTree,
            "Open a file",
            if mac {
                vec![
                    Shortcut::command(ArrowDown),
                    Shortcut::command(O),
                    key(Space),
                ]
            } else {
                vec![key(Enter), key(Space)]
            },
        ),
        (
            Area::FileTree,
            "Rename",
            if mac {
                vec![key(Enter), key(F2)]
            } else {
                vec![key(F2)]
            },
        ),
        (
            Area::FileTree,
            "Move to the trash",
            vec![key(Delete), Shortcut::command(Backspace)],
        ),
        (
            Area::FileTree,
            "Show an item's menu",
            vec![key(F10).with_shift(), key(Menu)],
        ),
        (
            Area::FileTree,
            "Jump to a name by typing it",
            vec![key(Letters)],
        ),
        (
            Area::Tabs,
            "Move between tabs",
            vec![key(ArrowLeft), key(ArrowRight)],
        ),
        (
            Area::Tabs,
            "Go to the first or last tab",
            vec![key(Home), key(End)],
        ),
        (
            Area::Tabs,
            "Show the focused tab",
            vec![key(Enter), key(Space)],
        ),
        (
            Area::Tabs,
            "Close the focused tab",
            vec![key(Delete), key(Backspace)],
        ),
        (Area::Pages, "Open a page", vec![key(Enter), key(Space)]),
        (
            Area::Pages,
            "Move a page up or down",
            vec![key(ArrowUp).with_alt(), key(ArrowDown).with_alt()],
        ),
    ];
    keys.extend(note_keys(platform));
    // `app-ui`'s PDF tab takes Mod-F, which no command does.
    keys.push((Area::Pdf, "Find in the PDF", vec![Shortcut::command(F)]));
    // And ⌥↓, ⌥↑ and ⌥⌘G, as Preview has them.
    keys.push((
        Area::Pdf,
        "Go to the next or previous page",
        vec![key(ArrowDown).with_alt(), key(ArrowUp).with_alt()],
    ));
    keys.push((
        Area::Pdf,
        "Go to a page",
        vec![Shortcut::command(G).with_alt()],
    ));
    // A text field answers to the Edit menu's keys, and to Ctrl-Y for
    // Redo outside macOS.
    for item in SystemItem::EDIT {
        let mut shortcuts: Vec<Shortcut> = item.shortcut().into_iter().collect();
        if item == SystemItem::Redo && platform != Platform::MacOs {
            shortcuts.push(Shortcut::command(Y));
        }
        keys.push((Area::Writing, item.label_in(lang), shortcuts));
    }
    keys
}
