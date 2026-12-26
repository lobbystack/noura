//! The desktop's light or dark setting on Linux, which Noura follows while
//! its appearance is Match system. winit reports none there, under X11 or
//! Wayland, so this reads `color-scheme` from the XDG Settings portal and
//! hears of its changes. A desktop without the portal, or without the
//! setting, gets the dark theme.

use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use ashpd::desktop::settings::{ColorScheme, Settings};
use eframe::egui::{Context, Theme};
use futures::StreamExt;

/// How long the first window waits for the portal, so it doesn't open in
/// the wrong theme.
const PATIENCE: Duration = Duration::from_millis(500);

/// The portal's first answer, on its way.
pub struct FirstTheme {
    answered: mpsc::Receiver<()>,
    until: Instant,
}

impl FirstTheme {
    /// Wait until the theme is known, or for as long as the first window can.
    pub fn wait(self) {
        let _ = self
            .answered
            .recv_timeout(self.until.saturating_duration_since(Instant::now()));
    }
}

/// Keep `ctx` in the desktop's theme, on a thread of its own.
pub fn follow(ctx: Context) -> FirstTheme {
    let (first, answered) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("noura-system-theme".into())
        .spawn(move || listen(&ctx, first));
    if let Err(error) = spawned {
        tracing::warn!(%error, "the system theme's thread didn't start");
    }
    FirstTheme {
        answered,
        until: Instant::now() + PATIENCE,
    }
}

fn listen(ctx: &Context, first: mpsc::Sender<()>) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::warn!(%error, "the system theme's runtime didn't start");
            return;
        }
    };
    let followed = runtime.block_on(async { keep_up(ctx, first, Settings::new().await?).await });
    if let Err(error) = followed {
        tracing::info!(%error, "Noura can't follow the system theme");
    }
}

/// Apply the setting that `settings` has, tell `first`, and then apply each
/// change.
async fn keep_up(ctx: &Context, first: mpsc::Sender<()>, settings: Settings) -> ashpd::Result<()> {
    // Hear of the changes first, so none falls between.
    let changes = settings.receive_color_scheme_changed().await;
    match settings.color_scheme().await {
        Ok(scheme) => apply(ctx, theme_of(scheme)),
        Err(error) => tracing::info!(%error, "the settings portal has no color scheme"),
    }
    let _ = first.send(());
    let changes = changes?;
    futures::pin_mut!(changes);
    while let Some(scheme) = changes.next().await {
        apply(ctx, theme_of(scheme));
    }
    Ok(())
}

/// GNOME's Light style reports no preference, so that is light too.
fn theme_of(scheme: ColorScheme) -> Theme {
    match scheme {
        ColorScheme::PreferDark => Theme::Dark,
        ColorScheme::PreferLight | ColorScheme::NoPreference => Theme::Light,
    }
}

/// Make `theme` the one Match system shows, in every window.
fn apply(ctx: &Context, theme: Theme) {
    ctx.options_mut(|options| options.fallback_theme = theme);
    let windows: Vec<_> = ctx.input(|input| input.raw.viewports.keys().copied().collect());
    for window in windows {
        ctx.request_repaint_of(window);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use eframe::egui::ThemePreference;
    use zbus::{Connection, MessageStream, OwnedVariant, Variant, connection, message};

    use super::*;

    const PORTAL: &str = "/org/freedesktop/portal/desktop";
    const SETTINGS: &str = "org.freedesktop.portal.Settings";
    const SCHEME: (&str, &str) = ("org.freedesktop.appearance", "color-scheme");

    /// A stand-in for the desktop's settings portal, and Noura's connection
    /// to it, with no bus between them. It has `scheme`, if any.
    async fn portal(scheme: Option<u32>) -> (Connection, Connection) {
        let (ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        let guid = zbus::Guid::generate();
        let server = connection::Builder::unix_stream(theirs)
            .server(guid)
            .p2p()
            .build();
        let client = connection::Builder::unix_stream(ours).p2p().build();
        let (server, client) = futures::join!(server, client);
        let (server, client) = (server.unwrap(), client.unwrap());
        let mut calls = MessageStream::from(&server);
        let answering = server.clone();
        tokio::spawn(async move {
            while let Some(Ok(call)) = calls.next().await {
                let header = call.header();
                if header.message_type() != message::Type::MethodCall {
                    continue;
                }
                match (header.member().map(|name| name.as_str()), scheme) {
                    (Some("Get"), _) => {
                        answering
                            .reply(&header, &Variant::from(2_u32))
                            .await
                            .unwrap();
                    }
                    (Some("GetAll"), _) => {
                        let properties = HashMap::from([("version", Variant::from(2_u32))]);
                        answering.reply(&header, &properties).await.unwrap();
                    }
                    (Some("Read"), Some(scheme)) => {
                        let asked: (String, String) = call.body().deserialize().unwrap();
                        assert_eq!((asked.0.as_str(), asked.1.as_str()), SCHEME);
                        // Read wraps its value twice.
                        let value = Variant::Variant(Box::new(Variant::from(scheme)));
                        answering.reply(&header, &value).await.unwrap();
                    }
                    _ => {
                        let error = "org.freedesktop.portal.Error.NotFound";
                        answering
                            .reply_error(&header, error, &"no such setting")
                            .await
                            .unwrap();
                    }
                }
            }
        });
        (server, client)
    }

    /// The desktop's setting changes to `scheme`.
    async fn change(portal: &Connection, (namespace, key): (&str, &str), scheme: u32) {
        let value = OwnedVariant::from(scheme);
        portal
            .emit_signal(
                None::<&str>,
                PORTAL,
                SETTINGS,
                "SettingChanged",
                &(namespace, key, value),
            )
            .await
            .unwrap();
    }

    async fn shows(ctx: &Context, theme: Theme) {
        for _ in 0..500 {
            if ctx.theme() == theme {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("Noura never turned {theme:?}");
    }

    fn matching_the_system() -> Context {
        let ctx = Context::default();
        ctx.set_theme(ThemePreference::System);
        assert_eq!(ctx.theme(), Theme::Dark);
        ctx
    }

    #[tokio::test]
    async fn match_system_follows_the_desktop_as_it_changes() {
        let ctx = matching_the_system();
        let (portal, noura) = portal(Some(2)).await;
        let (first, answered) = mpsc::channel();
        let settings = Settings::with_connection(noura).await.unwrap();
        let followed = ctx.clone();
        tokio::spawn(async move { keep_up(&followed, first, settings).await });
        shows(&ctx, Theme::Light).await;
        while answered.try_recv().is_err() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        change(&portal, SCHEME, 1).await;
        shows(&ctx, Theme::Dark).await;
        // Another setting isn't the theme.
        change(&portal, (SCHEME.0, "contrast"), 2).await;
        // GNOME's Light style.
        change(&portal, SCHEME, 0).await;
        shows(&ctx, Theme::Light).await;
        // Your own choice wins.
        ctx.set_theme(Theme::Light);
        change(&portal, SCHEME, 1).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(ctx.theme(), Theme::Light);
        ctx.set_theme(ThemePreference::System);
        shows(&ctx, Theme::Dark).await;
    }

    #[tokio::test]
    async fn a_portal_without_the_setting_holds_up_no_window() {
        let ctx = matching_the_system();
        let (portal, noura) = portal(None).await;
        let (first, answered) = mpsc::channel();
        let settings = Settings::with_connection(noura).await.unwrap();
        let followed = ctx.clone();
        tokio::spawn(async move { keep_up(&followed, first, settings).await });
        while answered.try_recv().is_err() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(ctx.theme(), Theme::Dark);
        // It gets one later.
        change(&portal, SCHEME, 2).await;
        shows(&ctx, Theme::Light).await;
    }
}
