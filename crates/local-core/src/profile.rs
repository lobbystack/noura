//! The stable identity of one app data folder. Every credential item a
//! profile owns is named from its ID, so another `--app-data` folder, a
//! development build or a runner beside the desktop app never shares its
//! keys.

use std::{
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
    /// `profile.previous.json`, gets a new ID and starts fresh.
    pub fn open(app_data: impl AsRef<Path>) -> Result<Self> {
        let app_data = app_data.as_ref();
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
        let mut state = self.lock_state();
        if let Some(error) = &state.unavailable {
            return Err(error.clone());
        }
        if state.profile.migrated {
            return Ok(());
        }
        let result =
            crate::credentials::migrate(&*self.vault, &mut state.profile, self.lock_dir.as_deref());
        match result {
            Ok(outcome) => {
                if outcome.sync_lost {
                    crate::credentials::mark_sync_signed_out(&state.profile.app_data);
                }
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
