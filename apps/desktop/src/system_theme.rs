//! The desktop's light or dark appearance on Linux, where winit reports
//! none from the event loop and sends no theme-changed events. The setting
//! comes from the XDG Settings portal, which sandboxed and unsandboxed apps
//! both reach, or else from `gsettings`, and follows later changes live.

use std::{
    future::Future,
    io::Read,
    process::{Command, Stdio},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

use ashpd::desktop::settings::{ColorScheme, Settings};
use eframe::egui::{Context, Theme, ViewportId, mutex::Mutex};
use futures::StreamExt;

const INTERFACE_SCHEMA: &str = "org.gnome.desktop.interface";
const COLOR_SCHEME_KEY: &str = "color-scheme";
const GTK_THEME_KEY: &str = "gtk-theme";

/// How long the first window waits for the initial theme read before opening.
const PORTAL_PATIENCE: Duration = Duration::from_millis(500);
/// How long each `gsettings` fallback call may run before it is killed.
const GSETTINGS_TIMEOUT: Duration = Duration::from_millis(500);
const GSETTINGS_POLL: Duration = Duration::from_millis(10);

/// Map the portal's color scheme to an egui theme. GNOME and Ubuntu report
/// `NoPreference` (0) for the default light appearance and `PreferDark` (1)
/// for dark mode.
pub fn from_color_scheme(scheme: ColorScheme) -> Theme {
    match scheme {
        ColorScheme::PreferDark => Theme::Dark,
        ColorScheme::PreferLight | ColorScheme::NoPreference => Theme::Light,
    }
}

/// Parse `gsettings get org.gnome.desktop.interface color-scheme`, using
/// `gtk-theme` as a hint when `color-scheme` is `'default'`.
pub fn parse_gsettings(color_scheme: &str, gtk_theme: Option<&str>) -> Option<Theme> {
    match color_scheme.trim().trim_matches('\'') {
        "prefer-dark" => Some(Theme::Dark),
        "prefer-light" => Some(Theme::Light),
        "default" => {
            let dark = gtk_theme
                .map(|theme| theme.trim().trim_matches('\''))
                .is_some_and(|theme| {
                    theme
                        .as_bytes()
                        .last_chunk::<5>()
                        .is_some_and(|tail| tail.eq_ignore_ascii_case(b"-dark"))
                });
            Some(if dark { Theme::Dark } else { Theme::Light })
        }
        _ => None,
    }
}

/// Read the system appearance now, kept up to date as it changes; `ctx`
/// redraws the root viewport when it does.
pub fn watch(ctx: Context) -> Arc<Mutex<Option<Theme>>> {
    let shared = Arc::new(Mutex::new(None));
    let (first, answered) = mpsc::channel();
    let kept = shared.clone();
    let spawned = std::thread::Builder::new()
        .name("noura-system-theme".into())
        .spawn(move || listen(first, kept, ctx));
    if let Err(error) = spawned {
        tracing::warn!(%error, "the system theme's thread didn't start");
    }
    let initial = answered.recv_timeout(PORTAL_PATIENCE).ok().flatten();
    if let Some(theme) = initial {
        let mut guard = shared.lock();
        if guard.is_none() {
            *guard = Some(theme);
        }
    } else {
        tracing::info!("no system theme from portal or gsettings yet; using egui's fallback");
    }
    shared
}

/// Give `on_first` the result of `first`, then pass each item yielded by
/// `changes` to `on_change`. A failed first read still subscribes to later
/// changes.
async fn follow<T, E, C>(
    first: impl Future<Output = Result<T, E>>,
    changes: impl Future<Output = Result<C, E>>,
    mut on_first: impl FnMut(Option<T>),
    mut on_change: impl FnMut(T),
) -> Result<(), E>
where
    C: futures::Stream<Item = T>,
    E: std::fmt::Display,
{
    match first.await {
        Ok(value) => on_first(Some(value)),
        Err(error) => {
            tracing::info!(%error, "the system theme's first read failed");
            on_first(None);
        }
    }
    let changes = changes.await?;
    futures::pin_mut!(changes);
    while let Some(value) = changes.next().await {
        on_change(value);
    }
    Ok(())
}

fn apply_theme(shared: &Mutex<Option<Theme>>, ctx: &Context, theme: Theme) {
    let changed = {
        let mut guard = shared.lock();
        if *guard == Some(theme) {
            false
        } else {
            *guard = Some(theme);
            true
        }
    };
    if changed {
        ctx.request_repaint_of(ViewportId::ROOT);
    }
}

/// Read the color scheme from the portal (falling back to `gsettings` on
/// this background thread), hand the first answer to `first`, then keep
/// `shared` up to date.
fn listen(first: mpsc::Sender<Option<Theme>>, shared: Arc<Mutex<Option<Theme>>>, ctx: Context) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::warn!(%error, "the system theme's runtime didn't start");
            let theme = from_gsettings();
            if let Some(theme) = theme {
                apply_theme(&shared, &ctx, theme);
            }
            let _ = first.send(theme);
            return;
        }
    };
    let followed: ashpd::Result<()> = runtime.block_on(async move {
        let settings = match Settings::new().await {
            Ok(settings) => settings,
            Err(error) => {
                tracing::info!(%error, "no settings portal for the system theme");
                let theme = from_gsettings();
                if let Some(theme) = theme {
                    apply_theme(&shared, &ctx, theme);
                }
                let _ = first.send(theme);
                return Ok(());
            }
        };
        follow(
            settings.color_scheme(),
            settings.receive_color_scheme_changed(),
            |scheme| {
                let theme = scheme.map(from_color_scheme).or_else(from_gsettings);
                if let Some(theme) = theme {
                    apply_theme(&shared, &ctx, theme);
                }
                let _ = first.send(theme);
            },
            |scheme| apply_theme(&shared, &ctx, from_color_scheme(scheme)),
        )
        .await
    });
    if let Err(error) = followed {
        tracing::info!(%error, "Noura can't follow the system theme");
    }
}

fn run_with_timeout(command: &mut Command, timeout: Duration) -> Option<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                let mut stdout = String::new();
                child.stdout.take()?.read_to_string(&mut stdout).ok()?;
                return Some(stdout);
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(GSETTINGS_POLL);
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn gsettings_get(key: &str) -> Option<String> {
    run_with_timeout(
        Command::new("gsettings").args(["get", INTERFACE_SCHEMA, key]),
        GSETTINGS_TIMEOUT,
    )
}

fn from_gsettings() -> Option<Theme> {
    let color_scheme = gsettings_get(COLOR_SCHEME_KEY)?;
    let gtk_theme = if color_scheme.trim().trim_matches('\'') == "default" {
        gsettings_get(GTK_THEME_KEY)
    } else {
        None
    };
    parse_gsettings(&color_scheme, gtk_theme.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_scheme_maps_dark_light_and_gnome_default() {
        assert_eq!(from_color_scheme(ColorScheme::PreferDark), Theme::Dark);
        assert_eq!(from_color_scheme(ColorScheme::PreferLight), Theme::Light);
        assert_eq!(from_color_scheme(ColorScheme::NoPreference), Theme::Light);
    }

    #[test]
    fn gsettings_parses_color_scheme_and_dark_gtk_theme() {
        assert_eq!(parse_gsettings("'prefer-dark'\n", None), Some(Theme::Dark));
        assert_eq!(
            parse_gsettings("'prefer-light'\n", None),
            Some(Theme::Light)
        );
        assert_eq!(parse_gsettings("'default'\n", None), Some(Theme::Light));
        assert_eq!(
            parse_gsettings("'default'\n", Some("'Yaru'\n")),
            Some(Theme::Light)
        );
        assert_eq!(
            parse_gsettings("'default'\n", Some("'Adwaita-dark'\n")),
            Some(Theme::Dark)
        );
        assert_eq!(
            parse_gsettings("'default'\n", Some("'Breeze-Dark'\n")),
            Some(Theme::Dark)
        );
        // Multi-byte UTF-8 theme names must not panic when checking the suffix.
        assert_eq!(
            parse_gsettings("'default'\n", Some("'🌙dark'\n")),
            Some(Theme::Light)
        );
        assert_eq!(
            parse_gsettings("'default'\n", Some("'日本語-Dark'\n")),
            Some(Theme::Dark)
        );
        assert_eq!(
            parse_gsettings("'default'\n", Some("'Café'\n")),
            Some(Theme::Light)
        );
        assert_eq!(parse_gsettings("'unknown'", None), None);
        assert_eq!(parse_gsettings("", None), None);
    }

    #[test]
    fn run_with_timeout_kills_a_hanging_command() {
        let mut cmd = Command::new("sleep");
        cmd.arg("10");
        let start = Instant::now();
        assert_eq!(run_with_timeout(&mut cmd, Duration::from_millis(60)), None);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn a_first_read_that_fails_leaves_the_changes_to_follow() {
        use std::future::ready;

        let changes = || ready(Ok(futures::stream::iter([true, false])));
        let mut first_seen = None;
        let mut kept = Vec::new();
        let read = follow(
            ready(Ok::<_, String>(false)),
            changes(),
            |value| first_seen = value,
            |value| kept.push(value),
        );
        assert_eq!(futures::executor::block_on(read), Ok(()));
        assert_eq!(first_seen, Some(false));
        assert_eq!(kept, [true, false]);

        first_seen = Some(true);
        kept.clear();
        let failed = ready(Err("the portal is still starting".to_owned()));
        let read = follow(
            failed,
            changes(),
            |value| first_seen = value,
            |value| kept.push(value),
        );
        assert_eq!(futures::executor::block_on(read), Ok(()));
        assert_eq!(first_seen, None);
        assert_eq!(kept, [true, false]);
    }
}
