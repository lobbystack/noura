//! Verified policy chains, rebuilt from the stored changes and the account
//! chains they record, and kept per workspace while their head stays the
//! stored one.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use hashlink::LruCache;

use sync_protocol::account::AccountChain;
use sync_protocol::codec::{Decode, Encode};
use sync_protocol::policy::{AccountChains, PolicyChain, Snapshot};
use sync_protocol::records::{AccountHead, AccountLink, HPKE_PUBLIC_LEN, PolicyChange, Signed};
use sync_protocol::types::{Digest, Id};

use crate::{Error, ReadTxn, Result, WorkspaceRow, WriteTxn};

/// The most chains each cache keeps; the least recently used one goes
/// first, so a server with many accounts and workspaces keeps the busy
/// ones and verifies the others again when they come back.
pub(crate) const CACHED_CHAINS: usize = 1_024;

/// The default memory budget of the policy cache, by the estimate of each
/// chain's size that the cache keeps.
pub const POLICY_CACHE_BYTES: u64 = 256 * 1024 * 1024;

/// Verified chains by their account or workspace ID: at most
/// [`CACHED_CHAINS`] of them, whose weights add up to at most the budget.
struct Bounded<T>(Arc<Mutex<Entries<T>>>);

struct Entries<T> {
    chains: LruCache<Id, (Arc<T>, u64)>,
    /// The weights of the cached chains, added up.
    total: u64,
    budget: u64,
}

impl<T> Clone for Bounded<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Default for Bounded<T> {
    fn default() -> Self {
        Self::with_budget(u64::MAX)
    }
}

impl<T> Bounded<T> {
    fn with_budget(budget: u64) -> Self {
        Self(Arc::new(Mutex::new(Entries {
            chains: LruCache::new_unbounded(),
            total: 0,
            budget,
        })))
    }

    /// The chain cached for `id` when `current` accepts it; one it refuses
    /// stays until a newer one replaces it.
    fn get(&self, id: &Id, current: impl FnOnce(&T) -> bool) -> Option<Arc<T>> {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        entries
            .chains
            .get(id)
            .map(|(chain, _)| chain)
            .filter(|chain| current(chain))
            .cloned()
    }

    /// Keeps `chain`, which weighs `weight`, in place of `id`'s previous
    /// one, and drops the least recently used chains until the cache holds
    /// at most [`CACHED_CHAINS`] within the budget. A chain heavier than
    /// the whole budget isn't kept.
    fn put(&self, id: Id, chain: Arc<T>, weight: u64) {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, previous)) = entries.chains.remove(&id) {
            entries.total -= previous;
        }
        if weight > entries.budget {
            return;
        }
        while entries.chains.len() >= CACHED_CHAINS || entries.total > entries.budget - weight {
            let Some((_, (_, evicted))) = entries.chains.remove_lru() else {
                break;
            };
            entries.total -= evicted;
        }
        entries.chains.insert(id, (chain, weight));
        entries.total += weight;
    }

    fn remove(&self, id: &Id) {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, weight)) = entries.chains.remove(id) {
            entries.total -= weight;
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .chains
            .len()
    }

    #[cfg(test)]
    fn total(&self) -> u64 {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).total
    }
}

/// The verified policy chain of each workspace, keyed by its head. A chain
/// whose head differs from the stored one is verified again, so a stale
/// entry never serves a check.
#[derive(Clone)]
pub struct PolicyCache {
    chains: Bounded<PolicyChain>,
}

impl Default for PolicyCache {
    fn default() -> Self {
        Self::with_budget(POLICY_CACHE_BYTES)
    }
}

impl PolicyCache {
    /// A cache whose chains take at most about `budget` bytes together.
    pub fn with_budget(budget: u64) -> Self {
        Self {
            chains: Bounded::with_budget(budget),
        }
    }

    fn get(&self, workspace: &Id, revision: u64, digest: &Digest) -> Option<Arc<PolicyChain>> {
        self.chains
            .get(workspace, |chain| chain.head() == (revision, *digest))
    }

    pub(crate) fn put(&self, chain: Arc<PolicyChain>) {
        let weight = policy_chain_bytes(&chain);
        self.chains.put(chain.workspace(), chain, weight);
    }

    pub(crate) fn remove(&self, workspace: &Id) {
        self.chains.remove(workspace);
    }
}

/// About how many bytes a verified chain holds: each change, and the
/// snapshot after it, which copies every member, device and domain. Each
/// device's card carries its 1,216-byte X-Wing key into every snapshot, so
/// the devices dominate.
pub(crate) fn policy_chain_bytes(chain: &PolicyChain) -> u64 {
    let (head, _) = chain.head();
    (1..=head)
        .map(|revision| {
            let change = chain.change(revision).map_or(0, |c| c.to_bytes().len());
            let snapshot = chain.at(revision).map_or(0, snapshot_bytes);
            (CHANGE + change + snapshot) as u64
        })
        .sum()
}

// Each estimate counts a value with its share of its map's node, which
// holds up to 11 entries and runs about two thirds full.
/// A change's record and its place in the chain, besides its encoding.
const CHANGE: usize = 64;
/// A snapshot and its empty maps.
const SNAPSHOT: usize = 256;
/// A member with its recorded head.
const MEMBER: usize = 176;
/// A device with its card, besides the X-Wing key.
const DEVICE: usize = 192;
/// A set entry or a map entry of an ID and a small value.
const ENTRY: usize = 40;
/// An ID with an account head, or with an account and a genesis.
const HEAD_ENTRY: usize = 160;
/// A domain with its empty access map.
const DOMAIN: usize = 256;

fn snapshot_bytes(s: &Snapshot) -> usize {
    let domains: usize = s
        .domains
        .values()
        .map(|d| DOMAIN + d.access.len() * ENTRY)
        .sum();
    let readers: usize = s
        .new_readers
        .values()
        .map(|r| ENTRY + r.len() * ENTRY)
        .sum();
    SNAPSHOT
        + s.members.len() * MEMBER
        + s.devices.len() * (DEVICE + HPKE_PUBLIC_LEN)
        + (s.former.len() + s.card_chains.len() + s.own_heads.len()) * HEAD_ENTRY
        + (s.used_domains.len() + s.card_indices.len() + s.gone.len() + s.rotations.len()) * ENTRY
        + domains
        + readers
}

/// Stores a policy change of `workspace` and records the accounts whose
/// heads it records, which the chain read route serves to the workspace's
/// devices (§7). Every path that commits a policy change goes through
/// here: workspace creation now, and the policy pushes of tickets 47 and
/// 50 once they land.
pub(crate) async fn store_change(
    txn: &mut impl WriteTxn,
    workspace: Id,
    change: &Signed<PolicyChange>,
) -> Result<()> {
    txn.insert_policy_change(
        workspace,
        change.body.revision,
        change.digest(),
        &change.to_bytes(),
    )
    .await?;
    let recorded: Vec<Id> = change.body.heads.iter().map(|h| h.account).collect();
    txn.record_accounts(workspace, &recorded).await
}

/// A workspace's row and its verified policy chain at the head the
/// transaction sees, or `None` for a workspace the store doesn't hold.
pub(crate) async fn load(
    txn: &mut impl ReadTxn,
    cache: &PolicyCache,
    workspace: Id,
) -> Result<Option<(WorkspaceRow, Arc<PolicyChain>)>> {
    let Some(row) = txn.workspace(workspace).await? else {
        return Ok(None);
    };
    if let Some(chain) = cache.get(&workspace, row.policy_revision, &row.policy_head) {
        return Ok(Some((row, chain)));
    }
    let changes = txn
        .policy_changes(workspace, 0)
        .await?
        .iter()
        .map(|bytes| Signed::<PolicyChange>::from_bytes(bytes).map_err(Error::internal))
        .collect::<Result<Vec<_>>>()?;
    let accounts: BTreeSet<Id> = changes
        .iter()
        .flat_map(|change| change.body.heads.iter().map(|head| head.account))
        .collect();
    let chains = account_chains(txn, accounts).await?;
    let chain = PolicyChain::verify(&changes, &chains).map_err(Error::internal)?;
    if chain.head() != (row.policy_revision, row.policy_head) {
        return Err(Error::internal("the stored policy head isn't the chain's"));
    }
    let chain = Arc::new(chain);
    cache.put(chain.clone());
    Ok(Some((row, chain)))
}

/// Every stored chain of each account, verified.
pub(crate) async fn account_chains(
    txn: &mut impl ReadTxn,
    accounts: impl IntoIterator<Item = Id>,
) -> Result<AccountChains> {
    let mut chains = AccountChains::new();
    for account in accounts {
        for chain in chains_of(txn, account).await?.into_values() {
            chains.insert(chain);
        }
    }
    Ok(chains)
}

/// Every stored chain of `account`, verified, keyed by genesis digest.
pub(crate) async fn chains_of(
    txn: &mut impl ReadTxn,
    account: Id,
) -> Result<BTreeMap<Digest, AccountChain>> {
    let mut grouped: BTreeMap<Digest, Vec<Signed<AccountLink>>> = BTreeMap::new();
    for row in txn.account_links(account).await? {
        let link = Signed::<AccountLink>::from_bytes(&row.link).map_err(Error::internal)?;
        grouped.entry(row.genesis).or_default().push(link);
    }
    grouped
        .into_iter()
        .map(|(genesis, links)| {
            AccountChain::verify(&links, &BTreeSet::new())
                .map(|chain| (genesis, chain))
                .map_err(Error::internal)
        })
        .collect()
}

/// Each account's verified current chain, keyed by the head the store
/// holds. Links only append and each names its predecessor's digest, so a
/// chain whose genesis, head seqno and head digest match the stored ones is
/// the stored chain; any other head is verified again.
#[derive(Clone, Default)]
pub(crate) struct ChainCache {
    chains: Bounded<AccountChain>,
}

impl ChainCache {
    fn get(&self, head: &AccountHead) -> Option<Arc<AccountChain>> {
        self.chains.get(&head.account, |chain| {
            chain.genesis() == head.genesis
                && chain.head_seqno() == head.seqno
                && chain.head_digest() == head.head
        })
    }

    fn put(&self, chain: Arc<AccountChain>) {
        self.chains.put(chain.account(), chain, 0);
    }

    pub(crate) fn remove(&self, account: &Id) {
        self.chains.remove(account);
    }
}

/// The account's current chain, verified, from `cache` while the stored
/// head is the cached chain's.
pub(crate) async fn cached_current_chain(
    txn: &mut impl ReadTxn,
    cache: &ChainCache,
    account: Id,
) -> Result<Option<Arc<AccountChain>>> {
    let Some(head) = txn.current_head(account).await? else {
        return Ok(None);
    };
    if let Some(chain) = cache.get(&head) {
        return Ok(Some(chain));
    }
    let Some(chain) = current_chain(txn, account).await? else {
        return Ok(None);
    };
    let chain = Arc::new(chain);
    if chain.head() == head {
        cache.put(chain.clone());
    }
    Ok(Some(chain))
}

/// The account's current chain, verified.
pub(crate) async fn current_chain(
    txn: &mut impl ReadTxn,
    account: Id,
) -> Result<Option<AccountChain>> {
    let Some(genesis) = txn.current_genesis(account).await? else {
        return Ok(None);
    };
    Ok(chains_of(txn, account).await?.remove(&genesis))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sync_protocol::types::Id;

    use super::{Bounded, CACHED_CHAINS};

    fn id(n: usize) -> Id {
        let mut bytes = [0; 16];
        bytes[..8].copy_from_slice(&(n as u64).to_be_bytes());
        Id(bytes)
    }

    #[test]
    fn the_caches_keep_the_most_recently_used_chains() {
        let cache = Bounded::<usize>::default();
        let limit = CACHED_CHAINS;
        for n in 0..limit {
            cache.put(id(n), Arc::new(n), 0);
        }
        // Reading the first chain makes the second the oldest.
        assert!(cache.get(&id(0), |_| true).is_some());
        for n in limit..limit * 3 {
            cache.put(id(n), Arc::new(n), 0);
            assert!(cache.len() <= limit);
        }
        assert_eq!(cache.len(), limit);
        assert!(cache.get(&id(1), |_| true).is_none());
        assert!(cache.get(&id(limit * 3 - 1), |_| true).is_some());
        // A chain that is no longer current serves no check.
        assert!(cache.get(&id(limit * 3 - 1), |n| *n == 0).is_none());
    }

    #[test]
    fn the_caches_drop_the_least_recently_used_chains_past_the_budget() {
        let cache = Bounded::<usize>::with_budget(100);
        for n in 0..4 {
            cache.put(id(n), Arc::new(n), 25);
        }
        assert_eq!((cache.len(), cache.total()), (4, 100));
        // Reading the first chain makes the second the oldest; a chain of
        // 40 bytes then pushes out the second and third.
        assert!(cache.get(&id(0), |_| true).is_some());
        cache.put(id(4), Arc::new(4), 40);
        assert_eq!((cache.len(), cache.total()), (3, 90));
        assert!(cache.get(&id(1), |_| true).is_none());
        assert!(cache.get(&id(2), |_| true).is_none());
        for n in [0, 3, 4] {
            assert!(cache.get(&id(n), |_| true).is_some());
        }
        // A newer chain of the same workspace replaces its weight.
        cache.put(id(4), Arc::new(5), 10);
        assert_eq!((cache.len(), cache.total()), (3, 60));
        assert_eq!(cache.get(&id(4), |_| true).as_deref(), Some(&5));
    }

    #[test]
    fn a_chain_heavier_than_the_budget_is_not_kept() {
        let cache = Bounded::<usize>::with_budget(100);
        cache.put(id(0), Arc::new(0), 60);
        cache.put(id(1), Arc::new(1), 101);
        assert!(cache.get(&id(1), |_| true).is_none());
        assert_eq!((cache.len(), cache.total()), (1, 60));
        // Nor does it leave its workspace's older chain behind.
        cache.put(id(0), Arc::new(2), 101);
        assert_eq!((cache.len(), cache.total()), (0, 0));
    }
}
