//! Conversions between the stores' columns and the protocol's types, which
//! every store shares. A store keeps a number the protocol takes as
//! unsigned in a signed 64-bit column, and a type, role or class in an
//! integer column of its own width.

use sync_protocol::codec::Decode;
use sync_protocol::messages::DeviceRemovedDetail;
use sync_protocol::records::{AccountHead, OpClass, Role};
use sync_protocol::types::{Digest, Id, Key};

use crate::{
    ApprovalRequestRow, CheckpointRow, DeviceGrantRow, Error, InvitationRow, OfferRow, RemovedBy,
    Result,
};

/// An ID column's 16 bytes.
pub fn id(bytes: Vec<u8>) -> Result<Id> {
    bytes
        .try_into()
        .map(Id)
        .map_err(|_| Error::internal("an ID column isn't 16 bytes"))
}

/// A digest column's 32 bytes.
pub fn digest(bytes: Vec<u8>) -> Result<Digest> {
    bytes
        .try_into()
        .map(Digest)
        .map_err(|_| Error::internal("a digest column isn't 32 bytes"))
}

/// A chain counter as 8 big-endian bytes, whose byte order is its order.
pub fn counter_bytes(counter: u64) -> [u8; 8] {
    counter.to_be_bytes()
}

/// A chain counter from its 8 big-endian bytes.
pub fn counter(bytes: Vec<u8>) -> Result<u64> {
    let bytes: [u8; 8] = bytes
        .try_into()
        .map_err(|_| Error::internal("a counter column isn't 8 bytes"))?;
    Ok(u64::from_be_bytes(bytes))
}

/// A server-assigned or server-checked number as a 64-bit column.
pub fn int(value: u64) -> Result<i64> {
    i64::try_from(value).map_err(|_| Error::internal("a number exceeds a 64-bit column"))
}

/// A bound for "every sequence".
pub fn at_most(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// A number column that holds no negative value.
pub fn uint(value: i64) -> Result<u64> {
    u64::try_from(value).map_err(|_| Error::internal("a negative number in an unsigned column"))
}

/// A type, role or small count, from a column of any integer width.
pub fn byte<T: TryInto<u8>>(value: T) -> Result<u8> {
    value
        .try_into()
        .map_err(|_| Error::internal("a column exceeds a byte"))
}

/// An operation class's code, in the store's integer column.
pub fn class_code<T: From<u8>>(class: OpClass) -> T {
    T::from(match class {
        OpClass::State => 1,
        OpClass::Patch => 2,
    })
}

/// The operation class a code names.
pub fn class<T: Into<i64>>(code: T) -> Result<OpClass> {
    match code.into() {
        1 => Ok(OpClass::State),
        2 => Ok(OpClass::Patch),
        _ => Err(Error::internal("unknown operation class")),
    }
}

/// A stored 32-byte public key.
pub fn key(bytes: Vec<u8>) -> Result<Key> {
    bytes
        .try_into()
        .map(Key)
        .map_err(|_| Error::internal("a stored key isn't 32 bytes"))
}

/// The link that removed a card, from its stored detail.
pub fn removed_by(bytes: Option<Vec<u8>>) -> Result<Option<RemovedBy>> {
    bytes
        .map(|bytes| {
            DeviceRemovedDetail::from_bytes(&bytes)
                .map(|d| RemovedBy {
                    genesis: d.genesis,
                    seqno: d.seqno,
                })
                .map_err(Error::internal)
        })
        .transpose()
}

/// A stored account head.
pub fn account_head(bytes: Option<Vec<u8>>) -> Result<Option<AccountHead>> {
    bytes
        .map(|bytes| AccountHead::from_bytes(&bytes).map_err(Error::internal))
        .transpose()
}

/// An approval request from its columns.
#[allow(clippy::too_many_arguments)]
pub fn request_row(
    commit_digest: Vec<u8>,
    account: Vec<u8>,
    device: Vec<u8>,
    card: Vec<u8>,
    candidate_head: Option<Vec<u8>>,
    invitation: Option<Vec<u8>>,
    invite_proof: Option<Vec<u8>>,
    workspace: Option<Vec<u8>>,
    request: Vec<u8>,
    expires_at: i64,
) -> Result<ApprovalRequestRow> {
    Ok(ApprovalRequestRow {
        commit: digest(commit_digest)?,
        account: id(account)?,
        device: id(device)?,
        card,
        candidate_head: account_head(candidate_head)?,
        invitation: invitation.map(id).transpose()?,
        invite_proof: invite_proof.map(digest).transpose()?,
        workspace: workspace.map(id).transpose()?,
        request,
        expires_at: uint(expires_at)?,
    })
}

/// An invitation from its columns.
#[allow(clippy::too_many_arguments)]
pub fn invitation_row(
    invitation: Vec<u8>,
    token_hash: Vec<u8>,
    workspace: Vec<u8>,
    role: impl TryInto<u8>,
    inviter: Vec<u8>,
    accepted_by: Option<Vec<u8>>,
    expires_at: i64,
    invite_context: Vec<u8>,
) -> Result<InvitationRow> {
    Ok(InvitationRow {
        invitation: id(invitation)?,
        token_hash: digest(token_hash)?,
        workspace: id(workspace)?,
        role: Role::from_code(byte(role)?)
            .ok_or_else(|| Error::internal("a stored invitation names an unknown role"))?,
        inviter: id(inviter)?,
        accepted_by: accepted_by.map(id).transpose()?,
        expires_at: uint(expires_at)?,
        invite_context,
    })
}

/// An approval offer from its columns.
#[allow(clippy::too_many_arguments)]
pub fn offer_row(
    offer_digest: Vec<u8>,
    commit_digest: Vec<u8>,
    candidate_card_digest: Vec<u8>,
    approver: Vec<u8>,
    account: Vec<u8>,
    offer: Vec<u8>,
    nc: Option<Vec<u8>>,
    expires_at: i64,
) -> Result<OfferRow> {
    Ok(OfferRow {
        offer_digest: digest(offer_digest)?,
        commit: digest(commit_digest)?,
        candidate_card_digest: digest(candidate_card_digest)?,
        approver: id(approver)?,
        account: id(account)?,
        offer,
        nc: nc.map(key).transpose()?,
        expires_at: uint(expires_at)?,
    })
}

/// A device grant from its columns.
pub fn grant_row(
    device_code_hash: Vec<u8>,
    user_code_hash: Vec<u8>,
    account: Option<Vec<u8>>,
    denied: bool,
    poll_interval: i64,
    next_poll: i64,
    expires_at: i64,
) -> Result<DeviceGrantRow> {
    Ok(DeviceGrantRow {
        device_code_hash: digest(device_code_hash)?,
        user_code_hash: digest(user_code_hash)?,
        account: account.map(id).transpose()?,
        denied,
        interval: uint(poll_interval)?,
        next_poll: uint(next_poll)?,
        expires_at: uint(expires_at)?,
    })
}

/// A checkpoint from its columns.
#[allow(clippy::too_many_arguments)]
pub fn checkpoint_row(
    number: i64,
    checkpoint: Vec<u8>,
    seq: i64,
    covered_seq: i64,
    floor: i64,
    record: Vec<u8>,
    heads: Vec<u8>,
    log_weight: i64,
) -> Result<CheckpointRow> {
    Ok(CheckpointRow {
        number: uint(number)?,
        digest: digest(checkpoint)?,
        seq: uint(seq)?,
        covered_seq: uint(covered_seq)?,
        floor: uint(floor)?,
        record,
        heads,
        log_weight: uint(log_weight)?,
    })
}

/// A run lease's row from its columns (§34).
#[allow(clippy::too_many_arguments)]
pub fn lease_row(
    workspace: Id,
    lease: Id,
    account: Vec<u8>,
    epoch: i64,
    holder: Option<Vec<u8>>,
    state: impl Into<i64>,
    record: Vec<u8>,
    written_at: i64,
    ttl: impl Into<i64>,
    request: Option<Vec<u8>>,
) -> Result<crate::LeaseRow> {
    Ok(crate::LeaseRow {
        workspace,
        lease,
        account: id(account)?,
        epoch: uint(epoch)?,
        holder: holder.map(id).transpose()?,
        state: byte(state.into())?,
        record,
        written_at: uint(written_at)?,
        ttl: u32::try_from(ttl.into())
            .map_err(|_| Error::internal("a lease's ttl is out of range"))?,
        request,
    })
}
