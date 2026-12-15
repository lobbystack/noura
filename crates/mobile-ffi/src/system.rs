//! The `System` implementation `app-core` runs with on mobile.
//!
//! The native shell supplies the container paths and its device locale and
//! time zone. URLs, clipboard copies, file opens and shares cross back to
//! Swift through [`PlatformBridge`]. Deleted items go to the workspace's
//! own `.noura/trash` folder because iOS has no user-visible trash.

use std::{io, path::Path, sync::Arc};

use app_core::{Platform, System};

use crate::types::{MobileConfig, PlatformBridge};

pub(crate) struct MobileSystem {
    config: MobileConfig,
    platform: Arc<dyn PlatformBridge>,
}

impl MobileSystem {
    pub(crate) fn new(config: MobileConfig, platform: Arc<dyn PlatformBridge>) -> Self {
        Self { config, platform }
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

    fn credentials(&self) -> Arc<dyn app_core::CredentialStore> {
        #[cfg(any(target_os = "ios", target_os = "android"))]
        {
            Arc::new(local_core::SystemCredentials)
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        {
            // Host builds of this crate are test builds; keep them away
            // from the developer's login keychain.
            Arc::new(app_core::MemoryCredentials::new())
        }
    }

    fn device_secrets(&self) -> app_core::sync::Secrets {
        #[cfg(any(target_os = "ios", target_os = "android"))]
        {
            Arc::new(app_core::sync::DeviceKeychain)
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        {
            Arc::new(app_core::MemorySecrets::new())
        }
    }
}
