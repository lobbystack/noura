//! Migration of a profile's old credential items, including interruption
//! and two processes migrating at once.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};

use fs2::FileExt as _;
use local_core::credentials::{CredentialVault, FaultyVault, ServiceKind, service};
use local_core::{CoreError, ErrorCategory, MemoryVault, Profile, ProfileKeys, Result};
use sync_protocol::crypto::SigningKey;
use sync_protocol::ids::device_id;
use sync_protocol::types::{SecretKey, to_hex};
use zeroize::Zeroizing;

const SERVER: &str = "https://sync.example.com";

fn keys(seed: u8) -> (String, String, String) {
    let signing_seed = [seed; 32];
    let hpke_seed = [!seed; 32];
    let signing = SigningKey::from_seed(&SecretKey(signing_seed));
    let device = device_id(&signing.public()).to_hex();
    (to_hex(&signing_seed), to_hex(&hpke_seed), device)
}

fn device_item_name(server: &str) -> String {
    let digest = blake3::hash(server.as_bytes()).to_hex();
    format!("noura.sync.v2.device.{}", &digest[..32])
}

struct OldItems {
    items: Vec<(ServiceKind, String, String)>,
    local_device: String,
}

fn seed_old_items(vault: &dyn CredentialVault, app_data: &Path, seed: u8) -> OldItems {
    std::fs::create_dir_all(app_data.join("ai")).unwrap();
    std::fs::write(
        app_data.join("sync-account.json"),
        format!(r#"{{"server":"{SERVER}"}}"#),
    )
    .unwrap();
    let (signing_seed, hpke_seed, device) = keys(seed);
    let device_item = device_item_name(SERVER);
    let device_value = format!(
        r#"{{"server":"{SERVER}","account":"{}","signing_seed":"{signing_seed}","hpke_seed":"{hpke_seed}","session_token":"session-{seed}","reference_head":null}}"#,
        "ab".repeat(16)
    );
    let four: [(&str, String); 4] = [
        ("journal-key", format!("journal-key-{seed}")),
        ("own-account-head", format!("own-head-{seed}")),
        ("account-refusals", format!("refusals-{seed}")),
        ("alerts-seen", format!("alerts-{seed}")),
    ];
    let local_value = format!(r#"{{"signing_seed":"{signing_seed}","hpke_seed":"{hpke_seed}"}}"#);
    let providers = r#"[
        {"credentialRef":"credential_aaaaaaaa-1111-4111-8111-111111111111"},
        {"credentialRef":"credential_bbbbbbbb-2222-4222-8222-222222222222"}
    ]"#;
    std::fs::write(app_data.join("ai/providers.json"), providers).unwrap();
    std::fs::write(
        app_data.join("ai/web.json"),
        r#"{"version":2,"enabled":true,"braveSearchKey":"credential_cccccccc-3333-4333-8333-333333333333"}"#,
    )
    .unwrap();
    std::fs::write(app_data.join("orb-grants.json"), b"{}").unwrap();
    let mut items = Vec::new();
    items.push((ServiceKind::Sync, device_item.clone(), device_value));
    for (suffix, value) in four {
        items.push((
            ServiceKind::Sync,
            format!("noura.sync.v2.{suffix}.{device}"),
            value,
        ));
    }
    items.push((
        ServiceKind::Sync,
        "noura.device.local".to_owned(),
        local_value,
    ));
    for reference in [
        "credential_aaaaaaaa-1111-4111-8111-111111111111",
        "credential_bbbbbbbb-2222-4222-8222-222222222222",
        "credential_cccccccc-3333-4333-8333-333333333333",
    ] {
        items.push((
            ServiceKind::Ai,
            reference.to_owned(),
            format!("secret-{reference}"),
        ));
    }
    for (kind, name, value) in &items {
        vault
            .write(
                *kind,
                local_core::credentials::legacy_service(*kind),
                name,
                value,
            )
            .unwrap();
    }
    // Items this profile does not name must never move.
    vault
        .write(
            ServiceKind::Ai,
            "org.noura.ai",
            "credential_dddddddd-4444-4444-8444-444444444444",
            "unrelated-ai",
        )
        .unwrap();
    vault
        .write(
            ServiceKind::Sync,
            "org.noura.sync.v2",
            "noura.sync.v2.unrelated",
            "unrelated-sync",
        )
        .unwrap();
    OldItems {
        items,
        local_device: device,
    }
}

#[test]
fn migration_claims_named_items() {
    let app_data = tempfile::tempdir().unwrap();
    let lock = tempfile::tempdir().unwrap();
    let vault = Arc::new(MemoryVault::new());
    let old = seed_old_items(&*vault, app_data.path(), 0x42);
    let keys =
        ProfileKeys::open_with_lock_dir(app_data.path(), vault.clone(), lock.path().to_owned())
            .unwrap();
    keys.ensure_migrated().unwrap();
    let profile = keys.profile();
    assert!(profile.migrated());
    assert_eq!(profile.local_device(), Some(old.local_device.as_str()));
    let new_ai = service(ServiceKind::Ai, &profile);
    let new_sync = service(ServiceKind::Sync, &profile);
    for (kind, name, value) in &old.items {
        let (old_service, new_service) = match kind {
            ServiceKind::Sync => ("org.noura.sync.v2", new_sync.as_str()),
            ServiceKind::Ai => ("org.noura.ai", new_ai.as_str()),
            ServiceKind::CalDav => continue,
        };
        assert_eq!(vault.get(old_service, name), None, "old {name} deleted");
        assert_eq!(
            vault.get(new_service, name).as_deref(),
            Some(value.as_str()),
            "new {name} matches"
        );
        let got = match kind {
            ServiceKind::Sync => keys
                .secrets()
                .read_optional(name)
                .unwrap()
                .map(|value| value.to_string()),
            ServiceKind::Ai => keys.credentials().get_optional(name).unwrap(),
            ServiceKind::CalDav => continue,
        };
        assert_eq!(got.as_deref(), Some(value.as_str()), "read back {name}");
    }
    assert_eq!(
        vault
            .get(
                "org.noura.ai",
                "credential_dddddddd-4444-4444-8444-444444444444"
            )
            .as_deref(),
        Some("unrelated-ai")
    );
    assert_eq!(
        vault
            .get("org.noura.sync.v2", "noura.sync.v2.unrelated")
            .as_deref(),
        Some("unrelated-sync")
    );
    assert!(
        vault
            .get(&new_ai, "credential_dddddddd-4444-4444-8444-444444444444")
            .is_none()
    );
    assert!(vault.get(&new_sync, "noura.sync.v2.unrelated").is_none());
}

fn fresh_fixture() -> (
    tempfile::TempDir,
    tempfile::TempDir,
    Arc<MemoryVault>,
    OldItems,
) {
    let app_data = tempfile::tempdir().unwrap();
    let lock = tempfile::tempdir().unwrap();
    let vault = Arc::new(MemoryVault::new());
    let old = seed_old_items(&*vault, app_data.path(), 0x24);
    (app_data, lock, vault, old)
}

fn assert_migrated(app_data: &Path, vault: &MemoryVault, old: &OldItems) {
    let profile: Profile = Profile::open(app_data).unwrap();
    assert!(profile.migrated());
    let new_ai = service(ServiceKind::Ai, &profile);
    let new_sync = service(ServiceKind::Sync, &profile);
    for (kind, name, value) in &old.items {
        let (old_service, new_service) = match kind {
            ServiceKind::Sync => ("org.noura.sync.v2", new_sync.as_str()),
            ServiceKind::Ai => ("org.noura.ai", new_ai.as_str()),
            ServiceKind::CalDav => continue,
        };
        assert_eq!(vault.get(old_service, name), None);
        assert_eq!(
            vault.get(new_service, name).as_deref(),
            Some(value.as_str())
        );
    }
    assert_eq!(
        vault
            .get(
                "org.noura.ai",
                "credential_dddddddd-4444-4444-8444-444444444444"
            )
            .as_deref(),
        Some("unrelated-ai")
    );
    assert_eq!(
        vault
            .get("org.noura.sync.v2", "noura.sync.v2.unrelated")
            .as_deref(),
        Some("unrelated-sync")
    );
}

#[test]
fn interrupted_migration_finishes() {
    // Fail each store operation of a migration in turn, then let the next
    // launch finish. The loop stops once fail_at passes the last operation.
    let mut failed_somewhere = 0usize;
    for fail_at in 1..=200 {
        let (app_data, lock, inner, old) = fresh_fixture();
        let vault = Arc::new(FaultyVault::new(inner.clone()));
        vault.fail_on(fail_at);
        let keys =
            ProfileKeys::open_with_lock_dir(app_data.path(), vault.clone(), lock.path().to_owned())
                .unwrap();
        let result = keys.ensure_migrated();
        if result.is_ok() {
            // Past the end of the migration's operations.
            assert_migrated(app_data.path(), &inner, &old);
            break;
        }
        failed_somewhere += 1;
        assert!(!Profile::open(app_data.path()).unwrap().migrated());
        vault.clear_failure();
        keys.ensure_migrated().expect("the next launch finishes");
        assert_migrated(app_data.path(), &inner, &old);
        // One item under the new service and none under the old, no
        // duplicate anywhere.
        for (kind, name, value) in &old.items {
            let profile = Profile::open(app_data.path()).unwrap();
            let new_service = service(*kind, &profile);
            let old_service = local_core::credentials::legacy_service(*kind);
            assert_eq!(inner.get(old_service, name), None);
            assert_eq!(
                inner.get(&new_service, name).as_deref(),
                Some(value.as_str())
            );
        }
    }
    assert!(
        failed_somewhere >= 3,
        "the store failed at each step in turn"
    );
}

/// A credential vault stored as one file per item, with a lock file, for
/// the two-process migration test.
struct FileVault {
    root: PathBuf,
}

impl FileVault {
    fn new(root: PathBuf) -> Self {
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn lock(&self) -> std::fs::File {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.root.join("vault.lock"))
            .unwrap();
        file.lock_exclusive().unwrap();
        file
    }

    fn path(&self, service: &str, reference: &str) -> PathBuf {
        let key = format!("{service}\n{reference}");
        self.root
            .join(format!("{}.item", blake3::hash(key.as_bytes()).to_hex()))
    }

    fn entries(&self) -> BTreeMap<(String, String), String> {
        let _lock = self.lock();
        let mut entries = BTreeMap::new();
        for entry in std::fs::read_dir(&self.root).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("item") {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            let split = bytes.iter().position(|b| *b == b'\n').unwrap();
            let service = String::from_utf8(bytes[..split].to_vec()).unwrap();
            let rest = &bytes[split + 1..];
            let split = rest.iter().position(|b| *b == b'\n').unwrap();
            let reference = String::from_utf8(rest[..split].to_vec()).unwrap();
            let value = String::from_utf8(rest[split + 1..].to_vec()).unwrap();
            entries.insert((service, reference), value);
        }
        entries
    }
}

impl CredentialVault for FileVault {
    fn read(
        &self,
        _kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        let _lock = self.lock();
        let path = self.path(service, reference);
        let Ok(bytes) = std::fs::read(path) else {
            return Ok(None);
        };
        let prefix = format!("{service}\n{reference}\n");
        let value = String::from_utf8(bytes).unwrap();
        let value = value
            .strip_prefix(&prefix)
            .expect("item encodes its service and name")
            .to_owned();
        Ok(Some(Zeroizing::new(value)))
    }

    fn write(&self, _kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()> {
        let _lock = self.lock();
        let path = self.path(service, reference);
        let temp = path.with_extension("tmp");
        std::fs::write(&temp, format!("{service}\n{reference}\n{value}")).map_err(|error| {
            CoreError::new(
                "test_vault",
                ErrorCategory::Filesystem,
                error.to_string(),
                "write",
            )
        })?;
        std::fs::rename(temp, path).map_err(|error| {
            CoreError::new(
                "test_vault",
                ErrorCategory::Filesystem,
                error.to_string(),
                "write",
            )
        })?;
        Ok(())
    }

    fn delete(&self, _kind: ServiceKind, service: &str, reference: &str) -> Result<()> {
        let _lock = self.lock();
        let path = self.path(service, reference);
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(CoreError::new(
                "test_vault",
                ErrorCategory::Filesystem,
                error.to_string(),
                "delete",
            )),
        }
    }
}

/// The child side of the two-process migration test. Without its test
/// environment it does nothing.
#[test]
fn concurrent_migration_child() {
    let Ok(root) = std::env::var("NOURA_TEST_MIGRATION_VAULT") else {
        return;
    };
    let app_data = PathBuf::from(std::env::var("NOURA_TEST_MIGRATION_APP_DATA").unwrap());
    let lock_dir = PathBuf::from(std::env::var("NOURA_TEST_MIGRATION_LOCK_DIR").unwrap());
    let ready_dir = PathBuf::from(std::env::var("NOURA_TEST_MIGRATION_READY_DIR").unwrap());
    let id = std::env::var("NOURA_TEST_MIGRATION_ID").unwrap();
    let vault = Arc::new(FileVault::new(PathBuf::from(root)));
    let keys =
        ProfileKeys::open_with_lock_dir(&app_data, vault, lock_dir).expect("the profile opens");
    std::fs::write(ready_dir.join(&id), b"ready").unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ready_dir.join("go").exists() {
        assert!(
            Instant::now() < deadline,
            "the parent never started the migration"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    keys.ensure_migrated().expect("the migration finishes");
}

#[test]
fn concurrent_migration_claims_once() {
    let root = tempfile::tempdir().unwrap();
    let vault_dir = root.path().join("vault");
    let vault = FileVault::new(vault_dir.clone());
    let app_a = root.path().join("app-a");
    let app_b = root.path().join("app-b");
    std::fs::create_dir_all(&app_a).unwrap();
    std::fs::create_dir_all(&app_b).unwrap();
    let old_a = seed_old_items(&vault, &app_a, 0x33);
    let old_b = seed_old_items(&vault, &app_b, 0x33);
    // Both profiles name the same old device, AI keys and local device.
    for (left, right) in old_a.items.iter().zip(&old_b.items) {
        assert_eq!(left, right);
    }
    let lock_dir = root.path().join("lock");
    std::fs::create_dir_all(&lock_dir).unwrap();
    let ready_dir = root.path().join("ready");
    std::fs::create_dir_all(&ready_dir).unwrap();
    let exe = std::env::current_exe().unwrap();
    let spawn = |app_data: &Path, id: &str| {
        Command::new(&exe)
            .args([
                "--exact",
                "credentials::concurrent_migration_child",
                "--nocapture",
            ])
            .env("NOURA_TEST_MIGRATION_VAULT", &vault_dir)
            .env("NOURA_TEST_MIGRATION_APP_DATA", app_data)
            .env("NOURA_TEST_MIGRATION_LOCK_DIR", &lock_dir)
            .env("NOURA_TEST_MIGRATION_READY_DIR", &ready_dir)
            .env("NOURA_TEST_MIGRATION_ID", id)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap()
    };
    let mut child_a = spawn(&app_a, "a");
    let mut child_b = spawn(&app_b, "b");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !(ready_dir.join("a").exists() && ready_dir.join("b").exists()) {
        assert!(
            Instant::now() < deadline,
            "the child processes never started"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    std::fs::write(ready_dir.join("go"), b"go").unwrap();
    assert!(child_a.wait().unwrap().success(), "child a migrated");
    assert!(child_b.wait().unwrap().success(), "child b migrated");

    let profile_a = Profile::open(&app_a).unwrap();
    let profile_b = Profile::open(&app_b).unwrap();
    assert!(profile_a.migrated() && profile_b.migrated());
    assert_ne!(profile_a.id(), profile_b.id());
    let new_a_ai = service(ServiceKind::Ai, &profile_a);
    let new_a_sync = service(ServiceKind::Sync, &profile_a);
    let new_b_ai = service(ServiceKind::Ai, &profile_b);
    let new_b_sync = service(ServiceKind::Sync, &profile_b);
    let entries = vault.entries();
    for (kind, name, value) in &old_a.items {
        let old_service = local_core::credentials::legacy_service(*kind);
        assert_eq!(
            entries.get(&(old_service.to_owned(), name.clone())),
            None,
            "old item {name} is claimed once and deleted"
        );
        let (a_service, b_service) = match kind {
            ServiceKind::Sync => (new_a_sync.as_str(), new_b_sync.as_str()),
            ServiceKind::Ai => (new_a_ai.as_str(), new_b_ai.as_str()),
            ServiceKind::CalDav => continue,
        };
        let in_a = entries
            .get(&(a_service.to_owned(), name.clone()))
            .map(String::as_str)
            == Some(value.as_str());
        let in_b = entries
            .get(&(b_service.to_owned(), name.clone()))
            .map(String::as_str)
            == Some(value.as_str());
        assert!(
            in_a ^ in_b,
            "exactly one profile claimed {name}: a={in_a}, b={in_b}"
        );
    }
}
