//! Run blobs and browser state on this device (ADR 0013, sync-v2.md §35):
//! a blob's fresh key is wrapped to the active cards of the executor
//! accounts, and its ciphertext travels through the sync server's lease
//! routes. The run record names the archive hashes, so a reader checks
//! them before unpacking or importing.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::ai::Ai;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
use orb_runtime::archive::{
    ArchiveError, RunArchiveHashes, hash_bytes, pack_base, pack_delta, read_index, unpack,
};
use sync_key_envelope::v2::{
    BlobEnvelopeHeader, DeviceKeys, EnvelopeError, unwrap_blob, wrap_blob_for_cards,
};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
use sync_protocol::blob::{decrypt_blob_auto, encrypt_blob};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
use sync_protocol::codec::{Bytes, List, Nested};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
use sync_protocol::records::orb_key;
use sync_protocol::records::{
    BlobEnvelope, BlobEnvelopeKind, BlobRef, BrowserStateBody, Card, Signed,
};
use sync_protocol::types::{Digest, Id, SecretKey};
use workspace_format::grants::Executors;

/// Why a run blob or browser-state transfer failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RunBlobError {
    /// The sync server can't be reached now.
    #[error("the sync server can't be reached")]
    Unreachable,
    /// The server refused the request with this code.
    #[error("the server refused the request: {0}")]
    Refused(String),
    /// The server's answer or the local keys failed a check.
    #[error("{0}")]
    Invalid(String),
    /// The plan's largest file is smaller than the blob; the value is that
    /// size in bytes.
    #[error("the run's blob is larger than the plan's largest file of {0} bytes")]
    TooLarge(u64),
}

/// How run blobs travel: the sync server, or a test's stand-in.
pub trait RunBlobTransport: Send + Sync {
    /// Uploads a run blob's ciphertext and envelopes to the lease.
    fn upload_run_blob(
        &self,
        workspace: Id,
        lease: Id,
        blob_ref: &BlobRef,
        envelopes: Vec<Signed<BlobEnvelope>>,
        ciphertext: &[u8],
    ) -> Result<(), RunBlobError>;
    /// Downloads a run blob's ciphertext after checking its segment hashes.
    fn download_run_blob(
        &self,
        workspace: Id,
        lease: Id,
        blob: Id,
        ciphertext_length: u64,
        ciphertext_digest: Digest,
    ) -> Result<Vec<u8>, RunBlobError>;
    /// Reads a completed run blob's envelopes, length and digest.
    fn run_blob_info(
        &self,
        workspace: Id,
        lease: Id,
        blob: Id,
    ) -> Result<sync_protocol::records::RunBlobInfoBody, RunBlobError>;
    /// Replaces the account's browser state for an Orb.
    fn put_browser_state(
        &self,
        workspace: Id,
        orb_key: Id,
        body: BrowserStateBody,
    ) -> Result<(), RunBlobError>;
    /// Reads the account's browser state for an Orb, or none.
    fn read_browser_state(
        &self,
        workspace: Id,
        orb_key: Id,
    ) -> Result<Option<BrowserStateBody>, RunBlobError>;
}

/// The open workspace's sync, as its runs' blobs and browser state need
/// it: the workspace and account, this device's keys, the account's active
/// cards in the workspace and the way to the server.
#[derive(Clone)]
pub struct RunBlobSite {
    /// The sync workspace.
    pub workspace: Id,
    /// This device's account.
    pub account: Id,
    /// This device's keys, which sign its envelopes.
    pub keys: DeviceKeys,
    /// The account's active cards in the workspace, by device ID.
    pub cards: BTreeMap<Id, Card>,
    /// The way to the server.
    pub transport: std::sync::Arc<dyn RunBlobTransport>,
}

impl std::fmt::Debug for RunBlobSite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunBlobSite")
            .field("workspace", &self.workspace)
            .field("account", &self.account)
            .field("device", &self.keys.device())
            .field("cards", &self.cards.len())
            .finish()
    }
}

impl RunBlobSite {
    /// This device.
    pub fn device(&self) -> Id {
        self.keys.device()
    }

    /// The active cards this device's grant names as executors. A removed
    /// card isn't in `cards`, so it never receives a new envelope.
    pub fn executor_cards(&self, executors: &Executors) -> Vec<Card> {
        match executors {
            Executors::Any => self.cards.values().cloned().collect(),
            Executors::Devices(devices) => devices
                .iter()
                .filter_map(|device| {
                    let id = Id(device.0);
                    self.cards.get(&id).cloned()
                })
                .collect(),
        }
    }

    /// All active cards of the account, for a run whose Orb has no explicit
    /// executor list.
    pub fn all_cards(&self) -> Vec<Card> {
        self.cards.values().cloned().collect()
    }

    /// The card of this device.
    pub fn own_card(&self) -> Card {
        self.keys.card(self.account)
    }

    /// Wraps `key` for `recipients`, with this device as the wrapping
    /// device.
    pub fn wrap_key(
        &self,
        kind: BlobEnvelopeKind,
        slot: Id,
        key: &SecretKey,
        recipients: &[Card],
    ) -> Result<Vec<Signed<BlobEnvelope>>, RunBlobError> {
        let header = BlobEnvelopeHeader {
            workspace: self.workspace,
            kind,
            slot,
            wrapping_device: self.device(),
        };
        wrap_blob_for_cards(&header, key, recipients, &self.keys).map_err(|error| match error {
            EnvelopeError::RecipientKey | EnvelopeError::Seal => {
                RunBlobError::Invalid("the blob key didn't wrap".into())
            }
            other => RunBlobError::Invalid(other.to_string()),
        })
    }

    /// Verifies the envelopes belong to this workspace, kind and slot,
    /// name active cards of this account, and are signed by `wrapping`
    /// (any active card of the account by default). Returns the envelope
    /// addressed to this device.
    pub fn select_own_envelope(
        &self,
        envelopes: &[Signed<BlobEnvelope>],
        kind: BlobEnvelopeKind,
        slot: Id,
    ) -> Result<Signed<BlobEnvelope>, RunBlobError> {
        let own = self.own_card();
        let mut found = None;
        for envelope in envelopes {
            let body = &envelope.body;
            if body.workspace != self.workspace || body.kind != kind || body.slot != slot {
                return Err(RunBlobError::Invalid(
                    "a blob envelope names another target".into(),
                ));
            }
            let Some(wrapper) = self.cards.get(&body.wrapping_device) else {
                return Err(RunBlobError::Invalid(
                    "a blob envelope came from an inactive device".into(),
                ));
            };
            if envelope.verify(&wrapper.signing_public).is_err() {
                return Err(RunBlobError::Invalid(
                    "a blob envelope's signature fails".into(),
                ));
            }
            let Some(recipient) = self.cards.get(&body.recipient) else {
                return Err(RunBlobError::Invalid(
                    "a blob envelope names an inactive recipient".into(),
                ));
            };
            if recipient.hpke_digest() != body.recipient_hpke_digest {
                return Err(RunBlobError::Invalid(
                    "a blob envelope's recipient key differs".into(),
                ));
            }
            if body.recipient == own.device {
                found = Some(envelope.clone());
            }
        }
        found.ok_or_else(|| RunBlobError::Invalid("no envelope opens this blob here".into()))
    }

    /// Opens the blob key addressed to this device.
    pub fn unwrap_for_me(
        &self,
        envelopes: &[Signed<BlobEnvelope>],
        kind: BlobEnvelopeKind,
        slot: Id,
    ) -> Result<SecretKey, RunBlobError> {
        let envelope = self.select_own_envelope(envelopes, kind, slot)?;
        let own = self.own_card();
        unwrap_blob(&envelope.body, &self.keys, &own)
            .map_err(|error| RunBlobError::Invalid(format!("the blob key didn't open: {error}")))
    }

    /// Downloads a base archive named by `hash` on `lease` and checks its
    /// hash, for a runner pre-fetching an active run it could take over.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn prefetch_base(&self, lease: Id, hash: &str) -> Result<Vec<u8>, RunBlobError> {
        let archive = self.download_archive(lease, hash)?;
        if hash_bytes(&archive) != hash {
            return Err(RunBlobError::Invalid(
                "a pre-fetched archive differs from the run record's hash".into(),
            ));
        }
        Ok(archive)
    }

    /// Encrypts, wraps and uploads `plaintext` as a run blob for `lease`.
    /// The blob ID derives from the plaintext's BLAKE3 hash, so a run
    /// record's hash names the blob. Returns the hash and blob reference.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn upload_archive(
        &self,
        lease: Id,
        plaintext: &[u8],
        recipients: &[Card],
    ) -> Result<(String, BlobRef), RunBlobError> {
        let hash = hash_bytes(plaintext);
        let blob = run_blob_id_for_hash(&hash)?;
        let key = SecretKey::random()
            .map_err(|error| RunBlobError::Invalid(format!("no randomness: {error}")))?;
        let (ciphertext, blob_ref) = encrypt_blob(plaintext, blob, key.clone())
            .map_err(|error| RunBlobError::Invalid(error.to_string()))?;
        let envelopes = self.wrap_key(BlobEnvelopeKind::RunBlob, blob, &key, recipients)?;
        self.transport
            .upload_run_blob(self.workspace, lease, &blob_ref, envelopes, &ciphertext)?;
        Ok((hash, blob_ref))
    }

    /// Downloads and decrypts a run archive named by `hash` on `lease`,
    /// checks its hash against `hash`, and returns its plaintext bytes.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn download_archive(&self, lease: Id, hash: &str) -> Result<Vec<u8>, RunBlobError> {
        let blob = run_blob_id_for_hash(hash)?;
        let info = self.transport.run_blob_info(self.workspace, lease, blob)?;
        let key = self.unwrap_for_me(
            &info
                .envelopes
                .0
                .iter()
                .map(|e| e.0.clone())
                .collect::<Vec<_>>(),
            BlobEnvelopeKind::RunBlob,
            blob,
        )?;
        let ciphertext = self.transport.download_run_blob(
            self.workspace,
            lease,
            blob,
            info.length,
            info.digest,
        )?;
        let (plaintext, _, _) =
            decrypt_blob_auto(&ciphertext, &blob, &key, info.length, &info.digest).map_err(
                |error| RunBlobError::Invalid(format!("a run blob didn't open: {error}")),
            )?;
        if hash_bytes(&plaintext) != hash {
            return Err(RunBlobError::Invalid(
                "a run blob's plaintext differs from the run record's hash".into(),
            ));
        }
        Ok(plaintext)
    }

    /// Carries a run's own browser-state export as a run blob, for a run
    /// that moves. Returns the hash of the serialized state and its blob
    /// reference.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn upload_browser_state_blob(
        &self,
        lease: Id,
        state: &orb_runtime::browser::StorageState,
        recipients: &[Card],
    ) -> Result<(String, BlobRef), RunBlobError> {
        let plaintext =
            serde_json::to_vec(state).map_err(|error| RunBlobError::Invalid(error.to_string()))?;
        let (hash, blob_ref) = self.upload_archive(lease, &plaintext, recipients)?;
        Ok((hash, blob_ref))
    }

    /// Downloads a browser-state export carried as a run blob for a move,
    /// checking it against its hash.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn download_browser_state_blob(
        &self,
        lease: Id,
        hash: &str,
    ) -> Result<(Vec<u8>, String), RunBlobError> {
        let plaintext = self.download_archive(lease, hash)?;
        Ok((plaintext.clone(), hash_bytes(&plaintext)))
    }

    /// Uploads a browser's storageState as the Orb's browser-state blob.
    /// Returns the hash of the serialized state.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn upload_browser_state(
        &self,
        orb_id: &str,
        state: &orb_runtime::browser::StorageState,
        recipients: &[Card],
    ) -> Result<String, RunBlobError> {
        let plaintext =
            serde_json::to_vec(state).map_err(|error| RunBlobError::Invalid(error.to_string()))?;
        let hash = hash_bytes(&plaintext);
        let slot = orb_key(&self.workspace, orb_id);
        let key = SecretKey::random()
            .map_err(|error| RunBlobError::Invalid(format!("no randomness: {error}")))?;
        let (ciphertext, blob_ref) = encrypt_blob(&plaintext, slot, key.clone())
            .map_err(|error| RunBlobError::Invalid(error.to_string()))?;
        let envelopes = self.wrap_key(BlobEnvelopeKind::BrowserState, slot, &key, recipients)?;
        let body = BrowserStateBody {
            length: blob_ref.ciphertext_length,
            digest: blob_ref.ciphertext_digest,
            envelopes: List(envelopes.into_iter().map(Nested).collect()),
            data: Bytes::new(ciphertext)
                .map_err(|_| RunBlobError::Invalid("the browser state is too large".into()))?,
        };
        self.transport
            .put_browser_state(self.workspace, slot, body)?;
        Ok(hash)
    }

    /// Downloads and decrypts the Orb's browser state, returning its bytes
    /// and hash, or none when the slot is empty.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn download_browser_state(
        &self,
        orb_id: &str,
    ) -> Result<Option<(Vec<u8>, String)>, RunBlobError> {
        let slot = orb_key(&self.workspace, orb_id);
        let Some(body) = self.transport.read_browser_state(self.workspace, slot)? else {
            return Ok(None);
        };
        if !sync_protocol::records::browser_state_consistent(&body) {
            return Err(RunBlobError::Invalid(
                "the browser state's length or digest doesn't match its data".into(),
            ));
        }
        let envelopes: Vec<Signed<BlobEnvelope>> =
            body.envelopes.0.iter().map(|e| e.0.clone()).collect();
        let key = self.unwrap_for_me(&envelopes, BlobEnvelopeKind::BrowserState, slot)?;
        let (plaintext, _, _) =
            decrypt_blob_auto(&body.data.0, &slot, &key, body.length, &body.digest).map_err(
                |error| RunBlobError::Invalid(format!("the browser state didn't open: {error}")),
            )?;
        Ok(Some((plaintext.clone(), hash_bytes(&plaintext))))
    }
}

/// The run blob ID a plaintext archive hash names: the first 16 bytes of
/// the BLAKE3 hex hash, so the run record's hash is all a destination
/// needs to find the blob.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn run_blob_id_for_hash(hash: &str) -> Result<Id, RunBlobError> {
    let bytes = sync_protocol::types::from_hex(hash.trim()).ok_or_else(|| {
        RunBlobError::Invalid("the run record's archive hash isn't hexadecimal".into())
    })?;
    if bytes.len() < 16 {
        return Err(RunBlobError::Invalid(
            "the run record's archive hash is too short".into(),
        ));
    }
    let id = Id(bytes[..16].try_into().expect("16 bytes"));
    if id.is_zero() {
        return Err(RunBlobError::Invalid(
            "the archive hash gives the zero ID".into(),
        ));
    }
    Ok(id)
}

/// Packs a base archive including the run's undo copies, and uploads it.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn upload_base_archive(
    site: &RunBlobSite,
    lease: Id,
    scratch: &std::path::Path,
    undo: Option<&std::path::Path>,
    declared_rebuildable: &[orb_runtime::archive::RebuildableFolder],
    recipients: &[Card],
) -> Result<(Vec<u8>, String, BlobRef, orb_runtime::archive::ArchiveIndex), RunBlobError> {
    let archive = pack_base(scratch, undo, declared_rebuildable)
        .map_err(|error| RunBlobError::Invalid(error.to_string()))?;
    let index = read_index(&archive).map_err(|error| RunBlobError::Invalid(error.to_string()))?;
    let (hash, blob_ref) = site.upload_archive(lease, &archive, recipients)?;
    Ok((archive, hash, blob_ref, index))
}

/// Packs a delta from the current scratch and undo folders against the
/// base index, and uploads it.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn upload_delta_archive(
    site: &RunBlobSite,
    lease: Id,
    base: &orb_runtime::archive::ArchiveIndex,
    scratch: &std::path::Path,
    undo: Option<&std::path::Path>,
    declared_rebuildable: &[orb_runtime::archive::RebuildableFolder],
    recipients: &[Card],
) -> Result<(Vec<u8>, String, BlobRef), RunBlobError> {
    let archive = pack_delta(base, scratch, undo, declared_rebuildable)
        .map_err(|error| RunBlobError::Invalid(error.to_string()))?;
    let (hash, blob_ref) = site.upload_archive(lease, &archive, recipients)?;
    Ok((archive, hash, blob_ref))
}

/// Downloads a base archive named in the run record, checks its hash and
/// unpacks it into `scratch` and `undo`.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[allow(dead_code, reason = "ticket 31 resumes a moved run from it")]
pub fn download_and_unpack_base(
    site: &RunBlobSite,
    lease: Id,
    hashes: &RunArchiveHashes,
    scratch: &std::path::Path,
    undo: Option<&std::path::Path>,
) -> Result<orb_runtime::archive::ArchiveIndex, RunBlobError> {
    let hash = hashes
        .base
        .as_deref()
        .ok_or_else(|| RunBlobError::Invalid("the run record names no base archive".into()))?;
    let archive = site.download_archive(lease, hash)?;
    hashes.check_base(&archive).map_err(archive_error)?;
    unpack(&archive, scratch, undo).map_err(archive_error)
}

/// Downloads a delta archive named in the run record, checks its hash and
/// applies it over an unpacked base.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[allow(dead_code, reason = "ticket 31 resumes a moved run from it")]
pub fn download_and_unpack_delta(
    site: &RunBlobSite,
    lease: Id,
    hashes: &RunArchiveHashes,
    scratch: &std::path::Path,
    undo: Option<&std::path::Path>,
) -> Result<orb_runtime::archive::ArchiveIndex, RunBlobError> {
    let hash = hashes
        .delta
        .as_deref()
        .ok_or_else(|| RunBlobError::Invalid("the run record names no delta archive".into()))?;
    let archive = site.download_archive(lease, hash)?;
    hashes.check_delta(&archive).map_err(archive_error)?;
    unpack(&archive, scratch, undo).map_err(archive_error)
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[allow(dead_code)]
fn archive_error(error: ArchiveError) -> RunBlobError {
    RunBlobError::Invalid(error.to_string())
}

/// The active cards a grant's executors name for `site`.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn recipient_cards(site: &RunBlobSite, executors: Option<&Executors>) -> Vec<Card> {
    match executors {
        Some(executors) => site.executor_cards(executors),
        None => site.all_cards(),
    }
}

/// Says where the open workspace's run blobs and browser state go, or none
/// while it doesn't sync.
pub(crate) type RunBlobSites = Arc<dyn Fn() -> Option<RunBlobSite> + Send + Sync>;

/// A run's base archive schedule and the index of its last base.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[derive(Clone, Debug)]
pub(crate) struct RunArchiveState {
    pub(crate) schedule: orb_runtime::archive::BaseSchedule,
    pub(crate) base: Option<orb_runtime::archive::ArchiveIndex>,
    /// The plan's largest file when a base couldn't upload because of it.
    pub(crate) too_large: Option<u64>,
}

impl Ai {
    /// Learn where the open workspace's run blobs and browser state go
    /// from `sites`.
    pub(crate) fn set_run_blob_sites(self: &Arc<Self>, sites: RunBlobSites) {
        *crate::ai::lock(&self.run_blob_sites) = Some(sites);
    }

    /// Where the open workspace's run blobs and browser state go, or none
    /// while it doesn't sync.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn run_blob_site(&self) -> Option<RunBlobSite> {
        let sites = crate::ai::lock(&self.run_blob_sites).clone()?;
        sites()
    }

    /// Starts archive tracking for `run` at `now` seconds.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn start_run_archives(&self, run: &str, now: u64) {
        crate::ai::lock(&self.run_archives).insert(
            run.to_owned(),
            RunArchiveState {
                schedule: orb_runtime::archive::BaseSchedule::new(now),
                base: None,
                too_large: None,
            },
        );
    }

    /// Marks that `run`'s step began, so no base archive writes during it.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn archive_step_began(&self, run: &str) {
        if let Some(state) = crate::ai::lock(&self.run_archives).get_mut(run) {
            state.schedule.begin_step();
        }
    }

    /// Marks the end of a step at `now`, with `changed` bytes changed since
    /// the last base, and returns whether a new base is due. The caller
    /// writes it on the run's archive worker.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn archive_step_ended(&self, run: &str, now: u64, changed: u64) -> bool {
        crate::ai::lock(&self.run_archives)
            .get_mut(run)
            .is_some_and(|state| state.schedule.end_step(now, changed))
    }

    /// Records the index of the base archive just written for `run`.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn note_base_archive(&self, run: &str, index: orb_runtime::archive::ArchiveIndex) {
        if let Some(state) = crate::ai::lock(&self.run_archives).get_mut(run) {
            state.base = Some(index);
        }
    }

    /// The last base archive's index for `run`.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn base_archive_index(
        &self,
        run: &str,
    ) -> Option<orb_runtime::archive::ArchiveIndex> {
        crate::ai::lock(&self.run_archives)
            .get(run)
            .and_then(|state| state.base.clone())
    }

    /// The run's base archive index, schedule and scratch change measure
    /// after a step.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn forget_run_archives(&self, run: &str) {
        crate::ai::lock(&self.run_archives).remove(run);
    }

    /// The plan's largest file when `run`'s base archive was too large to
    /// upload, so a move reports the run as unable to move with that size.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    #[allow(dead_code, reason = "ticket 31 reports a move that stays behind")]
    pub(crate) fn run_archive_too_large(&self, run: &str) -> Option<u64> {
        crate::ai::lock(&self.run_archives)
            .get(run)
            .and_then(|state| state.too_large)
    }

    /// Updates one property of the run's record when it has one.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn set_run_record_field(&self, run: &str, name: &str, value: serde_json::Value) {
        let Some(hint) = self.record_path(run) else {
            return;
        };
        let Ok(engine) = self.engine() else {
            return;
        };
        match crate::ai::orbs::update_record(&engine, run, hint.as_deref(), &[(name, value)]) {
            Ok(path) => {
                if let Some(record) = crate::ai::lock(&self.state)
                    .runs
                    .get_mut(run)
                    .and_then(|run| run.record.as_mut())
                {
                    record.path = Some(path);
                }
            }
            Err(error) => {
                tracing::warn!(code = %error.code, "a run record missed its {name}");
            }
        }
    }

    /// The recipients a run's blob envelopes wrap for: the orbitals
    /// grant's active executor cards, or all active cards without one.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn run_blob_recipients(&self, site: &RunBlobSite, orb_id: &str) -> Vec<Card> {
        let executors = match self.engine() {
            Ok(engine) => match crate::ai::orbs::read(&engine, orb_id) {
                Ok(orb) => self
                    .grants
                    .executors(&engine, &orb)
                    .map(|(executors, _)| executors),
                Err(_) => None,
            },
            Err(_) => None,
        };
        recipient_cards(site, executors.as_ref())
    }

    /// Writes and uploads a base archive for `run` if one is due at `now`
    /// and the run holds a lease. Returns the new base hash.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn write_base_archive(&self, run: &str, now: u64, changed: u64) -> Option<String> {
        let orb_id = crate::ai::lock(&self.state)
            .runs
            .get(run)
            .and_then(|run| run.orb.as_ref().map(|orb| orb.orb_id.clone()))?;
        let due = self.archive_step_ended(run, now, changed);
        if !due || self.holds_restricted(run) {
            return None;
        }
        let site = self.run_blob_site()?;
        let lease = self.held_lease_id(run)?;
        let folders = orb_runtime::RunFolders::create(&self.app_data, run).ok()?;
        let undo = self
            .engine()
            .ok()
            .and_then(|engine| engine.undo_folder_path(run).ok());
        let recipients = self.run_blob_recipients(&site, &orb_id);
        if recipients.is_empty() {
            return None;
        }
        match upload_base_archive(
            &site,
            lease,
            folders.scratch(),
            undo.as_deref(),
            &[],
            &recipients,
        ) {
            Ok((_, hash, _, index)) => {
                let rebuildable: Vec<serde_json::Value> = index
                    .rebuildable
                    .iter()
                    .map(|folder| {
                        serde_json::json!({
                            "path": folder.path,
                            "lockfile": folder.lockfile,
                            "command": folder.command,
                        })
                    })
                    .collect();
                self.set_run_record_field(
                    run,
                    "rebuildable",
                    serde_json::Value::Array(rebuildable),
                );
                self.note_base_archive(run, index);
                self.set_run_record_field(
                    run,
                    "base_archive",
                    serde_json::Value::String(hash.clone()),
                );
                Some(hash)
            }
            Err(RunBlobError::TooLarge(size)) => {
                if let Some(state) = crate::ai::lock(&self.run_archives).get_mut(run) {
                    state.too_large = Some(size);
                }
                tracing::warn!(
                    size,
                    "a run's base archive is above the plan's largest file"
                );
                None
            }
            Err(error) => {
                tracing::warn!(%error, "a run's base archive didn't upload");
                None
            }
        }
    }

    /// Writes and uploads the delta archive for `run` against its last base.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn write_delta_archive(&self, run: &str) -> Option<String> {
        let orb_id = crate::ai::lock(&self.state)
            .runs
            .get(run)
            .and_then(|run| run.orb.as_ref().map(|orb| orb.orb_id.clone()))?;
        let base = self.base_archive_index(run)?;
        if self.holds_restricted(run) {
            return None;
        }
        let site = self.run_blob_site()?;
        let lease = self.held_lease_id(run)?;
        let folders = orb_runtime::RunFolders::create(&self.app_data, run).ok()?;
        let undo = self
            .engine()
            .ok()
            .and_then(|engine| engine.undo_folder_path(run).ok());
        let recipients = self.run_blob_recipients(&site, &orb_id);
        match upload_delta_archive(
            &site,
            lease,
            &base,
            folders.scratch(),
            undo.as_deref(),
            &[],
            &recipients,
        ) {
            Ok((_, hash, _)) => {
                self.set_run_record_field(
                    run,
                    "delta_archive",
                    serde_json::Value::String(hash.clone()),
                );
                Some(hash)
            }
            Err(error) => {
                tracing::warn!(%error, "a run's delta archive didn't upload");
                None
            }
        }
    }
}
