//! Run blobs and browser-state blobs (§35): their uploads over the tus
//! subset of §21, the envelopes that carry each blob's fresh key to the
//! recipient cards, the quota they count toward, and the collector that
//! takes a run's blobs 24 hours after its lease closes.

use std::collections::BTreeSet;
use std::sync::Arc;

use sync_protocol::blob::{
    MAX_BLOB_FILE, SEGMENT_LEN, blob_ciphertext_len, ciphertext_digest, digest_of_segment_hashes,
    is_valid_blob_ciphertext_len,
};
use sync_protocol::codec::{Bytes, Decode, Encode, List, Nested};
use sync_protocol::policy::{PolicyChain, Snapshot};
use sync_protocol::records::{
    BlobEnvelope, BlobEnvelopeKind, BrowserStateBody, MAX_BLOB_RECIPIENTS, Signed,
};
use sync_protocol::types::{Digest, Id};

use crate::reads::reader;
use crate::{
    Backend, BrowserStateRow, LockPlan, ReadTxn, Result, RunBlobRow, RunBlobToCollect,
    RunBlobUpload, Session, Store, UPLOAD_TTL, WriteTxn, policy, refuse,
};

/// What a run blob's creation names in `Upload-Length` and `Upload-Metadata`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunBlobCreation {
    /// The blob ID.
    pub blob: Id,
    /// The padded ciphertext length.
    pub length: u64,
    /// `ciphertext_digest`.
    pub digest: Digest,
}

/// What recording a run blob segment did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunBlobRecorded {
    /// The offset moved; the row says whether the upload completed.
    Stored(RunBlobRow),
    /// The upload reached its length with another digest, and the store
    /// dropped its row. The caller deletes these segments' objects and
    /// answers `blob_digest_mismatch`.
    Discarded(Vec<Digest>),
}

const SEGMENT: u64 = SEGMENT_LEN as u64;
const PASS_LIMIT: u32 = 4_096;

/// The policy, after checking that the session's device is active.
async fn active(
    txn: &mut impl ReadTxn,
    cache: &policy::PolicyCache,
    session: Session,
    workspace: Id,
) -> Result<(Arc<PolicyChain>, Id)> {
    let (_, policy) = policy::load(txn, cache, workspace)
        .await?
        .ok_or_else(|| refuse("not_found", "no such workspace"))?;
    let Some(device) = reader(policy.head_snapshot(), session) else {
        return Err(refuse(
            "forbidden",
            "the device isn't active in this workspace",
        ));
    };
    Ok((policy, device))
}

/// The lock plan of a run blob write: the shared policy lock. The row's
/// primary key and transaction serialization guard concurrent uploads.
fn plan(workspace: Id) -> LockPlan {
    LockPlan {
        workspace: Some(workspace),
        policy_exclusive: false,
        key_sequence: false,
        domains: Vec::new(),
        blobs: Vec::new(),
    }
}

/// Checks one blob's envelopes against the verified policy: every envelope
/// names this workspace, kind and slot, a distinct active card of `account`
/// with the matching HPKE digest, and is signed by the active uploading
/// device `uploader`. A removed card never appears in the active snapshot,
/// so its envelope is refused after its removal.
fn check_envelopes(
    snapshot: &Snapshot,
    workspace: Id,
    account: Id,
    uploader: Id,
    kind: BlobEnvelopeKind,
    slot: Id,
    envelopes: &[Signed<BlobEnvelope>],
) -> Result<()> {
    if envelopes.is_empty() || envelopes.len() > MAX_BLOB_RECIPIENTS {
        return Err(refuse(
            "recipients_invalid",
            "a blob needs one envelope per recipient card, at most 256",
        ));
    }
    let mut recipients = BTreeSet::new();
    for signed in envelopes {
        let body = &signed.body;
        if body.workspace != workspace || body.kind != kind || body.slot != slot {
            return Err(refuse(
                "recipients_invalid",
                "a blob envelope names another workspace, kind or slot",
            ));
        }
        let Some(device) = snapshot.devices.get(&body.recipient) else {
            return Err(refuse(
                "recipients_invalid",
                "a blob envelope names a card that isn't active",
            ));
        };
        if device.account != account || device.card.hpke_digest() != body.recipient_hpke_digest {
            return Err(refuse(
                "recipients_invalid",
                "a blob envelope's recipient isn't an active card of the account",
            ));
        }
        if !recipients.insert(body.recipient) {
            return Err(refuse(
                "recipients_invalid",
                "a blob envelope names one recipient twice",
            ));
        }
        if body.wrapping_device != uploader {
            return Err(refuse(
                "forbidden",
                "a blob envelope must be wrapped by the uploading device",
            ));
        }
        let Some(wrapper) = snapshot.devices.get(&body.wrapping_device) else {
            return Err(refuse("forbidden", "the wrapping device isn't active"));
        };
        if wrapper.account != account || wrapper.recovery {
            return Err(refuse(
                "forbidden",
                "the wrapping device can't wrap for this account",
            ));
        }
        if signed.verify(&wrapper.card.signing_public).is_err() {
            return Err(refuse(
                "signature_invalid",
                "a blob envelope's signature fails under its card",
            ));
        }
    }
    Ok(())
}

/// The row of a run blob upload the session's device created and may still
/// write. Another account's device gets `forbidden`; another device of the
/// lease's account gets `forbidden` for an upload it didn't create.
async fn own_upload(
    txn: &mut impl ReadTxn,
    cache: &policy::PolicyCache,
    session: Session,
    workspace: Id,
    lease: Id,
    blob: Id,
    must_hold: bool,
) -> Result<RunBlobRow> {
    active(txn, cache, session, workspace).await?;
    let row = txn
        .run_blob(workspace, blob)
        .await?
        .filter(|row| !row.marked)
        .ok_or_else(|| refuse("not_found", "no such run blob"))?;
    if row.account != session.account {
        return Err(refuse(
            "forbidden",
            "this run blob belongs to another account",
        ));
    }
    if row.lease != lease {
        return Err(refuse("not_found", "no such run blob on this lease"));
    }
    if row.device != session.device {
        return Err(refuse(
            "forbidden",
            "only the uploading device may write this run blob",
        ));
    }
    if must_hold {
        let held = txn.lease(workspace, session.account, lease).await?;
        let is_holder = held.is_some_and(|lease| {
            lease.state == sync_protocol::records::LeaseState::Held.code()
                && lease.holder == Some(session.device)
        });
        if !is_holder {
            return Err(refuse(
                "forbidden",
                "only the lease's holder may upload its run blobs",
            ));
        }
    }
    Ok(row)
}

/// The wire bytes of a blob's signed envelopes, as stored beside the blob.
pub fn encode_envelopes(envelopes: &[Signed<BlobEnvelope>]) -> Vec<u8> {
    List::<Nested<Signed<BlobEnvelope>>>(envelopes.iter().cloned().map(Nested).collect()).to_bytes()
}

/// Reads the stored envelopes of a blob.
pub fn decode_envelopes(bytes: &[u8]) -> Result<Vec<Signed<BlobEnvelope>>> {
    List::<Nested<Signed<BlobEnvelope>>>::from_bytes(bytes)
        .map(|list| list.0.into_iter().map(|nested| nested.0).collect())
        .map_err(|error| {
            crate::Error::internal(format!("a stored blob envelope doesn't decode: {error}"))
        })
}

impl<B: Backend> Store<B> {
    /// Creates a run blob upload for the lease's holder (§35). The body's
    /// envelopes carry the fresh blob key to the active cards of the
    /// uploader's account. A retry with the same bytes returns the original
    /// row; another creation under the same ID gets `id_conflict`.
    pub async fn create_run_blob(
        &self,
        session: Session,
        workspace: Id,
        lease: Id,
        creation: RunBlobCreation,
        envelopes: Vec<Signed<BlobEnvelope>>,
    ) -> Result<RunBlobRow> {
        if creation.length > blob_ciphertext_len(MAX_BLOB_FILE) {
            return Err(refuse(
                "too_large",
                "the blob exceeds 2 GiB of file content",
            ));
        }
        if !is_valid_blob_ciphertext_len(creation.length) {
            return Err(refuse(
                "padding_invalid",
                "Upload-Length isn't a padded blob's ciphertext length",
            ));
        }
        let cache = self.policies.clone();
        let quota = self.quota();
        let now = self.clock().now();
        write_txn!(self, |txn| {
            txn.lock(&plan(workspace)).await?;
            let (policy, device) = active(txn, &cache, session, workspace).await?;
            let snapshot = policy.head_snapshot();
            let held = txn
                .lease_for_update(workspace, session.account, lease)
                .await?;
            let holder = held.is_some_and(|lease| {
                lease.state == sync_protocol::records::LeaseState::Held.code()
                    && lease.holder == Some(device)
            });
            if !holder {
                return Err(refuse(
                    "forbidden",
                    "only the lease's holder may create run blobs",
                ));
            }
            check_envelopes(
                snapshot,
                workspace,
                session.account,
                device,
                BlobEnvelopeKind::RunBlob,
                creation.blob,
                &envelopes,
            )?;
            let Some(workspace_row) = txn.workspace(workspace).await? else {
                return Err(refuse("not_found", "no such workspace"));
            };
            if workspace_row.over_plan {
                return Err(crate::plans::over_plan());
            }
            let limits = crate::retention::plan_of(txn, workspace_row.owner, quota.billing).await?;
            if let Some(max) = limits.max_file_bytes
                && creation.length > blob_ciphertext_len(max)
            {
                return Err(crate::plans::file_too_large(max));
            }
            let row = RunBlobRow {
                workspace,
                blob: creation.blob,
                lease,
                account: session.account,
                device,
                length: creation.length,
                digest: creation.digest,
                offset: 0,
                complete: false,
                delete_after: Some(now + UPLOAD_TTL),
                marked: false,
                envelopes: envelopes.clone(),
            };
            if let Some(stored) = txn.run_blob(workspace, creation.blob).await? {
                if stored.marked {
                    return Err(refuse(
                        "blob_incomplete",
                        "the collector is deleting this upload",
                    ));
                }
                let same = stored.lease == row.lease
                    && stored.account == row.account
                    && stored.device == row.device
                    && stored.length == row.length
                    && stored.digest == row.digest
                    && stored.envelopes == row.envelopes;
                if same {
                    return Ok(stored);
                }
                return Err(refuse("id_conflict", "another upload holds this blob ID"));
            }
            txn.insert_run_blob(workspace, &row).await?;
            let length = i64::try_from(row.length).unwrap_or(i64::MAX);
            crate::retention::check_quota(txn, workspace, quota, length).await?;
            crate::retention::note_pressure(txn, workspace, quota).await?;
            Ok(row)
        })
        .await
    }

    /// HEAD of a run blob upload: only the uploading device sees its own
    /// offset.
    pub async fn run_blob_upload(
        &self,
        session: Session,
        workspace: Id,
        lease: Id,
        blob: Id,
    ) -> Result<RunBlobUpload> {
        let cache = self.policies.clone();
        read_txn!(self, |txn| {
            let row = own_upload(txn, &cache, session, workspace, lease, blob, false).await?;
            let segments = txn.run_blob_segments(workspace, blob).await?;
            Ok(RunBlobUpload { row, segments })
        })
        .await
    }

    /// Records a run blob segment whose bytes the blob store already holds
    /// durably, moving the offset and checking the digest at the end.
    #[allow(clippy::too_many_arguments)]
    pub async fn record_run_blob_segment(
        &self,
        session: Session,
        workspace: Id,
        lease: Id,
        blob: Id,
        offset: u64,
        len: u64,
        hash: Digest,
    ) -> Result<RunBlobRecorded> {
        let cache = self.policies.clone();
        write_txn!(self, |txn| {
            txn.lock(&plan(workspace)).await?;
            let row = own_upload(txn, &cache, session, workspace, lease, blob, true).await?;
            if row.complete {
                return Err(refuse("blob_offset_conflict", "the upload is complete"));
            }
            if offset != row.offset {
                return Err(refuse(
                    "blob_offset_conflict",
                    "Upload-Offset isn't the upload's offset",
                ));
            }
            let rest = row.length - row.offset;
            let expected = SEGMENT.min(rest);
            if len != expected {
                return Err(refuse(
                    "bad_request",
                    "a PATCH appends exactly 1 MiB, or the rest of the upload",
                ));
            }
            let next = offset + len;
            let complete = next == row.length;
            let index = offset / SEGMENT;
            if complete {
                let mut segments = txn.run_blob_segments(workspace, blob).await?;
                segments.push(hash);
                if digest_of_segment_hashes(&segments) != row.digest {
                    txn.delete_run_blob(workspace, blob).await?;
                    return Ok(RunBlobRecorded::Discarded(segments));
                }
            }
            txn.append_run_blob_segment(workspace, blob, index, hash, next, complete, None)
                .await?;
            Ok(RunBlobRecorded::Stored(RunBlobRow {
                offset: next,
                complete,
                delete_after: if complete { None } else { row.delete_after },
                ..row
            }))
        })
        .await
    }

    /// Abandons an incomplete run blob upload, returning its stored
    /// segments so the route deletes their objects.
    pub async fn abandon_run_blob(
        &self,
        session: Session,
        workspace: Id,
        lease: Id,
        blob: Id,
    ) -> Result<Vec<Digest>> {
        let cache = self.policies.clone();
        write_txn!(self, |txn| {
            txn.lock(&plan(workspace)).await?;
            let row = own_upload(txn, &cache, session, workspace, lease, blob, false).await?;
            if row.complete {
                return Err(refuse(
                    "blob_offset_conflict",
                    "a completed upload can't be abandoned",
                ));
            }
            let segments = txn.run_blob_segments(workspace, blob).await?;
            txn.delete_run_blob(workspace, blob).await?;
            Ok(segments)
        })
        .await
    }

    /// Reads a completed run blob's row and segments for any active device
    /// of the lease's account. Another account's device gets `forbidden`.
    pub async fn run_blob_download(
        &self,
        session: Session,
        workspace: Id,
        lease: Id,
        blob: Id,
    ) -> Result<RunBlobUpload> {
        let cache = self.policies.clone();
        let now = self.clock().now();
        read_txn!(self, |txn| {
            active(txn, &cache, session, workspace).await?;
            let row = txn
                .run_blob(workspace, blob)
                .await?
                .filter(|row| !row.marked)
                .ok_or_else(|| refuse("not_found", "no such run blob"))?;
            if row.account != session.account {
                return Err(refuse(
                    "forbidden",
                    "only devices of the lease's account may read this run blob",
                ));
            }
            if row.lease != lease {
                return Err(refuse("not_found", "no such run blob on this lease"));
            }
            if row.delete_after.is_some_and(|at| at <= now) {
                return Err(refuse("not_found", "this run blob has expired"));
            }
            if !row.complete {
                return Err(refuse("blob_incomplete", "the upload isn't complete"));
            }
            let segments = txn.run_blob_segments(workspace, blob).await?;
            Ok(RunBlobUpload { row, segments })
        })
        .await
    }

    /// Reads the envelopes of a completed run blob, for any active device of
    /// the lease's account.
    pub async fn run_blob_envelopes(
        &self,
        session: Session,
        workspace: Id,
        lease: Id,
        blob: Id,
    ) -> Result<Vec<Signed<BlobEnvelope>>> {
        Ok(self
            .run_blob_download(session, workspace, lease, blob)
            .await?
            .row
            .envelopes)
    }

    /// `PUT .../orbs/{orb_key}/browser-state`: replaces the account's one
    /// browser-state blob for the Orb, checking its envelopes and ciphertext
    /// digest and counting it toward quota.
    pub async fn put_browser_state(
        &self,
        session: Session,
        workspace: Id,
        orb_key: Id,
        body: BrowserStateBody,
    ) -> Result<()> {
        if body.length > blob_ciphertext_len(MAX_BLOB_FILE) {
            return Err(refuse(
                "too_large",
                "the blob exceeds 2 GiB of file content",
            ));
        }
        if !is_valid_blob_ciphertext_len(body.length) {
            return Err(refuse(
                "padding_invalid",
                "length isn't a padded blob's ciphertext length",
            ));
        }
        if body.data.0.len() as u64 != body.length {
            return Err(refuse("bad_request", "data length differs from length"));
        }
        if body.data.0.is_empty() || ciphertext_digest(&body.data.0) != body.digest {
            return Err(refuse(
                "blob_digest_mismatch",
                "the browser state's digest doesn't match its data",
            ));
        }
        let cache = self.policies.clone();
        let quota = self.quota();
        write_txn!(self, |txn| {
            txn.lock(&plan(workspace)).await?;
            let (policy, device) = active(txn, &cache, session, workspace).await?;
            check_envelopes(
                policy.head_snapshot(),
                workspace,
                session.account,
                device,
                BlobEnvelopeKind::BrowserState,
                orb_key,
                &body
                    .envelopes
                    .0
                    .iter()
                    .map(|e| e.0.clone())
                    .collect::<Vec<_>>(),
            )?;
            let Some(workspace_row) = txn.workspace(workspace).await? else {
                return Err(refuse("not_found", "no such workspace"));
            };
            if workspace_row.over_plan {
                return Err(crate::plans::over_plan());
            }
            let limits = crate::retention::plan_of(txn, workspace_row.owner, quota.billing).await?;
            if let Some(max) = limits.max_file_bytes
                && body.length > blob_ciphertext_len(max)
            {
                return Err(crate::plans::file_too_large(max));
            }
            let old = txn
                .browser_state(workspace, session.account, orb_key)
                .await?
                .map_or(0, |row| row.length);
            let row = BrowserStateRow {
                workspace,
                account: session.account,
                orb_key,
                device,
                length: body.length,
                digest: body.digest,
                envelopes: body.envelopes.0.into_iter().map(|e| e.0).collect(),
                data: body.data.0,
            };
            let raised = i64::try_from(row.length)
                .unwrap_or(i64::MAX)
                .saturating_sub(i64::try_from(old).unwrap_or(i64::MAX));
            txn.put_browser_state(&row).await?;
            crate::retention::check_quota(txn, workspace, quota, raised).await?;
            crate::retention::note_pressure(txn, workspace, quota).await?;
            Ok(())
        })
        .await
    }

    /// `GET .../orbs/{orb_key}/browser-state`: the account's blob, for its
    /// active devices. A device of another account gets `forbidden` when
    /// another member holds that Orb key.
    pub async fn read_browser_state(
        &self,
        session: Session,
        workspace: Id,
        orb_key: Id,
    ) -> Result<BrowserStateBody> {
        let cache = self.policies.clone();
        read_txn!(self, |txn| {
            active(txn, &cache, session, workspace).await?;
            if let Some(row) = txn
                .browser_state(workspace, session.account, orb_key)
                .await?
            {
                let data = Bytes::new(row.data)
                    .map_err(|_| crate::Error::internal("a stored browser state is too large"))?;
                let envelopes = List(row.envelopes.into_iter().map(Nested).collect());
                return Ok(BrowserStateBody {
                    length: row.length,
                    digest: row.digest,
                    envelopes,
                    data,
                });
            }
            if let Some(owner) = txn.browser_state_account(workspace, orb_key).await?
                && owner != session.account
            {
                return Err(refuse(
                    "forbidden",
                    "this Orb's browser state belongs to another account",
                ));
            }
            Err(refuse("not_found", "no browser state for this Orb"))
        })
        .await
    }

    /// The run blobs due for the collector.
    pub async fn collectable_run_blobs(&self) -> Result<Vec<RunBlobToCollect>> {
        let now = self.clock().now();
        read_txn!(self, |txn| txn.collectable_run_blobs(now, PASS_LIMIT).await).await
    }

    /// The collector's first step for a run blob: marks it and returns its
    /// segments, whose store objects the caller deletes next. Marking frees
    /// its usage.
    pub async fn mark_run_blob(&self, target: RunBlobToCollect) -> Result<Option<Vec<Digest>>> {
        let now = self.clock().now();
        let RunBlobToCollect { workspace, blob } = target;
        write_txn!(self, |txn| {
            txn.lock(&plan(workspace)).await?;
            let Some(row) = txn.run_blob(workspace, blob).await? else {
                return Ok(None);
            };
            if !row.marked {
                let due = row.delete_after.is_some_and(|at| at <= now);
                if !due {
                    return Ok(None);
                }
                txn.mark_run_blob(workspace, blob).await?;
            }
            Ok(Some(txn.run_blob_segments(workspace, blob).await?))
        })
        .await
    }

    /// The collector's last step for a run blob: deletes its row once its
    /// store objects are gone.
    pub async fn finish_run_blob(&self, target: RunBlobToCollect) -> Result<()> {
        let RunBlobToCollect { workspace, blob } = target;
        write_txn!(self, |txn| {
            txn.lock(&plan(workspace)).await?;
            if txn
                .run_blob(workspace, blob)
                .await?
                .is_some_and(|row| row.marked)
            {
                txn.delete_run_blob(workspace, blob).await?;
            }
            Ok(())
        })
        .await
    }
}
