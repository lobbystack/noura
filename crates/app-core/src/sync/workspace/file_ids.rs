//! Which files on this device hold what fewer people read
//! (docs/workspace-format/sync-v2.md §9). Not seeing a file never erases
//! what sync knows about it: every file ID a restricted file has had, or one
//! that waits for you, stays on a list, also one seen while the text didn't
//! read. A new ID joins the others, and a look that finds none changes
//! nothing. [`WorkspaceSync::left_narrower`] asks about each file with a
//! listed ID, whatever else sync forgot about it.
//!
//! An ID leaves the list once its file holds what sync settled elsewhere:
//! you answered, or the version there came from sync itself. The rest is
//! housekeeping: IDs whose file the system says is gone, and past
//! [`MOST`], where a system can't say, the oldest ones.

use std::collections::{BTreeMap, BTreeSet};

use local_core::{SyncedFile, SyncedListing};
use sync_protocol::matching::domain_of;
use sync_protocol::types::Id;

use super::WorkspaceSync;

/// Up to this many IDs, sync doesn't ask the system which are gone.
const FEW: usize = 1_000;

/// The most IDs of files that aren't in the workspace.
const MOST: usize = 10_000;

impl WorkspaceSync {
    /// The restricted domain that `file_id` was in, when more people read
    /// `to`.
    pub(super) fn known_narrower(&self, file_id: Option<u64>, to: Option<Id>) -> Option<Id> {
        let id = file_id?;
        let mut lists = self.state.file_ids.iter();
        lists.find_map(|(domain, ids)| {
            (ids.contains(&id) && self.reaches_more(Some(*domain), to)).then_some(*domain)
        })
    }

    /// Lists the IDs this look is about to lose sight of, and the new ones
    /// it finds where restricted files and waiting ones are.
    pub(super) fn learn_file_ids(&mut self, listing: &SyncedListing) {
        // What a deleted domain held belongs to the one around it, whose
        // files the look finds.
        if let Some(remote) = &self.remote {
            let domains = &remote.policy.head_snapshot().domains;
            self.state.file_ids.retain(|d, _| domains.contains_key(d));
        }
        if !self.needs_file_ids() {
            return;
        }
        let files: BTreeMap<&str, &SyncedFile> = listing
            .files
            .iter()
            .chain(&listing.offline)
            .map(|file| (file.relative_path.as_str(), file))
            .collect();
        let here: BTreeSet<u64> = files.values().filter_map(|file| file.file_id).collect();
        let mut listed: BTreeMap<Id, BTreeSet<u64>> = BTreeMap::new();
        for (domain, ids) in &self.state.file_ids {
            listed.insert(*domain, ids.iter().copied().collect());
        }
        let mut news: Vec<(Id, u64)> = Vec::new();
        let mut settled: BTreeSet<u64> = BTreeSet::new();
        let mut still: BTreeSet<&str> = BTreeSet::new();
        let markers = self.marker_objects();
        let everywhere: Vec<Id> = self.state.roots.iter().map(|root| root.domain).collect();
        for (rid, object) in self.state.objects.iter() {
            let waits = self.state.crossing.get(rid);
            let copy = self.state.held.get(rid).is_some_and(|held| held.copy);
            let Some(local) = object.local.as_ref().filter(|_| !markers.contains(rid)) else {
                continue;
            };
            let file = files.get(local.path.as_str());
            let same = file.is_some_and(|file| {
                (file.size, file.modified_ns) == (local.size, local.modified_ns)
                    && file.file_id == local.file_id
            });
            if same && !copy && !self.state.held.contains_key(rid) && !self.is_left_copy(rid) {
                // The file holds what sync settled in this domain.
                still.insert(local.path.as_str());
                settled.extend(local.file_id);
                continue;
            }
            // What a copy holds came from one of the restricted domains.
            let domains = match object.domain {
                _ if copy => everywhere.clone(),
                Some(domain) => vec![domain],
                None => continue,
            };
            let places = [(Some(local), false), (waits, true)];
            for (at, waiting) in places {
                let Some(at) = at else {
                    continue;
                };
                let mut ids: Vec<u64> = at.file_id.into_iter().collect();
                // A new one in its place, unless the file is elsewhere now.
                // What is where a file waits always waits, as an app may keep
                // the one that waited as a backup.
                if copy || waiting || at.file_id.is_none_or(|id| !here.contains(&id)) {
                    let now = files.get(at.path.as_str());
                    ids.extend(now.and_then(|file| file.file_id));
                }
                for id in ids {
                    news.extend(domains.iter().map(|domain| (*domain, id)));
                }
            }
        }
        for file in files.values() {
            if let Some(id) = file.file_id
                && !still.contains(file.relative_path.as_str())
                && let Some(domain) = domain_of(&file.relative_path, &self.state.roots)
            {
                news.push((domain, id));
            }
        }
        for (domain, id) in news {
            if !settled.contains(&id) && listed.entry(domain).or_default().insert(id) {
                self.state.file_ids.entry(domain).or_default().push(id);
            }
        }
        self.state.file_ids.retain(|_, ids| {
            ids.retain(|id| !settled.contains(id));
            !ids.is_empty()
        });
        self.shorten_file_ids(&here);
    }

    /// Takes `file_id` off the list: its file was cleared for the readers of
    /// the place where it is.
    pub(super) fn settle_file_id(&mut self, file_id: Option<u64>) {
        if let Some(id) = file_id {
            self.state.file_ids.retain(|_, ids| {
                ids.retain(|known| *known != id);
                !ids.is_empty()
            });
        }
    }

    /// Keeps the list short: an app that saves by replacing the file leaves
    /// an ID behind each time.
    fn shorten_file_ids(&mut self, here: &BTreeSet<u64>) {
        let count = |lists: &BTreeMap<Id, Vec<u64>>| lists.values().map(Vec::len).sum::<usize>();
        let all = count(&self.state.file_ids);
        if all <= FEW.max(2 * self.file_ids_left) {
            return;
        }
        let away = self.state.file_ids.values().flatten().copied();
        let away: Vec<u64> = away.filter(|id| !here.contains(id)).collect();
        let gone: BTreeSet<u64> = self.engine.gone_file_ids(&away).into_iter().collect();
        for ids in self.state.file_ids.values_mut() {
            ids.retain(|id| !gone.contains(id));
            let mut over = ids.iter().filter(|id| !here.contains(id)).count();
            ids.retain(|id| {
                let drop = over > MOST && !here.contains(id);
                over -= usize::from(drop);
                !drop
            });
        }
        self.state.file_ids.retain(|_, ids| !ids.is_empty());
        self.file_ids_left = count(&self.state.file_ids).min(MOST / 2);
    }
}
