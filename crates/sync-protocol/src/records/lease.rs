//! Run leases (§34): the record that says which device runs a run now,
//! the rules by which one record follows another, the request to move a
//! run, and the bodies of the lease routes.

use serde::{Deserialize, Serialize};

use super::Signed;
use crate::codec::{Decode, DecodeError, DecodeErrorKind, Encode, Nested, Reader, Text, Writer};
use crate::crypto::hash;
use crate::tag::Tag;
use crate::types::{Digest, Id};

/// The longest `ttl` a lease record names, in seconds.
pub const MAX_LEASE_TTL: u32 = 120;
/// The `ttl` a holder writes.
pub const LEASE_TTL: u32 = 60;
/// How often a holder renews, in seconds.
pub const RENEW_EVERY: u64 = 15;
/// How old the last accepted renewal may be before the holder sends
/// nothing outside the workspace, in seconds.
pub const FRESH_FOR: u64 = 45;
/// The most leases an account holds that aren't `closed`.
pub const MAX_ACTIVE_LEASES: u64 = 256;
/// How long the server keeps a `closed` lease, in seconds.
pub const CLOSED_KEPT_FOR: u64 = 86_400;

crate::byte_enum! {
    /// Where a run lease stands.
    pub enum LeaseState {
        /// 1: a device runs the run.
        Held = 1,
        /// 2: the run waits for you, and no device runs it.
        Released = 2,
        /// 3: the run ended.
        Closed = 3,
    }
}

/// A run's lease ID: the first 16 bytes of
/// `BLAKE3(tag(noura.run.lease.id) || workspace || str run_id)`, so the
/// server never sees the run's ID, and every device computes the same lease
/// for one run.
pub fn lease_id(workspace: &Id, run_id: &str) -> Id {
    let mut w = Writer::new();
    w.tag(Tag::RunLeaseId);
    w.put(workspace);
    let run: Text = Text(run_id.to_owned());
    w.put(&run);
    let digest = hash(&w.into_bytes());
    let mut id = [0u8; 16];
    id.copy_from_slice(&digest.0[..16]);
    Id(id)
}

/// The signed body of a run lease record (§34).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RunLease {
    /// The workspace.
    pub workspace: Id,
    /// The lease, from [`lease_id`].
    pub lease: Id,
    /// The account whose devices may hold it, fixed by the first record.
    pub account: Id,
    /// Counts up by one at each change of holder, from 1.
    pub epoch: u64,
    /// The device that runs the run; present exactly when `held`.
    pub holder: Option<Id>,
    /// The digest of the record this one replaces, or zeros for the first.
    pub previous: Digest,
    /// Seconds the server keeps the lease without a renewal, 1 to 120.
    pub ttl: u32,
    /// Held, released or closed.
    pub state: LeaseState,
    /// The writing device.
    pub signer: Id,
}

impl Encode for RunLease {
    fn encode(&self, w: &mut Writer) {
        w.tag(Tag::RunLease);
        w.put(&self.workspace);
        w.put(&self.lease);
        w.put(&self.account);
        w.put(&self.epoch);
        w.put(&self.holder);
        w.put(&self.previous);
        w.put(&self.ttl);
        w.put(&self.state);
        w.put(&self.signer);
    }
}

impl Decode for RunLease {
    const MIN_SIZE: usize = Tag::RunLease.encoded_len() + 16 * 3 + 8 + 1 + 32 + 4 + 1 + 16;
    fn decode(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.tag(Tag::RunLease)?;
        let workspace = r.get()?;
        let lease = r.get()?;
        let account = r.get()?;
        let epoch_at = r.offset();
        let epoch: u64 = r.get()?;
        if epoch == 0 {
            return Err(r.error_at(DecodeErrorKind::OutOfRange, epoch_at));
        }
        let holder_at = r.offset();
        let holder: Option<Id> = r.get()?;
        let previous = r.get()?;
        let ttl_at = r.offset();
        let ttl: u32 = r.get()?;
        if !(1..=MAX_LEASE_TTL).contains(&ttl) {
            return Err(r.error_at(DecodeErrorKind::OutOfRange, ttl_at));
        }
        let state: LeaseState = r.get()?;
        // A held lease names its holder, and only a held one does.
        if holder.is_some() != (state == LeaseState::Held) {
            return Err(r.error_at(DecodeErrorKind::OutOfRange, holder_at));
        }
        Ok(Self {
            workspace,
            lease,
            account,
            epoch,
            holder,
            previous,
            ttl,
            state,
            signer: r.get()?,
        })
    }
}

/// How one lease record may follow another (§34).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    /// No lease exists, and this is its first record, at epoch 1.
    First,
    /// The holder renews at the same epoch.
    Renewal,
    /// The holder hands the run to another device, releases it or closes
    /// it, at the next epoch.
    HandOver,
    /// A device takes a released or expired lease at the next epoch.
    Takeover,
}

/// The transition by which `next` follows `current`, the record the server
/// holds, or `None` when it follows by none. `lapsed` says whether the
/// server's clock passed `current`'s last write plus its `ttl`. The caller
/// still checks the signature and that the signer and any new holder are
/// active devices of `account`.
pub fn transition(
    current: Option<&Signed<RunLease>>,
    lapsed: bool,
    next: &RunLease,
) -> Option<Transition> {
    let Some(current) = current else {
        let first = next.epoch == 1
            && next.previous == Digest::ZERO
            && next.state == LeaseState::Held
            && next.holder == Some(next.signer);
        return first.then_some(Transition::First);
    };
    let held = &current.body;
    let follows = next.workspace == held.workspace
        && next.lease == held.lease
        && next.account == held.account
        && next.previous == current.digest()
        && held.state != LeaseState::Closed;
    if !follows {
        return None;
    }
    let following = held.epoch.checked_add(1);
    let by_holder = held.state == LeaseState::Held && held.holder == Some(next.signer);
    if by_holder
        && next.epoch == held.epoch
        && next.state == LeaseState::Held
        && next.holder == held.holder
    {
        return Some(Transition::Renewal);
    }
    if by_holder && Some(next.epoch) == following {
        return Some(Transition::HandOver);
    }
    let open = held.state == LeaseState::Released || (held.state == LeaseState::Held && lapsed);
    if open
        && Some(next.epoch) == following
        && next.state == LeaseState::Held
        && next.holder == Some(next.signer)
    {
        return Some(Transition::Takeover);
    }
    None
}

/// Whether two records of one lease fork it: they sit at one epoch and
/// disagree on who holds it or how, which an honest server never accepts,
/// since only a renewal by the holder writes at the same epoch (§34).
pub fn forked(ours: &RunLease, theirs: &RunLease) -> bool {
    ours.workspace == theirs.workspace
        && ours.lease == theirs.lease
        && ours.epoch == theirs.epoch
        && (ours.holder != theirs.holder || ours.state != theirs.state)
}

crate::wire_struct! {
    /// A device's request that the holder move the run to `to` (§34),
    /// signed by `signer`.
    pub struct LeaseRequest: tag RunLeaseRequest {
        /// The workspace.
        pub workspace: Id,
        /// The lease.
        pub lease: Id,
        /// The lease's epoch the request answers.
        pub epoch: u64,
        /// The device to move the run to.
        pub to: Id,
        /// The asking device.
        pub signer: Id,
    }
}

crate::wire_struct! {
    /// `PUT /v2/workspaces/{w}/leases/{lease}`: a lease record.
    pub struct LeaseBody {
        /// The signed record.
        pub record: Nested<Signed<RunLease>>,
    }
}

crate::wire_struct! {
    /// `POST .../leases/{lease}/request`: a move request.
    pub struct LeaseRequestBody {
        /// The signed request.
        pub request: Nested<Signed<LeaseRequest>>,
    }
}

crate::wire_struct! {
    /// `GET .../leases/{lease}`: the record the server holds and the latest
    /// move request for its epoch.
    pub struct LeaseResponse {
        /// The current record.
        pub record: Nested<Signed<RunLease>>,
        /// The latest request at the record's epoch, if any.
        pub request: Option<Nested<Signed<LeaseRequest>>>,
    }
}

/// The body of a realtime `lease` frame (§23): an accepted record, or a
/// move request.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LeaseFrame {
    /// 1: a record the server accepted.
    Record {
        /// The record.
        record: Signed<RunLease>,
    },
    /// 2: a move request.
    Request {
        /// The request.
        request: Signed<LeaseRequest>,
    },
}

impl Encode for LeaseFrame {
    fn encode(&self, w: &mut Writer) {
        match self {
            LeaseFrame::Record { record } => {
                w.u8(1);
                w.put(record);
            }
            LeaseFrame::Request { request } => {
                w.u8(2);
                w.put(request);
            }
        }
    }
}

impl Decode for LeaseFrame {
    const MIN_SIZE: usize = 1 + <Signed<LeaseRequest> as Decode>::MIN_SIZE;
    fn decode(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let at = r.offset();
        match r.u8()? {
            1 => Ok(LeaseFrame::Record { record: r.get()? }),
            2 => Ok(LeaseFrame::Request { request: r.get()? }),
            _ => Err(r.error_at(DecodeErrorKind::UnknownValue, at)),
        }
    }
}
