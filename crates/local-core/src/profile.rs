//! The stable identity of one app data folder. Every credential item a
//! profile owns is named from its ID, so another `--app-data` folder, a
//! development build or a runner beside the desktop app never shares its
//! keys.

use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::{CoreError, ErrorCategory, Result};

/// The file in the app data folder that holds the profile.
pub const PROFILE_FILE: &str = "profile.json";
/// The file a copied or moved folder's old profile moves aside to.
pub const PREVIOUS_PROFILE_FILE: &str = "profile.previous.json";

/// The ID's length: 16 random bytes in lower-case unpadded base32.
pub const PROFILE_ID_LENGTH: usize = 26;

/// One app data folder's stable profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    version: u32,
    id: String,
    folder: String,
    migrated: bool,
    local_device: Option<String>,
    #[serde(skip)]
    pub(crate) app_data: PathBuf,
}

impl Profile {
    /// The profile of the app data folder `app_data`, writing it durably
    /// on first use. A copied or moved folder keeps its old file as
    /// `profile.previous.json`, gets a new ID and starts fresh. On iOS the
    /// folder moves with every update of the app and no other copy can
    /// exist on the device, so the profile follows it.
    pub fn open(app_data: impl AsRef<Path>) -> Result<Self> {
        Self::open_where(app_data.as_ref(), cfg!(target_os = "ios"))
    }

    /// [`Self::open`], where `follows` says whether a moved folder keeps its
    /// profile.
    fn open_where(app_data: &Path, follows: bool) -> Result<Self> {
        std::fs::create_dir_all(app_data)
            .map_err(|error| CoreError::io(error, "profile_open", app_data.to_str()))?;
        let folder = std::fs::canonicalize(app_data)
            .map_err(|error| CoreError::io(error, "profile_open", app_data.to_str()))?;
        let folder = path_text(&folder);
        let path = app_data.join(PROFILE_FILE);
        if path.exists() {
            let bytes = std::fs::read(&path)
                .map_err(|error| CoreError::io(error, "profile_open", path.to_str()))?;
            let mut profile: Profile = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
            profile.validate()?;
            if profile.folder != folder && follows {
                profile.app_data = app_data.to_owned();
                profile.folder = folder;
                profile.save()?;
                return Ok(profile);
            }
            if profile.folder != folder {
                tracing::warn!(
                    old_folder = %profile.folder,
                    new_folder = %folder,
                    "this app data folder was copied or moved, so it gets a new profile and claims none of the old profile's credential items"
                );
                let previous = app_data.join(PREVIOUS_PROFILE_FILE);
                crate::durable_settings::write(&previous, &bytes)
                    .map_err(|error| CoreError::io(error, "profile_open", previous.to_str()))?;
                let fresh = Self::fresh(&folder, app_data, true)?;
                fresh.save()?;
                return Ok(fresh);
            }
            profile.app_data = app_data.to_owned();
            Ok(profile)
        } else {
            let fresh = Self::fresh(&folder, app_data, false)?;
            fresh.save()?;
            Ok(fresh)
        }
    }

    fn fresh(folder: &str, app_data: &Path, copied: bool) -> Result<Self> {
        Ok(Self {
            version: 1,
            id: new_id()?,
            folder: folder.to_owned(),
            // A copied folder starts already migrated, so it never claims an
            // old profile's legacy items.
            migrated: copied,
            local_device: None,
            app_data: app_data.to_owned(),
        })
    }

    fn validate(&self) -> Result<()> {
        if self.version != 1
            || self.id.len() != PROFILE_ID_LENGTH
            || !self
                .id
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || (b'2'..=b'7').contains(&byte))
        {
            return Err(invalid());
        }
        Ok(())
    }

    /// The profile's 26-character ID.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The app data folder's canonical path, as stored.
    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// Whether the profile's one-time migration finished.
    pub fn migrated(&self) -> bool {
        self.migrated
    }

    /// The device ID of this profile's device without sync, once it has one.
    pub fn local_device(&self) -> Option<&str> {
        self.local_device.as_deref()
    }

    /// Whether this profile names `folder` as its own. Windows can answer a
    /// packaged app with the overlay's path for a folder it shares with
    /// other programs, so the path as given counts too.
    fn is_at(&self, folder: &Path) -> bool {
        let plain = |path: &str| path.trim_start_matches(r"\\?\").to_lowercase();
        let stored = plain(&self.folder);
        stored == plain(&path_text(folder))
            || std::fs::canonicalize(folder)
                .is_ok_and(|folder| stored == plain(&path_text(&folder)))
    }

    pub(crate) fn set_migrated(&mut self, local_device: Option<String>) {
        self.migrated = true;
        if local_device.is_some() {
            self.local_device = local_device;
        }
    }

    pub(crate) fn set_local_device(&mut self, device: String) -> bool {
        if self.local_device.as_deref() == Some(device.as_str()) {
            return false;
        }
        self.local_device = Some(device);
        true
    }

    /// Write the profile durably to its app data folder.
    pub fn save(&self) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|_| invalid())?;
        let path = self.app_data.join(PROFILE_FILE);
        crate::durable_settings::write(&path, &bytes)
            .map_err(|error| CoreError::io(error, "profile_save", path.to_str()))
    }
}

/// Let the copy of `from`'s files in `part` keep their profile, once `part`
/// moves to `to`. A profile that already moved out of `from` stays where it
/// went, so the copy gets a new one when it opens.
pub(crate) fn adopt(from: &Path, part: &Path, to: &Path) -> io::Result<()> {
    let path = part.join(PROFILE_FILE);
    let Some(mut profile) = read_profile(&path)? else {
        return Ok(());
    };
    if !profile.is_at(from) {
        return std::fs::remove_file(path);
    }
    profile.folder = path_text(&future_canonical(to)?);
    crate::durable_settings::write(&path, &serde_json::to_vec_pretty(&profile)?)
}

/// If `from` still has the profile that moved to `to`, name `to` as its
/// folder. The next program that opens `from` then sees a copied folder and
/// starts a profile of its own.
pub(crate) fn retire(from: &Path, to: &Path) -> io::Result<()> {
    let path = from.join(PROFILE_FILE);
    let (Some(mut old), Some(new)) = (read_profile(&path)?, read_profile(&to.join(PROFILE_FILE))?)
    else {
        return Ok(());
    };
    if old.id != new.id || !old.is_at(from) {
        return Ok(());
    }
    old.folder = new.folder;
    // Windows shows a packaged app's new files to that app alone, so this
    // writes to the file that exists instead of replacing it.
    let mut bytes = serde_json::to_vec_pretty(&old)?;
    let mut file = std::fs::OpenOptions::new().write(true).open(&path)?;
    let length = file.metadata()?.len();
    while (bytes.len() as u64) < length {
        bytes.push(b'\n');
    }
    io::Write::write_all(&mut file, &bytes)?;
    file.sync_all()
}

/// The profile in the file at `path`, or `None` when there is no valid one.
fn read_profile(path: &Path) -> io::Result<Option<Profile>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)
            .ok()
            .filter(|profile: &Profile| profile.validate().is_ok())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The canonical path of `folder`, which may not exist yet.
fn future_canonical(folder: &Path) -> io::Result<PathBuf> {
    match (folder.parent(), folder.file_name()) {
        (Some(parent), Some(name)) => Ok(std::fs::canonicalize(parent)?.join(name)),
        _ => std::fs::canonicalize(folder),
    }
}

/// A fresh 26-character profile ID: 16 random bytes in lower-case base32
/// without padding.
pub fn new_id() -> Result<String> {
    let random = SystemRandom::new();
    let mut bytes = [0u8; 16];
    random.fill(&mut bytes).map_err(|_| {
        CoreError::new(
            "profile_random_unavailable",
            ErrorCategory::Transient,
            "The operating system did not give random bytes",
            "profile_create",
        )
    })?;
    Ok(encode_base32(&bytes))
}

fn encode_base32(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut out = String::with_capacity(PROFILE_ID_LENGTH);
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for &byte in bytes {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(ALPHABET[((buffer >> bits) & 0x1f) as usize]));
        }
    }
    if bits > 0 {
        out.push(char::from(
            ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize],
        ));
    }
    out
}

/// The app data folder that holds `config_path`, where it sits under
/// `relative`, as `ai/providers.json` does.
pub(crate) fn app_data_of_config(config_path: &Path, relative: &str) -> PathBuf {
    let path = config_path.to_path_buf();
    let mut base = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut components: Vec<_> = Path::new(relative)
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .collect();
    while let Some(component) = components.pop() {
        if base.file_name() == Some(component.as_os_str()) {
            base.pop();
        }
    }
    if base.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        base
    }
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn invalid() -> CoreError {
    CoreError::new(
        "profile_invalid",
        ErrorCategory::Parse,
        "The app data folder's profile file is invalid",
        "profile_open",
    )
}

/// Keeps one profile and its migration state, shared by every credential
/// store the app opens for that profile.
pub struct ProfileKeys {
    pub(crate) vault: Arc<dyn crate::CredentialVault>,
    pub(crate) lock_dir: Option<PathBuf>,
    /// Serializes [`Self::ensure_migrated`] so keychain access never holds
    /// `state` while macOS shows an interactive keychain prompt.
    migrate_lock: std::sync::Mutex<()>,
    pub(crate) state: std::sync::Mutex<ProfileState>,
}

pub(crate) struct ProfileState {
    pub(crate) profile: Profile,
    pub(crate) unavailable: Option<CoreError>,
    pub(crate) outcome: crate::credentials::MigrationOutcome,
}

impl ProfileKeys {
    /// Open `app_data`'s profile over `vault`. The profile file reaches disk
    /// before any credential item is touched.
    pub fn open(
        app_data: impl AsRef<Path>,
        vault: Arc<dyn crate::CredentialVault>,
    ) -> Result<Arc<Self>> {
        let profile = Profile::open(app_data)?;
        Ok(Arc::new(Self {
            vault,
            lock_dir: None,
            migrate_lock: std::sync::Mutex::new(()),
            state: std::sync::Mutex::new(ProfileState {
                profile,
                unavailable: None,
                outcome: crate::credentials::MigrationOutcome::default(),
            }),
        }))
    }

    /// [`Self::open`] with an explicit directory for the migration lock,
    /// for tests.
    pub fn open_with_lock_dir(
        app_data: impl AsRef<Path>,
        vault: Arc<dyn crate::CredentialVault>,
        lock_dir: PathBuf,
    ) -> Result<Arc<Self>> {
        let profile = Profile::open(app_data)?;
        Ok(Arc::new(Self {
            vault,
            lock_dir: Some(lock_dir),
            migrate_lock: std::sync::Mutex::new(()),
            state: std::sync::Mutex::new(ProfileState {
                profile,
                unavailable: None,
                outcome: crate::credentials::MigrationOutcome::default(),
            }),
        }))
    }

    /// A profile whose file could not be opened or written: every
    /// credential access fails closed with `error`.
    pub fn unavailable(
        app_data: impl AsRef<Path>,
        vault: Arc<dyn crate::CredentialVault>,
        error: CoreError,
    ) -> Arc<Self> {
        let app_data = app_data.as_ref();
        let folder = std::fs::canonicalize(app_data)
            .map(|path| path_text(&path))
            .unwrap_or_else(|_| path_text(app_data));
        let profile = Profile {
            version: 1,
            id: new_id().unwrap_or_else(|_| "a".repeat(PROFILE_ID_LENGTH)),
            folder,
            migrated: false,
            local_device: None,
            app_data: app_data.to_owned(),
        };
        Arc::new(Self {
            vault,
            lock_dir: None,
            migrate_lock: std::sync::Mutex::new(()),
            state: std::sync::Mutex::new(ProfileState {
                profile,
                unavailable: Some(error),
                outcome: crate::credentials::MigrationOutcome::default(),
            }),
        })
    }

    /// The profile as opened, updated after migration and local key
    /// creation.
    pub fn profile(&self) -> Profile {
        self.lock_state().profile.clone()
    }

    /// What migration found when it claimed this profile's old items.
    pub fn migration_outcome(&self) -> crate::credentials::MigrationOutcome {
        self.lock_state().outcome.clone()
    }

    /// Finish the one-time migration if it hasn't finished. A locked or
    /// failing store leaves it for the next credential access.
    pub fn ensure_migrated(&self) -> Result<()> {
        let _guard = self
            .migrate_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut profile = {
            let state = self.lock_state();
            if let Some(error) = &state.unavailable {
                return Err(error.clone());
            }
            if state.profile.migrated {
                return Ok(());
            }
            state.profile.clone()
        };
        let result =
            crate::credentials::migrate(&*self.vault, &mut profile, self.lock_dir.as_deref());
        match result {
            Ok(outcome) => {
                if outcome.sync_lost {
                    crate::credentials::mark_sync_signed_out(&profile.app_data);
                }
                let mut state = self.lock_state();
                state.profile = profile;
                state.outcome = outcome;
                Ok(())
            }
            Err(error) => {
                tracing::warn!(
                    code = %error.code,
                    "the credential migration didn't finish and will try again"
                );
                Err(error)
            }
        }
    }

    pub(crate) fn record_local_device(&self, device: String) {
        let mut state = self.lock_state();
        if state.unavailable.is_some() {
            return;
        }
        if state.profile.set_local_device(device)
            && let Err(error) = state.profile.save()
        {
            tracing::warn!(code = %error.code, "the profile's local device wasn't saved");
        }
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, ProfileState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_folder_keeps_its_profile_only_where_the_system_moves_it() {
        let root = tempfile::tempdir().unwrap();
        let (first, second, third) = (
            root.path().join("first"),
            root.path().join("second"),
            root.path().join("third"),
        );
        let mut old = Profile::open_where(&first, true).unwrap();
        old.set_local_device("device".to_owned());
        old.save().unwrap();

        std::fs::rename(&first, &second).unwrap();
        let moved = Profile::open_where(&second, true).unwrap();
        assert_eq!(moved.id(), old.id());
        assert_eq!(moved.local_device(), Some("device"));
        assert_eq!(Profile::open_where(&second, false).unwrap(), moved);
        assert!(!second.join(PREVIOUS_PROFILE_FILE).exists());

        std::fs::rename(&second, &third).unwrap();
        let copied = Profile::open_where(&third, false).unwrap();
        assert_ne!(copied.id(), old.id());
        assert!(third.join(PREVIOUS_PROFILE_FILE).exists());
    }
}
