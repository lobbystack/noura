//! Device-signed grants for Orbs (ADR 0009): the Orb's file declares what
//! it may do, and one of your devices consents by signing a grant that
//! records the capabilities it approves. Grants are workspace files under
//! `.noura/grants/<orb-id>/`, which sync carries, and every device that
//! runs an Orb checks the Orb's grant before each run.
//!
//! You never see a grant being made. The device you work on signs one
//! when you create an Orb or change what it may do, and once for each Orb
//! a workspace held before grants existed. An Orb waits for review only
//! when its file asks for more than its grant allows and none of your
//! devices signed for that, as after another member's edit, an edit in
//! another app, or the Orb's own doing.
//!
//! A grant counts only when a device of your own account signed it and
//! that device is still active in the account chain this device verified
//! and keeps, or, for a device without sync, when this device signed it.
//! The newest grant, by its `seq`, decides; this device remembers the
//! highest `seq` it accepted per Orb, so a deleted grant or an older one
//! restored from a backup never revives consent. A file that asks for no
//! more than the grant allows runs, so narrowing an Orb never pauses it.
//! Changes to its instructions, memory, `AGENTS.md` or skills change no
//! capability, whoever makes them, so they never pause it.
//!
//! The signing key is the device's sync card key, kept only in the
//! credential store. A device without sync makes the same kind of key and
//! keeps it there, and its card uses that key once it signs in. Signing
//! goes through [`RecordSigner`], so a key of another scheme, such as a
//! phone's P-256 key, can sign the same records later.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use jiff::Timestamp;
use local_core::{SyncCredentials, WorkspaceEngine};
use serde::{Deserialize, Serialize};
use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::types::{Id, Key, SecretKey, from_hex, to_hex};
use workspace_format::{
    grants::{
        Account, DeviceId, Digest, Executors, Record, Scope, Signature, SignatureScheme,
        SignedRecord, Subject, grant_folder, grant_path,
    },
    orb::{ApprovalMode, Capabilities, Orb},
};
use zeroize::Zeroizing;

use crate::sync::{
    account_heads::{OwnCard, own_cards},
    device::StoredDevice,
};

/// The credential store item that holds the key of a device that never
/// turned on sync. Its card uses the same key once it signs in.
pub const LOCAL_DEVICE_ITEM: &str = "noura.device.local";

/// The file in the app's data folder that keeps the highest `seq` this
/// device accepted for each Orb's grant.
pub const MARKS_FILE: &str = "orb-grants.json";

/// How long this device trusts what it read of its identity before it
/// reads the credential store again.
const IDENTITY_TTL: Duration = Duration::from_secs(30);
/// How long a failed credential store read is cached so background checks
/// don't keep prompting after a denial.
const IDENTITY_FAILURE_TTL: Duration = Duration::from_secs(300);

/// A key that signs consent records for this device.
pub trait RecordSigner: Send + Sync {
    /// The device whose key it is.
    fn device(&self) -> DeviceId;
    /// The key's public half, in its scheme's encoding.
    fn public_key(&self) -> Vec<u8>;
    /// Signs `message`.
    fn sign(&self, message: &[u8]) -> Signature;
}

/// A device's Ed25519 card key.
struct CardKey(DeviceKeys);

impl RecordSigner for CardKey {
    fn device(&self) -> DeviceId {
        DeviceId(self.0.device().0)
    }

    fn public_key(&self) -> Vec<u8> {
        self.0.signing().public().0.to_vec()
    }

    fn sign(&self, message: &[u8]) -> Signature {
        Signature {
            scheme: SignatureScheme::Ed25519,
            bytes: self.0.signing().sign(message).0.to_vec(),
        }
    }
}

/// Whether `signature` over `message` verifies under `public` in the
/// signature's scheme. Ed25519 checks with `verify_strict`.
pub fn verify_signature(public: &[u8], message: &[u8], signature: &Signature) -> bool {
    match signature.scheme {
        SignatureScheme::Ed25519 => {
            let (Ok(public), Ok(bytes)) = (
                <[u8; 32]>::try_from(public),
                <[u8; 64]>::try_from(signature.bytes.as_slice()),
            ) else {
                return false;
            };
            sync_protocol::crypto::verify(
                &Key(public),
                message,
                &sync_protocol::types::Signature(bytes),
            )
            .is_ok()
        }
        // P-256 signatures from Secure Enclave / StrongBox are parsed and
        // carried in consent records, and rejected here until ADR 0012's
        // `approval_key` account link certifies the key.
        SignatureScheme::P256 => false,
    }
}

/// A device of your account, as the chain this device verified lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub device: DeviceId,
    pub public_key: Vec<u8>,
    /// Whether it's active at the head this device keeps.
    pub active: bool,
}

/// Who this device is, for consent records: its account, its signing key
/// and the devices of its account that it knows.
#[derive(Clone)]
pub struct Identity {
    pub account: Account,
    pub signer: Arc<dyn RecordSigner>,
    /// Your account's cards from the chain this device verified and keeps.
    /// Empty for a device without sync.
    pub cards: Vec<Card>,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Identity")
            .field("account", &self.account)
            .field("device", &self.signer.device())
            .field("cards", &self.cards)
            .finish()
    }
}

impl Identity {
    /// A device without sync, with `keys`.
    pub fn local(keys: DeviceKeys) -> Self {
        Self {
            account: Account::Local,
            signer: Arc::new(CardKey(keys)),
            cards: Vec::new(),
        }
    }

    /// A device of `account` with `keys`, and the cards of the own-account
    /// chain it keeps in `heads_dir`. When it lists none yet, as before the
    /// device's first sync with this version, it knows only itself.
    pub fn synced(
        account: Id,
        keys: DeviceKeys,
        heads_dir: &Path,
        secrets: &dyn SyncCredentials,
    ) -> Self {
        let device = keys.device();
        let cards = own_cards(heads_dir, &device, secrets)
            .unwrap_or_else(|| {
                vec![OwnCard {
                    device,
                    signing_public: keys.signing().public(),
                    active: true,
                }]
            })
            .into_iter()
            .map(|card| Card {
                device: DeviceId(card.device.0),
                public_key: card.signing_public.0.to_vec(),
                active: card.active,
            })
            .collect();
        Self {
            account: Account::Synced(account.0),
            signer: Arc::new(CardKey(keys)),
            cards,
        }
    }

    /// A device of `account` with `keys` that knows `cards` of its
    /// account.
    pub fn with_cards(account: Account, keys: DeviceKeys, cards: Vec<Card>) -> Self {
        Self {
            account,
            signer: Arc::new(CardKey(keys)),
            cards,
        }
    }

    /// This device.
    pub fn device(&self) -> DeviceId {
        self.signer.device()
    }
}

/// Why something failed with consent records, for the person who sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantError(pub String);

impl std::fmt::Display for GrantError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

fn keychain_failed(error: impl std::fmt::Display) -> GrantError {
    tracing::warn!(%error, "this device's signing key can't be read or kept");
    GrantError("Noura can't reach this computer's key in the system's credential store.".into())
}

#[derive(Serialize, Deserialize)]
struct StoredKeys {
    signing_seed: String,
    hpke_seed: String,
}

/// The keys of a device without sync, if it made them.
pub fn local_keys(secrets: &dyn SyncCredentials) -> Result<Option<DeviceKeys>, GrantError> {
    let Some(text) = secrets
        .read_optional(LOCAL_DEVICE_ITEM)
        .map_err(keychain_failed)?
        .filter(|text| !text.is_empty())
    else {
        return Ok(None);
    };
    let stored: StoredKeys = serde_json::from_str(&text).map_err(keychain_failed)?;
    let seed = |text: &str| {
        from_hex(text)
            .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
            .map(SecretKey)
            .ok_or_else(|| keychain_failed("a stored seed doesn't parse"))
    };
    let signing = Zeroizing::new(seed(&stored.signing_seed)?);
    Ok(Some(DeviceKeys::from_seeds(
        &signing,
        seed(&stored.hpke_seed)?,
    )))
}

/// The keys of a device without sync: the ones it keeps, or new ones it
/// keeps from now on.
pub fn local_or_new_keys(secrets: &dyn SyncCredentials) -> Result<DeviceKeys, GrantError> {
    if let Some(keys) = local_keys(secrets)? {
        return Ok(keys);
    }
    let keys = DeviceKeys::generate().map_err(keychain_failed)?;
    keep_local_keys(secrets, &keys)?;
    Ok(keys)
}

/// Keep `keys` as the keys of this device without sync.
pub fn keep_local_keys(secrets: &dyn SyncCredentials, keys: &DeviceKeys) -> Result<(), GrantError> {
    let stored = Zeroizing::new(
        serde_json::to_string(&StoredKeys {
            signing_seed: to_hex(keys.signing().seed().expose()),
            hpke_seed: to_hex(keys.hpke_seed().expose()),
        })
        .map_err(keychain_failed)?,
    );
    secrets
        .write(LOCAL_DEVICE_ITEM, &stored)
        .map_err(keychain_failed)
}

/// This device's identity: the sync device the credential store holds for
/// the server the app remembers, once it joined its account's chain, or
/// else the key of a device without sync.
pub fn identity(app_data: &Path, secrets: &dyn SyncCredentials) -> Result<Identity, GrantError> {
    let server = std::fs::read(app_data.join(crate::account::live::ACCOUNT_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| value["server"].as_str().map(str::to_owned))
        .unwrap_or_else(|| crate::account::live::DEFAULT_SERVER.to_owned());
    let stored = StoredDevice::load(secrets, &server).map_err(keychain_failed)?;
    if let Some(stored) = stored.filter(|stored| stored.reference_head.is_some()) {
        let keys = stored.keys().map_err(keychain_failed)?;
        let heads = app_data.join("sync").join(keys.device().to_hex());
        return Ok(Identity::synced(stored.account, keys, &heads, secrets));
    }
    Ok(Identity::local(local_or_new_keys(secrets)?))
}

/// Why an Orb waits for review instead of running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    /// No grant names it.
    Missing,
    /// Its file asks for more than the grant allows.
    Widened,
    /// The grant comes from a device of another account.
    OtherAccount,
    /// Your account removed the device that signed the grant.
    RemovedDevice,
    /// A device this one doesn't know yet signed the grant; sync may bring
    /// its card.
    UnknownDevice,
    /// The grant's signature doesn't verify.
    BadSignature,
    /// The grant's time ran out, at this time.
    Expired(Timestamp),
    /// The grant names other devices to run it.
    NotHere,
    /// You revoked it, as Stop all Orbs does.
    Revoked,
    /// The newest grant is older than one this device accepted, as after a
    /// deleted grant or an older file restored.
    Older,
    /// This device's signing key couldn't be read from the operating system's
    /// credential store (e.g. locked keychain or denied access).
    KeyUnavailable,
}

impl Pause {
    /// A short code for logs and tests.
    pub fn code(self) -> &'static str {
        match self {
            Self::Missing => "grant_missing",
            Self::Widened => "grant_widened",
            Self::OtherAccount => "grant_other_account",
            Self::RemovedDevice => "grant_removed_device",
            Self::UnknownDevice => "grant_unknown_device",
            Self::BadSignature => "grant_bad_signature",
            Self::Expired(_) => "grant_expired",
            Self::NotHere => "grant_not_here",
            Self::Revoked => "grant_revoked",
            Self::Older => "grant_older",
            Self::KeyUnavailable => "grant_key_unavailable",
        }
    }

    /// One sentence that says why, for the Orb's panel and its review
    /// sheet (English default).
    pub fn reason(self) -> &'static str {
        self.reason_in(crate::i18n::Lang::En)
    }

    /// One sentence that says why, localized for `lang`.
    pub fn reason_in(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::Missing => lang.pick(
                "Not approved yet.",
                "Pas encore approuvé.",
                "Aún no aprobado.",
            ),
            Self::Widened => lang.pick(
                "Someone changed what it can do.",
                "Ses autorisations ont changé.",
                "Sus permisos cambiaron.",
            ),
            Self::OtherAccount => lang.pick(
                "Someone outside your account approved it.",
                "Une personne hors de votre compte l'a approuvé.",
                "Alguien fuera de tu cuenta lo aprobó.",
            ),
            Self::RemovedDevice => lang.pick(
                "A device you removed approved it.",
                "Un appareil retiré l'a approuvé.",
                "Un dispositivo que quitaste lo aprobó.",
            ),
            Self::UnknownDevice => lang.pick(
                "An unrecognized device approved this.",
                "Un appareil non reconnu a approuvé ceci.",
                "Un dispositivo no reconocido aprobó esto.",
            ),
            Self::BadSignature => lang.pick(
                "Its approval doesn't check out.",
                "Son approbation est invalide.",
                "Su aprobación no es válida.",
            ),
            Self::Expired(_) => lang.pick(
                "Your approval ended.",
                "Votre approbation a expiré.",
                "Tu aprobación venció.",
            ),
            Self::NotHere => lang.pick(
                "It isn't set to run on this computer.",
                "Il n'est pas configuré pour tourner sur cet ordinateur.",
                "No está configurado para ejecutarse en este equipo.",
            ),
            Self::Revoked => lang.pick("You stopped it.", "Vous l'avez arrêté.", "Lo detuviste."),
            Self::Older => lang.pick(
                "An older copy replaced its approval.",
                "Une copie plus ancienne a remplacé son approbation.",
                "Una copia anterior reemplazó su aprobación.",
            ),
            Self::KeyUnavailable => lang.pick(
                "Couldn't read this device's signing key. Unlock your credential store and try again.",
                "Impossible de lire la clé de signature de cet appareil. Déverrouillez votre trousseau et réessayez.",
                "No se pudo leer la clave de firma de este dispositivo. Desbloquea tu almacén de credenciales e inténtalo de nuevo.",
            ),
        }
    }

    /// How strongly a failing record's reason speaks when no record counts.
    fn weight(self) -> u8 {
        match self {
            Self::RemovedDevice => 4,
            Self::OtherAccount => 3,
            Self::UnknownDevice => 2,
            Self::BadSignature => 1,
            _ => 0,
        }
    }
}

/// The grant this device accepted last for one Orb.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub seq: u64,
    /// BLAKE3 of the grant file's bytes, so another record at the same
    /// `seq` doesn't count.
    #[serde(with = "hex32")]
    pub file: [u8; 32],
}

mod hex32 {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&sync_protocol::types::to_hex(value))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[u8; 32], D::Error> {
        let text = String::deserialize(deserializer)?;
        sync_protocol::types::from_hex(&text)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or_else(|| serde::de::Error::custom("not 32 hex bytes"))
    }
}

/// The highest grant this device accepted for each Orb of each workspace,
/// and the workspaces whose Orbs from before grants it adopted, kept in
/// the app's data folder.
#[derive(Debug, Default)]
pub struct Marks {
    path: Option<PathBuf>,
    kept: KeptMarks,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct KeptMarks {
    #[serde(default)]
    marks: BTreeMap<String, Mark>,
    #[serde(default)]
    adopted: std::collections::BTreeSet<String>,
}

fn mark_key(workspace: &str, orb: &str) -> String {
    format!("{workspace}|{orb}")
}

impl Marks {
    /// The marks kept in `app_data`. A file that doesn't parse keeps none,
    /// and the next accepted grant writes it again.
    pub fn load(app_data: &Path) -> Self {
        let path = app_data.join(MARKS_FILE);
        let kept = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path: Some(path),
            kept,
        }
    }

    /// Marks that live only in memory, for tests.
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// The mark of the Orb `orb` in `workspace`.
    pub fn get(&self, workspace: &str, orb: &str) -> Option<Mark> {
        self.kept.marks.get(&mark_key(workspace, orb)).copied()
    }

    /// Raise the mark of the Orb `orb` to `mark`, and keep it on disk.
    pub fn raise(&mut self, workspace: &str, orb: &str, mark: Mark) -> Result<(), GrantError> {
        let key = mark_key(workspace, orb);
        if self
            .kept
            .marks
            .get(&key)
            .is_some_and(|kept| kept.seq >= mark.seq)
        {
            return Ok(());
        }
        self.kept.marks.insert(key, mark);
        self.save()
    }

    /// Whether this device adopted `workspace`'s Orbs from before grants.
    pub fn adopted(&self, workspace: &str) -> bool {
        self.kept.adopted.contains(workspace)
    }

    /// Note that this device adopted `workspace`'s Orbs.
    pub fn adopt(&mut self, workspace: &str) -> Result<(), GrantError> {
        if self.kept.adopted.insert(workspace.to_owned()) {
            self.save()?;
        }
        Ok(())
    }

    fn save(&self) -> Result<(), GrantError> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let bytes = serde_json::to_vec_pretty(&self.kept).map_err(keychain_failed)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(keychain_failed)?;
        }
        local_core::write_device_settings(path, &bytes).map_err(|error| {
            tracing::warn!(%error, "the Orb grant marks weren't saved");
            GrantError("Noura couldn't save that on this computer.".into())
        })
    }
}

/// A grant that counts for an Orb, or why the Orb waits for review.
pub type Verdict = Result<Mark, Pause>;

/// The verdict on one record of `orb`'s folder: its seq and file hash when
/// its signer counts for `identity`, or why it doesn't.
fn judge_record(
    signed: &SignedRecord,
    bytes: &[u8],
    identity: &Identity,
) -> Result<(u64, [u8; 32]), Pause> {
    let record = &signed.record;
    let message = record.signed_bytes();
    let public = match (record.account, identity.account) {
        (Account::Local, _) => {
            if record.signer != identity.device() {
                return Err(Pause::OtherAccount);
            }
            identity.signer.public_key()
        }
        (Account::Synced(signed_by), Account::Synced(ours)) if signed_by == ours => {
            let Some(card) = identity
                .cards
                .iter()
                .find(|card| card.device == record.signer)
            else {
                return Err(Pause::UnknownDevice);
            };
            if !card.active {
                return Err(Pause::RemovedDevice);
            }
            card.public_key.clone()
        }
        _ => return Err(Pause::OtherAccount),
    };
    if !verify_signature(&public, &message, &signed.signature) {
        return Err(Pause::BadSignature);
    }
    Ok((record.seq, *blake3::hash(bytes).as_bytes()))
}

/// Judges the grants of `orb`, read from `files`, for the device
/// `identity` in the workspace that `workspaces` name at `now`, against `mark`, the newest grant
/// this device accepted before. Returns the grant that counts, which the
/// caller keeps as the new mark, or why the Orb waits.
pub fn judge(
    files: &[local_core::ConsentFile],
    orb: &Orb,
    workspaces: &[String],
    identity: &Identity,
    mark: Option<Mark>,
    now: Timestamp,
) -> Verdict {
    let mut counted: Option<(u64, [u8; 32], SignedRecord)> = None;
    let mut failed = Pause::Missing;
    for file in files {
        let Ok(signed) = SignedRecord::parse(&file.bytes) else {
            failed = pick(failed, Pause::BadSignature);
            continue;
        };
        let names_orb =
            matches!(&signed.record.subject, Subject::Orb { orb: named, .. } if *named == orb.id);
        if !names_orb || !workspaces.contains(&signed.record.workspace) {
            failed = pick(failed, Pause::BadSignature);
            continue;
        }
        match judge_record(&signed, &file.bytes, identity) {
            Ok((seq, hash)) => {
                let newer = counted
                    .as_ref()
                    .is_none_or(|(best, best_hash, _)| (seq, hash) > (*best, *best_hash));
                if newer {
                    counted = Some((seq, hash, signed));
                }
            }
            Err(pause) => failed = pick(failed, pause),
        }
    }
    let Some((seq, hash, signed)) = counted else {
        return Err(failed);
    };
    if let Some(mark) = mark
        && (seq < mark.seq || (seq == mark.seq && hash != mark.file))
    {
        return Err(Pause::Older);
    }
    let Subject::Orb {
        allows, executors, ..
    } = &signed.record.subject
    else {
        return Err(Pause::BadSignature);
    };
    match signed.record.scope {
        Scope::Revoked => return Err(Pause::Revoked),
        Scope::Until(until) if until <= now => return Err(Pause::Expired(until)),
        _ => {}
    }
    if !orb.capabilities().fits_within(allows) {
        return Err(Pause::Widened);
    }
    if !executors.includes(&identity.device()) {
        return Err(Pause::NotHere);
    }
    Ok(Mark { seq, file: hash })
}

/// What the newest grant of `orb` that counts for `identity` allows, if
/// any grant counts at all, whether or not the file fits within it.
pub fn newest_allowed(
    files: &[local_core::ConsentFile],
    orb: &Orb,
    workspaces: &[String],
    identity: &Identity,
) -> Option<Capabilities> {
    files
        .iter()
        .filter_map(|file| {
            let signed = SignedRecord::parse(&file.bytes).ok()?;
            let Subject::Orb {
                orb: named, allows, ..
            } = &signed.record.subject
            else {
                return None;
            };
            if *named != orb.id
                || !workspaces.contains(&signed.record.workspace)
                || signed.record.scope == Scope::Revoked
            {
                return None;
            }
            let (seq, hash) = judge_record(&signed, &file.bytes, identity).ok()?;
            Some(((seq, hash), allows.clone()))
        })
        .max_by(|left, right| left.0.cmp(&right.0))
        .map(|(_, allows)| allows)
}

/// The call approval `file` holds, when it reads, sits in the folder of
/// the run it names, names one of `workspaces`, and a device of
/// `identity`'s account signed it.
pub fn verified_call_approval(
    file: &local_core::ConsentFile,
    workspaces: &[String],
    identity: &Identity,
) -> Option<Record> {
    let signed = SignedRecord::parse(&file.bytes).ok()?;
    let Subject::Call { run, call, .. } = &signed.record.subject else {
        return None;
    };
    let in_place = file.relative_path == workspace_format::grants::approval_path(run, call);
    (in_place
        && workspaces.contains(&signed.record.workspace)
        && judge_record(&signed, &file.bytes, identity).is_ok())
    .then_some(signed.record)
}

/// Signs your approval of a call, `subject`, for `scope` as `identity`,
/// in the workspace named `workspace`, and writes it to its run's folder
/// in the workspace `engine` opens.
pub fn sign_call_approval(
    engine: &WorkspaceEngine,
    workspace: &str,
    subject: Subject,
    scope: Scope,
    identity: &Identity,
) -> Result<(), GrantError> {
    let Subject::Call { run, call, .. } = &subject else {
        return Err(GrantError("Only a call's approval signs here.".into()));
    };
    let path = workspace_format::grants::approval_path(run, call);
    let record = Record {
        workspace: workspace.to_owned(),
        subject,
        scope,
        account: identity.account,
        seq: 1,
        signer: identity.device(),
    };
    if let Some(problem) = record.problem() {
        tracing::warn!(%problem, "a call's approval can't be written");
        return Err(GrantError("Noura couldn't save the approval.".into()));
    }
    let signature = identity.signer.sign(&record.signed_bytes());
    let bytes = SignedRecord { record, signature }.to_bytes();
    engine.write_consent_record(&path, &bytes).map_err(|error| {
        tracing::warn!(code = %error.code, "a call's approval wasn't written");
        GrantError("Noura couldn't save the approval.".into())
    })
}

fn pick(current: Pause, next: Pause) -> Pause {
    if next.weight() > current.weight() {
        next
    } else {
        current
    }
}

/// What a device signs for an Orb: a grant of its capabilities as they
/// are now, or a revocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consent {
    Grant,
    Revoke,
}

/// Signs a grant of `allows` or a revocation for `orb` in the workspace
/// in the folder `engine` opens, named `workspace`, as `identity`, with schedules in `time_zone`,
/// writes it under `.noura/grants/<orb-id>/`, and returns the mark it
/// sets. Its `seq` comes after every record in the folder and after
/// `mark`.
#[expect(
    clippy::too_many_arguments,
    reason = "a grant names its workspace, its Orb, what it allows, its signer, its seq, its kind and its time zone"
)]
pub fn sign(
    engine: &WorkspaceEngine,
    workspace: &str,
    orb: &Orb,
    allows: &Capabilities,
    identity: &Identity,
    mark: Option<Mark>,
    consent: Consent,
    time_zone: &str,
) -> Result<Mark, GrantError> {
    sign_for(
        engine,
        workspace,
        orb,
        allows,
        &Executors::Any,
        identity,
        mark,
        consent,
        time_zone,
    )
}

/// Signs as [`sign`] does, for a grant that lets `executors` run the Orb.
#[expect(
    clippy::too_many_arguments,
    reason = "a grant names its workspace, its Orb, what it allows, who runs it, its signer, its seq, its kind and its time zone"
)]
pub fn sign_for(
    engine: &WorkspaceEngine,
    workspace: &str,
    orb: &Orb,
    allows: &Capabilities,
    executors: &Executors,
    identity: &Identity,
    mark: Option<Mark>,
    consent: Consent,
    time_zone: &str,
) -> Result<Mark, GrantError> {
    let files = engine
        .read_consent_records(&grant_folder(&orb.id))
        .map_err(|error| {
            tracing::warn!(code = %error.code, "an Orb's grants can't be read");
            GrantError("Noura can't read this Orb's approvals.".into())
        })?;
    let highest = files
        .iter()
        .filter_map(|file| SignedRecord::parse(&file.bytes).ok())
        .map(|signed| signed.record.seq)
        .chain(mark.map(|mark| mark.seq))
        .max()
        .unwrap_or(0);
    let record = Record {
        workspace: workspace.to_owned(),
        subject: Subject::Orb {
            orb: orb.id.clone(),
            capabilities: Digest(allows.hash()),
            allows: allows.clone(),
            executors: executors.clone(),
            time_zone: time_zone.to_owned(),
        },
        scope: match consent {
            Consent::Grant => Scope::Always,
            Consent::Revoke => Scope::Revoked,
        },
        account: identity.account,
        seq: highest + 1,
        signer: identity.device(),
    };
    let signature = identity.signer.sign(&record.signed_bytes());
    let signed = SignedRecord { record, signature };
    let bytes = signed.to_bytes();
    engine
        .write_consent_record(
            &grant_path(&orb.id, signed.record.seq, &signed.record.signer),
            &bytes,
        )
        .map_err(|error| {
            tracing::warn!(code = %error.code, "an Orb's grant wasn't written");
            GrantError("Noura couldn't save the approval.".into())
        })?;
    Ok(Mark {
        seq: signed.record.seq,
        file: *blake3::hash(&bytes).as_bytes(),
    })
}

/// Pure helper backing [`Grants::upgrade_synced_grant`]: if `identity` is
/// synced and `orb` already passes verification under `workspaces` via an
/// always-valid grant that THIS device signed under a local workspace ID or
/// `Account::Local`, re-signs that exact grant under `sync_ws` and
/// `identity.account`. Returns `Ok(Some(mark))` when upgraded, `Ok(None)`
/// when no upgrade was needed or safe.
pub fn upgrade_synced_grant_with(
    engine: &WorkspaceEngine,
    workspaces: &[String],
    sync_ws: &str,
    orb: &Orb,
    identity: &Identity,
    mark: Option<Mark>,
    now: Timestamp,
) -> Result<Option<Mark>, GrantError> {
    if !matches!(identity.account, Account::Synced(_)) {
        return Ok(None);
    }
    let Ok(files) = engine.read_consent_records(&grant_folder(&orb.id)) else {
        return Ok(None);
    };
    if judge(&files, orb, workspaces, identity, mark, now).is_err() {
        return Ok(None);
    }
    let winner = files
        .iter()
        .filter_map(|file| {
            let signed = SignedRecord::parse(&file.bytes).ok()?;
            let names_orb = matches!(
                &signed.record.subject,
                Subject::Orb { orb: named, .. } if *named == orb.id
            );
            if !names_orb || !workspaces.contains(&signed.record.workspace) {
                return None;
            }
            let (seq, hash) = judge_record(&signed, &file.bytes, identity).ok()?;
            Some(((seq, hash), signed.record))
        })
        .max_by(|left, right| left.0.cmp(&right.0))
        .map(|(_, record)| record);
    let Some(record) = winner else {
        return Ok(None);
    };
    if record.signer != identity.device() || record.scope != Scope::Always {
        return Ok(None);
    }
    let needs_upgrade = record.workspace != sync_ws || record.account == Account::Local;
    if !needs_upgrade {
        return Ok(None);
    }
    let Subject::Orb {
        allows,
        executors,
        time_zone,
        ..
    } = &record.subject
    else {
        return Ok(None);
    };
    let new_mark = sign_for(
        engine,
        sync_ws,
        orb,
        allows,
        executors,
        identity,
        mark,
        Consent::Grant,
        time_zone,
    )?;
    Ok(Some(new_mark))
}

/// The grants of one running app: this device's identity, read again
/// after a while or as soon as sync updates `own-cards.json`, and the
/// marks it keeps.
pub(crate) struct Grants {
    app_data: PathBuf,
    secrets: crate::sync::Secrets,
    identity: Mutex<Option<CachedIdentity>>,
    marks: Mutex<Marks>,
}

type FileStamp = Option<(Option<std::time::SystemTime>, u64)>;

struct CachedIdentity {
    read: Instant,
    /// `own-cards.json` path and metadata stamp at the time `result` was
    /// loaded, so sync updates invalidate the cache immediately with zero
    /// extra keychain reads while unchanged.
    cards_stamp: Option<(PathBuf, FileStamp)>,
    result: Result<Identity, GrantError>,
}

fn file_stamp(path: &Path) -> FileStamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok(), meta.len()))
}

fn cards_path(app_data: &Path, identity: &Identity) -> Option<PathBuf> {
    matches!(identity.account, Account::Synced(_)).then(|| {
        app_data
            .join("sync")
            .join(identity.device().to_string())
            .join(crate::sync::account_heads::OWN_CARDS_FILE)
    })
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Grants {
    pub(crate) fn new(app_data: &Path, secrets: crate::sync::Secrets) -> Self {
        Self {
            app_data: app_data.to_owned(),
            secrets,
            identity: Mutex::new(None),
            marks: Mutex::new(Marks::load(app_data)),
        }
    }

    fn cache_identity(app_data: &Path, result: &Result<Identity, GrantError>) -> CachedIdentity {
        let cards_stamp = result.as_ref().ok().and_then(|id| {
            let path = cards_path(app_data, id)?;
            let stamp = file_stamp(&path);
            Some((path, stamp))
        });
        CachedIdentity {
            read: Instant::now(),
            cards_stamp,
            result: result.clone(),
        }
    }

    fn cards_unchanged(cached: &CachedIdentity) -> bool {
        match &cached.cards_stamp {
            Some((path, stamp)) => file_stamp(path) == *stamp,
            None => true,
        }
    }

    /// This device's identity, read again once it's older than a few
    /// seconds, when `own-cards.json` changes on disk, or longer after a
    /// failure so denied keychain reads don't prompt in a loop.
    pub(crate) fn identity(&self) -> Result<Identity, GrantError> {
        let mut cached = lock(&self.identity);
        if let Some(entry) = cached.as_ref() {
            let ttl = if entry.result.is_ok() {
                IDENTITY_TTL
            } else {
                IDENTITY_FAILURE_TTL
            };
            if entry.read.elapsed() < ttl && Self::cards_unchanged(entry) {
                return entry.result.clone();
            }
        }
        let result = identity(&self.app_data, &*self.secrets);
        *cached = Some(Self::cache_identity(&self.app_data, &result));
        result
    }

    /// Force a reload of this device's identity (used when `UnknownDevice`
    /// might be resolved by a newly synced account chain).
    fn reload_identity(&self) -> Result<Identity, GrantError> {
        let mut cached = lock(&self.identity);
        let result = identity(&self.app_data, &*self.secrets);
        *cached = Some(Self::cache_identity(&self.app_data, &result));
        result
    }

    /// This device's identity for an explicit user approval or retry: reuse a
    /// recent unchanged success, but retry immediately after an earlier
    /// failure or when `own-cards.json` updated.
    pub(crate) fn fresh_identity(&self) -> Result<Identity, GrantError> {
        let mut cached = lock(&self.identity);
        if let Some(entry) = cached.as_ref()
            && entry.result.is_ok()
            && entry.read.elapsed() < IDENTITY_TTL
            && Self::cards_unchanged(entry)
        {
            return entry.result.clone();
        }
        let result = identity(&self.app_data, &*self.secrets);
        *cached = Some(Self::cache_identity(&self.app_data, &result));
        result
    }

    /// The remote sync workspace ID when sync is active for `engine`.
    fn sync_workspace_id(&self, engine: &WorkspaceEngine) -> Option<String> {
        let registry = crate::sync::registry::Registry::open(&self.app_data).ok()?;
        let folder = registry.of_folder(engine.root())?;
        (folder.on && !folder.deleted).then(|| folder.workspace.to_hex())
    }

    /// Whether the folder `engine` opens is registered for active sync.
    pub(crate) fn is_synced(&self, engine: &WorkspaceEngine) -> bool {
        self.sync_workspace_id(engine).is_some()
    }

    /// The workspace ID this device signs new consent records with: its sync
    /// workspace ID when sync is active, otherwise its local manifest ID.
    fn signing_workspace(&self, engine: &WorkspaceEngine) -> String {
        self.sync_workspace_id(engine)
            .unwrap_or_else(|| engine.manifest().id)
    }

    /// The workspace IDs accepted when verifying consent records: its sync
    /// workspace ID (even while sync is temporarily turned off, as long as
    /// the synced copy wasn't deleted), plus its local manifest ID.
    fn workspaces(&self, engine: &WorkspaceEngine) -> Vec<String> {
        let mut names = Vec::new();
        if let Ok(registry) = crate::sync::registry::Registry::open(&self.app_data)
            && let Some(folder) = registry.of_folder(engine.root())
            && !folder.deleted
        {
            names.push(folder.workspace.to_hex());
        }
        names.push(engine.manifest().id);
        names
    }

    /// The verdict on `orb`'s grants in the workspace `engine` opens, at
    /// `now`. A grant that counts raises this device's mark.
    pub(crate) fn check(&self, engine: &WorkspaceEngine, orb: &Orb, now: Timestamp) -> Verdict {
        let workspaces = self.workspaces(engine);
        let workspace = engine.manifest().id;
        let Ok(files) = engine.read_consent_records(&grant_folder(&orb.id)) else {
            return Err(Pause::Missing);
        };
        let identity = match self.identity() {
            Ok(identity) => identity,
            Err(_) => return Err(Pause::KeyUnavailable),
        };
        let mut marks = lock(&self.marks);
        let mut verdict = judge(
            &files,
            orb,
            &workspaces,
            &identity,
            marks.get(&workspace, &orb.id),
            now,
        );
        if verdict == Err(Pause::UnknownDevice) {
            drop(marks);
            if let Ok(reloaded) = self.reload_identity()
                && reloaded.cards != identity.cards
            {
                let mut marks = lock(&self.marks);
                verdict = judge(
                    &files,
                    orb,
                    &workspaces,
                    &reloaded,
                    marks.get(&workspace, &orb.id),
                    now,
                );
                if let Ok(mark) = verdict
                    && let Err(error) = marks.raise(&workspace, &orb.id, mark)
                {
                    tracing::warn!(%error, "an Orb's grant mark wasn't kept");
                }
                return verdict;
            }
            return verdict;
        }
        if let Ok(mark) = verdict
            && let Err(error) = marks.raise(&workspace, &orb.id, mark)
        {
            tracing::warn!(%error, "an Orb's grant mark wasn't kept");
        }
        verdict
    }

    /// If `engine` is actively synced and `orb` already passes verification
    /// via a grant that THIS device signed before sync (under its local
    /// manifest ID or `Account::Local`), re-sign that exact grant under the
    /// sync workspace ID and synced account so other devices of your account
    /// verify it without pausing. Never upgrades widened, revoked, expiring,
    /// or other-device grants.
    pub(crate) fn upgrade_synced_grant(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
        now: Timestamp,
    ) -> Result<bool, GrantError> {
        let Some(sync_ws) = self.sync_workspace_id(engine) else {
            return Ok(false);
        };
        let Ok(identity) = self.identity() else {
            return Ok(false);
        };
        let workspaces = self.workspaces(engine);
        let local_ws = engine.manifest().id;
        let mut marks = lock(&self.marks);
        let mark = marks.get(&local_ws, &orb.id);
        let Some(new_mark) =
            upgrade_synced_grant_with(engine, &workspaces, &sync_ws, orb, &identity, mark, now)?
        else {
            return Ok(false);
        };
        marks.raise(&local_ws, &orb.id, new_mark)?;
        Ok(true)
    }

    /// Sign `consent` for `orb` in the workspace `engine` opens: a grant
    /// of `allows`, or a revocation. The Orb keeps the executors its
    /// newest grant names, or any device of the account without one.
    pub(crate) fn sign(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
        allows: &Capabilities,
        consent: Consent,
        time_zone: &str,
    ) -> Result<(), GrantError> {
        let previous = self.newest_grant(engine, orb);
        let executors = previous
            .as_ref()
            .map_or(Executors::Any, |(executors, _, _)| executors.clone());
        let kept_zone = previous
            .as_ref()
            .map(|(_, zone, _)| zone.as_str())
            .unwrap_or(time_zone);
        self.sign_for(engine, orb, allows, &executors, consent, kept_zone)
    }

    /// Sign as [`Self::sign`] does, letting `executors` run the Orb.
    pub(crate) fn sign_for(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
        allows: &Capabilities,
        executors: &Executors,
        consent: Consent,
        time_zone: &str,
    ) -> Result<(), GrantError> {
        let signing_ws = self.signing_workspace(engine);
        let workspace = engine.manifest().id;
        let identity = self.fresh_identity()?;
        let mut marks = lock(&self.marks);
        let mark = sign_for(
            engine,
            &signing_ws,
            orb,
            allows,
            executors,
            &identity,
            marks.get(&workspace, &orb.id),
            consent,
            time_zone,
        )?;
        marks.raise(&workspace, &orb.id, mark)
    }

    /// What the newest grant of `orb` that counts on this device allows.
    pub(crate) fn allowed(&self, engine: &WorkspaceEngine, orb: &Orb) -> Option<Capabilities> {
        let files = engine.read_consent_records(&grant_folder(&orb.id)).ok()?;
        let identity = self.identity().ok()?;
        newest_allowed(&files, orb, &self.workspaces(engine), &identity)
    }

    /// The newest grant of `orb` that counts on this device: its
    /// executors and the time zone its schedules use.
    fn newest_grant(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
    ) -> Option<(Executors, String, DeviceId)> {
        let files = engine.read_consent_records(&grant_folder(&orb.id)).ok()?;
        let identity = self.identity().ok()?;
        let workspaces = self.workspaces(engine);
        files
            .iter()
            .filter_map(|file| {
                let signed = SignedRecord::parse(&file.bytes).ok()?;
                let Subject::Orb {
                    orb: named,
                    executors,
                    time_zone,
                    ..
                } = &signed.record.subject
                else {
                    return None;
                };
                if *named != orb.id
                    || !workspaces.contains(&signed.record.workspace)
                    || signed.record.scope == Scope::Revoked
                {
                    return None;
                }
                let (seq, hash) = judge_record(&signed, &file.bytes, &identity).ok()?;
                Some(((seq, hash), executors.clone(), time_zone.clone()))
            })
            .max_by(|left, right| left.0.cmp(&right.0))
            .map(|(_, executors, time_zone)| (executors, time_zone, identity.device()))
    }

    /// The executors of the newest grant of `orb` that counts on this
    /// device, with this device's ID as grants name it: the order in which
    /// the Orb's executors take a trigger's run (sync-v2.md §34).
    pub(crate) fn executors(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
    ) -> Option<(Executors, DeviceId)> {
        self.newest_grant(engine, orb)
            .map(|(executors, _, device)| (executors, device))
    }

    /// The IANA time zone the newest grant of `orb` names, which its
    /// schedules use.
    pub(crate) fn newest_time_zone(&self, engine: &WorkspaceEngine, orb: &Orb) -> Option<String> {
        self.newest_grant(engine, orb)
            .map(|(_, time_zone, _)| time_zone)
    }

    /// The call approvals in the workspace `engine` opens that a device
    /// of this account signed for this workspace, from every run's
    /// folder, so an approval made on another device counts here. A
    /// record that doesn't read or verify stays out.
    pub(crate) fn call_approvals(&self, engine: &WorkspaceEngine) -> Vec<Record> {
        let Ok(identity) = self.identity() else {
            return Vec::new();
        };
        let workspaces = self.workspaces(engine);
        let folders = engine
            .consent_folders(workspace_format::grants::APPROVALS_FOLDER)
            .unwrap_or_default();
        folders
            .iter()
            .filter_map(|folder| engine.read_consent_records(folder).ok())
            .flatten()
            .filter_map(|file| verified_call_approval(&file, &workspaces, &identity))
            .collect()
    }

    /// Sign your approval of a call, `subject`, for `scope`, and write it
    /// to its run's folder.
    pub(crate) fn sign_call_approval(
        &self,
        engine: &WorkspaceEngine,
        subject: Subject,
        scope: Scope,
    ) -> Result<(), GrantError> {
        let identity = self.fresh_identity()?;
        sign_call_approval(
            engine,
            &self.signing_workspace(engine),
            subject,
            scope,
            &identity,
        )
    }

    /// Write a sanitized pending approval prompt to
    /// `.noura/approvals/<run-id>/<call-id>-ask.yaml` so remote devices can
    /// discover and answer it.
    pub(crate) fn write_pending_ask(
        &self,
        engine: &WorkspaceEngine,
        ask: &workspace_format::grants::PendingCallAsk,
    ) -> Result<(), GrantError> {
        let path = workspace_format::grants::pending_ask_path(&ask.run_id, &ask.call_id);
        let bytes = ask
            .to_bytes()
            .map_err(|_| GrantError("Noura couldn't save the pending approval.".into()))?;
        match engine.write_consent_record(&path, &bytes) {
            Ok(()) => Ok(()),
            Err(error) if error.code == "already_exists" => Ok(()),
            Err(error) => {
                tracing::warn!(code = %error.code, "a pending approval ask wasn't written");
                Err(GrantError(
                    "Noura couldn't save the pending approval.".into(),
                ))
            }
        }
    }

    /// Remove `.noura/approvals/<run-id>/<call-id>-ask.yaml` once resolved
    /// or when the run ends.
    pub(crate) fn remove_pending_ask(&self, engine: &WorkspaceEngine, run: &str, call: &str) {
        let path = workspace_format::grants::pending_ask_path(run, call);
        if let Err(error) = engine.remove_consent_records(&[path]) {
            tracing::warn!(code = %error.code, "a pending approval ask stayed");
        }
    }

    /// Unresolved remote approval prompts in `.noura/approvals/<run-id>/*-ask.yaml`
    /// that do not yet have a verified allow or deny record from this account.
    pub(crate) fn pending_asks(
        &self,
        engine: &WorkspaceEngine,
    ) -> Vec<workspace_format::grants::PendingCallAsk> {
        let resolved: Vec<Record> = self.call_approvals(engine);
        let folders = engine
            .consent_folders(workspace_format::grants::APPROVALS_FOLDER)
            .unwrap_or_default();
        let mut asks = Vec::new();
        for folder in folders {
            let Ok(files) = engine.read_consent_records(&folder) else {
                continue;
            };
            for file in files {
                if !workspace_format::grants::is_pending_ask_file(&file.relative_path) {
                    continue;
                }
                let Ok(ask) = workspace_format::grants::PendingCallAsk::parse(&file.bytes) else {
                    continue;
                };
                if file.relative_path
                    != workspace_format::grants::pending_ask_path(&ask.run_id, &ask.call_id)
                {
                    continue;
                }
                let answered = resolved.iter().any(|record| {
                    matches!(
                        &record.subject,
                        Subject::Call { run, call, .. }
                            if *run == ask.run_id && *call == ask.call_id
                    )
                });
                if !answered {
                    asks.push(ask);
                }
            }
        }
        asks
    }

    /// Remove the approvals of the run `run` that end with it, its pending
    /// `-ask.yaml` files, and every timed approval whose time passed by `now`.
    pub(crate) fn tidy_call_approvals(&self, engine: &WorkspaceEngine, run: &str, now: Timestamp) {
        let folders = engine
            .consent_folders(workspace_format::grants::APPROVALS_FOLDER)
            .unwrap_or_default();
        let own = workspace_format::grants::approval_folder(run);
        let mut gone = Vec::new();
        for folder in folders {
            let Ok(files) = engine.read_consent_records(&folder) else {
                continue;
            };
            for file in files {
                if workspace_format::grants::is_pending_ask_file(&file.relative_path) {
                    if folder == own {
                        gone.push(file.relative_path);
                    }
                    continue;
                }
                let keep = match SignedRecord::parse(&file.bytes) {
                    Ok(signed) => match signed.record.scope {
                        Scope::Until(end) => end > now,
                        _ => folder != own,
                    },
                    // Leave what Noura can't read to whoever wrote it.
                    Err(_) => true,
                };
                if !keep {
                    gone.push(file.relative_path);
                }
            }
        }
        if !gone.is_empty()
            && let Err(error) = engine.remove_consent_records(&gone)
        {
            tracing::warn!(code = %error.code, "a run's approvals stayed");
        }
    }

    /// Whether this device still has to adopt the Orbs that the workspace
    /// `engine` opens held before grants.
    pub(crate) fn adopts(&self, engine: &WorkspaceEngine) -> bool {
        !lock(&self.marks).adopted(&engine.manifest().id)
    }

    /// Note that this device adopted the workspace's Orbs.
    pub(crate) fn adopted(&self, engine: &WorkspaceEngine) {
        if let Err(error) = lock(&self.marks).adopt(&engine.manifest().id) {
            tracing::warn!(%error, "the adopted Orbs weren't noted");
        }
    }
}

/// Who changed an Orb's capabilities without signing for them, when
/// Noura knows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    /// A person or a plugin, by name.
    Named(String),
    /// One of the Orb's own runs.
    Orb,
}

/// Why an Orb waits for review, as its review sheet and Waiting for you
/// say it. [`crate::ai::copy::pause_reason`] gives the words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PauseReason {
    /// Someone named changed what it may do: another member, or a plugin.
    ChangedBy(String),
    /// One of its own runs changed what it may do.
    ChangedByItself,
    /// What it may do changed, and Noura doesn't know who changed it.
    ChangedBySomeone,
    /// Your approval ended at this time.
    Ended(Timestamp),
    /// Its grant names other devices than this one.
    NotHere,
    /// No grant names it.
    NotApproved,
    /// Any other reason, as [`Pause::reason`] words it.
    Other(Pause),
}

impl PauseReason {
    /// The reason in one sentence on `platform`, with days in `zone` as
    /// of `now`.
    pub fn words(
        &self,
        platform: crate::Platform,
        now: Timestamp,
        zone: &jiff::tz::TimeZone,
    ) -> String {
        crate::ai::copy::pause_reason(self, platform, now, zone)
    }

    /// The reason for `pause`, with `author` when Noura knows who widened
    /// the Orb.
    pub fn of(pause: Pause, author: Option<&Author>) -> Self {
        match (pause, author) {
            (Pause::Widened, Some(Author::Named(name))) => Self::ChangedBy(name.clone()),
            (Pause::Widened, Some(Author::Orb)) => Self::ChangedByItself,
            (Pause::Widened, None) => Self::ChangedBySomeone,
            (Pause::Expired(until), _) => Self::Ended(until),
            (Pause::NotHere, _) => Self::NotHere,
            (Pause::Missing, _) => Self::NotApproved,
            (pause, _) => Self::Other(pause),
        }
    }
}

/// One change to what an Orb may do, in plain words: a line of the
/// review sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityChange {
    /// It adds to what your devices approved; otherwise it removes.
    pub added: bool,
    pub words: String,
}

/// What the review sheet shows for an Orb that waits for review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewSheet {
    pub orb_id: String,
    /// The Orb's name, its avatar and its color, as its file holds them.
    pub title: String,
    pub avatar: Option<String>,
    pub color: Option<String>,
    pub reason: PauseReason,
    /// The reason in one sentence.
    pub because: String,
    /// What changed against the newest grant that counts, additions
    /// first, each part in the order ADR 0009 lists the fields, or
    /// everything its file asks for when no grant counts.
    pub changes: Vec<CapabilityChange>,
}

/// What `wants` changes against `allowed`, the newest grant that counts:
/// each line `wants` holds and `allowed` doesn't, then each the other
/// way round. With no grant, everything `wants` holds is an addition.
/// `provider` names each provider, and `plugin_name` each plugin.
pub fn capability_changes(
    wants: &Capabilities,
    allowed: Option<&Capabilities>,
    provider: &dyn Fn(&str) -> String,
    plugin_name: &dyn Fn(&str) -> String,
    lang: crate::i18n::Lang,
) -> Vec<CapabilityChange> {
    let asked = crate::ai::copy::capability_lines(wants, provider, plugin_name, lang);
    // Losing Stop asking before changes would read as the opposite of what
    // it means, so asking again is a line of its own.
    let asks_again = allowed.is_some_and(|allowed| {
        allowed.approval == ApprovalMode::Auto && wants.approval == ApprovalMode::Ask
    });
    let had = allowed
        .map(|allowed| {
            let allowed = Capabilities {
                approval: if asks_again {
                    ApprovalMode::Ask
                } else {
                    allowed.approval
                },
                ..allowed.clone()
            };
            crate::ai::copy::capability_lines(&allowed, provider, plugin_name, lang)
        })
        .unwrap_or_default();
    let mut changes: Vec<CapabilityChange> = asked
        .iter()
        .filter(|line| !had.contains(line))
        .map(|words| CapabilityChange {
            added: true,
            words: words.clone(),
        })
        .collect();
    if asks_again {
        changes.push(CapabilityChange {
            added: true,
            words: lang
                .pick(
                    "Ask before changes",
                    "Demander avant de modifier",
                    "Preguntar antes de cambiar",
                )
                .to_owned(),
        });
    }
    changes.extend(
        had.iter()
            .filter(|line| !asked.contains(line))
            .map(|words| CapabilityChange {
                added: false,
                words: words.clone(),
            }),
    );
    changes
}

/// Helpers for tests of other crates, which reach no workspace crate.
#[cfg(feature = "test-hooks")]
pub mod testing {
    use super::*;

    /// Keep the device key whose seeds repeat `seed` as this computer's
    /// key without sync, in `secrets`.
    pub fn keep_local_seed(secrets: &dyn SyncCredentials, seed: u8) {
        let keys = DeviceKeys::from_seeds(&SecretKey([seed; 32]), SecretKey([!seed; 32]));
        keep_local_keys(secrets, &keys).expect("the key is kept");
    }

    /// A grant, numbered `seq`, of what the Orb file at `orb_path` under
    /// `root` asks for, which a device of the sync account `account`
    /// signed with the key whose seeds repeat `seed`: its path and its
    /// bytes.
    pub fn grant_from(
        root: &Path,
        orb_path: &str,
        seq: u64,
        seed: u8,
        account: [u8; 16],
    ) -> (String, Vec<u8>) {
        grant_with(
            root,
            orb_path,
            seq,
            seed,
            Account::Synced(account),
            Executors::Any,
        )
    }

    /// A grant like [`grant_from`]'s, for `account`, that lets `executors`
    /// run the Orb.
    pub fn grant_with(
        root: &Path,
        orb_path: &str,
        seq: u64,
        seed: u8,
        account: Account,
        executors: Executors,
    ) -> (String, Vec<u8>) {
        let bytes = std::fs::read(root.join(orb_path)).expect("the Orb's file");
        let workspace_format::ParsedMarkdown::Managed(object) =
            workspace_format::parse_markdown(orb_path, &bytes)
        else {
            panic!("the Orb's file reads");
        };
        let orb = workspace_format::orb::read_orb(&object).expect("an Orb");
        let workspace = WorkspaceEngine::read_manifest_at(root)
            .expect("the manifest")
            .expect("a workspace")
            .id;
        let keys = DeviceKeys::from_seeds(&SecretKey([seed; 32]), SecretKey([!seed; 32]));
        let allows = orb.capabilities();
        let record = Record {
            workspace,
            subject: Subject::Orb {
                orb: orb.id.clone(),
                capabilities: Digest(allows.hash()),
                allows,
                executors,
                time_zone: "UTC".to_owned(),
            },
            scope: Scope::Always,
            account,
            seq,
            signer: DeviceId(keys.device().0),
        };
        let signer = CardKey(keys);
        let signature = signer.sign(&record.signed_bytes());
        let path = grant_path(&orb.id, seq, &record.signer);
        (path, SignedRecord { record, signature }.to_bytes())
    }
}

/// The shared fixture `docs/workspace-format/fixtures/grants-v1.json`:
/// each record's signature verifies with `verify_strict` under its key,
/// and each copy changed after signing fails.
#[cfg(test)]
mod conformance {
    use super::*;
    use serde_json::Value;

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/grants-v1.json"
        ))
        .unwrap()
    }

    fn key(fixture: &Value, name: &str) -> (DeviceKeys, Value) {
        let key = fixture["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|key| key["name"] == name)
            .unwrap()
            .clone();
        let seed = |text: &Value| {
            SecretKey(
                from_hex(text.as_str().unwrap())
                    .unwrap()
                    .try_into()
                    .unwrap(),
            )
        };
        (
            DeviceKeys::from_seeds(&seed(&key["seed"]), SecretKey([0; 32])),
            key,
        )
    }

    #[test]
    fn each_signed_record_verifies_under_its_key() {
        let fixture = fixture();
        for case in fixture["records"].as_array().unwrap() {
            let Some(name) = case["key"].as_str() else {
                continue;
            };
            let (keys, key) = key(&fixture, name);
            let signer = CardKey(keys);
            assert_eq!(to_hex(&signer.public_key()), key["public"]);
            assert_eq!(signer.device().to_string(), key["device"]);
            let signed = SignedRecord::parse(case["file"].as_str().unwrap().as_bytes()).unwrap();
            assert_eq!(signed.record.signer, signer.device(), "{}", case["name"]);
            assert_eq!(
                signer.sign(&signed.record.signed_bytes()),
                signed.signature,
                "{}",
                case["name"]
            );
            assert!(
                verify_signature(
                    &signer.public_key(),
                    &signed.record.signed_bytes(),
                    &signed.signature
                ),
                "{}",
                case["name"]
            );
        }
    }

    #[test]
    fn a_record_with_any_changed_byte_fails() {
        let fixture = fixture();
        for case in fixture["tampered"].as_array().unwrap() {
            let (keys, _) = key(&fixture, case["key"].as_str().unwrap());
            let public = CardKey(keys).public_key();
            let signed = SignedRecord::parse(case["file"].as_str().unwrap().as_bytes())
                .unwrap_or_else(|problem| panic!("{}: {problem}", case["name"]));
            assert!(
                !verify_signature(&public, &signed.record.signed_bytes(), &signed.signature),
                "{}",
                case["name"]
            );
        }
    }

    #[test]
    fn failed_identity_reads_are_cached_until_an_explicit_retry() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct Failing {
            reads: AtomicUsize,
        }

        impl SyncCredentials for Failing {
            fn read(&self, _reference: &str) -> local_core::Result<Zeroizing<String>> {
                self.reads.fetch_add(1, Ordering::SeqCst);
                Err(local_core::CoreError::new(
                    "credential_store_failed",
                    local_core::ErrorCategory::Credential,
                    "denied",
                    "read",
                ))
            }

            fn write(&self, _reference: &str, _value: &str) -> local_core::Result<()> {
                Err(local_core::CoreError::new(
                    "credential_store_failed",
                    local_core::ErrorCategory::Credential,
                    "denied",
                    "write",
                ))
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(Failing {
            reads: AtomicUsize::new(0),
        });
        let grants = Grants::new(dir.path(), secrets.clone());
        assert!(grants.identity().is_err());
        assert!(grants.identity().is_err());
        assert_eq!(secrets.reads.load(Ordering::SeqCst), 1);
        assert!(grants.fresh_identity().is_err());
        assert_eq!(secrets.reads.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn key_unavailable_pauses_accurately_and_recovers_on_fresh_identity() {
        use std::sync::{
            Mutex as StdMutex,
            atomic::{AtomicBool, Ordering},
        };

        struct ToggleSecrets {
            locked: AtomicBool,
            stored: StdMutex<std::collections::HashMap<String, String>>,
        }

        impl SyncCredentials for ToggleSecrets {
            fn read(&self, reference: &str) -> local_core::Result<Zeroizing<String>> {
                if self.locked.load(Ordering::SeqCst) {
                    return Err(local_core::CoreError::new(
                        "credential_store_failed",
                        local_core::ErrorCategory::Credential,
                        "keychain locked",
                        "read",
                    ));
                }
                self.stored
                    .lock()
                    .unwrap()
                    .get(reference)
                    .cloned()
                    .map(Zeroizing::new)
                    .ok_or_else(|| {
                        local_core::CoreError::new(
                            "credential_not_found",
                            local_core::ErrorCategory::Credential,
                            "missing",
                            "read",
                        )
                    })
            }

            fn read_optional(
                &self,
                reference: &str,
            ) -> local_core::Result<Option<Zeroizing<String>>> {
                if self.locked.load(Ordering::SeqCst) {
                    return Err(local_core::CoreError::new(
                        "credential_store_failed",
                        local_core::ErrorCategory::Credential,
                        "keychain locked",
                        "read",
                    ));
                }
                Ok(self
                    .stored
                    .lock()
                    .unwrap()
                    .get(reference)
                    .cloned()
                    .map(Zeroizing::new))
            }

            fn write(&self, reference: &str, value: &str) -> local_core::Result<()> {
                if self.locked.load(Ordering::SeqCst) {
                    return Err(local_core::CoreError::new(
                        "credential_store_failed",
                        local_core::ErrorCategory::Credential,
                        "keychain locked",
                        "write",
                    ));
                }
                self.stored
                    .lock()
                    .unwrap()
                    .insert(reference.to_owned(), value.to_owned());
                Ok(())
            }
        }

        let app_data = tempfile::tempdir().unwrap();
        let ws_dir = tempfile::tempdir().unwrap();
        let orb_path = "Orbs/Gardener/Gardener.md";
        std::fs::create_dir_all(ws_dir.path().join("Orbs/Gardener")).unwrap();
        std::fs::write(
            ws_dir.path().join(orb_path),
            "---\nid: orb_01jd8x3k9q2m7v4c6b1n0p5r8t\ntype: orb\ntitle: Gardener\n\
             created: 2026-11-01T10:00:00Z\nupdated: 2026-11-01T10:00:00Z\n---\nHelp.\n",
        )
        .unwrap();
        let engine = WorkspaceEngine::create_with_app_data(ws_dir.path(), app_data.path()).unwrap();
        let object = engine
            .read_object("orb_01jd8x3k9q2m7v4c6b1n0p5r8t")
            .unwrap();
        let orb = workspace_format::orb::read_orb(&object).unwrap();
        let now: Timestamp = "2026-11-16T14:00:00Z".parse().unwrap();

        let secrets = Arc::new(ToggleSecrets {
            locked: AtomicBool::new(false),
            stored: StdMutex::default(),
        });
        let grants = Grants::new(app_data.path(), secrets.clone());
        grants
            .sign(&engine, &orb, &orb.capabilities(), Consent::Grant, "UTC")
            .unwrap();
        assert!(grants.check(&engine, &orb, now).is_ok());

        // Lock the credential store and open a fresh Grants instance: check
        // must report KeyUnavailable, never UnknownDevice.
        secrets.locked.store(true, Ordering::SeqCst);
        let locked_grants = Grants::new(app_data.path(), secrets.clone());
        assert_eq!(
            locked_grants.check(&engine, &orb, now),
            Err(Pause::KeyUnavailable)
        );
        assert_eq!(Pause::KeyUnavailable.code(), "grant_key_unavailable");

        // Unlocking and retrying via fresh_identity recovers immediately.
        secrets.locked.store(false, Ordering::SeqCst);
        assert!(locked_grants.fresh_identity().is_ok());
        assert!(locked_grants.check(&engine, &orb, now).is_ok());
    }
}
