//! The `System` implementation `app-core` runs with on mobile.
//!
//! The native shell supplies the container paths and its device locale and
//! time zone. URLs, clipboard copies, file opens and shares cross back to
//! Swift through [`PlatformBridge`]. Deleted items go to the workspace's
//! own `.noura/trash` folder because iOS has no user-visible trash.

use std::{
    collections::HashMap,
    io,
    path::Path,
    sync::{Arc, Mutex, RwLock},
    time::{SystemTime, UNIX_EPOCH},
};

use app_core::{NotificationChosen, Notifier, Platform, SpeechDevices, System, SystemNotification};

use crate::types::{MobileConfig, NotificationActionSpec, NotificationBridge, PlatformBridge};

/// Bridges `app-core`'s [`Notifier`] (and therefore [`ReminderScheduler`])
/// into Swift's `UNUserNotificationCenter` through [`NotificationBridge`].
pub(crate) struct MobileNotifier {
    bridge: RwLock<Option<Arc<dyn NotificationBridge>>>,
    callbacks: Mutex<HashMap<String, NotificationChosen>>,
    pending_actions: Mutex<Vec<(String, Option<String>)>>,
}

impl MobileNotifier {
    pub(crate) fn new() -> Self {
        Self {
            bridge: RwLock::new(None),
            callbacks: Mutex::new(HashMap::new()),
            pending_actions: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn set_bridge(&self, bridge: Arc<dyn NotificationBridge>) {
        *self
            .bridge
            .write()
            .unwrap_or_else(|error| error.into_inner()) = Some(bridge);
    }

    fn bridge(&self) -> Option<Arc<dyn NotificationBridge>> {
        self.bridge
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    fn register_callback(&self, key: String, chosen: NotificationChosen) {
        let pending = {
            let mut queue = self
                .pending_actions
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            let mut matched = Vec::new();
            let mut idx = 0;
            while idx < queue.len() {
                if queue[idx].0 == key {
                    matched.push(queue.remove(idx).1);
                } else {
                    idx += 1;
                }
            }
            matched
        };
        self.callbacks
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(key, chosen.clone());
        for action in pending {
            chosen(action);
        }
    }

    pub(crate) fn acted(&self, key: String, action: Option<String>) {
        let callback = self
            .callbacks
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get(&key)
            .cloned();
        if let Some(callback) = callback {
            callback(action);
        } else {
            self.pending_actions
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .push((key, action));
        }
    }
}

fn action_specs(actions: Vec<(String, String)>) -> Vec<NotificationActionSpec> {
    actions
        .into_iter()
        .map(|(id, label)| NotificationActionSpec { id, label })
        .collect()
}

fn unix_secs(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |duration| {
        i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
    })
}

impl Notifier for MobileNotifier {
    fn show(
        &self,
        notification: SystemNotification,
        chosen: NotificationChosen,
    ) -> Result<(), String> {
        self.register_callback(notification.key.clone(), chosen);
        if let Some(bridge) = self.bridge() {
            bridge.show(
                notification.key,
                notification.title,
                notification.body,
                action_specs(notification.actions),
            );
        }
        Ok(())
    }

    fn withdraw(&self, key: &str) {
        self.callbacks
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .remove(key);
        if let Some(bridge) = self.bridge() {
            bridge.withdraw(key.to_owned());
        }
    }

    fn request_permission(&self) {
        if let Some(bridge) = self.bridge() {
            bridge.request_permission();
        }
    }

    fn schedule(
        &self,
        notification: SystemNotification,
        at: SystemTime,
        chosen: NotificationChosen,
    ) -> Result<(), String> {
        let Some(bridge) = self.bridge() else {
            return Err("No notification bridge is attached.".to_owned());
        };
        self.register_callback(notification.key.clone(), chosen);
        bridge.schedule(
            notification.key,
            unix_secs(at),
            notification.title,
            notification.body,
            action_specs(notification.actions),
        );
        Ok(())
    }

    fn supports_scheduled(&self) -> bool {
        self.bridge().is_some()
    }
}

pub(crate) struct MobileSystem {
    config: MobileConfig,
    platform: Arc<dyn PlatformBridge>,
    device_name: Arc<RwLock<Option<String>>>,
    notifier: Arc<MobileNotifier>,
}

impl MobileSystem {
    pub(crate) fn new(
        config: MobileConfig,
        platform: Arc<dyn PlatformBridge>,
        device_name: Arc<RwLock<Option<String>>>,
        notifier: Arc<MobileNotifier>,
    ) -> Self {
        Self {
            config,
            platform,
            device_name,
            notifier,
        }
    }
}

fn unsupported() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "Noura doesn't use this operating system service on mobile.",
    )
}

fn path_string(path: &Path) -> io::Result<String> {
    path.to_str().map(str::to_owned).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "the path isn't valid UTF-8 on this platform.",
        )
    })
}

impl System for MobileSystem {
    fn platform(&self) -> Platform {
        Platform::current()
    }

    fn has_trash(&self) -> bool {
        false
    }

    fn trash(&self, _path: &Path) -> io::Result<()> {
        Err(unsupported())
    }

    fn reveal(&self, _path: &Path) -> io::Result<()> {
        Err(unsupported())
    }

    fn open_folder(&self, _folder: &Path) -> io::Result<()> {
        Err(unsupported())
    }

    fn open_terminal(&self, _folder: &Path) -> io::Result<()> {
        Err(unsupported())
    }

    fn copy_text(&self, text: &str) {
        self.platform.copy_text(text.to_owned());
    }

    fn open_url(&self, url: &str) -> io::Result<()> {
        self.platform.open_url(url.to_owned());
        Ok(())
    }

    fn open_file(&self, path: &Path) -> io::Result<()> {
        self.platform.open_file(path_string(path)?);
        Ok(())
    }

    fn local_hour(&self) -> u8 {
        let zoned = self.now().to_zoned(self.time_zone());
        u8::try_from(zoned.hour()).unwrap_or(12)
    }

    fn time_zone(&self) -> jiff::tz::TimeZone {
        self.config
            .time_zone
            .as_deref()
            .and_then(|name| jiff::tz::TimeZone::get(name).ok())
            .unwrap_or_else(jiff::tz::TimeZone::system)
    }

    fn locale(&self) -> Option<String> {
        self.config.locale.clone()
    }

    fn device_name(&self) -> Option<String> {
        self.device_name
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    fn speech_devices(&self) -> SpeechDevices {
        let mut devices = SpeechDevices::fake();
        devices.notifier = self.notifier.clone();
        devices
    }

    fn credential_vault(&self) -> Arc<dyn app_core::CredentialVault> {
        #[cfg(any(target_os = "ios", target_os = "android"))]
        {
            Arc::new(local_core::SystemVault)
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        {
            // Host builds of this crate are test builds; keep them away
            // from the developer's login keychain.
            Arc::new(app_core::MemoryVault::new())
        }
    }

    fn credential_migration_lock_dir(&self) -> Option<std::path::PathBuf> {
        Some(std::path::PathBuf::from(&self.config.app_data_path))
    }
}
