//! The operating system services `app-core` uses: the system trash, the
//! file manager, a terminal, the clipboard, the web browser and the apps
//! that open files.

#[cfg(any(target_os = "linux", test))]
use std::ffi::OsString;
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use std::process::{Child, Command};
use std::{io, path::Path};

use app_core::System;
use eframe::egui;

/// This computer's trash, file manager, terminal and browser, and the
/// clipboard of the window that `ctx` draws.
pub struct DesktopSystem {
    ctx: egui::Context,
    /// The window above every app that shows a recording.
    recording: std::sync::Arc<crate::recording_window::RecordingWindow>,
}

impl DesktopSystem {
    pub fn new(ctx: egui::Context) -> Self {
        Self {
            recording: std::sync::Arc::new(crate::recording_window::RecordingWindow::new(
                ctx.clone(),
            )),
            ctx,
        }
    }
}

impl System for DesktopSystem {
    fn has_trash(&self) -> bool {
        true
    }

    fn trash(&self, path: &Path) -> io::Result<()> {
        app_core::move_to_system_trash(path)
    }

    /// Finder and Explorer select the item. On Linux, `app-core` opens
    /// the folder that holds it through [`Self::open_folder`] instead.
    fn reveal(&self, path: &Path) -> io::Result<()> {
        let path = dunce::simplified(path);
        #[cfg(target_os = "linux")]
        if let Some(appdir) = appimage_dir() {
            std::fs::metadata(path)?;
            let target = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or(path);
            if open_with_scrubbed_xdg_open(target.as_os_str(), &appdir)? {
                return Ok(());
            }
        }
        opener::reveal(path).map_err(io::Error::other)
    }

    fn open_folder(&self, folder: &Path) -> io::Result<()> {
        let folder = dunce::simplified(folder);
        #[cfg(target_os = "linux")]
        if let Some(appdir) = appimage_dir() {
            std::fs::metadata(folder)?;
            if open_with_scrubbed_xdg_open(folder.as_os_str(), &appdir)? {
                return Ok(());
            }
        }
        opener::open(folder).map_err(io::Error::other)
    }

    fn open_terminal(&self, folder: &Path) -> io::Result<()> {
        open_terminal(dunce::simplified(folder))
    }

    fn copy_text(&self, text: &str) {
        self.ctx.copy_text(text.to_owned());
    }

    /// eframe puts the image on the clipboard through arboard: as PNG and
    /// TIFF on macOS, a bitmap on Windows, and PNG on X11 and on Wayland
    /// compositors with the data-control protocol.
    fn copy_image(&self, image: &app_core::ClipboardImage) {
        let pixels = eframe::egui::ColorImage::from_rgba_unmultiplied(image.size, &image.rgba);
        self.ctx.copy_image(pixels);
    }

    fn open_url(&self, url: &str) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        if let Some(appdir) = appimage_dir()
            && open_with_scrubbed_xdg_open(std::ffi::OsStr::new(url), &appdir)?
        {
            return Ok(());
        }
        // A new message goes to the mail app, even when `BROWSER` names one.
        if url.starts_with("mailto:") {
            return opener::open(url).map_err(io::Error::other);
        }
        opener::open_browser(url).map_err(io::Error::other)
    }

    fn open_file(&self, path: &Path) -> io::Result<()> {
        let path = dunce::simplified(path);
        #[cfg(target_os = "linux")]
        if let Some(appdir) = appimage_dir() {
            std::fs::metadata(path)?;
            if open_with_scrubbed_xdg_open(path.as_os_str(), &appdir)? {
                return Ok(());
            }
        }
        opener::open(path).map_err(io::Error::other)
    }

    fn home_folder(&self) -> Option<std::path::PathBuf> {
        app_core::user_home()
    }

    fn documents_folder(&self) -> Option<std::path::PathBuf> {
        app_core::user_documents()
    }

    /// The models.dev catalog.
    fn model_list_url(&self) -> Option<String> {
        Some(app_core::MODEL_LIST_URL.to_owned())
    }

    /// This computer's sandbox and the egress proxy, with the toolchains
    /// Noura's signed manifest pins.
    fn commands(&self) -> app_core::CommandHost {
        app_core::CommandHost::system().with_toolchains()
    }

    /// This computer's microphone and system audio, transcribe.cpp, and
    /// the keyboard and clipboard for pastes, the recording indicator
    /// and the default output for its sounds. Noura checks once a second
    /// whether another app turned the microphone on.
    fn speech_devices(&self) -> app_core::SpeechDevices {
        app_core::SpeechDevices {
            engine: std::sync::Arc::new(speech::engine::TranscribeCpp),
            audio: std::sync::Arc::new(speech::audio::SystemAudio),
            paster: std::sync::Arc::new(speech::paste::SystemPaste),
            indicator: self.recording.clone(),
            player: std::sync::Arc::new(speech::sounds::SystemPlayer::default()),
            microphone_watch: Some(std::time::Duration::from_secs(1)),
            notifier: std::sync::Arc::new(crate::notifier::SystemNotifier::default()),
            download_endpoint: speech::download::HUGGING_FACE.to_owned(),
        }
    }
}

/// Open Terminal in `folder`.
#[cfg(target_os = "macos")]
fn open_terminal(folder: &Path) -> io::Result<()> {
    reap(
        Command::new("/usr/bin/open")
            .args(["-a", "Terminal"])
            .arg(folder)
            .spawn()?,
    );
    Ok(())
}

/// Open Windows Terminal in `folder` when it's installed, and PowerShell in
/// a new console window otherwise (owner decision, 2026-10-20).
#[cfg(target_os = "windows")]
fn open_terminal(folder: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    // Windows Terminal starts in its own working folder: `-d .` names it,
    // so the path needs no escaping.
    match Command::new("wt.exe")
        .args(["-d", "."])
        .current_dir(folder)
        .spawn()
    {
        Ok(child) => {
            reap(child);
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            reap(
                Command::new("powershell.exe")
                    .arg("-NoExit")
                    .current_dir(folder)
                    .creation_flags(CREATE_NEW_CONSOLE)
                    .spawn()?,
            );
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// Linux has no terminal Noura can rely on, so `app-core` hides Open in
/// Terminal there.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn open_terminal(_folder: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "no terminal Noura can rely on",
    ))
}

/// Wait for a launcher process off the UI thread, so it doesn't linger as
/// a zombie once it exits.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
fn reap(mut child: Child) {
    let waited = std::thread::Builder::new()
        .name("reap-launcher".into())
        .spawn(move || {
            let _ = child.wait();
        });
    if let Err(error) = waited {
        tracing::debug!(%error, "could not wait for a launcher process");
    }
}

/// AppImage-specific marker variables that should not leak to host apps.
#[cfg(any(target_os = "linux", test))]
const APPIMAGE_MARKER_VARS: &[&str] = &["APPDIR", "APPIMAGE", "OWD", "ARGV0"];

/// Colon-separated path lists that `AppRun` prepends with `$APPDIR/...`.
#[cfg(any(target_os = "linux", test))]
const APPIMAGE_PATH_LIST_VARS: &[&str] = &[
    "LD_LIBRARY_PATH",
    "PATH",
    "XDG_DATA_DIRS",
    "GTK_PATH",
    "GIO_EXTRA_MODULES",
    "QT_PLUGIN_PATH",
    "GCONV_PATH",
    "PERLLIB",
    "PYTHONPATH",
];

/// Single-path variables that `AppRun` may point inside `$APPDIR`.
#[cfg(any(target_os = "linux", test))]
const APPIMAGE_SINGLE_PATH_VARS: &[&str] = &[
    "GSETTINGS_SCHEMA_DIR",
    "GTK_EXE_PREFIX",
    "GTK_IM_MODULE_FILE",
    "GDK_PIXBUF_MODULE_FILE",
    "GIO_MODULE_DIR",
];

/// Returns `true` when `path` is `root` itself or a descendant inside `root`.
#[cfg(any(target_os = "linux", test))]
fn is_inside_appdir(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Strips AppImage runtime variables and `$APPDIR` entries from an
/// environment before launching an external host process such as `xdg-open`.
#[cfg(any(target_os = "linux", test))]
fn scrub_appimage_env<I>(vars: I, appdir: &str) -> Vec<(OsString, OsString)>
where
    I: IntoIterator<Item = (OsString, OsString)>,
{
    let root = appdir.trim_end_matches('/');
    if root.is_empty() {
        return vars.into_iter().collect();
    }

    let mut out = Vec::new();
    for (key, value) in vars {
        let Some(key_str) = key.to_str() else {
            out.push((key, value));
            continue;
        };
        if APPIMAGE_MARKER_VARS.contains(&key_str) {
            continue;
        }
        if APPIMAGE_PATH_LIST_VARS.contains(&key_str) {
            if let Some(text) = value.to_str()
                && text
                    .split(':')
                    .any(|segment| is_inside_appdir(segment, root))
            {
                let kept: Vec<&str> = text
                    .split(':')
                    .filter(|segment| !segment.is_empty() && !is_inside_appdir(segment, root))
                    .collect();
                if kept.is_empty() && key_str != "PATH" {
                    continue;
                }
                out.push((key, OsString::from(kept.join(":"))));
                continue;
            }
            out.push((key, value));
            continue;
        }
        if APPIMAGE_SINGLE_PATH_VARS.contains(&key_str) {
            if let Some(text) = value.to_str()
                && is_inside_appdir(text, root)
            {
                continue;
            }
            out.push((key, value));
            continue;
        }
        if key_str == "LD_PRELOAD" {
            if let Some(text) = value.to_str()
                && text
                    .split(|c: char| c == ':' || c.is_ascii_whitespace())
                    .any(|entry| is_inside_appdir(entry, root))
            {
                let kept: Vec<&str> = text
                    .split(|c: char| c == ':' || c.is_ascii_whitespace())
                    .filter(|entry| !entry.is_empty() && !is_inside_appdir(entry, root))
                    .collect();
                if kept.is_empty() {
                    continue;
                }
                out.push((key, OsString::from(kept.join(" "))));
                continue;
            }
            out.push((key, value));
            continue;
        }
        out.push((key, value));
    }
    out
}

/// Returns the non-empty `APPDIR` when running inside a Linux AppImage.
#[cfg(target_os = "linux")]
fn appimage_dir() -> Option<String> {
    let value = std::env::var_os("APPDIR")?.into_string().ok()?;
    if value.trim_end_matches('/').is_empty() {
        return None;
    }
    Some(value)
}

/// Launches `xdg-open` with an AppImage-scrubbed environment so host browsers
/// and file managers do not inherit bundled libraries. Returns `Ok(false)` if
/// `xdg-open` is not found so the caller can fall back to `opener`.
#[cfg(target_os = "linux")]
fn open_with_scrubbed_xdg_open(target: &std::ffi::OsStr, appdir: &str) -> io::Result<bool> {
    let env = scrub_appimage_env(std::env::vars_os(), appdir);
    match Command::new("xdg-open")
        .arg(target)
        .env_clear()
        .envs(env)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(child) => {
            reap(child);
            Ok(true)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod env_tests {
    use super::*;
    use std::collections::BTreeMap;

    fn scrub(pairs: &[(&str, &str)], appdir: &str) -> BTreeMap<String, String> {
        let input = pairs
            .iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v)));
        scrub_appimage_env(input, appdir)
            .into_iter()
            .map(|(k, v)| (k.into_string().unwrap(), v.into_string().unwrap()))
            .collect()
    }

    #[test]
    fn removes_appimage_marker_variables() {
        let out = scrub(
            &[
                ("APPDIR", "/tmp/.mount_Noura"),
                ("APPIMAGE", "/home/ada/Noura.AppImage"),
                ("OWD", "/home/ada"),
                ("ARGV0", "./Noura.AppImage"),
                ("HOME", "/home/ada"),
            ],
            "/tmp/.mount_Noura",
        );

        assert!(!out.contains_key("APPDIR"));
        assert!(!out.contains_key("APPIMAGE"));
        assert!(!out.contains_key("OWD"));
        assert!(!out.contains_key("ARGV0"));
        assert_eq!(out.get("HOME").map(String::as_str), Some("/home/ada"));
    }

    #[test]
    fn scrubs_ld_library_path_and_drops_when_empty() {
        let kept = scrub(
            &[(
                "LD_LIBRARY_PATH",
                "/tmp/.mount_Noura/usr/lib:/usr/local/lib",
            )],
            "/tmp/.mount_Noura",
        );
        assert_eq!(
            kept.get("LD_LIBRARY_PATH").map(String::as_str),
            Some("/usr/local/lib")
        );

        let dropped = scrub(
            &[("LD_LIBRARY_PATH", "/tmp/.mount_Noura/usr/lib")],
            "/tmp/.mount_Noura/",
        );
        assert!(!dropped.contains_key("LD_LIBRARY_PATH"));

        let trailing_colon = scrub(
            &[("LD_LIBRARY_PATH", "/tmp/.mount_Noura/usr/lib:")],
            "/tmp/.mount_Noura",
        );
        assert!(!trailing_colon.contains_key("LD_LIBRARY_PATH"));
    }

    #[test]
    fn strips_appdir_segments_from_all_path_list_variables() {
        let appdir = "/tmp/.mount_Noura";
        let out = scrub(
            &[
                ("PATH", "/tmp/.mount_Noura/usr/bin:/usr/bin:/bin"),
                (
                    "XDG_DATA_DIRS",
                    "/tmp/.mount_Noura/usr/share:/usr/local/share:/usr/share",
                ),
                (
                    "GTK_PATH",
                    "/tmp/.mount_Noura/usr/lib/gtk-3.0:/usr/lib/gtk-3.0",
                ),
                (
                    "GIO_EXTRA_MODULES",
                    "/tmp/.mount_Noura/usr/lib/gio/modules:/usr/lib64/gio/modules",
                ),
                (
                    "QT_PLUGIN_PATH",
                    "/tmp/.mount_Noura/usr/plugins:/usr/lib64/qt5/plugins",
                ),
                (
                    "GCONV_PATH",
                    "/tmp/.mount_Noura/usr/lib/gconv:/usr/lib64/gconv",
                ),
                (
                    "PERLLIB",
                    "/tmp/.mount_Noura/usr/share/perl5:/usr/share/perl5",
                ),
                (
                    "PYTHONPATH",
                    "/tmp/.mount_Noura/usr/lib/python3:/usr/lib/python3",
                ),
            ],
            appdir,
        );

        assert_eq!(out.get("PATH").map(String::as_str), Some("/usr/bin:/bin"));
        assert_eq!(
            out.get("XDG_DATA_DIRS").map(String::as_str),
            Some("/usr/local/share:/usr/share")
        );
        assert_eq!(
            out.get("GTK_PATH").map(String::as_str),
            Some("/usr/lib/gtk-3.0")
        );
        assert_eq!(
            out.get("GIO_EXTRA_MODULES").map(String::as_str),
            Some("/usr/lib64/gio/modules")
        );
        assert_eq!(
            out.get("QT_PLUGIN_PATH").map(String::as_str),
            Some("/usr/lib64/qt5/plugins")
        );
        assert_eq!(
            out.get("GCONV_PATH").map(String::as_str),
            Some("/usr/lib64/gconv")
        );
        assert_eq!(
            out.get("PERLLIB").map(String::as_str),
            Some("/usr/share/perl5")
        );
        assert_eq!(
            out.get("PYTHONPATH").map(String::as_str),
            Some("/usr/lib/python3")
        );
    }

    #[test]
    fn removes_single_path_vars_and_ld_preload_inside_appdir_only() {
        let appdir = "/tmp/.mount_Noura";
        let out = scrub(
            &[
                ("GIO_MODULE_DIR", "/tmp/.mount_Noura/usr/lib/gio/modules"),
                (
                    "GSETTINGS_SCHEMA_DIR",
                    "/tmp/.mount_Noura/usr/share/glib-2.0/schemas",
                ),
                ("GTK_EXE_PREFIX", "/tmp/.mount_Noura/usr"),
                ("GTK_IM_MODULE_FILE", "/usr/lib64/gtk-3.0/immodules.cache"),
                (
                    "GDK_PIXBUF_MODULE_FILE",
                    "/tmp/.mount_Noura/usr/lib/loaders.cache",
                ),
                (
                    "LD_PRELOAD",
                    "/tmp/.mount_Noura/usr/lib/libfoo.so /usr/lib64/libhost.so",
                ),
            ],
            appdir,
        );

        assert!(!out.contains_key("GIO_MODULE_DIR"));
        assert!(!out.contains_key("GSETTINGS_SCHEMA_DIR"));
        assert!(!out.contains_key("GTK_EXE_PREFIX"));
        assert!(!out.contains_key("GDK_PIXBUF_MODULE_FILE"));
        assert_eq!(
            out.get("GTK_IM_MODULE_FILE").map(String::as_str),
            Some("/usr/lib64/gtk-3.0/immodules.cache")
        );
        assert_eq!(
            out.get("LD_PRELOAD").map(String::as_str),
            Some("/usr/lib64/libhost.so")
        );

        let dropped_preload = scrub(
            &[("LD_PRELOAD", "/tmp/.mount_Noura/usr/lib/libfoo.so")],
            appdir,
        );
        assert!(!dropped_preload.contains_key("LD_PRELOAD"));
    }

    #[test]
    fn does_not_strip_sibling_prefix_paths() {
        let out = scrub(
            &[
                (
                    "LD_LIBRARY_PATH",
                    "/tmp/.mount_Noura2/lib:/tmp/.mount_Noura/usr/lib",
                ),
                ("GIO_MODULE_DIR", "/tmp/.mount_Noura2/gio"),
                ("LD_PRELOAD", "/tmp/.mount_Noura2/libfoo.so"),
            ],
            "/tmp/.mount_Noura",
        );

        assert_eq!(
            out.get("LD_LIBRARY_PATH").map(String::as_str),
            Some("/tmp/.mount_Noura2/lib")
        );
        assert_eq!(
            out.get("GIO_MODULE_DIR").map(String::as_str),
            Some("/tmp/.mount_Noura2/gio")
        );
        assert_eq!(
            out.get("LD_PRELOAD").map(String::as_str),
            Some("/tmp/.mount_Noura2/libfoo.so")
        );
    }
}

// Only macOS runs these: `open` fails on a missing path without showing a
// window, while Explorer and xdg-open might.
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn a_missing_item_reports_an_error_instead_of_success() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("Plan.md");
        let system = DesktopSystem::new(egui::Context::default());

        assert!(system.reveal(&missing).is_err());
        assert!(system.open_folder(&missing).is_err());
        assert!(system.open_file(&missing).is_err());
    }
}
