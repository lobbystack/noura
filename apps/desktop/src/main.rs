//! The Noura desktop app.
//!
//! `--smoke` opens the first window, prints what this copy found about
//! itself once that window's first frame is on screen, and quits. CI runs
//! it from each installed package. A copy that lacks a plugin it should
//! ship, or can't start one or the collaboration sandbox, says which and
//! fails without opening a window. The run gets a workspace and app data of
//! its own, in the temporary folder.
//!
//! `mcp --workspace <folder>` serves that workspace to an AI tool over
//! stdio instead, with `noura-mcp`. It opens no window and doesn't count as
//! a running copy of Noura, so it runs while the app has the workspace
//! open.

// A release build on Windows opens no console window. Output still reaches
// a pipe, so the smoke run's report does too.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod badge;
mod dialogs;
mod dock;
mod file_drag;
#[cfg(any(target_os = "windows", target_os = "macos"))]
mod graphics;
mod instance;
mod licenses;
#[cfg(target_os = "linux")]
mod linux_portal;
mod login;
mod macos_modifier;
mod mcp;
#[cfg_attr(
    not(any(target_os = "macos", target_os = "windows")),
    allow(dead_code, reason = "Linux shows no native menu bar")
)]
mod menu;
mod motion;
mod notifier;
mod plugin_files;
mod recording_window;
mod shutdown;
mod smoke;
mod speech_shell;
mod spelling;
mod system;
// Only Linux needs the XDG Settings portal for Match system appearance;
// macOS and Windows report system_theme through winit.
#[cfg(target_os = "linux")]
mod system_theme;
mod title_bar;
mod updates;
mod window_buttons;
// Only Linux windows draw their own buttons from the desktop's layout.
#[cfg(target_os = "linux")]
mod window_controls;
mod windows;
#[cfg(target_os = "windows")]
mod windows_badge;

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use app_core::{App, PendingWrites};
use eframe::egui;

use crate::{
    dialogs::SystemFolderPicker,
    instance::{Claim, Instance},
    windows::{QuitRequest, SharedWindows, Windows},
};

/// What the log keeps unless `RUST_LOG` says otherwise: messages from info
/// up, and only warnings from the window and graphics crates.
/// rmcp logs addresses and what MCP servers answer, which may hold keys,
/// so none of it goes in the log.
const LOG_FILTER: &str =
    "info,rmcp=off,eframe=warn,egui_wgpu=warn,wgpu_core=warn,wgpu_hal=warn,naga=warn,winit=warn";

/// How long Noura waits, once its windows have closed, for writes still
/// running to reach disk before it quits anyway.
const QUIT_WAIT: Duration = Duration::from_secs(30);

/// The size at which the log moves to `noura.log.1` and starts again.
const LOG_FILE_BYTES: u64 = 1_000_000;

/// How many rotated log files stay.
const LOG_FILES_KEPT: u64 = 3;

/// Log to the local diagnostic log in `app_data`, which Copy diagnostics
/// reads, and to the terminal in debug builds and smoke runs, whose app
/// data doesn't last. When the log can't open, messages go to the terminal
/// instead.
fn start_logging(app_data: &Path, smoke: bool) {
    use tracing_subscriber::{
        EnvFilter, Layer, fmt, layer::SubscriberExt, util::SubscriberInitExt,
    };

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(LOG_FILTER));
    let folder = app_core::log_folder(app_data);
    let file = logroller::LogRollerBuilder::new(folder.as_path(), Path::new(app_core::LOG_FILE))
        .rotation(logroller::Rotation::SizeBased(
            logroller::RotationSize::Bytes(LOG_FILE_BYTES),
        ))
        .max_keep_files(LOG_FILES_KEPT)
        .build();
    let (file, failure) = match file {
        Ok(file) => (Some(file), None),
        Err(error) => (None, Some(error)),
    };
    let file_layer = file.map(|file| {
        fmt::layer()
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .boxed()
    });
    let terminal = (cfg!(debug_assertions) || smoke || failure.is_some())
        .then(|| fmt::layer().with_writer(std::io::stderr).boxed());
    tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(terminal)
        .init();
    if let Some(error) = failure {
        tracing::warn!(%error, "the diagnostic log couldn't open");
    }
}

/// macOS: no winit default menu, since muda installs the menu bar.
/// Windows: menu shortcuts go through the accelerator table.
fn configure_event_loop(builder: &mut winit::event_loop::EventLoopBuilder<eframe::UserEvent>) {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::EventLoopBuilderExtMacOS as _;
        builder.with_default_menu(false);
    }
    #[cfg(target_os = "windows")]
    {
        use winit::platform::windows::EventLoopBuilderExtWindows as _;
        builder.with_msg_hook(menu::native::translate_accelerator);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = builder;
}

/// The system's interface font, San Francisco on macOS and Segoe UI on
/// Windows, which draws what Public Sans lacks, such as ⌘ and ⇧. Linux
/// keeps egui's own, as its desktops differ.
fn system_symbols_font() -> Option<Vec<u8>> {
    let path = if cfg!(target_os = "macos") {
        PathBuf::from("/System/Library/Fonts/SFNS.ttf")
    } else if cfg!(target_os = "windows") {
        let windows = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
        Path::new(&windows).join("Fonts").join("segoeui.ttf")
    } else {
        return None;
    };
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => {
            tracing::warn!(%error, "the system's interface font could not be read");
            None
        }
    }
}

/// Give the note editor its fonts, Public Sans, the interface font, then
/// egui's own and the system's so text in other scripts finds glyphs, and
/// the renderer resources it paints with.
fn register_editor(
    creation: &eframe::CreationContext<'_>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let render_state = creation
        .wgpu_render_state
        .as_ref()
        .ok_or("Noura needs the wgpu renderer to draw notes")?;
    let mut fonts = editor_egui::fonts::default_font_database();
    fonts.load_system_fonts();
    editor_egui::fonts::prefer_sans(&mut fonts, app_ui::fonts::editor_faces());
    let font_system = editor_egui::register_font_system(&creation.egui_ctx, fonts);
    editor_egui::register_render_callback_resources(
        &render_state.device,
        &render_state.queue,
        render_state.target_format,
        &mut render_state.renderer.write(),
        font_system,
        1,
    );
    Ok(())
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().as_deref() == Some(OsStr::new("mcp")) {
        return noura_mcp::run(arguments);
    }
    let shortcut = match shortcut_argument() {
        Ok(shortcut) => shortcut,
        Err(problem) => {
            eprintln!("{problem}");
            return ExitCode::FAILURE;
        }
    };
    let smoke = std::env::args_os()
        .skip(1)
        .any(|argument| argument == "--smoke");
    let smoke = match smoke.then(SmokeRun::prepare).transpose() {
        Ok(checks) => checks,
        Err(failed) => {
            println!("{failed}");
            return ExitCode::FAILURE;
        }
    };
    if smoke.is_some() {
        limit_smoke_run();
    }
    let code = match run_app(smoke, shortcut) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Noura stopped: {error}");
            1
        }
    };
    end_process(code);
    ExitCode::from(code)
}

/// Windows can hang unloading a display driver's libraries as a process
/// ends, with its window still listed. Everything is saved by now, so the
/// process ends here and leaves no copy of Noura behind.
#[cfg(windows)]
fn end_process(code: u8) {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    // SAFETY: the call takes this process's own pseudo handle and a number.
    unsafe {
        TerminateProcess(GetCurrentProcess(), u32::from(code));
    }
}

#[cfg(not(windows))]
fn end_process(_code: u8) {}

/// A smoke run whose checks passed: their lines of its report, and the
/// profile its window opens with.
struct SmokeRun {
    checks: String,
    profile: smoke::Profile,
}

impl SmokeRun {
    fn prepare() -> Result<Self, String> {
        let checks = smoke_checks()?;
        let profile = smoke::Profile::new()
            .map_err(|error| format!("{checks}\nTemporary workspace: failed ({error})"))?;
        Ok(Self { checks, profile })
    }
}

/// Where this run keeps its app data: a smoke run in its own profile, and
/// every other run in this account's.
fn app_data(smoke: Option<&smoke::Profile>) -> Option<PathBuf> {
    match smoke {
        Some(profile) => Some(profile.app_data()),
        None => app_core::default_app_data_dir(),
    }
}

/// The smoke run's lines about the code this copy runs in Wasmtime: the
/// plugins it ships, each started once, the plugins it downloads, and the
/// collaboration sandbox. `--plugin-files <folder>` also starts each file
/// in that folder, once it matches the hash this build names. A
/// macOS signature that doesn't let Wasmtime's code run ends the process
/// here. A copy built for tests fails too: it draws the smoke run's window,
/// and would stop at every other launch.
fn smoke_checks() -> Result<String, String> {
    let code = code_checks();
    if app_core::app_data_is_refused() {
        let (Ok(code) | Err(code)) = code;
        return Err(format!("{BUILT_FOR_TESTS}\n{code}"));
    }
    code
}

const BUILT_FOR_TESTS: &str = "Build: failed (the test-hooks feature is on, so Noura refuses this account's app data folder and can't start)";

fn code_checks() -> Result<String, String> {
    let plugins = licenses::shipped_plugins_line()?;
    let mut arguments = std::env::args_os().skip_while(|argument| argument != "--plugin-files");
    let files = arguments.nth(1).map(PathBuf::from);
    let downloads = plugin_files::downloads_line(files.as_deref())
        .map_err(|error| format!("{plugins}\n{error}"))?;
    let plugins = format!("{plugins}\n{downloads}");
    app_core::check_collab_sandbox()
        .map_err(|error| format!("{plugins}\nCollaboration sandbox: failed ({error})"))?;
    Ok(format!("{plugins}\nCollaboration sandbox: runs"))
}

/// Ends a smoke run that draws no window, which would otherwise wait
/// forever and report nothing.
fn limit_smoke_run() {
    const LIMIT: Duration = Duration::from_secs(120);
    std::thread::spawn(|| {
        std::thread::sleep(LIMIT);
        println!("Noura drew no window within {} seconds.", LIMIT.as_secs());
        end_process(1);
        std::process::exit(1);
    });
}

/// The shortcut `noura --toggle-dictation` or `noura --shortcut
/// <plugin>/<shortcut>` runs, as `<plugin>/<shortcut>`. Under Wayland you
/// bind one of these in the desktop's settings in place of a global
/// shortcut.
fn shortcut_argument() -> Result<Option<String>, String> {
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        if argument == "--toggle-dictation" {
            return Ok(Some("dictation/dictation".to_owned()));
        }
        if argument == "--shortcut" {
            let name = arguments.next().unwrap_or_default();
            if !instance::valid_shortcut_name(&name) {
                return Err(
                    "Use --shortcut <plugin>/<shortcut>, as in --shortcut dictation/dictation."
                        .to_owned(),
                );
            }
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// Run the app. `shortcut` is a shortcut to run, as `--toggle-dictation`
/// asks.
fn run_app(smoke: Option<SmokeRun>, shortcut: Option<String>) -> eframe::Result {
    let launched = Instant::now();
    let app_data = app_data(smoke.as_ref().map(|smoke| &smoke.profile));
    let has_app_data = app_data.is_some();
    let app_data = app_data.unwrap_or_else(|| std::env::temp_dir().join("Noura"));
    start_logging(&app_data, smoke.is_some());
    if !has_app_data {
        tracing::warn!("the system has no app data folder; using the temporary folder");
    }
    // A shortcut goes to the running copy, and this launch stops.
    if let Some(name) = &shortcut
        && instance::send_shortcut(&app_data, name)
    {
        return Ok(());
    }
    // A launch while Noura runs brings the running copy forward and stops
    // here, before it opens a workspace or an index.
    let instance: Option<Instance> = match instance::claim(&app_data) {
        Ok(Claim::First(instance)) => {
            if let Some(name) = &shortcut {
                instance.queue_shortcut(name);
            }
            Some(instance)
        }
        Ok(Claim::Running) => return Ok(()),
        Err(error) => {
            tracing::warn!(%error, "couldn't check for a running copy of Noura");
            None
        }
    };
    let saved_size = app_core::saved_window_size(&app_data).map(egui::Vec2::from);
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        #[cfg(target_os = "windows")]
        wgpu_options: graphics::configuration(eframe::wgpu::Backends::from_env()),
        #[cfg(target_os = "macos")]
        wgpu_options: graphics::wgpu_options(),
        viewport: windows::builder_with_size(None, saved_size),
        event_loop_builder: Some(Box::new(configure_event_loop)),
        ..Default::default()
    };
    let checks = smoke.as_ref().map(|smoke| smoke.checks.clone());
    let writes = Arc::new(OnceLock::<PendingWrites>::new());
    let install_at_exit = updates::InstallAtExit::default();
    let closed = eframe::run_native(
        "Noura",
        options,
        Box::new({
            let writes = writes.clone();
            let install_at_exit = install_at_exit.clone();
            move |creation| {
                // Install the system fallback before `theme::install` builds
                // the interface font definitions once at startup.
                if let Some(bytes) = system_symbols_font() {
                    app_ui::fonts::set_fallback(bytes);
                }
                app_ui::theme::install(&creation.egui_ctx);
                register_editor(creation)?;
                // The last workspace starts reopening now, off the UI thread.
                let system = Arc::new(system::DesktopSystem::new(creation.egui_ctx.clone()));
                let mut app = App::launch_with(&app_data, system.clone());
                let _ = writes.set(app.pending_writes().clone());
                app.set_login_item(Arc::new(login::DesktopLoginItem::new()));
                // The sync account keeps this computer's keys and session in
                // credential store items that never leave it, and signs in
                // through the system browser. The same backend runs the open
                // workspace's sync with that account.
                let browser = system.clone();
                let device_system = system.clone();
                let account = Arc::new(
                    app_core::account::live::LiveAccount::start_with_device_name(
                        app_data.clone(),
                        app.device_secrets(),
                        Arc::new(move |url: &str| app_core::System::open_url(&*browser, url)),
                        Arc::new(move || app_core::System::device_name(&*device_system)),
                    ),
                );
                app.set_account_backend(account.clone());
                app.set_share_backend(account.clone());
                app.set_members_backend(account.clone());
                app.set_folder_sync_backend(account);
                if let Some(list) = licenses::bundled_licenses() {
                    app.set_third_party_licenses(list);
                }
                if let Some(plugins) = licenses::bundled_plugins() {
                    if cfg!(debug_assertions) {
                        app.develop_shipped_plugins(plugins);
                    } else {
                        app.set_shipped_plugins(plugins);
                    }
                }
                match plugin_files::downloads() {
                    Ok(downloads) => app.set_plugin_downloads(downloads),
                    Err(error) => tracing::warn!(%error, "this copy can't download plugins"),
                }
                mcp::offer(&mut app);
                let quit = QuitRequest::default();
                let updates = set_up_updates(
                    &mut app,
                    &creation.egui_ctx,
                    launched,
                    install_at_exit,
                    quit.clone(),
                );
                if let Some(instance) = &instance {
                    let ctx = creation.egui_ctx.clone();
                    instance.on_activate(move || ctx.request_repaint_of(egui::ViewportId::ROOT));
                }
                // On Linux the windows have no frame and draw their own
                // buttons, laid out as the desktop says.
                #[cfg(target_os = "linux")]
                let controls = Some(window_controls::watch(creation.egui_ctx.clone()));
                #[cfg(not(target_os = "linux"))]
                let controls = None;
                #[cfg(target_os = "linux")]
                let system_theme = Some(system_theme::watch(creation.egui_ctx.clone()));
                #[cfg(not(target_os = "linux"))]
                let system_theme = None;
                let mut windows = Windows::new(app, instance, || Box::new(SystemFolderPicker))
                    .quitting_on(quit.clone())
                    .checking_spelling_with(spelling::system_spell_checker())
                    .with_window_controls(controls)
                    .with_system_theme(system_theme);
                if let Some(checks) = &checks {
                    windows = windows.smoke_test(smoke_report(checks, &updates));
                }
                windows.install_menu_bar(creation);
                let shared = SharedWindows::new(windows);
                shutdown::install(creation, &shared.handle(), quit, writes.clone());
                Ok(Box::new(shared))
            }
        }),
    );
    tracing::info!("the windows are gone");
    // The windows are gone, so nothing starts a new write. Writes still
    // running finish before the process ends, whichever way Noura quit.
    if let Some(writes) = writes.get()
        && !writes.wait_for_running(QUIT_WAIT)
    {
        tracing::error!("Noura quit while a write was still running");
    }
    install_at_exit.run();
    tracing::info!("Noura is done");
    closed
}

/// Turn on updates from the release feed when this copy can replace
/// itself. Returns why not otherwise. On Windows an update waits in
/// `install_at_exit` until Noura has quit.
fn set_up_updates(
    app: &mut App,
    ctx: &egui::Context,
    launched: Instant,
    install_at_exit: updates::InstallAtExit,
    quit: QuitRequest,
) -> Result<(), String> {
    let version = env!("CARGO_PKG_VERSION");
    let executable = std::env::current_exe().unwrap_or_default();
    let appimage = std::env::var_os("APPIMAGE");
    let available = updates::availability(
        cfg!(debug_assertions),
        std::env::consts::OS,
        &executable,
        appimage.as_deref(),
        app_core::package_family_name().is_some(),
        updates::has_linux_repository(std::path::Path::new("/")),
    );
    if let Err(reason) = available {
        app.disable_updates(version, reason);
        return Err(reason.to_owned());
    }
    // Once the relaunch is arranged, Noura quits as Quit does, and every
    // window comes back in the new version.
    let ctx = ctx.clone();
    let quit = move || quit.ask(&ctx);
    let source = updates::FeedSource::new(
        updates::RELEASE_FEED,
        updates::RELEASE_PUBLIC_KEY,
        version,
        quit,
    )
    .map(|source| {
        if cfg!(windows) {
            source.installing_at_exit(install_at_exit)
        } else {
            source
        }
    });
    match source {
        Ok(source) => {
            app.enable_updates(version, Arc::new(source), launched);
            Ok(())
        }
        Err(error) => {
            tracing::error!(%error, "the update feed is misconfigured");
            let reason = "This copy can't check for updates. Download new versions from noura.app.";
            app.disable_updates(version, reason);
            Err(reason.to_owned())
        }
    }
}

fn smoke_report(checks: &str, updates: &Result<(), String>) -> String {
    let licenses = match licenses::bundled_licenses() {
        None => "missing".to_owned(),
        // The Open Font License travels with Public Sans, which the
        // binary embeds.
        Some(path) if !licenses::carries_font_license(&path) => {
            "missing Public Sans's license".to_owned()
        }
        // The Public Suffix List's license travels with psl, which the
        // binary compiles in.
        Some(path) if !licenses::carries_suffix_list_license(&path) => {
            "missing the Public Suffix List's license".to_owned()
        }
        Some(path) => path.display().to_string(),
    };
    let updates = match updates {
        Ok(()) => "on".to_owned(),
        Err(reason) => format!("off ({reason})"),
    };
    format!(
        "Noura {} drew its first window.\nThird-party licenses: {licenses}\n{checks}\nUpdates: {updates}",
        env!("CARGO_PKG_VERSION")
    )
}
