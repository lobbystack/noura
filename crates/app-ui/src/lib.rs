//! The egui screens and the widget kit that draws plugin UI.
//!
//! This crate calls only `app-core`: it draws [`App`]'s view state and sends
//! it what people do.

mod account;
mod ai;
mod browser_pane;
mod calendar_settings;
mod common;
mod connected_tools;
mod dates;
mod dialogs;
mod editor_words;
mod escape;
mod finder;
mod folder_sync;
pub mod fonts;
pub mod graph;
mod icons;
mod ignored_files;
mod image_decoders;
mod image_view;
mod inbox;
mod keys;
pub(crate) mod kit;
mod location;
mod markdown;
mod math;
mod members;
mod mermaid;
mod note;
mod note_images;
mod note_links;
mod onboarding;
mod orb_capabilities;
mod orbs_settings;
mod palette;
mod pdf_view;
mod platform_metrics;
mod plugin_view;
mod plugins;
mod presses;
mod preview;
mod rail;
pub mod recording_canvas;
pub mod recording_pill;
mod selection;
mod settings;
mod share;
mod shortcut_mode_modal;
mod shortcuts;
mod side_panel;
mod speech;
mod tab_bar;
pub mod theme;
mod toasts;
mod tree;
mod updates;
mod waiting;
mod web_search;
mod window_controls;
mod workspace;

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use app_core::{
    App, Appearance, Area, CommandSource, DragOut, KeyPress, Layer, Menu, Platform, PluginSource,
    Screen, Shortcut, TabId,
};
use egui::{Event, Id, ThemePreference, ViewportId};

use dialogs::{Dialogs, Purpose};

pub use common::{take_title_bar_double_click, take_window_menu_request};
pub use dialogs::{Answer, FolderPicker};
/// Finds misspelled words for the notes, such as the system's spell
/// checker.
pub use editor_egui::SpellChecker;
pub use pdf_view::SHOW_WAITING_AFTER as PDF_WAITING_SHOWS_AFTER;
pub use rail::{WindowButtons, window_buttons};
pub use window_controls::{WindowControl, WindowControls};

/// How often a window checks on a running note save while it draws no
/// frame.
const SAVE_CHECK: Duration = Duration::from_millis(100);

/// How many windows this process has made, which numbers the next.
static WINDOWS: AtomicU64 = AtomicU64::new(0);

/// A window's contents.
pub struct NouraUi {
    app: App,
    dialogs: Dialogs,
    /// Quit ran in this window.
    quitting: bool,
    tree: tree::TreeView,
    settings: settings::SettingsView,
    onboarding: onboarding::flow::OnboardingView,
    plugin_install: plugins::InstallView,
    /// The prompt that asks before a tool call the model wants runs.
    tool_prompt: ai::ToolPromptView,
    /// The workspace whose options menu is open in the switcher.
    switcher_options: Option<String>,
    tab_bar: tab_bar::TabBarView,
    side_panel: side_panel::SidePanelView,
    palette: palette::PaletteView,
    /// The editors of the notes open in tabs.
    notes: note::NoteView,
    /// The PDF tabs' fields and pictures.
    pdfs: pdf_view::PdfViews,
    /// The image tabs' bytes in egui.
    images: image_view::ImageViews,
    /// The graphs open in tabs.
    graphs: graph::Graphs,
    /// Uploaded thumbnail textures for the Files home gallery.
    gallery: inbox::GalleryTextures,
    /// Keys typed in the same frame as the shortcut that opened the
    /// palette, for the palette's field on the next frame.
    type_ahead: Vec<Event>,
    /// The tab the document area showed last frame.
    shown_tab: Option<TabId>,
    /// The tab the right side panel showed last frame.
    shown_side_tab: Option<TabId>,
    started: bool,
    /// The title the window shows now.
    title: String,
    /// This window's own salt for IDs in egui's memory. Every window draws
    /// with one egui context, so they share that memory.
    window: Id,
    /// The window's own buttons, for a window the system draws no frame
    /// around, as on Linux. `None` leaves the buttons to the system.
    window_controls: Option<WindowControls>,
    /// What the running plugins show, taken once per draw pass, so every
    /// plugin view the pass draws shows the same state.
    plugin_frame: Arc<app_core::PluginFrame>,
    /// The plugins' popovers this window drew last.
    popovers: Vec<plugin_view::DrawnPopover>,
}

impl NouraUi {
    pub fn new(app: App, picker: Box<dyn FolderPicker>) -> Self {
        Self {
            app,
            dialogs: Dialogs::new(picker),
            title: String::new(),
            quitting: false,
            tree: tree::TreeView::default(),
            settings: settings::SettingsView::default(),
            onboarding: onboarding::flow::OnboardingView::default(),
            plugin_install: plugins::InstallView::default(),
            tool_prompt: ai::ToolPromptView::default(),
            switcher_options: None,
            tab_bar: tab_bar::TabBarView::default(),
            side_panel: side_panel::SidePanelView::default(),
            palette: palette::PaletteView::default(),
            notes: note::NoteView::default(),
            pdfs: pdf_view::PdfViews::default(),
            images: image_view::ImageViews::default(),
            graphs: graph::Graphs::default(),
            gallery: inbox::GalleryTextures::default(),
            type_ahead: Vec::new(),
            shown_tab: None,
            shown_side_tab: None,
            started: false,
            window: Id::unique(("noura-window", WINDOWS.fetch_add(1, Ordering::Relaxed))),
            window_controls: None,
            plugin_frame: Arc::default(),
            popovers: Vec::new(),
        }
    }

    /// Draw the window's minimize, maximize and close buttons in the title
    /// bar row, as `controls` lays them out, and resize the window from its
    /// edges: the window has no frame of its own. `None` leaves both to
    /// the system's frame.
    pub fn set_window_controls(&mut self, controls: Option<WindowControls>) {
        self.window_controls = controls;
    }

    /// Check spelling in notes with `checker`, the system's spell checker,
    /// while the Check spelling setting is on. Without one, Settings
    /// offers no spell check.
    pub fn set_spell_checker(&mut self, checker: Option<Arc<dyn SpellChecker>>) {
        self.notes.spell_checker = checker;
    }

    /// Waits up to `timeout` for the spell checker to answer about the
    /// text the open notes showed, as a test does before it reads what was
    /// checked. Returns whether no answer is left.
    pub fn wait_for_spelling(&self, timeout: std::time::Duration) -> bool {
        self.notes.wait_for_spelling(timeout)
    }

    /// Whether work runs in the background: a workspace opening, a
    /// listing of the files, or plugin calls whose answers the window
    /// hasn't shown yet.
    pub fn is_busy(&self) -> bool {
        self.app.is_busy() || self.app.is_listing() || self.app.is_plugin_work_pending()
    }

    /// The app this window draws.
    pub fn app(&self) -> &App {
        &self.app
    }

    /// Where the note in `tab` shows collaborators' carets, for tests.
    #[doc(hidden)]
    pub fn remote_carets(&self, tab: TabId) -> Vec<usize> {
        self.notes.remote_carets(tab)
    }

    /// The app, to register commands and pages.
    pub fn app_mut(&mut self) -> &mut App {
        &mut self.app
    }

    /// The windows this one opened since the last call: with New window,
    /// or the workspace's other saved windows when it opened. The desktop
    /// shows each one.
    pub fn take_new_windows(&mut self) -> Vec<App> {
        self.app.take_opened_windows()
    }

    /// Close this window once its notes are saved, as its close button
    /// does. What you typed in a note's name or property field goes in
    /// first. See [`App::close_window`].
    pub fn close_window(&mut self) {
        self.notes.commit_drafts(&mut self.app);
        self.app.close_window();
    }

    /// Whether this window must save notes, or wait for an answer about
    /// one, before it closes. The desktop keeps the window open
    /// meanwhile.
    pub fn must_save_before_closing(&self) -> bool {
        self.app.has_unsaved_notes()
            || self.notes.has_drafts()
            || self.app.has_unsaved_plugin_text()
            || self.app.unsaved_prompt().is_some()
    }

    /// Start the note saves that are due, whether or not this window draws
    /// frames. eframe draws none for a minimized, hidden or covered window,
    /// so the desktop calls this in every pass for each window with notes
    /// to save, and the root viewport wakes again when the next save is
    /// due or to check on a running one.
    pub fn keep_saving(&mut self, ctx: &egui::Context) {
        if self.app.is_closed() || !self.app.has_unsaved_notes() {
            return;
        }
        self.app.poll();
        let now = Instant::now();
        self.app.save_due_notes(now);
        if let Some(due) = self.app.next_note_save() {
            ctx.request_repaint_after_for(due.saturating_duration_since(now), ViewportId::ROOT);
        } else if self.app.is_saving_notes() {
            ctx.request_repaint_after_for(SAVE_CHECK, ViewportId::ROOT);
        }
    }

    /// Save every note this window shows and wait for the saves, as the
    /// app ends without asking, as when the system quits Noura at logout.
    /// What you typed in a note's name or property field goes in first.
    /// Returns whether every note is on disk.
    pub fn save_before_exit(&mut self) -> bool {
        if self.app.is_closed() {
            return true;
        }
        self.notes.commit_drafts(&mut self.app);
        self.app.save_notes_before_exit()
    }

    /// Whether something waits for notes to save: this window closing, or
    /// a quit or a workspace switch that waits for every window. See
    /// [`Self::keep_up`].
    pub fn is_waiting(&self) -> bool {
        self.app.is_leaving()
    }

    /// Whether this window asks what to do about a note that couldn't
    /// save.
    pub fn is_asking(&self) -> bool {
        self.app.unsaved_prompt().is_some()
    }

    /// Apply background work and carry out Quit without drawing a frame.
    /// While a window waits for notes to save, the desktop calls this for
    /// it even when it draws nothing, as when it is minimized, so it
    /// closes once they are saved. During a quit or a workspace switch
    /// every window waits, and the one that asked goes ahead once all of
    /// them have saved.
    pub fn keep_up(&mut self, ctx: &egui::Context) {
        if self.app.is_closed() {
            return;
        }
        self.app.poll();
        self.close_requested_windows(ctx);
    }

    /// Whether this window has closed, so the desktop stops showing it.
    pub fn is_closed(&self) -> bool {
        self.app.is_closed()
    }

    /// Whether this window closed as the last one and hides until it
    /// shows again, as on macOS. See [`App::hide_when_last_closes`].
    pub fn is_hidden(&self) -> bool {
        self.app.is_hidden()
    }

    /// Whether Quit ran in this window. The desktop then lets every
    /// window go at once, and they all come back at the next launch.
    pub fn is_quitting(&self) -> bool {
        self.quitting
    }

    /// The menu bar the native menus show, built from the command
    /// registry.
    pub fn menu_bar(&self) -> Vec<Menu> {
        self.app.menu_bar()
    }

    /// A number that changes whenever [`Self::menu_bar`] could.
    pub fn menu_key(&self) -> u64 {
        self.app.menu_key()
    }

    /// The active display language.
    pub fn lang(&self) -> app_core::i18n::Lang {
        self.app.lang()
    }

    /// Run the command a native menu item stands for, chosen at `at`.
    /// What you typed in a note's name or property field goes in first.
    pub fn run_menu_command(&mut self, id: &str, at: Instant) -> bool {
        self.notes.commit_drafts(&mut self.app);
        self.app.run_command(id, CommandSource::Menu, at)
    }

    /// Whether Mod-K links the text selected in a note now, rather than
    /// opening search as its menu item does.
    pub fn links_selection(&self, ctx: &egui::Context) -> bool {
        self.focus_area(ctx) == Some(Area::NoteSelection)
    }

    /// The native drag of a tree row that left the window, for the desktop
    /// shell to start now.
    pub fn take_drag_out(&mut self) -> Option<DragOut> {
        self.app.take_drag_out()
    }

    /// The desktop shell couldn't start the native drag from
    /// [`Self::take_drag_out`].
    pub fn drag_out_failed(&mut self) {
        self.app.drag_out_failed();
    }

    /// The native drag from [`Self::take_drag_out`] ended, wherever it
    /// landed.
    pub fn drag_out_ended(&mut self) {
        self.app.drag_out_ended();
    }

    /// Draw one frame.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        common::track_focus_visible(ui.ctx());
        if !self.started {
            self.started = true;
            // Multiple windows share one egui context, so install fonts and
            // styles once to avoid rebuilding the font atlas per window.
            let installed = Id::unique("noura-theme-installed");
            if !ui
                .ctx()
                .data(|data| data.get_temp::<bool>(installed).unwrap_or(false))
            {
                theme::install(ui.ctx());
                ui.ctx().data_mut(|data| data.insert_temp(installed, true));
            }
            // The desktop app registers a font system with the system's
            // fonts behind Public Sans first; without one, the editor uses
            // Public Sans and egui's own.
            if !editor_egui::has_font_system(ui.ctx()) {
                let mut fonts = editor_egui::fonts::default_font_database();
                editor_egui::fonts::prefer_sans(&mut fonts, fonts::editor_faces());
                editor_egui::register_font_system(ui.ctx(), fonts);
            }
            let ctx = ui.ctx().clone();
            // Each window is its own viewport, which repaints on its own.
            let viewport = ctx.viewport_id();
            self.app.subscribe(move |change| {
                ctx.request_repaint_of(viewport);
                // Only the root viewport runs the desktop's logic, which
                // hands plugins what the kernel queued even while no
                // window draws, as when a recording ends.
                if viewport != ViewportId::ROOT && change == app_core::Change::WorkFinished {
                    ctx.request_repaint_of(ViewportId::ROOT);
                }
            });
        }
        if self.app.is_closed() {
            return;
        }
        let came_forward = ui.input(|input| {
            input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::WindowFocused(true)))
        });
        if came_forward {
            self.app.window_came_forward();
        }
        self.app.poll();
        if self.app.is_closed() {
            return;
        }
        self.take_dialog_answer(ui.ctx());
        common::set_lang(ui.ctx(), self.app.lang());
        apply_preferences(ui.ctx(), &self.app);
        // The window takes the open workspace's name, as the title bar
        // and the Window menu show it.
        let title = self
            .app
            .workspace()
            .map_or_else(|| "Noura".to_owned(), |workspace| workspace.name());
        if title != self.title {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        let now = Instant::now();
        self.app.save_due_notes(now);
        if let Some(due) = self.app.next_note_save() {
            ui.ctx()
                .request_repaint_after(due.saturating_duration_since(now));
        }
        self.notes.retain(&self.app);
        self.pdfs.retain(&self.app);
        self.images.retain(ui.ctx(), &self.app);
        self.graphs.retain(&self.app);
        if self.app.is_busy() || self.app.is_plugin_work_pending() {
            // The change stream wakes the window when the work finishes;
            // this also keeps the loading spinner turning.
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if let Some(next) = self.app.updates().next_check() {
            // Wake the window when the next update check is due.
            ui.ctx()
                .request_repaint_after(next.saturating_duration_since(Instant::now()));
        }
        if let Some(retry) = self.app.next_plugin_retry() {
            ui.ctx()
                .request_repaint_after(retry.saturating_duration_since(Instant::now()));
        }
        let screen = self.app.screen().clone();
        let escape_kept = escape::begin_frame(ui.ctx());
        // Without a workspace, only Quit and Close window take their keys.
        // While Settings records a shortcut's keys, they go to Settings alone.
        if self.app.recording_shortcut().is_none() {
            self.dispatch_keys(ui, escape_kept);
        }
        if self.app.is_closed() {
            // Close window ran: the desktop stops showing this window.
            return;
        }
        // A click on a tab's close button or in the tree can close a note
        // before its fields draw again and report losing the keyboard.
        self.notes.commit_drafts_left(ui.ctx(), &mut self.app);
        let framed = self.window_controls.is_some();
        if (framed || self.app.platform() == Platform::MacOs)
            && !matches!(screen, Screen::Workspace)
        {
            // Without the workspace's title bar row, the window's top
            // still moves it, as a title bar does.
            let viewport = ui.ctx().viewport_rect();
            let top_inset = if framed {
                window_controls::RESIZE_BAND
            } else {
                0.0
            };
            let row = egui::Rect::from_min_max(
                egui::pos2(viewport.left() + top_inset, viewport.top() + top_inset),
                egui::pos2(
                    viewport.right() - top_inset,
                    viewport.top() + common::TITLE_BAR_HEIGHT,
                ),
            );
            common::title_bar_area(ui, row, "window");
        }
        self.plugin_frame = self.app.plugin_frame();
        let workspace_shown = matches!(screen, Screen::Workspace);
        match screen {
            Screen::Loading => kit::loading(ui),
            Screen::Chooser { .. } => onboarding::flow::show(self, ui),
            Screen::Workspace => {
                workspace::show(self, ui);
                onboarding::flow::show_over_workspace(self, ui);
            }
        }
        if !matches!(self.app.screen(), Screen::Loading) {
            toasts::show(self, ui);
        }
        // What waits for you sends no notification while a window you work
        // in shows it.
        if ui
            .ctx()
            .input(|input| input.viewport().focused != Some(false))
        {
            let shown = if workspace_shown {
                waiting::drawn(ui.ctx())
            } else {
                Vec::new()
            };
            self.app.set_waiting_on_screen(shown);
        }
        if let Some(controls) = &self.window_controls {
            // The workspace's title bar row draws them in their place.
            if !workspace_shown {
                window_controls::show(ui, self.window, controls);
            }
        }
        let pass = plugin_view::Pass {
            window: self.window,
            frame: &self.plugin_frame,
        };
        settings::show(
            ui,
            &mut self.app,
            pass,
            &mut self.settings,
            &mut self.dialogs,
            self.notes.spell_checker.is_some(),
        );
        plugins::install_dialog(ui, &mut self.app, &mut self.plugin_install);
        ai::tool_prompt(ui, &mut self.app, &mut self.tool_prompt);
        palette::show(ui, &mut self.app, &mut self.palette);
        share::dialog(ui, &mut self.app);
        note::unsaved_prompt(ui, &mut self.app);
        if self.window_controls.is_some() {
            window_controls::resize_from_edges(ui);
        }
        self.notes.commit_hidden_drafts(&mut self.app);
        let views = plugin_view::end_pass(ui.ctx(), self.window, &mut self.app);
        plugin_view::close_left_popovers(
            ui.ctx(),
            self.window,
            &mut self.popovers,
            &views,
            &mut self.app,
        );
        escape::end_frame(ui.ctx());
        self.close_requested_windows(ui.ctx());
    }

    /// Carry out Quit: close the main window, which ends the app. Each
    /// frame does this; the desktop shell also calls it after menu
    /// choices, which can arrive while the window is hidden and draws no
    /// frame. Close window needs nothing here: the window has closed, see
    /// [`Self::is_closed`], and the desktop stops showing it.
    pub fn close_requested_windows(&mut self, ctx: &egui::Context) {
        if self.app.take_quit() {
            self.quitting = true;
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
        }
    }

    /// The part of the window that has the keyboard, as the command
    /// registry names areas.
    fn focus_area(&self, ctx: &egui::Context) -> Option<Area> {
        let active = self.app.active_tab().map(app_core::Tab::id);
        if self.notes.editor_focused(ctx, active) {
            Some(if self.notes.has_selection(active) {
                Area::NoteSelection
            } else {
                Area::Note
            })
        } else if ctx.text_edit_focused() {
            Some(Area::Writing)
        } else if self.tree.has_focus(ctx) {
            Some(Area::FileTree)
        } else if tab_bar::has_focus(ctx, &self.app) {
            Some(Area::Tabs)
        } else if rail::has_focus(ctx, &self.app) {
            Some(Area::Pages)
        } else {
            None
        }
    }

    /// Run the commands this frame's key presses stand for, and close
    /// what Escape closes, before any view sees them. Keys the focused
    /// view or text field handles stay for it, and so does Escape while
    /// `escape_kept`, as [`escape`] explains. Keys typed after a shortcut
    /// that opens the palette, or switches it to another mode, wait for
    /// the palette's field.
    fn dispatch_keys(&mut self, ui: &mut egui::Ui, escape_kept: bool) {
        let ctx = ui.ctx().clone();
        let typed_ahead = std::mem::take(&mut self.type_ahead);
        let events = ui.input_mut(|input| {
            let mut events = typed_ahead;
            events.append(&mut input.events);
            events
        });
        let platform = self.app.platform();
        let focus = self.focus_area(&ctx);
        let now = Instant::now();
        let mut kept = Vec::with_capacity(events.len());
        let mut palette_opened = false;
        for event in events {
            if palette_opened {
                if matches!(event, Event::Key { .. } | Event::Text(_) | Event::Paste(_)) {
                    self.type_ahead.push(event);
                } else {
                    kept.push(event);
                }
                continue;
            }
            if escape::pressed(&event) {
                let held = matches!(event, Event::Key { repeat: true, .. });
                if !escape_kept
                    && self.app.layers().first() == Some(&Layer::ToolPrompt)
                    && (held || !self.tool_prompt.counts_key(&ctx, &self.app))
                {
                    // It was meant for what showed before this question.
                    continue;
                }
                match (!escape_kept).then(|| self.app.escape()).flatten() {
                    Some(layer) => self.escaped(layer),
                    None => kept.push(event),
                }
                continue;
            }
            let press = match &event {
                Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                } => keys::press(*key, *physical_key, *modifiers, platform),
                _ => None,
            };
            // No command can take the Edit menu's Undo, so it goes here to
            // what you did last, unless you're typing.
            if press.is_some_and(|press| undoes(&press, platform))
                && !matches!(focus, Some(Area::Writing | Area::Note))
                && self.app.can_undo()
            {
                self.app.undo();
                continue;
            }
            let before = self.app.palette().map(|palette| palette.scope);
            if let Some(press) = &press
                && self.app.command_for_key(press, focus).is_some()
            {
                // A command can close the note or move the keyboard before
                // its fields report losing it.
                self.notes.commit_drafts(&mut self.app);
            }
            if press.is_some_and(|press| self.app.press_key(&press, focus, now)) {
                let after = self.app.palette().map(|palette| palette.scope);
                palette_opened = after.is_some() && after != before;
            } else {
                kept.push(event);
            }
        }
        if !self.type_ahead.is_empty() {
            ctx.request_repaint();
        }
        ui.input_mut(|input| input.events = kept);
    }

    /// After Escape closed `layer`, give the keyboard back to the file
    /// tree when the trash question or a rename in it closed, as their
    /// own Cancel does.
    fn escaped(&mut self, layer: Layer) {
        if matches!(layer, Layer::Trash | Layer::Rename) {
            self.tree.refocus();
        }
    }

    fn pick_and_open(&mut self, ctx: &egui::Context) {
        let title = self
            .app
            .lang()
            .pick("Open a folder", "Ouvrir un dossier", "Abrir una carpeta");
        self.dialogs.ask(ctx, Purpose::OpenFolder, title);
    }

    /// Carry out what the system's dialog was open for, once it closed.
    fn take_dialog_answer(&mut self, ctx: &egui::Context) {
        let Some((purpose, mut paths)) = self.dialogs.answered() else {
            return;
        };
        if let Purpose::Attach(attach) = purpose {
            plugin_view::attach_picked(ctx, &mut self.app, &attach, &paths);
            return;
        }
        // A folder, or the recovery kit's file.
        let Some(folder) = paths.pop() else {
            return;
        };
        match purpose {
            Purpose::OpenFolder => self.app.choose_folder(folder),
            Purpose::PlaceWorkspace => self.app.place_new_workspace(folder),
            Purpose::InstallPlugin => self.app.review_plugin(PluginSource::Folder(folder)),
            Purpose::DownloadInvited => {
                if self.app.account().invitation.is_some() {
                    self.app.download_invited(folder);
                }
            }
            Purpose::DownloadWorkspace(workspace) => {
                self.app.download_workspace(workspace, folder);
            }
            Purpose::ExportKit => account::export_kit(&mut self.app, &folder),
            Purpose::RecoveryKit => self.settings.account().choose_kit(folder),
            Purpose::ImportCalendar => {
                let _ = self.app.import_calendar_ics(&folder, None);
            }
            Purpose::Attach(_) => {}
        }
    }
}

/// Whether `press` is ⌘Z on macOS, or Ctrl+Z elsewhere.
fn undoes(press: &KeyPress, platform: Platform) -> bool {
    Shortcut::command(app_core::Key::Z).matches(press, platform)
}

/// Draw with this device's appearance and zoom. In Match system, egui
/// follows the system's appearance as it changes.
fn apply_preferences(ctx: &egui::Context, app: &App) {
    let preferences = app.preferences();
    let theme = match preferences.appearance {
        Appearance::Light => ThemePreference::Light,
        Appearance::Dark => ThemePreference::Dark,
        Appearance::MatchSystem => ThemePreference::System,
    };
    if ctx.options(|options| options.theme_preference) != theme {
        ctx.set_theme(theme);
    }
    if ctx.zoom_factor() != preferences.zoom_factor() {
        ctx.set_zoom_factor(preferences.zoom_factor());
    }
}
