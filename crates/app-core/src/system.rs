//! What Noura asks of the operating system: its trash, its file manager,
//! a terminal, the clipboard, the web browser, the apps that open files
//! and the clock. The desktop app passes the real system; tests pass a
//! fake that records each request.

use std::{io, path::Path};

/// The platform, which decides what the file tree's menu offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    Linux,
    Ios,
    Android,
}

impl Platform {
    /// The platform this build runs on. Every desktop system that isn't
    /// macOS or Windows behaves as Linux.
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else if cfg!(target_os = "android") {
            Self::Android
        } else {
            Self::Linux
        }
    }

    /// The menu item that shows a file or folder in the file manager.
    pub fn reveal_label(self) -> &'static str {
        self.reveal_label_in(crate::i18n::Lang::En)
    }

    /// The menu item that shows a file or folder in the file manager, localized for `lang`.
    pub fn reveal_label_in(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::MacOs => lang.pick(
                "Reveal in Finder",
                "Afficher dans le Finder",
                "Mostrar en el Finder",
            ),
            Self::Windows => lang.pick(
                "Show in Explorer",
                "Afficher dans l'Explorateur",
                "Mostrar en el Explorador",
            ),
            Self::Linux => lang.pick(
                "Show in file manager",
                "Afficher dans les fichiers",
                "Mostrar en archivos",
            ),
            Self::Ios => lang.pick(
                "Show in Files",
                "Afficher dans Fichiers",
                "Mostrar en Archivos",
            ),
            Self::Android => lang.pick(
                "Show in file manager",
                "Afficher dans les fichiers",
                "Mostrar en archivos",
            ),
        }
    }

    /// Whether the file manager can select an item. Where it can't, Noura
    /// opens the folder that holds the item instead.
    pub fn reveal_selects(self) -> bool {
        matches!(self, Self::MacOs | Self::Windows)
    }

    /// Whether the platform has a system trash for deleted items. Phones
    /// have none, so deleted items go to the workspace's own trash folder.
    pub fn has_trash(self) -> bool {
        !matches!(self, Self::Ios | Self::Android)
    }

    /// Whether the platform has a terminal Noura can rely on: Terminal on
    /// macOS, and Windows Terminal or PowerShell on Windows. Linux has no
    /// one terminal, so Noura doesn't offer Open in Terminal there, and
    /// phones have none either.
    pub fn has_terminal(self) -> bool {
        matches!(self, Self::MacOs | Self::Windows)
    }

    /// Whether a tree row dragged out of the window can become a native
    /// drag that hands the file manager a copy. Linux can't, because the
    /// window has no GTK side to start one from, and phones have no
    /// window-level file drag.
    pub fn drags_out(self) -> bool {
        matches!(self, Self::MacOs | Self::Windows)
    }
}

/// The operating system services the files service uses.
pub trait System: Send + Sync {
    /// The platform whose conventions the menus follow.
    fn platform(&self) -> Platform {
        Platform::current()
    }

    /// Whether the system has a trash. Without one, deleted items go to the
    /// workspace's own trash folder.
    fn has_trash(&self) -> bool;

    /// Move a file or folder to the system trash. An error leaves the item
    /// where it was, and Noura uses the workspace's trash folder instead.
    fn trash(&self, path: &Path) -> io::Result<()>;

    /// Show `path` selected in the file manager.
    fn reveal(&self, path: &Path) -> io::Result<()>;

    /// Open `folder` in the file manager.
    fn open_folder(&self, folder: &Path) -> io::Result<()>;

    /// Open a terminal whose working folder is `folder`.
    fn open_terminal(&self, folder: &Path) -> io::Result<()>;

    /// Put `text` on the clipboard.
    fn copy_text(&self, text: &str);

    /// Put `image` on the clipboard as an image, which other apps paste.
    /// Without a clipboard that holds images, nothing happens.
    fn copy_image(&self, image: &ClipboardImage) {
        let _ = image;
    }

    /// Open the web page at `url` in the default browser. Noura checks
    /// that `url` is an `http` or `https` link first.
    fn open_url(&self, url: &str) -> io::Result<()>;

    /// Open the file at `path` in the app the system chooses for its
    /// type, such as the browser for an HTML page.
    fn open_file(&self, path: &Path) -> io::Result<()>;

    /// The hour of the day on this computer's clock, in its time zone,
    /// from 0 to 23.
    fn local_hour(&self) -> u8 {
        u8::try_from(jiff::Zoned::now().hour()).unwrap_or(12)
    }

    /// The instant now on this computer's clock, which plugins read.
    fn now(&self) -> jiff::Timestamp {
        jiff::Timestamp::now()
    }

    /// This computer's time zone, where each day of a calendar grid starts
    /// and ends.
    fn time_zone(&self) -> jiff::tz::TimeZone {
        jiff::tz::TimeZone::system()
    }

    /// The language and region this computer formats dates and times for,
    /// as a BCP 47 tag such as `fr-CA`, when the system says.
    fn locale(&self) -> Option<String> {
        cached_system_locale()
    }

    /// This computer or device's user-visible name (for example,
    /// "Raphaël's MacBook Pro"), read without blocking on DNS or external
    /// processes.
    fn device_name(&self) -> Option<String> {
        None
    }

    /// The devices speech records, transcribes and pastes with. The
    /// default hears nothing; the desktop app passes the real ones.
    fn speech_devices(&self) -> crate::SpeechDevices {
        crate::SpeechDevices::fake()
    }

    /// Where this computer keeps credential items: the operating system
    /// credential store, keyed by service name and item name.
    fn credential_vault(&self) -> std::sync::Arc<dyn local_core::CredentialVault> {
        std::sync::Arc::new(local_core::SystemVault)
    }

    /// Where the cross-process credential migration lock lives, or `None`
    /// for the user's local data folder. Tests pass a temporary folder.
    fn credential_migration_lock_dir(&self) -> Option<std::path::PathBuf> {
        None
    }

    /// This account's home folder, which paths show as `~`.
    fn home_folder(&self) -> Option<std::path::PathBuf> {
        None
    }

    /// Where a new workspace goes until you choose another place: the
    /// Documents folder. The desktop app passes the real one.
    fn documents_folder(&self) -> Option<std::path::PathBuf> {
        None
    }

    /// Where the public list of AI models is, for Noura to download about
    /// once a day while something uses it, or none to never ask. The
    /// desktop app gives [`MODEL_LIST_URL`](crate::MODEL_LIST_URL).
    fn model_list_url(&self) -> Option<String> {
        None
    }

    /// What this computer runs an Orb's commands with: its sandbox, the
    /// egress proxy and, in the desktop app, the toolchains Noura's
    /// manifest pins. The default has no toolchains.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    fn commands(&self) -> crate::CommandHost {
        crate::CommandHost::system()
    }
}

/// This account's home folder.
pub fn user_home() -> Option<std::path::PathBuf> {
    Some(directories::UserDirs::new()?.home_dir().to_owned())
}

/// This account's Documents folder, or its home folder without one. This
/// reads nothing in either, so macOS doesn't ask about it.
pub fn user_documents() -> Option<std::path::PathBuf> {
    let folders = directories::UserDirs::new()?;
    let documents = folders.document_dir().filter(|folder| folder.is_dir());
    Some(documents.unwrap_or(folders.home_dir()).to_owned())
}

/// An image's pixels for the clipboard: `size` is its width and height
/// in pixels, and `rgba` holds four bytes a pixel, row by row from the
/// top, with straight (not premultiplied) alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardImage {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

/// No operating system services: deleted items go to the workspace's trash
/// folder, and showing files, terminals, the clipboard, the browser and
/// opening files are unavailable.
pub struct NoSystem;

impl System for NoSystem {
    fn has_trash(&self) -> bool {
        false
    }

    fn trash(&self, _path: &Path) -> io::Result<()> {
        Err(unavailable())
    }

    fn reveal(&self, _path: &Path) -> io::Result<()> {
        Err(unavailable())
    }

    fn open_folder(&self, _folder: &Path) -> io::Result<()> {
        Err(unavailable())
    }

    fn open_terminal(&self, _folder: &Path) -> io::Result<()> {
        Err(unavailable())
    }

    fn copy_text(&self, _text: &str) {}

    fn open_url(&self, _url: &str) -> io::Result<()> {
        Err(unavailable())
    }

    fn open_file(&self, _path: &Path) -> io::Result<()> {
        Err(unavailable())
    }

    fn locale(&self) -> Option<String> {
        Some("en-US".to_owned())
    }

    /// Keys that last as long as the service that asked for them.
    fn credential_vault(&self) -> std::sync::Arc<dyn local_core::CredentialVault> {
        std::sync::Arc::new(local_core::MemoryVault::new())
    }

    /// Tests that launch the app without operating system services keep
    /// their migration lock in the temporary folder.
    fn credential_migration_lock_dir(&self) -> Option<std::path::PathBuf> {
        Some(std::env::temp_dir().join("noura-credential-migration-locks"))
    }

    /// No sandbox, without the probe's trial command.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    fn commands(&self) -> crate::CommandHost {
        crate::CommandHost::assumed(false)
    }
}

fn unavailable() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "no operating system services here",
    )
}

/// Move `path` to this computer's trash: the macOS Trash, the Windows
/// Recycle Bin or the freedesktop.org trash on Linux. The desktop app's
/// [`System::trash`] calls this.
pub fn move_to_system_trash(path: &Path) -> io::Result<()> {
    match local_core::os_trash() {
        Some(trash) => trash(path),
        None => Err(unavailable()),
    }
}

/// How long the cached OS locale stays fresh before asking the system
/// again, so per-frame UI rendering doesn't query OS locale APIs every frame.
const LOCALE_TTL: std::time::Duration = std::time::Duration::from_secs(5);

struct LocaleCache {
    cached: std::sync::Mutex<Option<(std::time::Instant, Option<String>)>>,
}

impl LocaleCache {
    const fn new() -> Self {
        Self {
            cached: std::sync::Mutex::new(None),
        }
    }

    fn get_or_refresh(
        &self,
        now: std::time::Instant,
        fetch: impl FnOnce() -> Option<String>,
    ) -> Option<String> {
        let mut guard = self
            .cached
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((at, locale)) = guard.as_ref()
            && now.duration_since(*at) < LOCALE_TTL
        {
            return locale.clone();
        }
        let locale = fetch();
        *guard = Some((now, locale.clone()));
        locale
    }
}

fn cached_system_locale() -> Option<String> {
    static CACHE: LocaleCache = LocaleCache::new();
    CACHE.get_or_refresh(std::time::Instant::now(), sys_locale::get_locale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn locale_cache_reuses_value_within_ttl_and_refreshes_after() {
        let cache = LocaleCache::new();
        let t0 = Instant::now();
        let calls = std::cell::Cell::new(0);
        let fetch = |tag: &str| {
            calls.set(calls.get() + 1);
            Some(tag.to_owned())
        };
        assert_eq!(
            cache.get_or_refresh(t0, || fetch("en-US")).as_deref(),
            Some("en-US")
        );
        assert_eq!(calls.get(), 1);
        assert_eq!(
            cache
                .get_or_refresh(t0 + Duration::from_secs(2), || fetch("fr-CA"))
                .as_deref(),
            Some("en-US")
        );
        assert_eq!(calls.get(), 1, "still within TTL");
        assert_eq!(
            cache
                .get_or_refresh(t0 + LOCALE_TTL, || fetch("fr-CA"))
                .as_deref(),
            Some("fr-CA")
        );
        assert_eq!(calls.get(), 2, "refreshed once TTL elapsed");
    }
}
