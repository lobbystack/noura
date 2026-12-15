//! The count on Noura's icon: how many things wait for you in Waiting for
//! you, on the Dock icon on macOS, as an overlay on the taskbar button on
//! Windows, and in the launcher where a Linux desktop offers one (the
//! Unity launcher API, which GNOME's Dash to Dock and KDE's task manager
//! follow). At zero it clears.
//!
//! [`Badge`] decides what changes and calls the platform only then; the
//! platform's part sits behind [`BadgeSink`], so tests fake it.

/// What shows a count on Noura's icon.
pub trait BadgeSink {
    /// Show `count`, or clear the badge at zero.
    fn show(&mut self, count: u32);
}

/// The badge as it shows now, and what draws it.
pub struct Badge<S: BadgeSink> {
    sink: S,
    shown: Option<u32>,
}

impl<S: BadgeSink> Badge<S> {
    pub fn new(sink: S) -> Self {
        Self { sink, shown: None }
    }

    /// Show `count` things waiting, calling the platform only when it
    /// changed.
    pub fn follow(&mut self, count: usize) {
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        if self.shown != Some(count) {
            self.sink.show(count);
            self.shown = Some(count);
        }
    }
}

/// The badge's text: none at zero, the count up to 99, then `99+`. The
/// Dock and the taskbar draw it; a Linux launcher takes the count itself.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
pub fn label(count: u32) -> Option<String> {
    match count {
        0 => None,
        1..=99 => Some(count.to_string()),
        _ => Some("99+".to_owned()),
    }
}

/// This computer's badge.
#[derive(Default)]
pub struct SystemBadge;

impl BadgeSink for SystemBadge {
    fn show(&mut self, count: u32) {
        platform::show(count);
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSString;

    /// The Dock tile's badge label. AppKit takes it on the main thread
    /// only, where the windows' logic runs.
    pub(super) fn show(count: u32) {
        let Some(main) = MainThreadMarker::new() else {
            tracing::debug!("the Dock badge changes only on the main thread");
            return;
        };
        let label = super::label(count).map(|label| NSString::from_str(&label));
        NSApplication::sharedApplication(main)
            .dockTile()
            .setBadgeLabel(label.as_deref());
    }
}

#[cfg(target_os = "linux")]
mod platform {
    /// The launcher's count, through the D-Bus thread.
    pub(super) fn show(count: u32) {
        crate::linux_portal::Portal::get().badge(count);
    }
}

#[cfg(target_os = "windows")]
mod platform {
    /// The taskbar button's overlay, through the windows' thread.
    pub(super) fn show(count: u32) {
        crate::windows_badge::show(count);
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
mod platform {
    pub(super) fn show(_count: u32) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake(Vec<u32>);

    impl BadgeSink for &mut Fake {
        fn show(&mut self, count: u32) {
            self.0.push(count);
        }
    }

    #[test]
    fn the_badge_follows_the_count_and_clears_at_zero() {
        let mut fake = Fake::default();
        {
            let mut badge = Badge::new(&mut fake);
            badge.follow(0);
            badge.follow(3);
            badge.follow(3);
            badge.follow(1);
            badge.follow(0);
        }
        // Each change calls the platform once; the same count, never.
        assert_eq!(fake.0, [0, 3, 1, 0]);
        assert_eq!(label(0), None);
        assert_eq!(label(3).as_deref(), Some("3"));
        assert_eq!(label(250).as_deref(), Some("99+"));
    }
}
