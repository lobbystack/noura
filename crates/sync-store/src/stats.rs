//! Aggregate, non-identifying counts for operator inspection
//! (`docs/workspace-format/sync-v2.md` §29).

use serde::Serialize;

use crate::{Backend, ReadTxn, Result, Store, SubscriptionState};

/// Aggregate count of stored subscriptions for one plan and state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlanStateCount {
    /// The plan ID the subscription maps to.
    pub plan: String,
    /// Where the subscription stands.
    pub state: SubscriptionState,
    /// How many accounts hold this plan and state.
    pub count: u64,
}

/// Aggregate server counts read from the database without any account,
/// workspace, device or email identifiers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ServerStats {
    /// Rows in `accounts`.
    pub accounts: u64,
    /// Rows in `workspaces`.
    pub workspaces: u64,
    /// Rows in `sessions` that no link removed.
    pub active_device_sessions: u64,
    /// Distinct accounts holding at least one unremoved session.
    pub active_accounts_with_session: u64,
    /// Rows in `account_activity` matching the requested month.
    pub active_accounts_this_month: u64,
    /// Rows in `account_activity` matching the month before.
    pub active_accounts_last_month: u64,
    /// Stored subscriptions grouped by plan and state, ordered by plan then state code.
    pub subscriptions: Vec<PlanStateCount>,
}

impl<B: Backend> Store<B> {
    /// Reads aggregate counts for `current_month`, counted from January of
    /// year 0 as in `account_activity`. Returns no email, account ID,
    /// workspace ID or device ID.
    pub async fn server_stats(&self, current_month: u64) -> Result<ServerStats> {
        read_txn!(self, |txn| txn.server_stats(current_month).await).await
    }
}
