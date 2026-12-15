//! Where AI provider keys live. The app keeps them in the operating
//! system's credential store, and tests keep them in memory, so no key
//! ever lands in a file Noura writes.

use std::{collections::HashMap, sync::Mutex};

use zeroize::Zeroizing;

use crate::{CoreError, ErrorCategory, Result};

/// The credential store's service name for AI provider keys.
const AI_SERVICE: &str = "org.noura.ai";

/// A store of secrets by reference. Noura writes only the reference to
/// its settings; the secret stays in the store.
pub trait CredentialStore: Send + Sync {
    /// Keep `secret` under `reference`, replacing what it held.
    fn set(&self, reference: &str, secret: &str) -> Result<()>;

    /// The secret under `reference`.
    fn get(&self, reference: &str) -> Result<String>;

    /// Forget the secret under `reference`. Forgetting one that isn't
    /// there succeeds.
    fn delete(&self, reference: &str) -> Result<()>;
}

/// The operating system's credential store: Keychain on macOS, the Data
/// Protection Keychain on iOS, Credential Manager on Windows and the Secret
/// Service on Linux.
pub struct SystemCredentials;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl CredentialStore for SystemCredentials {
    fn set(&self, reference: &str, secret: &str) -> Result<()> {
        keyring::Entry::new(AI_SERVICE, reference)
            .and_then(|entry| entry.set_password(secret))
            .map_err(|_| credential_error("ai_credential_set"))
    }

    fn get(&self, reference: &str) -> Result<String> {
        keyring::Entry::new(AI_SERVICE, reference)
            .and_then(|entry| entry.get_password())
            .map_err(|_| credential_error("ai_credential_get"))
    }

    fn delete(&self, reference: &str) -> Result<()> {
        match keyring::Entry::new(AI_SERVICE, reference).and_then(|entry| entry.delete_credential())
        {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(credential_error("ai_credential_delete")),
        }
    }
}

#[cfg(target_os = "ios")]
impl CredentialStore for SystemCredentials {
    fn set(&self, reference: &str, secret: &str) -> Result<()> {
        crate::device_keychain::ios::write(AI_SERVICE, reference, secret.as_bytes())
            .map_err(|_| credential_error("ai_credential_set"))
    }

    fn get(&self, reference: &str) -> Result<String> {
        let bytes = crate::device_keychain::ios::read(AI_SERVICE, reference)
            .map_err(|_| credential_error("ai_credential_get"))?
            .ok_or_else(|| credential_error("ai_credential_get"))?;
        String::from_utf8(bytes).map_err(|_| credential_error("ai_credential_get"))
    }

    fn delete(&self, reference: &str) -> Result<()> {
        crate::device_keychain::ios::delete(AI_SERVICE, reference)
            .map_err(|_| credential_error("ai_credential_delete"))
    }
}

#[cfg(target_os = "android")]
impl CredentialStore for SystemCredentials {
    fn set(&self, _reference: &str, _secret: &str) -> Result<()> {
        Err(credential_error("ai_credential_set"))
    }

    fn get(&self, _reference: &str) -> Result<String> {
        Err(credential_error("ai_credential_get"))
    }

    fn delete(&self, _reference: &str) -> Result<()> {
        Ok(())
    }
}

/// Secrets kept in memory for as long as the store lives, as tests and
/// systems without a credential store use.
#[derive(Default)]
pub struct MemoryCredentials {
    secrets: Mutex<HashMap<String, String>>,
}

impl MemoryCredentials {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every secret the store holds, for tests that look for them.
    pub fn secrets(&self) -> Vec<String> {
        self.secrets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .cloned()
            .collect()
    }
}

impl CredentialStore for MemoryCredentials {
    fn set(&self, reference: &str, secret: &str) -> Result<()> {
        self.secrets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(reference.to_owned(), secret.to_owned());
        Ok(())
    }

    fn get(&self, reference: &str) -> Result<String> {
        self.secrets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(reference)
            .cloned()
            .ok_or_else(|| credential_error("ai_credential_get"))
    }

    fn delete(&self, reference: &str) -> Result<()> {
        self.secrets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(reference);
        Ok(())
    }
}

/// Device secrets in memory, for tests and clients without a credential
/// store. Nothing survives the value.
#[derive(Default)]
pub struct MemorySecrets {
    secrets: Mutex<HashMap<String, String>>,
}

impl MemorySecrets {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SyncCredentials for MemorySecrets {
    fn read(&self, reference: &str) -> Result<Zeroizing<String>> {
        self.read_optional(reference)?
            .ok_or_else(|| credential_error("sync_credential_get"))
    }

    fn write(&self, reference: &str, value: &str) -> Result<()> {
        self.secrets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(reference.to_owned(), value.to_owned());
        Ok(())
    }

    fn read_optional(&self, reference: &str) -> Result<Option<Zeroizing<String>>> {
        Ok(self
            .secrets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(reference)
            .cloned()
            .map(Zeroizing::new))
    }

    fn delete(&self, reference: &str) -> Result<()> {
        self.secrets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(reference);
        Ok(())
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_credentials_keep_replace_and_forget_secrets() {
        let store = MemoryCredentials::new();
        store.set("credential_1", "first").unwrap();
        store.set("credential_1", "second").unwrap();
        assert_eq!(store.get("credential_1").unwrap(), "second");
        store.delete("credential_1").unwrap();
        store.delete("credential_1").unwrap();
        let error = store.get("credential_1").unwrap_err();
        assert_eq!(error.code, "credential_store_error");
        assert!(!error.message.contains("second"));
    }
}
