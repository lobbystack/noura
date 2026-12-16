//! Run leases (§34): the rows behind `PUT` and `GET
//! /v2/workspaces/{w}/leases/{lease}` and `POST .../request`. The server
//! accepts a lease record only against the record it holds, by one of the
//! four transitions that `sync_protocol` judges, and its own clock decides
//! when a lease lapsed. It stores which device of an account holds each
//! active run, never which run or Orb.

use sync_protocol::codec::{Decode, Encode, Nested};
use sync_protocol::policy::Snapshot;
use sync_protocol::records::{
    CLOSED_KEPT_FOR, LeaseRequest, LeaseResponse, LeaseState, MAX_ACTIVE_LEASES, RunLease, Signed,
    Transition, transition,
};
use sync_protocol::types::Id;

use crate::{
    Backend, Error, LeaseRow, LockPlan, ReadTxn, Refusal, Result, Session, Store, WriteTxn, policy,
    refuse,
};

/// `lease_conflict`, whose detail holds the record the server holds, when
/// it holds one (§34).
fn conflict(row: Option<&LeaseRow>) -> Error {
    let refusal = Refusal::new(
        "lease_conflict",
        "the lease doesn't follow from the record the server holds",
    );
    Error::Refused(match row {
        Some(row) => refusal.detail(row.record.clone()),
        None => refusal,
    })
}

/// The lock plan of a lease write: the workspace's shared policy lock, so
/// no policy change commits between the checks and the write (§15). A
/// lease holds no domain or blob row.
fn plan(workspace: Id) -> LockPlan {
    LockPlan {
        workspace: Some(workspace),
        policy_exclusive: false,
        key_sequence: false,
        domains: Vec::new(),
        blobs: Vec::new(),
    }
}

/// Whether `device` is an active device of `account` in the workspace.
fn of_account(snapshot: &Snapshot, device: &Id, account: &Id) -> bool {
    snapshot.is_device(device) && snapshot.account_of(device).as_ref() == Some(account)
}

/// The policy's head snapshot, after checking that the session's device is
/// active in the workspace.
async fn active(
    txn: &mut impl ReadTxn,
    cache: &policy::PolicyCache,
    session: Session,
    workspace: Id,
) -> Result<std::sync::Arc<sync_protocol::policy::PolicyChain>> {
    let (_, policy) = policy::load(txn, cache, workspace)
        .await?
        .ok_or_else(|| refuse("not_found", "no such workspace"))?;
    if !policy.head_snapshot().is_device(&session.device) {
        return Err(refuse(
            "forbidden",
            "the device isn't active in this workspace",
        ));
    }
    Ok(policy)
}

/// The lease's row, when it belongs to the session's account; another
/// account's lease reads as missing.
fn own(row: Option<LeaseRow>, session: Session) -> Result<LeaseRow> {
    row.filter(|row| row.account == session.account)
        .ok_or_else(|| refuse("not_found", "no such lease"))
}

impl<B: Backend> Store<B> {
    /// `PUT /v2/workspaces/{w}/leases/{lease}`: accepts `record` when its
    /// signer is the session's device, it names the session's account, and
    /// it follows the record the server holds for that account by a first
    /// record, a renewal, a hand-over or a takeover (§34). Anything else
    /// gets `lease_conflict` with the account's record, when it has one. A
    /// retry of the record the server holds succeeds again.
    pub async fn put_lease(
        &self,
        session: Session,
        workspace: Id,
        lease: Id,
        record: Signed<RunLease>,
    ) -> Result<()> {
        let body = &record.body;
        if body.workspace != workspace || body.lease != lease {
            return Err(refuse(
                "bad_request",
                "the record names another workspace or lease than the route",
            ));
        }
        if body.signer != session.device {
            return Err(refuse(
                "forbidden",
                "a device writes only lease records it signs",
            ));
        }
        let now = self.clock().now();
        let cache = self.policies.clone();
        write_txn!(self, |txn| {
            txn.lock(&plan(workspace)).await?;
            let policy = active(txn, &cache, session, workspace).await?;
            let snapshot = policy.head_snapshot();
            let body = &record.body;
            let signed = snapshot
                .devices
                .get(&body.signer)
                .is_some_and(|device| record.verify(&device.card.signing_public).is_ok());
            if !signed {
                return Err(refuse(
                    "signature_invalid",
                    "the record's signature fails under its signer's card",
                ));
            }
            // Each account's leases stand apart, so a device of another
            // account that shares the workspace neither sees nor blocks
            // yours.
            if body.account != session.account {
                return Err(conflict(None));
            }
            let bytes = record.to_bytes();
            let current = txn
                .lease_for_update(workspace, session.account, lease)
                .await?;
            if current.as_ref().is_some_and(|row| row.record == bytes) {
                return Ok(());
            }
            let held = current
                .as_ref()
                .map(|row| Signed::<RunLease>::from_bytes(&row.record))
                .transpose()
                .map_err(|_| Error::internal("a stored lease record doesn't decode"))?;
            let lapsed = current
                .as_ref()
                .is_some_and(|row| now >= row.written_at.saturating_add(u64::from(row.ttl)));
            let Some(step) = transition(held.as_ref(), lapsed, body) else {
                return Err(conflict(current.as_ref()));
            };
            let account = body.account;
            if !of_account(snapshot, &body.signer, &account)
                || body
                    .holder
                    .is_some_and(|holder| !of_account(snapshot, &holder, &account))
            {
                return Err(conflict(current.as_ref()));
            }
            let row = LeaseRow {
                workspace,
                lease,
                account,
                epoch: body.epoch,
                holder: body.holder,
                state: body.state.code(),
                record: bytes,
                written_at: now,
                ttl: body.ttl,
                // A renewal keeps the request at its epoch.
                request: match step {
                    Transition::Renewal => current.as_ref().and_then(|row| row.request.clone()),
                    _ => None,
                },
            };
            let closing = row.state == LeaseState::Closed.code();
            if step == Transition::First {
                txn.lock_account_leases(account).await?;
                if txn.active_leases(account).await? >= MAX_ACTIVE_LEASES {
                    return Err(refuse(
                        "lease_limit",
                        "the account already holds 256 leases that aren't closed",
                    ));
                }
                if !txn.insert_lease(&row).await? {
                    // Another first record committed meanwhile.
                    let current = txn.lease_for_update(workspace, account, lease).await?;
                    return Err(conflict(current.as_ref()));
                }
            } else {
                txn.update_lease(&row).await?;
                if closing {
                    txn.set_lease_run_blobs_expiry(
                        workspace,
                        account,
                        lease,
                        now.saturating_add(CLOSED_KEPT_FOR),
                    )
                    .await?;
                }
            }
            Ok(())
        })
        .await?;
        // The account's connected devices hear of it (§23).
        self.wake(workspace);
        Ok(())
    }

    /// `GET /v2/workspaces/{w}/leases/{lease}`: the record the server holds
    /// and the latest move request at its epoch, for a device of the
    /// lease's account. Another account's lease is `not_found`.
    pub async fn read_lease(
        &self,
        session: Session,
        workspace: Id,
        lease: Id,
    ) -> Result<LeaseResponse> {
        let cache = self.policies.clone();
        let row = read_txn!(self, |txn| {
            active(txn, &cache, session, workspace).await?;
            own(txn.lease(workspace, session.account, lease).await?, session)
        })
        .await?;
        let record = Signed::<RunLease>::from_bytes(&row.record)
            .map_err(|_| Error::internal("a stored lease record doesn't decode"))?;
        let request = row
            .request
            .as_deref()
            .map(Signed::<LeaseRequest>::from_bytes)
            .transpose()
            .map_err(|_| Error::internal("a stored move request doesn't decode"))?;
        Ok(LeaseResponse {
            record: Nested(record),
            request: request.map(Nested),
        })
    }

    /// `POST /v2/workspaces/{w}/leases/{lease}/request`: keeps `request`,
    /// signed by the session's device, as the lease's latest move request,
    /// when the lease belongs to the session's account, isn't closed, sits
    /// at the request's epoch, and the device to move to is an active
    /// device of that account. A request for another epoch, or for a
    /// closed lease, gets `lease_conflict` with the record the server
    /// holds.
    pub async fn request_lease_move(
        &self,
        session: Session,
        workspace: Id,
        lease: Id,
        request: Signed<LeaseRequest>,
    ) -> Result<()> {
        let body = &request.body;
        if body.workspace != workspace || body.lease != lease {
            return Err(refuse(
                "bad_request",
                "the request names another workspace or lease than the route",
            ));
        }
        if body.signer != session.device {
            return Err(refuse(
                "forbidden",
                "a device sends only move requests it signs",
            ));
        }
        let cache = self.policies.clone();
        write_txn!(self, |txn| {
            txn.lock(&plan(workspace)).await?;
            let policy = active(txn, &cache, session, workspace).await?;
            let snapshot = policy.head_snapshot();
            let body = &request.body;
            let signed = snapshot
                .devices
                .get(&body.signer)
                .is_some_and(|device| request.verify(&device.card.signing_public).is_ok());
            if !signed {
                return Err(refuse(
                    "signature_invalid",
                    "the request's signature fails under its signer's card",
                ));
            }
            let row = own(
                txn.lease_for_update(workspace, session.account, lease)
                    .await?,
                session,
            )?;
            if row.state == LeaseState::Closed.code() || row.epoch != body.epoch {
                return Err(conflict(Some(&row)));
            }
            if !of_account(snapshot, &body.to, &row.account) {
                return Err(refuse(
                    "bad_request",
                    "the run can move only to an active device of the lease's account",
                ));
            }
            txn.set_lease_request(workspace, row.account, lease, &request.to_bytes())
                .await
        })
        .await?;
        self.wake(workspace);
        Ok(())
    }
}
