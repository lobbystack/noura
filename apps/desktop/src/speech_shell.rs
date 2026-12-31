//! The desktop side of speech (ADR 0006): the plugins' global shortcuts,
//! registered with the system through `global-hotkey`, and Noura's menu
//! in the macOS menu bar, the Windows notification area or the Linux tray
//! through `tray-icon`, which holds Waiting for you and the Orbs' runs
//! with where each runs, the plugins' entries, Open Noura, Stop all Orbs
//! and Quit Noura. Its icon shows a dot while something waits for you.
//! While the menu shows, closing the last window hides it and Noura keeps
//! running there, so a shortcut, a recording and an Orb's run keep going.
//!
//! Under Wayland, `global-hotkey` can't see keys, so the shortcuts go
//! through the XDG GlobalShortcuts portal, which asks you to confirm them
//! once and hears each press and release. Without the portal you bind
//! `noura --toggle-dictation`, or `noura --shortcut <plugin>/<shortcut>`,
//! in the desktop's keyboard settings; the running copy hears it through
//! its single-instance socket and sends a press, then a release.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use app_core::{App, GlobalShortcut, MenuBarItems, TrayAnswer, TrayMenu};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use muda::{CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{TrayIcon, TrayIconBuilder};

/// The prefix of every tray menu item's ID, which the menu event handler
/// routes here.
pub const TRAY_PREFIX: &str = "tray:";
const OPEN: &str = "tray:open";
const QUIT: &str = "tray:quit";
/// The prefix of the Orbs' entries, before what `App::choose_in_tray`
/// takes.
const ORBS: &str = "tray:orbs:";

/// What the shell heard from the system.
pub enum Heard {
    /// A hotkey's keys went down, or up, at that moment.
    Hotkey(u32, bool, Instant),
    /// A bare modifier shortcut changed state on macOS.
    #[cfg(target_os = "macos")]
    Modifier {
        plugin: String,
        shortcut: String,
        event: crate::macos_modifier::ModifierEvent,
        at: Instant,
    },
    /// The GlobalShortcuts portal heard something.
    #[cfg(target_os = "linux")]
    Portal(crate::linux_portal::Heard),
    Tray(String),
}

/// What the windows should do after a pass.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub open: bool,
    pub quit: bool,
}

pub struct SpeechShell {
    hotkeys: Option<GlobalHotKeyManager>,
    #[cfg(target_os = "macos")]
    modifiers: crate::macos_modifier::MacosModifierMonitor,
    /// The registered keys, by the hotkey's ID: whose shortcut and the
    /// hotkey itself.
    registered: BTreeMap<u32, (String, String, HotKey)>,
    shortcuts: Vec<GlobalShortcut>,
    /// Whether the shortcuts step aside while Settings records keys.
    paused: bool,
    /// The app's [`App::speech_shell_key`] when the shortcuts and the
    /// tray last followed it.
    followed: Option<(u64, u64)>,
    tray: Option<TrayIcon>,
    /// The plugin entries the tray shows, by item ID.
    entries: BTreeMap<String, (String, String)>,
    menus: Vec<MenuBarItems>,
    /// The Orbs' part of the menu, as the app last gave it.
    orbs: TrayMenu,
    /// The Orbs' part the tray shows now.
    shown_orbs: Option<TrayMenu>,
    lang: app_core::i18n::Lang,
    shown_lang: Option<app_core::i18n::Lang>,
    heard: Receiver<Heard>,
    sender: Sender<Heard>,
}

/// Whether the shortcuts go through the GlobalShortcuts portal: under
/// Wayland.
fn portal() -> bool {
    #[cfg(target_os = "linux")]
    {
        crate::linux_portal::wayland()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// The item ID of `plugin`'s entry `id`.
fn entry_id(plugin: &str, id: &str) -> String {
    format!("{TRAY_PREFIX}{plugin}/{id}")
}

impl SpeechShell {
    /// Start listening for global shortcuts. `wake` draws the windows
    /// again, as a press arrives while they're hidden.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (sender, heard) = channel();
        let wake = std::sync::Arc::new(wake);
        #[cfg(target_os = "linux")]
        if crate::linux_portal::wayland() {
            let tell = sender.clone();
            let wake = wake.clone();
            crate::linux_portal::Portal::get().listen(move |heard| {
                if tell.send(Heard::Portal(heard)).is_ok() {
                    wake();
                }
            });
        }
        let hotkeys = if portal() {
            None
        } else {
            match GlobalHotKeyManager::new() {
                Ok(manager) => Some(manager),
                Err(error) => {
                    tracing::warn!(%error, "global shortcuts aren't available");
                    None
                }
            }
        };
        let tell = sender.clone();
        let wake_hotkey = wake.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            let pressed = event.state() == HotKeyState::Pressed;
            if tell
                .send(Heard::Hotkey(event.id(), pressed, Instant::now()))
                .is_ok()
            {
                wake_hotkey();
            }
        }));
        #[cfg(target_os = "macos")]
        let modifiers = {
            let tell = sender.clone();
            let wake_mod = wake.clone();
            crate::macos_modifier::MacosModifierMonitor::new(std::sync::Arc::new(
                move |plugin, shortcut, event, at| {
                    if tell
                        .send(Heard::Modifier {
                            plugin,
                            shortcut,
                            event,
                            at,
                        })
                        .is_ok()
                    {
                        wake_mod();
                    }
                },
            ))
        };
        Self {
            hotkeys,
            #[cfg(target_os = "macos")]
            modifiers,
            registered: BTreeMap::new(),
            shortcuts: Vec::new(),
            paused: false,
            followed: None,
            tray: None,
            entries: BTreeMap::new(),
            menus: Vec::new(),
            orbs: TrayMenu {
                waiting: Vec::new(),
                running: Vec::new(),
            },
            shown_orbs: None,
            lang: app_core::i18n::Lang::En,
            shown_lang: None,
            heard,
            sender,
        }
    }

    /// Show `orbs` as the menu's Orbs part from the next pass.
    pub fn set_orbs(&mut self, orbs: TrayMenu, lang: app_core::i18n::Lang) {
        self.orbs = orbs;
        self.lang = lang;
        crate::recording_window::set_language(lang);
    }

    /// Where the menu event handler sends a tray item's ID.
    pub fn tray_sender(&self) -> Sender<Heard> {
        self.sender.clone()
    }

    /// Whether Noura should stay in the menu bar with every window closed:
    /// a plugin added menu entries or answers a shortcut.
    pub fn keeps_running(&self) -> bool {
        self.tray.is_some()
    }

    /// Follow the app: register the shortcuts it lists, show its menu
    /// entries, and hand presses and choices to it. Returns what the
    /// windows should do.
    pub fn pass(&mut self, app: &mut App) -> Asked {
        let key = Some(app.speech_shell_key());
        if key != self.followed || self.pause_changed(app) {
            self.followed = key;
            self.register(app);
            self.update_tray(app);
        } else if self.shown_orbs.as_ref() != Some(&self.orbs) {
            self.update_tray(app);
        }
        let mut asked = Asked::default();
        while let Ok(heard) = self.heard.try_recv() {
            match heard {
                Heard::Hotkey(id, pressed, at) => {
                    if let Some((plugin, shortcut, _)) = self.registered.get(&id) {
                        app.press_shortcut(plugin, shortcut, pressed, at);
                    }
                }
                #[cfg(target_os = "macos")]
                Heard::Modifier {
                    plugin,
                    shortcut,
                    event,
                    at,
                } => match event {
                    crate::macos_modifier::ModifierEvent::Press => {
                        app.press_shortcut(&plugin, &shortcut, true, at);
                    }
                    crate::macos_modifier::ModifierEvent::Release => {
                        app.press_shortcut(&plugin, &shortcut, false, at);
                    }
                    crate::macos_modifier::ModifierEvent::Cancel => {
                        app.cancel_shortcut(&plugin, &shortcut);
                    }
                },
                #[cfg(target_os = "linux")]
                Heard::Portal(crate::linux_portal::Heard::Shortcut { id, pressed, at }) => {
                    if let Some((plugin, shortcut)) = id.split_once('/') {
                        app.press_shortcut(plugin, shortcut, pressed, at);
                    }
                }
                #[cfg(target_os = "linux")]
                Heard::Portal(crate::linux_portal::Heard::Bound(bound)) => {
                    // Without the portal, `noura --shortcut` still works.
                    let bound = bound.unwrap_or_default();
                    for shortcut in &self.shortcuts {
                        let id = format!("{}/{}", shortcut.plugin, shortcut.id);
                        app.shortcut_registered(
                            &shortcut.plugin,
                            &shortcut.id,
                            bound.contains(&id),
                        );
                    }
                }
                Heard::Tray(id) if id == OPEN => asked.open = true,
                Heard::Tray(id) if id == QUIT => asked.quit = true,
                Heard::Tray(id) if id.starts_with(ORBS) => {
                    if app.choose_in_tray(&id[ORBS.len()..]) == TrayAnswer::Forward {
                        asked.open = true;
                    }
                }
                Heard::Tray(id) => {
                    if let Some((plugin, entry)) = self.entries.get(&id) {
                        app.choose_menu_item(plugin, entry);
                    }
                }
            }
        }
        asked
    }

    /// Whether the shortcuts step aside while Settings records new keys,
    /// so the keys reach Settings.
    fn paused(app: &App) -> bool {
        #[cfg(target_os = "linux")]
        let paused = !portal() && app.global_shortcuts_paused();
        #[cfg(not(target_os = "linux"))]
        let paused = app.global_shortcuts_paused();
        paused
    }

    fn pause_changed(&self, app: &App) -> bool {
        Self::paused(app) != self.paused
    }

    fn register(&mut self, app: &mut App) {
        let wanted = app.global_shortcuts();
        // While Settings records new keys, the system's shortcuts step
        // aside so the keys reach Settings, then come back.
        let paused = Self::paused(app);
        if paused != self.paused {
            self.paused = paused;
            if let Some(manager) = &self.hotkeys {
                for (_, (_, _, hotkey)) in std::mem::take(&mut self.registered) {
                    let _ = manager.unregister(hotkey);
                }
            }
            #[cfg(target_os = "macos")]
            {
                self.modifiers.set_bindings(Vec::new());
            }
            // Registers again once the pause ends.
            self.shortcuts.clear();
        }
        if paused {
            return;
        }
        if wanted == self.shortcuts {
            return;
        }
        #[cfg(target_os = "linux")]
        if portal() {
            let bindings = wanted
                .iter()
                .map(|shortcut| crate::linux_portal::Binding {
                    id: format!("{}/{}", shortcut.plugin, shortcut.id),
                    title: shortcut.title.clone(),
                    keys: shortcut.keys.clone(),
                })
                .collect();
            crate::linux_portal::Portal::get().bind(bindings);
            self.shortcuts = wanted;
            return;
        }
        if let Some(manager) = &self.hotkeys {
            for (_, (_, _, hotkey)) in std::mem::take(&mut self.registered) {
                let _ = manager.unregister(hotkey);
            }
        }
        #[cfg(target_os = "macos")]
        let mut modifier_bindings = Vec::new();
        for shortcut in &wanted {
            #[cfg(target_os = "macos")]
            if let Some(modifier) = crate::macos_modifier::ModifierKey::from_keys(&shortcut.keys) {
                modifier_bindings.push((modifier, (shortcut.plugin.clone(), shortcut.id.clone())));
                continue;
            }
            let Some(manager) = &self.hotkeys else {
                app.shortcut_registered(&shortcut.plugin, &shortcut.id, false);
                continue;
            };
            let parsed = shortcut.keys.parse::<HotKey>();
            let registered = match parsed {
                Ok(hotkey) => match manager.register(hotkey) {
                    Ok(()) => {
                        self.registered.insert(
                            hotkey.id(),
                            (shortcut.plugin.clone(), shortcut.id.clone(), hotkey),
                        );
                        true
                    }
                    Err(error) => {
                        tracing::warn!(%error, keys = %shortcut.keys, "a shortcut's keys are taken");
                        false
                    }
                },
                Err(error) => {
                    tracing::warn!(%error, keys = %shortcut.keys, "a shortcut's keys don't parse");
                    false
                }
            };
            app.shortcut_registered(&shortcut.plugin, &shortcut.id, registered);
        }
        #[cfg(target_os = "macos")]
        {
            let active = self.modifiers.set_bindings(modifier_bindings.clone());
            for (_, (plugin, id)) in modifier_bindings {
                app.shortcut_registered(&plugin, &id, active);
            }
        }
        self.shortcuts = wanted;
    }

    fn update_tray(&mut self, app: &App) {
        if !tray_supported() {
            return;
        }
        let menus = app.tray_menu();
        let orbs = self.orbs.clone();
        // The plugins' shortcuts count while they step aside, and the Orbs
        // while something waits or runs.
        let wanted = !menus.is_empty()
            || !app.global_shortcuts().is_empty()
            || !orbs.waiting.is_empty()
            || !orbs.running.is_empty();
        if !wanted {
            self.tray = None;
            self.menus.clear();
            self.entries.clear();
            self.shown_orbs = Some(orbs);
            return;
        }
        if self.tray.is_some()
            && menus == self.menus
            && self.shown_orbs.as_ref() == Some(&orbs)
            && self.shown_lang == Some(self.lang)
        {
            return;
        }
        let dot_changed = self
            .shown_orbs
            .as_ref()
            .is_none_or(|shown| shown.dot() != orbs.dot());
        let (menu, entries) = build_menu(&menus, &orbs, self.lang);
        self.entries = entries;
        self.menus = menus;
        self.shown_orbs = Some(orbs.clone());
        self.shown_lang = Some(self.lang);
        match &self.tray {
            Some(tray) => {
                tray.set_menu(Some(Box::new(menu)));
                if dot_changed {
                    #[cfg(target_os = "macos")]
                    let shown = tray.set_icon_templated(Some(icon(orbs.dot())));
                    #[cfg(not(target_os = "macos"))]
                    let shown = tray.set_icon(Some(icon(orbs.dot())));
                    if let Err(error) = shown {
                        tracing::warn!(%error, "the menu bar item's dot didn't change");
                    }
                }
            }
            None => {
                let builder = TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_tooltip("Noura");
                #[cfg(target_os = "macos")]
                let builder = builder.with_icon_templated(icon(orbs.dot()));
                #[cfg(not(target_os = "macos"))]
                let builder = builder.with_icon(icon(orbs.dot()));
                let built = builder.build();
                match built {
                    Ok(tray) => self.tray = Some(tray),
                    Err(error) => tracing::warn!(%error, "the menu bar item didn't show"),
                }
            }
        }
    }
}

/// Whether Noura shows a tray. Not on Linux: tray-icon needs GTK running on
/// the thread that builds the tray and panics without it, and GNOME shows no
/// tray without an extension, so closing the last window would leave Noura
/// running with no way back to it.
fn tray_supported() -> bool {
    !cfg!(target_os = "linux")
}

/// The tray menu: Waiting for you and Running, each under its heading,
/// then each plugin's entries, then Open Noura, Stop all Orbs and Quit
/// Noura.
fn build_menu(
    menus: &[MenuBarItems],
    orbs: &TrayMenu,
    lang: app_core::i18n::Lang,
) -> (Menu, BTreeMap<String, (String, String)>) {
    let menu = Menu::new();
    let mut ids = BTreeMap::new();
    for (heading, entries) in [
        (app_core::tray_waiting_label(lang), &orbs.waiting),
        (app_core::tray_running_label(lang), &orbs.running),
    ] {
        if entries.is_empty() {
            continue;
        }
        let _ = menu.append(&MenuItem::new(heading, false, None));
        for entry in entries.iter() {
            let label = match &entry.detail {
                Some(detail) => format!("{} \u{b7} {detail}", entry.label),
                None => entry.label.clone(),
            };
            let _ = menu.append(&MenuItem::with_id(
                MenuId::new(format!("{ORBS}{}", entry.id)),
                label,
                true,
                None,
            ));
        }
        let _ = menu.append(&PredefinedMenuItem::separator());
    }
    for items in menus {
        if items.entries.is_empty() {
            continue;
        }
        let mut submenus: BTreeMap<String, Submenu> = BTreeMap::new();
        for entry in &items.entries {
            let id = entry_id(&items.plugin, &entry.id);
            let added: Result<(), muda::Error> = match entry.kind {
                plugin_host::MenuBarEntryKind::Separator => append(
                    &menu,
                    &submenus,
                    entry.parent.as_deref(),
                    &PredefinedMenuItem::separator(),
                ),
                plugin_host::MenuBarEntryKind::Submenu => {
                    let submenu = Submenu::with_id(MenuId::new(&id), &entry.label, entry.enabled);
                    let added = append(&menu, &submenus, entry.parent.as_deref(), &submenu);
                    submenus.insert(entry.id.clone(), submenu);
                    added
                }
                plugin_host::MenuBarEntryKind::Item => {
                    ids.insert(id.clone(), (items.plugin.clone(), entry.id.clone()));
                    match entry.checked {
                        Some(checked) => append(
                            &menu,
                            &submenus,
                            entry.parent.as_deref(),
                            &CheckMenuItem::with_id(
                                MenuId::new(&id),
                                &entry.label,
                                entry.enabled,
                                checked,
                                None,
                            ),
                        ),
                        None => append(
                            &menu,
                            &submenus,
                            entry.parent.as_deref(),
                            &MenuItem::with_id(MenuId::new(&id), &entry.label, entry.enabled, None),
                        ),
                    }
                }
            };
            if let Err(error) = added {
                tracing::warn!(%error, "a menu bar entry didn't show");
            }
        }
        let _ = menu.append(&PredefinedMenuItem::separator());
    }
    let _ = menu.append(&MenuItem::with_id(
        MenuId::new(OPEN),
        app_core::tray_open_label(lang),
        true,
        None,
    ));
    if !orbs.waiting.is_empty() || !orbs.running.is_empty() {
        let _ = menu.append(&MenuItem::with_id(
            MenuId::new(format!("{ORBS}{}", app_core::TRAY_STOP_ALL)),
            app_core::tray_stop_all_label(lang),
            true,
            None,
        ));
    }
    let _ = menu.append(&MenuItem::with_id(
        MenuId::new(QUIT),
        lang.pick("Quit Noura", "Quitter Noura", "Salir de Noura"),
        true,
        None,
    ));
    (menu, ids)
}

fn append(
    menu: &Menu,
    submenus: &BTreeMap<String, Submenu>,
    parent: Option<&str>,
    item: &dyn muda::IsMenuItem,
) -> Result<(), muda::Error> {
    match parent.and_then(|parent| submenus.get(parent)) {
        Some(submenu) => submenu.append(item),
        None => menu.append(item),
    }
}

/// The tray icon, with a dot at its top right while something waits for
/// you. On macOS, Noura's glyph as a template image, which the system
/// draws white or black to match the menu bar and highlights when
/// clicked, as every other menu bar icon; elsewhere, the 32-pixel app
/// icon.
fn icon(dot: bool) -> tray_icon::Icon {
    let (mut rgba, width, height) = icon_pixels().unwrap_or_else(|| (vec![0; 32 * 32 * 4], 32, 32));
    if dot {
        add_dot(&mut rgba, width, height);
    }
    tray_icon::Icon::from_rgba(rgba, width, height).unwrap_or_else(|_| {
        tray_icon::Icon::from_rgba(vec![0; 32 * 32 * 4], 32, 32).expect("a blank icon")
    })
}

/// The dot's color: the template's black, which the system tints, or the
/// orange of a waiting Orb.
const DOT: [u8; 4] = if TEMPLATE_ICON {
    [0, 0, 0, 255]
} else {
    [0xf5, 0x8a, 0x1f, 255]
};

/// Paint the dot over the icon's top right corner, a quarter of its side
/// across.
fn add_dot(rgba: &mut [u8], width: u32, height: u32) {
    let radius = width.min(height) as f32 / 8.0;
    let center = (width as f32 - radius - 1.0, radius + 1.0);
    for y in 0..height {
        for x in 0..width {
            let distance =
                ((x as f32 + 0.5 - center.0).powi(2) + (y as f32 + 0.5 - center.1).powi(2)).sqrt();
            if distance <= radius {
                let at = ((y * width + x) * 4) as usize;
                rgba[at..at + 4].copy_from_slice(&DOT);
            }
        }
    }
}

/// Whether [`icon`] is a template image.
const TEMPLATE_ICON: bool = cfg!(target_os = "macos");

/// The 18 pt glyph at 2x, in black with alpha.
const TEMPLATE_2X: &[u8] = include_bytes!("../icons/tray-template@2x.png");

/// The menu bar's height in points. `tray-icon` draws an icon this many
/// pixels tall or taller at this height.
const MENU_BAR_POINTS: u32 = 22;

/// The pixels of [`icon`], as RGBA with its width and height.
fn icon_pixels() -> Option<(Vec<u8>, u32, u32)> {
    if TEMPLATE_ICON {
        template_pixels()
    } else {
        decode_png(include_bytes!("../icons/32x32.png"))
    }
}

/// The 18 pt glyph at 2x, centered in a 22 pt square. `tray-icon` sizes
/// an icon in points by its pixels, up to the menu bar's 22 pt, so 44
/// pixels draw at 22 pt, exactly 2x on a Retina display, and the glyph
/// keeps its 18 pt with the menu bar's margin around it.
fn template_pixels() -> Option<(Vec<u8>, u32, u32)> {
    let (glyph, width, height) = decode_png(TEMPLATE_2X)?;
    let side = MENU_BAR_POINTS * 2;
    let (left, top) = ((side - width) / 2, (side - height) / 2);
    let mut rgba = vec![0; (side * side * 4) as usize];
    for (row, line) in glyph.chunks_exact((width * 4) as usize).enumerate() {
        let at = (((top + row as u32) * side + left) * 4) as usize;
        rgba[at..at + line.len()].copy_from_slice(line);
    }
    Some((rgba, side, side))
}

/// A PNG's pixels as RGBA, with its width and height.
fn decode_png(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    let rgba = match frame.color_type {
        png::ColorType::Rgba => buffer[..frame.buffer_size()].to_vec(),
        png::ColorType::Rgb => buffer[..frame.buffer_size()]
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|[red, green, blue]| [*red, *green, *blue, 255])
            .collect(),
        _ => return None,
    };
    Some((rgba, frame.width, frame.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_bar_template_is_a_black_glyph_at_2x_with_a_margin() {
        let (glyph, width, height) = decode_png(TEMPLATE_2X).unwrap();
        assert_eq!((width, height), (36, 36));
        // Black, so only its alpha counts, as for every template image.
        assert!(
            glyph
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[..3] == [0, 0, 0])
        );
        assert!(glyph.as_chunks::<4>().0.iter().any(|pixel| pixel[3] == 255));

        let (rgba, side, _) = template_pixels().unwrap();
        assert_eq!(side, 44);
        let alpha = |x: u32, y: u32| rgba[((y * side + x) * 4 + 3) as usize];
        // Nothing within 2 pt of an edge.
        for along in 0..side {
            for inset in 0..4 {
                assert_eq!(alpha(along, inset), 0);
                assert_eq!(alpha(along, side - 1 - inset), 0);
                assert_eq!(alpha(inset, along), 0);
                assert_eq!(alpha(side - 1 - inset, along), 0);
            }
        }
        let shown = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] > 0)
            .count();
        let drawn = glyph
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] > 0)
            .count();
        assert_eq!(shown, drawn);
    }

    #[test]
    fn the_icon_shows_a_dot_while_something_waits() {
        let (mut rgba, width, height) = icon_pixels().unwrap();
        let before = rgba.clone();
        add_dot(&mut rgba, width, height);
        let corner = (((width / 8) * width + width - width / 8) * 4) as usize;
        assert_eq!(rgba[corner..corner + 4], DOT);
        assert_ne!(rgba, before);
    }

    #[test]
    fn the_tray_icon_decodes() {
        let (rgba, width, height) = icon_pixels().unwrap();
        assert_eq!(rgba.len(), (width * height * 4) as usize);
        assert!(decode_png(include_bytes!("../icons/32x32.png")).is_some());
    }
}
