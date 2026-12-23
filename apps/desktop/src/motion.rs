//! The computer's setting for less motion, which Noura's animations
//! follow: Reduce motion on macOS, Animation effects on Windows, and the
//! XDG Settings portal's `reduced-motion` on Linux.

use std::time::{Duration, Instant};

use eframe::egui::{Context, Style};

/// How often Noura looks at the setting, while it draws.
const EVERY: Duration = Duration::from_secs(1);

/// Follows the setting as you change it.
#[derive(Default)]
pub struct Motion {
    due: Option<Instant>,
    reduced: bool,
    #[cfg(target_os = "linux")]
    portal: linux::Portal,
}

impl Motion {
    /// Turn `ctx`'s animations off or on when the setting changed.
    pub fn follow(&mut self, ctx: &Context) {
        let now = Instant::now();
        if self.due.is_some_and(|due| now < due) {
            return;
        }
        self.due = Some(now + EVERY);
        #[cfg(target_os = "linux")]
        let reduced = self.portal.reduced(ctx);
        #[cfg(not(target_os = "linux"))]
        let reduced = reduced();
        if reduced != self.reduced {
            self.reduced = reduced;
            apply(ctx, reduced);
        }
    }
}

/// An `animation_time` of 0 is how egui and Noura's widgets know to keep
/// still.
fn apply(ctx: &Context, reduced: bool) {
    let seconds = if reduced {
        0.0
    } else {
        Style::default().animation_time
    };
    ctx.all_styles_mut(|style| style.animation_time = seconds);
}

#[cfg(target_os = "macos")]
fn reduced() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(target_os = "windows")]
fn reduced() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut animates: windows_sys::core::BOOL = 1;
    // SAFETY: this action writes one BOOL to the pointer.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            std::ptr::from_mut(&mut animates).cast(),
            0,
        )
    };
    read != 0 && animates == 0
}

/// Give `keep` the setting that `first` reads, then each of its `changes`.
/// The first read can fail while the desktop still starts, and the changes
/// come all the same.
#[cfg(any(target_os = "linux", test))]
async fn follow<T, E, C>(
    first: impl Future<Output = Result<T, E>>,
    changes: impl Future<Output = Result<C, E>>,
    mut keep: impl FnMut(T),
) -> Result<(), E>
where
    C: futures::Stream<Item = T>,
    E: std::fmt::Display,
{
    use futures::StreamExt;

    match first.await {
        Ok(setting) => keep(setting),
        Err(error) => tracing::info!(%error, "the reduced motion setting's first read failed"),
    }
    let changes = changes.await?;
    futures::pin_mut!(changes);
    while let Some(setting) = changes.next().await {
        keep(setting);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
mod linux {
    use std::sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    };

    use ashpd::desktop::settings::{ReducedMotion, Settings};
    use eframe::egui::{Context, ViewportId};

    /// The portal's answer, which a thread of its own keeps up to date.
    #[derive(Default)]
    pub struct Portal(OnceLock<Arc<AtomicBool>>);

    impl Portal {
        pub fn reduced(&self, ctx: &Context) -> bool {
            let reduced = self.0.get_or_init(|| {
                let reduced = Arc::new(AtomicBool::new(false));
                let (kept, ctx) = (reduced.clone(), ctx.clone());
                let spawned = std::thread::Builder::new()
                    .name("noura-reduced-motion".into())
                    .spawn(move || listen(&kept, &ctx));
                if let Err(error) = spawned {
                    tracing::warn!(%error, "the reduced motion setting's thread didn't start");
                }
                reduced
            });
            reduced.load(Ordering::Relaxed)
        }
    }

    fn listen(reduced: &AtomicBool, ctx: &Context) {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                tracing::warn!(%error, "the reduced motion setting's runtime didn't start");
                return;
            }
        };
        let keep = |setting: ReducedMotion| {
            let setting = matches!(setting, ReducedMotion::ReducedMotion);
            reduced.store(setting, Ordering::Relaxed);
            ctx.request_repaint_of(ViewportId::ROOT);
        };
        let followed: ashpd::Result<()> = runtime.block_on(async {
            let settings = Settings::new().await?;
            super::follow(
                settings.reduced_motion(),
                settings.receive_reduced_motion_changed(),
                keep,
            )
            .await
        });
        if let Err(error) = followed {
            tracing::info!(%error, "Noura can't follow the reduced motion setting");
        }
    }
}

#[cfg(test)]
mod tests {
    use app_ui::theme::prefers_reduced_motion;

    use super::*;

    #[test]
    fn less_motion_keeps_noura_still_until_it_is_off_again() {
        let ctx = Context::default();
        assert!(!prefers_reduced_motion(&ctx));
        apply(&ctx, true);
        assert!(prefers_reduced_motion(&ctx));
        apply(&ctx, false);
        assert!(!prefers_reduced_motion(&ctx));
        // Reading this computer's setting works.
        Motion::default().follow(&ctx);
    }

    #[test]
    fn a_first_read_that_fails_leaves_the_changes_to_follow() {
        use std::future::ready;

        let changes = || ready(Ok(futures::stream::iter([true, false])));
        let mut kept = Vec::new();
        let read = follow(ready(Ok::<_, String>(false)), changes(), |setting| {
            kept.push(setting);
        });
        assert_eq!(futures::executor::block_on(read), Ok(()));
        assert_eq!(kept, [false, true, false]);
        kept.clear();
        let failed = ready(Err("the portal is still starting".to_owned()));
        let read = follow(failed, changes(), |setting| kept.push(setting));
        assert_eq!(futures::executor::block_on(read), Ok(()));
        assert_eq!(kept, [true, false]);
    }
}
