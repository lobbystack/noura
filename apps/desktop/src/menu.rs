//! The native menu bar on macOS and Windows, built with muda from the
//! menu model in `app-core`. Choosing a command item, Quit and About
//! among them, runs the command through the same dispatch as its
//! shortcut in the window that had focus last; the Edit items act on the
//! focused text field, as the S6 trial (ticket 04) proved. macOS has one
//! menu bar for the app, and on Windows every window carries its own. A
//! command item shows disabled while its command can't act, and follows
//! the model each time the app updates the menu bar.

use std::collections::HashMap;

use app_core::{Key, MenuItem, Shortcut, SystemItem, i18n::Lang};
use egui::{Event, Modifiers, ViewportCommand, ViewportId};
use muda::accelerator::{Accelerator, CMD_OR_CTRL, Code, Modifiers as Held};

/// What a native menu item stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Choice {
    /// A registered command, by ID.
    Command(String),
    System(SystemItem),
}

const COMMAND_PREFIX: &str = "command:";
const SYSTEM_PREFIX: &str = "system:";

/// Every system item the desktop app carries out itself: the Edit items.
const OWN_ITEMS: [SystemItem; 6] = SystemItem::EDIT;

/// The muda menu item ID of a choice.
pub(crate) fn item_id(choice: &Choice) -> String {
    match choice {
        Choice::Command(id) => format!("{COMMAND_PREFIX}{id}"),
        Choice::System(item) => format!("{SYSTEM_PREFIX}{item:?}"),
    }
}

/// The choice behind a muda menu item ID, if the app handles it.
pub(crate) fn choice_for(id: &muda::MenuId) -> Option<Choice> {
    let id = id.as_ref();
    if let Some(command) = id.strip_prefix(COMMAND_PREFIX) {
        return Some(Choice::Command(command.to_owned()));
    }
    OWN_ITEMS
        .into_iter()
        .find(|item| id == item_id(&Choice::System(*item)))
        .map(Choice::System)
}

/// muda's key code for a key. + and = share a key, so a menu shows Zoom
/// In on =; the window still answers to +.
fn code(key: Key) -> Option<Code> {
    Some(match key {
        Key::A => Code::KeyA,
        Key::B => Code::KeyB,
        Key::C => Code::KeyC,
        Key::D => Code::KeyD,
        Key::E => Code::KeyE,
        Key::F => Code::KeyF,
        Key::G => Code::KeyG,
        Key::H => Code::KeyH,
        Key::I => Code::KeyI,
        Key::J => Code::KeyJ,
        Key::K => Code::KeyK,
        Key::L => Code::KeyL,
        Key::M => Code::KeyM,
        Key::N => Code::KeyN,
        Key::O => Code::KeyO,
        Key::P => Code::KeyP,
        Key::Q => Code::KeyQ,
        Key::R => Code::KeyR,
        Key::S => Code::KeyS,
        Key::T => Code::KeyT,
        Key::U => Code::KeyU,
        Key::V => Code::KeyV,
        Key::W => Code::KeyW,
        Key::X => Code::KeyX,
        Key::Y => Code::KeyY,
        Key::Z => Code::KeyZ,
        Key::Num0 => Code::Digit0,
        Key::Num1 => Code::Digit1,
        Key::Num2 => Code::Digit2,
        Key::Num3 => Code::Digit3,
        Key::Num4 => Code::Digit4,
        Key::Num5 => Code::Digit5,
        Key::Num6 => Code::Digit6,
        Key::Num7 => Code::Digit7,
        Key::Num8 => Code::Digit8,
        Key::Num9 => Code::Digit9,
        Key::F1 => Code::F1,
        Key::F2 => Code::F2,
        Key::F3 => Code::F3,
        Key::F4 => Code::F4,
        Key::F5 => Code::F5,
        Key::F6 => Code::F6,
        Key::F7 => Code::F7,
        Key::F8 => Code::F8,
        Key::F9 => Code::F9,
        Key::F10 => Code::F10,
        Key::F11 => Code::F11,
        Key::F12 => Code::F12,
        Key::Tab => Code::Tab,
        Key::Enter => Code::Enter,
        Key::Escape => Code::Escape,
        Key::Space => Code::Space,
        Key::Backspace => Code::Backspace,
        Key::Delete => Code::Delete,
        Key::Home => Code::Home,
        Key::End => Code::End,
        Key::ArrowUp => Code::ArrowUp,
        Key::ArrowDown => Code::ArrowDown,
        Key::ArrowLeft => Code::ArrowLeft,
        Key::ArrowRight => Code::ArrowRight,
        Key::PageUp => Code::PageUp,
        Key::PageDown => Code::PageDown,
        Key::Comma => Code::Comma,
        Key::Period => Code::Period,
        Key::Minus => Code::Minus,
        Key::Plus | Key::Equals => Code::Equal,
        Key::Slash => Code::Slash,
        Key::Backslash => Code::Backslash,
        Key::OpenBracket => Code::BracketLeft,
        Key::CloseBracket => Code::BracketRight,
        Key::Menu => Code::ContextMenu,
        Key::Letters | Key::OneToEight => return None,
    })
}

/// The muda accelerator for a shortcut: Mod is Command on macOS and Ctrl
/// elsewhere.
pub(crate) fn accelerator(shortcut: &Shortcut) -> Option<Accelerator> {
    let mut held = Held::empty();
    if shortcut.command {
        held |= CMD_OR_CTRL;
    }
    if shortcut.ctrl {
        held |= Held::CONTROL;
    }
    if shortcut.alt {
        held |= Held::ALT;
    }
    if shortcut.shift {
        held |= Held::SHIFT;
    }
    Some(Accelerator::new(held, code(shortcut.key)?))
}

/// The key presses and requests the Edit items stand for, waiting for
/// each window's next frame, and the menu choices waiting to run.
#[derive(Default)]
pub(crate) struct EditInput {
    pending: HashMap<ViewportId, Vec<Event>>,
}

impl EditInput {
    /// Carry out an Edit item for the focused window. Undo, Redo and
    /// Select All send the key press their shortcut makes; Cut, Copy and
    /// Paste ask eframe for the clipboard events the shortcuts make.
    pub(crate) fn run(&mut self, ctx: &egui::Context, item: SystemItem) {
        let viewport = focused_viewport(ctx);
        match item {
            SystemItem::Cut => ctx.send_viewport_cmd_to(viewport, ViewportCommand::RequestCut),
            SystemItem::Copy => ctx.send_viewport_cmd_to(viewport, ViewportCommand::RequestCopy),
            SystemItem::Paste => {
                ctx.send_viewport_cmd_to(viewport, ViewportCommand::RequestPaste);
            }
            SystemItem::Undo | SystemItem::Redo | SystemItem::SelectAll => {
                let Some(shortcut) = item.shortcut() else {
                    return;
                };
                let key = match shortcut.key {
                    Key::A => egui::Key::A,
                    _ => egui::Key::Z,
                };
                let mut modifiers = command_modifiers();
                if shortcut.shift {
                    modifiers |= Modifiers::SHIFT;
                }
                let events = self.pending.entry(viewport).or_default();
                for pressed in [true, false] {
                    events.push(Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    });
                }
                ctx.request_repaint_of(viewport);
            }
            _ => {}
        }
    }

    /// Add the key presses waiting for this window to its frame. Call it
    /// from `eframe::App::raw_input_hook`.
    pub(crate) fn inject(&mut self, input: &mut egui::RawInput) {
        if let Some(events) = self.pending.remove(&input.viewport_id) {
            input.events.extend(events);
        }
    }
}

/// The window with keyboard focus, or the main window when none has it.
fn focused_viewport(ctx: &egui::Context) -> ViewportId {
    ctx.input(|input| {
        input
            .raw
            .viewports
            .iter()
            .find(|(_, info)| info.focused == Some(true))
            .map(|(id, _)| *id)
    })
    .unwrap_or(ViewportId::ROOT)
}

/// The modifiers egui-winit reports for the platform's command key.
fn command_modifiers() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::MAC_CMD | Modifiers::COMMAND
    } else {
        Modifiers::CTRL | Modifiers::COMMAND
    }
}

/// A model item that becomes a muda item the app handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OwnItem {
    pub(crate) choice: Choice,
    pub(crate) label: String,
    pub(crate) shortcut: Option<Shortcut>,
    pub(crate) enabled: bool,
}

/// The muda item the app handles for a model item, if it is one, named in
/// `lang`.
pub(crate) fn own_item(item: &MenuItem, lang: Lang) -> Option<OwnItem> {
    match item {
        MenuItem::Command {
            id,
            label,
            shortcut,
            enabled,
        } => Some(OwnItem {
            choice: Choice::Command(id.clone()),
            label: label.clone(),
            shortcut: *shortcut,
            enabled: *enabled,
        }),
        MenuItem::System(system) if OWN_ITEMS.contains(system) => Some(OwnItem {
            choice: Choice::System(*system),
            label: system.label_in(lang).to_owned(),
            shortcut: system.shortcut(),
            enabled: true,
        }),
        _ => None,
    }
}

/// The menu bar with every item enabled, to tell a change of layout from
/// a change of which items can act.
fn layout_of(menus: &[app_core::Menu]) -> Vec<app_core::Menu> {
    let mut menus = menus.to_vec();
    for item in menus.iter_mut().flat_map(|menu| &mut menu.items) {
        if let MenuItem::Command { enabled, .. } = item {
            *enabled = true;
        }
    }
    menus
}

/// Whether `old` and `new` list the same items in the same places, and
/// differ at most in which items are enabled.
pub(crate) fn same_layout(old: &[app_core::Menu], new: &[app_core::Menu]) -> bool {
    layout_of(old) == layout_of(new)
}

/// Whether `item` uses Command+K (Mod+K) as its shortcut.
fn is_command_k(item: &MenuItem) -> bool {
    matches!(
        item,
        MenuItem::Command {
            shortcut: Some(shortcut),
            ..
        } if *shortcut == Shortcut::command(Key::K)
    )
}

/// The `(submenu_index, item_index)` positions of every menu item bound to
/// Command+K, in the order `native::fill` appends them.
pub(crate) fn command_k_positions(menus: &[app_core::Menu]) -> Vec<(usize, usize)> {
    let mut positions = Vec::new();
    for (menu_idx, spec) in menus.iter().enumerate() {
        for (item_idx, item) in spec.items.iter().enumerate() {
            if is_command_k(item) {
                positions.push((menu_idx, item_idx));
            }
        }
    }
    positions
}

/// The muda item ID and enabled state of each item the app handles.
pub(crate) fn enabled_items(menus: &[app_core::Menu]) -> HashMap<String, bool> {
    menus
        .iter()
        .flat_map(|menu| &menu.items)
        .filter_map(|item| own_item(item, Lang::En))
        .map(|item| (item_id(&item.choice), item.enabled))
        .collect()
}

/// The menu bar as muda builds it on macOS and Windows.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) mod native {
    use std::collections::HashMap;

    use app_core::{Menu, MenuItem, SystemItem, i18n::Lang};
    use muda::{IsMenuItem, MenuItemKind, PredefinedMenuItem, Submenu};

    use super::{accelerator, command_k_positions, enabled_items, item_id, own_item, same_layout};

    /// The installed menu bar and the model it shows.
    pub(crate) struct NativeMenu {
        menu: muda::Menu,
        shown: Vec<Menu>,
        /// The language `shown` is in, for the menu bar of a new window.
        #[cfg(target_os = "windows")]
        lang: Lang,
        /// On Windows, the first window and its menu bar's accelerator
        /// table.
        #[cfg(target_os = "windows")]
        main: isize,
        #[cfg(target_os = "windows")]
        theme: muda::MenuTheme,
        /// On Windows, the menu bar of every other window. Each window
        /// owns its menu bar, which Windows destroys with the window.
        #[cfg(target_os = "windows")]
        others: Vec<(isize, muda::Menu)>,
    }

    /// Build the menu bar and attach it to the app on macOS, or to the
    /// main window on Windows.
    pub(crate) fn install(
        cc: &eframe::CreationContext<'_>,
        menus: &[Menu],
        lang: Lang,
    ) -> muda::Result<NativeMenu> {
        let menu = muda::Menu::new();
        let window_menu = fill(&menu, menus, lang)?;
        let k_positions = command_k_positions(menus);
        #[cfg(target_os = "windows")]
        let main = attach(cc, &menu, window_menu.as_ref(), &k_positions)?;
        #[cfg(not(target_os = "windows"))]
        attach(cc, &menu, window_menu.as_ref(), &k_positions)?;
        let native = NativeMenu {
            menu,
            shown: menus.to_vec(),
            #[cfg(target_os = "windows")]
            lang,
            #[cfg(target_os = "windows")]
            main,
            #[cfg(target_os = "windows")]
            theme: menu_theme(cc.egui_ctx.theme()),
            #[cfg(target_os = "windows")]
            others: Vec::new(),
        };
        #[cfg(target_os = "windows")]
        native.publish_accelerators();
        Ok(native)
    }

    impl NativeMenu {
        /// Show `menus` instead, when they changed, as when a command
        /// registers or the rail's pages move.
        ///
        /// When only which items can act changed, as when a note opens,
        /// it enables and disables the items in place.
        pub(crate) fn update(&mut self, menus: &[Menu], lang: Lang) -> muda::Result<()> {
            if self.shown == menus {
                return Ok(());
            }
            if same_layout(&self.shown, menus) {
                let enabled = enabled_items(menus);
                set_enabled(&self.menu, &enabled);
                #[cfg(target_os = "windows")]
                for (_, menu) in &self.others {
                    set_enabled(menu, &enabled);
                }
                self.shown = menus.to_vec();
                return Ok(());
            }
            let window_menu = refill(&self.menu, menus, lang)?;
            let k_positions = command_k_positions(menus);
            after_update(&self.menu, window_menu.as_ref(), &k_positions);
            #[cfg(target_os = "windows")]
            {
                self.lang = lang;
                let mut error = None;
                for (_, menu) in &self.others {
                    if let Err(err) = refill(menu, menus, lang) {
                        error.get_or_insert(err);
                    }
                }
                // Always republish accelerator tables after any refill so the
                // hook never holds a destroyed HACCEL.
                self.publish_accelerators();
                if let Some(err) = error {
                    return Err(err);
                }
            }
            self.shown = menus.to_vec();
            Ok(())
        }
    }

    /// Enable or disable each item of `menu` the app handles, in its
    /// submenus at any depth, as `enabled` says by muda item ID.
    pub(super) fn set_enabled(menu: &muda::Menu, enabled: &HashMap<String, bool>) {
        set_enabled_in(menu.items(), enabled);
    }

    /// Enable or disable each of `items` the app handles, and each item of
    /// their submenus at any depth.
    fn set_enabled_in(items: Vec<MenuItemKind>, enabled: &HashMap<String, bool>) {
        for item in items {
            match item {
                MenuItemKind::Submenu(submenu) => set_enabled_in(submenu.items(), enabled),
                MenuItemKind::MenuItem(item) => {
                    if let Some(enabled) = enabled.get(item.id().as_ref())
                        && item.is_enabled() != *enabled
                    {
                        item.set_enabled(*enabled);
                    }
                }
                _ => {}
            }
        }
    }

    /// Take every submenu out of `menu` and fill it with `menus` again.
    /// Returns the Window menu.
    fn refill(menu: &muda::Menu, menus: &[Menu], lang: Lang) -> muda::Result<Option<Submenu>> {
        for item in menu.items() {
            if let MenuItemKind::Submenu(submenu) = item {
                menu.remove(&submenu)?;
            }
        }
        fill(menu, menus, lang)
    }

    /// Append one submenu per menu. Returns the Window menu.
    fn fill(menu: &muda::Menu, menus: &[Menu], lang: Lang) -> muda::Result<Option<Submenu>> {
        let mut window_menu = None;
        for spec in menus {
            let submenu = Submenu::new(&spec.title, true);
            for item in &spec.items {
                let built: Box<dyn IsMenuItem> = match item {
                    MenuItem::Separator => Box::new(PredefinedMenuItem::separator()),
                    MenuItem::System(system) if own_item(item, lang).is_none() => {
                        Box::new(predefined(*system, lang))
                    }
                    _ => {
                        let Some(own) = own_item(item, lang) else {
                            continue;
                        };
                        // Every Edit item is a custom item. muda's
                        // predefined ones send selectors winit's view
                        // doesn't implement, so they'd take the shortcut
                        // and do nothing.
                        Box::new(muda::MenuItem::with_id(
                            item_id(&own.choice),
                            own.label,
                            own.enabled,
                            own.shortcut.as_ref().and_then(accelerator),
                        ))
                    }
                };
                submenu.append(built.as_ref())?;
            }
            // Its title depends on the display language.
            if spec.items.contains(&MenuItem::System(SystemItem::Minimize)) {
                window_menu = Some(submenu.clone());
            }
            menu.append(&submenu)?;
        }
        Ok(window_menu)
    }

    /// The system's own item, with the system's wording in English.
    fn predefined(item: SystemItem, lang: Lang) -> PredefinedMenuItem {
        let label = (lang != Lang::En).then(|| item.label_in(lang));
        match item {
            SystemItem::Services => PredefinedMenuItem::services(label),
            SystemItem::Hide => PredefinedMenuItem::hide(label),
            SystemItem::HideOthers => PredefinedMenuItem::hide_others(label),
            SystemItem::ShowAll => PredefinedMenuItem::show_all(label),
            SystemItem::FullScreen => PredefinedMenuItem::fullscreen(label),
            SystemItem::Minimize => PredefinedMenuItem::minimize(label),
            SystemItem::Zoom => PredefinedMenuItem::maximize(label),
            // The app carries out the rest itself.
            _ => PredefinedMenuItem::separator(),
        }
    }

    #[cfg(target_os = "macos")]
    fn attach(
        _cc: &eframe::CreationContext<'_>,
        menu: &muda::Menu,
        window_menu: Option<&Submenu>,
        k_positions: &[(usize, usize)],
    ) -> muda::Result<()> {
        menu.init_for_nsapp();
        after_update(menu, window_menu, k_positions);
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn after_update(
        _menu: &muda::Menu,
        window_menu: Option<&Submenu>,
        k_positions: &[(usize, usize)],
    ) {
        if let Some(window_menu) = window_menu {
            window_menu.set_as_windows_menu_for_nsapp();
        }
        capture_k_items(k_positions);
        if K_LINKS.load(std::sync::atomic::Ordering::Relaxed) {
            apply_k_shortcut(true);
        }
    }

    #[cfg(target_os = "macos")]
    impl Drop for NativeMenu {
        fn drop(&mut self) {
            K_ITEMS.with(|items| items.borrow_mut().clear());
        }
    }

    #[cfg(target_os = "macos")]
    thread_local! {
        /// The live `NSMenuItem`s whose shortcut is Command+K, captured by
        /// position after each menu build so `leave_k_to_the_note` can clear
        /// and restore their key equivalent regardless of display language.
        static K_ITEMS: std::cell::RefCell<Vec<objc2::rc::Retained<objc2_app_kit::NSMenuItem>>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Capture the live `NSMenuItem`s at `positions` in `NSApp.mainMenu()`.
    #[cfg(target_os = "macos")]
    fn capture_k_items(positions: &[(usize, usize)]) {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;

        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(mtm);
        let Some(main_menu) = app.mainMenu() else {
            K_ITEMS.with(|items| items.borrow_mut().clear());
            return;
        };
        let mut found = Vec::with_capacity(positions.len());
        let menu_count = main_menu.numberOfItems();
        for &(menu_idx, item_idx) in positions {
            let Ok(menu_idx) = isize::try_from(menu_idx) else {
                continue;
            };
            let Ok(item_idx) = isize::try_from(item_idx) else {
                continue;
            };
            if menu_idx >= menu_count {
                continue;
            }
            let Some(top) = main_menu.itemAtIndex(menu_idx) else {
                continue;
            };
            let Some(submenu) = top.submenu() else {
                continue;
            };
            if item_idx >= submenu.numberOfItems() {
                continue;
            }
            if let Some(item) = submenu.itemAtIndex(item_idx) {
                found.push(item);
            }
        }
        K_ITEMS.with(|items| *items.borrow_mut() = found);
    }

    /// Clear or restore `⌘K` on every captured menu item directly via AppKit.
    /// `muda 0.21.2`'s `MenuItem::set_accelerator(None)` is a no-op on macOS,
    /// so we update `keyEquivalent` and `keyEquivalentModifierMask` directly.
    #[cfg(target_os = "macos")]
    fn apply_k_shortcut(links: bool) {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSEventModifierFlags;
        use objc2_foundation::NSString;

        if MainThreadMarker::new().is_none() {
            return;
        }
        let (key, modifiers) = if links {
            (NSString::from_str(""), NSEventModifierFlags::empty())
        } else {
            (NSString::from_str("k"), NSEventModifierFlags::Command)
        };
        K_ITEMS.with(|items| {
            for item in items.borrow().iter() {
                item.setKeyEquivalent(&key);
                item.setKeyEquivalentModifierMask(modifiers);
            }
        });
    }

    /// Attach the menu bar to the main window. Returns the window.
    #[cfg(target_os = "windows")]
    fn attach(
        cc: &eframe::CreationContext<'_>,
        menu: &muda::Menu,
        _window_menu: Option<&Submenu>,
        _k_positions: &[(usize, usize)],
    ) -> muda::Result<isize> {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

        if let Ok(handle) = cc.window_handle()
            && let RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            let hwnd = handle.hwnd.get();
            let theme = menu_theme(cc.egui_ctx.theme());
            // SAFETY: the handle is eframe's live main window.
            unsafe { menu.init_for_hwnd_with_theme(hwnd, theme)? };
            crate::title_bar::tint_caption(hwnd, cc.egui_ctx.theme());
            return Ok(hwnd);
        }
        Ok(0)
    }

    #[cfg(target_os = "windows")]
    fn after_update(
        _menu: &muda::Menu,
        _window_menu: Option<&Submenu>,
        _k_positions: &[(usize, usize)],
    ) {
    }

    /// The menu bar's theme for the appearance Noura draws with, which
    /// can differ from the system's.
    #[cfg(target_os = "windows")]
    pub(crate) fn menu_theme(theme: egui::Theme) -> muda::MenuTheme {
        match theme {
            egui::Theme::Dark => muda::MenuTheme::Dark,
            egui::Theme::Light => muda::MenuTheme::Light,
        }
    }

    #[cfg(target_os = "windows")]
    impl NativeMenu {
        /// Give every window of the app that has no menu bar its own, let
        /// go of the menu bars of windows that closed, and draw every menu
        /// bar in `theme`, the appearance Noura draws with. Returns how
        /// many windows other than the first have one.
        pub(crate) fn cover_windows(&mut self, theme: egui::Theme) -> muda::Result<usize> {
            use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;

            let before = self.others.len();
            // Windows destroyed the menu bar of a window that closed, with
            // the window.
            // SAFETY: IsWindow takes any handle and only reads it.
            self.others
                .retain(|(hwnd, _)| unsafe { IsWindow(*hwnd as _) } != 0);
            // Follow Noura's appearance even when Windows uses another theme.
            let appearance = theme;
            let theme = menu_theme(theme);
            if self.theme != theme {
                // SAFETY: only update handles that still belong to live windows.
                if unsafe { IsWindow(self.main as _) } != 0 {
                    // SAFETY: the main window was checked above.
                    unsafe { self.menu.set_theme_for_hwnd(self.main, theme)? };
                    crate::title_bar::tint_caption(self.main, appearance);
                }
                for (hwnd, menu) in &self.others {
                    // SAFETY: closed windows were removed above.
                    unsafe { menu.set_theme_for_hwnd(*hwnd, theme)? };
                    crate::title_bar::tint_caption(*hwnd, appearance);
                }
                self.theme = theme;
            }
            let mut changed = self.others.len() != before;
            for hwnd in windows_without_menu() {
                // A new window may reuse the handle of one that closed.
                self.others.retain(|(other, _)| *other != hwnd);
                let menu = muda::Menu::new();
                fill(&menu, &self.shown, self.lang)?;
                // SAFETY: the handle is one of this thread's live windows.
                unsafe { menu.init_for_hwnd_with_theme(hwnd, self.theme)? };
                crate::title_bar::tint_caption(hwnd, appearance);
                self.others.push((hwnd, menu));
                changed = true;
            }
            if changed {
                self.publish_accelerators();
            }
            Ok(self.others.len())
        }

        /// Hand the message hook each window's accelerator table.
        fn publish_accelerators(&self) {
            let tables = std::iter::once((self.main, self.menu.haccel()))
                .chain(
                    self.others
                        .iter()
                        .map(|(hwnd, menu)| (*hwnd, menu.haccel())),
                )
                .collect();
            *ACCELERATORS
                .lock()
                .unwrap_or_else(|error| error.into_inner()) = tables;
        }
    }

    #[cfg(target_os = "windows")]
    impl Drop for NativeMenu {
        fn drop(&mut self) {
            ACCELERATORS
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .retain(|(hwnd, _)| {
                    *hwnd != self.main && !self.others.iter().any(|(other, _)| other == hwnd)
                });
        }
    }

    /// This thread's eframe windows that have no menu bar yet: windows
    /// that opened since the last look. winit gives each of its windows
    /// the class "Window Class".
    #[cfg(target_os = "windows")]
    fn windows_without_menu() -> Vec<isize> {
        use windows_sys::{
            Win32::{
                Foundation::{HWND, LPARAM},
                System::Threading::GetCurrentThreadId,
                UI::WindowsAndMessaging::{EnumThreadWindows, GetClassNameW, GetMenu},
            },
            core::BOOL,
        };

        unsafe extern "system" fn add(hwnd: HWND, found: LPARAM) -> BOOL {
            const WINIT_CLASS: &str = "Window Class";
            let mut class = [0u16; 64];
            // SAFETY: the buffer holds `class.len()` characters, and
            // `found` is the vector `windows_without_menu` passed in.
            unsafe {
                let length = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
                let class = String::from_utf16_lossy(&class[..length.max(0) as usize]);
                if class == WINIT_CLASS && GetMenu(hwnd).is_null() {
                    (*(found as *mut Vec<isize>)).push(hwnd as isize);
                }
            }
            1
        }

        let mut found: Vec<isize> = Vec::new();
        // SAFETY: the callback only runs during the call, while `found`
        // lives.
        unsafe {
            EnumThreadWindows(
                GetCurrentThreadId(),
                Some(add),
                &mut found as *mut Vec<isize> as LPARAM,
            );
        }
        found
    }

    /// Each window and its menu bar's accelerator table, for the message
    /// hook.
    #[cfg(target_os = "windows")]
    static ACCELERATORS: std::sync::Mutex<Vec<(isize, isize)>> = std::sync::Mutex::new(Vec::new());

    /// Whether the focused window's note links its selection with Mod+K,
    /// so the key stays with it rather than opening search from the menu.
    static K_LINKS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// Update `slot` and run `apply` only when the state actually changes.
    #[cfg(any(target_os = "macos", test))]
    pub(super) fn transition_k_links(
        slot: &std::sync::atomic::AtomicBool,
        links: bool,
        apply: impl FnOnce(bool),
    ) {
        if slot.swap(links, std::sync::atomic::Ordering::Relaxed) != links {
            apply(links);
        }
    }

    /// Note whether Mod+K belongs to the focused window's note now.
    pub(crate) fn leave_k_to_the_note(links: bool) {
        #[cfg(target_os = "macos")]
        transition_k_links(&K_LINKS, links, apply_k_shortcut);
        #[cfg(target_os = "windows")]
        K_LINKS.store(links, std::sync::atomic::Ordering::Relaxed);
    }

    /// winit's message hook: turns menu shortcuts into menu choices before
    /// the window sees the key, with the accelerator table of the window
    /// that got it. Returns true when it handled the message.
    #[cfg(target_os = "windows")]
    pub(crate) fn translate_accelerator(message: *const std::ffi::c_void) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GA_ROOT, GetAncestor, MSG, TranslateAcceleratorW, WM_KEYDOWN,
        };

        let message = message.cast::<MSG>();
        // A letter's virtual key is its capital's ASCII code.
        // SAFETY: winit passes a valid MSG for the duration of the hook.
        let pressed_k =
            unsafe { (*message).message == WM_KEYDOWN && (*message).wParam == usize::from(b'K') };
        if pressed_k && K_LINKS.load(std::sync::atomic::Ordering::Relaxed) {
            return false;
        }
        // SAFETY: winit passes a valid MSG for the duration of the hook,
        // and GetAncestor only reads the handle.
        let window = unsafe { GetAncestor((*message).hwnd, GA_ROOT) };
        let Some(table) = ACCELERATORS
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .iter()
            .find(|(hwnd, table)| *hwnd == window as isize && *table != 0)
            .map(|(_, table)| *table)
        else {
            return false;
        };
        // SAFETY: as above; the table belongs to that window's live menu.
        unsafe { TranslateAcceleratorW(window, table as _, message) != 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Accelerator {
        text.parse().unwrap()
    }

    #[test]
    fn shortcuts_become_accelerators_on_the_platform_command_key() {
        let cases = [
            (Shortcut::command(Key::N), "CmdOrCtrl+N"),
            (Shortcut::command(Key::N).with_shift(), "CmdOrCtrl+Shift+N"),
            (
                Shortcut::command(Key::CloseBracket).with_shift(),
                "CmdOrCtrl+Shift+BracketRight",
            ),
            (Shortcut::command(Key::Backslash), "CmdOrCtrl+Backslash"),
            (Shortcut::command(Key::Num2), "CmdOrCtrl+Digit2"),
            (Shortcut::command(Key::Comma), "CmdOrCtrl+Comma"),
            (Shortcut::command(Key::Plus), "CmdOrCtrl+Equal"),
            (Shortcut::ctrl(Key::Tab), "Control+Tab"),
            (Shortcut::new(Key::F2), "F2"),
            // A page's keys on macOS and elsewhere, and Next tab's.
            (
                Shortcut::command(Key::Num2).with_ctrl(),
                "CmdOrCtrl+Control+Digit2",
            ),
            (Shortcut::new(Key::Num2).with_alt(), "Alt+Digit2"),
            (Shortcut::ctrl(Key::PageDown), "Control+PageDown"),
            (
                Shortcut::command(Key::ArrowRight).with_alt(),
                "CmdOrCtrl+Alt+ArrowRight",
            ),
        ];
        for (shortcut, expected) in cases {
            assert_eq!(accelerator(&shortcut), Some(parse(expected)), "{expected}");
        }
        assert_eq!(accelerator(&Shortcut::new(Key::Letters)), None);
    }

    #[test]
    fn every_item_the_app_handles_comes_back_from_its_menu_id() {
        let mut choices = vec![Choice::Command("new-note".to_owned())];
        choices.extend(OWN_ITEMS.map(Choice::System));
        for choice in choices {
            let id = muda::MenuId::new(item_id(&choice));
            assert_eq!(choice_for(&id), Some(choice));
        }
        let services = muda::MenuId::new(item_id(&Choice::System(SystemItem::Services)));
        assert_eq!(choice_for(&services), None, "the system handles Services");
        assert_eq!(choice_for(&muda::MenuId::new("unknown")), None);
    }

    #[test]
    fn the_edit_items_answer_to_their_usual_shortcuts() {
        let shortcut = Shortcut::command;
        let items: Vec<_> = OWN_ITEMS
            .into_iter()
            .filter_map(|item| own_item(&MenuItem::System(item), Lang::En))
            .map(|item| (item.label, item.shortcut))
            .collect();
        assert_eq!(
            items,
            [
                ("Undo".to_owned(), Some(shortcut(Key::Z))),
                ("Redo".to_owned(), Some(shortcut(Key::Z).with_shift())),
                ("Cut".to_owned(), Some(shortcut(Key::X))),
                ("Copy".to_owned(), Some(shortcut(Key::C))),
                ("Paste".to_owned(), Some(shortcut(Key::V))),
                ("Select All".to_owned(), Some(shortcut(Key::A))),
            ]
        );
        let undo = own_item(&MenuItem::System(SystemItem::Undo), Lang::Fr).unwrap();
        assert_eq!(undo.label, "Annuler");
        let fr_labels: Vec<String> = OWN_ITEMS
            .into_iter()
            .filter_map(|item| own_item(&MenuItem::System(item), Lang::Fr))
            .map(|item| item.label)
            .collect();
        assert_eq!(
            fr_labels,
            [
                "Annuler",
                "Rétablir",
                "Couper",
                "Copier",
                "Coller",
                "Tout sélectionner",
            ]
        );
        let es_labels: Vec<String> = OWN_ITEMS
            .into_iter()
            .filter_map(|item| own_item(&MenuItem::System(item), Lang::Es))
            .map(|item| item.label)
            .collect();
        assert_eq!(
            es_labels,
            [
                "Deshacer",
                "Rehacer",
                "Cortar",
                "Copiar",
                "Pegar",
                "Seleccionar todo",
            ]
        );
    }

    #[test]
    fn a_registered_command_in_the_menu_model_becomes_an_item_the_app_runs() {
        let item = MenuItem::Command {
            id: "test.ping".to_owned(),
            label: "Ping".to_owned(),
            shortcut: Some(Shortcut::command(Key::P).with_shift()),
            enabled: true,
        };
        let own = own_item(&item, Lang::En).unwrap();
        assert_eq!(own.choice, Choice::Command("test.ping".to_owned()));
        assert_eq!(own.label, "Ping");
        assert!(own.enabled);
        assert_eq!(
            own.shortcut.as_ref().and_then(accelerator),
            Some(parse("CmdOrCtrl+Shift+P"))
        );
        assert_eq!(
            own_item(&MenuItem::System(SystemItem::Services), Lang::En),
            None
        );
    }

    #[test]
    fn a_command_that_can_t_act_changes_only_its_item_s_enabled_state() {
        let menu = |enabled| {
            vec![app_core::Menu {
                title: "File".to_owned(),
                items: vec![
                    MenuItem::Command {
                        id: "share-link".to_owned(),
                        label: "Share note…".to_owned(),
                        shortcut: None,
                        enabled,
                    },
                    MenuItem::System(SystemItem::Copy),
                ],
            }]
        };
        assert!(same_layout(&menu(true), &menu(false)));
        let enabled = enabled_items(&menu(false));
        assert_eq!(
            enabled.get(&item_id(&Choice::Command("share-link".to_owned()))),
            Some(&false)
        );
        assert_eq!(
            enabled.get(&item_id(&Choice::System(SystemItem::Copy))),
            Some(&true)
        );
        let mut renamed = menu(true);
        renamed[0].title = "Edit".to_owned();
        assert!(!same_layout(&menu(true), &renamed));
    }

    /// An item in a submenu of a submenu takes its enabled state in place
    /// too. muda builds menus only on the main thread on macOS, where a
    /// test runs on a thread of its own, so the test runs on Windows.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[cfg_attr(
        target_os = "macos",
        ignore = "muda builds menus only on the main thread"
    )]
    #[test]
    fn items_in_nested_submenus_are_enabled_and_disabled_in_place() {
        let id = |command: &str| item_id(&Choice::Command(command.to_owned()));
        let item = |command: &str| muda::MenuItem::with_id(id(command), command, true, None);
        let menu = muda::Menu::new();
        let file = muda::Submenu::new("File", true);
        let share = muda::Submenu::new("Share", true);
        let (new_note, share_link) = (item("new-note"), item("share-link"));
        share.append(&share_link).unwrap();
        file.append(&new_note).unwrap();
        file.append(&share).unwrap();
        menu.append(&file).unwrap();

        let enabled = HashMap::from([(id("new-note"), true), (id("share-link"), false)]);
        native::set_enabled(&menu, &enabled);
        assert!(new_note.is_enabled());
        assert!(!share_link.is_enabled());

        let enabled = HashMap::from([(id("new-note"), false), (id("share-link"), true)]);
        native::set_enabled(&menu, &enabled);
        assert!(!new_note.is_enabled());
        assert!(share_link.is_enabled());
    }

    /// Runs an Edit item and feeds the main window the input it asks
    /// for, the way `eframe::App::raw_input_hook` does.
    fn choose(harness: &mut egui_kittest::Harness<'static, String>, item: SystemItem) {
        let ctx = harness.ctx.clone();
        let mut edit = EditInput::default();
        edit.run(&ctx, item);
        let mut input = egui::RawInput::default();
        edit.inject(&mut input);
        harness.input_mut().events.extend(input.events);
        harness.run();
    }

    #[test]
    fn edit_menu_select_all_undo_and_redo_act_on_the_focused_field() {
        use egui_kittest::kittest::Queryable;

        let mut harness = egui_kittest::Harness::builder()
            .with_step_dt(0.5)
            .build_ui_state(
                |ui, text: &mut String| {
                    let label = ui.label("Name");
                    ui.text_edit_singleline(text).labelled_by(label.id);
                },
                String::new(),
            );
        harness.run();
        harness.get_by_label("Name").focus();
        harness.run();
        harness.get_by_label("Name").type_text("hello world");
        harness.run_steps(3);

        choose(&mut harness, SystemItem::SelectAll);
        harness.get_by_label("Name").type_text("x");
        harness.run_steps(3);
        assert_eq!(harness.state(), "x");

        choose(&mut harness, SystemItem::Undo);
        assert_eq!(harness.state(), "hello world");
        choose(&mut harness, SystemItem::Redo);
        assert_eq!(harness.state(), "x");
    }

    #[test]
    fn cut_copy_and_paste_ask_eframe_for_the_matching_window_command() {
        for (item, request) in [
            (SystemItem::Cut, ViewportCommand::RequestCut),
            (SystemItem::Copy, ViewportCommand::RequestCopy),
            (SystemItem::Paste, ViewportCommand::RequestPaste),
        ] {
            let mut harness = egui_kittest::Harness::new_ui(|ui| {
                ui.label("Window");
            });
            harness.run();
            let ctx = harness.ctx.clone();
            EditInput::default().run(&ctx, item);
            harness.step();
            let commands = &harness.output().viewport_output[&ViewportId::ROOT].commands;
            assert_eq!(commands, &[request], "{item:?}");
        }
    }

    /// Noura's own appearance picks the menu bar's theme, so a dark Noura
    /// on a light Windows gets a dark menu bar.
    #[cfg(target_os = "windows")]
    #[test]
    fn the_menu_bar_follows_the_appearance_noura_draws_with() {
        let ctx = egui::Context::default();
        for (preference, theme) in [
            (egui::ThemePreference::Dark, muda::MenuTheme::Dark),
            (egui::ThemePreference::Light, muda::MenuTheme::Light),
        ] {
            ctx.set_theme(preference);
            assert_eq!(native::menu_theme(ctx.theme()), theme, "{preference:?}");
        }
    }

    #[test]
    fn command_k_positions_find_search_in_every_language() {
        for (file_title, search_label) in [
            ("File", "Search…"),
            ("Fichier", "Rechercher…"),
            ("Archivo", "Buscar…"),
        ] {
            let menus = vec![
                app_core::Menu {
                    title: "Noura".to_owned(),
                    items: vec![MenuItem::System(SystemItem::Hide)],
                },
                app_core::Menu {
                    title: file_title.to_owned(),
                    items: vec![
                        MenuItem::Command {
                            id: "new-note".to_owned(),
                            label: "New note".to_owned(),
                            shortcut: Some(Shortcut::command(Key::N)),
                            enabled: true,
                        },
                        MenuItem::Separator,
                        MenuItem::Command {
                            id: "command-palette".to_owned(),
                            label: search_label.to_owned(),
                            shortcut: Some(Shortcut::command(Key::K)),
                            enabled: true,
                        },
                        MenuItem::Command {
                            id: "other-k".to_owned(),
                            label: "Other".to_owned(),
                            shortcut: Some(Shortcut::command(Key::K).with_shift()),
                            enabled: true,
                        },
                    ],
                },
            ];
            assert_eq!(command_k_positions(&menus), vec![(1, 2)], "{search_label}");
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn leave_k_to_the_note_toggles_cleanly() {
        use std::sync::atomic::AtomicBool;

        let slot = AtomicBool::new(false);
        let mut applied = Vec::new();

        native::transition_k_links(&slot, false, |v| applied.push(v));
        assert!(applied.is_empty(), "unchanged false should not apply");

        native::transition_k_links(&slot, true, |v| applied.push(v));
        assert_eq!(applied, vec![true]);

        native::transition_k_links(&slot, true, |v| applied.push(v));
        assert_eq!(applied, vec![true], "unchanged true should not apply again");

        native::transition_k_links(&slot, false, |v| applied.push(v));
        assert_eq!(applied, vec![true, false]);

        // Calling the public entry point off the main thread stays safe.
        native::leave_k_to_the_note(true);
        native::leave_k_to_the_note(false);
    }
}
