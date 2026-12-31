//! Client-side encrypted device names (docs/workspace-format/sync-v2.md §7):
//! local override storage in app data, BLAKE3-authenticated revision cache per
//! `restore_generation`, full 8-rule verification of server records and HPKE
//! envelopes, publishing with `device_name_conflict` retry, envelope backfill,
//! and deterministic duplicate-name disambiguation.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sync_key_envelope::v2::{
    DeviceKeys, DeviceNameEnvelopeHeader, unwrap_device_name, wrap_device_name,
    wrap_device_name_for_cards,
};
use sync_protocol::account::AccountChain;
use sync_protocol::codec::{Bytes, Decode, List, Nested, Text};
use sync_protocol::crypto::{keyed_hash, random_array, random_nonce};
use sync_protocol::messages::{
    DeviceNameConflictDetail, DeviceNameEnvelopesRequest, DeviceNamesResponse, PutDeviceNameRequest,
};
use sync_protocol::records::{
    Card, DeviceName, DeviceNamePayload, MAX_DEVICE_NAME_ENVELOPES, Signed, sanitize_device_name,
};
use sync_protocol::types::{Digest, Id, Nonce, SecretKey};
use zeroize::Zeroizing;

use super::{SyncClient, SyncError};

/// Local custom device name override stored in app data (never in workspace files).
pub const DEVICE_NAME_OVERRIDE_FILE: &str = "device-name-override.txt";

/// Local BLAKE3-authenticated cache of accepted device name revisions and names.
pub const DEVICE_NAMES_CACHE_FILE: &str = "device-names-cache.json";

/// Whether `error` means an older sync server doesn't implement the device-name
/// routes yet (HTTP 404 / `not_found`).
pub fn is_unsupported_device_names(error: &SyncError) -> bool {
    matches!(
        error,
        SyncError::Refused { code, status, .. } if code == "not_found" || *status == 404
    )
}

fn override_path(app_data: &Path) -> PathBuf {
    app_data.join("sync").join(DEVICE_NAME_OVERRIDE_FILE)
}

/// Reads the sanitized local custom override from app data, if set.
pub fn read_local_override(app_data: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(override_path(app_data)).ok()?;
    sanitize_device_name(&raw)
}

/// Stores a sanitized local custom override in app data (or deletes it when
/// `raw` sanitizes to `None`). Returns the resulting sanitized override, if any.
pub fn write_local_override(app_data: &Path, raw: &str) -> Result<Option<String>, SyncError> {
    let path = override_path(app_data);
    let Some(clean) = sanitize_device_name(raw) else {
        delete_local_override(app_data);
        return Ok(None);
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| super::local_failure("Noura couldn't save the device name.", e))?;
    }
    let mut file = atomic_write_file::AtomicWriteFile::options()
        .open(&path)
        .map_err(|e| super::local_failure("Noura couldn't save the device name.", e))?;
    file.write_all(clean.as_bytes())
        .and_then(|()| file.commit())
        .map_err(|e| super::local_failure("Noura couldn't save the device name.", e))?;
    Ok(Some(clean))
}

/// Deletes the local custom override from app data (called on sign-out or reset).
pub fn delete_local_override(app_data: &Path) {
    let path = override_path(app_data);
    if let Err(error) = std::fs::remove_file(&path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "couldn't remove local device name override");
    }
}

/// Resolves this device's effective display name: local custom override in app
/// data if present, otherwise sanitized OS name.
pub fn effective_device_name(app_data: &Path, os_name: Option<&str>) -> Option<String> {
    read_local_override(app_data).or_else(|| os_name.and_then(sanitize_device_name))
}

/// One device's cached accepted revision and display name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedDeviceName {
    /// Highest accepted revision in the cache's `restore_generation`.
    pub revision: u64,
    /// Last accepted sanitized display name.
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct StoredCache {
    restore_generation: u64,
    entries: BTreeMap<Id, CachedDeviceName>,
    #[serde(default)]
    own_published_revision: u64,
    #[serde(default)]
    own_published_name: Option<String>,
}

/// Local BLAKE3-authenticated cache of accepted device name revisions and names,
/// scoped to one device's `state_dir` and keyed by its journal key.
#[derive(Clone, Debug)]
pub struct DeviceNameCache {
    path: PathBuf,
    key: SecretKey,
    data: StoredCache,
}

impl DeviceNameCache {
    /// Opens or initializes the cache in `state_dir` under `mac_key`. A tampered
    /// or unreadable file is discarded safely (falling back to empty state) so
    /// device names never halt workspace sync.
    pub fn open(state_dir: &Path, mac_key: &SecretKey, restore_generation: u64) -> Self {
        let path = state_dir.join(DEVICE_NAMES_CACHE_FILE);
        let mut data = std::fs::read(&path)
            .ok()
            .and_then(|bytes| parse_cache(mac_key, &bytes))
            .unwrap_or_else(|| StoredCache {
                restore_generation,
                ..StoredCache::default()
            });
        let mut cache = Self {
            path,
            key: mac_key.clone(),
            data: StoredCache::default(),
        };
        if restore_generation > data.restore_generation {
            // §7 / §14: on a restore_generation advance, clear the revision cache
            // so the server's restored lower revision is accepted and this device
            // republishes its own name.
            data.restore_generation = restore_generation;
            data.entries.clear();
            data.own_published_revision = 0;
            data.own_published_name = None;
            cache.data = data;
            cache.save();
        } else {
            if data.restore_generation == 0 && restore_generation > 0 {
                data.restore_generation = restore_generation;
            }
            cache.data = data;
        }
        cache
    }

    /// Updates `restore_generation`; if it advanced, clears the revision cache.
    pub fn observe_generation(&mut self, restore_generation: u64) {
        if restore_generation > self.data.restore_generation {
            self.data.restore_generation = restore_generation;
            self.data.entries.clear();
            self.data.own_published_revision = 0;
            self.data.own_published_name = None;
            self.save();
        }
    }

    /// Highest accepted revision for `device` in the current `restore_generation`.
    pub fn accepted_revision(&self, device: &Id) -> u64 {
        self.data
            .entries
            .get(device)
            .map_or(0, |entry| entry.revision)
    }

    /// Cached display name for `device` (useful for alerts about recently removed devices).
    pub fn cached_name(&self, device: &Id) -> Option<&str> {
        self.data
            .entries
            .get(device)
            .map(|entry| entry.name.as_str())
    }

    /// All cached names.
    pub fn cached_names(&self) -> BTreeMap<Id, String> {
        self.data
            .entries
            .iter()
            .map(|(id, entry)| (*id, entry.name.clone()))
            .collect()
    }

    /// Last revision this device published.
    pub fn own_published_revision(&self) -> u64 {
        self.data.own_published_revision
    }

    /// Last name this device published.
    pub fn own_published_name(&self) -> Option<&str> {
        self.data.own_published_name.as_deref()
    }

    /// Records a verified device name revision.
    pub fn record_accepted(&mut self, device: Id, revision: u64, name: String) {
        let changed = match self.data.entries.get(&device) {
            Some(existing) if existing.revision == revision && existing.name == name => false,
            Some(existing) if revision < existing.revision => return,
            _ => true,
        };
        if changed {
            self.data
                .entries
                .insert(device, CachedDeviceName { revision, name });
            self.save();
        }
    }

    /// Records that this device published `name` at `revision`.
    pub fn record_own_publish(&mut self, device: Id, revision: u64, name: String) {
        self.data.own_published_revision = revision;
        self.data.own_published_name = Some(name.clone());
        self.data
            .entries
            .insert(device, CachedDeviceName { revision, name });
        self.save();
    }

    fn save(&self) {
        let Ok(json) = serde_json::to_vec(&self.data) else {
            return;
        };
        let mac = keyed_hash(&self.key, &json).to_hex();
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut file) = atomic_write_file::AtomicWriteFile::options().open(&self.path) {
            let _ = file
                .write_all(mac.as_bytes())
                .and_then(|()| file.write_all(b"\n"))
                .and_then(|()| file.write_all(&json))
                .and_then(|()| file.commit());
        }
    }
}

fn parse_cache(key: &SecretKey, bytes: &[u8]) -> Option<StoredCache> {
    let split = bytes.iter().position(|b| *b == b'\n')?;
    let (mac, json) = (&bytes[..split], &bytes[split + 1..]);
    let mac = Digest::from_hex(std::str::from_utf8(mac).ok()?)?;
    if keyed_hash(key, json) != mac {
        return None;
    }
    serde_json::from_slice(json).ok()
}

/// One verified, decrypted device name entry from `GET /v2/devices/names`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecryptedDeviceName {
    /// Sanitized UTF-8 display name.
    pub name: String,
    /// Accepted record revision.
    pub revision: u64,
    /// Recipient IDs that currently hold an envelope for this revision.
    pub wrapped_for: Vec<Id>,
}

/// Result of verifying a `GET /v2/devices/names` response.
pub struct VerifiedDeviceNames {
    /// Verified device names by device ID.
    pub names: BTreeMap<Id, DecryptedDeviceName>,
    /// Unwrapped `name_key`s held in zeroizing memory for envelope backfill.
    pub keys: BTreeMap<Id, Zeroizing<SecretKey>>,
}

impl std::fmt::Debug for VerifiedDeviceNames {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VerifiedDeviceNames")
            .field("names", &self.names)
            .finish_non_exhaustive()
    }
}

/// Verifies every entry of `response` against the 8 client rules of §7:
/// 1. `record.account == own_account`, `record.device` is active non-recovery on
///    `chain` or an unexpired own-account pending card in `pending_cards`.
/// 2. `record.sig` verifies under that card's `signing_public`.
/// 3. `envelope` matches `account`, `device`, `revision`, `reader_card.device`,
///    and `reader_card.hpke_digest()`.
/// 4. `envelope.wrapping_device` is either `record.device` (non-recovery) or an
///    active non-recovery card on `chain`, and `envelope.sig` verifies under it.
/// 5. `unwrap_device_name` recovers `name_key` and `record.key_check` matches.
/// 6. AEAD open + Padmé unpad + `DeviceNamePayload` decode succeed.
/// 7. `sanitize_device_name` produces `Some(name)`.
/// 8. `record.revision >= cache.accepted_revision(device)` when `cache` is provided.
pub fn verify_device_names_response(
    response: &DeviceNamesResponse,
    own_account: Id,
    chain: &AccountChain,
    pending_cards: &BTreeMap<Id, Card>,
    reader_keys: &DeviceKeys,
    reader_card: &Card,
    mut cache: Option<&mut DeviceNameCache>,
) -> VerifiedDeviceNames {
    let head = chain.head_seqno();
    let active_non_recovery: BTreeMap<Id, &Card> = chain
        .active_at(head)
        .into_iter()
        .filter(|state| !state.recovery)
        .map(|state| (state.card.device, &state.card))
        .collect();

    let mut names = BTreeMap::new();
    let mut keys = BTreeMap::new();

    for entry in &response.entries.0 {
        let record = &entry.record.0;
        let body = &record.body;
        if body.account != own_account {
            tracing::warn!("discarded device name record for wrong account");
            continue;
        }
        // Rule 1: active non-recovery card or pending own-account approval card.
        let signer_card = match active_non_recovery.get(&body.device).copied() {
            Some(card) => card,
            None => match pending_cards.get(&body.device) {
                Some(card) if card.account == own_account && chain.card(&body.device).is_none() => {
                    card
                }
                _ => {
                    tracing::warn!("discarded device name record for unlisted or recovery device");
                    continue;
                }
            },
        };
        // Rule 2: record signature verifies under signer_card.
        if record.verify(&signer_card.signing_public).is_err() {
            tracing::warn!("discarded device name record with invalid signature");
            continue;
        }
        // Rule 3: envelope present and matches record & reader card.
        let Some(envelope_nested) = entry.envelope.as_ref() else {
            continue;
        };
        let envelope = &envelope_nested.0;
        let env_body = &envelope.body;
        if env_body.account != own_account
            || env_body.device != body.device
            || env_body.revision != body.revision
            || env_body.recipient != reader_card.device
            || env_body.recipient_hpke_digest != reader_card.hpke_digest()
        {
            tracing::warn!("discarded device name envelope with mismatched header");
            continue;
        }
        // Rule 4: wrapping_device is record.device (non-recovery) or active non-recovery card.
        let wrapper_card = if env_body.wrapping_device == body.device {
            signer_card
        } else if let Some(card) = active_non_recovery.get(&env_body.wrapping_device).copied() {
            card
        } else {
            tracing::warn!("discarded device name envelope from unauthorized wrapper");
            continue;
        };
        if envelope.verify(&wrapper_card.signing_public).is_err() {
            tracing::warn!("discarded device name envelope with invalid signature");
            continue;
        }
        // Rule 5: unwrap HPKE key and verify key_check.
        let Ok(name_key) = unwrap_device_name(env_body, reader_keys, reader_card) else {
            tracing::warn!("discarded device name envelope that failed HPKE open");
            continue;
        };
        let name_key = Zeroizing::new(name_key);
        // Rule 6: key_check + XChaCha20-Poly1305 + Padmé + payload decode.
        let Ok(payload) = body.open_payload(&name_key) else {
            tracing::warn!("discarded device name record that failed decryption or key_check");
            continue;
        };
        // Rule 7: sanitize_device_name succeeds.
        let Some(clean_name) = sanitize_device_name(payload.name.as_str()) else {
            tracing::warn!("discarded device name record with unusable sanitized name");
            continue;
        };
        // Rule 8: monotonic revision check per restore_generation.
        if let Some(cache) = cache.as_deref() {
            let floor = cache.accepted_revision(&body.device);
            if body.revision < floor {
                tracing::warn!(
                    revision = body.revision,
                    floor,
                    "discarded rolled-back device name revision"
                );
                continue;
            }
        }
        if let Some(cache) = cache.as_deref_mut() {
            cache.record_accepted(body.device, body.revision, clean_name.clone());
        }
        names.insert(
            body.device,
            DecryptedDeviceName {
                name: clean_name,
                revision: body.revision,
                wrapped_for: entry.wrapped_for.to_vec(),
            },
        );
        keys.insert(body.device, name_key);
    }

    VerifiedDeviceNames { names, keys }
}

/// Outcome of publishing this device's own encrypted name.
pub enum PublishOutcome {
    /// Published at `revision` with fresh `name_key`.
    Published {
        revision: u64,
        name_key: Zeroizing<SecretKey>,
    },
    /// Older server returned 404 / `not_found`.
    Unsupported,
}

fn build_put_request(
    account: Id,
    keys: &DeviceKeys,
    revision: u64,
    clean_name: &str,
    recipients: &[Card],
) -> Result<(Zeroizing<SecretKey>, PutDeviceNameRequest), SyncError> {
    let name_key = Zeroizing::new(SecretKey(
        random_array().map_err(|e| SyncError::Invalid(format!("no randomness: {e}")))?,
    ));
    let nonce: Nonce =
        random_nonce().map_err(|e| SyncError::Invalid(format!("no randomness: {e}")))?;
    let mut record = DeviceName {
        account,
        device: keys.device(),
        revision,
        key_check: Digest::ZERO,
        nonce: Nonce::ZERO,
        ciphertext: Bytes::default(),
    };
    let payload = DeviceNamePayload {
        name: Text::new(clean_name).map_err(|e| SyncError::Invalid(e.name().to_owned()))?,
    };
    record.seal_payload(&payload, &name_key, nonce);
    let signed_record = Signed::sign(record, keys.signing());
    let header = DeviceNameEnvelopeHeader {
        account,
        device: keys.device(),
        revision,
        wrapping_device: keys.device(),
    };
    // Deduplicate recipients by device ID while preserving order.
    let mut seen = BTreeSet::new();
    let unique: Vec<Card> = recipients
        .iter()
        .filter(|card| seen.insert(card.device))
        .cloned()
        .collect();
    let envelopes = wrap_device_name_for_cards(&header, &name_key, &unique, keys)
        .map_err(|e| SyncError::Invalid(e.to_string()))?
        .into_iter()
        .map(Nested)
        .collect();
    Ok((
        name_key,
        PutDeviceNameRequest {
            record: Nested(signed_record),
            envelopes: List(envelopes),
        },
    ))
}

/// Publishes `clean_name` at `revision` wrapped for `recipients`. If the server
/// answers `device_name_conflict`, retries once at `current_revision + 1` with
/// a fresh `name_key`. Tolerates `404` / `not_found` from older servers.
pub async fn publish_own_device_name(
    client: &mut SyncClient,
    keys: &DeviceKeys,
    account: Id,
    recipients: &[Card],
    raw_name: &str,
    revision: u64,
) -> Result<PublishOutcome, SyncError> {
    let Some(clean_name) = sanitize_device_name(raw_name) else {
        return Ok(PublishOutcome::Unsupported);
    };
    let mut attempt_rev = revision.max(1);
    for attempt in 0..2 {
        let (name_key, req) =
            build_put_request(account, keys, attempt_rev, &clean_name, recipients)?;
        match client.put_device_name(keys.device(), &req).await {
            Ok(()) => {
                return Ok(PublishOutcome::Published {
                    revision: attempt_rev,
                    name_key,
                });
            }
            Err(error) if is_unsupported_device_names(&error) => {
                return Ok(PublishOutcome::Unsupported);
            }
            Err(SyncError::Refused {
                code,
                detail: Some(detail),
                ..
            }) if code == "device_name_conflict" && attempt == 0 => {
                let conflict = DeviceNameConflictDetail::from_bytes(&detail)
                    .map_err(|e| SyncError::Invalid(e.to_string()))?;
                attempt_rev = conflict.current_revision.saturating_add(1).max(1);
            }
            Err(error) => return Err(error),
        }
    }
    Err(SyncError::Invalid(
        "Noura couldn't publish the device name. Try again in a moment.".into(),
    ))
}

/// Publishes a pending approval candidate's device name right after posting
/// its own-account approval request (§7). Reads the account's current chain,
/// verifies it with `AccountChain::verify`, and wraps `name_key` for every
/// active card on that chain plus the candidate itself. Never fails sign-in
/// if the server doesn't support device names yet.
pub async fn publish_pending_device_name(
    client: &mut SyncClient,
    keys: &DeviceKeys,
    account: Id,
    raw_name: &str,
) {
    let Some(clean_name) = sanitize_device_name(raw_name) else {
        return;
    };
    let Ok((links, _)) = client.whole_chain(account, None).await else {
        return;
    };
    let Ok(chain) = AccountChain::verify(&links, &BTreeSet::new()) else {
        return;
    };
    let mut recipients: Vec<Card> = chain
        .active_at(chain.head_seqno())
        .into_iter()
        .map(|s| s.card.clone())
        .collect();
    recipients.push(keys.card(account));
    if let Err(error) =
        publish_own_device_name(client, keys, account, &recipients, &clean_name, 1).await
    {
        tracing::debug!(?error, "pending device name publish skipped");
    }
}

/// Backfills missing envelopes for every active card on `chain` (including the
/// active recovery identity) across all active devices in `verified`.
pub async fn backfill_missing_envelopes(
    client: &mut SyncClient,
    own_keys: &DeviceKeys,
    account: Id,
    chain: &AccountChain,
    verified: &VerifiedDeviceNames,
    only_recipients: Option<&[Card]>,
) -> Result<(), SyncError> {
    let head = chain.head_seqno();
    let active_cards: Vec<Card> = match only_recipients {
        Some(cards) => cards.to_vec(),
        None => chain
            .active_at(head)
            .into_iter()
            .map(|s| s.card.clone())
            .collect(),
    };
    let active_non_recovery: BTreeSet<Id> = chain
        .active_at(head)
        .into_iter()
        .filter(|s| !s.recovery)
        .map(|s| s.card.device)
        .collect();

    let mut envelopes = Vec::new();
    for (device, info) in &verified.names {
        if !active_non_recovery.contains(device) {
            continue;
        }
        let Some(name_key) = verified.keys.get(device) else {
            continue;
        };
        let header = DeviceNameEnvelopeHeader {
            account,
            device: *device,
            revision: info.revision,
            wrapping_device: own_keys.device(),
        };
        for recipient in &active_cards {
            if info.wrapped_for.contains(&recipient.device) {
                continue;
            }
            if let Ok(env) = wrap_device_name(&header, name_key, recipient, own_keys) {
                envelopes.push(Nested(env));
            }
        }
    }

    for chunk in envelopes.chunks(MAX_DEVICE_NAME_ENVELOPES) {
        let req = DeviceNameEnvelopesRequest {
            envelopes: List(chunk.to_vec()),
        };
        match client.post_device_name_envelopes(&req).await {
            Ok(()) => {}
            Err(error) if is_unsupported_device_names(&error) => return Ok(()),
            // A concurrent rename moved the revision; the next refresh will catch up.
            Err(SyncError::Refused { code, .. })
                if code == "device_name_conflict" || code == "not_found" => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Computes deterministic disambiguation numbers for active non-recovery devices
/// ordered by `added_at` ascending (chain order, identical across every device).
///
/// - When 2+ devices share the exact same name (case-insensitive trimmed equality):
///   first gets `None` (`iPhone`), second gets `Some(2)` (`iPhone (2)`), third `Some(3)`.
/// - When 2+ devices are unnamed (`None`):
///   first gets `Some(1)` (`Device (1)`), second `Some(2)` (`Device (2)`).
/// - When only 1 device is in a group, it gets `None`.
pub fn disambiguate_active_devices(
    devices: &[(Id, u64, Option<&str>)],
) -> BTreeMap<Id, Option<u32>> {
    let mut ordered: Vec<(Id, u64, Option<&str>)> = devices.to_vec();
    ordered.sort_by_key(|(id, added_at, _)| (*added_at, *id));

    let mut groups: BTreeMap<Option<String>, Vec<Id>> = BTreeMap::new();
    for (id, _, name) in ordered {
        let key = name.map(|n| n.trim().to_lowercase());
        groups.entry(key).or_default().push(id);
    }

    let mut result = BTreeMap::new();
    for (key, ids) in groups {
        if ids.len() <= 1 {
            if let Some(id) = ids.first() {
                result.insert(*id, None);
            }
            continue;
        }
        match key {
            Some(_) => {
                for (index, id) in ids.into_iter().enumerate() {
                    let num = if index == 0 {
                        None
                    } else {
                        Some((index + 1) as u32)
                    };
                    result.insert(id, num);
                }
            }
            None => {
                for (index, id) in ids.into_iter().enumerate() {
                    result.insert(id, Some((index + 1) as u32));
                }
            }
        }
    }
    result
}

/// Computes deterministic disambiguation numbers for pending approval requests
/// in request list order.
pub fn disambiguate_pending_requests(requests: &[(Id, Option<&str>)]) -> Vec<Option<u32>> {
    let mut groups: BTreeMap<Option<String>, Vec<usize>> = BTreeMap::new();
    for (index, (_, name)) in requests.iter().enumerate() {
        let key = name.map(|n| n.trim().to_lowercase());
        groups.entry(key).or_default().push(index);
    }
    let mut out = vec![None; requests.len()];
    for (key, indices) in groups {
        if indices.len() <= 1 {
            continue;
        }
        match key {
            Some(_) => {
                for (pos, idx) in indices.into_iter().enumerate() {
                    out[idx] = (pos > 0).then_some((pos + 1) as u32);
                }
            }
            None => {
                for (pos, idx) in indices.into_iter().enumerate() {
                    out[idx] = Some((pos + 1) as u32);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disambiguates_duplicate_named_and_unnamed_devices_by_chain_order() {
        let a = Id([1; 16]);
        let b = Id([2; 16]);
        let c = Id([3; 16]);
        let d = Id([4; 16]);
        let e = Id([5; 16]);
        let map = disambiguate_active_devices(&[
            (b, 5, Some("iphone")),
            (a, 1, Some("iPhone")),
            (c, 9, Some("MacBook Pro")),
            (e, 12, None),
            (d, 7, None),
        ]);
        assert_eq!(map[&a], None, "earliest iPhone gets no suffix");
        assert_eq!(map[&b], Some(2), "second iPhone gets (2)");
        assert_eq!(map[&c], None, "unique MacBook Pro gets no suffix");
        assert_eq!(map[&d], Some(1), "first unnamed gets (1)");
        assert_eq!(map[&e], Some(2), "second unnamed gets (2)");
    }

    #[test]
    fn disambiguates_pending_requests_in_order() {
        let a = Id([1; 16]);
        let b = Id([2; 16]);
        let c = Id([3; 16]);
        let d = Id([4; 16]);
        let nums = disambiguate_pending_requests(&[
            (a, Some("iPad")),
            (b, None),
            (c, Some("ipad")),
            (d, None),
        ]);
        assert_eq!(nums, vec![None, Some(1), Some(2), Some(2)]);
    }

    #[test]
    fn local_override_round_trips_and_clears() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_local_override(dir.path()), None);
        assert_eq!(
            effective_device_name(dir.path(), Some("MacBook Pro")).as_deref(),
            Some("MacBook Pro")
        );
        assert_eq!(
            write_local_override(dir.path(), "  Work\tLaptop  ")
                .unwrap()
                .as_deref(),
            Some("Work Laptop")
        );
        assert_eq!(
            effective_device_name(dir.path(), Some("MacBook Pro")).as_deref(),
            Some("Work Laptop")
        );
        // Clearing reverts to OS name.
        assert_eq!(write_local_override(dir.path(), "   ").unwrap(), None);
        assert_eq!(
            effective_device_name(dir.path(), Some("MacBook Pro")).as_deref(),
            Some("MacBook Pro")
        );
        // Generic OS name returns None.
        assert_eq!(effective_device_name(dir.path(), Some("localhost")), None);
    }

    #[test]
    fn cache_resets_on_restore_generation_advance_and_rejects_tampering() {
        let dir = tempfile::tempdir().unwrap();
        let key = SecretKey([0x42; 32]);
        let dev = Id([0x01; 16]);
        let mut cache = DeviceNameCache::open(dir.path(), &key, 10);
        cache.record_accepted(dev, 3, "Laptop".into());
        assert_eq!(cache.accepted_revision(&dev), 3);

        // Reload with same generation keeps floor.
        let reloaded = DeviceNameCache::open(dir.path(), &key, 10);
        assert_eq!(reloaded.accepted_revision(&dev), 3);

        // Tampering with file discards cache safely.
        let path = dir.path().join(DEVICE_NAMES_CACHE_FILE);
        let mut bytes = std::fs::read(&path).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        std::fs::write(&path, bytes).unwrap();
        let tampered = DeviceNameCache::open(dir.path(), &key, 10);
        assert_eq!(tampered.accepted_revision(&dev), 0);

        // Restore generation advance clears revision floor.
        let mut cache = DeviceNameCache::open(dir.path(), &key, 10);
        cache.record_accepted(dev, 5, "Laptop".into());
        let after_restore = DeviceNameCache::open(dir.path(), &key, 11);
        assert_eq!(after_restore.accepted_revision(&dev), 0);
    }
}
