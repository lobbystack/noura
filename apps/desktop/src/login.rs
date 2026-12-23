//! Open at login through the system's own list: a launch agent on macOS,
//! the Run key on Windows and an XDG autostart entry on Linux, written by
//! `auto-launch`. The Store's package uses its startup task instead, since
//! Windows keeps a package's Run key to itself.

use std::io;

use app_core::LoginItem;
use auto_launch::{AutoLaunch, AutoLaunchBuilder, MacOSLaunchMode};

/// The name the system lists Noura under. The legacy app used the same
/// launch agent name, so the setting carries over.
const NAME: &str = "Noura";

/// The bundle identifier that macOS shows the login item under.
const BUNDLE_ID: &str = "org.noura.desktop";

/// This computer's list of apps that open at login.
pub struct DesktopLoginItem {
    /// `None` when Noura can't name its own program to the system.
    launcher: Option<AutoLaunch>,
}

impl DesktopLoginItem {
    pub fn new() -> Self {
        let launcher = launcher()
            .inspect_err(|error| tracing::warn!(%error, "Open at login is unavailable"))
            .ok();
        Self { launcher }
    }

    fn launcher(&self) -> io::Result<&AutoLaunch> {
        self.launcher.as_ref().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::Unsupported,
                "Noura couldn't name its program",
            )
        })
    }
}

impl LoginItem for DesktopLoginItem {
    fn is_enabled(&self) -> io::Result<bool> {
        #[cfg(windows)]
        if app_core::package_family_name().is_some() {
            return startup_task::is_enabled();
        }
        self.launcher()?.is_enabled().map_err(io_error)
    }

    fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        #[cfg(windows)]
        if app_core::package_family_name().is_some() {
            return startup_task::set_enabled(enabled);
        }
        let launcher = self.launcher()?;
        if enabled {
            launcher.enable()
        } else {
            launcher.disable()
        }
        .map_err(io_error)
    }
}

fn launcher() -> io::Result<AutoLaunch> {
    let program = std::env::current_exe()?;
    let program = program.to_str().ok_or_else(|| {
        io::Error::new(io::ErrorKind::Unsupported, "the program's path isn't UTF-8")
    })?;
    // auto-launch writes the path as it is into a launch agent's XML, the
    // Run key's command line or a desktop entry's Exec line, so a path
    // those would read differently never reaches it.
    if program.contains(['&', '<', '>', '"', '\'', '$', '`']) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "the program's path has characters the login item can't hold",
        ));
    }
    // A command line splits at spaces, so Windows and Linux get the path
    // in quotes. A launch agent keeps it whole as one argument.
    let program = if cfg!(target_os = "macos") {
        program.to_owned()
    } else {
        format!("\"{program}\"")
    };
    AutoLaunchBuilder::new()
        .set_app_name(NAME)
        .set_app_path(&program)
        .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent)
        .set_bundle_identifiers(&[BUNDLE_ID])
        .build()
        .map_err(io_error)
}

/// Keep the kind of an I/O failure, such as a permission error, so the
/// switch can say why.
fn io_error(error: auto_launch::Error) -> io::Error {
    match error {
        auto_launch::Error::Io(error) => error,
        auto_launch::Error::UnsupportedOS => io::Error::new(io::ErrorKind::Unsupported, error),
        other => io::Error::other(other),
    }
}

/// The startup task that packaging/windows/AppxManifest.xml declares.
#[cfg(windows)]
mod startup_task {
    use std::io;

    use windows::ApplicationModel::{StartupTask, StartupTaskState};
    use windows::core::HSTRING;

    const TASK: &str = "NouraAtLogin";

    pub(super) fn is_enabled() -> io::Result<bool> {
        with_task(|task| Ok(is_on(task.State()?)))
    }

    pub(super) fn set_enabled(enabled: bool) -> io::Result<()> {
        if !enabled {
            return with_task(|task| task.Disable());
        }
        // Windows refuses once you turn Noura off in its own Startup apps
        // list, or when your organization does.
        if with_task(|task| Ok(is_on(task.RequestEnableAsync()?.join()?)))? {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Windows keeps Noura's startup task off",
            ))
        }
    }

    fn is_on(state: StartupTaskState) -> bool {
        state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy
    }

    /// Runs `action` on a thread of its own: the window's thread must not
    /// wait for a Windows Runtime call.
    fn with_task<T: Send>(
        action: impl FnOnce(&StartupTask) -> windows::core::Result<T> + Send,
    ) -> io::Result<T> {
        std::thread::scope(|scope| {
            scope
                .spawn(|| action(&StartupTask::GetAsync(&HSTRING::from(TASK))?.join()?))
                .join()
        })
        .map_err(|_| io::Error::other("the startup task's thread stopped"))?
        .map_err(io::Error::other)
    }
}
