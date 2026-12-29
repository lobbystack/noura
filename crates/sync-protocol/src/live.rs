//! Live sets (§13, "Supersession and live operations").
//!
//! The server and the client compute the same live set for each `rid` from
//! cleartext fields: an operation is live unless another operation on the
//! same `rid` covers it, and a lone delete that a rising checkpoint `floor`
//! passes leaves the live set for good (§17).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::records::{Cover, MAX_COVERS, OpClass, Operation, Ref, Signed};
use crate::types::{Digest, Id};

/// The most live patches a `rid` holds on the server (§27).
pub const MAX_LIVE_PATCHES: usize = 2_048;
/// The most ciphertext bytes of live patches a `rid` holds.
pub const MAX_LIVE_PATCH_BYTES: u64 = 8 * 1024 * 1024;
/// The most live state operations a `rid` holds.
pub const MAX_LIVE_STATES: usize = 64;

/// The cleartext fields of an operation that the live set needs.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LiveOp {
    /// The object.
    pub rid: Id,
    /// The signing device.
    pub device: Id,
    /// Its chain counter.
    pub counter: u64,
    /// The log sequence.
    pub seq: u64,
    /// The operation's digest.
    pub digest: Digest,
    /// The delete flag.
    pub delete: bool,
    /// Its covers.
    pub covers: Vec<Cover>,
    /// Its ciphertext length, plus any new blobs it lists, for the patch
    /// byte limit.
    pub weight: u64,
}

impl LiveOp {
    /// The live-set fields of an operation at sequence `seq`.
    pub fn from_operation(op: &Signed<Operation>, seq: u64) -> Self {
        Self {
            rid: op.body.rid,
            device: op.body.device,
            counter: op.body.counter,
            seq,
            digest: op.digest(),
            delete: op.body.delete,
            covers: op.body.supersedes.to_vec(),
            weight: op.body.ciphertext.len() as u64,
        }
    }

    /// The operation's `ref`.
    pub fn as_ref(&self) -> Ref {
        Ref {
            device: self.device,
            counter: self.counter,
            seq: self.seq,
            op_digest: self.digest,
        }
    }

    fn covered_by(&self, cover: &Cover) -> bool {
        self.device == cover.device && self.counter <= cover.counter
    }
}

/// One `rid`'s part of a live set, which a client's journal may keep
/// apart from the rest (§15).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RidState {
    /// Every operation on the `rid` the store retains, in log order, with
    /// the class the server gave it.
    ops: Vec<(LiveOp, OpClass)>,
    /// Lone deletes a floor dropped, by device and counter.
    dropped: BTreeSet<(Id, u64)>,
}

impl RidState {
    /// Every operation the set retains on the `rid`, in log order, with its
    /// class.
    pub fn ops(&self) -> &[(LiveOp, OpClass)] {
        &self.ops
    }

    /// The lone deletes a floor dropped, by device and counter.
    pub fn dropped(&self) -> &BTreeSet<(Id, u64)> {
        &self.dropped
    }

    /// Adds the operations a journal saved after the first `held`. Returns
    /// false, adding none, when the set doesn't hold that many.
    pub fn extend(&mut self, held: usize, ops: Vec<(LiveOp, OpClass)>) -> bool {
        let fits = self.ops.len() == held;
        if fits {
            self.ops.extend(ops);
        }
        fits
    }

    /// The operations live at sequence `at`: those at or below it that no
    /// operation at or below it covers, less dropped lone deletes.
    fn live_at(&self, at: u64) -> Vec<(&LiveOp, OpClass)> {
        let visible = || self.ops.iter().filter(move |(o, _)| o.seq <= at);
        // The highest counter any of them covers, by device. A note keeps
        // every operation of its history, so comparing each with each other
        // would take ever longer as people write.
        let mut covered: BTreeMap<Id, u64> = BTreeMap::new();
        for cover in visible().flat_map(|(o, _)| &o.covers) {
            let highest = covered.entry(cover.device).or_insert(cover.counter);
            *highest = cover.counter.max(*highest);
        }
        visible()
            .filter(|(o, _)| !self.dropped.contains(&(o.device, o.counter)))
            .filter(|(o, _)| {
                covered
                    .get(&o.device)
                    .is_none_or(|highest| o.counter > *highest)
            })
            .map(|(o, c)| (o, *c))
            .collect()
    }
}

/// Why the server refuses an operation on its live set (§13).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, thiserror::Error, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveError {
    /// A cover names no existing operation on this `rid` with exactly that
    /// device and counter.
    #[error("supersedes_unknown")]
    SupersedesUnknown,
    /// A state operation leaves its own device's earlier state operation
    /// on the `rid` live.
    #[error("supersedes_incomplete")]
    SupersedesIncomplete,
    /// The `rid` would hold too many live patches.
    #[error("snapshot_required")]
    SnapshotRequired,
    /// The `rid` would hold too many live state operations.
    #[error("conflict_limit")]
    ConflictLimit,
}

impl LiveError {
    /// The server error code.
    pub fn server_code(&self) -> &'static str {
        match self {
            LiveError::SupersedesUnknown => "supersedes_unknown",
            LiveError::SupersedesIncomplete => "supersedes_incomplete",
            LiveError::SnapshotRequired => "snapshot_required",
            LiveError::ConflictLimit => "conflict_limit",
        }
    }
}

/// The live sets of one domain. It serializes, so a client's journal can
/// keep it (§15).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LiveSet {
    rids: BTreeMap<Id, RidState>,
}

impl LiveSet {
    /// An empty domain.
    pub fn new() -> Self {
        Self::default()
    }

    /// Each `rid`'s part, for a journal that saves them one by one.
    pub fn entries(&self) -> &BTreeMap<Id, RidState> {
        &self.rids
    }

    /// Takes every `rid`'s part out, leaving the set empty.
    pub fn take_entries(&mut self) -> BTreeMap<Id, RidState> {
        std::mem::take(&mut self.rids)
    }

    /// Puts back the parts [`LiveSet::take_entries`] took.
    pub fn set_entries(&mut self, rids: BTreeMap<Id, RidState>) {
        self.rids = rids;
    }

    /// The class the server gives `op`: a patch when its `supersedes` is
    /// empty and its `rid` already holds an operation, else a state
    /// operation.
    pub fn class_of(&self, op: &LiveOp) -> OpClass {
        class_of(op, self.rids.contains_key(&op.rid))
    }

    /// The server's checks of §13 that the live set decides.
    pub fn check(&self, op: &LiveOp) -> Result<OpClass, LiveError> {
        let state = self.rids.get(&op.rid);
        let names_op = |device: &Id, counter: u64| {
            state.is_some_and(|s| {
                s.ops
                    .iter()
                    .any(|(o, _)| o.device == *device && o.counter == counter)
            })
        };
        let unknown_cover = op.covers.iter().any(|c| !names_op(&c.device, c.counter));
        let live: Vec<(LiveOp, OpClass)> = self
            .live(&op.rid)
            .into_iter()
            .map(|(o, c)| (o.clone(), c))
            .collect();
        let covered = state.is_some_and(|s| {
            s.ops
                .iter()
                .any(|(other, _)| other.covers.iter().any(|c| op.covered_by(c)))
        });
        judge(op, state.is_some(), unknown_cover, covered, &live)
    }

    /// Takes an accepted operation, classing it as the server does.
    pub fn apply(&mut self, op: LiveOp) -> OpClass {
        let class = self.class_of(&op);
        self.insert(op, class);
        class
    }

    fn insert(&mut self, op: LiveOp, class: OpClass) {
        self.rids.entry(op.rid).or_default().ops.push((op, class));
    }

    /// Takes out the operation on `rid` whose digest is `digest`, as a
    /// client does when a later attempt at its chain position replaces it
    /// (§14, Verifier rule 1). Returns whether it held one.
    pub fn remove(&mut self, rid: &Id, digest: &Digest) -> bool {
        let Some(state) = self.rids.get_mut(rid) else {
            return false;
        };
        let before = state.ops.len();
        state.ops.retain(|(op, _)| op.digest != *digest);
        before != state.ops.len()
    }

    /// Forgets `rid` and everything the set holds of it, as a device does
    /// when a bootstrap replaces its live operations (§18).
    pub fn forget(&mut self, rid: &Id) {
        self.rids.remove(rid);
    }

    /// Every `rid` the set holds.
    pub fn rids(&self) -> impl Iterator<Item = &Id> {
        self.rids.keys()
    }

    /// Takes out the operation whose digest is `digest`, on whichever
    /// `rid` holds it, as a client does when a settled fork reverts a
    /// record (§14). Returns that `rid`.
    pub fn remove_digest(&mut self, digest: &Digest) -> Option<Id> {
        let rid = self
            .rids
            .iter()
            .find(|(_, state)| state.ops.iter().any(|(op, _)| op.digest == *digest))
            .map(|(rid, _)| *rid)?;
        self.remove(&rid, digest);
        // A `rid` left without operations is unknown again, so the next
        // operation on it classes as its first (§13).
        if self
            .rids
            .get(&rid)
            .is_some_and(|s| s.ops.is_empty() && s.dropped.is_empty())
        {
            self.rids.remove(&rid);
        }
        Some(rid)
    }

    /// The operations live on `rid`, with their classes, in log order.
    pub fn live(&self, rid: &Id) -> Vec<(&LiveOp, OpClass)> {
        self.live_at(rid, u64::MAX)
    }

    /// The operations live on `rid` at sequence `at`: those at or below it
    /// that no operation at or below it covers, less dropped lone deletes.
    pub fn live_at(&self, rid: &Id, at: u64) -> Vec<(&LiveOp, OpClass)> {
        self.rids
            .get(rid)
            .map_or_else(Vec::new, |state| state.live_at(at))
    }

    /// Every `rid` with at least one live operation at `at`, with its live
    /// refs sorted by device and counter: the manifest's leaves.
    pub fn leaves_at(&self, at: u64) -> BTreeMap<Id, Vec<Ref>> {
        self.rids
            .keys()
            .filter_map(|rid| {
                let mut refs: Vec<Ref> = self
                    .live_at(rid, at)
                    .iter()
                    .map(|(o, _)| o.as_ref())
                    .collect();
                if refs.is_empty() {
                    return None;
                }
                refs.sort_by_key(|r| (r.device, r.counter));
                Some((*rid, refs))
            })
            .collect()
    }

    /// Applies a checkpoint's rising floor (§17): each delete whose
    /// sequence lies in (`previous_floor`, `floor`] and that is its `rid`'s
    /// only live operation at `covered_seq` leaves the live set for good.
    /// Returns the dropped deletes.
    pub fn apply_floor(
        &mut self,
        previous_floor: u64,
        floor: u64,
        covered_seq: u64,
    ) -> Vec<(Id, Ref)> {
        let dropped: Vec<(Id, Ref)> = self
            .rids
            .keys()
            .filter_map(|rid| match self.live_at(rid, covered_seq).as_slice() {
                [(op, _)] if op.delete && op.seq > previous_floor && op.seq <= floor => {
                    Some((*rid, op.as_ref()))
                }
                _ => None,
            })
            .collect();
        for (rid, r) in &dropped {
            if let Some(state) = self.rids.get_mut(rid) {
                state.dropped.insert((r.device, r.counter));
            }
        }
        dropped
    }
}

/// The class the server gives `op` (§13): a patch when its `supersedes` is
/// empty and its `rid` already exists, else a state operation.
pub fn class_of(op: &LiveOp, rid_exists: bool) -> OpClass {
    if op.covers.is_empty() && rid_exists {
        OpClass::Patch
    } else {
        OpClass::State
    }
}

/// The server's checks of §13 that the live set decides, from what a store
/// reads about the operation's `rid`: whether it holds any operation,
/// whether a cover names no operation on it with exactly that device and
/// counter, whether an operation already on it covers the new one, and the
/// operations live on it with their classes. Only the live operations'
/// device, counter, class and weight count, so a store may leave their
/// covers out. Returns the class the server gives the operation.
pub fn judge(
    op: &LiveOp,
    rid_exists: bool,
    unknown_cover: bool,
    covered: bool,
    live: &[(LiveOp, OpClass)],
) -> Result<OpClass, LiveError> {
    let class = class_of(op, rid_exists);
    if unknown_cover {
        return Err(LiveError::SupersedesUnknown);
    }
    let mut after: Vec<(&LiveOp, OpClass)> = live
        .iter()
        .filter(|(o, _)| !op.covers.iter().any(|c| o.covered_by(c)))
        .map(|(o, c)| (o, *c))
        .collect();
    if !covered {
        after.push((op, class));
    }
    if class == OpClass::State {
        let own_states = after
            .iter()
            .filter(|(o, c)| *c == OpClass::State && o.device == op.device)
            .count();
        if own_states > 1 {
            return Err(LiveError::SupersedesIncomplete);
        }
    }
    let patches: Vec<_> = after.iter().filter(|(_, c)| *c == OpClass::Patch).collect();
    if patches.len() > MAX_LIVE_PATCHES
        || patches.iter().map(|(o, _)| o.weight).sum::<u64>() > MAX_LIVE_PATCH_BYTES
    {
        return Err(LiveError::SnapshotRequired);
    }
    if after.iter().filter(|(_, c)| *c == OpClass::State).count() > MAX_LIVE_STATES {
        return Err(LiveError::ConflictLimit);
    }
    Ok(class)
}

/// The covers of a state operation that covers `chosen`, the live
/// operations the writer's view includes, together with its own device's
/// live operations. Each device's cover names its highest chosen counter
/// below any live operation of that device the writer leaves live, so the
/// other branches of a conflict stay live. Past 256 devices it keeps the 256
/// with the most live operations on the `rid`, its own among them.
pub fn covers_for(live: &[&LiveOp], chosen: &BTreeSet<(Id, u64)>, own_device: Id) -> Vec<Cover> {
    let mut by_device: BTreeMap<Id, (Option<u64>, Option<u64>, usize)> = BTreeMap::new();
    for op in live {
        let entry = by_device.entry(op.device).or_insert((None, None, 0));
        entry.2 += 1;
        if chosen.contains(&(op.device, op.counter)) || op.device == own_device {
            entry.0 = Some(entry.0.map_or(op.counter, |c: u64| c.max(op.counter)));
        } else {
            entry.1 = Some(entry.1.map_or(op.counter, |c: u64| c.min(op.counter)));
        }
    }
    let mut covers: Vec<(usize, Cover)> = by_device
        .into_iter()
        .filter_map(|(device, (highest, lowest_kept, count))| {
            let counter = match (highest, lowest_kept) {
                (Some(h), Some(k)) if h >= k => k.checked_sub(1).filter(|c| *c > 0)?,
                (Some(h), _) => h,
                (None, _) => return None,
            };
            Some((count, Cover { device, counter }))
        })
        .collect();
    if covers.len() > MAX_COVERS {
        covers.sort_by(|(a_count, a), (b_count, b)| {
            let a_own = a.device == own_device;
            let b_own = b.device == own_device;
            b_own
                .cmp(&a_own)
                .then(b_count.cmp(a_count))
                .then(a.device.cmp(&b.device))
        });
        covers.truncate(MAX_COVERS);
    }
    let mut covers: Vec<Cover> = covers.into_iter().map(|(_, c)| c).collect();
    covers.sort_by_key(|c| c.device);
    covers
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(device: u8, counter: u64, seq: u64, covers: Vec<Cover>) -> LiveOp {
        LiveOp {
            rid: Id([1; 16]),
            device: Id([device; 16]),
            counter,
            seq,
            digest: Digest::ZERO,
            delete: false,
            covers,
            weight: 1,
        }
    }

    /// The rule as §13 says it: every operation against every other.
    fn by_the_rule(state: &RidState, at: u64) -> Vec<u64> {
        let visible = || state.ops.iter().filter(move |(o, _)| o.seq <= at);
        visible()
            .filter(|(o, _)| !state.dropped.contains(&(o.device, o.counter)))
            .filter(|(o, _)| {
                !visible().any(|(other, _)| other.covers.iter().any(|c| o.covered_by(c)))
            })
            .map(|(o, _)| o.seq)
            .collect()
    }

    #[test]
    fn the_live_operations_are_those_no_other_covers() {
        let mut seed = 7u64;
        let mut draw = |below: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % below
        };
        for _ in 0..200 {
            let mut state = RidState::default();
            let mut counters = [0u64; 4];
            for seq in 1..=30 {
                let device = draw(4) as usize;
                counters[device] += 1 + draw(2);
                let covers = (0..draw(3))
                    .map(|_| Cover {
                        device: Id([draw(4) as u8; 16]),
                        counter: draw(20),
                    })
                    .collect();
                let op = op(device as u8, counters[device], seq, covers);
                if draw(9) == 0 {
                    state.dropped.insert((op.device, op.counter));
                }
                state.ops.push((op, OpClass::State));
            }
            for at in [0, 7, 15, 30, u64::MAX] {
                let live: Vec<u64> = state.live_at(at).iter().map(|(o, _)| o.seq).collect();
                assert_eq!(live, by_the_rule(&state, at), "at {at} of {state:?}");
            }
        }
    }

    /// Two hours of two people writing. Each step of the sync client asks
    /// for the live operations several times.
    #[test]
    fn a_long_history_stays_quick() {
        let mut state = RidState::default();
        for seq in 1..=30_000u64 {
            let covers = match seq % 20 {
                0 => (0..2)
                    .map(|device| Cover {
                        device: Id([device; 16]),
                        counter: seq / 2 - 1,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let op = op((seq % 2) as u8, seq / 2, seq, covers);
            state.ops.push((op, OpClass::Patch));
        }
        let started = std::time::Instant::now();
        for _ in 0..5 {
            assert!(state.live_at(u64::MAX).len() < 30);
        }
        let took = started.elapsed();
        assert!(took < std::time::Duration::from_secs(1), "{took:?}");
    }
}
