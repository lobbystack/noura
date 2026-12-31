//! Encrypted device names on the server (§7, §26): `PUT /v2/devices/{device}/name`,
//! `GET /v2/devices/names` (with optional `?recipient={device}`), and
//! `POST /v2/devices/names/envelopes`, plus expiry cleanup for unapproved
//! pending devices.

use std::collections::{BTreeMap, BTreeSet};

use sync_protocol::codec::{Decode, Encode, List, Nested, Sorted};
use sync_protocol::messages::{
    DeviceNameConflictDetail, DeviceNameEntry, DeviceNameEnvelopesRequest, DeviceNamesResponse,
    PutDeviceNameRequest,
};
use sync_protocol::padding::is_padded_ciphertext_length;
use sync_protocol::records::{
    Card, DeviceName, DeviceNameEnvelope, MAX_ACCOUNT_DEVICE_NAMES, MAX_DEVICE_NAME_ENVELOPES,
    Signed,
};
use sync_protocol::types::Id;

use crate::devices::UNBOUND;
use crate::policy;
use crate::{
    Backend, DeviceNameEnvelopeRow, DeviceNameRow, Error, ReadTxn, Refusal, Result, Session, Store,
    WriteTxn, refuse,
};

fn conflict(current_revision: u64) -> Error {
    Error::Refused(
        Refusal::new(
            "device_name_conflict",
            "the device name revision doesn't follow the server's current revision",
        )
        .detail(DeviceNameConflictDetail { current_revision }.to_bytes()),
    )
}

/// Returns the set of devices with an unexpired own-account approval request.
async fn pending_own_devices(
    txn: &mut impl ReadTxn,
    account: Id,
    now: u64,
) -> Result<BTreeSet<Id>> {
    let mut devices = BTreeSet::new();
    for row in txn.approval_requests(account).await? {
        let own =
            row.invitation.is_none() && row.workspace.is_none() && row.candidate_head.is_none();
        if own && row.expires_at > now {
            devices.insert(row.device);
        }
    }
    Ok(devices)
}

impl<B: Backend> Store<B> {
    /// `PUT /v2/devices/{device}/name`: stores a device's signed encrypted name
    /// record and replaces all of its envelopes in one transaction (§7).
    pub async fn put_device_name(
        &self,
        session: Session,
        device: Id,
        request: PutDeviceNameRequest,
    ) -> Result<()> {
        if session.device == UNBOUND || session.device != device {
            return Err(refuse(
                "forbidden",
                "a device publishes only its own device name",
            ));
        }
        if request.envelopes.is_empty() {
            return Err(refuse(
                "bad_request",
                "a device name update carries at least one envelope",
            ));
        }
        if request.envelopes.len() > MAX_DEVICE_NAME_ENVELOPES {
            return Err(refuse(
                "too_large",
                "a device name update carries at most 257 envelopes",
            ));
        }
        let record = request.record.0;
        if record.body.account != session.account || record.body.device != session.device {
            return Err(refuse(
                "forbidden",
                "the device name record names another account or device",
            ));
        }
        if !is_padded_ciphertext_length(record.body.ciphertext.len() as u64) {
            return Err(refuse(
                "padding_invalid",
                "the device name ciphertext length isn't a valid padded length",
            ));
        }
        let now = self.clock().now();
        write_txn!(self, |txn| {
            txn.lock_account(session.account).await?;
            let chain = policy::current_chain(txn, session.account).await?;
            let caller_card = if let Some(state) = chain
                .as_ref()
                .and_then(|c| c.card(&session.device).filter(|s| s.active_at(c.head_seqno())))
            {
                if state.recovery {
                    return Err(refuse(
                        "forbidden",
                        "a recovery identity never publishes a device name",
                    ));
                }
                state.card.clone()
            } else {
                let is_recovery = chain
                    .as_ref()
                    .is_some_and(|c| c.card(&session.device).is_some_and(|s| s.recovery));
                if is_recovery {
                    return Err(refuse(
                        "forbidden",
                        "a recovery identity never publishes a device name",
                    ));
                }
                let pending = pending_own_devices(txn, session.account, now).await?;
                if !pending.contains(&session.device) {
                    return Err(refuse(
                        "forbidden",
                        "only an active device or a pending approval candidate may publish a device name",
                    ));
                }
                match txn.enrolled_card(session.device).await? {
                    Some((account, bytes)) if account == session.account => {
                        Card::from_bytes(&bytes).map_err(Error::internal)?
                    }
                    _ => return Err(refuse("forbidden", "enroll this device first")),
                }
            };
            if record.verify(&caller_card.signing_public).is_err() {
                return Err(refuse(
                    "signature_invalid",
                    "the device name signature fails under the device's card",
                ));
            }
            let mut allowed_recipients: BTreeMap<Id, Card> = BTreeMap::new();
            if let Some(chain) = &chain {
                for state in chain.active_at(chain.head_seqno()) {
                    allowed_recipients.insert(state.card.device, state.card.clone());
                }
            }
            allowed_recipients.insert(caller_card.device, caller_card.clone());

            let mut seen_recipients = BTreeSet::new();
            let mut new_envelopes = Vec::with_capacity(request.envelopes.len());
            for env in &request.envelopes.0 {
                let env = &env.0;
                let body = &env.body;
                if body.account != session.account
                    || body.device != session.device
                    || body.revision != record.body.revision
                    || body.wrapping_device != session.device
                {
                    return Err(refuse(
                        "bad_request",
                        "an envelope doesn't match the device name record",
                    ));
                }
                if !seen_recipients.insert(body.recipient) {
                    return Err(refuse(
                        "bad_request",
                        "duplicate recipient in device name envelopes",
                    ));
                }
                let Some(recipient_card) = allowed_recipients.get(&body.recipient) else {
                    return Err(refuse(
                        "recipients_invalid",
                        "an envelope names a recipient that isn't an active card or the caller",
                    ));
                };
                if body.recipient_hpke_digest != recipient_card.hpke_digest() {
                    return Err(refuse(
                        "recipients_invalid",
                        "an envelope's recipient HPKE digest doesn't match the card",
                    ));
                }
                if env.verify(&caller_card.signing_public).is_err() {
                    return Err(refuse(
                        "signature_invalid",
                        "an envelope signature fails under the device's card",
                    ));
                }
                new_envelopes.push(DeviceNameEnvelopeRow {
                    device: session.device,
                    recipient: body.recipient,
                    revision: record.body.revision,
                    by_owner: true,
                    envelope: env.to_bytes(),
                });
            }
            new_envelopes.sort_by_key(|row| row.recipient);

            let record_bytes = record.to_bytes();
            if let Some(existing) = txn.device_name(session.account, session.device).await? {
                if existing.record == record_bytes {
                    let stored_envelopes =
                        txn.device_name_envelopes(session.account, session.device).await?;
                    let same_envelopes = stored_envelopes.len() == new_envelopes.len()
                        && stored_envelopes.iter().zip(&new_envelopes).all(|(a, b)| {
                            a.recipient == b.recipient
                                && a.revision == b.revision
                                && a.envelope == b.envelope
                        });
                    if same_envelopes {
                        return Ok(());
                    }
                }
                let expected = existing.revision.checked_add(1).unwrap_or(0);
                if record.body.revision != expected {
                    return Err(conflict(existing.revision));
                }
            } else {
                let existing_count = txn.device_names(session.account).await?.len();
                if existing_count >= MAX_ACCOUNT_DEVICE_NAMES {
                    return Err(refuse(
                        "too_large",
                        "the account already holds the maximum number of device name rows",
                    ));
                }
            }

            let row = DeviceNameRow {
                device: session.device,
                revision: record.body.revision,
                record: record_bytes,
            };
            txn.replace_device_name(session.account, &row, &new_envelopes)
                .await
        })
        .await
    }

    /// `GET /v2/devices/names` (with optional `?recipient={device}`): returns
    /// every active and pending own-account device name record for the
    /// session's account, the envelope addressed to `recipient` (when present
    /// at that revision), and the sorted `wrapped_for` recipient list (§7).
    pub async fn device_names(
        &self,
        session: Session,
        recipient: Option<Id>,
    ) -> Result<DeviceNamesResponse> {
        let target = recipient.unwrap_or(session.device);
        let now = self.clock().now();
        read_txn!(self, |txn| {
            let Some(chain) = policy::current_chain(txn, session.account).await? else {
                return Err(refuse("forbidden", "the account has no chain"));
            };
            let head = chain.head_seqno();
            let recovery_read = session.recovery.is_some_and(|recovery_id| {
                target == recovery_id
                    && chain
                        .card(&recovery_id)
                        .is_some_and(|s| s.recovery && s.active_at(head))
            });
            let active_read = target == session.device
                && chain
                    .card(&session.device)
                    .is_some_and(|s| !s.recovery && s.active_at(head));
            if !recovery_read && !active_read {
                return Err(refuse(
                    "forbidden",
                    "only an active device or a proven recovery session may read device names",
                ));
            }

            let mut allowed_devices: BTreeSet<Id> = chain
                .active_at(head)
                .into_iter()
                .filter(|s| !s.recovery)
                .map(|s| s.card.device)
                .collect();
            allowed_devices.extend(pending_own_devices(txn, session.account, now).await?);

            let rows = txn.device_names(session.account).await?;
            let all_envelopes = txn.account_device_name_envelopes(session.account).await?;
            let mut envelopes_by_device: BTreeMap<Id, Vec<DeviceNameEnvelopeRow>> = BTreeMap::new();
            for env in all_envelopes {
                envelopes_by_device.entry(env.device).or_default().push(env);
            }

            let mut entries = Vec::new();
            for row in rows {
                if !allowed_devices.contains(&row.device) {
                    continue;
                }
                if entries.len() >= MAX_ACCOUNT_DEVICE_NAMES {
                    break;
                }
                let record = Signed::<DeviceName>::from_bytes(&row.record).map_err(|_| {
                    Error::internal("a stored device name record doesn't decode")
                })?;
                let mut my_envelope = None;
                let mut wrapped = Vec::new();
                if let Some(envs) = envelopes_by_device.remove(&row.device) {
                    for env in envs {
                        if env.revision != row.revision {
                            continue;
                        }
                        if env.recipient == target {
                            let decoded = Signed::<DeviceNameEnvelope>::from_bytes(&env.envelope)
                                .map_err(|_| {
                                Error::internal("a stored device name envelope doesn't decode")
                            })?;
                            my_envelope = Some(Nested(decoded));
                        }
                        wrapped.push(env.recipient);
                    }
                }
                let wrapped_for = Sorted::new(wrapped)
                    .map_err(|_| Error::internal("stored device name envelopes weren't unique"))?;
                entries.push(DeviceNameEntry {
                    record: Nested(record),
                    envelope: my_envelope,
                    wrapped_for,
                });
            }
            Ok(DeviceNamesResponse {
                entries: List(entries),
            })
        })
        .await
    }

    /// `POST /v2/devices/names/envelopes`: backfills key envelopes for active
    /// cards on the account's current chain (including the active recovery
    /// identity) (§7).
    pub async fn post_device_name_envelopes(
        &self,
        session: Session,
        request: DeviceNameEnvelopesRequest,
    ) -> Result<()> {
        if request.envelopes.is_empty() {
            return Err(refuse(
                "bad_request",
                "an envelope backfill carries at least one envelope",
            ));
        }
        if request.envelopes.len() > MAX_DEVICE_NAME_ENVELOPES {
            return Err(refuse(
                "too_large",
                "an envelope backfill carries at most 257 envelopes",
            ));
        }
        write_txn!(self, |txn| {
            txn.lock_account(session.account).await?;
            let Some(chain) = policy::current_chain(txn, session.account).await? else {
                return Err(refuse("forbidden", "the account has no chain"));
            };
            let head = chain.head_seqno();
            let Some(caller_state) = chain
                .card(&session.device)
                .filter(|s| !s.recovery && s.active_at(head))
            else {
                return Err(refuse(
                    "forbidden",
                    "only an active device of the account may backfill device name envelopes",
                ));
            };
            let caller_card = caller_state.card.clone();
            let active_cards: BTreeMap<Id, Card> = chain
                .active_at(head)
                .into_iter()
                .map(|s| (s.card.device, s.card.clone()))
                .collect();

            let mut to_store = Vec::with_capacity(request.envelopes.len());
            for env in &request.envelopes.0 {
                let env = &env.0;
                let body = &env.body;
                if body.account != session.account || body.wrapping_device != session.device {
                    return Err(refuse(
                        "forbidden",
                        "an envelope names another account or wrapping device",
                    ));
                }
                if env.verify(&caller_card.signing_public).is_err() {
                    return Err(refuse(
                        "signature_invalid",
                        "an envelope signature fails under the wrapping device's card",
                    ));
                }
                let Some(recipient_card) = active_cards.get(&body.recipient) else {
                    return Err(refuse(
                        "recipients_invalid",
                        "an envelope names a recipient that isn't an active card on the chain",
                    ));
                };
                if body.recipient_hpke_digest != recipient_card.hpke_digest() {
                    return Err(refuse(
                        "recipients_invalid",
                        "an envelope's recipient HPKE digest doesn't match the card",
                    ));
                }
                let Some(stored) = txn.device_name(session.account, body.device).await? else {
                    return Err(refuse("not_found", "no stored device name for that device"));
                };
                if stored.revision != body.revision {
                    return Err(conflict(stored.revision));
                }
                to_store.push(DeviceNameEnvelopeRow {
                    device: body.device,
                    recipient: body.recipient,
                    revision: body.revision,
                    by_owner: body.wrapping_device == body.device,
                    envelope: env.to_bytes(),
                });
            }

            for row in &to_store {
                txn.upsert_device_name_envelope(session.account, row)
                    .await?;
            }
            Ok(())
        })
        .await
    }
}

/// Deletes any `device_names` (and their envelopes) whose `device` is neither
/// an active non-recovery card on the account's current chain nor present in
/// an unexpired own-account `approval_requests` row (§7).
pub(crate) async fn delete_expired_device_names(
    txn: &mut impl WriteTxn,
    now: u64,
) -> Result<u64> {
    let accounts = txn.device_name_accounts().await?;
    let mut deleted = 0;
    for account in accounts {
        txn.lock_account(account).await?;
        let active: BTreeSet<Id> = match policy::current_chain(txn, account).await? {
            Some(chain) => chain
                .active_at(chain.head_seqno())
                .into_iter()
                .filter(|s| !s.recovery)
                .map(|s| s.card.device)
                .collect(),
            None => BTreeSet::new(),
        };
        let pending = pending_own_devices(txn, account, now).await?;
        let orphans: Vec<Id> = txn
            .device_names(account)
            .await?
            .into_iter()
            .map(|row| row.device)
            .filter(|device| !active.contains(device) && !pending.contains(device))
            .collect();
        if !orphans.is_empty() {
            deleted += txn.delete_device_names(account, &orphans).await?;
        }
    }
    Ok(deleted)
}
