//! A profile gets a stable ID before any credential access, and a copied
//! app data folder starts fresh with a new ID.

#![allow(clippy::result_large_err)]

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use local_core::credentials::{CredentialVault, ServiceKind, service};
use local_core::profile::{PREVIOUS_PROFILE_FILE, PROFILE_FILE};
use local_core::{CoreError, ErrorCategory, MemoryVault, ProfileKeys, Result};
use zeroize::Zeroizing;

/// A credential vault that fails if anything touches it before the
/// profile file is on disk.
struct GuardedVault {
    inner: MemoryVault,
    app_data: PathBuf,
    touched: AtomicUsize,
}

impl GuardedVault {
    fn new(app_data: &Path) -> Self {
        Self {
            inner: MemoryVault::new(),
            app_data: app_data.to_owned(),
            touched: AtomicUsize::new(0),
        }
    }

    fn check(&self) -> Result<()> {
        self.touched.fetch_add(1, Ordering::SeqCst);
        if !self.app_data.join(PROFILE_FILE).exists() {
            return Err(CoreError::new(
                "credential_before_profile",
                ErrorCategory::Credential,
                "the credential store was touched before profile.json reached disk",
                "test",
            ));
        }
        Ok(())
    }
}

impl CredentialVault for GuardedVault {
    fn read(
        &self,
        kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        self.check()?;
        self.inner.read(kind, service, reference)
    }

    fn write(&self, kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()> {
        self.check()?;
        self.inner.write(kind, service, reference, value)
    }

    fn delete(&self, kind: ServiceKind, service: &str, reference: &str) -> Result<()> {
        self.check()?;
        self.inner.delete(kind, service, reference)
    }
}

fn lock_dir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn creates_a_stable_id() {
    let app_data = tempfile::tempdir().unwrap();
    let lock = lock_dir();
    let vault = Arc::new(GuardedVault::new(app_data.path()));
    let keys =
        ProfileKeys::open_with_lock_dir(app_data.path(), vault.clone(), lock.path().to_owned())
            .unwrap();
    let profile = keys.profile();
    assert_eq!(profile.id().len(), 26);
    assert!(
        profile
            .id()
            .bytes()
            .all(|b: u8| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b)),
        "base32 raw lower"
    );
    let on_disk: serde_json::Value =
        serde_json::from_slice(&std::fs::read(app_data.path().join(PROFILE_FILE)).unwrap())
            .unwrap();
    assert_eq!(on_disk["version"], 1);
    assert_eq!(on_disk["id"], profile.id());
    assert_eq!(on_disk["migrated"], false);
    assert_eq!(on_disk["local_device"], serde_json::Value::Null);
    assert_eq!(
        on_disk["folder"],
        std::fs::canonicalize(app_data.path())
            .unwrap()
            .to_string_lossy()
            .as_ref()
    );
    assert_eq!(
        vault.touched.load(Ordering::SeqCst),
        0,
        "opening the profile reads no credential"
    );

    // The ID survives a relaunch before and after the first migration.
    let reopened =
        ProfileKeys::open_with_lock_dir(app_data.path(), vault.clone(), lock.path().to_owned())
            .unwrap();
    assert_eq!(reopened.profile().id(), profile.id());
    assert_eq!(vault.touched.load(Ordering::SeqCst), 0);
    reopened.ensure_migrated().unwrap();
    assert!(reopened.profile().migrated());
    let third =
        ProfileKeys::open_with_lock_dir(app_data.path(), vault.clone(), lock.path().to_owned())
            .unwrap();
    assert_eq!(third.profile().id(), profile.id());
    assert!(third.profile().migrated());

    // A credential access after the profile is on disk succeeds through
    // the guarded store.
    let credentials = third.credentials();
    credentials.set("credential_test", "secret").unwrap();
    assert_eq!(credentials.get("credential_test").unwrap(), "secret");
    assert!(vault.touched.load(Ordering::SeqCst) > 0);
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn a_copied_folder_starts_fresh() {
    let source = tempfile::tempdir().unwrap();
    let lock = lock_dir();
    let vault = Arc::new(MemoryVault::new());
    let keys =
        ProfileKeys::open_with_lock_dir(source.path(), vault.clone(), lock.path().to_owned())
            .unwrap();
    keys.ensure_migrated().unwrap();
    let old_id = keys.profile().id().to_owned();
    let old_ai = service(ServiceKind::Ai, &keys.profile());
    let old_sync = service(ServiceKind::Sync, &keys.profile());
    let credentials = keys.credentials();
    credentials.set("credential_copied", "secret").unwrap();
    keys.secrets()
        .write("noura.device.local", r#"{"signing_seed":"aa"}"#)
        .unwrap();
    // Legacy items that a copied folder must never claim either.
    vault.put("org.noura.ai", "credential_legacy", "legacy-secret");
    vault.put("org.noura.sync.v2", "noura.device.local", "legacy-local");
    assert_eq!(
        vault.get(&old_ai, "credential_copied").as_deref(),
        Some("secret")
    );
    assert_eq!(
        vault.get(&old_sync, "noura.device.local").as_deref(),
        Some(r#"{"signing_seed":"aa"}"#)
    );
    let old_profile_bytes = std::fs::read(source.path().join(PROFILE_FILE)).unwrap();
    std::fs::write(
        source.path().join("sync-account.json"),
        r#"{"server":"https://sync.example.com"}"#,
    )
    .unwrap();
    std::fs::create_dir_all(source.path().join("ai")).unwrap();
    std::fs::write(
        source.path().join("ai/providers.json"),
        r#"[{"credentialRef":"credential_copied"}]"#,
    )
    .unwrap();
    std::fs::write(source.path().join("orb-grants.json"), b"{}").unwrap();

    let copy = tempfile::tempdir().unwrap();
    copy_folder(source.path(), copy.path());
    let copied =
        ProfileKeys::open_with_lock_dir(copy.path(), vault.clone(), lock.path().to_owned())
            .unwrap();
    let fresh = copied.profile();
    assert_ne!(fresh.id(), old_id);
    assert_eq!(fresh.id().len(), 26);
    assert!(
        fresh.migrated(),
        "a copy claims nothing, so it starts migrated"
    );
    assert_eq!(fresh.local_device(), None);
    assert_eq!(
        std::fs::read(copy.path().join(PREVIOUS_PROFILE_FILE)).unwrap(),
        old_profile_bytes
    );
    let new_ai = service(ServiceKind::Ai, &fresh);
    let new_sync = service(ServiceKind::Sync, &fresh);
    assert!(vault.values_for(&new_ai).is_empty());
    assert!(vault.values_for(&new_sync).is_empty());
    assert_eq!(
        copied
            .credentials()
            .get_optional("credential_copied")
            .unwrap(),
        None
    );
    assert_eq!(
        copied
            .secrets()
            .read_optional("noura.device.local")
            .unwrap()
            .as_deref(),
        None
    );
    // The old profile's and the legacy items are untouched.
    assert_eq!(
        vault.get(&old_ai, "credential_copied").as_deref(),
        Some("secret")
    );
    assert_eq!(
        vault.get("org.noura.ai", "credential_legacy").as_deref(),
        Some("legacy-secret")
    );
    assert_eq!(
        vault
            .get("org.noura.sync.v2", "noura.device.local")
            .as_deref(),
        Some("legacy-local")
    );
}
