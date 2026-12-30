//! Credential names per app data folder: two profiles never share items,
//! migration claims only what a profile's app data names, and a locked
//! store creates no new keys.

#![allow(clippy::result_large_err)]

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use app_core::account::live::LiveAccount;
use app_core::account::{AccountBackend, AccountPhase, SIGN_IN_AGAIN};
use app_core::grants::{self, Identity, Pause};
use app_core::sync::account_heads::device_items;
use app_core::sync::device::{Joined, StoredDevice, device_item, join};
use app_core::sync::{KeptHeads, SyncService};
use app_core::{AiProviderInput, App};
use local_core::credentials::{CredentialVault, MemoryVault, ServiceKind, legacy_service, service};
use local_core::{
    AiFoundation, AiProviderConfig, CoreError, ErrorCategory, MemorySecrets, ProfileKeys, Result,
};
use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::types::{Id, SecretKey, to_hex};
use zeroize::Zeroizing;

use crate::support;
use crate::sync_support::Server;
use workspace_format::grants::{
    Account, DeviceId, Digest, Executors, Record, Scope, Signature, SignatureScheme, SignedRecord,
    Subject, grant_path,
};
use workspace_format::{ParsedMarkdown, orb::Orb};

const AI_REF: &str = "credential_aaaaaaaa-1111-4111-8111-111111111111";
const AI_KEY: &str = "sk-profile-a";

fn device_item_name(server: &str) -> String {
    let digest = blake3::hash(server.as_bytes()).to_hex();
    format!("noura.sync.v2.device.{}", &digest[..32])
}

fn account_head_names(device: &Id) -> [String; 4] {
    let hex = device.to_hex();
    [
        format!("noura.sync.v2.journal-key.{hex}"),
        format!("noura.sync.v2.own-account-head.{hex}"),
        format!("noura.sync.v2.account-refusals.{hex}"),
        format!("noura.sync.v2.alerts-seen.{hex}"),
    ]
}

fn keys(seed: u8) -> (DeviceKeys, String) {
    let keys = DeviceKeys::from_seeds(&SecretKey([seed; 32]), SecretKey([!seed; 32]));
    let item = format!(
        r#"{{"signing_seed":"{}","hpke_seed":"{}"}}"#,
        to_hex(&[seed; 32]),
        to_hex(&[!seed; 32])
    );
    (keys, item)
}

fn write_json(path: &Path, value: serde_json::Value) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
}

fn ai_provider(reference: Option<&str>) -> AiProviderConfig {
    AiProviderConfig {
        id: "cloud".to_owned(),
        kind: "openai".to_owned(),
        display_name: "Cloud".to_owned(),
        model: "gpt-test".to_owned(),
        endpoint: None,
        credential_ref: reference.map(str::to_owned),
        enabled: true,
        context_window: None,
        shown_models: Vec::new(),
        hidden_models: Vec::new(),
        key_state: None,
    }
}

fn lock_dir(parent: &Path) -> PathBuf {
    let dir = parent.join("credential-migration-lock");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_two_profiles(vault: Arc<dyn CredentialVault>, root: &Path) {
    let lock = lock_dir(root);
    let app_a = root.join("profile-a");
    let app_b = root.join("profile-b");
    std::fs::create_dir_all(&app_a).unwrap();
    std::fs::create_dir_all(&app_b).unwrap();
    let keys_a = ProfileKeys::open_with_lock_dir(&app_a, vault.clone(), lock.clone()).unwrap();
    let keys_b = ProfileKeys::open_with_lock_dir(&app_b, vault.clone(), lock.clone()).unwrap();
    keys_a.ensure_migrated().unwrap();
    keys_b.ensure_migrated().unwrap();
    let profile_a = keys_a.profile();
    let profile_b = keys_b.profile();
    assert!(profile_a.migrated() && profile_b.migrated());
    let ai_service_a = service(ServiceKind::Ai, &profile_a);
    let ai_service_b = service(ServiceKind::Ai, &profile_b);
    let sync_service_a = service(ServiceKind::Sync, &profile_a);
    let sync_service_b = service(ServiceKind::Sync, &profile_b);

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start_with_retention(
        10,
        sync_store::Retention::default(),
    ));
    let account = runtime.block_on(server.person("ada@example.com"));

    // Sign both in to the same server: each gets its own device and session.
    let signed_a = runtime.block_on(server.sign_in(account, &server.base));
    let joined_a = runtime
        .block_on(join(&signed_a, &*keys_a.secrets()))
        .expect("profile a joins");
    assert!(matches!(joined_a, Joined::First(_)));
    let signed_b = runtime.block_on(server.sign_in(account, &server.base));
    let joined_b = runtime
        .block_on(join(&signed_b, &*keys_b.secrets()))
        .expect("profile b enrolls");
    assert!(matches!(joined_b, Joined::NeedsApproval { .. }));
    let stored_a = StoredDevice::load(&*keys_a.secrets(), &server.base)
        .unwrap()
        .expect("profile a's device");
    let stored_b = StoredDevice::load(&*keys_b.secrets(), &server.base)
        .unwrap()
        .expect("profile b's device");
    let device_a = stored_a.keys().unwrap().device();
    let device_b = stored_b.keys().unwrap().device();
    assert_ne!(device_a, device_b, "different device IDs");
    assert_ne!(
        stored_a.session_token(),
        stored_b.session_token(),
        "different sessions"
    );
    assert_eq!(stored_a.session_token(), signed_a.session_token);
    assert_eq!(stored_b.session_token(), signed_b.session_token);

    // A grant each: signed by different keys.
    let identity_a = Identity::synced(
        account,
        stored_a.keys().unwrap(),
        &app_a.join("sync"),
        &*keys_a.secrets(),
    );
    let identity_b = Identity::synced(
        account,
        stored_b.keys().unwrap(),
        &app_b.join("sync"),
        &*keys_b.secrets(),
    );
    let signature_a = identity_a.signer.sign(b"grant");
    let signature_b = identity_b.signer.sign(b"grant");
    assert_ne!(
        identity_a.signer.public_key(),
        identity_b.signer.public_key()
    );
    assert_ne!(identity_a.signer.device(), identity_b.signer.device());
    assert_ne!(signature_a.bytes, signature_b.bytes);
    assert!(grants::verify_signature(
        &identity_a.signer.public_key(),
        b"grant",
        &signature_a
    ));
    assert!(grants::verify_signature(
        &identity_b.signer.public_key(),
        b"grant",
        &signature_b
    ));

    // Set an AI key in profile A, then copy its providers file into B.
    let providers_a = app_a.join("ai/providers.json");
    let foundation_a = AiFoundation::open_with(&providers_a, keys_a.credentials()).unwrap();
    foundation_a.save_provider(ai_provider(None)).unwrap();
    let reference_a = foundation_a.set_credential("cloud", AI_KEY).unwrap();
    assert!(foundation_a.has_credential(&reference_a).unwrap());
    let providers_b = app_b.join("ai/providers.json");
    std::fs::create_dir_all(providers_b.parent().unwrap()).unwrap();
    std::fs::copy(&providers_a, &providers_b).unwrap();
    let foundation_b = AiFoundation::open_with(&providers_b, keys_b.credentials()).unwrap();
    let provider_b = foundation_b.list_providers().unwrap().remove(0);
    assert_eq!(
        provider_b.credential_ref.as_deref(),
        Some(reference_a.as_str())
    );
    assert!(
        !foundation_b.has_credential(&reference_a).unwrap(),
        "the copied config finds no key in profile B"
    );
    assert_eq!(
        keys_b.credentials().get_optional(&reference_a).unwrap(),
        None
    );
    assert_eq!(keys_a.credentials().get(&reference_a).unwrap(), AI_KEY);
    assert_eq!(
        vault
            .read(ServiceKind::Ai, &ai_service_a, &reference_a)
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some(AI_KEY)
    );
    assert!(
        vault
            .read(ServiceKind::Ai, &ai_service_b, &reference_a)
            .unwrap()
            .is_none()
    );

    // Sign one out; the other stays signed in.
    let credentials_a = stored_a.credentials().unwrap().unwrap();
    let heads_a = KeptHeads::open(
        &app_a.join("sync").join(device_a.to_hex()),
        account,
        device_a,
        &*keys_a.secrets(),
    )
    .unwrap();
    let secrets_a = keys_a.secrets();
    let mut service_a = runtime
        .block_on(SyncService::connect(
            &server.base,
            credentials_a,
            heads_a,
            secrets_a.clone(),
        ))
        .unwrap();
    runtime
        .block_on(service_a.sign_out(&mut [], &[], &*secrets_a))
        .unwrap();
    assert!(
        StoredDevice::load(&*keys_a.secrets(), &server.base)
            .unwrap()
            .is_none(),
        "profile A signed out"
    );
    assert!(
        StoredDevice::load(&*keys_b.secrets(), &server.base)
            .unwrap()
            .is_some(),
        "profile B stays signed in"
    );
    assert!(
        vault
            .read(
                ServiceKind::Sync,
                &sync_service_b,
                &device_item(&server.base)
            )
            .unwrap()
            .is_some()
    );
    assert!(
        vault
            .read(
                ServiceKind::Sync,
                &sync_service_a,
                &device_item(&server.base)
            )
            .unwrap()
            .is_none()
    );

    // Clean up the items left in the real credential store.
    let _ = vault.delete(ServiceKind::Ai, &ai_service_a, &reference_a);
    let _ = vault.delete(ServiceKind::Ai, &ai_service_b, &reference_a);
    for (sync_service, device) in [(&sync_service_a, device_a), (&sync_service_b, device_b)] {
        let _ = vault.delete(ServiceKind::Sync, sync_service, &device_item(&server.base));
        for item in device_items(&device) {
            let _ = vault.delete(ServiceKind::Sync, sync_service, &item);
        }
        let _ = vault.delete(ServiceKind::Sync, sync_service, "noura.device.local");
    }
}

#[test]
fn two_profiles_side_by_side() {
    let root = tempfile::tempdir().unwrap();
    let vault = Arc::new(MemoryVault::new());
    run_two_profiles(vault, root.path());
}

/// The same test against the real stores, which only CI jobs with a
/// temporary keychain, Credential Manager or Secret Service enable.
#[test]
fn system_store_two_profiles() {
    if std::env::var("NOURA_CREDENTIAL_STORE_TEST").as_deref() != Ok("1") {
        eprintln!("skipped: NOURA_CREDENTIAL_STORE_TEST is not set");
        return;
    }
    let root = tempfile::tempdir().unwrap();
    run_two_profiles(Arc::new(local_core::SystemVault), root.path());
}
#[test]
fn a_copied_provider_settings_file_finds_no_key_in_another_profile() {
    let root = tempfile::tempdir().unwrap();
    let app_a = root.path().join("a");
    let app_b = root.path().join("b");
    std::fs::create_dir_all(&app_a).unwrap();
    std::fs::create_dir_all(&app_b).unwrap();
    let system = support::FakeSystem::new();
    let mut app = App::launch_with(&app_a, system.clone());
    let provider = app
        .save_ai_provider(AiProviderInput {
            id: None,
            name: "Cloud".to_owned(),
            kind: "openai".to_owned(),
            model: "gpt-test".to_owned(),
            endpoint: None,
            enabled: true,
            key: Some("sk-first-profile".to_owned()),
            context_window: None,
            shown_models: None,
            hidden_models: None,
        })
        .unwrap();
    assert!(app.ai_providers()[0].has_key);
    let providers = app_a.join("ai/providers.json");
    std::fs::create_dir_all(app_b.join("ai")).unwrap();
    std::fs::copy(&providers, app_b.join("ai/providers.json")).unwrap();
    app.close_window();

    let mut other = App::launch_with(&app_b, system.clone());
    let rows = other.ai_providers();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, provider);
    assert!(
        !rows[0].has_key,
        "the copied settings point at profile A's key, not profile B's"
    );
    let choice = other
        .ai_provider_choices()
        .into_iter()
        .find(|choice| choice.id == "openai")
        .unwrap();
    assert!(!choice.connected);
    // Entering the key again connects it for profile B.
    other
        .connect_ai_provider("openai", "sk-second-profile")
        .unwrap();
    assert!(other.ai_providers()[0].has_key);
    let store_a = std::fs::read_to_string(&providers).unwrap();
    let store_b = std::fs::read_to_string(app_b.join("ai/providers.json")).unwrap();
    assert_ne!(store_a, store_b);
    other.close_window();
}

fn test_orb() -> Orb {
    let bytes = support::orbs::orb_file(
        support::orbs::MEETINGS,
        "tools:\n- tasks__create\n",
        "Follow up.\n",
        "2026-11-01T10:00:00Z",
    );
    match workspace_format::parse_markdown(support::orbs::MEETINGS_FILE, &bytes) {
        ParsedMarkdown::Managed(object) => workspace_format::orb::read_orb(&object).unwrap(),
        other => panic!("{other:?}"),
    }
}

const WORKSPACE: &str = "workspace_01jd8x3k9q2m7v4c6b1n0p5r8a";

fn local_grant(orb: &Orb, key: &DeviceKeys, seq: u64) -> local_core::ConsentFile {
    let record = Record {
        workspace: WORKSPACE.to_owned(),
        subject: Subject::Orb {
            orb: orb.id.clone(),
            capabilities: Digest(orb.capabilities().hash()),
            allows: orb.capabilities(),
            executors: Executors::Any,
            time_zone: "UTC".to_owned(),
        },
        scope: Scope::Always,
        account: Account::Local,
        seq,
        signer: DeviceId(key.device().0),
    };
    let signature = Signature {
        scheme: SignatureScheme::Ed25519,
        bytes: key.signing().sign(&record.signed_bytes()).0.to_vec(),
    };
    local_core::ConsentFile {
        relative_path: grant_path(&orb.id, record.seq, &record.signer),
        bytes: SignedRecord { record, signature }.to_bytes(),
    }
}

#[test]
fn shared_device_goes_to_the_first() {
    let root = tempfile::tempdir().unwrap();
    let lock = lock_dir(root.path());
    let vault = Arc::new(MemoryVault::new());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start_with_retention(
        10,
        sync_store::Retention::default(),
    ));
    let account = runtime.block_on(server.person("ada@example.com"));

    // Before profiles, one device item served a server on this computer.
    let (old_keys, _old_local_item) = keys(0x51);
    let old_device = old_keys.device();
    let legacy_sync = MemorySecrets::with_service(vault.clone(), legacy_service(ServiceKind::Sync));
    let (_, old_local_item) = keys(0x51);
    vault.put(
        legacy_service(ServiceKind::Sync),
        "noura.device.local",
        &old_local_item,
    );
    let signed_in = runtime.block_on(server.sign_in(account, &server.base));
    let joined = runtime
        .block_on(join(&signed_in, &legacy_sync))
        .expect("the old device joins");
    assert!(matches!(joined, Joined::First(_)));
    let old_stored = StoredDevice::load(&legacy_sync, &server.base)
        .unwrap()
        .expect("the old stored device");
    assert_eq!(old_stored.keys().unwrap().device(), old_device);

    let app_a = root.path().join("first");
    let app_b = root.path().join("second");
    std::fs::create_dir_all(&app_a).unwrap();
    std::fs::create_dir_all(&app_b).unwrap();
    for app_data in [&app_a, &app_b] {
        write_json(
            &app_data.join("sync-account.json"),
            serde_json::json!({"server": server.base}),
        );
        write_json(
            &app_data.join("ai/providers.json"),
            serde_json::json!([ai_provider(Some(AI_REF))]),
        );
        std::fs::write(app_data.join("orb-grants.json"), b"{}").unwrap();
    }
    vault.put(legacy_service(ServiceKind::Ai), AI_REF, AI_KEY);

    let keys_a = ProfileKeys::open_with_lock_dir(&app_a, vault.clone(), lock.clone()).unwrap();
    let keys_b = ProfileKeys::open_with_lock_dir(&app_b, vault.clone(), lock.clone()).unwrap();
    keys_a.ensure_migrated().unwrap();
    assert!(!keys_a.migration_outcome().sync_lost);
    assert_eq!(
        keys_a.profile().local_device(),
        Some(old_device.to_hex().as_str())
    );
    assert_eq!(keys_a.credentials().get(AI_REF).unwrap(), AI_KEY);
    assert_eq!(
        StoredDevice::load(&*keys_a.secrets(), &server.base)
            .unwrap()
            .unwrap()
            .keys()
            .unwrap()
            .device(),
        old_device
    );

    keys_b.ensure_migrated().unwrap();
    assert!(keys_b.profile().migrated());
    assert!(keys_b.migration_outcome().sync_lost);
    assert!(
        StoredDevice::load(&*keys_b.secrets(), &server.base)
            .unwrap()
            .is_none()
    );
    assert_eq!(keys_b.credentials().get_optional(AI_REF).unwrap(), None);
    assert_eq!(
        keys_b.profile().local_device(),
        None,
        "the second profile lost the old local key"
    );
    let screen = {
        let account = LiveAccount::start(app_b.clone(), keys_b.secrets(), Arc::new(|_| Ok(())));
        let deadline = Instant::now() + Duration::from_secs(10);
        let screen = loop {
            let screen = account.screen();
            if screen.problem.as_deref() == Some(SIGN_IN_AGAIN) {
                break screen;
            }
            assert!(
                Instant::now() < deadline,
                "sign-in again never showed: {screen:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        };
        account.stop();
        screen
    };
    assert!(matches!(screen.phase, AccountPhase::SignedOut));
    assert_eq!(screen.problem.as_deref(), Some(SIGN_IN_AGAIN));

    // Profile B signs in again as a new device.
    let signed_b = runtime.block_on(server.sign_in(account, &server.base));
    let joined_b = runtime
        .block_on(join(&signed_b, &*keys_b.secrets()))
        .expect("profile B signs in again");
    assert!(matches!(joined_b, Joined::NeedsApproval { .. }));
    let new_stored = StoredDevice::load(&*keys_b.secrets(), &server.base)
        .unwrap()
        .unwrap();
    assert_ne!(new_stored.keys().unwrap().device(), old_device);
    assert_eq!(new_stored.session_token(), signed_b.session_token);

    // It makes a new local key when it first signs a grant.
    let new_local = grants::local_or_new_keys(&*keys_b.secrets()).unwrap();
    assert_ne!(new_local.device(), old_device);
    assert_eq!(
        keys_b.profile().local_device(),
        Some(new_local.device().to_hex().as_str())
    );
    // Orbs whose grants the old key signed wait for review once.
    let orb = test_orb();
    let old_grant = local_grant(&orb, &old_keys, 1);
    let new_identity = Identity::local(new_local.clone());
    let now = "2026-12-12T12:00:00Z".parse().unwrap();
    assert_eq!(
        grants::judge(
            std::slice::from_ref(&old_grant),
            &orb,
            &[WORKSPACE.to_owned()],
            &new_identity,
            None,
            now,
        ),
        Err(Pause::OtherAccount)
    );
    let new_grant = local_grant(&orb, &new_local, 1);
    assert!(
        grants::judge(
            std::slice::from_ref(&new_grant),
            &orb,
            &[WORKSPACE.to_owned()],
            &new_identity,
            None,
            now,
        )
        .is_ok()
    );

    // Profile A kept its device through all of it.
    assert_eq!(
        StoredDevice::load(&*keys_a.secrets(), &server.base)
            .unwrap()
            .unwrap()
            .keys()
            .unwrap()
            .device(),
        old_device
    );
}

/// A vault that refuses every operation while `locked` is set.
struct LockedVault {
    inner: Arc<MemoryVault>,
    locked: AtomicBool,
}

impl LockedVault {
    fn new(inner: Arc<MemoryVault>) -> Self {
        Self {
            inner,
            locked: AtomicBool::new(true),
        }
    }

    fn check(&self, operation: &str) -> Result<()> {
        if self.locked.load(Ordering::SeqCst) {
            return Err(CoreError::new(
                "credential_store_error",
                ErrorCategory::Credential,
                "the credential store is locked",
                operation,
            ));
        }
        Ok(())
    }
}

impl CredentialVault for LockedVault {
    fn read(
        &self,
        kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> Result<Option<Zeroizing<String>>> {
        self.check("read")?;
        self.inner.read(kind, service, reference)
    }

    fn write(&self, kind: ServiceKind, service: &str, reference: &str, value: &str) -> Result<()> {
        self.check("write")?;
        self.inner.write(kind, service, reference, value)
    }

    fn delete(&self, kind: ServiceKind, service: &str, reference: &str) -> Result<()> {
        self.check("delete")?;
        self.inner.delete(kind, service, reference)
    }
}

#[test]
fn a_locked_store_makes_no_new_keys() {
    let root = tempfile::tempdir().unwrap();
    let lock = lock_dir(root.path());
    let inner = Arc::new(MemoryVault::new());
    let vault = Arc::new(LockedVault::new(inner.clone()));
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start_with_retention(
        10,
        sync_store::Retention::default(),
    ));
    let account = runtime.block_on(server.person("ada@example.com"));
    let app_data = root.path().join("locked-profile");
    std::fs::create_dir_all(&app_data).unwrap();
    let (old_keys, old_local_item) = keys(0x62);
    let old_device = old_keys.device();
    let device_value = format!(
        r#"{{"server":"{}","account":"{}","signing_seed":"{}","hpke_seed":"{}","session_token":"old-session","reference_head":null}}"#,
        server.base,
        "ab".repeat(16),
        to_hex(&[0x62; 32]),
        to_hex(&[!0x62; 32])
    );
    write_json(
        &app_data.join("sync-account.json"),
        serde_json::json!({"server": server.base}),
    );
    write_json(
        &app_data.join("ai/providers.json"),
        serde_json::json!([ai_provider(Some(AI_REF))]),
    );
    std::fs::write(app_data.join("orb-grants.json"), b"{}").unwrap();
    let old_sync = legacy_service(ServiceKind::Sync);
    let old_ai = legacy_service(ServiceKind::Ai);
    let device_name = device_item_name(&server.base);
    inner.put(old_sync, &device_name, &device_value);
    for item in account_head_names(&old_device) {
        inner.put(old_sync, &item, "old-head");
    }
    inner.put(old_sync, "noura.device.local", &old_local_item);
    inner.put(old_ai, AI_REF, AI_KEY);

    let keys = ProfileKeys::open_with_lock_dir(&app_data, vault.clone(), lock.clone()).unwrap();
    let profile = keys.profile();
    let new_sync = service(ServiceKind::Sync, &profile);
    let new_ai = service(ServiceKind::Ai, &profile);

    assert!(keys.ensure_migrated().is_err());
    assert!(!keys.profile().migrated());
    assert!(
        grants::local_or_new_keys(&*keys.secrets()).is_err(),
        "a locked store creates no local key"
    );
    assert!(inner.get(&new_sync, "noura.device.local").is_none());
    let signed_in = runtime.block_on(server.sign_in(account, &server.base));
    assert!(
        runtime
            .block_on(join(&signed_in, &*keys.secrets()))
            .is_err(),
        "a locked store creates no device or session"
    );
    assert!(inner.get(&new_sync, &device_name).is_none());
    assert!(keys.credentials().set("credential_new", "secret").is_err());
    assert!(inner.get(&new_ai, "credential_new").is_none());

    // Once the store answers, migration finishes and the old items are
    // still there, without a new key.
    vault.locked.store(false, Ordering::SeqCst);
    keys.ensure_migrated().unwrap();
    assert!(keys.profile().migrated());
    assert_eq!(
        keys.secrets()
            .read_optional("noura.device.local")
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some(old_local_item.as_str())
    );
    let local = grants::local_or_new_keys(&*keys.secrets()).unwrap();
    assert_eq!(local.device(), old_device);
    let stored = StoredDevice::load(&*keys.secrets(), &server.base)
        .unwrap()
        .unwrap();
    assert_eq!(stored.keys().unwrap().device(), old_device);
    assert_eq!(stored.session_token(), "old-session");
    assert_eq!(keys.credentials().get(AI_REF).unwrap(), AI_KEY);

    // A fresh profile on a locked store gets no local key until the store
    // answers, and then gets exactly one.
    let fresh = root.path().join("fresh-profile");
    std::fs::create_dir_all(&fresh).unwrap();
    let fresh_vault = Arc::new(LockedVault::new(Arc::new(MemoryVault::new())));
    let fresh_keys = ProfileKeys::open_with_lock_dir(&fresh, fresh_vault.clone(), lock).unwrap();
    assert!(grants::local_or_new_keys(&*fresh_keys.secrets()).is_err());
    let fresh_sync = service(ServiceKind::Sync, &fresh_keys.profile());
    assert!(
        fresh_vault
            .inner
            .get(&fresh_sync, "noura.device.local")
            .is_none()
    );
    fresh_vault.locked.store(false, Ordering::SeqCst);
    let created = grants::local_or_new_keys(&*fresh_keys.secrets()).unwrap();
    assert_eq!(
        grants::local_or_new_keys(&*fresh_keys.secrets())
            .unwrap()
            .device(),
        created.device()
    );
}

/// A credential vault that blocks its first read until released, standing in
/// for a macOS keychain prompt at launch.
struct BlockingVault {
    inner: Arc<MemoryVault>,
    entered: std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>>,
    release: std::sync::Mutex<Option<std::sync::mpsc::Receiver<()>>>,
}

impl BlockingVault {
    fn new() -> (
        Arc<Self>,
        std::sync::mpsc::Receiver<()>,
        std::sync::mpsc::Sender<()>,
    ) {
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let vault = Arc::new(Self {
            inner: Arc::new(MemoryVault::new()),
            entered: std::sync::Mutex::new(Some(entered_tx)),
            release: std::sync::Mutex::new(Some(release_rx)),
        });
        (vault, entered_rx, release_tx)
    }

    fn wait_once(&self) {
        if let Some(entered) = self.entered.lock().unwrap().take() {
            let _ = entered.send(());
        }
        if let Some(release) = self.release.lock().unwrap().take() {
            let _ = release.recv_timeout(Duration::from_secs(5));
        }
    }
}

impl CredentialVault for BlockingVault {
    fn read(
        &self,
        kind: ServiceKind,
        service: &str,
        reference: &str,
    ) -> local_core::Result<Option<zeroize::Zeroizing<String>>> {
        self.wait_once();
        self.inner.read(kind, service, reference)
    }

    fn write(
        &self,
        kind: ServiceKind,
        service: &str,
        reference: &str,
        value: &str,
    ) -> local_core::Result<()> {
        self.inner.write(kind, service, reference, value)
    }

    fn delete(&self, kind: ServiceKind, service: &str, reference: &str) -> local_core::Result<()> {
        self.inner.delete(kind, service, reference)
    }
}

struct BlockingVaultSystem {
    vault: Arc<dyn CredentialVault>,
    lock_dir: PathBuf,
}

impl app_core::System for BlockingVaultSystem {
    fn has_trash(&self) -> bool {
        app_core::NoSystem.has_trash()
    }

    fn trash(&self, path: &Path) -> std::io::Result<()> {
        app_core::NoSystem.trash(path)
    }

    fn reveal(&self, path: &Path) -> std::io::Result<()> {
        app_core::NoSystem.reveal(path)
    }

    fn open_folder(&self, path: &Path) -> std::io::Result<()> {
        app_core::NoSystem.open_folder(path)
    }

    fn open_terminal(&self, path: &Path) -> std::io::Result<()> {
        app_core::NoSystem.open_terminal(path)
    }

    fn copy_text(&self, text: &str) {
        app_core::NoSystem.copy_text(text);
    }

    fn open_url(&self, url: &str) -> std::io::Result<()> {
        app_core::NoSystem.open_url(url)
    }

    fn open_file(&self, path: &Path) -> std::io::Result<()> {
        app_core::NoSystem.open_file(path)
    }

    fn credential_vault(&self) -> Arc<dyn CredentialVault> {
        self.vault.clone()
    }

    fn credential_migration_lock_dir(&self) -> Option<PathBuf> {
        Some(self.lock_dir.clone())
    }
}

/// Launching `App` must never block the UI thread while a keychain prompt
/// waits during credential migration, and reading `app.profile()` must stay
/// non-blocking too.
#[test]
fn launch_does_not_block_on_a_keychain_prompt_during_migration() {
    let root = tempfile::tempdir().unwrap();
    let app_data = root.path().join("app-data");
    let lock_dir = root.path().join("lock");
    std::fs::create_dir_all(&app_data).unwrap();
    // Write a remembered server so migration actually reads the vault.
    write_json(
        &app_data.join("sync-account.json"),
        serde_json::json!({"server": "https://sync.noura.app"}),
    );

    let (vault, entered, release) = BlockingVault::new();
    let system = Arc::new(BlockingVaultSystem { vault, lock_dir });

    let started = Instant::now();
    let app = app_core::App::launch_with(&app_data, system);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "launch blocked on keychain migration: {:?}",
        started.elapsed()
    );

    // Wait for the background migration thread to hit the blocking keychain
    // prompt, then verify `app.profile()` still returns without blocking.
    entered
        .recv_timeout(Duration::from_secs(5))
        .expect("background migration started");
    let profile_check = Instant::now();
    let _ = app.profile();
    assert!(
        profile_check.elapsed() < Duration::from_millis(500),
        "reading profile blocked while keychain prompt was active"
    );

    // Release the keychain prompt and verify migration completes cleanly.
    let _ = release.send(());
    let deadline = Instant::now() + Duration::from_secs(5);
    while !app.profile().migrated() {
        assert!(Instant::now() < deadline, "migration never completed");
        std::thread::sleep(Duration::from_millis(10));
    }
}
