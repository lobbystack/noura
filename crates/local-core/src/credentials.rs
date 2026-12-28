//! The operating system credential store, its service names per profile,
//! and the one-time move of an existing profile's items to its own service.
//!
//! Secrets never leave the OS credential store: the store holds them under
//! a service name built from the profile ID and an item name the caller
//! chooses. Nothing here writes a secret to the workspace or to SQLite.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use fs2::FileExt as _;
use serde_json::Value;
use sync_protocol::{
    crypto::SigningKey,
    ids::device_id,
    types::{SecretKey, from_hex},
};
use zeroize::Zeroizing;

use crate::profile::{Profile, ProfileKeys};
use crate::{CoreError, ErrorCategory, Result};

/// Which credential store family a service name belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ServiceKind {
    /// Sync v2 device keys, device heads, marks and the local device key.
    Sync,
    /// AI provider keys, ChatGPT tokens, search keys and web settings keys.
    Ai,
}

/// The legacy service name of a profile from before profiles existed.
pub fn legacy_service(kind: ServiceKind) -> &'static str {
    match kind {
        ServiceKind::Sync => "org.noura.sync.v2",
        ServiceKind::Ai => "org.noura.ai",
    }
}

/// The service name every profile item kind uses for `profile`. Every
/// service name Noura uses is built here.
pub fn service(kind: ServiceKind, profile: &Profile) -> String {
    format!("{}.{}", legacy_service(kind), profile.id())
}

/// A raw credential store keyed by service and item name, shared by the
/// platform stores and tests.
pub trait CredentialVault: Send + Sync {
    /// The secret under `service` / `reference`.
    fn read(
        &self,
        kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>>;

    /// Keep `value` under `service` / `reference`.
    fn write(&self, kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()>;

    /// Forget the item under `service` / `reference`. Forgetting a missing
    /// item succeeds.
    fn delete(&self, kind: ServiceKind, service: &str, reference: &str) -> Result<()>;
}

/// The operating system's credential store, keyed by service and item name.
///
/// Sync items use the device keychain (macOS data protection keychain with
/// the login keychain fallback, Windows Credential Manager with local
/// persistence, Linux Secret Service). AI items use keyring's platform
/// store under the AI service.
pub struct SystemVault;

impl CredentialVault for SystemVault {
    fn read(
        &self,
        kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        match kind {
            ServiceKind::Sync => {
                let bytes = crate::device_keychain::read(service, reference)?;
                Ok(match bytes {
                    Some(bytes) => Some(Zeroizing::new(
                        String::from_utf8(bytes)
                            .map_err(|_| credential_error("sync_credential_get"))?,
                    )),
                    None => None,
                })
            }
            ServiceKind::Ai if cfg!(windows) => pieces::read(&Keyring, service, reference),
            ServiceKind::Ai => Keyring.read(kind, service, reference),
        }
    }

    fn write(&self, kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()> {
        match kind {
            ServiceKind::Sync => {
                crate::device_keychain::write(service, reference, value.as_bytes())
            }
            ServiceKind::Ai if cfg!(windows) => pieces::write(&Keyring, service, reference, value),
            ServiceKind::Ai => Keyring.write(kind, service, reference, value),
        }
    }

    fn delete(&self, kind: ServiceKind, service: &str, reference: &str) -> Result<()> {
        match kind {
            ServiceKind::Sync => crate::device_keychain::delete(service, reference),
            ServiceKind::Ai if cfg!(windows) => pieces::delete(&Keyring, service, reference),
            ServiceKind::Ai => Keyring.delete(kind, service, reference),
        }
    }
}

/// The platform's store, one item per secret. Phones use the platform
/// keychain directly: keyring refuses to build for iOS and has no Android
/// backend in this version.
struct Keyring;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl CredentialVault for Keyring {
    fn read(
        &self,
        _kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        match keyring::Entry::new(service, reference).and_then(|entry| entry.get_password()) {
            Ok(secret) => Ok(Some(Zeroizing::new(secret))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(credential_error("ai_credential_get")),
        }
    }

    fn write(&self, _kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()> {
        keyring::Entry::new(service, reference)
            .and_then(|entry| entry.set_password(value))
            .map_err(|_| credential_error("ai_credential_set"))
    }

    fn delete(&self, _kind: ServiceKind, service: &str, reference: &str) -> Result<()> {
        match keyring::Entry::new(service, reference).and_then(|entry| entry.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(credential_error("ai_credential_delete")),
        }
    }
}

#[cfg(target_os = "ios")]
impl CredentialVault for Keyring {
    fn read(
        &self,
        _kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        let bytes = crate::device_keychain::ios::read(service, reference)
            .map_err(|_| credential_error("ai_credential_get"))?;
        match bytes {
            Some(bytes) => String::from_utf8(bytes)
                .map(|secret| Some(Zeroizing::new(secret)))
                .map_err(|_| credential_error("ai_credential_get")),
            None => Ok(None),
        }
    }

    fn write(&self, _kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()> {
        crate::device_keychain::ios::write(service, reference, value.as_bytes())
            .map_err(|_| credential_error("ai_credential_set"))
    }

    fn delete(&self, _kind: ServiceKind, service: &str, reference: &str) -> Result<()> {
        crate::device_keychain::ios::delete(service, reference)
            .map_err(|_| credential_error("ai_credential_delete"))
    }
}

#[cfg(target_os = "android")]
impl CredentialVault for Keyring {
    fn read(
        &self,
        _kind: ServiceKind,
        _service: &str,
        _reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        Err(credential_error("ai_credential_get"))
    }

    fn write(
        &self,
        _kind: ServiceKind,
        _service: &str,
        _reference: &str,
        _value: &str,
    ) -> Result<()> {
        Err(credential_error("ai_credential_set"))
    }

    fn delete(&self, _kind: ServiceKind, _service: &str, _reference: &str) -> Result<()> {
        Ok(())
    }
}

/// Keeps a long secret as several items. Windows takes 2,560 bytes per
/// credential and keyring writes UTF-16, so one item holds 1,280 units,
/// which the tokens of a sign-in can pass.
///
/// The secret's own item then holds only which set of pieces is current and
/// how many it has. A new secret goes to the other set before that item
/// changes, so an interrupted write leaves the old one whole.
mod pieces {
    use super::{CredentialVault, Result, ServiceKind, Zeroizing, credential_error};

    pub(super) const UNITS: usize = 1_200;
    const MARK: &str = "noura-pieces:";
    const MOST: usize = 256;
    const KIND: ServiceKind = ServiceKind::Ai;

    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Set {
        which: u8,
        count: usize,
    }

    impl Set {
        fn parse(item: &str) -> Option<Self> {
            let (which, count) = item.strip_prefix(MARK)?.split_once(':')?;
            let set = Self {
                which: which.parse().ok().filter(|which| *which < 2)?,
                count: count.parse().ok()?,
            };
            (1..=MOST).contains(&set.count).then_some(set)
        }

        fn names(self, reference: &str) -> impl Iterator<Item = String> {
            (0..self.count).map(move |at| format!("{reference}#{}.{at}", self.which))
        }

        fn forget(self, vault: &dyn CredentialVault, service: &str, reference: &str) {
            for name in self.names(reference) {
                let _ = vault.delete(KIND, service, &name);
            }
        }
    }

    pub(super) fn read(
        vault: &dyn CredentialVault,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        let mut before = None;
        loop {
            let Some(item) = vault.read(KIND, service, reference)? else {
                return Ok(None);
            };
            let Some(set) = Set::parse(&item) else {
                return Ok(Some(item));
            };
            if before == Some(set) {
                return Err(credential_error("ai_credential_get"));
            }
            let mut whole = Zeroizing::new(String::new());
            let mut found = true;
            for name in set.names(reference) {
                match vault.read(KIND, service, &name)? {
                    Some(piece) => whole.push_str(&piece),
                    None => found = false,
                }
            }
            if found {
                return Ok(Some(whole));
            }
            // Another write may have replaced the set meanwhile.
            before = Some(set);
        }
    }

    pub(super) fn write(
        vault: &dyn CredentialVault,
        service: &str,
        reference: &str,
        value: &str,
    ) -> Result<()> {
        let old = vault
            .read(KIND, service, reference)?
            .and_then(|item| Set::parse(&item));
        if value.encode_utf16().count() <= UNITS && !value.starts_with(MARK) {
            vault.write(KIND, service, reference, value)?;
        } else {
            let pieces = split(value);
            if pieces.len() > MOST {
                return Err(credential_error("ai_credential_set"));
            }
            let set = Set {
                which: old.map_or(0, |old| 1 - old.which),
                count: pieces.len(),
            };
            let kept = set
                .names(reference)
                .zip(pieces)
                .try_for_each(|(name, piece)| vault.write(KIND, service, &name, piece))
                .and_then(|()| {
                    let item = format!("{MARK}{}:{}", set.which, set.count);
                    vault.write(KIND, service, reference, &item)
                });
            if let Err(error) = kept {
                set.forget(vault, service, reference);
                return Err(error);
            }
        }
        if let Some(old) = old {
            old.forget(vault, service, reference);
        }
        Ok(())
    }

    pub(super) fn delete(
        vault: &dyn CredentialVault,
        service: &str,
        reference: &str,
    ) -> Result<()> {
        // An item that can't be read still goes.
        let old = vault.read(KIND, service, reference).ok().flatten();
        vault.delete(KIND, service, reference)?;
        if let Some(set) = old.and_then(|item| Set::parse(&item)) {
            set.forget(vault, service, reference);
        }
        Ok(())
    }

    fn split(value: &str) -> Vec<&str> {
        let mut pieces = Vec::new();
        let (mut start, mut units) = (0, 0);
        for (at, char) in value.char_indices() {
            if units + char.len_utf16() > UNITS {
                pieces.push(&value[start..at]);
                (start, units) = (at, 0);
            }
            units += char.len_utf16();
        }
        pieces.push(&value[start..]);
        pieces
    }
}

/// A store of secrets by reference. Noura writes only the reference to
/// its settings; the secret stays in the store.
pub trait CredentialStore: Send + Sync {
    /// Keep `secret` under `reference`, replacing what it held.
    fn set(&self, reference: &str, secret: &str) -> Result<()>;

    /// The secret under `reference`.
    fn get(&self, reference: &str) -> Result<String>;

    /// The secret under `reference`, or `None` when the store holds none.
    fn get_optional(&self, reference: &str) -> Result<Option<String>> {
        self.get(reference).map(Some)
    }

    /// Forget the secret under `reference`. Forgetting one that isn't
    /// there succeeds.
    fn delete(&self, reference: &str) -> Result<()>;
}

/// The operating system's AI credential store, scoped to `profile`'s
/// service name.
#[derive(Debug, Clone)]
pub struct SystemCredentials {
    service: String,
}

impl SystemCredentials {
    /// The AI credential store for `profile`.
    pub fn new(profile: &Profile) -> Self {
        Self {
            service: service(ServiceKind::Ai, profile),
        }
    }

    /// The AI credential store with an explicit service name.
    pub fn with_service(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }
}

impl CredentialStore for SystemCredentials {
    fn set(&self, reference: &str, secret: &str) -> Result<()> {
        SystemVault.write(ServiceKind::Ai, &self.service, reference, secret)
    }

    fn get(&self, reference: &str) -> Result<String> {
        self.get_optional(reference)?
            .ok_or_else(|| credential_error("ai_credential_get"))
    }

    fn get_optional(&self, reference: &str) -> Result<Option<String>> {
        Ok(SystemVault
            .read(ServiceKind::Ai, &self.service, reference)?
            .map(|secret| secret.to_string()))
    }

    fn delete(&self, reference: &str) -> Result<()> {
        SystemVault.delete(ServiceKind::Ai, &self.service, reference)
    }
}

/// Secrets kept in memory for as long as the store lives, as tests and
/// systems without a credential store use. Items are keyed by service and
/// name, like the platform stores.
#[derive(Default)]
pub struct MemoryVault {
    items: Mutex<BTreeMap<(String, String), String>>,
}

impl MemoryVault {
    pub fn new() -> Self {
        Self::default()
    }

    /// Put an item directly, as an old version of Noura would have.
    pub fn put(&self, service: &str, reference: &str, value: &str) {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert((service.to_owned(), reference.to_owned()), value.to_owned());
    }

    /// An item directly, for assertions.
    pub fn get(&self, service: &str, reference: &str) -> Option<String> {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(service.to_owned(), reference.to_owned()))
            .cloned()
    }

    /// Remove an item directly, for assertions.
    pub fn remove(&self, service: &str, reference: &str) -> Option<String> {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&(service.to_owned(), reference.to_owned()))
    }

    /// Every item as `(service, name, value)`, sorted.
    pub fn entries(&self) -> Vec<(String, String, String)> {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|((service, name), value)| (service.clone(), name.clone(), value.clone()))
            .collect()
    }

    /// The values whose service starts with `prefix`.
    pub fn values_for(&self, prefix: &str) -> Vec<String> {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|((service, _), _)| service.starts_with(prefix))
            .map(|(_, value)| value.clone())
            .collect()
    }
}

impl CredentialVault for MemoryVault {
    fn read(
        &self,
        _kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        Ok(self
            .items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(service.to_owned(), reference.to_owned()))
            .cloned()
            .map(Zeroizing::new))
    }

    fn write(&self, _kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()> {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert((service.to_owned(), reference.to_owned()), value.to_owned());
        Ok(())
    }

    fn delete(&self, _kind: ServiceKind, service: &str, reference: &str) -> Result<()> {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&(service.to_owned(), reference.to_owned()));
        Ok(())
    }
}

/// Secrets kept in memory as a single scoped credential store, as tests
/// and systems without a credential store use.
pub struct MemoryCredentials {
    vault: Arc<MemoryVault>,
    service: String,
}

impl MemoryCredentials {
    pub fn new() -> Self {
        Self {
            vault: Arc::new(MemoryVault::new()),
            service: legacy_service(ServiceKind::Ai).to_owned(),
        }
    }

    /// A profile-scoped view over a shared memory vault.
    pub fn for_profile(vault: Arc<MemoryVault>, profile: &Profile) -> Self {
        Self {
            vault,
            service: service(ServiceKind::Ai, profile),
        }
    }

    /// A view over `vault` with an explicit service.
    pub fn with_service(vault: Arc<MemoryVault>, service: impl Into<String>) -> Self {
        Self {
            vault,
            service: service.into(),
        }
    }

    /// The shared vault beneath this view.
    pub fn vault(&self) -> Arc<MemoryVault> {
        self.vault.clone()
    }

    /// Every secret the store holds, for tests that look for them.
    pub fn secrets(&self) -> Vec<String> {
        self.vault.values_for(legacy_service(ServiceKind::Ai))
    }
}

impl Default for MemoryCredentials {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialStore for MemoryCredentials {
    fn set(&self, reference: &str, secret: &str) -> Result<()> {
        self.vault
            .write(ServiceKind::Ai, &self.service, reference, secret)
    }

    fn get(&self, reference: &str) -> Result<String> {
        self.get_optional(reference)?
            .ok_or_else(|| credential_error("ai_credential_get"))
    }

    fn get_optional(&self, reference: &str) -> Result<Option<String>> {
        Ok(self
            .vault
            .read(ServiceKind::Ai, &self.service, reference)?
            .map(|secret| secret.to_string()))
    }

    fn delete(&self, reference: &str) -> Result<()> {
        self.vault.delete(ServiceKind::Ai, &self.service, reference)
    }
}

impl CredentialVault for MemoryCredentials {
    fn read(
        &self,
        kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        self.vault.read(kind, service, reference)
    }

    fn write(&self, kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()> {
        self.vault.write(kind, service, reference, value)
    }

    fn delete(&self, kind: ServiceKind, service: &str, reference: &str) -> Result<()> {
        self.vault.delete(kind, service, reference)
    }
}

/// Device secrets in memory, for tests and clients without a credential
/// store. Nothing survives the value.
pub struct MemorySecrets {
    vault: Arc<MemoryVault>,
    service: String,
}

impl MemorySecrets {
    pub fn new() -> Self {
        Self {
            vault: Arc::new(MemoryVault::new()),
            service: legacy_service(ServiceKind::Sync).to_owned(),
        }
    }

    /// A profile-scoped view over a shared memory vault.
    pub fn for_profile(vault: Arc<MemoryVault>, profile: &Profile) -> Self {
        Self {
            vault,
            service: service(ServiceKind::Sync, profile),
        }
    }

    /// A view over `vault` with an explicit service.
    pub fn with_service(vault: Arc<MemoryVault>, service: impl Into<String>) -> Self {
        Self {
            vault,
            service: service.into(),
        }
    }

    /// The shared vault beneath this view.
    pub fn vault(&self) -> Arc<MemoryVault> {
        self.vault.clone()
    }
}

impl Default for MemorySecrets {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncCredentials for MemorySecrets {
    fn read(&self, reference: &str) -> Result<Zeroizing<String>> {
        self.read_optional(reference)?
            .ok_or_else(|| credential_error("sync_credential_get"))
    }

    fn write(&self, reference: &str, value: &str) -> Result<()> {
        self.vault
            .write(ServiceKind::Sync, &self.service, reference, value)
    }

    fn read_optional(&self, reference: &str) -> Result<Option<Zeroizing<String>>> {
        self.vault.read(ServiceKind::Sync, &self.service, reference)
    }

    fn delete(&self, reference: &str) -> Result<()> {
        self.vault
            .delete(ServiceKind::Sync, &self.service, reference)
    }
}

impl CredentialVault for MemorySecrets {
    fn read(
        &self,
        kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        self.vault.read(kind, service, reference)
    }

    fn write(&self, kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()> {
        self.vault.write(kind, service, reference, value)
    }

    fn delete(&self, kind: ServiceKind, service: &str, reference: &str) -> Result<()> {
        self.vault.delete(kind, service, reference)
    }
}

/// A credential store that refuses every request, for clients with no
/// operating system services.
pub struct NoCredentials;

impl CredentialStore for NoCredentials {
    fn set(&self, _reference: &str, _secret: &str) -> Result<()> {
        Err(credential_error("ai_credential_set"))
    }

    fn get(&self, _reference: &str) -> Result<String> {
        Err(credential_error("ai_credential_get"))
    }

    fn get_optional(&self, _reference: &str) -> Result<Option<String>> {
        Err(credential_error("ai_credential_get"))
    }

    fn delete(&self, _reference: &str) -> Result<()> {
        Ok(())
    }
}

pub(crate) fn credential_error(operation: &str) -> CoreError {
    CoreError::new(
        "credential_store_error",
        ErrorCategory::Credential,
        "The operating system credential store operation failed",
        operation,
    )
}

/// The credential store that holds a sync device's secrets, replaceable by
/// an in-memory implementation in tests.
pub trait SyncCredentials {
    fn read(&self, reference: &str) -> Result<Zeroizing<String>>;
    fn write(&self, reference: &str, value: &str) -> Result<()>;
    fn read_optional(&self, reference: &str) -> Result<Option<Zeroizing<String>>> {
        self.read(reference).map(Some)
    }
    /// Removes the item at `reference`. A store that can't delete
    /// overwrites the item with an empty value, which readers of v2 device
    /// secrets take as absent.
    fn delete(&self, reference: &str) -> Result<()> {
        self.write(reference, "")
    }

    /// Whether the profile's migration found that another profile already
    /// claimed its old sync device item.
    fn migration_sync_lost(&self) -> bool {
        false
    }
}

/// The item name of the device key used without sync.
pub const LOCAL_DEVICE_ITEM: &str = "noura.device.local";

/// What the one-time migration found about old credential items it named
/// but that another profile had already claimed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MigrationOutcome {
    /// The old sync device item for the remembered server was gone.
    pub sync_lost: bool,
    /// The old device without sync item was gone.
    pub local_lost: bool,
    /// Old AI credential references that had no item left.
    pub ai_lost: Vec<String>,
}

struct ProfileCredentials {
    keys: Arc<ProfileKeys>,
    service: String,
}

impl ProfileCredentials {
    fn migrated(&self, operation: &str) -> Result<()> {
        if let Err(error) = self.keys.ensure_migrated() {
            tracing::warn!(code = %error.code, "{operation}");
            return Err(credential_error(operation));
        }
        Ok(())
    }
}

impl CredentialStore for ProfileCredentials {
    fn set(&self, reference: &str, secret: &str) -> Result<()> {
        self.migrated("ai_credential_set")?;
        self.keys
            .vault
            .write(ServiceKind::Ai, &self.service, reference, secret)
    }

    fn get(&self, reference: &str) -> Result<String> {
        self.get_optional(reference)?
            .ok_or_else(|| credential_error("ai_credential_get"))
    }

    fn get_optional(&self, reference: &str) -> Result<Option<String>> {
        self.migrated("ai_credential_get")?;
        Ok(self
            .keys
            .vault
            .read(ServiceKind::Ai, &self.service, reference)?
            .map(|secret| secret.to_string()))
    }

    fn delete(&self, reference: &str) -> Result<()> {
        self.migrated("ai_credential_delete")?;
        self.keys
            .vault
            .delete(ServiceKind::Ai, &self.service, reference)
    }
}

struct ProfileSecrets {
    keys: Arc<ProfileKeys>,
    service: String,
}

impl ProfileSecrets {
    fn ensure(&self, operation: &str) -> Result<()> {
        if let Err(error) = self.keys.ensure_migrated() {
            tracing::warn!(code = %error.code, "{operation}");
            return Err(error);
        }
        Ok(())
    }
}

impl SyncCredentials for ProfileSecrets {
    fn read(&self, reference: &str) -> Result<Zeroizing<String>> {
        self.read_optional(reference)?
            .ok_or_else(|| credential_error("sync_credential_get"))
    }

    fn read_optional(&self, reference: &str) -> Result<Option<Zeroizing<String>>> {
        self.ensure("sync_credential_get")?;
        self.keys
            .vault
            .read(ServiceKind::Sync, &self.service, reference)
    }

    fn write(&self, reference: &str, value: &str) -> Result<()> {
        self.ensure("sync_credential_set")?;
        self.keys
            .vault
            .write(ServiceKind::Sync, &self.service, reference, value)?;
        if reference == LOCAL_DEVICE_ITEM
            && let Some(device) = device_id_from_item(value)
        {
            self.keys.record_local_device(device);
        }
        Ok(())
    }

    fn delete(&self, reference: &str) -> Result<()> {
        self.ensure("sync_credential_delete")?;
        self.keys
            .vault
            .delete(ServiceKind::Sync, &self.service, reference)
    }

    fn migration_sync_lost(&self) -> bool {
        self.keys.migration_outcome().sync_lost
    }
}

impl ProfileKeys {
    /// The AI credential store for this profile.
    pub fn credentials(self: &Arc<Self>) -> Arc<dyn CredentialStore> {
        Arc::new(ProfileCredentials {
            keys: self.clone(),
            service: service(ServiceKind::Ai, &self.profile()),
        })
    }

    /// The sync device credential store for this profile.
    pub fn secrets(self: &Arc<Self>) -> Arc<dyn SyncCredentials + Send + Sync> {
        Arc::new(ProfileSecrets {
            keys: self.clone(),
            service: service(ServiceKind::Sync, &self.profile()),
        })
    }
}

fn has_claim_sources(app_data: &Path) -> bool {
    [
        "sync-account.json",
        "ai/providers.json",
        "ai/web.json",
        "ai.json",
        "orb-grants.json",
    ]
    .iter()
    .any(|name| app_data.join(name).exists())
}

fn lock_dir() -> Result<PathBuf> {
    crate::app_data::refuse_in_tests();
    directories::BaseDirs::new()
        .map(|dirs| dirs.data_local_dir().to_path_buf())
        .ok_or_else(|| {
            CoreError::new(
                "credential_migration_lock_unavailable",
                ErrorCategory::Credential,
                "The user's local data folder is unavailable for the credential migration lock",
                "credential_migration",
            )
        })
}

struct MigrationLock {
    _file: std::fs::File,
}

fn take_lock(dir: Option<&Path>) -> Result<MigrationLock> {
    let dir = match dir {
        Some(dir) => dir.to_path_buf(),
        None => lock_dir()?,
    };
    std::fs::create_dir_all(&dir)
        .map_err(|error| CoreError::io(error, "credential_migration", dir.to_str()))?;
    let path = dir.join("noura-credential-migration.lock");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|error| CoreError::io(error, "credential_migration", path.to_str()))?;
    file.lock_exclusive()
        .map_err(|error| CoreError::io(error, "credential_migration", path.to_str()))?;
    Ok(MigrationLock { _file: file })
}

/// Claim the old items this profile's app data names, moving each to the
/// profile's own service. Called with the cross-process migration lock
/// held by [`migrate`].
pub(crate) fn migrate(
    vault: &dyn CredentialVault,
    profile: &mut Profile,
    explicit_lock_dir: Option<&Path>,
) -> Result<MigrationOutcome> {
    if !has_claim_sources(&profile.app_data) {
        profile.set_migrated(profile.local_device().map(str::to_owned));
        profile.save()?;
        return Ok(MigrationOutcome::default());
    }
    let _lock = take_lock(explicit_lock_dir)?;
    // Another process on this same folder may have finished while this one
    // waited for the lock.
    let disk = Profile::open(&profile.app_data)?;
    if disk.id() == profile.id() && disk.folder() == profile.folder() && disk.migrated() {
        *profile = disk;
        return Ok(MigrationOutcome::default());
    }
    let old_sync = legacy_service(ServiceKind::Sync).to_owned();
    let old_ai = legacy_service(ServiceKind::Ai).to_owned();
    let new_sync = service(ServiceKind::Sync, profile);
    let new_ai = service(ServiceKind::Ai, profile);
    let app_data = profile.app_data.clone();
    let mut outcome = MigrationOutcome::default();
    let mut local_device = profile.local_device().map(str::to_owned);
    let sync_device_name = sync_device_item_name(&app_data);
    let mut items = collect_items(vault, profile, &sync_device_name)?;
    items.sort();
    items.dedup();
    for (kind, name) in items {
        let (old_service, new_service) = match kind {
            ServiceKind::Sync => (&old_sync, &new_sync),
            ServiceKind::Ai => (&old_ai, &new_ai),
        };
        let old = vault.read(kind, old_service, &name)?;
        let old_present = old.as_deref().is_some_and(|value| !value.is_empty());
        if old_present {
            let value = old.as_deref().expect("present");
            vault.write(kind, new_service, &name, value)?;
            let back = vault.read(kind, new_service, &name)?;
            if back.as_deref().map(String::as_str) != Some(value.as_str()) {
                return Err(credential_error("credential_migration_verify"));
            }
            vault.delete(kind, old_service, &name)?;
            if kind == ServiceKind::Sync && name == LOCAL_DEVICE_ITEM {
                local_device = device_id_from_item(value);
            }
            continue;
        }
        if old.is_some() {
            // An empty item is a deleted one on stores that overwrite.
            let _ = vault.delete(kind, old_service, &name);
        }
        let new = vault.read(kind, new_service, &name)?;
        let new_present = new.as_deref().is_some_and(|value| !value.is_empty());
        if new_present {
            // We moved it earlier and were interrupted before clearing the
            // old item or saving `migrated`.
            if kind == ServiceKind::Sync && name == LOCAL_DEVICE_ITEM {
                local_device = device_id_from_item(new.as_deref().expect("present"));
            }
            continue;
        }
        match kind {
            ServiceKind::Sync if sync_device_name.as_deref() == Some(name.as_str()) => {
                outcome.sync_lost = true;
            }
            ServiceKind::Sync if name == LOCAL_DEVICE_ITEM => {
                outcome.local_lost = true;
            }
            ServiceKind::Ai => outcome.ai_lost.push(name),
            ServiceKind::Sync => {}
        }
    }
    profile.set_migrated(local_device);
    profile.save()?;
    Ok(outcome)
}

fn collect_items(
    vault: &dyn CredentialVault,
    profile: &Profile,
    sync_device_name: &Option<String>,
) -> Result<Vec<(ServiceKind, String)>> {
    let app_data = &profile.app_data;
    let old_sync = legacy_service(ServiceKind::Sync);
    let new_sync = service(ServiceKind::Sync, profile);
    let mut items = Vec::new();
    if let Some(device_name) = sync_device_name {
        items.push((ServiceKind::Sync, device_name.clone()));
        let old = vault.read(ServiceKind::Sync, old_sync, device_name)?;
        let old_present = old.as_deref().is_some_and(|value| !value.is_empty());
        let text = if old_present {
            old
        } else {
            vault.read(ServiceKind::Sync, &new_sync, device_name)?
        };
        if let Some(text) = text.as_deref().filter(|value| !value.is_empty()) {
            let device = device_id_from_item(text)
                .ok_or_else(|| credential_error("credential_migration_device"))?;
            for name in account_head_items(&device) {
                items.push((ServiceKind::Sync, name));
            }
        }
    }
    if app_data.join("orb-grants.json").exists() {
        items.push((ServiceKind::Sync, LOCAL_DEVICE_ITEM.to_owned()));
    }
    for reference in ai_references(app_data) {
        items.push((ServiceKind::Ai, reference));
    }
    Ok(items)
}

fn sync_device_item_name(app_data: &Path) -> Option<String> {
    let bytes = std::fs::read(app_data.join("sync-account.json")).ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let server = value.get("server")?.as_str()?;
    let digest = blake3::hash(server.as_bytes()).to_hex();
    Some(format!("noura.sync.v2.device.{}", &digest[..32]))
}

fn account_head_items(device: &str) -> [String; 4] {
    [
        format!("noura.sync.v2.journal-key.{device}"),
        format!("noura.sync.v2.own-account-head.{device}"),
        format!("noura.sync.v2.account-refusals.{device}"),
        format!("noura.sync.v2.alerts-seen.{device}"),
    ]
}

fn ai_references(app_data: &Path) -> Vec<String> {
    let mut refs = Vec::new();
    for file in ["ai/providers.json", "ai.json"] {
        let path = app_data.join(file);
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            tracing::warn!(path = %path.display(), "an AI settings file didn't parse during credential migration");
            continue;
        };
        collect_provider_refs(&value, &mut refs);
    }
    if let Ok(bytes) = std::fs::read(app_data.join("ai/web.json"))
        && let Ok(value) = serde_json::from_slice::<Value>(&bytes)
    {
        for key in ["braveSearchKey", "brave_search_key"] {
            if let Some(reference) = value.get(key).and_then(Value::as_str) {
                refs.push(reference.to_owned());
            }
        }
    }
    refs
}

fn collect_provider_refs(value: &Value, refs: &mut Vec<String>) {
    match value {
        Value::Array(entries) => {
            for entry in entries {
                collect_provider_refs(entry, refs);
            }
        }
        Value::Object(map) => {
            if let Some(reference) = map
                .get("credentialRef")
                .or_else(|| map.get("credential_ref"))
                .and_then(Value::as_str)
            {
                refs.push(reference.to_owned());
            }
            if let Some(providers) = map.get("providers") {
                collect_provider_refs(providers, refs);
            }
        }
        _ => {}
    }
}

/// The device ID a stored local-device item names, if its signing seed
/// parses.
fn device_id_from_item(text: &str) -> Option<String> {
    let value: Value = serde_json::from_str(text).ok()?;
    let signing_seed = value.get("signing_seed")?.as_str()?;
    let bytes: [u8; 32] = from_hex(signing_seed)?.try_into().ok()?;
    let signing = SigningKey::from_seed(&SecretKey(bytes));
    Some(device_id(&signing.public()).to_hex())
}

/// Record on this profile's sync-account file that the migration lost its
/// device, so Settings > Sync shows "Sign in to sync again."
pub(crate) fn mark_sync_signed_out(app_data: &Path) {
    let path = app_data.join("sync-account.json");
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let Ok(mut value) = serde_json::from_slice::<Value>(&bytes) else {
        return;
    };
    let Some(object) = value.as_object_mut() else {
        return;
    };
    object.insert("signInAgain".to_owned(), Value::Bool(true));
    let Ok(bytes) = serde_json::to_vec_pretty(&value) else {
        return;
    };
    if let Err(error) = crate::durable_settings::write(&path, &bytes) {
        tracing::warn!(%error, "the migration sign-in note wasn't saved");
    }
}

/// A copy of [`MemoryVault`] that fails its next operation once, for
/// migration interruption tests.
#[cfg(any(test, feature = "test-hooks"))]
pub struct FaultyVault {
    inner: Arc<MemoryVault>,
    fail_at: Mutex<Option<usize>>,
    count: Mutex<usize>,
}

#[cfg(any(test, feature = "test-hooks"))]
impl FaultyVault {
    pub fn new(inner: Arc<MemoryVault>) -> Self {
        Self {
            inner,
            fail_at: Mutex::new(None),
            count: Mutex::new(0),
        }
    }

    /// Fail the `nth` (1-based) operation from now, once.
    pub fn fail_on(&self, nth: usize) {
        *self.fail_at.lock().unwrap_or_else(PoisonError::into_inner) = Some(nth);
        *self.count.lock().unwrap_or_else(PoisonError::into_inner) = 0;
    }

    pub fn clear_failure(&self) {
        *self.fail_at.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    fn check(&self, operation: &str) -> Result<()> {
        let mut count = self.count.lock().unwrap_or_else(PoisonError::into_inner);
        *count += 1;
        let mut fail_at = self.fail_at.lock().unwrap_or_else(PoisonError::into_inner);
        if *fail_at == Some(*count) {
            *fail_at = None;
            return Err(credential_error(operation));
        }
        Ok(())
    }
}

#[cfg(any(test, feature = "test-hooks"))]
impl CredentialVault for FaultyVault {
    fn read(
        &self,
        kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        self.check("credential_migration_read")?;
        self.inner.read(kind, service, reference)
    }

    fn write(&self, kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()> {
        self.check("credential_migration_write")?;
        self.inner.write(kind, service, reference, value)
    }

    fn delete(&self, kind: ServiceKind, service: &str, reference: &str) -> Result<()> {
        self.check("credential_migration_delete")?;
        self.inner.delete(kind, service, reference)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering::SeqCst;

    use super::*;

    /// A store that takes as much per item as Windows does, and fails the
    /// writes after `writes_left`.
    struct Small {
        inner: MemoryVault,
        writes_left: std::sync::atomic::AtomicUsize,
    }

    impl CredentialVault for Small {
        fn read(&self, kind: ServiceKind, s: &str, r: &str) -> Result<Option<Zeroizing<String>>> {
            self.inner.read(kind, s, r)
        }

        fn write(&self, kind: ServiceKind, s: &str, r: &str, value: &str) -> Result<()> {
            let left = self.writes_left.load(SeqCst);
            if left == 0 || value.encode_utf16().count() * 2 > 2_560 {
                return Err(credential_error("ai_credential_set"));
            }
            self.writes_left.store(left - 1, SeqCst);
            self.inner.write(kind, s, r, value)
        }

        fn delete(&self, kind: ServiceKind, s: &str, r: &str) -> Result<()> {
            self.inner.delete(kind, s, r)
        }
    }

    #[test]
    fn a_long_secret_is_kept_in_pieces_that_go_with_it() {
        let vault = Small {
            inner: MemoryVault::new(),
            writes_left: usize::MAX.into(),
        };
        let items = || vault.inner.values_for("s").len();
        let read = || pieces::read(&vault, "s", "key").unwrap();
        let long = "aé🔑".repeat(2_000);
        let longer = "b".repeat(9_001);
        for value in ["short", &long, &longer, "noura-pieces:0:2", &long, "short"] {
            pieces::write(&vault, "s", "key", value).unwrap();
            assert_eq!(read().unwrap().as_str(), value);
        }
        assert_eq!(items(), 1, "a short one leaves no piece behind");

        // Interrupted, the old secret stays whole.
        pieces::write(&vault, "s", "key", &long).unwrap();
        let before = items();
        for writes in 0..9 {
            vault.writes_left.store(writes, SeqCst);
            if pieces::write(&vault, "s", "key", &longer).is_err() {
                assert_eq!(read().unwrap().as_str(), long);
                assert_eq!(items(), before);
            }
        }
        vault.writes_left.store(usize::MAX, SeqCst);
        pieces::delete(&vault, "s", "key").unwrap();
        assert_eq!((read(), items()), (None, 0));
    }

    #[test]
    fn memory_credentials_keep_replace_and_forget_secrets() {
        let store = MemoryCredentials::new();
        CredentialStore::set(&store, "credential_1", "first").unwrap();
        CredentialStore::set(&store, "credential_1", "second").unwrap();
        assert_eq!(
            CredentialStore::get(&store, "credential_1").unwrap(),
            "second"
        );
        CredentialStore::delete(&store, "credential_1").unwrap();
        CredentialStore::delete(&store, "credential_1").unwrap();
        let error = CredentialStore::get(&store, "credential_1").unwrap_err();
        assert_eq!(error.code, "credential_store_error");
        assert!(!error.message.contains("second"));
    }

    #[test]
    fn profiles_add_their_id_to_each_service_name() {
        let dir = tempfile::tempdir().unwrap();
        let profile = Profile::open(dir.path()).unwrap();
        assert_eq!(
            service(ServiceKind::Sync, &profile),
            format!("org.noura.sync.v2.{}", profile.id())
        );
        assert_eq!(
            service(ServiceKind::Ai, &profile),
            format!("org.noura.ai.{}", profile.id())
        );
    }
}
