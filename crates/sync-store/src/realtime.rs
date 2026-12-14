//! What the realtime channel tells one connected device (§23): after a
//! push commits, the new entries of each domain the device reads, in a
//! records frame when they fit one frame and otherwise as a notify, and
//! hints that the policy, the key stream or a member's account chain moved,
//! and the run leases of the device's account (§34).
//!
//! A [`Watch`] keeps what the connection already told the device. Every
//! read takes one snapshot, so the entries a records frame carries are the
//! committed ones, from the entry after the head the device last heard of.

use std::collections::BTreeMap;

use sync_protocol::codec::{Decode, Sorted};
use sync_protocol::crypto::hash;
use sync_protocol::messages::{Frame, MAX_FRAME};
use sync_protocol::padding::is_padded_ciphertext_length;
use sync_protocol::records::{LeaseFrame, Presence, Signed};
use sync_protocol::types::{Digest, Id};

use crate::policy::{self, PolicyCache};
use crate::pull::{self, CHUNK, ENTRY_FIXED};
use crate::{Error, ReadTxn, Result, Session, refuse};

/// A records frame's fixed body bytes: domain, `previous_seq`,
/// `checkpoint_due` and the entry count.
const RECORDS_FIXED: usize = 16 + 8 + 8 + 4;

/// What a connection told its device so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    /// The head of each domain the device reads, as last told.
    pub heads: BTreeMap<Id, u64>,
    /// The policy head revision.
    pub policy_revision: u64,
    /// The key stream's head.
    pub keys: u64,
    /// Each member account's current chain, as genesis and head seqno.
    pub accounts: BTreeMap<Id, (Digest, u64)>,
    /// The digests of each run lease's record and move request that the
    /// device's account holds in the workspace, as last told (§34).
    pub leases: BTreeMap<Id, (Digest, Option<Digest>)>,
}

/// The server's checks on a presence record (§23).
pub(crate) async fn check_presence(
    txn: &mut impl ReadTxn,
    cache: &PolicyCache,
    session: Session,
    workspace: Id,
    record: &Signed<Presence>,
) -> Result<()> {
    let body = &record.body;
    let Some((_, policy)) = policy::load(txn, cache, workspace).await? else {
        return Err(refuse("not_found", "no such workspace"));
    };
    let snapshot = policy.head_snapshot();
    let signer = snapshot.devices.get(&body.device);
    let signed = signer.is_some_and(|device| record.verify(&device.card.signing_public).is_ok());
    if !signed
        || body.workspace != workspace
        || body.device != session.device
        || !snapshot.can_read(&body.device, &body.domain)
    {
        return Err(refuse(
            "forbidden",
            "the session's device can't send presence in that domain",
        ));
    }
    if !is_padded_ciphertext_length(body.ciphertext.len() as u64) {
        return Err(refuse(
            "padding_invalid",
            "the ciphertext isn't a padded length",
        ));
    }
    let Some(domain) = txn.domain(workspace, body.domain).await? else {
        return Err(refuse("not_found", "no such domain"));
    };
    if domain.epoch == 0 || body.epoch != domain.epoch {
        return Err(refuse(
            "epoch_stale",
            "the epoch isn't the latest epoch entry's",
        ));
    }
    let (head_revision, _) = policy.head();
    if policy
        .rotation_required(&body.domain, domain.epoch_policy_revision, head_revision)
        .is_some()
    {
        return Err(refuse(
            "rotation_pending",
            "the domain waits for a rotation",
        ));
    }
    Ok(())
}

/// Reads the workspace's state for `session` in one snapshot and returns
/// the frames that tell what changed since `watch`, which it brings up to
/// date. A device that isn't active in the workspace gets `forbidden`.
pub(crate) async fn read(
    txn: &mut impl ReadTxn,
    cache: &PolicyCache,
    session: Session,
    workspace: Id,
    watch: &mut Watch,
    first: bool,
) -> Result<Vec<Frame>> {
    let Some((row, policy)) = policy::load(txn, cache, workspace).await? else {
        return Err(refuse("not_found", "no such workspace"));
    };
    let snapshot = policy.head_snapshot();
    if !snapshot.is_device(&session.device) {
        return Err(refuse(
            "forbidden",
            "the device isn't active in this workspace",
        ));
    }
    let mut frames = Vec::new();
    let readable: Vec<Id> = snapshot
        .domains
        .keys()
        .copied()
        .filter(|domain| snapshot.can_read(&session.device, domain))
        .collect();
    // A domain the device no longer reads drops out, so a later grant
    // starts from the head it then has.
    watch.heads.retain(|domain, _| readable.contains(domain));
    for domain in readable {
        let Some(row) = txn.domain(workspace, domain).await? else {
            continue;
        };
        let told = watch.heads.get(&domain).copied();
        watch.heads.insert(domain, row.head_seq);
        let previous = match told {
            Some(told) if row.head_seq > told => told,
            Some(_) => continue,
            // The device learns heads the first time from its pull.
            None if first => continue,
            // A domain it just started to read: everything from the start.
            None => 0,
        };
        // Nothing at or below the account's history floor reaches a frame
        // (§9); a device that sees the gap pulls, and bootstraps from there.
        let floor = txn
            .history_floor(workspace, session.account, domain)
            .await?;
        let previous = previous.max(floor);
        if previous >= row.head_seq {
            continue;
        }
        let checkpoint_due = row.checkpoint_due;
        frames.push(
            match entries(txn, workspace, domain, previous, row.head_seq).await? {
                Some(entries) => Frame::Records {
                    domain,
                    previous_seq: previous,
                    checkpoint_due,
                    entries: Sorted::new(entries).map_err(|e| Error::internal(e.name()))?,
                },
                None => Frame::Notify {
                    domain,
                    head: row.head_seq,
                    checkpoint_due,
                },
            },
        );
    }
    if row.policy_revision > watch.policy_revision && !first {
        frames.push(Frame::PolicyChanged {
            revision: row.policy_revision,
        });
    }
    watch.policy_revision = watch.policy_revision.max(row.policy_revision);
    // A new epoch, envelope or re-wrap request appends to the key stream.
    let keys = txn.key_head(workspace).await?;
    if keys > watch.keys && !first {
        frames.push(Frame::KeysChanged);
    }
    watch.keys = watch.keys.max(keys);
    let members: Vec<Id> = snapshot.members.keys().copied().collect();
    watch
        .accounts
        .retain(|account, _| members.contains(account));
    for account in members {
        let Some(head) = txn.current_head(account).await? else {
            continue;
        };
        let now = (head.genesis, head.seqno);
        let before = watch.accounts.insert(account, now);
        if !first && before != Some(now) {
            frames.push(Frame::AccountChanged {
                account,
                genesis: head.genesis,
                seqno: head.seqno,
            });
        }
    }
    // Each record the server accepted for a lease of the device's account,
    // and each move request, reaches every device of that account (§34).
    let mut leases = BTreeMap::new();
    for row in txn.account_leases(workspace, session.account).await? {
        let record = hash(&row.record);
        let request = row.request.as_deref().map(hash);
        let told = watch.leases.get(&row.lease).copied();
        leases.insert(row.lease, (record, request));
        if first {
            continue;
        }
        if told.map(|(record, _)| record) != Some(record) {
            frames.push(Frame::Lease {
                lease: LeaseFrame::Record {
                    record: Signed::from_bytes(&row.record).map_err(Error::internal)?,
                },
            });
        }
        if let Some(bytes) = row.request.as_deref()
            && told.and_then(|(_, told)| told) != request
        {
            frames.push(Frame::Lease {
                lease: LeaseFrame::Request {
                    request: Signed::from_bytes(bytes).map_err(Error::internal)?,
                },
            });
        }
    }
    watch.leases = leases;
    Ok(frames)
}

/// Every entry of `domain` after `previous` through `head`, when they all
/// fit one records frame; `None` when they don't.
async fn entries(
    txn: &mut impl ReadTxn,
    workspace: Id,
    domain: Id,
    previous: u64,
    head: u64,
) -> Result<Option<Vec<sync_protocol::messages::Entry>>> {
    let mut budget = MAX_FRAME - RECORDS_FIXED;
    let mut found = Vec::new();
    let mut after = previous;
    while after < head {
        let chunk = txn.entries_after(workspace, domain, after, CHUNK).await?;
        if chunk.is_empty() {
            break;
        }
        for raw in chunk {
            if raw.seq > head {
                return Ok(Some(found));
            }
            let size = ENTRY_FIXED + raw.record.len();
            if size > budget {
                return Ok(None);
            }
            budget -= size;
            after = raw.seq;
            found.push(pull::entry(raw)?);
        }
    }
    // Entries that compaction removed leave nothing to forward.
    Ok((!found.is_empty()).then_some(found))
}
