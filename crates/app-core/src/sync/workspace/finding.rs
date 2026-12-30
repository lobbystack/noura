//! How a device finds local changes (docs/workspace-format/sync-v2.md §28).
//! A walk stats every file, which a large workspace can't afford each
//! round. A device whose engine reports changes follows those reports and
//! lists its files from the journal, with fresh details for the paths the
//! reports named. Whatever the reports can't vouch for takes a walk: a path
//! the journal doesn't know, a folder, lost events, a watcher that stopped,
//! and every [`WALK_EVERY`], in case the platform missed a change.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use local_core::{CoreEvent, SkipReason, SyncedEntry, SyncedFile, SyncedListing};
use sync_protocol::matching::beneath;
use sync_protocol::types::Id;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::TryRecvError;

use super::state::Local;
use super::{SkipWhy, SyncError, WorkspaceSync, core};

/// How often a following device walks the workspace anyway, the app's own
/// full rescan interval.
const WALK_EVERY: Duration = Duration::from_secs(60);

/// How many walks one capture takes at most to find a file that may have
/// moved meanwhile.
const MAX_WALKS: usize = 3;

/// How long a missing file waits for a second look before it counts as
/// deleted (§15): the first files of a folder that leaves for another disk
/// go one after the other.
const SECOND_LOOK: Duration = Duration::from_secs(5);

/// How many files may be missing at once and wait only for the second look.
/// More wait until nothing changed for [`WALK_EVERY`].
const FEW: usize = 5;

/// How far behind the clock the file system may stamp a change: Linux and
/// Windows stamp with the time of the last timer tick.
const STAMP_STEP: Duration = if cfg!(target_vendor = "apple") {
    Duration::ZERO
} else {
    Duration::from_millis(20)
};

/// A walk's result and the reports since, for the next capture.
#[derive(Default)]
pub(super) struct Finding {
    /// The engine's reports, once this device follows them.
    events: Option<Receiver<CoreEvent>>,
    /// When the last walk ended, while it still vouches for the files.
    walked: Option<Instant>,
    /// A file went without a report, so the next round shouldn't wait.
    look_now: bool,
    /// The paths reported since the last capture.
    named: BTreeSet<String>,
    /// How often a following device walks, when a test sets it.
    every: Option<Duration>,
    /// What the last walk left out, which a listing from the journal keeps.
    left_out: Vec<local_core::SkippedEntry>,
    /// Those of them that live only in the cloud.
    offline: Vec<SyncedFile>,
    /// The objects whose files the last walk didn't find, though they may
    /// have moved during it: they don't count as deleted yet.
    pub(super) moving: BTreeSet<Id>,
    /// Walks so far.
    walks: u64,
    /// The workspace's folder went away while this device followed it.
    gone: bool,
    /// A walk looked for missing files since sync opened.
    looked: bool,
    /// The missing files that don't count as deleted yet.
    wait: Option<Wait>,
    /// The objects a wait ended for whose files are still missing, such as
    /// one this device may not delete.
    settled: BTreeSet<Id>,
    /// The missing objects whose files are there again.
    pub(super) returned: BTreeSet<Id>,
    /// When a round should look at the missing files again.
    next_look: Option<Instant>,
    /// How long the second look waits, when a test sets it.
    second_look: Option<Duration>,
}

/// Files that are missing while the folder may be leaving, or on its way
/// back.
struct Wait {
    /// When a walk last found something else than the one before it.
    since: Instant,
    /// How long nothing may change from then on.
    pause: Duration,
    /// The objects whose files are missing.
    missing: BTreeSet<Id>,
    /// The size and times of what may still be arriving.
    arriving: (u64, i64),
    /// The files that were whole when the wait began, so that a change to
    /// one is an edit.
    whole: BTreeSet<String>,
}

impl Wait {
    fn ends(&self) -> Instant {
        self.since + self.pause
    }
}

impl Finding {
    /// Has the next capture walk the workspace.
    pub(super) fn walk_again(&mut self) {
        self.walked = None;
    }

    /// Takes the reports waiting. False when a report can't be followed,
    /// so only a walk tells what changed.
    fn drain(&mut self, engine: &local_core::WorkspaceEngine) -> bool {
        let Some(events) = self.events.as_mut() else {
            return false;
        };
        let mut complete = true;
        loop {
            match events.try_recv() {
                Ok(event) => match paths_of(&event, engine) {
                    Some(paths) => self.named.extend(paths),
                    None => complete &= !changes_files(&event),
                },
                Err(TryRecvError::Empty) => return complete,
                Err(TryRecvError::Lagged(_) | TryRecvError::Closed) => complete = false,
            }
        }
    }
}

/// The paths a report names in canonical sync terms, outside `.noura` but
/// for the plugins' workspace settings and the consent records, or `None`
/// for a report that names none, a walk's, which lists only what it
/// touched, or a local name that isn't a valid alias.
fn paths_of(event: &CoreEvent, engine: &local_core::WorkspaceEngine) -> Option<Vec<String>> {
    let payload = &event.payload;
    // The index names what any walk touched. When a read's walk meets a new
    // file first, the watcher's own rescan finds nothing left to report.
    let named = ["file:changed", "search:index-updated"].contains(&event.event_type.as_str());
    let local: Vec<String> = if named {
        if payload.get("rescanned").is_some() {
            return None;
        }
        let paths = payload.get("paths")?.as_array()?;
        paths
            .iter()
            .map(|path| Some(path.as_str()?.to_owned()))
            .collect::<Option<_>>()?
    } else if event.event_type.starts_with("object:") {
        ["path", "previousPath"]
            .iter()
            .filter_map(|key| payload.get(*key)?.as_str().map(str::to_owned))
            .collect()
    } else if event.event_type.starts_with("chat:") {
        // A message names its file and its chat's. What else happens to a
        // chat, such as a new name, may touch more than the chat's file.
        let message = payload.get("payload")?.get("messagePath")?.as_str()?;
        vec![
            payload.get("path")?.as_str()?.to_owned(),
            message.to_owned(),
        ]
    } else {
        return None;
    };
    let paths: Vec<String> = local
        .into_iter()
        .map(|path| engine.sync_canonical_path(&path))
        .collect::<Option<_>>()?;
    Some(
        paths
            .into_iter()
            .filter(|path| {
                !path.starts_with(".noura/")
                    || workspace_format::is_in_plugin_settings_folder(path)
                    || workspace_format::grants::is_consent_file(path)
            })
            .collect(),
    )
}

/// Whether a report without paths can stand for a change on disk, or for a
/// change in what the walk leaves out.
fn changes_files(event: &CoreEvent) -> bool {
    event.event_type.starts_with("file:")
        || event.event_type.starts_with("object")
        || event.event_type.starts_with("chat:")
        || event.event_type == "workspace:manifest-updated"
}

impl WorkspaceSync {
    /// Finds local changes from the engine's reports from now on, after one
    /// walk. The app calls this for a folder it watches.
    pub fn follow_changes(&mut self) {
        if self.finding.events.is_none() {
            self.finding.events = Some(self.engine.subscribe());
        }
    }

    /// Sets how often a following device walks the workspace anyway.
    #[cfg(feature = "test-hooks")]
    pub fn set_walk_every(&mut self, every: Duration) {
        self.finding.every = Some(every);
    }

    /// Sets how long a missing file waits for a second look.
    #[cfg(feature = "test-hooks")]
    pub fn set_second_look(&mut self, wait: Duration) {
        self.finding.second_look = Some(wait);
    }

    /// Notes that `path`, a file the journal holds, isn't there: the system
    /// can say so much later than what others write arrives, which has no
    /// file to go to until this device finds it again. Whether the app
    /// looks at once is [`Self::take_look_now`]'s to say.
    pub(super) fn note_file_gone(&mut self, path: &str) {
        // A look found that already, and the next one has its time.
        let waits = self.finding.wait.iter().flat_map(|wait| &wait.missing);
        let mut waits = waits.filter_map(|rid| self.state.objects.get(rid)?.local.as_ref());
        if waits.any(|local| local.path == path) {
            return;
        }
        if self.engine.synced_entry(path) == SyncedEntry::Absent {
            self.finding.walked = None;
            self.finding.look_now = true;
        }
    }

    /// Whether a file moved or went without a report since the last call,
    /// so the next round shouldn't wait.
    pub fn take_look_now(&mut self) -> bool {
        std::mem::take(&mut self.finding.look_now)
    }

    /// When a round should look at missing files again, once per look.
    pub(crate) fn take_next_look(&mut self) -> Option<Instant> {
        self.finding.next_look.take()
    }

    /// Settles the objects whose files came back: they hold what this device
    /// had, and others may have written since.
    pub(super) fn settle_returned(&mut self) {
        let mut returned = std::mem::take(&mut self.finding.returned);
        // A file that moved is there again as soon as its move is signed.
        returned.extend(self.state.gone_at.keys().filter(|rid| {
            let object = self.state.objects.get(rid);
            let local = object.and_then(|object| object.local.as_ref());
            local.is_none_or(|local| matches!(super::stat(&self.engine, &local.path), Ok(Some(_))))
        }));
        for rid in returned {
            let domain = self.object_domain(&rid);
            let settled = self.in_domain(domain, |sync| {
                sync.settle(rid, &BTreeMap::new())?;
                // A note in text mode follows its document.
                sync.text_settle(rid)
            });
            match settled {
                Ok(()) => {
                    self.state.gone_at.remove(&rid);
                }
                // The next look tries again.
                Err(error) => tracing::warn!(%error, "a file that came back stays as it is"),
            }
        }
    }

    /// Whether files are missing that may still come back.
    pub(super) fn waits_for_files(&self) -> bool {
        self.finding.wait.is_some()
    }

    /// Fails while the workspace's folder isn't there (§15): nothing in it
    /// counts as deleted, nothing goes out, and nothing that others write is
    /// put where it was.
    pub(super) fn refuse_missing_folder(&mut self) -> Result<(), SyncError> {
        if self.engine.is_there() {
            return Ok(());
        }
        self.finding.gone = true;
        self.finding.walked = None;
        Err(SyncError::Invalid(
            "Noura can't find this workspace's folder.".into(),
        ))
    }

    /// Whether the folder is back, or was copied back, with a journal that
    /// isn't the one this sync opened: the drive it's on was unplugged
    /// meanwhile, for example. Only a sync opened anew goes on there.
    pub fn is_left_behind(&self) -> bool {
        self.engine.is_there() && self.journal.exists() && self.journal.ensure_here().is_err()
    }

    /// Notes that this sync opened in a folder that just came back, which
    /// may still be on its way.
    pub fn folder_came_back(&mut self) {
        self.finding.gone = true;
        self.caught_up = false;
    }

    /// Holds the missing files that don't count as deleted yet (§15), after
    /// a walk found `listing`. A folder that moves to another disk leaves one
    /// file after the other, and one that comes back arrives that way. So a
    /// few missing files wait for a second look, and many, or any at the
    /// first look or in a folder that was away, until nothing arrived or
    /// left for `every`.
    fn hold_missing(&mut self, listing: &SyncedListing, every: Duration) {
        // The folder went while the walk looked.
        if !listing.complete {
            return;
        }
        let back = std::mem::take(&mut self.finding.gone);
        // Only the app's own sync looks again by itself.
        if !back && self.finding.wait.is_none() && self.finding.events.is_none() {
            return;
        }
        let first = !std::mem::replace(&mut self.finding.looked, true);
        let mut missing = self.missing_files(listing);
        for rid in &missing {
            if !self.state.gone_at.contains_key(rid) {
                let covers = self.delete_covers(rid);
                self.state.gone_at.insert(*rid, covers);
            }
        }
        let returned = self.state.gone_at.keys().copied();
        self.finding.returned = returned.filter(|rid| !missing.contains(rid)).collect();
        let most = 2 * missing.len() >= self.files_known();
        self.finding.settled.retain(|rid| missing.contains(rid));
        missing.retain(|rid| !self.finding.settled.contains(rid));
        if missing.is_empty() {
            self.finding.wait = None;
            return;
        }
        let before = self.finding.wait.take();
        let second_look = self.finding.second_look.unwrap_or(SECOND_LOOK).min(every);
        let mut pause = if back || first || most || missing.len() > FEW {
            every
        } else {
            second_look
        };
        let mut since = Instant::now();
        let whole = match &before {
            Some(wait) if !back => wait.whole.clone(),
            _ => self.whole_files(listing, back || first),
        };
        // Notes take no time to copy, and you type in them meanwhile.
        let coming = listing.files.iter().filter(|file| {
            !file.relative_path.ends_with(".md") && !whole.contains(&file.relative_path)
        });
        let arriving = coming.fold((0, 0), |(size, time): (u64, i64), file| {
            (size + file.size, time.wrapping_add(file.modified_ns))
        });
        if let Some(wait) = before {
            pause = pause.max(wait.pause.min(every));
            if !back && wait.missing == missing && wait.arriving == arriving {
                since = wait.since;
            }
        }
        if since.elapsed() >= pause {
            self.finding.settled.append(&mut missing);
            return;
        }
        self.finding.wait = Some(Wait {
            since,
            pause,
            missing,
            arriving,
            whole,
        });
    }

    /// The objects whose files `listing` lacks, without the ones you deleted
    /// in Noura, which is sure.
    fn missing_files(&self, listing: &SyncedListing) -> BTreeSet<Id> {
        let files = listing.files.iter().map(|file| file.relative_path.as_str());
        let files: BTreeSet<&str> = files.collect();
        // What a file or folder that doesn't open holds may still be there.
        let unread = |path: &str| {
            listing.skipped.iter().any(|entry| {
                let closed = matches!(
                    entry.reason,
                    SkipReason::Unreadable | SkipReason::NotDownloaded
                );
                let at = entry.relative_path.as_deref();
                at.is_some_and(|at| path == at || (closed && beneath(path, at)))
            })
        };
        let markers = self.marker_objects();
        let missing = self.state.objects.iter().filter(|(rid, object)| {
            let Some(local) = &object.local else {
                return false;
            };
            let path = local.path.as_str();
            !files.contains(path)
                && !markers.contains(rid)
                && !unread(path)
                && !self.engine.deleted_here(&self.engine.sync_local_path(path))
        });
        missing.map(|(rid, _)| *rid).collect()
    }

    /// How many files the journal maps, without the app's own in `.noura`,
    /// which may leave last.
    fn files_known(&self) -> usize {
        let objects = self.state.objects.values();
        let paths = objects.filter_map(|object| Some(&object.local.as_ref()?.path));
        paths.filter(|path| !path.starts_with(".noura/")).count()
    }

    /// The files other than notes that are as large as the journal knows
    /// them, or larger. One that may be on its way back, as `copied` says,
    /// can have its whole size from the start, and has its time once it's
    /// there.
    fn whole_files(&self, listing: &SyncedListing, copied: bool) -> BTreeSet<String> {
        let known: BTreeMap<&str, &Local> = self
            .state
            .objects
            .values()
            .filter_map(|object| object.local.as_ref())
            .map(|local| (local.path.as_str(), local))
            .collect();
        let whole = listing.files.iter().filter(|file| {
            let path = file.relative_path.as_str();
            !path.ends_with(".md")
                && known.get(path).is_some_and(|known| {
                    known.size < file.size
                        || (known.size == file.size
                            && (!copied || known.modified_ns == file.modified_ns))
                })
        });
        whole.map(|file| file.relative_path.clone()).collect()
    }

    /// How many times this device walked the workspace to find changes.
    pub fn walks(&self) -> u64 {
        self.finding.walks
    }

    /// The files to compare with the journal, and whether they came from
    /// the journal rather than a walk.
    pub(super) fn local_listing(&mut self) -> Result<(SyncedListing, bool), SyncError> {
        self.finding.moving.clear();
        let every = self.finding.every.unwrap_or(WALK_EVERY);
        let complete = self.finding.drain(&self.engine);
        // From here on each file's ID counts, so one walk reads them all.
        if self.engine.want_file_ids(self.needs_file_ids()) {
            self.finding.walked = None;
        }
        let fresh = self
            .finding
            .walked
            .is_some_and(|walked| walked.elapsed() < every);
        // What waits outside the journal's objects only a walk can check.
        let waiting = self.skipped.iter().any(|s| s.why == SkipWhy::WaitsForPage);
        let look_again = |wait: &Wait| wait.ends() <= Instant::now();
        let plain = self.state.deleted_away.is_empty()
            && self.state.held_roots.is_empty()
            && self.state.crossing.is_empty()
            && !self.finding.wait.as_ref().is_some_and(look_again)
            && !waiting;
        if complete && fresh && plain && self.engine.is_watching() {
            let mut named = std::mem::take(&mut self.finding.named);
            // Another app wrote these as sync did, so only the disk tells
            // what they hold.
            let locals = self.state.objects.values().filter_map(|o| o.local.as_ref());
            // A walk settled what became of one that isn't there.
            let unread = locals.filter(|local| {
                local.size == u64::MAX
                    && self.engine.synced_entry(&local.path) != SyncedEntry::Absent
            });
            named.extend(unread.map(|local| local.path.clone()));
            if let Some(listing) = self.listing_from_journal(&named) {
                self.keep_waiting();
                return Ok((listing, true));
            }
        }
        // Reports that arrive during the walk stay for the next capture.
        self.finding.named.clear();
        let walk_began = Instant::now();
        let listing = self.walk()?;
        self.finding.left_out = listing.skipped.clone();
        self.finding.offline = listing.offline.clone();
        let settled = self.finding.events.is_some() && self.finding.moving.is_empty();
        self.finding.walked = settled.then_some(walk_began);
        self.hold_missing(&listing, every);
        self.keep_waiting();
        Ok((listing, false))
    }

    /// Keeps the files that wait from counting as deleted at this capture,
    /// and asks for the look that ends their wait.
    fn keep_waiting(&mut self) {
        let Some(wait) = &self.finding.wait else {
            return;
        };
        self.finding.next_look = Some(wait.ends());
        self.finding.moving.extend(&wait.missing);
    }

    /// Walks the workspace. A file that moves meanwhile, from a folder the
    /// walk hasn't read yet to one it has, shows up nowhere, so when a file
    /// is missing from a folder that changed during the walk, sync walks
    /// again. In a workspace that keeps changing it gives up after a few,
    /// and those files wait for the next round.
    fn walk(&mut self) -> Result<SyncedListing, SyncError> {
        let mut seen: BTreeMap<PathBuf, SystemTime> = BTreeMap::new();
        for walk in 1.. {
            let began = SystemTime::now() - STAMP_STEP;
            self.finding.walks += 1;
            let listing = self.engine.synced_listing().map_err(core)?;
            let missing = self.folders_of_missing(&listing);
            let changed = |(folder, at): &(PathBuf, SystemTime)| match seen.get(folder) {
                Some(before) => before != at,
                None => *at >= began,
            };
            let moving = missing.iter().filter(|(_, place)| changed(place));
            let moving: BTreeSet<Id> = moving.map(|(rid, _)| *rid).collect();
            if moving.is_empty() || walk == MAX_WALKS {
                self.finding.moving = moving;
                return Ok(listing);
            }
            seen.extend(missing.into_values());
        }
        unreachable!("the last walk returns")
    }

    /// The objects whose files `listing` lacks, each with the folder its
    /// file was in, or the nearest one above that is still there, and when
    /// that last changed.
    fn folders_of_missing(&self, listing: &SyncedListing) -> BTreeMap<Id, (PathBuf, SystemTime)> {
        let there: BTreeSet<&str> = listing
            .files
            .iter()
            .map(|file| file.relative_path.as_str())
            .collect();
        let mut missing = BTreeMap::new();
        for (rid, object) in self.state.objects.iter() {
            let Some(local) = &object.local else {
                continue;
            };
            if there.contains(local.path.as_str()) {
                continue;
            }
            let path = self.engine.sync_local_path(&local.path);
            let path = self.engine.root().join(path);
            let mut above = path.ancestors().skip(1);
            let place = above.find_map(|folder| {
                let changed = std::fs::symlink_metadata(folder).ok()?.modified().ok()?;
                Some((folder.to_owned(), changed))
            });
            if let Some(place) = place {
                missing.insert(*rid, place);
            }
        }
        missing
    }

    /// The files the journal maps to objects, fresh for the `named` paths,
    /// or `None` when one of those paths takes a walk.
    fn listing_from_journal(&self, named: &BTreeSet<String>) -> Option<SyncedListing> {
        let known: BTreeSet<&str> = self
            .state
            .objects
            .values()
            .filter_map(|object| object.local.as_ref())
            .map(|local| local.path.as_str())
            .collect();
        let mut files: Vec<SyncedFile> = self
            .state
            .objects
            .values()
            .filter_map(|object| object.local.as_ref())
            .filter(|local| !named.contains(&local.path))
            .map(|local| SyncedFile {
                relative_path: local.path.clone(),
                size: local.size,
                modified_ns: local.modified_ns,
                file_id: local.file_id,
            })
            .collect();
        // Where restricted files sit, with their file IDs.
        let mut restricted: BTreeMap<&str, Vec<Option<u64>>> = BTreeMap::new();
        for rid in self.state.objects.restricted() {
            if let Some(local) = &self.state.objects[&rid].local {
                let ids = restricted.entry(local.path.as_str()).or_default();
                ids.push(local.file_id);
            }
        }
        let replaced = |file: &SyncedFile| {
            let ids = restricted.get(file.relative_path.as_str());
            ids.is_some_and(|ids| ids.iter().any(|id| id.is_none() || *id != file.file_id))
        };
        for path in named {
            match self.engine.synced_entry(path) {
                // A restricted file with another file ID, or none, may have
                // left its place to a new one, so the walk looks where it
                // went (§9).
                SyncedEntry::File(file) if replaced(&file) => return None,
                SyncedEntry::File(file) if known.contains(path.as_str()) => files.push(file),
                // Ignore rules decide on a new file.
                SyncedEntry::File(_) | SyncedEntry::Other => return None,
                // One that left may be at a place no report named yet, so
                // the walk looks for it before it counts as deleted (§9).
                SyncedEntry::Absent if known.contains(path.as_str()) => return None,
                // A removed folder takes the files beneath it along.
                SyncedEntry::Absent => {
                    let beneath = format!("{path}/");
                    let mut after = known.range(beneath.as_str()..);
                    if after.next().is_some_and(|next| next.starts_with(&beneath)) {
                        return None;
                    }
                }
            }
        }
        files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
        Some(SyncedListing {
            files,
            skipped: self.finding.left_out.clone(),
            offline: self.finding.offline.clone(),
            complete: true,
        })
    }
}
