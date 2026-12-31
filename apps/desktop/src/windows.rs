//! Noura's windows. The root viewport shows the first window, and every
//! other window is a deferred egui viewport that draws on its own. All of
//! them share one `app-core` session.
//!
//! eframe quits when the root viewport closes, so closing the first
//! window while others stay open hides the root viewport instead, and it
//! keeps hosting the others. On Windows and Linux closing the last window
//! quits, and so does Quit, which keeps every window for the next launch.
//! On macOS Noura stays open without windows, as Safari and Preview do:
//! the last window closes its tabs and hides, and the Dock, a later launch
//! or a menu item shows it again. A window closes once its notes are
//! saved, and Quit waits for every window's notes.
//!
//! The shell around the windows lives here too: the native menu bar,
//! whose choices go to the window that had focus last, the Edit items'
//! input, file drags, a later launch's request to come forward, the quit
//! that restarting to update asks for, and the smoke run.

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use app_core::App;
use app_ui::{FolderPicker, NouraUi, SpellChecker};
use eframe::egui::{
    self, Context, Pos2, Vec2, ViewportBuilder, ViewportCommand, ViewportId, ViewportInfo,
    mutex::Mutex, pos2, vec2,
};

use crate::{
    file_drag::{DragSource, FileDrag},
    instance::Instance,
    menu::{Choice, EditInput},
};

/// Whether Noura stays open once its last window closes, as macOS apps
/// do. Elsewhere closing the last window quits.
const KEEPS_RUNNING: bool = cfg!(target_os = "macos");

/// How far each new window sits from the window that opened it.
const CASCADE: f32 = 28.0;

/// Default and minimum inner window sizes, in logical points.
const DEFAULT_SIZE: [f32; 2] = app_core::WINDOW_DEFAULT_SIZE;
const MIN_SIZE: [f32; 2] = app_core::WINDOW_MIN_SIZE;

/// How long a window's size settles after resizing before writing `layout.json`.
const WINDOW_SIZE_SAVE_DELAY: Duration = Duration::from_millis(400);

/// How often Noura lets the windows that wait for notes to save catch up,
/// in case nothing else wakes it.
const WAITING_CHECK: Duration = Duration::from_millis(100);

/// How long Noura keeps bringing a window forward after a later launch
/// asks, and how often it tries again. A minimized window animates back
/// before it can take focus, and the system may refuse focus at first.
const FORWARD_PATIENCE: Duration = Duration::from_secs(3);
const FORWARD_RETRY: Duration = Duration::from_millis(200);

/// How often Noura looks for a new window's native window to give it the
/// menu bar, on Windows, until it has one.
#[cfg(target_os = "windows")]
const MENU_RETRY: Duration = Duration::from_millis(100);

/// The icon of Noura's windows and taskbar entries. On macOS the app
/// bundle's own icon stays, the layered one macOS 26 draws, so this holds
/// no image: eframe then leaves the Dock icon alone instead of drawing
/// egui's logo there.
fn icon() -> Arc<egui::IconData> {
    static ICON: OnceLock<Arc<egui::IconData>> = OnceLock::new();
    ICON.get_or_init(|| {
        if cfg!(target_os = "macos") {
            return Arc::new(egui::IconData::default());
        }
        let png = include_bytes!("../icons/128x128@2x.png");
        Arc::new(
            eframe::icon_data::from_png_bytes(png).unwrap_or_else(|error| {
                tracing::warn!(%error, "the window icon could not be read");
                egui::IconData::default()
            }),
        )
    })
    .clone()
}

/// Resolve a new window's inner size, inheriting `size` when valid and
/// clamping it to [`MIN_SIZE`]..=[`app_core::WINDOW_MAX_SIZE`].
fn window_size(size: Option<Vec2>) -> Vec2 {
    match size.and_then(|size| app_core::clamped_window_size(size.x, size.y)) {
        Some([width, height]) => vec2(width, height),
        None => Vec2::from(DEFAULT_SIZE),
    }
}

/// Offset a new window from `origin` by `cascade` points, clamping to the
/// primary monitor bounds when `monitor` is known and `origin` is on it.
fn cascade_position(origin: Pos2, cascade: f32, size: Vec2, monitor: Option<Vec2>) -> Pos2 {
    let next = origin + vec2(cascade, cascade);
    match monitor {
        Some(monitor)
            if monitor.x.is_finite()
                && monitor.y.is_finite()
                && origin.x >= 0.0
                && origin.y >= 0.0 =>
        {
            let max_x = (monitor.x - size.x).max(0.0);
            let max_y = (monitor.y - size.y).max(0.0);
            pos2(next.x.clamp(0.0, max_x), next.y.clamp(0.0, max_y))
        }
        _ => next,
    }
}

/// The Flatpak application ID, when running inside a Flatpak sandbox.
#[cfg(any(target_os = "linux", test))]
fn flatpak_app_id(env_val: Option<&str>) -> Option<String> {
    env_val
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// A window's frame: its title, size and, for a new window, its place.
pub fn builder_with_size(position: Option<Pos2>, size: Option<Vec2>) -> ViewportBuilder {
    let size = window_size(size);
    let builder = ViewportBuilder::default()
        .with_title("Noura")
        .with_icon(icon())
        .with_inner_size([size.x, size.y])
        .with_min_inner_size(MIN_SIZE)
        // On macOS the window's content runs under a transparent title
        // bar, and Noura draws its own title bar row there, as the
        // legacy app did.
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false);
    // On Linux the window has no frame: Noura's title bar row carries the
    // window's buttons, as GNOME's own apps' header bars do.
    #[cfg(target_os = "linux")]
    let builder = {
        let builder = builder.with_decorations(false);
        match flatpak_app_id(std::env::var("FLATPAK_ID").ok().as_deref()) {
            Some(id) => builder.with_app_id(id),
            None => builder,
        }
    };
    match position {
        Some(position) => builder.with_position(position),
        None => builder,
    }
}

/// Ends the app from any thread as Quit does, keeping every window for the
/// next launch. Restarting to update asks once the relaunch is arranged.
#[derive(Clone, Default)]
pub struct QuitRequest(Arc<AtomicBool>);

impl QuitRequest {
    /// Ask the windows to end the app, and wake them to do it.
    pub fn ask(&self, ctx: &Context) {
        self.0.store(true, Ordering::SeqCst);
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    fn take(&self) -> bool {
        self.0.swap(false, Ordering::SeqCst)
    }
}

/// The smoke run's report, and how many frames the first window drew.
struct Smoke {
    report: String,
    frames: u32,
}

pub struct Windows {
    /// The window the root viewport shows, until it closes while other
    /// windows stay open.
    first: Option<NouraUi>,
    others: Vec<Window>,
    /// The root viewport hides once the first window closed while others
    /// stay open.
    root_hidden: bool,
    /// The first window closed as the last one and hides, as on macOS.
    first_hidden: bool,
    /// Quit ran: the root viewport may close with every window open.
    quitting: bool,
    /// Quit ran, the root viewport's close went through, or the last
    /// window closed: eframe ends the app, so this copy answers no later
    /// launch.
    ending: bool,
    /// `finish_exit` already saved every window and let go of the workspace.
    exited: bool,
    /// The window that had focus last, which menu choices go to and a
    /// later launch brings forward.
    recent: Arc<Mutex<ViewportId>>,
    instance: Option<Instance>,
    /// A later launch asked for a window to come forward, and it hasn't
    /// come yet.
    forward: Option<Forward>,
    /// The window that came forward to ask about a note that couldn't
    /// save before it, or every window, closed.
    asking: Option<ViewportId>,
    picker: Box<dyn Fn() -> Box<dyn FolderPicker>>,
    next_id: u64,
    /// Menu choices, sent from muda's event handler.
    choices: Receiver<Choice>,
    choice_sender: Sender<Choice>,
    edit: EditInput,
    /// Each window's file drags.
    file_drags: Arc<Mutex<HashMap<ViewportId, FileDrag>>>,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    native_menu: Option<crate::menu::native::NativeMenu>,
    /// The window whose menus the menu bar shows, and its app's
    /// [`app_core::App::menu_key`] and active language when they were built.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    menu_key: Option<(ViewportId, u64, app_core::i18n::Lang)>,
    /// Asks from another thread to end the app as Quit does.
    quit_request: QuitRequest,
    /// The smoke run, until it has reported.
    smoke: Option<Smoke>,
    /// The system's spell checker, which every window's notes share.
    spell_checker: Option<Arc<dyn SpellChecker>>,
    /// The plugins' global shortcuts and the menu bar item.
    speech: Option<crate::speech_shell::SpeechShell>,
    /// The count of Waiting for you on Noura's icon.
    badge: crate::badge::Badge<crate::badge::SystemBadge>,
    motion: crate::motion::Motion,
    /// When the Orbs' notifications, the badge and the menu bar's Orbs
    /// next follow Waiting for you.
    orbs_due: Option<Instant>,
    /// The buttons every window draws in its title bar row, on Linux,
    /// where windows have no frame; `None` elsewhere.
    window_controls: Option<Arc<Mutex<app_ui::WindowControls>>>,
    /// The desktop's light or dark appearance on Linux, where winit
    /// reports none; `None` elsewhere.
    system_theme: Option<Arc<Mutex<Option<egui::Theme>>>>,
    /// The last watched system theme seen in `logic`, to repaint secondary
    /// windows when it changes.
    last_system_theme: Option<egui::Theme>,
    /// The last observed normal inner window size, the size last saved to
    /// `layout.json`, and when it last changed so resizing doesn't write every
    /// frame.
    last_window_size: Option<[f32; 2]>,
    saved_window_size: Option<[f32; 2]>,
    window_size_changed_at: Option<Instant>,
}

/// How often Noura follows Waiting for you for notifications, the icon's
/// count and the menu bar.
const ORBS_EVERY: Duration = Duration::from_secs(1);

/// When a later launch asked, and when Noura last tried.
struct Forward {
    asked: Instant,
    tried: Option<Instant>,
}

/// A window in a deferred viewport.
struct Window {
    id: ViewportId,
    builder: ViewportBuilder,
    /// The window closed as the last one and hides, as on macOS.
    hidden: bool,
    /// eframe draws a deferred viewport on its own schedule, so the state
    /// sits behind a lock.
    state: Arc<Mutex<WindowState>>,
}

struct WindowState {
    ui: Option<NouraUi>,
    /// Windows this one opened, and its geometry then, until the root
    /// viewport shows them.
    opened: Vec<App>,
    origin: Option<Pos2>,
    size: Option<Vec2>,
    monitor: Option<Vec2>,
    /// A right click on this window's title bar asked for the window menu.
    window_menu: bool,
}

impl Windows {
    /// Show `first` in the root viewport. `picker` makes each window's
    /// folder picker.
    pub fn new(
        first: App,
        instance: Option<Instance>,
        picker: impl Fn() -> Box<dyn FolderPicker> + 'static,
    ) -> Self {
        let (choice_sender, choices) = channel();
        let mut first = first;
        first.hide_when_last_closes(KEEPS_RUNNING);
        let saved_window_size = first.window_size();
        Self {
            first: Some(NouraUi::new(first, picker())),
            others: Vec::new(),
            root_hidden: false,
            first_hidden: false,
            quitting: false,
            ending: false,
            exited: false,
            recent: Arc::new(Mutex::new(ViewportId::ROOT)),
            instance,
            forward: None,
            asking: None,
            picker: Box::new(picker),
            next_id: 0,
            choices,
            choice_sender,
            edit: EditInput::default(),
            file_drags: Arc::new(Mutex::new(HashMap::new())),
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            native_menu: None,
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            menu_key: None,
            quit_request: QuitRequest::default(),
            smoke: None,
            spell_checker: None,
            speech: None,
            badge: crate::badge::Badge::new(crate::badge::SystemBadge),
            motion: crate::motion::Motion::default(),
            orbs_due: None,
            window_controls: None,
            system_theme: None,
            last_system_theme: None,
            last_window_size: saved_window_size,
            saved_window_size,
            window_size_changed_at: None,
        }
    }

    /// Draw the window buttons `controls` lays out in every window's title
    /// bar row, for windows with no frame.
    pub fn with_window_controls(
        mut self,
        controls: Option<Arc<Mutex<app_ui::WindowControls>>>,
    ) -> Self {
        self.window_controls = controls;
        self
    }

    /// Supply the system's light or dark appearance on platforms where winit
    /// reports none.
    pub fn with_system_theme(mut self, theme: Option<Arc<Mutex<Option<egui::Theme>>>>) -> Self {
        self.last_system_theme = theme.as_ref().and_then(|shared| *shared.lock());
        self.system_theme = theme;
        self
    }

    /// Keep running once the last window closes, hiding it, or quit then.
    /// macOS keeps running and the other platforms quit unless this says
    /// otherwise.
    #[cfg(test)]
    fn keeping_running_without_windows(mut self, keep: bool) -> Self {
        if let Some(first) = &mut self.first {
            first.app_mut().hide_when_last_closes(keep);
        }
        self
    }

    /// End the app as Quit does when `quit` asks.
    pub fn quitting_on(mut self, quit: QuitRequest) -> Self {
        self.quit_request = quit;
        self
    }

    /// Check spelling in every window's notes with `checker`.
    pub fn checking_spelling_with(mut self, checker: Option<Arc<dyn SpellChecker>>) -> Self {
        if let Some(first) = &mut self.first {
            first.set_spell_checker(checker.clone());
        }
        self.spell_checker = checker;
        self
    }

    /// Print `report` once the first window's first frame is on screen,
    /// then quit.
    pub fn smoke_test(mut self, report: String) -> Self {
        self.smoke = Some(Smoke { report, frames: 0 });
        self
    }

    /// Send menu choices to the windows, and on macOS and Windows show the
    /// menu bar.
    pub fn install_menu_bar(&mut self, cc: &eframe::CreationContext<'_>) {
        crate::dock::listen(&cc.egui_ctx);
        let sender = self.choice_sender.clone();
        let ctx = cc.egui_ctx.clone();
        let woken = ctx.clone();
        let speech = crate::speech_shell::SpeechShell::new(move || {
            woken.request_repaint_of(ViewportId::ROOT);
        });
        let tray = speech.tray_sender();
        self.speech = Some(speech);
        muda::MenuEvent::set_event_handler(Some(move |event: muda::MenuEvent| {
            let id = event.id().as_ref();
            if id.starts_with(crate::speech_shell::TRAY_PREFIX) {
                if tray
                    .send(crate::speech_shell::Heard::Tray(id.to_owned()))
                    .is_ok()
                {
                    ctx.request_repaint_of(ViewportId::ROOT);
                }
            } else if let Some(choice) = crate::menu::choice_for(event.id())
                && sender.send(choice).is_ok()
            {
                ctx.request_repaint_of(ViewportId::ROOT);
            }
        }));
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some((menus, lang)) = self.changed_menu_bar() {
            self.native_menu = match crate::menu::native::install(cc, &menus, lang) {
                Ok(native_menu) => Some(native_menu),
                Err(error) => {
                    tracing::error!(%error, "the native menu bar failed to install");
                    None
                }
            };
        }
    }

    /// Draw the first window in the root viewport, and keep the other
    /// windows on screen.
    fn show(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let ctx = ui.ctx().clone();
        let controls = current(self.window_controls.as_ref());
        if let Some(first) = &mut self.first {
            first.set_window_controls(controls);
            first.ui(ui);
            note_focus(&ctx, ViewportId::ROOT, &self.recent, first);
            self.file_drags
                .lock()
                .entry(ViewportId::ROOT)
                .or_default()
                .after_frame(first, &ctx, DragSource::Main(frame));
        }
        if !self.settle(&ctx) {
            return;
        }
        for window in &self.others {
            window.show(
                &ctx,
                &self.recent,
                &self.file_drags,
                self.window_controls.clone(),
            );
        }
    }

    /// Show the windows the open ones opened, forget the ones that closed,
    /// and hide the root viewport once the first window closed. Returns
    /// false once the last window closed: Noura quits, and that window
    /// comes back at the next launch.
    fn settle(&mut self, ctx: &Context) -> bool {
        let mut opened = Vec::new();
        if let Some(first) = &mut self.first {
            let new = first.take_new_windows();
            if !new.is_empty() {
                let (origin, size, monitor) = ctx.input_for(ViewportId::ROOT, |input| {
                    let viewport = input.viewport();
                    (
                        viewport.outer_rect.map(|rect| rect.min),
                        viewport.inner_rect.map(|rect| rect.size()),
                        viewport.monitor_size,
                    )
                });
                opened.extend(new.into_iter().map(|app| (app, origin, size, monitor)));
            }
            if first.is_closed() {
                self.first = None;
                self.file_drags.lock().remove(&ViewportId::ROOT);
            }
        }
        for window in &self.others {
            let mut state = window.state.lock();
            let origin = state.origin;
            let size = state.size;
            let monitor = state.monitor;
            opened.extend(
                state
                    .opened
                    .drain(..)
                    .map(|app| (app, origin, size, monitor)),
            );
        }
        let file_drags = &self.file_drags;
        self.others.retain(|window| {
            let open = !window.is_closed();
            if !open {
                file_drags.lock().remove(&window.id);
            }
            open
        });
        self.follow_hidden(ctx);
        let mut cascade = 0.0;
        for (app, origin, size, monitor) in opened {
            cascade += CASCADE;
            let resolved_size = window_size(size);
            let position =
                origin.map(|origin| cascade_position(origin, cascade, resolved_size, monitor));
            self.add(app, position, Some(resolved_size));
        }
        if self.first.is_none() && self.others.is_empty() {
            self.ending = true;
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
            return false;
        }
        if self.first.is_none() && !self.root_hidden {
            // The other windows stay, so the root viewport hides and
            // keeps hosting them.
            self.root_hidden = true;
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(false));
        }
        true
    }

    /// Hide each window that closed as the last one, and show it again
    /// once it no longer hides.
    fn follow_hidden(&mut self, ctx: &Context) {
        let show = |ctx: &Context, id: ViewportId, hidden: bool| {
            ctx.send_viewport_cmd_to(id, ViewportCommand::Visible(!hidden));
            if !hidden {
                ctx.send_viewport_cmd_to(id, ViewportCommand::Focus);
            }
        };
        let first_hidden = self.first.as_ref().is_some_and(NouraUi::is_hidden);
        if first_hidden != self.first_hidden {
            self.first_hidden = first_hidden;
            self.root_hidden = first_hidden;
            show(ctx, ViewportId::ROOT, first_hidden);
        }
        for window in &mut self.others {
            let hidden = window
                .state
                .lock()
                .ui
                .as_ref()
                .is_some_and(NouraUi::is_hidden);
            if hidden != window.hidden {
                window.hidden = hidden;
                show(ctx, window.id, hidden);
            }
        }
    }

    fn add(&mut self, app: App, position: Option<Pos2>, size: Option<Vec2>) {
        let id = ViewportId::from_hash_of(("noura window", self.next_id));
        self.next_id += 1;
        let mut ui = NouraUi::new(app, (self.picker)());
        ui.set_spell_checker(self.spell_checker.clone());
        self.others.push(Window {
            id,
            builder: builder_with_size(position, size),
            hidden: false,
            state: Arc::new(Mutex::new(WindowState {
                ui: Some(ui),
                opened: Vec::new(),
                origin: None,
                size: None,
                monitor: None,
                window_menu: false,
            })),
        });
    }

    /// Close the windows whose close button was pressed, each once its
    /// notes are saved. The root viewport's close ends the app unless
    /// other windows stay open, or the first window has notes to save:
    /// then the first window closes once they are, which ends the app if
    /// it was the last. Quit lets it end the app with every window open.
    ///
    /// This runs in every pass, including the passes where every window
    /// is minimized or covered and eframe skips the ui, as when the first
    /// window closes from the taskbar.
    fn close_requested(&mut self, ctx: &Context) {
        let requested = |id: ViewportId| {
            ctx.input(|input| {
                input
                    .raw
                    .viewports
                    .get(&id)
                    .is_some_and(ViewportInfo::close_requested)
            })
        };
        let keeps_running = self
            .speech
            .as_ref()
            .is_some_and(crate::speech_shell::SpeechShell::keeps_running);
        if requested(ViewportId::ROOT)
            && keeps_running
            && self.others.is_empty()
            && !self.quitting
            && !self.ending
        {
            // The menu bar item keeps Noura running: the last window hides
            // until Open Noura or a later launch brings it back.
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::CancelClose);
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(false));
            self.root_hidden = true;
        } else if requested(ViewportId::ROOT) {
            let first_waits = self.first.as_ref().is_some_and(|first| {
                first.must_save_before_closing() || first.app().hides_when_last()
            });
            if !self.quitting && !self.ending && (!self.others.is_empty() || first_waits) {
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::CancelClose);
                if let Some(first) = &mut self.first {
                    first.close_window();
                }
            } else {
                // eframe ends the app after this pass.
                self.ending = true;
            }
        }
        for window in &self.others {
            if requested(window.id)
                && let Some(ui) = &mut window.state.lock().ui
            {
                ui.close_window();
            }
        }
    }

    /// Keep the windows that wait for notes to save going, including
    /// windows that draw no frame, such as minimized ones: a window
    /// closing, or every window during a quit or a workspace switch. Each
    /// one saves its own notes, and the window that asked for a quit or a
    /// switch goes ahead once all have. A window that asks about a note
    /// that couldn't save comes forward.
    fn keep_up_waiting(&mut self, ctx: &Context) {
        let mut waiting = false;
        let mut asking = None;
        if let Some(first) = &mut self.first
            && first.is_waiting()
        {
            waiting = true;
            first.keep_up(ctx);
            if first.is_asking() {
                asking = Some(ViewportId::ROOT);
            }
        }
        for window in &self.others {
            if let Some(ui) = &mut window.state.lock().ui
                && ui.is_waiting()
            {
                waiting = true;
                ui.keep_up(ctx);
                if ui.is_asking() {
                    asking = asking.or(Some(window.id));
                }
            }
        }
        if let Some(id) = asking
            && self.asking != Some(id)
        {
            ctx.send_viewport_cmd_to(id, ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(id, ViewportCommand::Focus);
        }
        self.asking = asking;
        if waiting {
            ctx.request_repaint_after_for(WAITING_CHECK, ViewportId::ROOT);
        }
    }

    /// Start every window's note saves as they come due, including in
    /// windows that draw no frame, such as minimized, hidden or covered
    /// ones: eframe runs no ui for them, only this logic.
    fn keep_saving(&mut self, ctx: &Context) {
        if let Some(first) = &mut self.first {
            first.keep_saving(ctx);
        }
        for window in &self.others {
            if let Some(ui) = &mut window.state.lock().ui {
                ui.keep_saving(ctx);
            }
        }
    }

    /// Save every window's notes and wait for the saves, as Noura ends
    /// without its own Quit, as when the system quits it at logout. No
    /// window can ask about a save that fails then.
    fn save_before_exit(&mut self) {
        let mut saved = self.first.as_mut().is_none_or(NouraUi::save_before_exit);
        for window in &self.others {
            if let Some(ui) = &mut window.state.lock().ui {
                saved &= ui.save_before_exit();
            }
        }
        if !saved {
            tracing::error!("Noura ended with a note it couldn't save");
        }
    }

    /// End the app as Quit does: the root viewport closes with every
    /// window open, and every window comes back at the next launch.
    fn quit_app(&mut self, ctx: &Context) {
        self.flush_window_size();
        self.quitting = true;
        self.ending = true;
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
    }

    /// Observe the active visible window's normal inner size and save it to
    /// per-device `layout.json` once resizing settles.
    fn track_window_size(&mut self, ctx: &Context) {
        let Some(id) = self.recent_window() else {
            return;
        };
        if id == ViewportId::ROOT && (self.root_hidden || self.first_hidden) {
            return;
        }
        let observed = ctx.input(|input| {
            let info = input.raw.viewports.get(&id)?;
            if info.minimized == Some(true)
                || info.fullscreen == Some(true)
                || info.maximized == Some(true)
            {
                return None;
            }
            let size = info.inner_rect?.size();
            app_core::clamped_window_size(size.x, size.y)
        });
        let now = Instant::now();
        if let Some(size) = observed
            && self.last_window_size != Some(size)
        {
            self.last_window_size = Some(size);
            self.window_size_changed_at = Some(now);
        }
        if self.last_window_size != self.saved_window_size
            && let Some(changed_at) = self.window_size_changed_at
        {
            if now.duration_since(changed_at) >= WINDOW_SIZE_SAVE_DELAY {
                self.flush_window_size();
            } else {
                let wait = WINDOW_SIZE_SAVE_DELAY.saturating_sub(now.duration_since(changed_at));
                ctx.request_repaint_after_for(wait, ViewportId::ROOT);
            }
        }
    }

    /// Persist the latest observed window size immediately, as on close or
    /// exit.
    fn flush_window_size(&mut self) {
        let Some([width, height]) = self.last_window_size else {
            return;
        };
        if self.saved_window_size == Some([width, height]) {
            return;
        }
        if let Some(first) = &mut self.first {
            first.app_mut().set_window_size(width, height);
            self.saved_window_size = Some([width, height]);
            self.window_size_changed_at = None;
            return;
        }
        for window in &self.others {
            if let Some(ui) = &mut window.state.lock().ui {
                ui.app_mut().set_window_size(width, height);
                self.saved_window_size = Some([width, height]);
                self.window_size_changed_at = None;
                return;
            }
        }
    }

    /// Print the smoke run's report once the first window's first frame
    /// is on screen, which it is once the second frame starts, and quit.
    fn report_smoke(&mut self, ctx: &Context) {
        let Some(smoke) = &mut self.smoke else {
            return;
        };
        smoke.frames += 1;
        if smoke.frames < 2 {
            ctx.request_repaint();
            return;
        }
        println!("{}", smoke.report);
        tracing::info!("the smoke run reported");
        self.smoke = None;
        self.quit_app(ctx);
        // Nothing else asks for the frame that closes the window.
        ctx.request_repaint();
    }

    /// Whether Quit ran in any window.
    fn quit_requested(&self) -> bool {
        self.first.as_ref().is_some_and(NouraUi::is_quitting)
            || self.others.iter().any(|window| {
                window
                    .state
                    .lock()
                    .ui
                    .as_ref()
                    .is_some_and(NouraUi::is_quitting)
            })
    }

    /// Run the menu choices made since the last pass: commands in the
    /// window that had focus last, and the Edit items in the focused text
    /// field.
    fn run_menu_choices(&mut self, ctx: &Context) {
        while let Ok(choice) = self.choices.try_recv() {
            match choice {
                Choice::Command(id) => self.in_recent_window(|window| {
                    window.run_menu_command(&id, Instant::now());
                    // Quit from the menu works while the windows are
                    // hidden too.
                    window.close_requested_windows(ctx);
                }),
                Choice::System(item) => self.edit.run(ctx, item),
            }
        }
    }

    /// Run `run` on the window that had focus last, or on another open
    /// window when that one closed.
    fn in_recent_window(&mut self, run: impl FnOnce(&mut NouraUi)) {
        let Some(id) = self.recent_window() else {
            return;
        };
        if id == ViewportId::ROOT {
            if let Some(first) = &mut self.first {
                run(first);
            }
        } else if let Some(window) = self.others.iter().find(|window| window.id == id)
            && let Some(ui) = &mut window.state.lock().ui
        {
            run(ui);
        }
    }

    /// The menu bar of the window that had focus last. Every window lists
    /// the same commands.
    /// The recent window's menus, when they changed since the menu bar
    /// last showed them.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn changed_menu_bar(&mut self) -> Option<(Vec<app_core::Menu>, app_core::i18n::Lang)> {
        let id = self.recent_window()?;
        let menus = |ui: &NouraUi, shown: Option<(ViewportId, u64, app_core::i18n::Lang)>| {
            let key = (id, ui.menu_key(), ui.lang());
            (shown != Some(key)).then(|| (key, ui.menu_bar()))
        };
        let (key, menus) = if id == ViewportId::ROOT {
            menus(self.first.as_ref()?, self.menu_key)?
        } else {
            let window = self.others.iter().find(|window| window.id == id)?;
            let state = window.state.lock();
            menus(state.ui.as_ref()?, self.menu_key)?
        };
        self.menu_key = Some(key);
        Some((menus, key.2))
    }

    /// Show the menus the registry lists now, as when a command registered,
    /// a page moved or a command became able to act, and on Windows give
    /// each new window the menu bar.
    fn update_menu_bar(&mut self, ctx: &Context) {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            if self.native_menu.is_none() {
                return;
            }
            let menus = self.changed_menu_bar();
            let Some(native_menu) = &mut self.native_menu else {
                return;
            };
            if let Some((menus, lang)) = menus
                && let Err(error) = native_menu.update(&menus, lang)
            {
                tracing::error!(%error, "the native menu bar failed to update");
            }
            #[cfg(target_os = "windows")]
            match native_menu.cover_windows(ctx.theme()) {
                // A new window's native window comes a pass or two after
                // its viewport.
                Ok(covered) if covered < self.others.len() => {
                    ctx.request_repaint_after_for(MENU_RETRY, ViewportId::ROOT);
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::error!(%error, "a window's menu bar failed to install");
                }
            }
        }
        let _ = ctx;
    }

    /// Follow Waiting for you and the Orbs' runs, at most once a second,
    /// as the app's changes wake the windows: send the
    /// notifications that are due, show the count on Noura's icon and hand
    /// the menu bar its Orbs. A click on a notification opens its item
    /// and brings Noura forward at once.
    fn follow_orbs(&mut self, ctx: &Context) {
        let now = Instant::now();
        let due = self.orbs_due.is_none_or(|due| now >= due);
        let focused = ctx.input(|input| {
            input
                .raw
                .viewports
                .values()
                .any(|viewport| viewport.focused == Some(true))
        });
        let mut opened = false;
        let mut followed = None;
        self.in_recent_window(|window| {
            let app = window.app_mut();
            while let Some(target) = app.take_chosen_notice() {
                app.open_notice(&target);
                opened = true;
            }
            if due {
                app.send_orb_notices(focused);
                followed = Some((app.waiting_badge(), app.orbs_tray_menu(), app.lang()));
            }
        });
        if let Some((count, menu, lang)) = followed {
            self.badge.follow(count);
            if let Some(speech) = &mut self.speech {
                speech.set_orbs(menu, lang);
            }
        }
        if due {
            self.orbs_due = Some(now + ORBS_EVERY);
        } else if let Some(at) = self.orbs_due {
            // A change that came too soon gets followed when it's due.
            ctx.request_repaint_after_for(at.saturating_duration_since(now), ViewportId::ROOT);
        }
        if opened {
            self.show_hidden(ctx);
            self.forward = Some(Forward {
                asked: now,
                tried: None,
            });
        }
    }

    /// Register the plugins' shortcuts, show the menu bar item, and hand
    /// presses, choices and `noura --shortcut` runs to the app.
    fn follow_speech(&mut self, ctx: &Context) {
        let runs = self
            .instance
            .as_ref()
            .map(Instance::take_shortcuts)
            .unwrap_or_default();
        let Some(mut speech) = self.speech.take() else {
            return;
        };
        let mut asked = crate::speech_shell::Asked::default();
        self.in_recent_window(|window| {
            let app = window.app_mut();
            // A recording that finished reaches its plugin even while no
            // window draws, as when you dictate into another app.
            app.deliver_plugin_events();
            for run in &runs {
                if let Some((plugin, shortcut)) = run.split_once('/') {
                    let now = std::time::Instant::now();
                    app.press_shortcut(plugin, shortcut, true, now);
                    app.press_shortcut(plugin, shortcut, false, now);
                }
            }
            asked = speech.pass(app);
        });
        self.speech = Some(speech);
        if asked.quit {
            self.quit_app(ctx);
        } else if asked.open {
            self.show_hidden(ctx);
            self.forward = Some(Forward {
                asked: Instant::now(),
                tried: None,
            });
        }
    }

    /// Bring back a window that hid: the first window from the menu bar,
    /// where closing it hid it, or the window that closed as the last one,
    /// as on macOS.
    fn show_hidden(&mut self, ctx: &Context) {
        if let Some(first) = &mut self.first {
            first.app_mut().show_window();
        }
        for window in &self.others {
            if let Some(ui) = &mut window.state.lock().ui {
                ui.app_mut().show_window();
            }
        }
        self.follow_hidden(ctx);
        if self.root_hidden && self.first.is_some() {
            self.root_hidden = false;
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
        }
    }

    /// Bring the window that had focus last to the front when a later
    /// launch asks, and keep at it until that window has focus.
    ///
    /// This runs in every pass, including the passes where every window is
    /// minimized or covered and eframe skips the ui. The system focuses
    /// only a window that is no longer minimized, so a minimized window is
    /// restored first and focused once it is back.
    fn come_forward(&mut self, ctx: &Context) {
        let now = Instant::now();
        let launched = self
            .instance
            .as_ref()
            .is_some_and(Instance::take_activation);
        if launched || crate::dock::take_reopen() {
            self.show_hidden(ctx);
            self.forward = Some(Forward {
                asked: now,
                tried: None,
            });
        }
        if self.forward.is_none() {
            return;
        }
        let Some(id) = self.recent_window() else {
            self.forward = None;
            return;
        };
        let info = ctx.input(|input| input.raw.viewports.get(&id).cloned());
        let Some(forward) = &mut self.forward else {
            return;
        };
        if info.is_some_and(|info| info.focused == Some(true) && info.minimized != Some(true)) {
            self.forward = None;
            return;
        }
        if now.duration_since(forward.asked) > FORWARD_PATIENCE {
            tracing::debug!("the window a later launch asked for never took focus");
            self.forward = None;
            return;
        }
        if forward
            .tried
            .is_none_or(|tried| now.duration_since(tried) >= FORWARD_RETRY)
        {
            forward.tried = Some(now);
            ctx.send_viewport_cmd_to(id, ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(id, ViewportCommand::Focus);
        }
        ctx.request_repaint_after_for(FORWARD_RETRY, ViewportId::ROOT);
    }

    /// Stop answering later launches once this copy is ending. A launch
    /// that heard this copy came forward would exit with nothing left
    /// running, so a request waiting now gets no answer, and a launch from
    /// now on finds no one listening. Either one waits for the lock and
    /// runs once this copy is gone.
    fn stop_answering(&mut self) {
        self.forward = None;
        if let Some(instance) = &mut self.instance {
            instance.stop_listening();
        }
    }

    /// The window that had focus last, or another open window when that
    /// one closed.
    fn recent_window(&self) -> Option<ViewportId> {
        let recent = *self.recent.lock();
        let open = |id: ViewportId| {
            (id == ViewportId::ROOT && self.first.is_some())
                || self.others.iter().any(|window| window.id == id)
        };
        if open(recent) {
            Some(recent)
        } else if self.first.is_some() {
            Some(ViewportId::ROOT)
        } else {
            self.others.last().map(|window| window.id)
        }
    }

    /// Let every window go, as Noura quits: each one's tabs stay saved,
    /// and the last to go writes them.
    fn quit(&mut self) {
        self.first = None;
        for window in self.others.drain(..) {
            let mut state = window.state.lock();
            state.ui = None;
            state.opened.clear();
        }
    }

    /// Save every open note and field, drop every window, and stop answering
    /// later launches. Safe to call more than once (for example, from
    /// Windows `WM_ENDSESSION` and then from `eframe::App::on_exit` or
    /// `Drop`).
    pub(crate) fn finish_exit(&mut self) {
        if self.exited {
            return;
        }
        self.exited = true;
        // A later launch from now on finds no copy to bring forward. It
        // waits for the lock, which goes once every window has let go of
        // the workspace, and then runs.
        tracing::info!("Noura is ending");
        if let Some(instance) = &mut self.instance {
            instance.stop_listening();
        }
        tracing::info!("the single-instance listener stopped");
        self.save_before_exit();
        self.flush_window_size();
        self.quit();
        tracing::info!("every window let go of its workspace");
        self.instance = None;
    }

    /// Repaint secondary windows when the watched Linux system theme changes.
    fn follow_system_theme(&mut self, ctx: &Context) {
        let current = self.system_theme.as_ref().and_then(|shared| *shared.lock());
        if current != self.last_system_theme {
            self.last_system_theme = current;
            for window in &self.others {
                ctx.request_repaint_of(window.id);
            }
        }
    }
}

impl Window {
    fn is_closed(&self) -> bool {
        self.state.lock().ui.as_ref().is_none_or(NouraUi::is_closed)
    }

    fn show(
        &self,
        ctx: &Context,
        recent: &Arc<Mutex<ViewportId>>,
        file_drags: &Arc<Mutex<HashMap<ViewportId, FileDrag>>>,
        controls: Option<Arc<Mutex<app_ui::WindowControls>>>,
    ) {
        let state = self.state.clone();
        let recent = recent.clone();
        let file_drags = file_drags.clone();
        let id = self.id;
        ctx.show_viewport_deferred(id, self.builder.clone(), move |ui, _class| {
            let mut state = state.lock();
            let state = &mut *state;
            let Some(window) = &mut state.ui else {
                return;
            };
            if ui.input(|input| input.viewport().close_requested()) {
                window.close_window();
            }
            crate::window_buttons::place(ui.ctx());
            window.set_window_controls(current(controls.as_ref()));
            window.ui(ui);
            let ctx = ui.ctx();
            crate::title_bar::sync_appearance(ctx);
            if app_ui::take_window_menu_request(ctx, id).is_some() {
                state.window_menu = true;
                ctx.request_repaint_of(ViewportId::ROOT);
            }
            crate::title_bar::double_click(ctx, id);
            note_focus(ctx, id, &recent, window);
            file_drags
                .lock()
                .entry(id)
                .or_default()
                .after_frame(window, ctx, DragSource::Focused);
            let opened = window.take_new_windows();
            if !opened.is_empty() {
                let (origin, size, monitor) = ctx.input(|input| {
                    let viewport = input.viewport();
                    (
                        viewport.outer_rect.map(|rect| rect.min),
                        viewport.inner_rect.map(|rect| rect.size()),
                        viewport.monitor_size,
                    )
                });
                state.origin = origin;
                state.size = size;
                state.monitor = monitor;
                state.opened.extend(opened);
            }
            if window.is_closed() || window.is_quitting() || !state.opened.is_empty() {
                // The root viewport opens and closes windows, and quits.
                ctx.request_repaint_of(ViewportId::ROOT);
            }
        });
    }
}

/// The window buttons `controls` lays out now.
fn current(
    controls: Option<&Arc<Mutex<app_ui::WindowControls>>>,
) -> Option<app_ui::WindowControls> {
    controls.map(|controls| controls.lock().clone())
}

/// Drain forwarded title-bar window menu requests from secondary windows
/// outside their state locks, then show the native system menu where supported.
fn show_secondary_window_menus(others: &[Window]) {
    let mut requested = false;
    for window in others {
        let mut state = window.state.lock();
        if std::mem::take(&mut state.window_menu) {
            requested = true;
        }
    }
    if requested {
        crate::title_bar::show_secondary_window_menu();
    }
}

/// Show the window menu where a right click on the title bar row of the
/// first window asked for it, as a frame's title bar does.
fn show_window_menu(ctx: &Context, frame: &eframe::Frame) {
    let Some(at) = app_ui::take_window_menu_request(ctx, ViewportId::ROOT) else {
        return;
    };
    if let Some(window) = frame.winit_window() {
        let zoom = ctx.zoom_factor();
        window.show_window_menu(winit::dpi::LogicalPosition::new(
            f64::from(at.x * zoom),
            f64::from(at.y * zoom),
        ));
    }
}

/// Remember the viewport `id`, which shows `window`, as the window that
/// had focus last when it has focus now. What a shortcut, a menu bar item
/// or a notification opens shows there.
fn note_focus(ctx: &Context, id: ViewportId, recent: &Mutex<ViewportId>, window: &mut NouraUi) {
    if ctx.input(|input| input.viewport().focused == Some(true)) {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        crate::menu::native::leave_k_to_the_note(window.links_selection(ctx));
        let mut recent = recent.lock();
        if *recent != id {
            *recent = id;
            window.app_mut().window_used();
        }
    }
}

impl eframe::App for Windows {
    /// eframe calls this before every `ui`, and also alone while every
    /// window is minimized or covered.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.motion.follow(ctx);
        self.follow_system_theme(ctx);
        self.track_window_size(ctx);
        self.run_menu_choices(ctx);
        self.keep_saving(ctx);
        self.keep_up_waiting(ctx);
        if self.quit_request.take() {
            self.quit_app(ctx);
        }
        if self.quit_requested() {
            self.quitting = true;
            self.ending = true;
        }
        self.close_requested(ctx);
        if !self.settle(ctx) || self.ending {
            self.stop_answering();
            return;
        }
        self.come_forward(ctx);
        self.update_menu_bar(ctx);
        self.follow_orbs(ctx);
        self.follow_speech(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        crate::window_buttons::place(ui.ctx());
        crate::title_bar::claim_mouse_downs(frame);
        self.show(ui, frame);
        crate::title_bar::sync_appearance(ui.ctx());
        show_window_menu(ui.ctx(), frame);
        show_secondary_window_menus(&self.others);
        crate::title_bar::double_click(ui.ctx(), ViewportId::ROOT);
        self.report_smoke(ui.ctx());
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn raw_input_hook(&mut self, ctx: &Context, raw_input: &mut egui::RawInput) {
        if raw_input.system_theme.is_none()
            && let Some(theme) = self.system_theme.as_ref().and_then(|shared| *shared.lock())
        {
            raw_input.system_theme = Some(theme);
        }
        self.file_drags
            .lock()
            .entry(raw_input.viewport_id)
            .or_default()
            .complete_input(ctx, raw_input);
        self.edit.inject(raw_input);
    }

    /// eframe calls this as Noura ends: after Quit or Restart to update,
    /// which saved every note first, or when the system quits Noura, as
    /// with Quit in the Dock or at logout. winit ends Noura then without
    /// asking, and Noura doesn't take the system's quit request itself
    /// yet, so the notes save here, and a note that can't save loses the
    /// edits that aren't on disk. Text that a plugin didn't take waits for
    /// the next start. On macOS that request is the quit Apple
    /// event, which `NSAppleEventManager` could hand to Noura's own Quit,
    /// which asks. Typing during an update's install saves here too.
    fn on_exit(&mut self) {
        self.finish_exit();
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        // Flush even if the event loop exits abnormally (such as an X11
        // server disconnect during logout) without calling `on_exit`.
        self.finish_exit();
    }
}

/// Shares [`Windows`] on the main thread with platform shutdown hooks (such
/// as Windows `WM_ENDSESSION`) while `eframe` drives it.
pub(crate) struct SharedWindows(Rc<RefCell<Windows>>);

impl SharedWindows {
    pub(crate) fn new(windows: Windows) -> Self {
        Self(Rc::new(RefCell::new(windows)))
    }

    pub(crate) fn handle(&self) -> Rc<RefCell<Windows>> {
        Rc::clone(&self.0)
    }
}

impl eframe::App for SharedWindows {
    fn logic(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        self.0.borrow_mut().logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.0.borrow_mut().ui(ui, frame);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.0.borrow().clear_color(visuals)
    }

    fn raw_input_hook(&mut self, ctx: &Context, raw_input: &mut egui::RawInput) {
        self.0.borrow_mut().raw_input_hook(ctx, raw_input);
    }

    fn on_exit(&mut self) {
        self.0.borrow_mut().on_exit();
    }
}

#[cfg(test)]
mod tests {
    use std::{
        thread::JoinHandle,
        time::{Duration, Instant},
    };

    use app_core::command_id;
    use egui::{Key, Modifiers, ViewportEvent, ViewportIdMap, ViewportInfo};
    use egui_kittest::{Harness, kittest::Queryable};

    use super::*;
    use crate::instance::Claim;

    const SWITCHER: &str = "Workspace: Current";

    struct NoFolder;

    impl FolderPicker for NoFolder {
        fn pick_folder(&mut self, _title: &str, _answer: app_ui::Answer) {}

        fn pick_files(&mut self, _title: &str, _answer: app_ui::Answer) {}
    }

    /// kittest has one native window and draws only the first. The other
    /// windows stay separate viewports, as on the desktop, and the tests
    /// read what the desktop would show from their output. Each step runs
    /// `App::logic` and then `App::ui`, as eframe does.
    fn harness(app_data: &std::path::Path) -> Harness<'static, Windows> {
        harness_with(app_data, None)
    }

    fn harness_with(
        app_data: &std::path::Path,
        instance: Option<Instance>,
    ) -> Harness<'static, Windows> {
        harness_of(Windows::new(App::launch(app_data), instance, || {
            Box::new(NoFolder)
        }))
    }

    /// Windows that quit once the last one closes, as on Windows and
    /// Linux, or keep running, as on macOS.
    fn harness_keeping_running(
        app_data: &std::path::Path,
        keep: bool,
    ) -> Harness<'static, Windows> {
        harness_of(
            Windows::new(App::launch(app_data), None, || Box::new(NoFolder))
                .keeping_running_without_windows(keep),
        )
    }

    fn harness_of(windows: Windows) -> Harness<'static, Windows> {
        let mut harness = Harness::builder()
            .with_size([1400.0, 900.0])
            // The palette draws ⌘ and ⇧, which egui's bundled fonts lack;
            // the desktop takes them from the system fonts.
            .allow_missing_glyphs()
            .build_eframe(|_creation| windows);
        harness.ctx.set_embed_viewports(false);
        let deadline = Instant::now() + Duration::from_secs(20);
        while harness.query_by_label(SWITCHER).is_none() {
            assert!(Instant::now() < deadline, "the workspace never opened");
            harness.step();
            std::thread::sleep(Duration::from_millis(5));
        }
        harness.run();
        harness
    }

    fn workspace() -> tempfile::TempDir {
        let app_data = tempfile::tempdir().unwrap();
        let folder = app_data.path().join("Current");
        std::fs::create_dir(&folder).unwrap();
        app_core::WorkspaceService::new(app_data.path())
            .create(&folder)
            .unwrap();
        app_data
    }

    fn root_commands(harness: &Harness<'static, Windows>) -> Vec<ViewportCommand> {
        harness
            .output()
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|output| output.commands.clone())
            .unwrap_or_default()
    }

    /// The windows the desktop shows besides the root viewport's.
    fn other_viewports(harness: &Harness<'static, Windows>) -> usize {
        harness
            .output()
            .viewport_output
            .keys()
            .filter(|id| **id != ViewportId::ROOT)
            .count()
    }

    /// Press `key` with Cmd (Ctrl off macOS) and `modifiers` in the first
    /// window, and return what the root viewport was told in that frame.
    /// kittest runs a frame per event, so the key comes down alone.
    fn press(
        harness: &mut Harness<'static, Windows>,
        modifiers: Modifiers,
        key: Key,
    ) -> Vec<ViewportCommand> {
        harness.event(egui::Event::Key {
            key,
            pressed: true,
            modifiers: Modifiers::COMMAND | modifiers,
            repeat: false,
            physical_key: None,
        });
        harness.step();
        root_commands(harness)
    }

    /// Press Cmd-Shift-W (Ctrl-Shift-W off macOS) in the first window.
    fn close_first_window(harness: &mut Harness<'static, Windows>) -> Vec<ViewportCommand> {
        press(harness, Modifiers::SHIFT, Key::W)
    }

    /// Run New Window from the first window's search.
    fn open_new_window(harness: &mut Harness<'static, Windows>) {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
        harness.run();
        harness
            .get_by_role_and_label(egui::accesskit::Role::TextInput, "Search")
            .type_text("new window");
        // The contents search answers from another thread, and the rows,
        // which Enter picks from, change until its answer arrives. Frames
        // keep coming while it runs, so wait for the answer itself.
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            harness.step();
            let palette = harness
                .state()
                .first
                .as_ref()
                .and_then(|window| window.app().palette().cloned());
            let answered = palette.as_ref().is_some_and(|palette| {
                palette.query() == "new window" && palette.state != app_core::SearchState::Searching
            });
            if answered {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "search never answered: {palette:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        harness.key_press(Key::Enter);
        harness.run();
    }

    /// Choose the menu item of the command `id`, as muda reports it.
    fn choose(harness: &mut Harness<'static, Windows>, id: &str) {
        let choice = Choice::Command(id.to_owned());
        harness.state().choice_sender.send(choice).unwrap();
        harness.run();
    }

    fn second_window(harness: &Harness<'static, Windows>) -> Arc<Mutex<WindowState>> {
        harness.state().others[0].state.clone()
    }

    #[test]
    fn new_window_from_the_palette_opens_another_viewport() {
        let app_data = workspace();
        let mut harness = harness(app_data.path());
        assert_eq!(other_viewports(&harness), 0);

        open_new_window(&mut harness);

        assert_eq!(other_viewports(&harness), 1);
        assert_eq!(harness.state().others.len(), 1);
    }

    #[test]
    fn new_window_from_the_menu_opens_another_viewport() {
        let app_data = workspace();
        let mut harness = harness(app_data.path());

        choose(&mut harness, command_id::NEW_WINDOW);

        assert_eq!(other_viewports(&harness), 1);
    }

    /// The menu bar is the app's on macOS, so a menu choice goes to the
    /// window that had focus last.
    #[test]
    fn a_menu_choice_runs_in_the_window_that_had_focus_last() {
        let app_data = workspace();
        let mut harness = harness(app_data.path());
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;
        *harness.state().recent.lock() = second;

        choose(&mut harness, command_id::CLOSE_WINDOW);

        assert!(harness.state().others.is_empty());
        assert!(harness.state().first.is_some());
        assert_eq!(other_viewports(&harness), 0);
    }

    #[test]
    fn closing_the_first_window_hides_it_and_keeps_the_others_until_the_last_closes() {
        let app_data = workspace();
        let mut harness = harness_keeping_running(app_data.path(), false);
        open_new_window(&mut harness);

        let commands = close_first_window(&mut harness);
        assert!(commands.contains(&ViewportCommand::Visible(false)));
        assert!(!commands.contains(&ViewportCommand::Close));
        harness.run();
        assert_eq!(other_viewports(&harness), 1);
        assert!(harness.state().first.is_none());

        second_window(&harness)
            .lock()
            .ui
            .as_mut()
            .unwrap()
            .close_window();
        harness.step();
        assert!(root_commands(&harness).contains(&ViewportCommand::Close));
    }

    #[test]
    fn on_windows_and_linux_closing_the_only_window_quits() {
        let app_data = workspace();
        let mut harness = harness_keeping_running(app_data.path(), false);

        let commands = close_first_window(&mut harness);

        assert!(commands.contains(&ViewportCommand::Close));
        assert!(!commands.contains(&ViewportCommand::Visible(false)));
    }

    #[test]
    fn on_windows_and_linux_cmd_w_with_no_tab_left_closes_the_window_and_quits() {
        let app_data = workspace();
        let mut harness = harness_keeping_running(app_data.path(), false);
        let tabs = harness.state().first.as_ref().unwrap().app().tabs();
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].page_id(), Some(app_core::FILES_PAGE));

        let commands = press(&mut harness, Modifiers::NONE, Key::W);

        assert!(commands.contains(&ViewportCommand::Close));
    }

    #[test]
    fn on_macos_the_last_window_hides_and_the_dock_shows_it_again() {
        let app_data = workspace();
        let mut harness = harness_keeping_running(app_data.path(), true);
        let first = |harness: &Harness<'static, Windows>| -> bool {
            harness.state().first.as_ref().unwrap().is_hidden()
        };

        // Cmd+W with no tab left closes the window, which hides.
        let commands = press(&mut harness, Modifiers::NONE, Key::W);
        assert!(commands.contains(&ViewportCommand::Visible(false)));
        assert!(!commands.contains(&ViewportCommand::Close));
        assert!(first(&harness));
        assert!(!harness.state().ending, "Noura keeps running");

        // A click on the Dock icon shows it again.
        crate::dock::ask_reopen();
        harness.step();
        assert!(!first(&harness));
        let commands = root_commands(&harness);
        assert!(commands.contains(&ViewportCommand::Visible(true)));
        assert!(commands.contains(&ViewportCommand::Focus));

        // Its close button hides it too, and New Window from the menu
        // shows it, opening no other window.
        let commands = logic_pass(&mut harness, &[(ViewportId::ROOT, closing())]);
        assert!(cancels_close(&commands));
        assert!(first(&harness));
        choose(&mut harness, command_id::NEW_WINDOW);
        assert!(!first(&harness));
        assert!(harness.state().others.is_empty());

        // With another window open, the first one closes for real, and the
        // other one hides once it is the last.
        open_new_window(&mut harness);
        *harness.state().recent.lock() = ViewportId::ROOT;
        choose(&mut harness, command_id::CLOSE_WINDOW);
        assert!(harness.state().first.is_none());
        let second = harness.state().others[0].id;
        second_window(&harness)
            .lock()
            .ui
            .as_mut()
            .unwrap()
            .close_window();
        harness.step();
        assert!(!root_commands(&harness).contains(&ViewportCommand::Close));
        assert_eq!(harness.state().others.len(), 1);
        assert!(harness.state().others[0].hidden);
        assert!(
            harness
                .output()
                .viewport_output
                .get(&second)
                .is_some_and(|output| output.commands.contains(&ViewportCommand::Visible(false)))
        );
    }

    /// Run a pass as eframe does while every window is minimized or
    /// covered: `App::logic` alone, which no ui follows. Returns the
    /// commands each window was sent.
    fn logic_pass(
        harness: &mut Harness<'static, Windows>,
        viewports: &[(ViewportId, ViewportInfo)],
    ) -> ViewportIdMap<Vec<ViewportCommand>> {
        let input = egui::RawInput {
            viewports: viewports.iter().cloned().collect(),
            ..Default::default()
        };
        let ctx = harness.ctx.clone();
        let mut frame = eframe::Frame::_new_kittest();
        let output = ctx.run_logic(&input, |ctx| {
            eframe::App::logic(harness.state_mut(), ctx, &mut frame);
        });
        output.viewport_commands.into_iter().collect()
    }

    fn window(minimized: bool, focused: bool) -> ViewportInfo {
        ViewportInfo {
            minimized: Some(minimized),
            occluded: Some(minimized),
            focused: Some(focused),
            ..Default::default()
        }
    }

    /// A minimized window that its taskbar button or Dock menu asks to
    /// close.
    fn closing() -> ViewportInfo {
        ViewportInfo {
            events: vec![ViewportEvent::Close],
            ..window(true, false)
        }
    }

    fn cancels_close(commands: &ViewportIdMap<Vec<ViewportCommand>>) -> bool {
        commands
            .get(&ViewportId::ROOT)
            .is_some_and(|commands| commands.contains(&ViewportCommand::CancelClose))
    }

    /// eframe runs no ui while every window is minimized, so the root
    /// viewport's close request must be answered in `App::logic`, or the
    /// whole app quits.
    #[test]
    fn closing_the_minimized_first_window_keeps_the_others_with_no_ui_running() {
        let app_data = workspace();
        let mut harness = harness(app_data.path());
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;

        let commands = logic_pass(
            &mut harness,
            &[(ViewportId::ROOT, closing()), (second, window(true, false))],
        );

        assert!(cancels_close(&commands), "the app keeps running");
        assert!(harness.state().first.is_none(), "the first window closed");
        assert_eq!(harness.state().others.len(), 1);
        assert!(
            !second_window(&harness)
                .lock()
                .ui
                .as_ref()
                .unwrap()
                .is_closed()
        );
    }

    #[test]
    fn closing_a_minimized_other_window_closes_it_with_no_ui_running() {
        let app_data = workspace();
        let mut harness = harness(app_data.path());
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;

        let commands = logic_pass(
            &mut harness,
            &[(ViewportId::ROOT, window(true, false)), (second, closing())],
        );

        assert!(!cancels_close(&commands));
        assert!(harness.state().others.is_empty());
        assert!(harness.state().first.is_some());
    }

    /// Quit closes the root viewport, which ends the app, even with other
    /// windows open, and every window comes back at the next launch.
    #[test]
    fn quitting_with_two_windows_open_ends_the_app_and_keeps_both() {
        let app_data = workspace();
        let mut harness = harness(app_data.path());
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;
        *harness.state().recent.lock() = second;

        // Quit from the second window's menu: the root viewport closes.
        choose(&mut harness, command_id::QUIT);
        assert!(harness.state().quitting);
        let commands = logic_pass(
            &mut harness,
            &[
                (
                    ViewportId::ROOT,
                    ViewportInfo {
                        events: vec![ViewportEvent::Close],
                        ..window(false, false)
                    },
                ),
                (second, window(false, true)),
            ],
        );
        assert!(!cancels_close(&commands), "Quit ends the app");
        assert!(harness.state().first.is_some(), "no window closed first");
        assert_eq!(harness.state().others.len(), 1);

        eframe::App::on_exit(harness.state_mut());
        drop(harness);

        let mut next = App::launch(app_data.path());
        let deadline = Instant::now() + Duration::from_secs(20);
        while next.workspace().is_none() {
            assert!(Instant::now() < deadline, "the workspace never reopened");
            next.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            next.take_opened_windows().len(),
            1,
            "both windows came back"
        );
    }

    #[test]
    fn quit_from_the_first_window_s_keys_lets_the_root_viewport_close() {
        let app_data = workspace();
        let mut harness = harness(app_data.path());
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;

        let commands = press(&mut harness, Modifiers::NONE, Key::Q);
        assert!(commands.contains(&ViewportCommand::Close));
        let commands = logic_pass(
            &mut harness,
            &[
                (
                    ViewportId::ROOT,
                    ViewportInfo {
                        events: vec![ViewportEvent::Close],
                        ..window(false, true)
                    },
                ),
                (second, window(false, false)),
            ],
        );

        assert!(!cancels_close(&commands));
        assert!(harness.state().first.is_some());
    }

    /// Restarting to update ends the app as Quit does once the relaunch
    /// is arranged, even while every window is minimized, and every window
    /// comes back in the new version.
    #[test]
    fn restarting_to_update_ends_the_app_and_keeps_every_window() {
        let app_data = workspace();
        let quit = QuitRequest::default();
        let windows = Windows::new(App::launch(app_data.path()), None, || Box::new(NoFolder))
            .quitting_on(quit.clone());
        let mut harness = harness_of(windows);
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;

        quit.ask(&harness.ctx);
        let commands = logic_pass(
            &mut harness,
            &[
                (ViewportId::ROOT, window(true, false)),
                (second, window(true, false)),
            ],
        );
        assert!(
            commands
                .get(&ViewportId::ROOT)
                .is_some_and(|commands| commands.contains(&ViewportCommand::Close))
        );
        let commands = logic_pass(
            &mut harness,
            &[root_closing(false), (second, window(true, false))],
        );

        assert!(!cancels_close(&commands), "the app ends");
        assert!(harness.state().first.is_some(), "no window closed first");
        assert_eq!(harness.state().others.len(), 1);
    }

    /// The smoke run reports once the first window's first frame is on
    /// screen, and quits as Quit does, so windows the last launch left
    /// open don't keep it running.
    #[test]
    fn the_smoke_run_reports_after_the_first_frame_and_quits() {
        let app_data = workspace();
        let windows = Windows::new(App::launch(app_data.path()), None, || Box::new(NoFolder))
            .smoke_test("Noura drew its first window.".to_owned());
        let mut harness = harness_of(windows);

        assert!(harness.state().smoke.is_none(), "the report printed");
        assert!(harness.state().quitting);
        harness.step();
        let commands = logic_pass(&mut harness, &[root_closing(true)]);
        assert!(!cancels_close(&commands), "the app ends");
    }

    /// Launch again on another thread, as a second process would.
    fn launch(app_data: &std::path::Path) -> JoinHandle<std::io::Result<Claim>> {
        let app_data = app_data.to_owned();
        std::thread::spawn(move || crate::instance::claim(&app_data))
    }

    #[test]
    fn a_later_launch_brings_a_minimized_window_back_with_no_ui_running() {
        let app_data = workspace();
        let Ok(Claim::First(instance)) = crate::instance::claim(app_data.path()) else {
            panic!("nothing else runs on this app data folder");
        };
        let mut harness = harness_with(app_data.path(), Some(instance));
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;
        *harness.state().recent.lock() = second;

        let later = launch(app_data.path());

        // Both windows are minimized: the window comes back first.
        let root = (ViewportId::ROOT, window(true, false));
        let deadline = Instant::now() + Duration::from_secs(10);
        let sent = loop {
            let commands = logic_pass(&mut harness, &[root.clone(), (second, window(true, false))]);
            assert!(!commands.contains_key(&ViewportId::ROOT));
            if let Some(sent) = commands.get(&second) {
                break sent.clone();
            }
            assert!(Instant::now() < deadline, "no launch asked to come forward");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(sent.contains(&ViewportCommand::Minimized(false)));
        assert!(sent.contains(&ViewportCommand::Focus));
        // The running copy answered once it took the request.
        assert!(matches!(later.join().unwrap(), Ok(Claim::Running)));

        // It is back but the system didn't focus it yet: Noura asks again.
        std::thread::sleep(FORWARD_RETRY);
        let commands = logic_pass(
            &mut harness,
            &[root.clone(), (second, window(false, false))],
        );
        let sent = commands.get(&second).cloned().unwrap_or_default();
        assert!(sent.contains(&ViewportCommand::Focus));

        // Once it has focus, Noura stops asking.
        logic_pass(&mut harness, &[root.clone(), (second, window(false, true))]);
        assert!(harness.state().forward.is_none());
        std::thread::sleep(FORWARD_RETRY);
        let commands = logic_pass(&mut harness, &[root, (second, window(false, true))]);
        assert!(!commands.contains_key(&second));
    }

    /// Quitting lets go of the lock once every window has let go of the
    /// workspace, so the next launch runs.
    #[test]
    fn quitting_lets_the_next_launch_run() {
        let app_data = workspace();
        let Ok(Claim::First(instance)) = crate::instance::claim(app_data.path()) else {
            panic!("nothing else runs on this app data folder");
        };
        let mut harness = harness_with(app_data.path(), Some(instance));
        open_new_window(&mut harness);

        eframe::App::on_exit(harness.state_mut());

        assert!(harness.state().first.is_none());
        assert!(harness.state().others.is_empty());
        assert!(matches!(
            crate::instance::claim(app_data.path()),
            Ok(Claim::First(_))
        ));
    }

    /// Wait until a later launch's request reaches the running copy.
    fn wait_until_asked(harness: &Harness<'static, Windows>) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !harness.state().instance.as_ref().unwrap().is_asked() {
            assert!(Instant::now() < deadline, "no launch asked to come forward");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The root viewport's close button, pressed or sent by Quit.
    fn root_closing(focused: bool) -> (ViewportId, ViewportInfo) {
        (
            ViewportId::ROOT,
            ViewportInfo {
                events: vec![ViewportEvent::Close],
                ..window(false, focused)
            },
        )
    }

    /// A launch while Noura quits hears nothing from it, whether its
    /// request came before Quit or after. It waits for the lock and runs
    /// once the copy is gone, instead of exiting with no copy running.
    #[test]
    fn a_launch_while_noura_quits_runs_once_it_is_gone() {
        let app_data = workspace();
        let Ok(Claim::First(instance)) = crate::instance::claim(app_data.path()) else {
            panic!("nothing else runs on this app data folder");
        };
        let mut harness = harness_with(app_data.path(), Some(instance));
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;
        let before = launch(app_data.path());
        wait_until_asked(&harness);

        choose(&mut harness, command_id::QUIT);
        let after = launch(app_data.path());
        let deadline = Instant::now() + Duration::from_millis(500);
        while Instant::now() < deadline {
            let commands = logic_pass(
                &mut harness,
                &[root_closing(true), (second, window(false, false))],
            );
            assert!(!cancels_close(&commands), "Quit ends the app");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!before.is_finished(), "the launch heard a quitting copy");
        assert!(!after.is_finished(), "the launch heard a quitting copy");
        eframe::App::on_exit(harness.state_mut());
        drop(harness);

        // One launch runs, and the other asks it to come forward.
        let (Ok(before), Ok(after)) = (before.join().unwrap(), after.join().unwrap()) else {
            panic!("a launch failed");
        };
        let running: Vec<_> = [before, after]
            .into_iter()
            .filter_map(|claim| match claim {
                Claim::First(instance) => Some(instance),
                Claim::Running => None,
            })
            .collect();
        assert_eq!(running.len(), 1, "one launch runs");
    }

    /// Closing the only window ends the app on Windows and Linux, so a
    /// request that waits then gets no answer, and its launch runs once the
    /// copy is gone.
    #[test]
    fn a_launch_while_the_only_window_closes_runs_once_it_is_gone() {
        let app_data = workspace();
        let Ok(Claim::First(instance)) = crate::instance::claim(app_data.path()) else {
            panic!("nothing else runs on this app data folder");
        };
        let windows = Windows::new(App::launch(app_data.path()), Some(instance), || {
            Box::new(NoFolder)
        });
        let mut harness = harness_of(windows.keeping_running_without_windows(false));
        let later = launch(app_data.path());
        wait_until_asked(&harness);

        let commands = logic_pass(&mut harness, &[root_closing(true)]);

        assert!(
            !cancels_close(&commands),
            "closing the only window ends the app"
        );
        eframe::App::on_exit(harness.state_mut());
        drop(harness);
        assert!(matches!(later.join().unwrap(), Ok(Claim::First(_))));
    }

    #[test]
    fn a_later_launch_brings_the_window_that_had_focus_last_to_the_front() {
        let app_data = workspace();
        let Ok(Claim::First(instance)) = crate::instance::claim(app_data.path()) else {
            panic!("nothing else runs on this app data folder");
        };
        let mut harness = harness_with(app_data.path(), Some(instance));
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;
        *harness.state().recent.lock() = second;

        let later = launch(app_data.path());

        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            harness.step();
            let commands = harness
                .output()
                .viewport_output
                .get(&second)
                .map(|output| output.commands.clone())
                .unwrap_or_default();
            if commands.contains(&ViewportCommand::Focus) {
                assert!(commands.contains(&ViewportCommand::Minimized(false)));
                break;
            }
            assert!(Instant::now() < deadline, "no window came forward");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(matches!(later.join().unwrap(), Ok(Claim::Running)));
    }

    /// A workspace with a note at Docs/Plan.md.
    fn workspace_with_note() -> tempfile::TempDir {
        let app_data = workspace();
        let docs = app_data.path().join("Current").join("Docs");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("Plan.md"), "Plan\n").unwrap();
        app_data
    }

    fn plan(app_data: &std::path::Path) -> String {
        std::fs::read_to_string(app_data.join("Current/Docs/Plan.md")).unwrap()
    }

    /// Show Docs/Plan.md in `window` and type in it, without saving yet.
    fn type_in_plan(window: &mut NouraUi) {
        type_in(window, "Docs/Plan.md");
    }

    /// Show the note at `relative_path` in `window` and type in it,
    /// without saving yet.
    fn type_in(window: &mut NouraUi, relative_path: &str) {
        let app = window.app_mut();
        app.open_file(relative_path, app_core::OpenAs::Kept);
        let tab = app.active_tab().unwrap().id();
        let text = format!("{}typed\n", app.note(tab).unwrap().text());
        app.edit_note(tab, 1, &text, Instant::now());
    }

    /// Type in the second window's note.
    fn type_in_second_window(harness: &Harness<'static, Windows>) {
        type_in_plan(second_window(harness).lock().ui.as_mut().unwrap());
    }

    /// Hold the workspace's write lock, as another Noura process writing
    /// would, until the returned file is unlocked or dropped. Saves wait
    /// meanwhile.
    fn hold_writes(
        harness: &Harness<'static, Windows>,
        app_data: &std::path::Path,
    ) -> std::fs::File {
        let id = harness
            .state()
            .first
            .as_ref()
            .unwrap()
            .app()
            .workspace()
            .unwrap()
            .id()
            .to_owned();
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(app_data.join("workspaces").join(id).join("workspace.lock"))
            .unwrap();
        lock.lock().unwrap();
        lock
    }

    /// Run passes as eframe does while both windows are minimized, until
    /// `done`.
    fn pass_until(
        harness: &mut Harness<'static, Windows>,
        second: ViewportId,
        done: impl Fn(&Windows) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !done(harness.state()) {
            assert!(Instant::now() < deadline, "the windows never settled");
            logic_pass(
                harness,
                &[
                    (ViewportId::ROOT, window(true, false)),
                    (second, window(true, false)),
                ],
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Quit from the first window waits for the note typed in the second,
    /// even with both windows minimized and no ui running, then ends the
    /// app.
    #[test]
    fn quit_waits_for_a_note_in_another_window() {
        let app_data = workspace_with_note();
        let mut harness = harness(app_data.path());
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;
        type_in_second_window(&harness);
        let lock = hold_writes(&harness, app_data.path());

        choose(&mut harness, command_id::QUIT);
        for _ in 0..10 {
            let commands = logic_pass(
                &mut harness,
                &[
                    (ViewportId::ROOT, window(true, false)),
                    (second, window(true, false)),
                ],
            );
            assert!(!commands.contains_key(&ViewportId::ROOT));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!harness.state().quitting, "Quit waits for the save");
        assert_eq!(harness.state().others.len(), 1);
        assert_eq!(plan(app_data.path()), "Plan\n");

        lock.unlock().unwrap();
        pass_until(&mut harness, second, |windows| windows.quitting);

        assert!(harness.state().ending);
        assert_eq!(plan(app_data.path()), "Plan\ntyped\n");
    }

    /// A secondary window's close button closes it once its note is
    /// saved, with no ui running, and the app goes on.
    #[test]
    fn closing_a_second_window_waits_for_its_note_and_keeps_the_app() {
        let app_data = workspace_with_note();
        let mut harness = harness(app_data.path());
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;
        type_in_second_window(&harness);
        let lock = hold_writes(&harness, app_data.path());

        let commands = logic_pass(
            &mut harness,
            &[(ViewportId::ROOT, window(true, false)), (second, closing())],
        );

        assert!(!commands.contains_key(&ViewportId::ROOT), "Noura goes on");
        assert_eq!(harness.state().others.len(), 1, "the window waits");
        assert!(!harness.state().quitting && !harness.state().ending);

        lock.unlock().unwrap();
        pass_until(&mut harness, second, |windows| windows.others.is_empty());

        assert!(harness.state().first.is_some());
        assert!(!harness.state().quitting && !harness.state().ending);
        assert_eq!(plan(app_data.path()), "Plan\ntyped\n");
    }

    /// The only window's close button waits for its note, then ends the
    /// app.
    #[test]
    fn closing_the_only_window_waits_for_its_note() {
        let app_data = workspace_with_note();
        let mut harness = harness_keeping_running(app_data.path(), false);
        type_in_plan(harness.state_mut().first.as_mut().unwrap());
        let lock = hold_writes(&harness, app_data.path());

        let commands = logic_pass(&mut harness, &[root_closing(true)]);

        assert!(cancels_close(&commands), "the window waits for the save");
        assert!(harness.state().first.is_some());
        lock.unlock().unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        while !harness.state().ending {
            assert!(Instant::now() < deadline, "the window never closed");
            logic_pass(&mut harness, &[(ViewportId::ROOT, window(false, true))]);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(harness.state().first.is_none());
        assert_eq!(plan(app_data.path()), "Plan\ntyped\n");
    }

    /// A note that can't save in the second window stops Quit: that window
    /// comes forward to ask, and nothing closes until you choose.
    #[cfg(unix)]
    #[test]
    fn a_note_that_cant_save_in_another_window_asks_there_before_quitting() {
        use std::os::unix::fs::PermissionsExt;

        let app_data = workspace_with_note();
        let docs = app_data.path().join("Current/Docs");
        let mut harness = harness(app_data.path());
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;
        type_in_second_window(&harness);
        std::fs::set_permissions(&docs, std::fs::Permissions::from_mode(0o555)).unwrap();

        // Quit from the menu while the second window is minimized.
        let quit = Choice::Command(command_id::QUIT.to_owned());
        harness.state().choice_sender.send(quit).unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        let sent = loop {
            let commands = logic_pass(
                &mut harness,
                &[
                    (ViewportId::ROOT, window(false, true)),
                    (second, window(true, false)),
                ],
            );
            if let Some(sent) = commands.get(&second) {
                break sent.clone();
            }
            assert!(Instant::now() < deadline, "the window never asked");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(sent.contains(&ViewportCommand::Minimized(false)));
        assert!(sent.contains(&ViewportCommand::Focus));
        assert!(!harness.state().quitting, "nothing closes until you choose");
        let state = second_window(&harness);
        assert!(state.lock().ui.as_ref().unwrap().is_asking());

        state
            .lock()
            .ui
            .as_mut()
            .unwrap()
            .app_mut()
            .discard_and_leave();
        pass_until(&mut harness, second, |windows| windows.quitting);

        std::fs::set_permissions(&docs, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(plan(app_data.path()), "Plan\n");
    }

    /// Typing saves after its pause even when every window is minimized
    /// and eframe runs `App::logic` alone, in the first window and in a
    /// deferred one.
    #[test]
    fn notes_save_after_typing_pauses_with_every_window_minimized() {
        let app_data = workspace_with_note();
        std::fs::write(app_data.path().join("Current/Docs/Other.md"), "Other\n").unwrap();
        let mut harness = harness(app_data.path());
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;
        type_in_plan(harness.state_mut().first.as_mut().unwrap());
        type_in(
            second_window(&harness).lock().ui.as_mut().unwrap(),
            "Docs/Other.md",
        );

        let other = app_data.path().join("Current/Docs/Other.md");
        let folder = app_data.path().to_owned();
        pass_until(&mut harness, second, |_| {
            plan(&folder) == "Plan\ntyped\n"
                && std::fs::read_to_string(&other).unwrap() == "Other\ntyped\n"
        });

        assert!(!harness.state().quitting && !harness.state().ending);
    }

    /// When the system quits Noura, as at logout, eframe calls `on_exit`
    /// with no Quit before it: every window's notes save then.
    #[test]
    fn an_exit_noura_didn_t_ask_for_saves_every_window_s_notes() {
        let app_data = workspace_with_note();
        std::fs::write(app_data.path().join("Current/Docs/Other.md"), "Other\n").unwrap();
        let mut harness = harness(app_data.path());
        open_new_window(&mut harness);
        type_in_plan(harness.state_mut().first.as_mut().unwrap());
        type_in(
            second_window(&harness).lock().ui.as_mut().unwrap(),
            "Docs/Other.md",
        );
        assert_eq!(plan(app_data.path()), "Plan\n");

        eframe::App::on_exit(harness.state_mut());

        assert_eq!(plan(app_data.path()), "Plan\ntyped\n");
        assert_eq!(
            std::fs::read_to_string(app_data.path().join("Current/Docs/Other.md")).unwrap(),
            "Other\ntyped\n"
        );
        assert!(harness.state().first.is_none());
    }

    #[test]
    fn cascaded_positions_clamp_to_primary_monitor_and_preserve_negative_origins() {
        let size = window_size(Some(vec2(1200.0, 800.0)));
        assert_eq!(size, vec2(1200.0, 800.0));
        assert_eq!(window_size(Some(vec2(300.0, 200.0))), vec2(640.0, 420.0));
        assert_eq!(window_size(Some(vec2(0.0, 0.0))), vec2(1100.0, 720.0));
        assert_eq!(window_size(Some(vec2(-10.0, 700.0))), vec2(1100.0, 720.0));
        assert_eq!(window_size(None), vec2(1100.0, 720.0));

        let clamped = cascade_position(pos2(400.0, 200.0), 28.0, size, Some(vec2(1440.0, 900.0)));
        assert_eq!(clamped, pos2(240.0, 100.0));

        let negative = cascade_position(pos2(-900.0, 40.0), 28.0, size, Some(vec2(1440.0, 900.0)));
        assert_eq!(negative, pos2(-872.0, 68.0));
    }

    #[test]
    fn window_size_persists_across_restarts_and_ignores_minimized_state() {
        let app_data = workspace_with_note();
        let mut harness = harness(app_data.path());

        // Resize the window to 1360x840 and let logic observe it.
        let resized = ViewportInfo {
            inner_rect: Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(1360.0, 840.0),
            )),
            minimized: Some(false),
            fullscreen: Some(false),
            maximized: Some(false),
            ..ViewportInfo::default()
        };
        let _ = logic_pass(&mut harness, &[(ViewportId::ROOT, resized)]);

        // A minimized report with a tiny rect must NOT overwrite the tracked size.
        let minimized = ViewportInfo {
            inner_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(160.0, 28.0))),
            minimized: Some(true),
            ..ViewportInfo::default()
        };
        let _ = logic_pass(&mut harness, &[(ViewportId::ROOT, minimized)]);

        eframe::App::on_exit(harness.state_mut());
        assert_eq!(
            app_core::saved_window_size(app_data.path()),
            Some([1360.0, 840.0])
        );

        // Next launch restores the saved size into the viewport builder.
        let restored = app_core::saved_window_size(app_data.path()).map(Vec2::from);
        let builder = builder_with_size(None, restored);
        assert_eq!(builder.inner_size, Some(vec2(1360.0, 840.0)));
    }

    #[test]
    fn macos_empty_window_icon_matches_default_icon_data() {
        if cfg!(target_os = "macos") {
            assert_eq!(*icon(), egui::IconData::default());
        }
    }

    #[test]
    fn flatpak_app_id_trims_and_skips_empty_values() {
        assert_eq!(flatpak_app_id(None), None);
        assert_eq!(flatpak_app_id(Some("")), None);
        assert_eq!(flatpak_app_id(Some("   ")), None);
        assert_eq!(
            flatpak_app_id(Some(" app.noura.Noura ")),
            Some("app.noura.Noura".to_owned())
        );
    }

    #[test]
    fn raw_input_hook_applies_watched_system_theme_without_overriding_winit() {
        let app_data = workspace();
        let mut harness = harness(app_data.path());
        let shared = Arc::new(Mutex::new(None));
        harness.state_mut().system_theme = Some(shared.clone());
        let ctx = harness.ctx.clone();

        let mut input = egui::RawInput::default();
        eframe::App::raw_input_hook(harness.state_mut(), &ctx, &mut input);
        assert_eq!(input.system_theme, None);

        *shared.lock() = Some(egui::Theme::Light);
        let mut input = egui::RawInput::default();
        eframe::App::raw_input_hook(harness.state_mut(), &ctx, &mut input);
        assert_eq!(input.system_theme, Some(egui::Theme::Light));

        *shared.lock() = Some(egui::Theme::Dark);
        let mut input = egui::RawInput::default();
        eframe::App::raw_input_hook(harness.state_mut(), &ctx, &mut input);
        assert_eq!(input.system_theme, Some(egui::Theme::Dark));

        // Leave winit's own report alone when present.
        let mut input = egui::RawInput {
            system_theme: Some(egui::Theme::Light),
            ..Default::default()
        };
        eframe::App::raw_input_hook(harness.state_mut(), &ctx, &mut input);
        assert_eq!(input.system_theme, Some(egui::Theme::Light));
    }

    #[test]
    fn system_theme_changes_apply_live_when_match_system_is_active() {
        let app_data = workspace();
        let mut harness = harness(app_data.path());
        let shared = Arc::new(Mutex::new(Some(egui::Theme::Light)));
        harness.state_mut().system_theme = Some(shared.clone());
        harness.state_mut().last_system_theme = Some(egui::Theme::Light);
        let ctx = harness.ctx.clone();

        // Confirm Match system is active.
        assert_eq!(
            harness
                .state()
                .first
                .as_ref()
                .unwrap()
                .app()
                .preferences()
                .appearance,
            app_core::Appearance::MatchSystem
        );

        let mut frame = eframe::Frame::_new_kittest();
        for expected in [egui::Theme::Light, egui::Theme::Dark, egui::Theme::Light] {
            *shared.lock() = Some(expected);
            let mut input = egui::RawInput::default();
            eframe::App::raw_input_hook(harness.state_mut(), &ctx, &mut input);
            assert_eq!(input.system_theme, Some(expected));
            let mut output = ctx.run_ui(input, |ui| {
                eframe::App::logic(harness.state_mut(), ui.ctx(), &mut frame);
                eframe::App::ui(harness.state_mut(), ui, &mut frame);
            });
            output.textures_delta.clear();
            assert_eq!(ctx.theme(), expected);
            assert_eq!(harness.state().last_system_theme, Some(expected));
        }
    }

    /// A shutdown request (such as Unix `SIGTERM` or `SIGHUP`) asks the root
    /// viewport to close without cancelling, and `on_exit` saves every
    /// window's unsaved notes.
    #[test]
    fn shutdown_quit_request_saves_unsaved_notes_across_windows() {
        let app_data = workspace_with_note();
        std::fs::write(app_data.path().join("Current/Docs/Other.md"), "Other\n").unwrap();
        let quit = QuitRequest::default();
        let windows = Windows::new(App::launch(app_data.path()), None, || Box::new(NoFolder))
            .quitting_on(quit.clone());
        let mut harness = harness_of(windows);
        open_new_window(&mut harness);
        let second = harness.state().others[0].id;
        type_in_plan(harness.state_mut().first.as_mut().unwrap());
        type_in(
            second_window(&harness).lock().ui.as_mut().unwrap(),
            "Docs/Other.md",
        );

        quit.ask(&harness.ctx);
        let commands = logic_pass(
            &mut harness,
            &[
                (ViewportId::ROOT, window(false, true)),
                (second, window(false, false)),
            ],
        );
        assert!(
            commands
                .get(&ViewportId::ROOT)
                .is_some_and(|commands| commands.contains(&ViewportCommand::Close))
        );
        let commands = logic_pass(
            &mut harness,
            &[root_closing(true), (second, window(false, false))],
        );
        assert!(!cancels_close(&commands));

        eframe::App::on_exit(harness.state_mut());
        assert_eq!(plan(app_data.path()), "Plan\ntyped\n");
        assert_eq!(
            std::fs::read_to_string(app_data.path().join("Current/Docs/Other.md")).unwrap(),
            "Other\ntyped\n"
        );
    }

    /// `finish_exit` (invoked synchronously by Windows `WM_ENDSESSION` and by
    /// `Drop` on abnormal X11 exit) saves every window's notes and is safe to
    /// call again from `on_exit` and `Drop`.
    #[test]
    fn finish_exit_saves_unsaved_notes_and_is_idempotent() {
        let app_data = workspace_with_note();
        let mut harness = harness(app_data.path());
        type_in_plan(harness.state_mut().first.as_mut().unwrap());
        assert_eq!(plan(app_data.path()), "Plan\n");

        harness.state_mut().finish_exit();
        assert_eq!(plan(app_data.path()), "Plan\ntyped\n");
        assert!(harness.state().first.is_none());

        // Calling on_exit and dropping afterward must be a clean no-op.
        eframe::App::on_exit(harness.state_mut());
        drop(harness);
        assert_eq!(plan(app_data.path()), "Plan\ntyped\n");
    }

    /// Pressing Ctrl+Q (either through the native menu accelerator or as a
    /// key event) right after launch while the workspace and plugins are
    /// loading must not be dropped.
    #[test]
    fn ctrl_q_right_after_launch_while_plugins_load_is_not_dropped() {
        for via_menu in [true, false] {
            let app_data = workspace();
            let mut app = App::launch(app_data.path());
            if let Some(plugins) = crate::licenses::bundled_plugins() {
                app.set_shipped_plugins(plugins);
            }
            let windows = Windows::new(app, None, || Box::new(NoFolder))
                .keeping_running_without_windows(false);
            let mut harness = Harness::builder()
                .with_size([1400.0, 900.0])
                .allow_missing_glyphs()
                .build_eframe(|_creation| windows);
            harness.ctx.set_embed_viewports(false);
            harness.step();

            let commands = if via_menu {
                harness
                    .state()
                    .choice_sender
                    .send(Choice::Command(command_id::QUIT.to_owned()))
                    .unwrap();
                harness.step();
                root_commands(&harness)
            } else {
                press(&mut harness, Modifiers::NONE, Key::Q)
            };

            assert!(
                commands.contains(&ViewportCommand::Close),
                "via_menu={via_menu}: commands={commands:?}"
            );
            assert!(
                harness.state().quit_requested(),
                "via_menu={via_menu}: quit was dropped during launch"
            );
            let close_commands = logic_pass(&mut harness, &[root_closing(true)]);
            assert!(
                !cancels_close(&close_commands),
                "via_menu={via_menu}: close was cancelled"
            );
        }
    }
}
