//! Bare modifier-only global shortcut monitoring with chord cancellation.
//!
//! `global-hotkey` only accepts shortcuts with a non-modifier trigger key.
//! On macOS, a bare modifier (Option `⌥` by default for Dictation) is watched
//! via `NSEvent` global and local monitors for `FlagsChanged` and `KeyDown`.
//! If another modifier or any non-modifier key goes down while the target
//! modifier is held (for example `⌥+e` to type `é`, `⌥+Space`, `⌥+Left`),
//! [`ModifierState`] immediately emits [`ModifierEvent::Cancel`] and
//! suppresses the release until every modifier has come back up.

/// A bare modifier key supported as a standalone global shortcut.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierKey {
    Ctrl,
    Alt,
    Shift,
    Cmd,
}

impl ModifierKey {
    /// Parse a canonical manifest key name (`"Ctrl"`, `"Alt"`, `"Shift"`, `"Cmd"`).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn from_keys(keys: &str) -> Option<Self> {
        match keys {
            "Ctrl" => Some(Self::Ctrl),
            "Alt" => Some(Self::Alt),
            "Shift" => Some(Self::Shift),
            "Cmd" => Some(Self::Cmd),
            _ => None,
        }
    }
}

/// The four modifier keys watched for clean bare-modifier presses and chords.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModFlags {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub cmd: bool,
}

impl ModFlags {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn count(self) -> usize {
        usize::from(self.ctrl)
            + usize::from(self.alt)
            + usize::from(self.shift)
            + usize::from(self.cmd)
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn matches(self, key: ModifierKey) -> bool {
        self.count() == 1
            && match key {
                ModifierKey::Ctrl => self.ctrl,
                ModifierKey::Alt => self.alt,
                ModifierKey::Shift => self.shift,
                ModifierKey::Cmd => self.cmd,
            }
    }
}

/// A transition emitted by [`ModifierState`].
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierEvent {
    Press,
    Release,
    Cancel,
}

/// Tracks active bare-modifier bindings across `FlagsChanged` and `KeyDown`
/// events so chords never trigger or paste dictation.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Default)]
pub struct ModifierState<T> {
    bindings: Vec<(ModifierKey, T)>,
    /// The binding whose lone modifier went down cleanly.
    active: Option<usize>,
    /// A key or extra modifier invalidated the current modifier hold until
    /// all four modifiers are released.
    dirty: bool,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl<T> ModifierState<T> {
    pub fn set_bindings(&mut self, bindings: Vec<(ModifierKey, T)>) {
        self.bindings = bindings;
        self.active = None;
        self.dirty = false;
    }

    pub fn flags_changed(&mut self, flags: ModFlags) -> Option<(&T, ModifierEvent)> {
        let count = flags.count();
        if let Some(index) = self.active {
            if count == 0 {
                self.active = None;
                self.dirty = false;
                return self
                    .bindings
                    .get(index)
                    .map(|(_, target)| (target, ModifierEvent::Release));
            }
            let target_key = self.bindings.get(index).map(|(key, _)| *key);
            if !target_key.is_some_and(|key| flags.matches(key)) {
                self.active = None;
                self.dirty = true;
                return self
                    .bindings
                    .get(index)
                    .map(|(_, target)| (target, ModifierEvent::Cancel));
            }
            return None;
        }
        if count == 0 {
            self.dirty = false;
            return None;
        }
        if self.dirty {
            return None;
        }
        if count == 1
            && let Some(index) = self
                .bindings
                .iter()
                .position(|(key, _)| flags.matches(*key))
        {
            self.active = Some(index);
            return self
                .bindings
                .get(index)
                .map(|(_, target)| (target, ModifierEvent::Press));
        }
        self.dirty = true;
        None
    }

    pub fn key_down(&mut self) -> Option<(&T, ModifierEvent)> {
        self.dirty = true;
        let index = self.active.take()?;
        self.bindings
            .get(index)
            .map(|(_, target)| (target, ModifierEvent::Cancel))
    }
}

#[cfg(target_os = "macos")]
pub use macos::MacosModifierMonitor;

#[cfg(target_os = "macos")]
mod macos {
    use std::ptr::NonNull;
    use std::sync::Arc;
    use std::time::Instant;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags, NSEventType};
    use parking_lot::Mutex;

    use super::{ModFlags, ModifierEvent, ModifierKey, ModifierState};

    type BindingTarget = (String, String);
    type Callback = Arc<dyn Fn(String, String, ModifierEvent, Instant) + Send + Sync>;

    struct Shared {
        state: ModifierState<BindingTarget>,
        on_event: Callback,
    }

    impl Shared {
        fn handle_event(&mut self, event: &NSEvent) {
            let result = match event.r#type() {
                NSEventType::FlagsChanged => {
                    self.state.flags_changed(from_ns(event.modifierFlags()))
                }
                NSEventType::KeyDown => self.state.key_down(),
                _ => None,
            };
            if let Some(((plugin, shortcut), transition)) = result {
                (self.on_event)(plugin.clone(), shortcut.clone(), transition, Instant::now());
            }
        }
    }

    fn from_ns(flags: NSEventModifierFlags) -> ModFlags {
        ModFlags {
            ctrl: flags.contains(NSEventModifierFlags::Control),
            alt: flags.contains(NSEventModifierFlags::Option),
            shift: flags.contains(NSEventModifierFlags::Shift),
            cmd: flags.contains(NSEventModifierFlags::Command),
        }
    }

    /// Installs global and local AppKit `NSEvent` monitors while at least one
    /// bare-modifier shortcut is registered, removing both on drop.
    pub struct MacosModifierMonitor {
        shared: Arc<Mutex<Shared>>,
        global: Option<Retained<AnyObject>>,
        local: Option<Retained<AnyObject>>,
    }

    impl MacosModifierMonitor {
        pub fn new(on_event: Callback) -> Self {
            Self {
                shared: Arc::new(Mutex::new(Shared {
                    state: ModifierState::default(),
                    on_event,
                })),
                global: None,
                local: None,
            }
        }

        /// Replace active bare-modifier bindings. Returns whether monitoring
        /// is active for non-empty bindings.
        pub fn set_bindings(&mut self, bindings: Vec<(ModifierKey, BindingTarget)>) -> bool {
            let empty = bindings.is_empty();
            self.shared.lock().state.set_bindings(bindings);
            if empty {
                self.uninstall();
                return true;
            }
            if self.global.is_none() || self.local.is_none() {
                self.install();
            }
            self.global.is_some() || self.local.is_some()
        }

        fn install(&mut self) {
            self.uninstall();
            let mask = NSEventMask::FlagsChanged | NSEventMask::KeyDown;
            let shared_global = self.shared.clone();
            let global_block = RcBlock::new(move |event: NonNull<NSEvent>| {
                // SAFETY: AppKit hands the monitor block a live `NSEvent` for this call.
                let event = unsafe { event.as_ref() };
                shared_global.lock().handle_event(event);
            });
            self.global =
                NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global_block);

            let shared_local = self.shared.clone();
            let local_block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
                let raw = event.as_ptr();
                // SAFETY: AppKit hands the local monitor block a live `NSEvent` for this call.
                let event = unsafe { event.as_ref() };
                shared_local.lock().handle_event(event);
                // Always pass the event through untouched so app typing works normally.
                raw
            });
            // SAFETY: the block returns the original live `NSEvent` pointer unchanged.
            self.local = unsafe {
                NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local_block)
            };
        }

        fn uninstall(&mut self) {
            if let Some(monitor) = self.global.take() {
                // SAFETY: `monitor` was returned by `addGlobalMonitorForEventsMatchingMask_handler`.
                unsafe { NSEvent::removeMonitor(&monitor) };
            }
            if let Some(monitor) = self.local.take() {
                // SAFETY: `monitor` was returned by `addLocalMonitorForEventsMatchingMask_handler`.
                unsafe { NSEvent::removeMonitor(&monitor) };
            }
        }
    }

    impl Drop for MacosModifierMonitor {
        fn drop(&mut self) {
            self.uninstall();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ModFlags, ModifierEvent, ModifierKey, ModifierState};

    const NONE: ModFlags = ModFlags {
        ctrl: false,
        alt: false,
        shift: false,
        cmd: false,
    };
    const ALT: ModFlags = ModFlags {
        ctrl: false,
        alt: true,
        shift: false,
        cmd: false,
    };
    const CMD: ModFlags = ModFlags {
        ctrl: false,
        alt: false,
        shift: false,
        cmd: true,
    };
    const ALT_SHIFT: ModFlags = ModFlags {
        ctrl: false,
        alt: true,
        shift: true,
        cmd: false,
    };
    const ALT_CMD: ModFlags = ModFlags {
        ctrl: false,
        alt: true,
        shift: false,
        cmd: true,
    };

    fn state_with_alt() -> ModifierState<&'static str> {
        let mut state = ModifierState::default();
        state.set_bindings(vec![(ModifierKey::Alt, "dictation")]);
        state
    }

    #[test]
    fn clean_bare_option_press_and_release() {
        let mut state = state_with_alt();
        assert_eq!(
            state.flags_changed(ALT),
            Some((&"dictation", ModifierEvent::Press))
        );
        assert_eq!(state.flags_changed(ALT), None);
        assert_eq!(
            state.flags_changed(NONE),
            Some((&"dictation", ModifierEvent::Release))
        );
    }

    #[test]
    fn key_down_while_option_held_cancels_and_suppresses_release() {
        let mut state = state_with_alt();
        assert_eq!(
            state.flags_changed(ALT),
            Some((&"dictation", ModifierEvent::Press))
        );
        assert_eq!(
            state.key_down(),
            Some((&"dictation", ModifierEvent::Cancel))
        );
        // Releasing Option after typing e.g. ⌥+e does not emit Release.
        assert_eq!(state.flags_changed(NONE), None);
        // Next clean Option press works again.
        assert_eq!(
            state.flags_changed(ALT),
            Some((&"dictation", ModifierEvent::Press))
        );
    }

    #[test]
    fn adding_another_modifier_cancels_and_waits_for_all_up() {
        let mut state = state_with_alt();
        assert_eq!(
            state.flags_changed(ALT),
            Some((&"dictation", ModifierEvent::Press))
        );
        assert_eq!(
            state.flags_changed(ALT_SHIFT),
            Some((&"dictation", ModifierEvent::Cancel))
        );
        // Dropping Shift while still holding Option must not start a new press.
        assert_eq!(state.flags_changed(ALT), None);
        assert_eq!(state.flags_changed(NONE), None);
        assert_eq!(
            state.flags_changed(ALT),
            Some((&"dictation", ModifierEvent::Press))
        );
    }

    #[test]
    fn cmd_then_alt_never_triggers_bare_alt() {
        let mut state = state_with_alt();
        assert_eq!(state.flags_changed(CMD), None);
        assert_eq!(state.flags_changed(ALT_CMD), None);
        assert_eq!(state.flags_changed(ALT), None);
        assert_eq!(state.flags_changed(NONE), None);
        assert_eq!(
            state.flags_changed(ALT),
            Some((&"dictation", ModifierEvent::Press))
        );
    }

    #[test]
    fn clearing_bindings_resets_active_state() {
        let mut state = state_with_alt();
        assert_eq!(
            state.flags_changed(ALT),
            Some((&"dictation", ModifierEvent::Press))
        );
        state.set_bindings(Vec::new());
        assert_eq!(state.flags_changed(NONE), None);
    }

    #[test]
    fn parses_canonical_modifier_names_only() {
        assert_eq!(ModifierKey::from_keys("Alt"), Some(ModifierKey::Alt));
        assert_eq!(ModifierKey::from_keys("Ctrl"), Some(ModifierKey::Ctrl));
        assert_eq!(ModifierKey::from_keys("Shift"), Some(ModifierKey::Shift));
        assert_eq!(ModifierKey::from_keys("Cmd"), Some(ModifierKey::Cmd));
        assert_eq!(ModifierKey::from_keys("Alt+Space"), None);
    }
}
