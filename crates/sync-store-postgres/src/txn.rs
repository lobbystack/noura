//! The store's reads and writes on PostgreSQL, each a compile-checked
//! query. They mirror sync-store-sqlite's, with the locks of §15 taken for
//! real.

use std::time::Duration;

use sqlx::{PgConnection, Postgres, Transaction};
use sync_protocol::codec::Encode;
use sync_protocol::live::LiveOp;
use sync_protocol::messages::DeviceRemovedDetail;
use sync_protocol::records::{AccountHead, CLOSED_KEPT_FOR, OpClass, Ref};
use sync_protocol::types::{Digest, Id, Key};
use sync_store::rows::{
    at_most, byte, checkpoint_row, class, class_code, counter, counter_bytes, digest, grant_row,
    id, int, invitation_row, lease_row, offer_row, removed_by, request_row, uint,
};
use sync_store::{
    AccountPlanRow, ApprovalRequestRow, BillingMail, BlobRow, BlobToCollect, BrowserStateRow,
    CeremonyKind, CeremonyRow, ChainHeadRow, CheckpointProgress, CheckpointRow, ConsentRow,
    DeleteRow, DeletedAccount, DeviceGrantRow, DeviceNameEnvelopeRow, DeviceNameRow, DomainHistory,
    DomainRow, ENTRY_OPERATION, EpochRow,
    Error, InvitationRow, KeyRow, LeaseRow, LinkRow, LockPlan, OfferRow, OperationState,
    OperationWrite, OrderRow, OverPlanRow, OwnedWorkspaceRow, PasskeyRow, PendingDomain,
    PendingPasskeyRow, PlanStateCount, PriceChangeRow, PruneScan, PrunedEntry, QueuedMail,
    RawEntry, ReadTxn, RefundOwed, RemovedBy, Result, RewrapRow, RunBlobRow, RunBlobToCollect,
    ServerStats, Session, SessionRow, ShareRow, SubscriptionState, WorkspaceRow, WorkspaceUsage,
    WriteTxn, decode_envelopes, encode_envelopes,
};

/// One transaction: a read-only REPEATABLE READ snapshot for reads, or a
/// READ COMMITTED write transaction.
pub struct PgTxn {
    transaction: Option<Transaction<'static, Postgres>>,
    /// A test seam: how long a write transaction waits right after it
    /// reads a workspace's policy head.
    policy_read_delay: Option<Duration>,
    /// The locks taken since the open savepoint, which rolling it back
    /// gives up.
    taken: Option<LockPlan>,
    /// The locks a released savepoint left with the whole transaction.
    held: Option<LockPlan>,
    /// The workspace row read under those locks. The shared policy lock
    /// keeps out what would change its policy head or close it.
    workspace_row: Option<(Id, WorkspaceRow)>,
    /// The statements sent so far, each one round trip.
    round_trips: u64,
}

impl PgTxn {
    pub(crate) fn new(transaction: Transaction<'static, Postgres>) -> Self {
        Self::writer(transaction, None)
    }

    pub(crate) fn writer(
        transaction: Transaction<'static, Postgres>,
        policy_read_delay: Option<Duration>,
    ) -> Self {
        Self {
            transaction: Some(transaction),
            policy_read_delay,
            taken: None,
            held: None,
            workspace_row: None,
            round_trips: 0,
        }
    }

    /// The transaction's connection, for one statement.
    fn c(&mut self) -> &mut PgConnection {
        self.round_trips += 1;
        match &mut self.transaction {
            Some(transaction) => transaction,
            None => unreachable!("a finished transaction takes no query"),
        }
    }

    /// Runs a savepoint statement inside the transaction.
    pub(crate) async fn execute(&mut self, sql: &'static str) -> std::result::Result<(), String> {
        sqlx::raw_sql(sql)
            .execute(self.c())
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// How many statements the transaction sent.
    pub(crate) fn round_trips(&self) -> u64 {
        self.round_trips
    }

    /// Notes how a job's savepoint ended: a release leaves the job's locks
    /// with the transaction, so the next job of its group, which plans the
    /// same ones, needs no statement for them, and a rollback gives up what
    /// the job took.
    pub(crate) fn settle_locks(&mut self, kept: bool) {
        if !kept {
            self.taken = None;
            self.workspace_row = None;
        } else if let Some(plan) = self.taken.take() {
            self.held = Some(plan);
        }
    }

    /// Records the covers `op` makes at `seq`.
    async fn insert_covers(
        &mut self,
        workspace: &[u8],
        domain: &[u8],
        op: &LiveOp,
        seq: i64,
    ) -> Result<()> {
        let rid = &op.rid.0[..];
        for cover in &op.covers {
            let cover_device = &cover.device.0[..];
            let cover_counter = counter_bytes(cover.counter);
            let cover_counter = &cover_counter[..];
            sqlx::query!(
                "INSERT INTO covers (workspace, rid, device, counter, by_seq, domain)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                workspace,
                rid,
                cover_device,
                cover_counter,
                seq,
                domain
            )
            .execute(self.c())
            .await
            .map_err(db)?;
        }
        Ok(())
    }

    /// Commits the transaction.
    pub(crate) async fn commit(&mut self) -> std::result::Result<(), String> {
        match self.transaction.take() {
            Some(transaction) => transaction.commit().await.map_err(|e| e.to_string()),
            None => Err("the transaction already ended".into()),
        }
    }

    /// Rolls the transaction back.
    pub(crate) async fn rollback(&mut self) {
        if let Some(transaction) = self.transaction.take() {
            let _ = transaction.rollback().await;
        }
    }
}

/// A [`DomainRow`] from a query's row, which the macro's own type names.
macro_rules! domain_row {
    ($r:expr) => {
        Ok(DomainRow {
            head_seq: uint($r.head_seq)?,
            epoch: uint($r.epoch)?,
            epoch_digest: digest($r.epoch_digest)?,
            epoch_policy_revision: uint($r.epoch_policy_revision)?,
            retention_floor: uint($r.retention_floor)?,
            checkpoint_seq: uint($r.checkpoint_seq)?,
            checkpoint_due: uint($r.checkpoint_due)?,
            entries_since_checkpoint: uint($r.entries_since_checkpoint)?,
            weight_since_checkpoint: uint($r.weight_since_checkpoint)?,
            deleted: $r.deleted,
            log_weight: uint($r.log_weight)?,
            usage_bytes: uint($r.usage_bytes)?,
            history_bytes: uint($r.history_bytes)?,
            pruned_floor: uint($r.pruned_floor)?,
            crossing_seen: uint($r.crossing_seen)?,
            quota_crossings: $r.quota_crossings.map_or(Ok(0), uint)?,
        })
    };
}

/// An [`AccountPlanRow`] from a query record holding every column of
/// `account_plans`.
macro_rules! plan_row {
    ($r:expr) => {{
        let r = $r;
        AccountPlanRow {
            provider: r.provider,
            customer: r.customer,
            subscription: r.subscription,
            plan: r.plan,
            state: SubscriptionState::from_code(byte(r.state)?),
            period_end: r.period_end.map(uint).transpose()?,
            changed_at: uint(r.changed_at)?,
            period_start: r.period_start.map(uint).transpose()?,
            started_at: r.started_at.map(uint).transpose()?,
            amount: r.amount.map(uint).transpose()?,
            currency: r.currency,
            interval: r.billing_interval,
            canceling: r.canceling,
            country: r.country,
            region: r.region,
            reminded_for: r.reminded_for.map(uint).transpose()?,
            reminders: byte(r.reminders)?,
            reminded_day: r.reminded_day.map(uint).transpose()?,
        }
    }};
}

fn db(error: sqlx::Error) -> Error {
    Error::internal(error)
}

/// The policy lock's key: the first 8 bytes of the workspace ID (§15).
pub(crate) fn policy_key(workspace: &Id) -> i64 {
    let mut bytes = [0; 8];
    bytes.copy_from_slice(&workspace.0[..8]);
    i64::from_be_bytes(bytes)
}

/// The key of the lock on an account's first lease records: the account
/// ID's last 8 bytes, which no other lock's key derives from (§34).
pub(crate) fn lease_account_key(account: &Id) -> i64 {
    let mut bytes = [0; 8];
    bytes.copy_from_slice(&account.0[8..]);
    i64::from_be_bytes(bytes)
}

/// The pruning lock's keys: the first 4 bytes of the workspace ID and of
/// the domain ID (§15).
pub(crate) fn pruning_keys(workspace: &Id, domain: &Id) -> (i32, i32) {
    let prefix = |id: &Id| {
        let mut bytes = [0; 4];
        bytes.copy_from_slice(&id.0[..4]);
        i32::from_be_bytes(bytes)
    };
    (prefix(workspace), prefix(domain))
}

impl ReadTxn for PgTxn {
    async fn lease(&mut self, workspace: Id, account: Id, lease: Id) -> Result<Option<LeaseRow>> {
        let workspace_bytes = &workspace.0[..];
        let account_bytes = &account.0[..];
        let lease_bytes = &lease.0[..];
        let row = sqlx::query!(
            "SELECT account, epoch, holder, state, record, written_at, ttl, request
             FROM run_leases WHERE workspace = $1 AND lease = $2 AND account = $3",
            workspace_bytes,
            lease_bytes,
            account_bytes
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            lease_row(
                workspace,
                lease,
                r.account,
                r.epoch,
                r.holder,
                r.state,
                r.record,
                r.written_at,
                r.ttl,
                r.request,
            )
        })
        .transpose()
    }

    async fn account_leases(&mut self, workspace: Id, account: Id) -> Result<Vec<LeaseRow>> {
        let workspace_bytes = &workspace.0[..];
        let account_bytes = &account.0[..];
        let rows = sqlx::query!(
            "SELECT lease, account, epoch, holder, state, record, written_at, ttl, request
             FROM run_leases WHERE account = $1 AND workspace = $2 ORDER BY lease",
            account_bytes,
            workspace_bytes
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                lease_row(
                    workspace,
                    id(r.lease)?,
                    r.account,
                    r.epoch,
                    r.holder,
                    r.state,
                    r.record,
                    r.written_at,
                    r.ttl,
                    r.request,
                )
            })
            .collect()
    }

    async fn workspace_usage(&mut self, workspace: Id) -> Result<WorkspaceUsage> {
        let workspace = &workspace.0[..];
        let row = sqlx::query!(
            r#"SELECT CAST(
                 COALESCE((SELECT SUM(usage_bytes) FROM domains WHERE workspace = $1 AND deleted = FALSE), 0)
                 + COALESCE((SELECT SUM(length) FROM run_blobs WHERE workspace = $1 AND marked = FALSE), 0)
                 + COALESCE((SELECT SUM(length) FROM browser_states WHERE workspace = $1), 0)
               AS BIGINT) AS "usage!: i64",
               CAST(COALESCE((SELECT SUM(history_bytes) FROM domains WHERE workspace = $1 AND deleted = FALSE), 0) AS BIGINT) AS "history!: i64",
               (SELECT quota_pressure FROM workspaces
                WHERE workspace = $1 AND closed = 0) AS "quota_pressure?: bool""#,
            workspace
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        Ok(WorkspaceUsage {
            usage: uint(row.usage)?,
            history: uint(row.history)?,
            quota_pressure: row.quota_pressure,
        })
    }

    async fn domain_histories(&mut self, workspace: Id) -> Result<Vec<DomainHistory>> {
        let workspace = &workspace.0[..];
        let rows = sqlx::query!(
            "SELECT domain, history_bytes, retention_floor, checkpoint_seq FROM domains
             WHERE workspace = $1 AND deleted = FALSE
             ORDER BY history_bytes DESC, domain",
            workspace
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(DomainHistory {
                    domain: id(r.domain)?,
                    history_bytes: uint(r.history_bytes)?,
                    retention_floor: uint(r.retention_floor)?,
                    checkpoint_seq: uint(r.checkpoint_seq)?,
                })
            })
            .collect()
    }

    async fn pending_domains(
        &mut self,
        retained_bytes: u64,
        limit: u32,
    ) -> Result<Vec<PendingDomain>> {
        let retained = at_most(retained_bytes);
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            r#"SELECT d.workspace, d.domain, d.deleted FROM domains d
             WHERE d.deleted = TRUE OR d.pruned_floor < d.retention_floor
                OR EXISTS (
                  SELECT 1 FROM checkpoints c
                  WHERE c.workspace = d.workspace AND c.domain = d.domain
                    AND c.covered_seq > d.retention_floor AND c.log_weight <= d.log_weight - $1
                )
             ORDER BY random() LIMIT $2"#,
            retained,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(PendingDomain {
                    workspace: id(r.workspace)?,
                    domain: id(r.domain)?,
                    deleted: r.deleted,
                })
            })
            .collect()
    }

    async fn pressured_workspaces(&mut self, limit: u32) -> Result<Vec<Id>> {
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            "SELECT workspace FROM workspaces WHERE quota_pressure = TRUE ORDER BY random() LIMIT $1",
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| id(r.workspace)).collect()
    }

    async fn checkpoint_at_weight(
        &mut self,
        workspace: Id,
        domain: Id,
        log_weight: u64,
    ) -> Result<Option<u64>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let log_weight = at_most(log_weight);
        let covered = sqlx::query_scalar!(
            "SELECT covered_seq FROM checkpoints
             WHERE workspace = $1 AND domain = $2 AND log_weight <= $3
             ORDER BY covered_seq DESC LIMIT 1",
            workspace,
            domain,
            log_weight
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        covered.map(uint).transpose()
    }

    async fn checkpoint_above(
        &mut self,
        workspace: Id,
        domain: Id,
        covered_seq: u64,
    ) -> Result<Option<u64>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let covered_seq = at_most(covered_seq);
        let covered = sqlx::query_scalar!(
            "SELECT covered_seq FROM checkpoints
             WHERE workspace = $1 AND domain = $2 AND covered_seq > $3
             ORDER BY covered_seq LIMIT 1",
            workspace,
            domain,
            covered_seq
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        covered.map(uint).transpose()
    }

    async fn servable_floor(
        &mut self,
        workspace: Id,
        domain: Id,
        covered_seq: u64,
    ) -> Result<Option<u64>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let covered_seq = at_most(covered_seq);
        let floor = sqlx::query_scalar!(
            "SELECT floor FROM checkpoints
             WHERE workspace = $1 AND domain = $2 AND covered_seq >= $3
             ORDER BY covered_seq LIMIT 1",
            workspace,
            domain,
            covered_seq
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        floor.map(uint).transpose()
    }

    async fn prunable_entries(
        &mut self,
        workspace: Id,
        domain: Id,
        scan: &PruneScan,
        limit: u32,
    ) -> Result<Vec<PrunedEntry>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let after = at_most(scan.after);
        let floor = at_most(scan.floor);
        let delete_floor = at_most(scan.delete_floor);
        let keep_epoch = at_most(scan.keep_epoch);
        let keep_policy = at_most(scan.keep_policy);
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            r#"SELECT e.seq AS "seq!", e.record_type AS "record_type!",
                      octet_length(e.record)::BIGINT AS "length!: i64", o.rid AS "rid?"
             FROM entries e
             LEFT JOIN operations o
               ON o.workspace = e.workspace AND o.domain = e.domain AND o.seq = e.seq
             WHERE e.workspace = $1 AND e.domain = $2 AND e.seq > $3 AND e.seq <= $4
               AND (
                 (e.record_type = 5 AND e.seq < $4)
                 OR (e.record_type = 8 AND e.seq < $6)
                 OR (e.record_type = 9 AND e.seq < $7)
                 OR (e.record_type = 1 AND (
                   (o.dropped = TRUE AND e.seq <= $5)
                   OR EXISTS (
                     SELECT 1 FROM covers c
                     WHERE c.workspace = o.workspace AND c.rid = o.rid AND c.device = o.device
                       AND c.counter >= o.counter AND c.by_seq <= $4
                   )
                 ))
               )
             ORDER BY e.seq LIMIT $8"#,
            workspace,
            domain,
            after,
            floor,
            delete_floor,
            keep_epoch,
            keep_policy,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(PrunedEntry {
                    seq: uint(r.seq)?,
                    record_type: byte(r.record_type)?,
                    length: uint(r.length)?,
                    rid: r.rid.map(id).transpose()?,
                })
            })
            .collect()
    }

    async fn listed_blobs(&mut self, workspace: Id, domain: Id, seq: u64) -> Result<Vec<Id>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let seq = int(seq)?;
        let rows = sqlx::query_scalar!(
            "SELECT blob FROM blob_listings WHERE workspace = $1 AND domain = $2 AND seq = $3",
            workspace,
            domain,
            seq
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(id).collect()
    }

    async fn entry_length(&mut self, workspace: Id, domain: Id, seq: u64) -> Result<Option<u64>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let seq = int(seq)?;
        let row = sqlx::query!(
            r#"SELECT octet_length(record)::BIGINT AS "length!: i64" FROM entries
             WHERE workspace = $1 AND domain = $2 AND seq = $3"#,
            workspace,
            domain,
            seq
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| uint(r.length)).transpose()
    }

    async fn epoch_bundle_length(
        &mut self,
        workspace: Id,
        domain: Id,
        epoch: u64,
    ) -> Result<Option<u64>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let epoch = int(epoch)?;
        let row = sqlx::query!(
            r#"SELECT octet_length(bundle)::BIGINT AS "length!: i64" FROM epochs
             WHERE workspace = $1 AND domain = $2 AND epoch = $3"#,
            workspace,
            domain,
            epoch
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| uint(r.length)).transpose()
    }

    async fn rid_in_use(&mut self, workspace: Id, rid: Id) -> Result<bool> {
        let workspace = &workspace.0[..];
        let rid = &rid.0[..];
        let row = sqlx::query!(
            r#"SELECT EXISTS (
                 SELECT 1 FROM operations WHERE workspace = $1 AND rid = $2
             ) AS "exists!: bool""#,
            workspace,
            rid
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        Ok(row.exists)
    }

    async fn collectable_blobs(&mut self, now: u64, limit: u32) -> Result<Vec<BlobToCollect>> {
        let now = at_most(now);
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            "SELECT workspace, blob, domain FROM blobs
             WHERE marked = TRUE OR delete_after <= $1
             ORDER BY marked DESC LIMIT $2",
            now,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(BlobToCollect {
                    workspace: id(r.workspace)?,
                    domain: id(r.domain)?,
                    blob: id(r.blob)?,
                })
            })
            .collect()
    }

    async fn domain_has_blobs(&mut self, workspace: Id, domain: Id) -> Result<bool> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let row = sqlx::query!(
            r#"SELECT EXISTS (
                 SELECT 1 FROM blobs WHERE workspace = $1 AND domain = $2
             ) AS "exists!: bool""#,
            workspace,
            domain
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        Ok(row.exists)
    }

    async fn expired_shares(&mut self, now: u64, limit: u32) -> Result<Vec<(Digest, Id, Id)>> {
        let now = at_most(now);
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            "SELECT token_hash, workspace, domain FROM shares WHERE expires_at <= $1 LIMIT $2",
            now,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| Ok((digest(r.token_hash)?, id(r.workspace)?, id(r.domain)?)))
            .collect()
    }

    async fn position_below(
        &mut self,
        workspace: Id,
        domain: Id,
        device: Id,
        counter: u64,
    ) -> Result<Option<(u64, Digest)>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let device = &device.0[..];
        let counter = counter_bytes(counter);
        let counter = &counter[..];
        let row = sqlx::query!(
            r#"SELECT seq AS "seq!", digest AS "digest!" FROM operations
             WHERE workspace = $1 AND domain = $2 AND device = $3 AND counter < $4
             ORDER BY counter DESC LIMIT 1"#,
            workspace,
            domain,
            device,
            counter
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| Ok((uint(r.seq)?, digest(r.digest)?)))
            .transpose()
    }

    async fn restore_generation(&mut self) -> Result<u64> {
        let row = sqlx::query!("SELECT restore_generation FROM server WHERE id = 1")
            .fetch_one(self.c())
            .await
            .map_err(db)?;
        uint(row.restore_generation)
    }

    async fn session(&mut self, token_hash: Digest) -> Result<Option<SessionRow>> {
        let hash = &token_hash.0[..];
        let row = sqlx::query!(
            "SELECT account, device, recovery, removed FROM sessions WHERE token_hash = $1",
            hash
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(SessionRow {
                session: Session {
                    account: id(r.account)?,
                    device: id(r.device)?,
                    recovery: r.recovery.map(id).transpose()?,
                },
                removed: removed_by(r.removed)?,
            })
        })
        .transpose()
    }

    async fn device_grant_by_user_code(
        &mut self,
        user_code_hash: Digest,
    ) -> Result<Option<DeviceGrantRow>> {
        let hash = &user_code_hash.0[..];
        let row = sqlx::query!(
            "SELECT device_code_hash, user_code_hash, account, denied, poll_interval, next_poll,
                    expires_at
             FROM device_grants WHERE user_code_hash = $1",
            hash
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            grant_row(
                r.device_code_hash,
                r.user_code_hash,
                r.account,
                r.denied,
                r.poll_interval,
                r.next_poll,
                r.expires_at,
            )
        })
        .transpose()
    }

    async fn enrolled_cards(&mut self, account: Id) -> Result<Vec<(Id, Vec<u8>)>> {
        let account = &account.0[..];
        let rows = sqlx::query!(
            "SELECT device, card FROM cards WHERE account = $1 ORDER BY device",
            account
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| Ok((id(r.device)?, r.card)))
            .collect()
    }

    async fn session_counts(&mut self, account: Id) -> Result<Vec<(Id, u64)>> {
        let account = &account.0[..];
        let rows = sqlx::query!(
            r#"SELECT device, COUNT(*) AS "count!" FROM sessions
               WHERE account = $1 AND removed IS NULL GROUP BY device ORDER BY device"#,
            account
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| Ok((id(r.device)?, uint(r.count)?)))
            .collect()
    }

    async fn approval_requests(&mut self, account: Id) -> Result<Vec<ApprovalRequestRow>> {
        let account = &account.0[..];
        let rows = sqlx::query!(
            "SELECT commit_digest, account, device, card, candidate_head, invitation,
                    invite_proof, workspace, request, expires_at
             FROM approval_requests WHERE account = $1 ORDER BY commit_digest",
            account
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                request_row(
                    r.commit_digest,
                    r.account,
                    r.device,
                    r.card,
                    r.candidate_head,
                    r.invitation,
                    r.invite_proof,
                    r.workspace,
                    r.request,
                    r.expires_at,
                )
            })
            .collect()
    }

    async fn approval_request(&mut self, commit: Digest) -> Result<Option<ApprovalRequestRow>> {
        let commit = &commit.0[..];
        let row = sqlx::query!(
            "SELECT commit_digest, account, device, card, candidate_head, invitation,
                    invite_proof, workspace, request, expires_at
             FROM approval_requests WHERE commit_digest = $1",
            commit
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            request_row(
                r.commit_digest,
                r.account,
                r.device,
                r.card,
                r.candidate_head,
                r.invitation,
                r.invite_proof,
                r.workspace,
                r.request,
                r.expires_at,
            )
        })
        .transpose()
    }

    async fn approval_offer(&mut self, offer_digest: Digest) -> Result<Option<OfferRow>> {
        let offer_digest = &offer_digest.0[..];
        let row = sqlx::query!(
            "SELECT offer_digest, commit_digest, candidate_card_digest, approver, account, offer,
                    nc, expires_at
             FROM approval_offers WHERE offer_digest = $1",
            offer_digest
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            offer_row(
                r.offer_digest,
                r.commit_digest,
                r.candidate_card_digest,
                r.approver,
                r.account,
                r.offer,
                r.nc,
                r.expires_at,
            )
        })
        .transpose()
    }

    async fn approval_offers_for(&mut self, card_digest: Digest) -> Result<Vec<OfferRow>> {
        let card_digest = &card_digest.0[..];
        let rows = sqlx::query!(
            "SELECT offer_digest, commit_digest, candidate_card_digest, approver, account, offer,
                    nc, expires_at
             FROM approval_offers WHERE candidate_card_digest = $1 ORDER BY offer_digest",
            card_digest
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                offer_row(
                    r.offer_digest,
                    r.commit_digest,
                    r.candidate_card_digest,
                    r.approver,
                    r.account,
                    r.offer,
                    r.nc,
                    r.expires_at,
                )
            })
            .collect()
    }

    async fn rewrap_requests(&mut self, workspace: Id) -> Result<Vec<RewrapRow>> {
        let workspace = &workspace.0[..];
        let rows = sqlx::query!(
            "SELECT domain, epoch, device, key_seq FROM rewrap_requests
             WHERE workspace = $1 ORDER BY domain, epoch, device",
            workspace
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(RewrapRow {
                    domain: id(r.domain)?,
                    epoch: uint(r.epoch)?,
                    device: id(r.device)?,
                    key_seq: uint(r.key_seq)?,
                })
            })
            .collect()
    }

    async fn rewrap_answers(
        &mut self,
        workspace: Id,
        domain: Id,
        epoch: u64,
        device: Id,
    ) -> Result<Vec<(Id, u64)>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let epoch = at_most(epoch);
        let device = &device.0[..];
        let rows = sqlx::query!(
            "SELECT wrapper, key_seq FROM rewrap_answers
             WHERE workspace = $1 AND domain = $2 AND epoch = $3 AND device = $4
             ORDER BY key_seq",
            workspace,
            domain,
            epoch,
            device
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| Ok((id(r.wrapper)?, uint(r.key_seq)?)))
            .collect()
    }

    async fn writers_between(
        &mut self,
        workspace: Id,
        domain: Id,
        after: u64,
        before: u64,
    ) -> Result<Vec<Id>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let after = at_most(after);
        let before = at_most(before);
        let rows = sqlx::query!(
            "SELECT DISTINCT device FROM operations
             WHERE workspace = $1 AND domain = $2 AND seq > $3 AND seq < $4 ORDER BY device",
            workspace,
            domain,
            after,
            before
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| id(r.device)).collect()
    }

    async fn profiles(&mut self, workspace: Id) -> Result<Vec<Vec<u8>>> {
        let workspace = &workspace.0[..];
        let rows = sqlx::query!(
            "SELECT record FROM profiles WHERE workspace = $1 ORDER BY profile_revision",
            workspace
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        Ok(rows.into_iter().map(|r| r.record).collect())
    }

    async fn current_genesis(&mut self, account: Id) -> Result<Option<Digest>> {
        let account = &account.0[..];
        let row = sqlx::query!("SELECT genesis FROM accounts WHERE account = $1", account)
            .fetch_optional(self.c())
            .await
            .map_err(db)?;
        row.map(|r| digest(r.genesis)).transpose()
    }

    async fn account_links(&mut self, account: Id) -> Result<Vec<LinkRow>> {
        let account = &account.0[..];
        let rows = sqlx::query!(
            "SELECT genesis, seqno, link FROM account_links WHERE account = $1 ORDER BY genesis, seqno",
            account
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(LinkRow {
                    genesis: digest(r.genesis)?,
                    seqno: uint(r.seqno)?,
                    link: r.link,
                })
            })
            .collect()
    }

    async fn current_head(&mut self, account: Id) -> Result<Option<AccountHead>> {
        let account_id = account;
        let account = &account.0[..];
        let row = sqlx::query!(
            r#"SELECT a.genesis AS "genesis!", l.seqno AS "seqno!", l.digest AS "digest!"
             FROM accounts a
             JOIN account_links l ON l.account = a.account AND l.genesis = a.genesis
             WHERE a.account = $1 ORDER BY l.seqno DESC LIMIT 1"#,
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(AccountHead {
                account: account_id,
                genesis: digest(r.genesis)?,
                seqno: uint(r.seqno)?,
                head: digest(r.digest)?,
            })
        })
        .transpose()
    }

    async fn blob_rows(
        &mut self,
        after: Option<(Id, Id)>,
        limit: u32,
    ) -> Result<Vec<(Id, BlobRow)>> {
        let (workspace, blob) = after.unwrap_or((Id([0; 16]), Id([0; 16])));
        let started = after.is_some();
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            r#"SELECT workspace AS "workspace!", blob AS "blob!", domain, device, length, digest,
                      upload_offset, complete, delete_after, marked, live_listings
               FROM blobs
               WHERE NOT $1 OR (workspace, blob) > ($2, $3)
               ORDER BY workspace, blob LIMIT $4"#,
            started,
            workspace,
            blob,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok((
                    id(r.workspace)?,
                    BlobRow {
                        blob: id(r.blob)?,
                        domain: id(r.domain)?,
                        device: id(r.device)?,
                        length: uint(r.length)?,
                        digest: digest(r.digest)?,
                        offset: uint(r.upload_offset)?,
                        complete: r.complete,
                        delete_after: r.delete_after.map(uint).transpose()?,
                        marked: r.marked,
                        live_listings: uint(r.live_listings)?,
                    },
                ))
            })
            .collect()
    }

    async fn missing_blobs(&mut self, workspace: Id) -> Result<Vec<Id>> {
        let workspace = &workspace.0[..];
        let rows = sqlx::query!(
            r#"SELECT blob AS "blob!" FROM blobs AS b
               WHERE b.workspace = $1 AND NOT b.complete AND NOT b.marked AND EXISTS (
                 SELECT 1 FROM blob_listings AS l
                 WHERE l.workspace = b.workspace AND l.blob = b.blob
               )
               ORDER BY blob"#,
            workspace
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| id(r.blob)).collect()
    }

    async fn reset_code(&mut self, account: Id) -> Result<Option<(Digest, u64)>> {
        let account = &account.0[..];
        let row = sqlx::query!(
            "SELECT code_hash, expires_at FROM reset_codes WHERE account = $1",
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| Ok((digest(r.code_hash)?, uint(r.expires_at)?)))
            .transpose()
    }

    async fn live_instances(&mut self, now: u64) -> Result<Vec<Id>> {
        let now = at_most(now);
        let rows = sqlx::query!(
            r#"SELECT instance AS "instance!" FROM instances WHERE lease_until > $1"#,
            now
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| id(r.instance)).collect()
    }

    async fn workspace(&mut self, workspace_id: Id) -> Result<Option<WorkspaceRow>> {
        if self
            .held
            .as_ref()
            .is_some_and(|held| held.workspace == Some(workspace_id))
            && let Some((_, row)) = self
                .workspace_row
                .as_ref()
                .filter(|(id, _)| *id == workspace_id)
        {
            return Ok(Some(row.clone()));
        }
        let workspace = &workspace_id.0[..];
        let row = sqlx::query!(
            "SELECT owner, creation_digest, creation_response, policy_revision, policy_head,
                    over_plan_since
             FROM workspaces WHERE workspace = $1 AND closed = 0",
            workspace
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        if let Some(delay) = self.policy_read_delay {
            tokio::time::sleep(delay).await;
        }
        let row = row
            .map(|r| {
                Ok(WorkspaceRow {
                    owner: id(r.owner)?,
                    creation_digest: digest(r.creation_digest)?,
                    creation_response: r.creation_response,
                    policy_revision: uint(r.policy_revision)?,
                    policy_head: digest(r.policy_head)?,
                    over_plan: r.over_plan_since.is_some(),
                })
            })
            .transpose()?;
        if self.taken.is_some() {
            self.workspace_row = row.clone().map(|row| (workspace_id, row));
        }
        Ok(row)
    }

    async fn workspace_closed(&mut self, workspace: Id) -> Result<bool> {
        let workspace = &workspace.0[..];
        let row = sqlx::query!(
            "SELECT closed FROM workspaces WHERE workspace = $1",
            workspace
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        Ok(row.is_some_and(|r| r.closed != 0))
    }

    async fn drained_closed_workspaces(&mut self, limit: u32) -> Result<Vec<Id>> {
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            r#"SELECT w.workspace AS "workspace!" FROM workspaces w
               WHERE w.closed = 1
                 AND NOT EXISTS (SELECT 1 FROM domains d WHERE d.workspace = w.workspace)
                 AND EXISTS (SELECT 1 FROM policy_changes p WHERE p.workspace = w.workspace)
               LIMIT $1"#,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| id(r.workspace)).collect()
    }

    async fn owned_workspaces(&mut self, account: Id) -> Result<u64> {
        let account = &account.0[..];
        let row = sqlx::query!(
            r#"SELECT COUNT(*) AS "count!" FROM workspaces WHERE owner = $1 AND closed = 0"#,
            account
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        uint(row.count)
    }

    async fn memberships(&mut self, account: Id) -> Result<Vec<(Id, u8)>> {
        let account = &account.0[..];
        let rows = sqlx::query!(
            "SELECT workspace, role FROM members WHERE account = $1 ORDER BY workspace",
            account
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| Ok((id(r.workspace)?, byte(r.role)?)))
            .collect()
    }

    async fn policy_changes(&mut self, workspace: Id, after: u64) -> Result<Vec<Vec<u8>>> {
        let workspace = &workspace.0[..];
        let after = at_most(after);
        let rows = sqlx::query!(
            "SELECT record FROM policy_changes WHERE workspace = $1 AND revision > $2 ORDER BY revision",
            workspace,
            after
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        Ok(rows.into_iter().map(|r| r.record).collect())
    }

    async fn latest_profile(&mut self, workspace: Id) -> Result<Option<Vec<u8>>> {
        let workspace = &workspace.0[..];
        let row = sqlx::query!(
            "SELECT record FROM profiles WHERE workspace = $1 ORDER BY profile_revision DESC LIMIT 1",
            workspace
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        Ok(row.map(|r| r.record))
    }

    async fn pull_domains(
        &mut self,
        workspace: Id,
        account: Id,
        domains: &[Id],
    ) -> Result<Vec<(Id, DomainRow, u64)>> {
        let workspace = &workspace.0[..];
        let account = &account.0[..];
        let wanted: Vec<Vec<u8>> = domains.iter().map(|d| d.0.to_vec()).collect();
        let rows = sqlx::query!(
            r#"SELECT d.domain, d.head_seq, d.epoch, d.epoch_digest, d.epoch_policy_revision,
                    d.retention_floor, d.checkpoint_seq, d.checkpoint_due,
                    d.entries_since_checkpoint, d.weight_since_checkpoint, d.deleted,
                    d.log_weight, d.usage_bytes, d.history_bytes, d.pruned_floor,
                    d.crossing_seen, w.quota_crossings AS "quota_crossings?",
                    f.floor AS "floor?"
             FROM domains d
             LEFT JOIN workspaces w ON w.workspace = d.workspace
             LEFT JOIN history_floors f
               ON f.workspace = d.workspace AND f.account = $2 AND f.domain = d.domain
             WHERE d.workspace = $1 AND d.domain = ANY($3)"#,
            workspace,
            account,
            &wanted[..]
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                let floor = r.floor.map_or(Ok(0), uint)?;
                Ok((id(r.domain)?, domain_row!(r)?, floor))
            })
            .collect()
    }

    async fn history_floor(&mut self, workspace: Id, account: Id, domain: Id) -> Result<u64> {
        let workspace = &workspace.0[..];
        let account = &account.0[..];
        let domain = &domain.0[..];
        let floor = sqlx::query_scalar!(
            "SELECT floor FROM history_floors
             WHERE workspace = $1 AND account = $2 AND domain = $3",
            workspace,
            account,
            domain
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        floor.map_or(Ok(0), uint)
    }

    async fn domain(&mut self, workspace: Id, domain: Id) -> Result<Option<DomainRow>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let row = sqlx::query!(
            r#"SELECT d.head_seq, d.epoch, d.epoch_digest, d.epoch_policy_revision,
                    d.retention_floor, d.checkpoint_seq, d.checkpoint_due,
                    d.entries_since_checkpoint, d.weight_since_checkpoint, d.deleted,
                    d.log_weight, d.usage_bytes, d.history_bytes, d.pruned_floor,
                    d.crossing_seen, w.quota_crossings AS "quota_crossings?"
             FROM domains d LEFT JOIN workspaces w ON w.workspace = d.workspace
             WHERE d.workspace = $1 AND d.domain = $2"#,
            workspace,
            domain
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| domain_row!(r)).transpose()
    }

    async fn operation_state(
        &mut self,
        workspace: Id,
        domain: Id,
        device: Id,
        rid: Id,
    ) -> Result<OperationState> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let device = &device.0[..];
        let rid = &rid.0[..];
        let row = sqlx::query!(
            r#"SELECT d.head_seq, d.epoch, d.epoch_digest, d.epoch_policy_revision,
                    d.retention_floor, d.checkpoint_seq, d.checkpoint_due,
                    d.entries_since_checkpoint, d.weight_since_checkpoint, d.deleted,
                    d.log_weight, d.usage_bytes, d.history_bytes, d.pruned_floor,
                    d.crossing_seen, w.quota_crossings AS "quota_crossings?",
                    h.counter AS "head_counter?", h.digest AS "head_digest?",
                    h.seq AS "head_seq_entry?", h.policy_revision AS "head_policy_revision?",
                    h.generation AS "head_generation?", r.domain AS "rid_domain?"
             FROM domains d
             LEFT JOIN workspaces w ON w.workspace = d.workspace
             LEFT JOIN chain_heads h ON h.workspace = d.workspace AND h.domain = d.domain
               AND h.device = $3
             LEFT JOIN rids r ON r.workspace = d.workspace AND r.rid = $4
             WHERE d.workspace = $1 AND d.domain = $2"#,
            workspace,
            domain,
            device,
            rid
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        let Some(r) = row else {
            return Ok((None, None, None));
        };
        let head = match (
            r.head_counter,
            r.head_digest,
            r.head_seq_entry,
            r.head_policy_revision,
            r.head_generation,
        ) {
            (
                Some(head_counter),
                Some(head_digest),
                Some(seq),
                Some(revision),
                Some(generation),
            ) => Some(ChainHeadRow {
                counter: counter(head_counter)?,
                digest: digest(head_digest)?,
                seq: uint(seq)?,
                policy_revision: uint(revision)?,
                generation: uint(generation)?,
            }),
            _ => None,
        };
        let rid_domain = r.rid_domain.map(id).transpose()?;
        let row: Result<DomainRow> = domain_row!(r);
        Ok((Some(row?), head, rid_domain))
    }

    async fn entries_after(
        &mut self,
        workspace: Id,
        domain: Id,
        after: u64,
        limit: u32,
    ) -> Result<Vec<RawEntry>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let after = at_most(after);
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            "SELECT seq, record_type, record FROM entries
             WHERE workspace = $1 AND domain = $2 AND seq > $3 ORDER BY seq LIMIT $4",
            workspace,
            domain,
            after,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(RawEntry {
                    seq: uint(r.seq)?,
                    record_type: byte(r.record_type)?,
                    record: r.record,
                })
            })
            .collect()
    }

    async fn position(
        &mut self,
        workspace: Id,
        domain: Id,
        device: Id,
        counter: u64,
    ) -> Result<Option<(u64, Digest)>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let device = &device.0[..];
        let counter = counter_bytes(counter);
        let counter = &counter[..];
        let row = sqlx::query!(
            "SELECT seq, digest FROM operations
             WHERE workspace = $1 AND domain = $2 AND device = $3 AND counter = $4",
            workspace,
            domain,
            device,
            counter
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| Ok((uint(r.seq)?, digest(r.digest)?)))
            .transpose()
    }

    async fn position_at_or_above(
        &mut self,
        workspace: Id,
        domain: Id,
        device: Id,
        counter: u64,
    ) -> Result<Option<RawEntry>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let device = &device.0[..];
        let counter = counter_bytes(counter);
        let counter = &counter[..];
        let row = sqlx::query!(
            r#"SELECT e.seq AS "seq!", e.record_type AS "record_type!", e.record AS "record!"
             FROM operations o
             JOIN entries e ON e.workspace = o.workspace AND e.domain = o.domain AND e.seq = o.seq
             WHERE o.workspace = $1 AND o.domain = $2 AND o.device = $3 AND o.counter >= $4
             ORDER BY o.counter LIMIT 1"#,
            workspace,
            domain,
            device,
            counter
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(RawEntry {
                seq: uint(r.seq)?,
                record_type: byte(r.record_type)?,
                record: r.record,
            })
        })
        .transpose()
    }

    async fn chain_head(
        &mut self,
        workspace: Id,
        domain: Id,
        device: Id,
    ) -> Result<Option<ChainHeadRow>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let device = &device.0[..];
        let row = sqlx::query!(
            "SELECT counter, digest, seq, policy_revision, generation FROM chain_heads
             WHERE workspace = $1 AND domain = $2 AND device = $3",
            workspace,
            domain,
            device
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(ChainHeadRow {
                counter: counter(r.counter)?,
                digest: digest(r.digest)?,
                seq: uint(r.seq)?,
                policy_revision: uint(r.policy_revision)?,
                generation: uint(r.generation)?,
            })
        })
        .transpose()
    }

    async fn rid_domain(&mut self, workspace: Id, rid: Id) -> Result<Option<Id>> {
        let workspace = &workspace.0[..];
        let rid = &rid.0[..];
        let row = sqlx::query!(
            "SELECT domain FROM rids WHERE workspace = $1 AND rid = $2",
            workspace,
            rid
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| id(r.domain)).transpose()
    }

    async fn op_exists(
        &mut self,
        workspace: Id,
        rid: Id,
        device: Id,
        counter: u64,
    ) -> Result<bool> {
        let workspace = &workspace.0[..];
        let rid = &rid.0[..];
        let device = &device.0[..];
        let counter = counter_bytes(counter);
        let counter = &counter[..];
        let row = sqlx::query!(
            r#"SELECT EXISTS (
                 SELECT 1 FROM operations
                 WHERE workspace = $1 AND rid = $2 AND device = $3 AND counter = $4
             ) AS "exists!""#,
            workspace,
            rid,
            device,
            counter
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        Ok(row.exists)
    }

    async fn covered(
        &mut self,
        workspace: Id,
        rid: Id,
        device: Id,
        counter: u64,
        at: u64,
    ) -> Result<bool> {
        let workspace = &workspace.0[..];
        let rid = &rid.0[..];
        let device = &device.0[..];
        let counter = counter_bytes(counter);
        let counter = &counter[..];
        let at = at_most(at);
        let row = sqlx::query!(
            r#"SELECT EXISTS (
                 SELECT 1 FROM covers
                 WHERE workspace = $1 AND rid = $2 AND device = $3 AND counter >= $4 AND by_seq <= $5
             ) AS "covered!""#,
            workspace,
            rid,
            device,
            counter,
            at
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        Ok(row.covered)
    }

    async fn live_ops(
        &mut self,
        workspace: Id,
        rid_id: Id,
        at: u64,
    ) -> Result<Vec<(LiveOp, OpClass)>> {
        let workspace = &workspace.0[..];
        let rid = &rid_id.0[..];
        let at = at_most(at);
        let rows = sqlx::query!(
            r#"SELECT o.device AS "device!", o.counter AS "counter!", o.seq AS "seq!",
                      o.digest AS "digest!", o.is_delete AS "is_delete!",
                      o.class AS "class!", o.weight AS "weight!"
             FROM operations o
             WHERE o.workspace = $1 AND o.rid = $2 AND o.seq <= $3 AND NOT o.dropped
               AND NOT EXISTS (
                 SELECT 1 FROM covers c
                 WHERE c.workspace = o.workspace AND c.rid = o.rid AND c.device = o.device
                   AND c.counter >= o.counter AND c.by_seq <= $3
               )
             ORDER BY o.seq"#,
            workspace,
            rid,
            at
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok((
                    LiveOp {
                        rid: rid_id,
                        device: id(r.device)?,
                        counter: counter(r.counter)?,
                        seq: uint(r.seq)?,
                        digest: digest(r.digest)?,
                        delete: r.is_delete,
                        covers: Vec::new(),
                        weight: uint(r.weight)?,
                    },
                    class(r.class)?,
                ))
            })
            .collect()
    }

    async fn deletes_between(
        &mut self,
        workspace: Id,
        domain: Id,
        after: u64,
        through: u64,
    ) -> Result<Vec<DeleteRow>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let after = at_most(after);
        let through = at_most(through);
        let rows = sqlx::query!(
            "SELECT rid, device, counter, seq, digest FROM operations
             WHERE workspace = $1 AND domain = $2 AND is_delete AND NOT dropped
               AND seq > $3 AND seq <= $4
             ORDER BY seq",
            workspace,
            domain,
            after,
            through
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(DeleteRow {
                    rid: id(r.rid)?,
                    op: Ref {
                        device: id(r.device)?,
                        counter: counter(r.counter)?,
                        seq: uint(r.seq)?,
                        op_digest: digest(r.digest)?,
                    },
                })
            })
            .collect()
    }

    async fn checkpoint_exists(
        &mut self,
        workspace: Id,
        domain: Id,
        covered_seq: u64,
        checkpoint: Digest,
    ) -> Result<bool> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let covered_seq = at_most(covered_seq);
        let checkpoint = &checkpoint.0[..];
        let row = sqlx::query!(
            r#"SELECT EXISTS (
                 SELECT 1 FROM checkpoints
                 WHERE workspace = $1 AND domain = $2 AND covered_seq = $3 AND digest = $4
             ) AS "exists!""#,
            workspace,
            domain,
            covered_seq,
            checkpoint
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        Ok(row.exists)
    }

    async fn latest_checkpoint(
        &mut self,
        workspace: Id,
        domain: Id,
    ) -> Result<Option<CheckpointRow>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let row = sqlx::query!(
            "SELECT number, digest, seq, covered_seq, floor, record, heads, log_weight
             FROM checkpoints
             WHERE workspace = $1 AND domain = $2 ORDER BY number DESC LIMIT 1",
            workspace,
            domain
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            checkpoint_row(
                r.number,
                r.digest,
                r.seq,
                r.covered_seq,
                r.floor,
                r.record,
                r.heads,
                r.log_weight,
            )
        })
        .transpose()
    }

    async fn checkpoint_by_number(
        &mut self,
        workspace: Id,
        domain: Id,
        number: u64,
    ) -> Result<Option<CheckpointRow>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let number = at_most(number);
        let row = sqlx::query!(
            "SELECT number, digest, seq, covered_seq, floor, record, heads, log_weight
             FROM checkpoints
             WHERE workspace = $1 AND domain = $2 AND number = $3",
            workspace,
            domain,
            number
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            checkpoint_row(
                r.number,
                r.digest,
                r.seq,
                r.covered_seq,
                r.floor,
                r.record,
                r.heads,
                r.log_weight,
            )
        })
        .transpose()
    }

    async fn checkpoint_by_digest(
        &mut self,
        workspace: Id,
        domain: Id,
        checkpoint: Digest,
    ) -> Result<Option<CheckpointRow>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let checkpoint = &checkpoint.0[..];
        let row = sqlx::query!(
            "SELECT number, digest, seq, covered_seq, floor, record, heads, log_weight
             FROM checkpoints
             WHERE workspace = $1 AND domain = $2 AND digest = $3",
            workspace,
            domain,
            checkpoint
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            checkpoint_row(
                r.number,
                r.digest,
                r.seq,
                r.covered_seq,
                r.floor,
                r.record,
                r.heads,
                r.log_weight,
            )
        })
        .transpose()
    }

    async fn checkpoint_at(
        &mut self,
        workspace: Id,
        domain: Id,
        covered_seq: u64,
    ) -> Result<Option<CheckpointRow>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let covered_seq = at_most(covered_seq);
        let row = sqlx::query!(
            "SELECT number, digest, seq, covered_seq, floor, record, heads, log_weight
             FROM checkpoints
             WHERE workspace = $1 AND domain = $2 AND covered_seq = $3",
            workspace,
            domain,
            covered_seq
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            checkpoint_row(
                r.number,
                r.digest,
                r.seq,
                r.covered_seq,
                r.floor,
                r.record,
                r.heads,
                r.log_weight,
            )
        })
        .transpose()
    }

    async fn checkpoint_buckets(
        &mut self,
        workspace: Id,
        domain: Id,
        number: u64,
    ) -> Result<Option<Vec<u8>>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let number = at_most(number);
        let row = sqlx::query!(
            "SELECT buckets FROM checkpoints WHERE workspace = $1 AND domain = $2 AND number = $3",
            workspace,
            domain,
            number
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        Ok(row.and_then(|r| r.buckets))
    }

    async fn latest_entry(
        &mut self,
        workspace: Id,
        domain: Id,
        record_type: u8,
        at: u64,
    ) -> Result<Option<RawEntry>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let record_type = i16::from(record_type);
        let at = at_most(at);
        let row = sqlx::query!(
            "SELECT seq, record_type, record FROM entries
             WHERE workspace = $1 AND domain = $2 AND record_type = $3 AND seq <= $4
             ORDER BY seq DESC LIMIT 1",
            workspace,
            domain,
            record_type,
            at
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(RawEntry {
                seq: uint(r.seq)?,
                record_type: byte(r.record_type)?,
                record: r.record,
            })
        })
        .transpose()
    }

    async fn ops_between(
        &mut self,
        workspace: Id,
        domain: Id,
        after: u64,
        through: u64,
    ) -> Result<Vec<(Id, Ref)>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let after = at_most(after);
        let through = at_most(through);
        let rows = sqlx::query!(
            "SELECT rid, device, counter, seq, digest FROM operations
             WHERE workspace = $1 AND domain = $2 AND seq > $3 AND seq <= $4
             ORDER BY seq",
            workspace,
            domain,
            after,
            through
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok((
                    id(r.rid)?,
                    Ref {
                        device: id(r.device)?,
                        counter: counter(r.counter)?,
                        seq: uint(r.seq)?,
                        op_digest: digest(r.digest)?,
                    },
                ))
            })
            .collect()
    }

    async fn domain_rids(
        &mut self,
        workspace: Id,
        domain: Id,
        from: Id,
        through: Id,
        limit: u32,
    ) -> Result<Vec<Id>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let from = &from.0[..];
        let through = &through.0[..];
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            "SELECT rid FROM rids
             WHERE workspace = $1 AND rid >= $2 AND rid <= $3 AND domain = $4
             ORDER BY rid LIMIT $5",
            workspace,
            from,
            through,
            domain,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| id(r.rid)).collect()
    }

    async fn chain_head_devices(&mut self, workspace: Id, domain: Id) -> Result<Vec<Id>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let rows = sqlx::query!(
            "SELECT device FROM chain_heads WHERE workspace = $1 AND domain = $2",
            workspace,
            domain
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| id(r.device)).collect()
    }

    async fn epoch(&mut self, workspace: Id, domain: Id, epoch: u64) -> Result<Option<EpochRow>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let epoch = at_most(epoch);
        let row = sqlx::query!(
            "SELECT epoch, seq, digest, previous, record FROM epochs
             WHERE workspace = $1 AND domain = $2 AND epoch = $3",
            workspace,
            domain,
            epoch
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(EpochRow {
                epoch: uint(r.epoch)?,
                seq: uint(r.seq)?,
                digest: digest(r.digest)?,
                previous: digest(r.previous)?,
                record: r.record,
            })
        })
        .transpose()
    }

    async fn epoch_by_digest(
        &mut self,
        workspace: Id,
        domain: Id,
        epoch_digest: Digest,
    ) -> Result<Option<EpochRow>> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let epoch_digest = &epoch_digest.0[..];
        let row = sqlx::query!(
            "SELECT epoch, seq, digest, previous, record FROM epochs
             WHERE workspace = $1 AND domain = $2 AND digest = $3",
            workspace,
            domain,
            epoch_digest
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(EpochRow {
                epoch: uint(r.epoch)?,
                seq: uint(r.seq)?,
                digest: digest(r.digest)?,
                previous: digest(r.previous)?,
                record: r.record,
            })
        })
        .transpose()
    }

    async fn key_entries(&mut self, workspace: Id, after: u64, limit: u32) -> Result<Vec<KeyRow>> {
        let workspace = &workspace.0[..];
        let after = at_most(after);
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            "SELECT key_seq, record_type, domain, recipient, record FROM key_entries
             WHERE workspace = $1 AND key_seq > $2 ORDER BY key_seq LIMIT $3",
            workspace,
            after,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(KeyRow {
                    key_seq: uint(r.key_seq)?,
                    record_type: byte(r.record_type)?,
                    domain: id(r.domain)?,
                    recipient: r.recipient.map(id).transpose()?,
                    record: r.record,
                })
            })
            .collect()
    }

    async fn key_head(&mut self, workspace: Id) -> Result<u64> {
        let workspace = &workspace.0[..];
        let row = sqlx::query!(
            "SELECT key_seq FROM key_sequences WHERE workspace = $1",
            workspace
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map_or(Ok(0), |r| uint(r.key_seq))
    }

    async fn enrolled_card(&mut self, device: Id) -> Result<Option<(Id, Vec<u8>)>> {
        let device = &device.0[..];
        let row = sqlx::query!("SELECT account, card FROM cards WHERE device = $1", device)
            .fetch_optional(self.c())
            .await
            .map_err(db)?;
        row.map(|r| Ok((id(r.account)?, r.card))).transpose()
    }

    async fn workspaces_recording(&mut self, account: Id) -> Result<Vec<Id>> {
        let account = &account.0[..];
        let rows = sqlx::query!(
            "SELECT workspace FROM recorded_accounts WHERE account = $1 ORDER BY workspace",
            account
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| id(r.workspace)).collect()
    }

    async fn account_email(&mut self, account: Id) -> Result<Option<String>> {
        let account = &account.0[..];
        let row = sqlx::query!(
            "SELECT email FROM account_emails WHERE account = $1",
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        Ok(row.map(|r| r.email))
    }

    async fn invitation_requests(&mut self, account: Id) -> Result<Vec<(Id, u64)>> {
        let account = &account.0[..];
        let rows = sqlx::query!(
            r#"SELECT workspace AS "workspace!", expires_at FROM approval_requests
               WHERE account = $1 AND invitation IS NOT NULL AND workspace IS NOT NULL
               ORDER BY commit_digest"#,
            account
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| Ok((id(r.workspace)?, uint(r.expires_at)?)))
            .collect()
    }

    async fn passkeys(&mut self, account: Id) -> Result<Vec<PasskeyRow>> {
        let bytes = &account.0[..];
        let rows = sqlx::query!(
            "SELECT credential_id, passkey FROM passkeys WHERE account = $1 ORDER BY credential_id",
            bytes
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        Ok(rows
            .into_iter()
            .map(|r| PasskeyRow {
                credential_id: r.credential_id,
                account,
                passkey: r.passkey,
            })
            .collect())
    }

    async fn passkey(&mut self, credential_id: &[u8]) -> Result<Option<PasskeyRow>> {
        let row = sqlx::query!(
            "SELECT credential_id, account, passkey FROM passkeys WHERE credential_id = $1",
            credential_id
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(PasskeyRow {
                credential_id: r.credential_id,
                account: id(r.account)?,
                passkey: r.passkey,
            })
        })
        .transpose()
    }

    async fn web_session(&mut self, token_hash: Digest) -> Result<Option<Id>> {
        let hash = &token_hash.0[..];
        let row = sqlx::query!(
            "SELECT account FROM web_sessions WHERE token_hash = $1",
            hash
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| id(r.account)).transpose()
    }

    async fn run_blob(&mut self, workspace: Id, blob: Id) -> Result<Option<RunBlobRow>> {
        let workspace_bytes = &workspace.0[..];
        let blob_bytes = &blob.0[..];
        let row = sqlx::query!(
            "SELECT lease, account, device, length, digest, upload_offset, complete, delete_after,
                    marked, envelopes
             FROM run_blobs WHERE workspace = $1 AND blob = $2",
            workspace_bytes,
            blob_bytes
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(RunBlobRow {
                workspace,
                blob,
                lease: id(r.lease)?,
                account: id(r.account)?,
                device: id(r.device)?,
                length: uint(r.length)?,
                digest: digest(r.digest)?,
                offset: uint(r.upload_offset)?,
                complete: r.complete,
                delete_after: r.delete_after.map(uint).transpose()?,
                marked: r.marked,
                envelopes: decode_envelopes(&r.envelopes)?,
            })
        })
        .transpose()
    }

    async fn run_blob_segments(&mut self, workspace: Id, blob: Id) -> Result<Vec<Digest>> {
        let workspace_bytes = &workspace.0[..];
        let blob_bytes = &blob.0[..];
        let rows = sqlx::query!(
            "SELECT hash FROM run_blob_segments WHERE workspace = $1 AND blob = $2 ORDER BY idx",
            workspace_bytes,
            blob_bytes
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| digest(r.hash)).collect()
    }

    async fn collectable_run_blobs(
        &mut self,
        now: u64,
        limit: u32,
    ) -> Result<Vec<RunBlobToCollect>> {
        let now = at_most(now);
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            "SELECT workspace, blob FROM run_blobs
             WHERE marked = TRUE OR delete_after <= $1
             ORDER BY marked DESC LIMIT $2",
            now,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(RunBlobToCollect {
                    workspace: id(r.workspace)?,
                    blob: id(r.blob)?,
                })
            })
            .collect()
    }

    async fn browser_state(
        &mut self,
        workspace: Id,
        account: Id,
        orb_key: Id,
    ) -> Result<Option<BrowserStateRow>> {
        let workspace_bytes = &workspace.0[..];
        let account_bytes = &account.0[..];
        let key_bytes = &orb_key.0[..];
        let row = sqlx::query!(
            "SELECT device, length, digest, envelopes, data FROM browser_states
             WHERE workspace = $1 AND account = $2 AND orb_key = $3",
            workspace_bytes,
            account_bytes,
            key_bytes
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(BrowserStateRow {
                workspace,
                account,
                orb_key,
                device: id(r.device)?,
                length: uint(r.length)?,
                digest: digest(r.digest)?,
                envelopes: decode_envelopes(&r.envelopes)?,
                data: r.data,
            })
        })
        .transpose()
    }

    async fn browser_state_account(&mut self, workspace: Id, orb_key: Id) -> Result<Option<Id>> {
        let workspace_bytes = &workspace.0[..];
        let key_bytes = &orb_key.0[..];
        let row = sqlx::query!(
            "SELECT account FROM browser_states WHERE workspace = $1 AND orb_key = $2 LIMIT 1",
            workspace_bytes,
            key_bytes
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| id(r.account)).transpose()
    }

    async fn blob(&mut self, workspace: Id, blob: Id) -> Result<Option<BlobRow>> {
        let workspace = &workspace.0[..];
        let blob_id = &blob.0[..];
        let row = sqlx::query!(
            "SELECT domain, device, length, digest, upload_offset, complete, delete_after, marked,
                    live_listings
             FROM blobs WHERE workspace = $1 AND blob = $2",
            workspace,
            blob_id
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(BlobRow {
                blob,
                domain: id(r.domain)?,
                device: id(r.device)?,
                length: uint(r.length)?,
                digest: digest(r.digest)?,
                offset: uint(r.upload_offset)?,
                complete: r.complete,
                delete_after: r.delete_after.map(uint).transpose()?,
                marked: r.marked,
                live_listings: uint(r.live_listings)?,
            })
        })
        .transpose()
    }

    async fn blob_segments(&mut self, workspace: Id, blob: Id) -> Result<Vec<Digest>> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        let rows = sqlx::query!(
            "SELECT hash FROM blob_segments WHERE workspace = $1 AND blob = $2 ORDER BY idx",
            workspace,
            blob
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| digest(r.hash)).collect()
    }

    async fn blob_listed(&mut self, workspace: Id, blob: Id) -> Result<bool> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        let row = sqlx::query!(
            "SELECT seq FROM blob_listings WHERE workspace = $1 AND blob = $2 LIMIT 1",
            workspace,
            blob
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        Ok(row.is_some())
    }

    async fn blob_listing_seqs(&mut self, workspace: Id, blob: Id) -> Result<Vec<u64>> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        let rows = sqlx::query_scalar!(
            "SELECT seq FROM blob_listings WHERE workspace = $1 AND blob = $2",
            workspace,
            blob
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(uint).collect()
    }

    async fn invitation(&mut self, invitation: Id) -> Result<Option<InvitationRow>> {
        let invitation = &invitation.0[..];
        let row = sqlx::query!(
            "SELECT invitation, token_hash, workspace, role, inviter, accepted_by, expires_at, invite_context FROM invitations WHERE invitation = $1",
            invitation
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            invitation_row(
                r.invitation,
                r.token_hash,
                r.workspace,
                r.role,
                r.inviter,
                r.accepted_by,
                r.expires_at,
                r.invite_context,
            )
        })
        .transpose()
    }

    async fn invitation_ended(&mut self, invitation: Id) -> Result<bool> {
        let invitation = &invitation.0[..];
        let row = sqlx::query!(
            "SELECT expires_at FROM ended_invitations WHERE invitation = $1",
            invitation
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        Ok(row.is_some())
    }

    async fn invitation_by_token(&mut self, token_hash: Digest) -> Result<Option<InvitationRow>> {
        let hash = &token_hash.0[..];
        let row = sqlx::query!(
            "SELECT invitation, token_hash, workspace, role, inviter, accepted_by, expires_at, invite_context FROM invitations WHERE token_hash = $1",
            hash
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            invitation_row(
                r.invitation,
                r.token_hash,
                r.workspace,
                r.role,
                r.inviter,
                r.accepted_by,
                r.expires_at,
                r.invite_context,
            )
        })
        .transpose()
    }

    async fn invitations(&mut self, workspace: Id, now: u64) -> Result<Vec<InvitationRow>> {
        let workspace = &workspace.0[..];
        let now = at_most(now);
        let rows = sqlx::query!(
            "SELECT invitation, token_hash, workspace, role, inviter, accepted_by, expires_at, invite_context FROM invitations WHERE workspace = $1 AND expires_at > $2 ORDER BY invitation",
            workspace,
            now
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                invitation_row(
                    r.invitation,
                    r.token_hash,
                    r.workspace,
                    r.role,
                    r.inviter,
                    r.accepted_by,
                    r.expires_at,
                    r.invite_context,
                )
            })
            .collect()
    }

    async fn workspace_approval_requests(
        &mut self,
        workspace: Id,
    ) -> Result<Vec<ApprovalRequestRow>> {
        let workspace = &workspace.0[..];
        let rows = sqlx::query!(
            "SELECT commit_digest, account, device, card, candidate_head, invitation,
                    invite_proof, workspace, request, expires_at
             FROM approval_requests WHERE workspace = $1 ORDER BY commit_digest",
            workspace
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                request_row(
                    r.commit_digest,
                    r.account,
                    r.device,
                    r.card,
                    r.candidate_head,
                    r.invitation,
                    r.invite_proof,
                    r.workspace,
                    r.request,
                    r.expires_at,
                )
            })
            .collect()
    }

    async fn share(&mut self, token_hash: Digest) -> Result<Option<ShareRow>> {
        let hash = &token_hash.0[..];
        let row = sqlx::query!(
            "SELECT workspace, domain, device, expires_at, share FROM shares WHERE token_hash = $1",
            hash
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(ShareRow {
                token_hash,
                workspace: id(r.workspace)?,
                domain: id(r.domain)?,
                device: id(r.device)?,
                expires_at: uint(r.expires_at)?,
                share: r.share,
            })
        })
        .transpose()
    }

    async fn shares(&mut self, workspace: Id, now: u64) -> Result<Vec<ShareRow>> {
        let workspace_bytes = &workspace.0[..];
        let now = at_most(now);
        let rows = sqlx::query!(
            "SELECT token_hash, domain, device, expires_at FROM shares WHERE workspace = $1 AND expires_at > $2 ORDER BY token_hash",
            workspace_bytes,
            now
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(ShareRow {
                    token_hash: digest(r.token_hash)?,
                    workspace,
                    domain: id(r.domain)?,
                    device: id(r.device)?,
                    expires_at: uint(r.expires_at)?,
                    share: Vec::new(),
                })
            })
            .collect()
    }

    async fn account_plan(&mut self, account: Id) -> Result<Option<AccountPlanRow>> {
        let account = &account.0[..];
        let row = sqlx::query!(
            "SELECT provider, customer, subscription, plan, state, period_end, changed_at,
                    period_start, started_at, amount, currency, billing_interval, canceling,
                    country, region, reminded_for, reminders, reminded_day
             FROM account_plans WHERE account = $1",
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        Ok(match row {
            Some(r) => Some(plan_row!(r)),
            None => None,
        })
    }

    async fn grandfathered_plan(&mut self, account: Id) -> Result<Option<String>> {
        let account = &account.0[..];
        let row = sqlx::query!(
            "SELECT plan FROM grandfathered_plans WHERE account = $1",
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        Ok(row.map(|r| r.plan))
    }

    async fn grandfathering(&mut self) -> Result<Option<(String, u64)>> {
        let row = sqlx::query!("SELECT plan, accounts FROM grandfathering WHERE id = 1")
            .fetch_optional(self.c())
            .await
            .map_err(db)?;
        row.map(|r| Ok((r.plan, uint(r.accounts)?))).transpose()
    }

    async fn any_account(&mut self) -> Result<bool> {
        let row = sqlx::query!(
            r#"SELECT (EXISTS (SELECT 1 FROM accounts) OR EXISTS (SELECT 1 FROM account_emails))
                 AS "any!: bool""#
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        Ok(row.any)
    }

    async fn account_usage(&mut self, account: Id) -> Result<(u64, u64)> {
        let account = &account.0[..];
        let row = sqlx::query!(
            r#"SELECT CAST(
                 COALESCE((SELECT SUM(d.usage_bytes) FROM domains d JOIN workspaces w ON w.workspace = d.workspace
                   WHERE w.owner = $1 AND w.closed = 0 AND d.deleted = FALSE), 0)
                 + COALESCE((SELECT SUM(r.length) FROM run_blobs r JOIN workspaces w ON w.workspace = r.workspace
                   WHERE w.owner = $1 AND w.closed = 0 AND r.marked = FALSE), 0)
                 + COALESCE((SELECT SUM(b.length) FROM browser_states b JOIN workspaces w ON w.workspace = b.workspace
                   WHERE w.owner = $1 AND w.closed = 0), 0)
               AS BIGINT) AS "usage!: i64",
               CAST(COALESCE((SELECT SUM(d.history_bytes) FROM domains d JOIN workspaces w ON w.workspace = d.workspace
                 WHERE w.owner = $1 AND w.closed = 0 AND d.deleted = FALSE), 0) AS BIGINT) AS "history!: i64""#,
            account
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        Ok((uint(row.usage)?, uint(row.history)?))
    }

    async fn owned_workspace_rows(&mut self, account: Id) -> Result<Vec<OwnedWorkspaceRow>> {
        let account = &account.0[..];
        let rows = sqlx::query!(
            "SELECT workspace, ordinal, kept, over_plan_since, over_plan_notices
             FROM workspaces WHERE owner = $1 AND closed = 0
             ORDER BY ordinal, workspace",
            account
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(OwnedWorkspaceRow {
                    workspace: id(r.workspace)?,
                    ordinal: uint(r.ordinal)?,
                    kept: r.kept,
                    over_plan_since: r.over_plan_since.map(uint).transpose()?,
                    notices: byte(r.over_plan_notices)?,
                })
            })
            .collect()
    }

    async fn member_accounts(&mut self, workspace: Id) -> Result<Vec<Id>> {
        let workspace = &workspace.0[..];
        let rows = sqlx::query!(
            "SELECT account FROM members WHERE workspace = $1 ORDER BY account",
            workspace
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| id(r.account)).collect()
    }

    async fn over_plan_workspaces(&mut self, limit: u32) -> Result<Vec<OverPlanRow>> {
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            r#"SELECT workspace, owner, over_plan_since AS "since!", over_plan_notices
               FROM workspaces WHERE over_plan_since IS NOT NULL AND closed = 0
               ORDER BY over_plan_since, workspace LIMIT $1"#,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(OverPlanRow {
                    workspace: id(r.workspace)?,
                    owner: id(r.owner)?,
                    since: uint(r.since)?,
                    notices: byte(r.over_plan_notices)?,
                })
            })
            .collect()
    }

    async fn account_activity(&mut self, account: Id) -> Result<Option<(u64, u8)>> {
        let account = &account.0[..];
        let row = sqlx::query!(
            "SELECT month, warnings FROM account_activity WHERE account = $1",
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| Ok((uint(r.month)?, byte(r.warnings)?)))
            .transpose()
    }

    async fn server_stats(&mut self, current_month: u64) -> Result<ServerStats> {
        let this_month = at_most(current_month);
        let last_month = at_most(current_month.saturating_sub(1));
        let counts = sqlx::query!(
            r#"SELECT
                 (SELECT COUNT(*) FROM accounts) AS "accounts!",
                 (SELECT COUNT(*) FROM workspaces) AS "workspaces!",
                 (SELECT COUNT(*) FROM sessions WHERE removed IS NULL) AS "active_device_sessions!",
                 (SELECT COUNT(DISTINCT account) FROM sessions WHERE removed IS NULL) AS "active_accounts_with_session!",
                 (SELECT COUNT(*) FROM account_activity WHERE month = $1) AS "active_accounts_this_month!",
                 (SELECT COUNT(*) FROM account_activity WHERE month = $2) AS "active_accounts_last_month!""#,
            this_month,
            last_month
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        let rows = sqlx::query!(
            r#"SELECT plan, state, COUNT(*) AS "count!"
               FROM account_plans
               GROUP BY plan, state
               ORDER BY plan, state"#
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        let subscriptions = rows
            .into_iter()
            .map(|r| {
                Ok(PlanStateCount {
                    plan: r.plan,
                    state: SubscriptionState::from_code(byte(r.state)?),
                    count: uint(r.count)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(ServerStats {
            accounts: uint(counts.accounts)?,
            workspaces: uint(counts.workspaces)?,
            active_device_sessions: uint(counts.active_device_sessions)?,
            active_accounts_with_session: uint(counts.active_accounts_with_session)?,
            active_accounts_this_month: uint(counts.active_accounts_this_month)?,
            active_accounts_last_month: uint(counts.active_accounts_last_month)?,
            subscriptions,
        })
    }

    async fn inactive_owners(&mut self, month: u64, limit: u32) -> Result<Vec<Id>> {
        let month = at_most(month);
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            "SELECT a.account FROM account_activity a
             WHERE a.month <= $1
               AND EXISTS (SELECT 1 FROM workspaces w WHERE w.owner = a.account AND w.closed = 0)
             ORDER BY a.month, a.account LIMIT $2",
            month,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| id(r.account)).collect()
    }

    async fn device_name(&mut self, account: Id, device: Id) -> Result<Option<DeviceNameRow>> {
        let account = &account.0[..];
        let device = &device.0[..];
        let row = sqlx::query!(
            "SELECT device, revision, record FROM device_names WHERE account = $1 AND device = $2",
            account,
            device
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(DeviceNameRow {
                device: id(r.device)?,
                revision: uint(r.revision)?,
                record: r.record,
            })
        })
        .transpose()
    }

    async fn device_names(&mut self, account: Id) -> Result<Vec<DeviceNameRow>> {
        let account = &account.0[..];
        let rows = sqlx::query!(
            "SELECT device, revision, record FROM device_names WHERE account = $1 ORDER BY device",
            account
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(DeviceNameRow {
                    device: id(r.device)?,
                    revision: uint(r.revision)?,
                    record: r.record,
                })
            })
            .collect()
    }

    async fn device_name_envelopes(
        &mut self,
        account: Id,
        device: Id,
    ) -> Result<Vec<DeviceNameEnvelopeRow>> {
        let account = &account.0[..];
        let device = &device.0[..];
        let rows = sqlx::query!(
            "SELECT device, recipient, revision, by_owner, envelope
             FROM device_name_envelopes
             WHERE account = $1 AND device = $2
             ORDER BY recipient",
            account,
            device
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(DeviceNameEnvelopeRow {
                    device: id(r.device)?,
                    recipient: id(r.recipient)?,
                    revision: uint(r.revision)?,
                    by_owner: r.by_owner != 0,
                    envelope: r.envelope,
                })
            })
            .collect()
    }

    async fn account_device_name_envelopes(
        &mut self,
        account: Id,
    ) -> Result<Vec<DeviceNameEnvelopeRow>> {
        let account = &account.0[..];
        let rows = sqlx::query!(
            "SELECT device, recipient, revision, by_owner, envelope
             FROM device_name_envelopes
             WHERE account = $1
             ORDER BY device, recipient",
            account
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(DeviceNameEnvelopeRow {
                    device: id(r.device)?,
                    recipient: id(r.recipient)?,
                    revision: uint(r.revision)?,
                    by_owner: r.by_owner != 0,
                    envelope: r.envelope,
                })
            })
            .collect()
    }

    async fn device_name_accounts(&mut self) -> Result<Vec<Id>> {
        let rows = sqlx::query!("SELECT DISTINCT account FROM device_names ORDER BY account")
            .fetch_all(self.c())
            .await
            .map_err(db)?;
        rows.into_iter().map(|r| id(r.account)).collect()
    }

    async fn account_plans_after(
        &mut self,
        after: Option<Id>,
        limit: u32,
    ) -> Result<Vec<(Id, AccountPlanRow)>> {
        let after = after.map(|id| id.0.to_vec()).unwrap_or_default();
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            "SELECT account, provider, customer, subscription, plan, state, period_end, changed_at,
                    period_start, started_at, amount, currency, billing_interval, canceling,
                    country, region, reminded_for, reminders, reminded_day
             FROM account_plans WHERE account > $1 ORDER BY account LIMIT $2",
            after,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        let mut plans = Vec::with_capacity(rows.len());
        for r in rows {
            let account = id(r.account.clone())?;
            plans.push((account, plan_row!(r)));
        }
        Ok(plans)
    }

    async fn latest_order(&mut self, account: Id) -> Result<Option<OrderRow>> {
        let account = &account.0[..];
        let row = sqlx::query!(
            "SELECT subscription, order_id, net, currency, paid_at
             FROM latest_orders WHERE account = $1",
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(OrderRow {
                subscription: r.subscription,
                order_id: r.order_id,
                net: uint(r.net)?,
                currency: r.currency,
                paid_at: uint(r.paid_at)?,
            })
        })
        .transpose()
    }

    async fn latest_consent(&mut self, account: Id) -> Result<Option<ConsentRow>> {
        let account = &account.0[..];
        let row = sqlx::query!(
            "SELECT accepted_at, plan, version, immediate, renewal
             FROM consents WHERE account = $1
             ORDER BY accepted_at DESC, plan LIMIT 1",
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(ConsentRow {
                accepted_at: uint(r.accepted_at)?,
                plan: r.plan,
                version: r.version,
                immediate: r.immediate,
                renewal: r.renewal,
            })
        })
        .transpose()
    }

    async fn price_changes(&mut self) -> Result<Vec<PriceChangeRow>> {
        let rows = sqlx::query!(
            "SELECT change, plan, effective_day, old_en, new_en, old_fr, new_fr
             FROM price_changes ORDER BY change"
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(PriceChangeRow {
                    change: uint(r.change)?,
                    plan: r.plan,
                    effective_day: uint(r.effective_day)?,
                    old_en: r.old_en,
                    new_en: r.new_en,
                    old_fr: r.old_fr,
                    new_fr: r.new_fr,
                })
            })
            .collect()
    }

    async fn price_notices(&mut self, change: u64, account: Id) -> Result<u8> {
        let change = int(change)?;
        let account = &account.0[..];
        let row = sqlx::query!(
            "SELECT notices FROM price_notices WHERE change = $1 AND account = $2",
            change,
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map_or(Ok(0), |r| byte(r.notices))
    }

    async fn refunds_owed(&mut self, limit: u32) -> Result<Vec<RefundOwed>> {
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            r#"SELECT id AS "id!: i64", account, provider, subscription, order_id, amount, revoke
               FROM refunds_owed ORDER BY id LIMIT $1"#,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(RefundOwed {
                    id: uint(r.id)?,
                    account: id(r.account)?,
                    provider: r.provider,
                    subscription: r.subscription,
                    order_id: r.order_id,
                    amount: uint(r.amount)?,
                    revoke: r.revoke,
                })
            })
            .collect()
    }

    async fn billing_mail(&mut self, limit: u32) -> Result<Vec<QueuedMail>> {
        let limit = i64::from(limit);
        let rows = sqlx::query!(
            r#"SELECT id AS "id!: i64", recipient, subject, body
               FROM billing_mail ORDER BY id LIMIT $1"#,
            limit
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok(QueuedMail {
                    id: uint(r.id)?,
                    mail: BillingMail {
                        recipient: r.recipient,
                        subject: r.subject,
                        body: r.body,
                    },
                })
            })
            .collect()
    }

    async fn account_lang(&mut self, account: Id) -> Result<Option<String>> {
        let account = &account.0[..];
        let row = sqlx::query!(
            "SELECT lang FROM account_activity WHERE account = $1",
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        Ok(row.and_then(|r| r.lang))
    }
}

fn kind_code(kind: CeremonyKind) -> i16 {
    i16::from(kind.code())
}

fn ceremony_kind(code: i16) -> Result<CeremonyKind> {
    match code {
        1 => Ok(CeremonyKind::SignUp),
        2 => Ok(CeremonyKind::AddPasskey),
        3 => Ok(CeremonyKind::SignIn),
        _ => Err(Error::internal("unknown ceremony kind")),
    }
}

impl WriteTxn for PgTxn {
    async fn lease_for_update(
        &mut self,
        workspace: Id,
        account: Id,
        lease: Id,
    ) -> Result<Option<LeaseRow>> {
        let workspace_bytes = &workspace.0[..];
        let account_bytes = &account.0[..];
        let lease_bytes = &lease.0[..];
        let row = sqlx::query!(
            "SELECT account, epoch, holder, state, record, written_at, ttl, request
             FROM run_leases WHERE workspace = $1 AND lease = $2 AND account = $3 FOR UPDATE",
            workspace_bytes,
            lease_bytes,
            account_bytes
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            lease_row(
                workspace,
                lease,
                r.account,
                r.epoch,
                r.holder,
                r.state,
                r.record,
                r.written_at,
                r.ttl,
                r.request,
            )
        })
        .transpose()
    }

    async fn lock_account_leases(&mut self, account: Id) -> Result<()> {
        // A transaction-level advisory lock in the one-key form, keyed by
        // the account ID's last 8 bytes. Only a lease's first record takes
        // it, after the lease's row, so it waits on nothing else.
        let key = lease_account_key(&account);
        sqlx::query!(
            r#"SELECT 1 AS "locked!" FROM pg_advisory_xact_lock($1)"#,
            key
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn active_leases(&mut self, account: Id) -> Result<u64> {
        let account = &account.0[..];
        let count = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!" FROM run_leases WHERE account = $1 AND state <> 3"#,
            account
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        uint(count)
    }

    async fn insert_lease(&mut self, row: &LeaseRow) -> Result<bool> {
        let workspace = &row.workspace.0[..];
        let lease = &row.lease.0[..];
        let account = &row.account.0[..];
        let epoch = int(row.epoch)?;
        let holder = row.holder.as_ref().map(|holder| &holder.0[..]);
        let state = i16::from(row.state);
        let record = &row.record[..];
        let written_at = int(row.written_at)?;
        let ttl = i32::try_from(row.ttl).map_err(Error::internal)?;
        let request = row.request.as_deref();
        let inserted = sqlx::query!(
            "INSERT INTO run_leases
             (workspace, lease, account, epoch, holder, state, record, written_at, ttl, request)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             ON CONFLICT (workspace, account, lease) DO NOTHING",
            workspace,
            lease,
            account,
            epoch,
            holder,
            state,
            record,
            written_at,
            ttl,
            request
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        Ok(inserted == 1)
    }

    async fn update_lease(&mut self, row: &LeaseRow) -> Result<()> {
        let workspace = &row.workspace.0[..];
        let lease = &row.lease.0[..];
        let account = &row.account.0[..];
        let epoch = int(row.epoch)?;
        let holder = row.holder.as_ref().map(|holder| &holder.0[..]);
        let state = i16::from(row.state);
        let record = &row.record[..];
        let written_at = int(row.written_at)?;
        let ttl = i32::try_from(row.ttl).map_err(Error::internal)?;
        let request = row.request.as_deref();
        sqlx::query!(
            "UPDATE run_leases SET epoch = $4, holder = $5, state = $6,
             record = $7, written_at = $8, ttl = $9, request = $10
             WHERE workspace = $1 AND lease = $2 AND account = $3",
            workspace,
            lease,
            account,
            epoch,
            holder,
            state,
            record,
            written_at,
            ttl,
            request
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_lease_request(
        &mut self,
        workspace: Id,
        account: Id,
        lease: Id,
        request: &[u8],
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let account = &account.0[..];
        let lease = &lease.0[..];
        sqlx::query!(
            "UPDATE run_leases SET request = $3
             WHERE workspace = $1 AND lease = $2 AND account = $4",
            workspace,
            lease,
            request,
            account
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn add_usage(
        &mut self,
        workspace: Id,
        domain: Id,
        usage: i64,
        history: i64,
    ) -> Result<()> {
        if usage == 0 && history == 0 {
            return Ok(());
        }
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        sqlx::query!(
            "UPDATE domains
             SET usage_bytes = GREATEST(usage_bytes + $3, 0), history_bytes = GREATEST(history_bytes + $4, 0)
             WHERE workspace = $1 AND domain = $2",
            workspace,
            domain,
            usage,
            history
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_retention_floor(&mut self, workspace: Id, domain: Id, floor: u64) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let floor = int(floor)?;
        sqlx::query!(
            "UPDATE domains SET retention_floor = $3 WHERE workspace = $1 AND domain = $2",
            workspace,
            domain,
            floor
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_pruned_floor(&mut self, workspace: Id, domain: Id, floor: u64) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let floor = int(floor)?;
        sqlx::query!(
            "UPDATE domains SET pruned_floor = $3 WHERE workspace = $1 AND domain = $2",
            workspace,
            domain,
            floor
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn mark_domain_deleted(&mut self, workspace: Id, domain: Id) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        sqlx::query!(
            "UPDATE domains SET deleted = TRUE WHERE workspace = $1 AND domain = $2",
            workspace,
            domain
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_log_entry(
        &mut self,
        workspace: Id,
        domain: Id,
        seq: u64,
        record_type: u8,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let seq = int(seq)?;
        if record_type == ENTRY_OPERATION {
            sqlx::query!(
                "DELETE FROM covers WHERE workspace = $1 AND domain = $2 AND by_seq = $3",
                workspace,
                domain,
                seq
            )
            .execute(self.c())
            .await
            .map_err(db)?;
            sqlx::query!(
                "DELETE FROM operations WHERE workspace = $1 AND domain = $2 AND seq = $3",
                workspace,
                domain,
                seq
            )
            .execute(self.c())
            .await
            .map_err(db)?;
        }
        sqlx::query!(
            "DELETE FROM entries WHERE workspace = $1 AND domain = $2 AND seq = $3",
            workspace,
            domain,
            seq
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_rid(&mut self, workspace: Id, rid: Id) -> Result<()> {
        let workspace = &workspace.0[..];
        let rid = &rid.0[..];
        sqlx::query!(
            "DELETE FROM rids WHERE workspace = $1 AND rid = $2",
            workspace,
            rid
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_blob_listing(
        &mut self,
        workspace: Id,
        blob: Id,
        domain: Id,
        seq: u64,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        let domain = &domain.0[..];
        let seq = int(seq)?;
        sqlx::query!(
            "DELETE FROM blob_listings
             WHERE workspace = $1 AND blob = $2 AND domain = $3 AND seq = $4",
            workspace,
            blob,
            domain,
            seq
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_blob_delete_after(
        &mut self,
        workspace: Id,
        blob: Id,
        delete_after: Option<u64>,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        let delete_after = delete_after.map(at_most);
        sqlx::query!(
            "UPDATE blobs SET delete_after = $3 WHERE workspace = $1 AND blob = $2",
            workspace,
            blob,
            delete_after
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn add_blob_live(&mut self, workspace: Id, blob: Id, delta: i64) -> Result<()> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        sqlx::query!(
            "UPDATE blobs SET live_listings = live_listings + $3
             WHERE workspace = $1 AND blob = $2",
            workspace,
            blob,
            delta
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn mark_blob(&mut self, workspace: Id, blob: Id) -> Result<()> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        sqlx::query!(
            "UPDATE blobs SET marked = TRUE WHERE workspace = $1 AND blob = $2",
            workspace,
            blob
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn clear_checkpoint_data(
        &mut self,
        workspace: Id,
        domain: Id,
        floor: u64,
        empty_heads: &[u8],
        limit: u32,
    ) -> Result<u64> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let floor = at_most(floor);
        let limit = i64::from(limit);
        let cleared = sqlx::query!(
            "UPDATE checkpoints SET buckets = NULL, heads = $4
             WHERE workspace = $1 AND domain = $2 AND number IN (
               SELECT number FROM checkpoints
               WHERE workspace = $1 AND domain = $2 AND covered_seq < $3
                 AND buckets IS NOT NULL
               ORDER BY number LIMIT $5
             )",
            workspace,
            domain,
            floor,
            empty_heads,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(cleared.rows_affected())
    }

    async fn set_quota_pressure(&mut self, workspace: Id, above: bool) -> Result<bool> {
        let workspace = &workspace.0[..];
        let done = if above {
            sqlx::query!(
                "UPDATE workspaces
                 SET quota_pressure = TRUE, quota_crossings = quota_crossings + 1
                 WHERE workspace = $1 AND quota_pressure = FALSE",
                workspace
            )
            .execute(self.c())
            .await
        } else {
            sqlx::query!(
                "UPDATE workspaces SET quota_pressure = FALSE
                 WHERE workspace = $1 AND quota_pressure = TRUE",
                workspace
            )
            .execute(self.c())
            .await
        }
        .map_err(db)?;
        Ok(done.rows_affected() > 0)
    }

    async fn reclaim_rows(&mut self, workspace: Id, domain: Id, limit: u32) -> Result<u64> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let limit = i64::from(limit);
        let mut deleted = 0;
        deleted += sqlx::query!(
            "DELETE FROM entries WHERE workspace = $1 AND domain = $2 AND seq IN (
               SELECT seq FROM entries WHERE workspace = $1 AND domain = $2 ORDER BY seq LIMIT $3
             )",
            workspace,
            domain,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM operations WHERE workspace = $1 AND domain = $2 AND seq IN (
               SELECT seq FROM operations WHERE workspace = $1 AND domain = $2
               ORDER BY seq LIMIT $3
             )",
            workspace,
            domain,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM covers WHERE workspace = $1 AND domain = $2 AND by_seq IN (
               SELECT by_seq FROM covers WHERE workspace = $1 AND domain = $2
               ORDER BY by_seq LIMIT $3
             )",
            workspace,
            domain,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM rids WHERE workspace = $1 AND rid IN (
               SELECT rid FROM rids WHERE workspace = $1 AND domain = $2 LIMIT $3
             )",
            workspace,
            domain,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM checkpoints WHERE workspace = $1 AND domain = $2 AND number IN (
               SELECT number FROM checkpoints WHERE workspace = $1 AND domain = $2
               ORDER BY number LIMIT $3
             )",
            workspace,
            domain,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM epochs WHERE workspace = $1 AND domain = $2 AND epoch IN (
               SELECT epoch FROM epochs WHERE workspace = $1 AND domain = $2
               ORDER BY epoch LIMIT $3
             )",
            workspace,
            domain,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM key_entries WHERE workspace = $1 AND key_seq IN (
               SELECT key_seq FROM key_entries WHERE workspace = $1 AND domain = $2 LIMIT $3
             )",
            workspace,
            domain,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM blob_listings WHERE workspace = $1 AND domain = $2 AND seq IN (
               SELECT seq FROM blob_listings WHERE workspace = $1 AND domain = $2
               ORDER BY seq LIMIT $3
             )",
            workspace,
            domain,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM shares WHERE token_hash IN (
               SELECT token_hash FROM shares WHERE workspace = $1 AND domain = $2 LIMIT $3
             )",
            workspace,
            domain,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        // A deleted domain's small tables hold one row per device or
        // account of its readers, at most a few thousand.
        deleted += sqlx::query!(
            "DELETE FROM chain_heads WHERE workspace = $1 AND domain = $2",
            workspace,
            domain
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM history_floors WHERE workspace = $1 AND domain = $2",
            workspace,
            domain
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM rewrap_answers WHERE workspace = $1 AND domain = $2",
            workspace,
            domain
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        deleted += sqlx::query!(
            "DELETE FROM rewrap_requests WHERE workspace = $1 AND domain = $2",
            workspace,
            domain
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        Ok(deleted)
    }

    async fn expire_domain_blobs(
        &mut self,
        workspace: Id,
        domain: Id,
        now: u64,
        limit: u32,
    ) -> Result<u64> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let now = at_most(now);
        let limit = i64::from(limit);
        let changed = sqlx::query!(
            "UPDATE blobs SET delete_after = $3
             WHERE workspace = $1 AND blob IN (
               SELECT blob FROM blobs
               WHERE workspace = $1 AND domain = $2 AND marked = FALSE
                 AND (delete_after IS NULL OR delete_after > $3)
               LIMIT $4
             )",
            workspace,
            domain,
            now,
            limit
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(changed.rows_affected())
    }

    async fn delete_domain_row(&mut self, workspace: Id, domain: Id) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        sqlx::query!(
            "DELETE FROM domains WHERE workspace = $1 AND domain = $2",
            workspace,
            domain
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn lock(&mut self, plan: &LockPlan) -> Result<()> {
        if self.held.as_ref() == Some(plan) {
            return Ok(());
        }
        // The policy lock: a transaction-level advisory lock in the one-key
        // form, so concurrent pushes lock no row and write none.
        if let Some(workspace) = &plan.workspace {
            let key = policy_key(workspace);
            if plan.policy_exclusive {
                sqlx::query!(
                    r#"SELECT 1 AS "locked!" FROM pg_advisory_xact_lock($1)"#,
                    key
                )
                .fetch_one(self.c())
                .await
                .map_err(db)?;
            } else {
                sqlx::query!(
                    r#"SELECT 1 AS "locked!" FROM pg_advisory_xact_lock_shared($1)"#,
                    key
                )
                .fetch_one(self.c())
                .await
                .map_err(db)?;
            }
            let workspace = &workspace.0[..];
            // The key-sequence row, which a creation makes with its first
            // key stream row.
            if plan.key_sequence {
                sqlx::query!(
                    "SELECT key_seq FROM key_sequences WHERE workspace = $1 FOR UPDATE",
                    workspace
                )
                .fetch_optional(self.c())
                .await
                .map_err(db)?;
            }
            // The domains' head rows, one at a time in domain-ID order.
            let mut domains = plan.domains.clone();
            domains.sort();
            domains.dedup();
            for domain in &domains {
                let domain = &domain.0[..];
                sqlx::query!(
                    "SELECT head_seq FROM domains WHERE workspace = $1 AND domain = $2 FOR UPDATE",
                    workspace,
                    domain
                )
                .fetch_optional(self.c())
                .await
                .map_err(db)?;
            }
            // The blobs' rows, in blob-ID order after the head rows. A blob
            // a creation inserts has no row yet; its primary key then
            // serializes two creations under one ID.
            let mut blobs = plan.blobs.clone();
            blobs.sort();
            blobs.dedup();
            for blob in &blobs {
                let blob = &blob.0[..];
                sqlx::query!(
                    "SELECT complete FROM blobs WHERE workspace = $1 AND blob = $2 FOR UPDATE",
                    workspace,
                    blob
                )
                .fetch_optional(self.c())
                .await
                .map_err(db)?;
            }
        }
        self.taken = Some(plan.clone());
        Ok(())
    }

    async fn lock_account(&mut self, account: Id) -> Result<()> {
        // A new account has no row yet; its genesis insert takes the
        // primary key, so a second genesis for it waits and then fails.
        let account = &account.0[..];
        sqlx::query!(
            "SELECT genesis FROM accounts WHERE account = $1 FOR UPDATE",
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn lock_pruning(&mut self, workspace: Id, domain: Id) -> Result<()> {
        let (workspace, domain) = pruning_keys(&workspace, &domain);
        sqlx::query!(
            r#"SELECT 1 AS "locked!" FROM pg_advisory_xact_lock($1::int4, $2::int4)"#,
            workspace,
            domain
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_session(&mut self, token_hash: Digest, session: Session) -> Result<()> {
        let hash = &token_hash.0[..];
        let account = &session.account.0[..];
        let device = &session.device.0[..];
        let recovery = session.recovery.as_ref().map(|r| r.0.to_vec());
        sqlx::query!(
            "INSERT INTO sessions (token_hash, account, device, recovery) VALUES ($1, $2, $3, $4)",
            hash,
            account,
            device,
            recovery
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_account_link(
        &mut self,
        account: Id,
        link: &LinkRow,
        link_digest: Digest,
    ) -> Result<()> {
        let account = &account.0[..];
        let genesis = &link.genesis.0[..];
        let seqno = int(link.seqno)?;
        let link_digest = &link_digest.0[..];
        let bytes = &link.link[..];
        sqlx::query!(
            "INSERT INTO account_links (account, genesis, seqno, digest, link) VALUES ($1, $2, $3, $4, $5)",
            account,
            genesis,
            seqno,
            link_digest,
            bytes
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn start_chain(&mut self, account: Id, genesis: Digest) -> Result<bool> {
        // A racing genesis's uncommitted row holds the key: this insert
        // waits for it, then inserts nothing once it commits.
        let account = &account.0[..];
        let genesis = &genesis.0[..];
        let done = sqlx::query!(
            "INSERT INTO accounts (account, genesis) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            account,
            genesis
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(done.rows_affected() == 1)
    }

    async fn set_current_genesis(&mut self, account: Id, genesis: Digest) -> Result<()> {
        let account = &account.0[..];
        let genesis = &genesis.0[..];
        sqlx::query!(
            "INSERT INTO accounts (account, genesis) VALUES ($1, $2)
             ON CONFLICT (account) DO UPDATE SET genesis = excluded.genesis",
            account,
            genesis
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_workspace(&mut self, workspace: Id, row: &WorkspaceRow) -> Result<()> {
        let workspace = &workspace.0[..];
        let owner = &row.owner.0[..];
        let creation_digest = &row.creation_digest.0[..];
        let creation_response = &row.creation_response[..];
        let policy_revision = int(row.policy_revision)?;
        let policy_head = &row.policy_head.0[..];
        sqlx::query!(
            "INSERT INTO workspaces
               (workspace, owner, creation_digest, creation_response, policy_revision, policy_head)
             VALUES ($1, $2, $3, $4, $5, $6)",
            workspace,
            owner,
            creation_digest,
            creation_response,
            policy_revision,
            policy_head
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn upsert_member(&mut self, workspace: Id, account: Id, role: u8) -> Result<()> {
        let workspace = &workspace.0[..];
        let account = &account.0[..];
        let role = i16::from(role);
        sqlx::query!(
            "INSERT INTO members (workspace, account, role) VALUES ($1, $2, $3)
             ON CONFLICT (workspace, account) DO UPDATE SET role = excluded.role",
            workspace,
            account,
            role
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_history_floor(
        &mut self,
        workspace: Id,
        account: Id,
        domain: Id,
        floor: u64,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let account = &account.0[..];
        let domain = &domain.0[..];
        let floor = int(floor)?;
        sqlx::query!(
            "INSERT INTO history_floors (workspace, account, domain, floor)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (workspace, account, domain) DO UPDATE SET floor = excluded.floor",
            workspace,
            account,
            domain,
            floor
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_member(&mut self, workspace: Id, account: Id) -> Result<()> {
        let workspace = &workspace.0[..];
        let account = &account.0[..];
        sqlx::query!(
            "DELETE FROM members WHERE workspace = $1 AND account = $2",
            workspace,
            account
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_policy_change(
        &mut self,
        workspace: Id,
        revision: u64,
        change_digest: Digest,
        record: &[u8],
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let revision = int(revision)?;
        let change_digest = &change_digest.0[..];
        sqlx::query!(
            "INSERT INTO policy_changes (workspace, revision, digest, record) VALUES ($1, $2, $3, $4)",
            workspace,
            revision,
            change_digest,
            record
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_policy_head(&mut self, workspace: Id, revision: u64, head: Digest) -> Result<()> {
        let workspace = &workspace.0[..];
        let revision = int(revision)?;
        let head = &head.0[..];
        sqlx::query!(
            "UPDATE workspaces SET policy_revision = $2, policy_head = $3 WHERE workspace = $1",
            workspace,
            revision,
            head
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_domain(&mut self, workspace: Id, domain: Id) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let zero = &Digest::ZERO.0[..];
        sqlx::query!(
            "INSERT INTO domains (workspace, domain, head_seq, epoch, epoch_digest, epoch_policy_revision)
             VALUES ($1, $2, 0, 0, $3, 0)",
            workspace,
            domain,
            zero
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn append_entry(
        &mut self,
        workspace: Id,
        domain: Id,
        record_type: u8,
        record: &[u8],
    ) -> Result<u64> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        // The update takes the head row, so the sequence is assigned under
        // it (§15).
        let row = sqlx::query!(
            "UPDATE domains SET head_seq = head_seq + 1 WHERE workspace = $1 AND domain = $2
             RETURNING head_seq",
            workspace,
            domain
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        let seq = row.head_seq;
        let record_type = i16::from(record_type);
        sqlx::query!(
            "INSERT INTO entries (workspace, domain, seq, record_type, record) VALUES ($1, $2, $3, $4, $5)",
            workspace,
            domain,
            seq,
            record_type,
            record
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        uint(seq)
    }

    async fn insert_checkpoint(
        &mut self,
        workspace: Id,
        domain: Id,
        row: &CheckpointRow,
        buckets: &[u8],
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let number = int(row.number)?;
        let checkpoint = &row.digest.0[..];
        let seq = int(row.seq)?;
        let covered_seq = int(row.covered_seq)?;
        let floor = int(row.floor)?;
        let record = &row.record[..];
        let heads = &row.heads[..];
        let log_weight = at_most(row.log_weight);
        sqlx::query!(
            "INSERT INTO checkpoints
               (workspace, domain, number, digest, seq, covered_seq, floor, record, heads, buckets,
                log_weight)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
            workspace,
            domain,
            number,
            checkpoint,
            seq,
            covered_seq,
            floor,
            record,
            heads,
            buckets,
            log_weight
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "UPDATE domains SET checkpoint_seq = $3 WHERE workspace = $1 AND domain = $2",
            workspace,
            domain,
            covered_seq
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_checkpoint_progress(
        &mut self,
        workspace: Id,
        domain: Id,
        progress: &CheckpointProgress,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let entries = at_most(progress.entries);
        let weight = at_most(progress.weight);
        let due = int(progress.due)?;
        let log_weight = at_most(progress.log_weight);
        let crossing_seen = at_most(progress.crossing_seen);
        sqlx::query!(
            "UPDATE domains
             SET entries_since_checkpoint = $3, weight_since_checkpoint = $4, checkpoint_due = $5,
                 log_weight = $6, crossing_seen = $7
             WHERE workspace = $1 AND domain = $2",
            workspace,
            domain,
            entries,
            weight,
            due,
            log_weight,
            crossing_seen
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_operation(
        &mut self,
        workspace: Id,
        domain: Id,
        op: &LiveOp,
        op_class: OpClass,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let seq = int(op.seq)?;
        let device = &op.device.0[..];
        let counter = counter_bytes(op.counter);
        let counter = &counter[..];
        let rid = &op.rid.0[..];
        let op_digest = &op.digest.0[..];
        let class: i16 = class_code(op_class);
        let weight = int(op.weight)?;
        sqlx::query!(
            "INSERT INTO operations
               (workspace, domain, seq, device, counter, rid, digest, is_delete, class, weight)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            workspace,
            domain,
            seq,
            device,
            counter,
            rid,
            op_digest,
            op.delete,
            class,
            weight
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        self.insert_covers(workspace, domain, op, seq).await
    }

    async fn write_operation(
        &mut self,
        workspace: Id,
        domain: Id,
        write: &OperationWrite<'_>,
    ) -> Result<()> {
        let op = write.op;
        let seq = int(op.seq)?;
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let record_type = i16::from(ENTRY_OPERATION);
        let device = &op.device.0[..];
        let position = counter_bytes(op.counter);
        let position = &position[..];
        let rid = &op.rid.0[..];
        let op_digest = &op.digest.0[..];
        let class: i16 = class_code(write.class);
        let weight = int(op.weight)?;
        let entries = at_most(write.progress.entries);
        let checkpoint_weight = at_most(write.progress.weight);
        let due = int(write.progress.due)?;
        let log_weight = at_most(write.progress.log_weight);
        let crossing_seen = at_most(write.progress.crossing_seen);
        let head = &write.chain_head;
        let head_counter = counter_bytes(head.counter);
        let head_counter = &head_counter[..];
        let head_digest = &head.digest.0[..];
        let policy_revision = int(head.policy_revision)?;
        let generation = int(head.generation)?;
        // One statement in place of six: a busy domain's other pushes wait
        // for the head row through every round trip of this one. The update
        // names the sequence before, which the transaction's lock holds.
        let written = sqlx::query!(
            r#"WITH entry AS (
                 INSERT INTO entries (workspace, domain, seq, record_type, record)
                 VALUES ($1, $2, $3, $4, $5)
               ), new_rid AS (
                 INSERT INTO rids (workspace, rid, domain)
                 SELECT $1::bytea, $8::bytea, $2::bytea WHERE $19::boolean
               ), operation AS (
                 INSERT INTO operations
                   (workspace, domain, seq, device, counter, rid, digest, is_delete, class, weight)
                 VALUES ($1, $2, $3, $6, $7, $8, $9, $10, $11, $12)
               ), chain_head AS (
                 INSERT INTO chain_heads
                   (workspace, domain, device, counter, digest, seq, policy_revision, generation)
                 VALUES ($1, $2, $6, $20, $21, $3, $22, $23)
                 ON CONFLICT (workspace, domain, device) DO UPDATE SET
                   counter = excluded.counter, digest = excluded.digest, seq = excluded.seq,
                   policy_revision = excluded.policy_revision, generation = excluded.generation
               )
               UPDATE domains
               SET head_seq = $3, entries_since_checkpoint = $13, weight_since_checkpoint = $14,
                   checkpoint_due = $15, log_weight = $16, crossing_seen = $17,
                   usage_bytes = GREATEST(usage_bytes + $18, 0)
               WHERE workspace = $1 AND domain = $2 AND head_seq = $3 - 1"#,
            workspace,
            domain,
            seq,
            record_type,
            write.record,
            device,
            position,
            rid,
            op_digest,
            op.delete,
            class,
            weight,
            entries,
            checkpoint_weight,
            due,
            log_weight,
            crossing_seen,
            write.usage,
            write.new_rid,
            head_counter,
            head_digest,
            policy_revision,
            generation
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        if written.rows_affected() != 1 {
            return Err(Error::internal("the head row moved under its lock"));
        }
        self.insert_covers(workspace, domain, op, seq).await
    }

    async fn insert_rid(&mut self, workspace: Id, rid: Id, domain: Id) -> Result<()> {
        let workspace = &workspace.0[..];
        let rid = &rid.0[..];
        let domain = &domain.0[..];
        sqlx::query!(
            "INSERT INTO rids (workspace, rid, domain) VALUES ($1, $2, $3)",
            workspace,
            rid,
            domain
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_chain_head(
        &mut self,
        workspace: Id,
        domain: Id,
        device: Id,
        head: &ChainHeadRow,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let device = &device.0[..];
        let counter = counter_bytes(head.counter);
        let counter = &counter[..];
        let head_digest = &head.digest.0[..];
        let seq = int(head.seq)?;
        let policy_revision = int(head.policy_revision)?;
        let generation = int(head.generation)?;
        sqlx::query!(
            "INSERT INTO chain_heads
               (workspace, domain, device, counter, digest, seq, policy_revision, generation)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (workspace, domain, device) DO UPDATE SET
               counter = excluded.counter, digest = excluded.digest, seq = excluded.seq,
               policy_revision = excluded.policy_revision, generation = excluded.generation",
            workspace,
            domain,
            device,
            counter,
            head_digest,
            seq,
            policy_revision,
            generation
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_epoch(
        &mut self,
        workspace: Id,
        domain: Id,
        row: &EpochRow,
        policy_revision: u64,
        bundle: &[u8],
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let epoch = int(row.epoch)?;
        let seq = int(row.seq)?;
        let epoch_digest = &row.digest.0[..];
        let previous = &row.previous.0[..];
        let record = &row.record[..];
        let policy_revision = int(policy_revision)?;
        sqlx::query!(
            "INSERT INTO epochs (workspace, domain, epoch, seq, digest, previous, record, bundle)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            workspace,
            domain,
            epoch,
            seq,
            epoch_digest,
            previous,
            record,
            bundle
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "UPDATE domains SET epoch = $3, epoch_digest = $4, epoch_policy_revision = $5
             WHERE workspace = $1 AND domain = $2",
            workspace,
            domain,
            epoch,
            epoch_digest,
            policy_revision
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn append_key_entry(
        &mut self,
        workspace: Id,
        record_type: u8,
        domain: Id,
        epoch: u64,
        recipient: Option<Id>,
        record: &[u8],
    ) -> Result<u64> {
        let workspace = &workspace.0[..];
        let record_type = i16::from(record_type);
        let domain = &domain.0[..];
        let epoch = int(epoch)?;
        let recipient = recipient.map(|r| r.0.to_vec());
        // The key sequence is assigned under the key-sequence row, which the
        // first key stream row of a workspace creates.
        let row = sqlx::query!(
            "INSERT INTO key_sequences (workspace, key_seq) VALUES ($1, 1)
             ON CONFLICT (workspace) DO UPDATE SET key_seq = key_sequences.key_seq + 1
             RETURNING key_seq",
            workspace
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        let key_seq = row.key_seq;
        sqlx::query!(
            "INSERT INTO key_entries
                 (workspace, key_seq, record_type, domain, epoch, recipient, record)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            workspace,
            key_seq,
            record_type,
            domain,
            epoch,
            recipient,
            record
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        uint(key_seq)
    }

    async fn drop_old_epochs(&mut self, workspace: Id, domain: Id, epoch: u64) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &domain.0[..];
        let epoch = int(epoch)?;
        sqlx::query!(
            "DELETE FROM key_entries
             WHERE workspace = $1 AND domain = $2 AND record_type IN (4, 5) AND epoch < $3",
            workspace,
            domain,
            epoch
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "DELETE FROM rewrap_requests WHERE workspace = $1 AND domain = $2 AND epoch < $3",
            workspace,
            domain,
            epoch
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "DELETE FROM rewrap_answers WHERE workspace = $1 AND domain = $2 AND epoch < $3",
            workspace,
            domain,
            epoch
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_rewrap_request(&mut self, workspace: Id, row: &RewrapRow) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &row.domain.0[..];
        let epoch = int(row.epoch)?;
        let device = &row.device.0[..];
        let key_seq = int(row.key_seq)?;
        sqlx::query!(
            "INSERT INTO rewrap_requests (workspace, domain, epoch, device, key_seq)
             VALUES ($1, $2, $3, $4, $5)",
            workspace,
            domain,
            epoch,
            device,
            key_seq
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_rewrap_answer(
        &mut self,
        workspace: Id,
        request: &RewrapRow,
        wrapper: Id,
        key_seq: u64,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &request.domain.0[..];
        let epoch = int(request.epoch)?;
        let device = &request.device.0[..];
        let wrapper = &wrapper.0[..];
        let key_seq = int(key_seq)?;
        sqlx::query!(
            "INSERT INTO rewrap_answers (workspace, domain, epoch, device, wrapper, key_seq)
             VALUES ($1, $2, $3, $4, $5, $6)",
            workspace,
            domain,
            epoch,
            device,
            wrapper,
            key_seq
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn close_rewrap(&mut self, workspace: Id, request: &RewrapRow) -> Result<()> {
        let workspace = &workspace.0[..];
        let domain = &request.domain.0[..];
        let epoch = int(request.epoch)?;
        let device = &request.device.0[..];
        let key_seq = int(request.key_seq)?;
        sqlx::query!(
            "DELETE FROM rewrap_requests
             WHERE workspace = $1 AND domain = $2 AND epoch = $3 AND device = $4",
            workspace,
            domain,
            epoch,
            device
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "DELETE FROM rewrap_answers
             WHERE workspace = $1 AND domain = $2 AND epoch = $3 AND device = $4",
            workspace,
            domain,
            epoch,
            device
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "DELETE FROM key_entries WHERE workspace = $1 AND key_seq = $2 AND record_type = 5",
            workspace,
            key_seq
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_device_grant(&mut self, row: &DeviceGrantRow) -> Result<()> {
        let code = &row.device_code_hash.0[..];
        let user = &row.user_code_hash.0[..];
        let account = row.account.as_ref().map(|a| a.0.to_vec());
        let interval = int(row.interval)?;
        let next_poll = int(row.next_poll)?;
        let expires_at = int(row.expires_at)?;
        sqlx::query!(
            "INSERT INTO device_grants
                 (device_code_hash, user_code_hash, account, denied, poll_interval, next_poll,
                  expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            code,
            user,
            account,
            row.denied,
            interval,
            next_poll,
            expires_at
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn locked_device_grant(&mut self, code_hash: Digest) -> Result<Option<DeviceGrantRow>> {
        let hash = &code_hash.0[..];
        let row = sqlx::query!(
            "SELECT device_code_hash, user_code_hash, account, denied, poll_interval, next_poll,
                    expires_at
             FROM device_grants WHERE device_code_hash = $1 FOR UPDATE",
            hash
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        if let Some(delay) = self.policy_read_delay {
            tokio::time::sleep(delay).await;
        }
        row.map(|r| {
            grant_row(
                r.device_code_hash,
                r.user_code_hash,
                r.account,
                r.denied,
                r.poll_interval,
                r.next_poll,
                r.expires_at,
            )
        })
        .transpose()
    }

    async fn locked_device_grant_by_user_code(
        &mut self,
        user_code_hash: Digest,
    ) -> Result<Option<DeviceGrantRow>> {
        let hash = &user_code_hash.0[..];
        let row = sqlx::query!(
            "SELECT device_code_hash, user_code_hash, account, denied, poll_interval, next_poll,
                    expires_at
             FROM device_grants WHERE user_code_hash = $1 FOR UPDATE",
            hash
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        if let Some(delay) = self.policy_read_delay {
            tokio::time::sleep(delay).await;
        }
        row.map(|r| {
            grant_row(
                r.device_code_hash,
                r.user_code_hash,
                r.account,
                r.denied,
                r.poll_interval,
                r.next_poll,
                r.expires_at,
            )
        })
        .transpose()
    }

    async fn update_device_grant(&mut self, row: &DeviceGrantRow) -> Result<()> {
        let code = &row.device_code_hash.0[..];
        let account = row.account.as_ref().map(|a| a.0.to_vec());
        let interval = int(row.interval)?;
        let next_poll = int(row.next_poll)?;
        sqlx::query!(
            "UPDATE device_grants SET account = $2, denied = $3, poll_interval = $4, next_poll = $5
             WHERE device_code_hash = $1",
            code,
            account,
            row.denied,
            interval,
            next_poll
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_device_grant(&mut self, code_hash: Digest) -> Result<()> {
        let code = &code_hash.0[..];
        sqlx::query!(
            "DELETE FROM device_grants WHERE device_code_hash = $1",
            code
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn bind_session(&mut self, token_hash: Digest, device: Id) -> Result<()> {
        let hash = &token_hash.0[..];
        let device = &device.0[..];
        sqlx::query!(
            "UPDATE sessions SET device = $2 WHERE token_hash = $1",
            hash,
            device
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn remove_sessions(
        &mut self,
        account: Id,
        devices: &[Id],
        link: RemovedBy,
    ) -> Result<()> {
        let account = &account.0[..];
        let detail = DeviceRemovedDetail {
            genesis: link.genesis,
            seqno: link.seqno,
        }
        .to_bytes();
        for device in devices {
            let device = &device.0[..];
            sqlx::query!(
                "UPDATE sessions SET removed = $3
                 WHERE account = $1 AND device = $2 AND removed IS NULL",
                account,
                device,
                detail
            )
            .execute(self.c())
            .await
            .map_err(db)?;
        }
        Ok(())
    }

    async fn retire_proven_sessions(
        &mut self,
        account: Id,
        cards: &[Id],
        keep: Id,
        link: RemovedBy,
    ) -> Result<()> {
        let account = &account.0[..];
        let keep = &keep.0[..];
        let detail = DeviceRemovedDetail {
            genesis: link.genesis,
            seqno: link.seqno,
        }
        .to_bytes();
        for card in cards {
            let card = &card.0[..];
            sqlx::query!(
                "UPDATE sessions SET removed = $4
                 WHERE account = $1 AND recovery = $2 AND device <> $3 AND removed IS NULL",
                account,
                card,
                keep,
                detail
            )
            .execute(self.c())
            .await
            .map_err(db)?;
        }
        sqlx::query!(
            "UPDATE sessions SET recovery = NULL WHERE account = $1 AND device = $2",
            account,
            keep
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_device_sessions(&mut self, account: Id, device: Id) -> Result<u64> {
        let account = &account.0[..];
        let device = &device.0[..];
        Ok(sqlx::query!(
            "DELETE FROM sessions WHERE account = $1 AND device = $2",
            account,
            device
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected())
    }

    async fn insert_approval_offer(&mut self, row: &OfferRow) -> Result<()> {
        let offer_digest = &row.offer_digest.0[..];
        let commit = &row.commit.0[..];
        let card = &row.candidate_card_digest.0[..];
        let approver = &row.approver.0[..];
        let account = &row.account.0[..];
        let offer = &row.offer[..];
        let nc = row.nc.as_ref().map(|k| k.0.to_vec());
        let expires_at = int(row.expires_at)?;
        sqlx::query!(
            "INSERT INTO approval_offers
                 (offer_digest, commit_digest, candidate_card_digest, approver, account, offer, nc,
                  expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            offer_digest,
            commit,
            card,
            approver,
            account,
            offer,
            nc,
            expires_at
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_reveal(&mut self, offer_digest: Digest, nc: Key) -> Result<()> {
        let offer_digest = &offer_digest.0[..];
        let nc = &nc.0[..];
        sqlx::query!(
            "UPDATE approval_offers SET nc = $2 WHERE offer_digest = $1",
            offer_digest,
            nc
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_profile(&mut self, workspace: Id, revision: u64, record: &[u8]) -> Result<()> {
        let workspace = &workspace.0[..];
        let revision = int(revision)?;
        sqlx::query!(
            "INSERT INTO profiles (workspace, profile_revision, record) VALUES ($1, $2, $3)",
            workspace,
            revision,
            record
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn drop_delete(
        &mut self,
        workspace: Id,
        rid: Id,
        device: Id,
        counter: u64,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let rid = &rid.0[..];
        let device = &device.0[..];
        let counter = counter_bytes(counter);
        let counter = &counter[..];
        sqlx::query!(
            "UPDATE operations SET dropped = TRUE
             WHERE workspace = $1 AND rid = $2 AND device = $3 AND counter = $4",
            workspace,
            rid,
            device,
            counter
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_session_recovery(&mut self, token_hash: Digest, recovery: Id) -> Result<()> {
        let hash = &token_hash.0[..];
        let recovery = &recovery.0[..];
        sqlx::query!(
            "UPDATE sessions SET recovery = $2 WHERE token_hash = $1",
            hash,
            recovery
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_enrolled_card(&mut self, device: Id, account: Id, card: &[u8]) -> Result<bool> {
        let device = &device.0[..];
        let account = &account.0[..];
        let done = sqlx::query!(
            "INSERT INTO cards (device, account, card) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
            device,
            account,
            card
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(done.rows_affected() == 1)
    }

    async fn record_accounts(&mut self, workspace: Id, accounts: &[Id]) -> Result<()> {
        let workspace = &workspace.0[..];
        for account in accounts {
            let account = &account.0[..];
            sqlx::query!(
                "INSERT INTO recorded_accounts (workspace, account) VALUES ($1, $2)
                 ON CONFLICT DO NOTHING",
                workspace,
                account
            )
            .execute(self.c())
            .await
            .map_err(db)?;
        }
        Ok(())
    }

    async fn insert_challenge(
        &mut self,
        challenge_hash: Digest,
        account: Id,
        expires_at: u64,
    ) -> Result<()> {
        let hash = &challenge_hash.0[..];
        let account = &account.0[..];
        let expires_at = int(expires_at)?;
        sqlx::query!(
            "INSERT INTO challenges (challenge_hash, account, expires_at) VALUES ($1, $2, $3)",
            hash,
            account,
            expires_at
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn take_challenge(&mut self, challenge_hash: Digest, account: Id) -> Result<Option<u64>> {
        let hash = &challenge_hash.0[..];
        let account = &account.0[..];
        let row = sqlx::query!(
            "DELETE FROM challenges WHERE challenge_hash = $1 AND account = $2
             RETURNING expires_at",
            hash,
            account
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| uint(r.expires_at)).transpose()
    }

    async fn insert_approval_request(&mut self, row: &ApprovalRequestRow) -> Result<()> {
        let commit = &row.commit.0[..];
        let account = &row.account.0[..];
        let device = &row.device.0[..];
        let card = &row.card[..];
        let candidate_head = row.candidate_head.as_ref().map(|h| h.to_bytes());
        let invitation = row.invitation.as_ref().map(|i| i.0.to_vec());
        let invite_proof = row.invite_proof.as_ref().map(|p| p.0.to_vec());
        let workspace = row.workspace.as_ref().map(|w| w.0.to_vec());
        let request = &row.request[..];
        let expires_at = int(row.expires_at)?;
        sqlx::query!(
            "INSERT INTO approval_requests
                 (commit_digest, account, device, card, candidate_head, invitation, invite_proof,
                  workspace, request, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            commit,
            account,
            device,
            card,
            candidate_head,
            invitation,
            invite_proof,
            workspace,
            request,
            expires_at
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_account(&mut self, account: Id, email: &str) -> Result<()> {
        let account = &account.0[..];
        sqlx::query!(
            "INSERT INTO account_emails (account, email) VALUES ($1, $2)
             ON CONFLICT DO NOTHING",
            account,
            email
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_passkey(&mut self, row: &PasskeyRow) -> Result<bool> {
        let credential_id = &row.credential_id[..];
        let account = &row.account.0[..];
        let passkey = &row.passkey[..];
        let done = sqlx::query!(
            "INSERT INTO passkeys (credential_id, account, passkey) VALUES ($1, $2, $3)
             ON CONFLICT DO NOTHING",
            credential_id,
            account,
            passkey
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(done.rows_affected() == 1)
    }

    async fn update_passkey(&mut self, credential_id: &[u8], passkey: &[u8]) -> Result<()> {
        sqlx::query!(
            "UPDATE passkeys SET passkey = $2 WHERE credential_id = $1",
            credential_id,
            passkey
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_web_session(&mut self, token_hash: Digest, account: Id) -> Result<()> {
        let hash = &token_hash.0[..];
        let account = &account.0[..];
        sqlx::query!(
            "INSERT INTO web_sessions (token_hash, account) VALUES ($1, $2)",
            hash,
            account
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_web_session(&mut self, token_hash: Digest) -> Result<()> {
        let hash = &token_hash.0[..];
        sqlx::query!("DELETE FROM web_sessions WHERE token_hash = $1", hash)
            .execute(self.c())
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn insert_magic_link(
        &mut self,
        token_hash: Digest,
        email: &str,
        expires_at: u64,
    ) -> Result<()> {
        let hash = &token_hash.0[..];
        let expires_at = int(expires_at)?;
        sqlx::query!(
            "INSERT INTO magic_links (token_hash, email, expires_at) VALUES ($1, $2, $3)",
            hash,
            email,
            expires_at
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn take_magic_link(&mut self, token_hash: Digest) -> Result<Option<(String, u64)>> {
        let hash = &token_hash.0[..];
        let row = sqlx::query!(
            "DELETE FROM magic_links WHERE token_hash = $1 RETURNING email, expires_at",
            hash
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| Ok((r.email, uint(r.expires_at)?))).transpose()
    }

    async fn insert_ceremony(&mut self, row: &CeremonyRow) -> Result<()> {
        let ceremony = &row.id.0[..];
        let kind = kind_code(row.kind);
        let account = row.account.as_ref().map(|a| a.0.to_vec());
        let email = row.email.as_deref();
        let state = &row.state[..];
        let expires_at = int(row.expires_at)?;
        sqlx::query!(
            "INSERT INTO ceremonies (id, kind, account, email, state, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
            ceremony,
            kind,
            account,
            email,
            state,
            expires_at
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn take_ceremony(&mut self, ceremony: Id) -> Result<Option<CeremonyRow>> {
        let bytes = &ceremony.0[..];
        let row = sqlx::query!(
            "DELETE FROM ceremonies WHERE id = $1 RETURNING kind, account, email, state, expires_at",
            bytes
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(CeremonyRow {
                id: ceremony,
                kind: ceremony_kind(r.kind)?,
                account: r.account.map(id).transpose()?,
                email: r.email,
                state: r.state,
                expires_at: uint(r.expires_at)?,
            })
        })
        .transpose()
    }

    async fn insert_pending_passkey(
        &mut self,
        token_hash: Digest,
        row: &PendingPasskeyRow,
    ) -> Result<()> {
        let hash = &token_hash.0[..];
        let credential_id = &row.credential_id[..];
        let passkey = &row.passkey[..];
        let expires_at = int(row.expires_at)?;
        sqlx::query!(
            "INSERT INTO pending_passkeys (token_hash, email, credential_id, passkey, expires_at)
             VALUES ($1, $2, $3, $4, $5)",
            hash,
            row.email,
            credential_id,
            passkey,
            expires_at
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn take_pending_passkey(
        &mut self,
        token_hash: Digest,
    ) -> Result<Option<PendingPasskeyRow>> {
        let hash = &token_hash.0[..];
        let row = sqlx::query!(
            "DELETE FROM pending_passkeys WHERE token_hash = $1
             RETURNING email, credential_id, passkey, expires_at",
            hash
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(PendingPasskeyRow {
                email: r.email,
                credential_id: r.credential_id,
                passkey: r.passkey,
                expires_at: uint(r.expires_at)?,
            })
        })
        .transpose()
    }

    async fn delete_expired(&mut self, now: u64) -> Result<u64> {
        let now = at_most(now);
        let mut deleted = 0;
        deleted += sqlx::query!("DELETE FROM reset_codes WHERE expires_at <= $1", now)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        deleted += sqlx::query!("DELETE FROM magic_links WHERE expires_at <= $1", now)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        deleted += sqlx::query!("DELETE FROM pending_passkeys WHERE expires_at <= $1", now)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        deleted += sqlx::query!("DELETE FROM ceremonies WHERE expires_at <= $1", now)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        deleted += sqlx::query!("DELETE FROM challenges WHERE expires_at <= $1", now)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        deleted += sqlx::query!("DELETE FROM approval_requests WHERE expires_at <= $1", now)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        deleted += sqlx::query!("DELETE FROM approval_offers WHERE expires_at <= $1", now)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        deleted += sqlx::query!("DELETE FROM device_grants WHERE expires_at <= $1", now)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        deleted += sqlx::query!("DELETE FROM invitations WHERE expires_at <= $1", now)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        deleted += sqlx::query!("DELETE FROM ended_invitations WHERE expires_at <= $1", now)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        // A closed lease stays a day after its last write (§34).
        let closed_before = now.saturating_sub(at_most(CLOSED_KEPT_FOR));
        deleted += sqlx::query!(
            "DELETE FROM run_leases WHERE state = 3 AND written_at <= $1",
            closed_before
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        Ok(deleted)
    }

    async fn insert_blob(&mut self, workspace: Id, row: &BlobRow) -> Result<()> {
        let workspace = &workspace.0[..];
        let blob = &row.blob.0[..];
        let domain = &row.domain.0[..];
        let device = &row.device.0[..];
        let length = int(row.length)?;
        let digest = &row.digest.0[..];
        let offset = int(row.offset)?;
        let complete = row.complete;
        let delete_after = row.delete_after.map(at_most);
        sqlx::query!(
            "INSERT INTO blobs (workspace, blob, domain, device, length, digest, upload_offset, complete, delete_after) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            workspace,
            blob,
            domain,
            device,
            length,
            digest,
            offset,
            complete,
            delete_after
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn append_blob_segment(
        &mut self,
        workspace: Id,
        blob: Id,
        index: u64,
        hash: Digest,
        offset: u64,
        complete: bool,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        let index = int(index)?;
        let hash = &hash.0[..];
        let offset = int(offset)?;
        sqlx::query!(
            "INSERT INTO blob_segments (workspace, blob, idx, hash) VALUES ($1, $2, $3, $4)",
            workspace,
            blob,
            index,
            hash
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "UPDATE blobs SET upload_offset = $3, complete = $4 WHERE workspace = $1 AND blob = $2",
            workspace,
            blob,
            offset,
            complete
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn reset_blob(
        &mut self,
        workspace: Id,
        blob: Id,
        delete_after: Option<u64>,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        let delete_after = delete_after.map(at_most);
        sqlx::query!(
            "DELETE FROM blob_segments WHERE workspace = $1 AND blob = $2",
            workspace,
            blob
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "UPDATE blobs SET upload_offset = 0, complete = FALSE, delete_after = $3
             WHERE workspace = $1 AND blob = $2",
            workspace,
            blob,
            delete_after
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn put_reset_code(&mut self, account: Id, hash: Digest, expires_at: u64) -> Result<()> {
        let account = &account.0[..];
        let hash = &hash.0[..];
        let expires_at = at_most(expires_at);
        sqlx::query!(
            "INSERT INTO reset_codes (account, code_hash, expires_at) VALUES ($1, $2, $3)
             ON CONFLICT (account) DO UPDATE
             SET code_hash = excluded.code_hash, expires_at = excluded.expires_at",
            account,
            hash,
            expires_at
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn take_reset_code(&mut self, account: Id) -> Result<()> {
        let account = &account.0[..];
        sqlx::query!("DELETE FROM reset_codes WHERE account = $1", account)
            .execute(self.c())
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn close_workspace(&mut self, workspace: Id) -> Result<()> {
        let workspace = &workspace.0[..];
        sqlx::query!(
            "UPDATE workspaces SET closed = 1 WHERE workspace = $1",
            workspace
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!("DELETE FROM members WHERE workspace = $1", workspace)
            .execute(self.c())
            .await
            .map_err(db)?;
        sqlx::query!("DELETE FROM invitations WHERE workspace = $1", workspace)
            .execute(self.c())
            .await
            .map_err(db)?;
        sqlx::query!("DELETE FROM run_leases WHERE workspace = $1", workspace)
            .execute(self.c())
            .await
            .map_err(db)?;
        sqlx::query!("DELETE FROM browser_states WHERE workspace = $1", workspace)
            .execute(self.c())
            .await
            .map_err(db)?;
        sqlx::query!(
            "UPDATE run_blobs SET delete_after = 0 WHERE workspace = $1",
            workspace
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_closed_workspace_rows(&mut self, workspace: Id) -> Result<()> {
        let workspace = &workspace.0[..];
        sqlx::query!("DELETE FROM policy_changes WHERE workspace = $1", workspace)
            .execute(self.c())
            .await
            .map_err(db)?;
        sqlx::query!("DELETE FROM profiles WHERE workspace = $1", workspace)
            .execute(self.c())
            .await
            .map_err(db)?;
        sqlx::query!("DELETE FROM key_entries WHERE workspace = $1", workspace)
            .execute(self.c())
            .await
            .map_err(db)?;
        sqlx::query!("DELETE FROM key_sequences WHERE workspace = $1", workspace)
            .execute(self.c())
            .await
            .map_err(db)?;
        sqlx::query!(
            "DELETE FROM recorded_accounts WHERE workspace = $1",
            workspace
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "DELETE FROM approval_requests WHERE workspace = $1",
            workspace
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn hold_lease(&mut self, instance: Id, until: u64) -> Result<()> {
        let instance = &instance.0[..];
        let until = at_most(until);
        sqlx::query!(
            "INSERT INTO instances (instance, lease_until) VALUES ($1, $2)
             ON CONFLICT (instance) DO UPDATE SET lease_until = excluded.lease_until",
            instance,
            until
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn drop_lease(&mut self, instance: Id) -> Result<()> {
        let instance = &instance.0[..];
        sqlx::query!("DELETE FROM instances WHERE instance = $1", instance)
            .execute(self.c())
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn delete_blob(&mut self, workspace: Id, blob: Id) -> Result<()> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        sqlx::query!(
            "DELETE FROM blob_segments WHERE workspace = $1 AND blob = $2",
            workspace,
            blob
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "DELETE FROM blobs WHERE workspace = $1 AND blob = $2",
            workspace,
            blob
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_run_blob(&mut self, workspace: Id, row: &RunBlobRow) -> Result<bool> {
        let workspace_bytes = &workspace.0[..];
        let blob = &row.blob.0[..];
        let lease = &row.lease.0[..];
        let account = &row.account.0[..];
        let device = &row.device.0[..];
        let length = int(row.length)?;
        let digest = &row.digest.0[..];
        let offset = int(row.offset)?;
        let complete = row.complete;
        let delete_after = row.delete_after.map(at_most);
        let envelopes = encode_envelopes(&row.envelopes);
        let inserted = sqlx::query!(
            "INSERT INTO run_blobs
             (workspace, blob, lease, account, device, length, digest, upload_offset, complete,
              delete_after, marked, envelopes)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, FALSE, $11)
             ON CONFLICT (workspace, blob) DO NOTHING",
            workspace_bytes,
            blob,
            lease,
            account,
            device,
            length,
            digest,
            offset,
            complete,
            delete_after,
            envelopes
        )
        .execute(self.c())
        .await
        .map_err(db)?
        .rows_affected();
        Ok(inserted == 1)
    }

    async fn append_run_blob_segment(
        &mut self,
        workspace: Id,
        blob: Id,
        index: u64,
        hash: Digest,
        offset: u64,
        complete: bool,
        delete_after: Option<u64>,
    ) -> Result<()> {
        let workspace_bytes = &workspace.0[..];
        let blob_bytes = &blob.0[..];
        let index = int(index)?;
        let hash_bytes = &hash.0[..];
        let offset = int(offset)?;
        let delete_after = delete_after.map(at_most);
        sqlx::query!(
            "INSERT INTO run_blob_segments (workspace, blob, idx, hash) VALUES ($1, $2, $3, $4)",
            workspace_bytes,
            blob_bytes,
            index,
            hash_bytes
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "UPDATE run_blobs SET upload_offset = $3, complete = $4,
             delete_after = CASE WHEN $4 THEN $5 ELSE delete_after END
             WHERE workspace = $1 AND blob = $2",
            workspace_bytes,
            blob_bytes,
            offset,
            complete,
            delete_after
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_run_blob(&mut self, workspace: Id, blob: Id) -> Result<()> {
        let workspace_bytes = &workspace.0[..];
        let blob_bytes = &blob.0[..];
        sqlx::query!(
            "DELETE FROM run_blob_segments WHERE workspace = $1 AND blob = $2",
            workspace_bytes,
            blob_bytes
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "DELETE FROM run_blobs WHERE workspace = $1 AND blob = $2",
            workspace_bytes,
            blob_bytes
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn mark_run_blob(&mut self, workspace: Id, blob: Id) -> Result<()> {
        let workspace_bytes = &workspace.0[..];
        let blob_bytes = &blob.0[..];
        sqlx::query!(
            "UPDATE run_blobs SET marked = TRUE WHERE workspace = $1 AND blob = $2",
            workspace_bytes,
            blob_bytes
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_run_blob_delete_after(
        &mut self,
        workspace: Id,
        blob: Id,
        delete_after: Option<u64>,
    ) -> Result<()> {
        let workspace_bytes = &workspace.0[..];
        let blob_bytes = &blob.0[..];
        let delete_after = delete_after.map(at_most);
        sqlx::query!(
            "UPDATE run_blobs SET delete_after = $3 WHERE workspace = $1 AND blob = $2",
            workspace_bytes,
            blob_bytes,
            delete_after
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_lease_run_blobs_expiry(
        &mut self,
        workspace: Id,
        account: Id,
        lease: Id,
        delete_after: u64,
    ) -> Result<()> {
        let workspace_bytes = &workspace.0[..];
        let account_bytes = &account.0[..];
        let lease_bytes = &lease.0[..];
        let delete_after = at_most(delete_after);
        sqlx::query!(
            "UPDATE run_blobs SET delete_after = $4
             WHERE workspace = $1 AND account = $2 AND lease = $3",
            workspace_bytes,
            account_bytes,
            lease_bytes,
            delete_after
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn put_browser_state(&mut self, row: &BrowserStateRow) -> Result<()> {
        let workspace = &row.workspace.0[..];
        let account = &row.account.0[..];
        let orb_key = &row.orb_key.0[..];
        let device = &row.device.0[..];
        let length = int(row.length)?;
        let digest_bytes = &row.digest.0[..];
        let envelopes = encode_envelopes(&row.envelopes);
        let data = &row.data[..];
        sqlx::query!(
            "INSERT INTO browser_states
             (workspace, account, orb_key, device, length, digest, envelopes, data)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (workspace, account, orb_key) DO UPDATE SET
               device = excluded.device, length = excluded.length, digest = excluded.digest,
               envelopes = excluded.envelopes, data = excluded.data",
            workspace,
            account,
            orb_key,
            device,
            length,
            digest_bytes,
            envelopes,
            data
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_blob_listing(
        &mut self,
        workspace: Id,
        blob: Id,
        domain: Id,
        seq: u64,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let blob = &blob.0[..];
        let domain = &domain.0[..];
        let seq = int(seq)?;
        sqlx::query!(
            "INSERT INTO blob_listings (workspace, blob, domain, seq) VALUES ($1, $2, $3, $4)",
            workspace,
            blob,
            domain,
            seq
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_invitation(&mut self, row: &InvitationRow) -> Result<()> {
        let invitation = &row.invitation.0[..];
        let hash = &row.token_hash.0[..];
        let workspace = &row.workspace.0[..];
        let role = i16::from(row.role.code());
        let inviter = &row.inviter.0[..];
        let accepted_by = row.accepted_by.as_ref().map(|a| &a.0[..]);
        let expires_at = int(row.expires_at)?;
        let context = &row.invite_context[..];
        sqlx::query!(
            "INSERT INTO invitations (invitation, token_hash, workspace, role, inviter, accepted_by, expires_at, invite_context) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            invitation,
            hash,
            workspace,
            role,
            inviter,
            accepted_by,
            expires_at,
            context
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn accept_invitation(&mut self, invitation: Id, account: Id) -> Result<()> {
        let invitation = &invitation.0[..];
        let account = &account.0[..];
        sqlx::query!(
            "UPDATE invitations SET accepted_by = $1 WHERE invitation = $2",
            account,
            invitation
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_invitation(&mut self, invitation: Id) -> Result<()> {
        let invitation = &invitation.0[..];
        sqlx::query!(
            "INSERT INTO ended_invitations (invitation, expires_at) SELECT invitation, expires_at FROM invitations WHERE invitation = $1 ON CONFLICT DO NOTHING",
            invitation
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!("DELETE FROM invitations WHERE invitation = $1", invitation)
            .execute(self.c())
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn insert_share(&mut self, row: &ShareRow) -> Result<()> {
        let hash = &row.token_hash.0[..];
        let workspace = &row.workspace.0[..];
        let domain = &row.domain.0[..];
        let device = &row.device.0[..];
        let expires_at = int(row.expires_at)?;
        let share = &row.share[..];
        sqlx::query!(
            "INSERT INTO shares (token_hash, workspace, domain, device, expires_at, share) VALUES ($1, $2, $3, $4, $5, $6)",
            hash,
            workspace,
            domain,
            device,
            expires_at,
            share
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_share(&mut self, token_hash: Digest, share: &[u8]) -> Result<()> {
        let hash = &token_hash.0[..];
        sqlx::query!(
            "UPDATE shares SET share = $1 WHERE token_hash = $2",
            share,
            hash
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_share(&mut self, token_hash: Digest) -> Result<()> {
        let hash = &token_hash.0[..];
        sqlx::query!("DELETE FROM shares WHERE token_hash = $1", hash)
            .execute(self.c())
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn grandfather_accounts(&mut self, plan: &str) -> Result<u64> {
        let done = sqlx::query!(
            "INSERT INTO grandfathered_plans (account, plan)
             SELECT existing.account, $1
             FROM (SELECT account FROM accounts UNION SELECT account FROM account_emails)
                 AS existing
             WHERE TRUE
             ON CONFLICT (account) DO NOTHING",
            plan
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(done.rows_affected())
    }

    async fn record_grandfathering(&mut self, plan: &str, accounts: u64) -> Result<()> {
        let accounts = int(accounts)?;
        sqlx::query!(
            "INSERT INTO grandfathering (id, plan, accounts) VALUES (1, $1, $2)
             ON CONFLICT (id) DO UPDATE SET plan = excluded.plan, accounts = excluded.accounts",
            plan,
            accounts
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn put_account_plan(&mut self, account: Id, row: &AccountPlanRow) -> Result<()> {
        let account = &account.0[..];
        let state = i16::from(row.state.code());
        let period_end = row.period_end.map(int).transpose()?;
        let changed_at = int(row.changed_at)?;
        let period_start = row.period_start.map(int).transpose()?;
        let started_at = row.started_at.map(int).transpose()?;
        let amount = row.amount.map(int).transpose()?;
        let canceling = row.canceling;
        let reminded_for = row.reminded_for.map(int).transpose()?;
        let reminders = i64::from(row.reminders);
        let reminded_day = row.reminded_day.map(int).transpose()?;
        sqlx::query!(
            "INSERT INTO account_plans
               (account, provider, customer, subscription, plan, state, period_end, changed_at,
                period_start, started_at, amount, currency, billing_interval, canceling,
                country, region, reminded_for, reminders, reminded_day)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
             ON CONFLICT (account) DO UPDATE SET
               provider = excluded.provider, customer = excluded.customer,
               subscription = excluded.subscription, plan = excluded.plan,
               state = excluded.state, period_end = excluded.period_end,
               changed_at = excluded.changed_at, period_start = excluded.period_start,
               started_at = excluded.started_at, amount = excluded.amount,
               currency = excluded.currency, billing_interval = excluded.billing_interval,
               canceling = excluded.canceling, country = excluded.country,
               region = excluded.region, reminded_for = excluded.reminded_for,
               reminders = excluded.reminders, reminded_day = excluded.reminded_day",
            account,
            row.provider,
            row.customer,
            row.subscription,
            row.plan,
            state,
            period_end,
            changed_at,
            period_start,
            started_at,
            amount,
            row.currency,
            row.interval,
            canceling,
            row.country,
            row.region,
            reminded_for,
            reminders,
            reminded_day
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_kept(&mut self, workspace: Id, kept: bool) -> Result<()> {
        let workspace = &workspace.0[..];
        sqlx::query!(
            "UPDATE workspaces SET kept = $1 WHERE workspace = $2",
            kept,
            workspace
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn set_over_plan(
        &mut self,
        workspace: Id,
        since: Option<u64>,
        notices: u8,
    ) -> Result<()> {
        let workspace = &workspace.0[..];
        let since = since.map(int).transpose()?;
        let notices = i64::from(notices);
        sqlx::query!(
            "UPDATE workspaces SET over_plan_since = $1, over_plan_notices = $2 WHERE workspace = $3",
            since,
            notices,
            workspace
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn note_activity(&mut self, account: Id, month: u64) -> Result<bool> {
        let account = &account.0[..];
        let month = int(month)?;
        let done = sqlx::query!(
            "INSERT INTO account_activity (account, month, warnings) VALUES ($1, $2, 0)
             ON CONFLICT (account) DO UPDATE SET month = excluded.month, warnings = 0
             WHERE account_activity.month < excluded.month",
            account,
            month
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(done.rows_affected() > 0)
    }

    async fn set_inactivity_warnings(&mut self, account: Id, warnings: u8) -> Result<()> {
        let account = &account.0[..];
        let warnings = i64::from(warnings);
        sqlx::query!(
            "UPDATE account_activity SET warnings = $1 WHERE account = $2",
            warnings,
            account
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_billing_event(
        &mut self,
        provider: &str,
        event: &str,
        day: u64,
    ) -> Result<bool> {
        let day = int(day)?;
        let done = sqlx::query!(
            "INSERT INTO billing_events (provider, event, day) VALUES ($1, $2, $3)
             ON CONFLICT (provider, event) DO NOTHING",
            provider,
            event,
            day
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(done.rows_affected() > 0)
    }

    async fn delete_billing_events_before(&mut self, day: u64) -> Result<u64> {
        let day = at_most(day);
        let done = sqlx::query!("DELETE FROM billing_events WHERE day < $1", day)
            .execute(self.c())
            .await
            .map_err(db)?;
        Ok(done.rows_affected())
    }

    async fn set_plan_reminders(
        &mut self,
        account: Id,
        reminded_for: Option<u64>,
        reminders: u8,
        reminded_day: Option<u64>,
    ) -> Result<()> {
        let account = &account.0[..];
        let reminded_for = reminded_for.map(int).transpose()?;
        let reminders = i64::from(reminders);
        let reminded_day = reminded_day.map(int).transpose()?;
        sqlx::query!(
            "UPDATE account_plans SET reminded_for = $1, reminders = $2, reminded_day = $3
             WHERE account = $4",
            reminded_for,
            reminders,
            reminded_day,
            account
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn put_latest_order(&mut self, account: Id, row: &OrderRow) -> Result<()> {
        let account = &account.0[..];
        let net = int(row.net)?;
        let paid_at = int(row.paid_at)?;
        sqlx::query!(
            "INSERT INTO latest_orders (account, subscription, order_id, net, currency, paid_at)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (account) DO UPDATE SET
               subscription = excluded.subscription, order_id = excluded.order_id,
               net = excluded.net, currency = excluded.currency, paid_at = excluded.paid_at",
            account,
            row.subscription,
            row.order_id,
            net,
            row.currency,
            paid_at
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_consent(&mut self, account: Id, row: &ConsentRow) -> Result<()> {
        let account = &account.0[..];
        let accepted_at = int(row.accepted_at)?;
        let immediate = row.immediate;
        let renewal = row.renewal;
        sqlx::query!(
            "INSERT INTO consents (account, accepted_at, plan, version, immediate, renewal)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (account, accepted_at, plan) DO NOTHING",
            account,
            accepted_at,
            row.plan,
            row.version,
            immediate,
            renewal
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_consents_before(&mut self, time: u64) -> Result<u64> {
        let time = at_most(time);
        let done = sqlx::query!("DELETE FROM consents WHERE accepted_at < $1", time)
            .execute(self.c())
            .await
            .map_err(db)?;
        Ok(done.rows_affected())
    }

    async fn insert_price_change(&mut self, row: &PriceChangeRow) -> Result<u64> {
        let effective_day = int(row.effective_day)?;
        let change = sqlx::query_scalar!(
            r#"INSERT INTO price_changes (plan, effective_day, old_en, new_en, old_fr, new_fr)
               VALUES ($1, $2, $3, $4, $5, $6) RETURNING change AS "change!: i64""#,
            row.plan,
            effective_day,
            row.old_en,
            row.new_en,
            row.old_fr,
            row.new_fr
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        uint(change)
    }

    async fn set_price_notices(&mut self, change: u64, account: Id, notices: u8) -> Result<()> {
        let change = int(change)?;
        let account = &account.0[..];
        let notices = i64::from(notices);
        sqlx::query!(
            "INSERT INTO price_notices (change, account, notices) VALUES ($1, $2, $3)
             ON CONFLICT (change, account) DO UPDATE SET notices = excluded.notices",
            change,
            account,
            notices
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_refund_owed(&mut self, row: &RefundOwed) -> Result<u64> {
        let account = &row.account.0[..];
        let amount = int(row.amount)?;
        let revoke = row.revoke;
        let id = sqlx::query_scalar!(
            r#"INSERT INTO refunds_owed (account, provider, subscription, order_id, amount, revoke)
               VALUES ($1, $2, $3, $4, $5, $6) RETURNING id AS "id!: i64""#,
            account,
            row.provider,
            row.subscription,
            row.order_id,
            amount,
            revoke
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?;
        uint(id)
    }

    async fn set_refund_owed(&mut self, id: u64, amount: u64, revoke: bool) -> Result<()> {
        let id = int(id)?;
        let amount = int(amount)?;
        sqlx::query!(
            "UPDATE refunds_owed SET amount = $1, revoke = $2 WHERE id = $3",
            amount,
            revoke,
            id
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_refund_owed(&mut self, id: u64) -> Result<()> {
        let id = int(id)?;
        sqlx::query!("DELETE FROM refunds_owed WHERE id = $1", id)
            .execute(self.c())
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn queue_billing_mail(&mut self, mail: &BillingMail) -> Result<()> {
        sqlx::query!(
            "INSERT INTO billing_mail (recipient, subject, body) VALUES ($1, $2, $3)",
            mail.recipient,
            mail.subject,
            mail.body
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_billing_mail(&mut self, id: u64) -> Result<()> {
        let id = int(id)?;
        sqlx::query!("DELETE FROM billing_mail WHERE id = $1", id)
            .execute(self.c())
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn set_account_lang(&mut self, account: Id, lang: &str) -> Result<()> {
        let account = &account.0[..];
        sqlx::query!(
            "UPDATE account_activity SET lang = $1 WHERE account = $2",
            lang,
            account
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_account(&mut self, account: Id) -> Result<DeletedAccount> {
        let account_bytes = &account.0[..];
        let email = sqlx::query!(
            "SELECT email FROM account_emails WHERE account = $1",
            account_bytes
        )
        .fetch_optional(self.c())
        .await
        .map_err(db)?
        .map(|row| row.email);

        let devices: Vec<Id> =
            sqlx::query!("SELECT device FROM cards WHERE account = $1", account_bytes)
                .fetch_all(self.c())
                .await
                .map_err(db)?
                .into_iter()
                .map(|row| id(row.device))
                .collect::<Result<Vec<_>>>()?;

        let owned_workspaces: Vec<Id> = sqlx::query!(
            "SELECT workspace FROM workspaces WHERE owner = $1 ORDER BY workspace",
            account_bytes
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?
        .into_iter()
        .map(|row| id(row.workspace))
        .collect::<Result<Vec<_>>>()?;

        let mut deleted = DeletedAccount {
            workspaces: owned_workspaces.clone(),
            ..DeletedAccount::default()
        };

        for workspace in &owned_workspaces {
            let ws = &workspace.0[..];
            for row in sqlx::query!(
                "SELECT blob, idx, hash FROM blob_segments WHERE workspace = $1 ORDER BY blob, idx",
                ws
            )
            .fetch_all(self.c())
            .await
            .map_err(db)?
            {
                deleted.blob_segments.push((
                    *workspace,
                    id(row.blob)?,
                    uint(row.idx)?,
                    digest(row.hash)?,
                ));
            }
            for row in sqlx::query!(
                "SELECT blob, idx, hash FROM run_blob_segments WHERE workspace = $1 ORDER BY blob, idx",
                ws
            )
            .fetch_all(self.c())
            .await
            .map_err(db)?
            {
                deleted
                    .run_blob_segments
                    .push((*workspace, id(row.blob)?, uint(row.idx)?, digest(row.hash)?));
            }
            sqlx::query!(
                "DELETE FROM ended_invitations
                 WHERE invitation IN (SELECT invitation FROM invitations WHERE workspace = $1)",
                ws
            )
            .execute(self.c())
            .await
            .map_err(db)?;
            sqlx::query!(
                "DELETE FROM approval_offers
                 WHERE commit_digest IN (SELECT commit_digest FROM approval_requests WHERE workspace = $1)",
                ws
            )
            .execute(self.c())
            .await
            .map_err(db)?;
            for sql in [
                "DELETE FROM approval_requests WHERE workspace = $1",
                "DELETE FROM blob_listings WHERE workspace = $1",
                "DELETE FROM blob_segments WHERE workspace = $1",
                "DELETE FROM blobs WHERE workspace = $1",
                "DELETE FROM browser_states WHERE workspace = $1",
                "DELETE FROM chain_heads WHERE workspace = $1",
                "DELETE FROM checkpoints WHERE workspace = $1",
                "DELETE FROM covers WHERE workspace = $1",
                "DELETE FROM domains WHERE workspace = $1",
                "DELETE FROM entries WHERE workspace = $1",
                "DELETE FROM epochs WHERE workspace = $1",
                "DELETE FROM history_floors WHERE workspace = $1",
                "DELETE FROM invitations WHERE workspace = $1",
                "DELETE FROM key_entries WHERE workspace = $1",
                "DELETE FROM key_sequences WHERE workspace = $1",
                "DELETE FROM members WHERE workspace = $1",
                "DELETE FROM operations WHERE workspace = $1",
                "DELETE FROM policy_changes WHERE workspace = $1",
                "DELETE FROM profiles WHERE workspace = $1",
                "DELETE FROM recorded_accounts WHERE workspace = $1",
                "DELETE FROM rewrap_answers WHERE workspace = $1",
                "DELETE FROM rewrap_requests WHERE workspace = $1",
                "DELETE FROM rids WHERE workspace = $1",
                "DELETE FROM run_blob_segments WHERE workspace = $1",
                "DELETE FROM run_blobs WHERE workspace = $1",
                "DELETE FROM run_leases WHERE workspace = $1",
                "DELETE FROM shares WHERE workspace = $1",
                "DELETE FROM workspaces WHERE workspace = $1",
            ] {
                sqlx::query(sql)
                    .bind(ws)
                    .execute(self.c())
                    .await
                    .map_err(db)?;
            }
        }

        for row in sqlx::query!(
            "SELECT s.workspace, s.blob, s.idx, s.hash
             FROM run_blob_segments AS s
             JOIN run_blobs AS b ON b.workspace = s.workspace AND b.blob = s.blob
             WHERE b.account = $1
             ORDER BY s.workspace, s.blob, s.idx",
            account_bytes
        )
        .fetch_all(self.c())
        .await
        .map_err(db)?
        {
            deleted.run_blob_segments.push((
                id(row.workspace)?,
                id(row.blob)?,
                uint(row.idx)?,
                digest(row.hash)?,
            ));
        }
        sqlx::query!(
            "DELETE FROM run_blob_segments
             WHERE EXISTS (
                 SELECT 1 FROM run_blobs AS b
                 WHERE b.workspace = run_blob_segments.workspace
                   AND b.blob = run_blob_segments.blob
                   AND b.account = $1
             )",
            account_bytes
        )
        .execute(self.c())
        .await
        .map_err(db)?;

        for device in &devices {
            let d = &device.0[..];
            sqlx::query!(
                "DELETE FROM rewrap_answers WHERE device = $1 OR wrapper = $1",
                d
            )
            .execute(self.c())
            .await
            .map_err(db)?;
            sqlx::query!("DELETE FROM rewrap_requests WHERE device = $1", d)
                .execute(self.c())
                .await
                .map_err(db)?;
        }

        sqlx::query!(
            "DELETE FROM approval_offers
             WHERE account = $1
                OR commit_digest IN (SELECT commit_digest FROM approval_requests WHERE account = $1)",
            account_bytes
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        for sql in [
            "DELETE FROM run_blobs WHERE account = $1",
            "DELETE FROM run_leases WHERE account = $1",
            "DELETE FROM browser_states WHERE account = $1",
            "DELETE FROM history_floors WHERE account = $1",
            "DELETE FROM members WHERE account = $1",
            "DELETE FROM invitations WHERE inviter = $1 OR accepted_by = $1",
            "DELETE FROM approval_requests WHERE account = $1",
            "DELETE FROM sessions WHERE account = $1",
            "DELETE FROM web_sessions WHERE account = $1",
            "DELETE FROM device_grants WHERE account = $1",
            "DELETE FROM challenges WHERE account = $1",
            "DELETE FROM reset_codes WHERE account = $1",
            "DELETE FROM passkeys WHERE account = $1",
            "DELETE FROM device_name_envelopes WHERE account = $1",
            "DELETE FROM device_names WHERE account = $1",
            "DELETE FROM cards WHERE account = $1",
            "DELETE FROM account_plans WHERE account = $1",
            "DELETE FROM latest_orders WHERE account = $1",
            "DELETE FROM consents WHERE account = $1",
            "DELETE FROM grandfathered_plans WHERE account = $1",
            "DELETE FROM account_activity WHERE account = $1",
            "DELETE FROM price_notices WHERE account = $1",
            "DELETE FROM account_emails WHERE account = $1",
            "DELETE FROM accounts WHERE account = $1",
        ] {
            sqlx::query(sql)
                .bind(account_bytes)
                .execute(self.c())
                .await
                .map_err(db)?;
        }

        if let Some(email) = email.as_deref() {
            sqlx::query!(
                "DELETE FROM magic_links WHERE LOWER(email) = LOWER($1)",
                email
            )
            .execute(self.c())
            .await
            .map_err(db)?;
            sqlx::query!(
                "DELETE FROM pending_passkeys WHERE LOWER(email) = LOWER($1)",
                email
            )
            .execute(self.c())
            .await
            .map_err(db)?;
            sqlx::query!(
                "DELETE FROM ceremonies WHERE account = $1 OR LOWER(email) = LOWER($2)",
                account_bytes,
                email
            )
            .execute(self.c())
            .await
            .map_err(db)?;
            sqlx::query!(
                "DELETE FROM billing_mail WHERE LOWER(recipient) = LOWER($1)",
                email
            )
            .execute(self.c())
            .await
            .map_err(db)?;
        } else {
            sqlx::query!("DELETE FROM ceremonies WHERE account = $1", account_bytes)
                .execute(self.c())
                .await
                .map_err(db)?;
        }

        let referenced = sqlx::query!(
            r#"SELECT EXISTS (SELECT 1 FROM recorded_accounts WHERE account = $1) AS "kept!: bool""#,
            account_bytes
        )
        .fetch_one(self.c())
        .await
        .map_err(db)?
        .kept;
        if !referenced {
            sqlx::query!(
                "DELETE FROM account_links WHERE account = $1",
                account_bytes
            )
            .execute(self.c())
            .await
            .map_err(db)?;
        }

        Ok(deleted)
    }

    async fn replace_device_name(
        &mut self,
        account: Id,
        row: &DeviceNameRow,
        envelopes: &[DeviceNameEnvelopeRow],
    ) -> Result<()> {
        let account = &account.0[..];
        let device = &row.device.0[..];
        let revision = int(row.revision)?;
        let record = &row.record[..];
        sqlx::query!(
            "INSERT INTO device_names (account, device, revision, record)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (account, device) DO UPDATE SET
                 revision = EXCLUDED.revision,
                 record = EXCLUDED.record",
            account,
            device,
            revision,
            record
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        sqlx::query!(
            "DELETE FROM device_name_envelopes WHERE account = $1 AND device = $2",
            account,
            device
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        for env in envelopes {
            let recipient = &env.recipient.0[..];
            let env_rev = int(env.revision)?;
            let by_owner = i16::from(env.by_owner);
            let bytes = &env.envelope[..];
            sqlx::query!(
                "INSERT INTO device_name_envelopes
                     (account, device, recipient, revision, by_owner, envelope)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                account,
                device,
                recipient,
                env_rev,
                by_owner,
                bytes
            )
            .execute(self.c())
            .await
            .map_err(db)?;
        }
        Ok(())
    }

    async fn upsert_device_name_envelope(
        &mut self,
        account: Id,
        row: &DeviceNameEnvelopeRow,
    ) -> Result<()> {
        let account = &account.0[..];
        let device = &row.device.0[..];
        let recipient = &row.recipient.0[..];
        let revision = int(row.revision)?;
        let by_owner = i16::from(row.by_owner);
        let envelope = &row.envelope[..];
        sqlx::query!(
            "INSERT INTO device_name_envelopes
                 (account, device, recipient, revision, by_owner, envelope)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (account, device, recipient) DO UPDATE SET
                 revision = EXCLUDED.revision,
                 by_owner = EXCLUDED.by_owner,
                 envelope = EXCLUDED.envelope
             WHERE device_name_envelopes.by_owner = 0 AND EXCLUDED.by_owner = 1",
            account,
            device,
            recipient,
            revision,
            by_owner,
            envelope
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete_device_names(&mut self, account: Id, devices: &[Id]) -> Result<u64> {
        let account = &account.0[..];
        let mut deleted = 0;
        for device in devices {
            let d = &device.0[..];
            deleted += sqlx::query!(
                "DELETE FROM device_names WHERE account = $1 AND device = $2",
                account,
                d
            )
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
            sqlx::query!(
                "DELETE FROM device_name_envelopes WHERE account = $1 AND (device = $2 OR recipient = $2)",
                account,
                d
            )
            .execute(self.c())
            .await
            .map_err(db)?;
        }
        Ok(deleted)
    }

    async fn delete_account_device_names(&mut self, account: Id) -> Result<u64> {
        let account = &account.0[..];
        sqlx::query!(
            "DELETE FROM device_name_envelopes WHERE account = $1",
            account
        )
        .execute(self.c())
        .await
        .map_err(db)?;
        let deleted = sqlx::query!("DELETE FROM device_names WHERE account = $1", account)
            .execute(self.c())
            .await
            .map_err(db)?
            .rows_affected();
        Ok(deleted)
    }
}
