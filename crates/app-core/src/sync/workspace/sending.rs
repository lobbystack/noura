//! Who may read what waits to be sent (docs/workspace-format/sync-v2.md §9,
//! §15). A record waits in the outbox sealed for the readers its place had
//! when this device signed it, and someone may restrict that place before
//! the record goes out, as while the device is offline. So the device
//! fetches first, and only a fetch that brought everything lets it send:
//! what now belongs to fewer people comes back out of the outbox, and the
//! next capture signs it for them.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant, SystemTime};

use sync_protocol::matching::beneath;
use sync_protocol::records::{Operation, Origin, Signed};
use sync_protocol::types::Id;

use super::super::{RATE_RETRIES, SyncError, SyncService, random};
use super::state::{Local, Object};
use super::{OpKey, Outgoing, WorkspaceSync, domain_of};

/// How long a fetch stands for what goes out after it. A round fetches
/// again whatever its age, so this is for the records of one round and for
/// what you type, which goes out twice a second.
const LOOK_HOLDS: Duration = Duration::from_secs(2);

/// How many fetches in a row may fail before what waits goes out without
/// one, so a server that takes changes and can't be read stops nobody. One
/// that doesn't answer at all doesn't count.
const FAILED_LOOKS: u32 = 3;

/// Where the first record that came out of an outbox was, and that record.
pub(super) type Gap = (usize, Signed<Operation>);

/// A moment on both clocks: the first one stops while the computer sleeps,
/// and the second one may be set back.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moment {
    at: Instant,
    clock: SystemTime,
}

impl Moment {
    pub(super) fn now() -> Self {
        Self {
            at: Instant::now(),
            clock: SystemTime::now(),
        }
    }

    fn within(&self, time: Duration) -> bool {
        self.at.elapsed() < time && self.clock.elapsed().is_ok_and(|since| since < time)
    }
}

/// What the device knows about its next push.
#[derive(Debug, Default)]
pub(super) struct Sending {
    /// The last fetch that brought everything, with the policy revision it
    /// ran under.
    look: Option<(Moment, u64)>,
    /// Whether what waits goes out though the last fetch failed or left
    /// something behind.
    anyway: bool,
    /// Whether one push may still go out after the last fetch, however long
    /// ago it was: on a slow drive the checks between the two can take
    /// longer than a fetch stands, and nothing would ever go out.
    pub(super) owed: bool,
    /// How long those checks take, when a test sets it.
    #[cfg(feature = "test-hooks")]
    pub(super) checks: Duration,
    /// How many fetches before a push failed in a row.
    pub(super) failed: u32,
    /// The restricted folders whose key didn't come yet.
    pub(super) keyless: BTreeSet<Id>,
    /// Whether the workspace domain's own page waits for a key.
    pub(super) unread: bool,
    /// When the running fetch got its answer, or started to wait for it.
    pub(super) answered: Option<Moment>,
    /// Whether records stayed in an outbox because the fetch got too old.
    pub(super) cut: bool,
    /// How many rate limits this round waited out.
    pub(super) waits: u32,
    /// Whether a push ended without an answer, so the server may hold
    /// records this device still counts as waiting.
    pub(super) unanswered: bool,
    /// Whether a change came back out of an outbox, for the next capture.
    pub(super) taken_back: bool,
    /// Other devices' records the fetches before a push applied.
    pub(super) applied: usize,
    /// The objects with a record the server took, or may have taken. What
    /// others wrote in one while it waited is settled once the log brings
    /// the record back.
    pub(super) sent: BTreeSet<Id>,
}

impl WorkspaceSync {
    /// Whether the last fetch is recent enough to send after it.
    pub(super) fn looked_lately(&self) -> bool {
        let look = self.sending.look;
        self.sending.anyway
            || self.sending.owed
            || look.is_some_and(|(at, revision)| {
                revision == self.accepted_revision() && at.within(LOOK_HOLDS)
            })
    }

    /// How many records of other devices the fetches before a push applied
    /// since the last call.
    pub(crate) fn take_applied(&mut self) -> usize {
        std::mem::take(&mut self.sending.applied)
    }

    /// Requires a fetch before anything goes out.
    pub(super) fn look_again(&mut self) {
        self.sending.look = None;
        self.sending.anyway = false;
        self.sending.owed = false;
    }

    /// Whether the next push may go out: the last fetch is recent enough, or
    /// nothing went out after it yet. It fails while the workspace's folder
    /// is away.
    pub(super) fn may_send(&mut self) -> Result<bool, SyncError> {
        if !self.looked_lately() {
            self.sending.cut = true;
            return Ok(false);
        }
        self.refuse_missing_folder()?;
        self.sending.owed = false;
        Ok(true)
    }

    /// Makes the checks between a fetch and a push take `time`, as on a slow
    /// drive.
    #[cfg(feature = "test-hooks")]
    pub fn slow_checks(&mut self, time: Duration) {
        self.sending.checks = time;
    }

    /// Waits out a rate limit of the server's. What waits goes out only
    /// after another fetch, since a folder may be restricted meanwhile.
    pub(super) async fn wait_to_send(&mut self, wait: Duration) -> Result<(), SyncError> {
        self.sending.waits += 1;
        if self.sending.waits > RATE_RETRIES {
            return Err(SyncError::Refused {
                code: "rate_limited".into(),
                status: 429,
                detail: None,
            });
        }
        tokio::time::sleep(wait).await;
        self.look_again();
        self.sending.cut = true;
        Ok(())
    }

    /// Starts a fetch that a push may go after.
    pub(super) fn start_look(&mut self) {
        self.look_again();
        self.sending.answered = None;
        self.sending.unread = true;
        self.sending.keyless.clear();
    }

    /// Notes what a fetch that began under policy `revision` brought. One
    /// that left records behind, or learned of a policy change, may lack
    /// what the change did.
    pub(super) fn note_look(&mut self, revision: u64) {
        let whole = !self.sending.unread
            && self.active.is_none()
            && self.accepted_revision() == revision
            && self.read_all();
        let answered = self.sending.answered.take();
        self.sending.look = answered.filter(|_| whole).map(|at| (at, revision));
    }

    /// Whether the last fetch left nothing behind, but for the folders that
    /// wait for a key.
    fn read_all(&self) -> bool {
        let read = |log: &super::Log, bootstrap: bool| !bootstrap && log.cursor >= log.head;
        read(&self.state.log, self.state.bootstrap)
            && self.loaded_domains().iter().all(|domain| {
                let frame = &self.state.restricted[domain];
                self.sending.keyless.contains(domain) || read(&frame.log, frame.bootstrap)
            })
    }

    /// Whether a push would send anything now.
    pub(super) fn has_records_to_send(&self) -> bool {
        let loaded = self.loaded_domains();
        let mut parked = self.state.restricted.iter();
        !self.halted()
            && !self.state.removal_hold
            && !self.over_plan_waits()
            && (!self.state.outbox.is_empty()
                || parked
                    .any(|(domain, frame)| loaded.contains(domain) && !frame.outbox.is_empty()))
    }

    /// Whether a push has something to send and needs a fetch first. It
    /// fails while the workspace's folder is away, however recent the last
    /// fetch is.
    pub(super) fn must_look(&mut self) -> Result<bool, SyncError> {
        if !self.has_records_to_send() {
            return Ok(false);
        }
        self.refuse_missing_folder()?;
        Ok(!self.looked_lately())
    }

    /// Fetches, looks again at who reads what waits, and signs again what
    /// goes to fewer people now. What the fetch doesn't tell holds up
    /// nothing, unlike a workspace folder that isn't there: only its files
    /// tell who may read them.
    pub(super) async fn look_before_sending(
        &mut self,
        service: &mut SyncService,
    ) -> Result<(), SyncError> {
        self.look_again();
        self.refuse_missing_folder()?;
        loop {
            let before = self.progress();
            match self.pull(service, 0).await {
                Ok((applied, _)) => {
                    self.sending.failed = 0;
                    self.sending.applied += applied;
                }
                Err(error) => {
                    // Without its folder, no fetch comes through.
                    self.refuse_missing_folder()?;
                    // Offline, nothing goes out, and the next fetch may
                    // well come through.
                    if service.client().ask_generation().await.is_err() {
                        self.sending.failed = 0;
                        return Err(error);
                    }
                    self.sending.failed += 1;
                    if self.sending.failed < FAILED_LOOKS {
                        return Err(error);
                    }
                    tracing::warn!(kind = ?error.code(), "changes go out without a fetch");
                    break;
                }
            }
            if self.looked_lately() || self.progress() == before {
                break;
            }
        }
        // It may have gone during the fetch.
        self.refuse_missing_folder()?;
        self.sending.anyway = self.sending.look.is_none();
        self.sending.owed = true;
        #[cfg(feature = "test-hooks")]
        std::thread::sleep(self.sending.checks);
        self.settle_moved_away()?;
        self.take_back_everywhere()?;
        self.sign_taken_back()
    }

    /// Signs again what came back out of an outbox, where it belongs now.
    pub(super) fn sign_taken_back(&mut self) -> Result<(), SyncError> {
        // A file that crossed a root comes back in one look and moves in
        // the next one.
        for _ in 0..3 {
            if !std::mem::take(&mut self.sending.taken_back) {
                break;
            }
            self.capture()?;
        }
        Ok(())
    }

    /// Whether the log hasn't brought back yet a state of `object` that
    /// the server took from this device.
    pub(super) fn awaits_echo(&self, object: &Object) -> bool {
        #[cfg(feature = "test-hooks")]
        if self.leaves_copies {
            return false;
        }
        let own = self.credentials.keys.device();
        // A page that applies now brings back what it reaches.
        let domain = object.domain.unwrap_or_else(|| self.workspace_domain());
        let reached = self.applying.get(&domain).copied().unwrap_or(0);
        let cursor = self.log_of(object.domain).cursor.max(reached);
        let mut states = object.states.iter();
        states.any(|(key, state)| key.device == own && state.seq.is_some_and(|seq| seq > cursor))
    }

    /// Finds the objects whose records were on their way when the app quit.
    pub(super) fn find_sent(&mut self) {
        let parked = self.state.restricted.values().flat_map(|f| &f.outbox);
        let waiting = self.state.outbox.iter().chain(parked);
        let mut sent: BTreeSet<Id> = waiting.map(|o| o.record.body.rid).collect();
        let objects = self.state.objects.iter();
        sent.extend(
            objects
                .filter(|(_, object)| self.awaits_echo(object))
                .map(|(rid, _)| *rid),
        );
        self.sending.sent = sent;
    }

    /// Settles what others wrote in the active domain's objects while this
    /// device's own records were on their way: those kept their files as
    /// they were (§15, §16).
    pub(super) fn settle_sent(&mut self) {
        #[cfg(feature = "test-hooks")]
        if self.leaves_copies {
            return;
        }
        let own = self.credentials.keys.device();
        for rid in std::mem::take(&mut self.sending.sent) {
            let Some(object) = self.state.objects.get(&rid) else {
                continue;
            };
            let waits = object.domain != self.active
                || self.awaits_echo(object)
                || self.state.outbox.iter().any(|o| o.record.body.rid == rid)
                || self.awaits_bytes(&rid, &BTreeMap::new());
            if waits {
                self.sending.sent.insert(rid);
                continue;
            }
            // The object's move, its rewrite or your answer settles it, and
            // what this device wrote itself is in its file.
            if self.state.deferred_moves.contains_key(&rid)
                || self.is_left_copy(&rid)
                || self.state.restore.rewrites.contains_key(&rid)
                || self
                    .live_states(&rid)
                    .iter()
                    .all(|key| object.base == Some(*key) || key.device == own)
            {
                continue;
            }
            if let Err(error) = self.settle(rid, &BTreeMap::new()) {
                tracing::warn!(%error, "an object another device changed stays as it is");
            }
        }
    }

    /// How far this device is in each log and the policy.
    fn progress(&mut self) -> (u64, Vec<(u64, bool)>) {
        let mut at = vec![(self.state.log.cursor, self.state.bootstrap)];
        let frames = self.state.restricted.values();
        at.extend(frames.map(|frame| (frame.log.cursor, frame.bootstrap)));
        (self.accepted_revision(), at)
    }

    /// Compares this device's chain in each domain with the server's.
    pub(super) async fn compare_every_chain(
        &mut self,
        service: &mut SyncService,
    ) -> Result<(), SyncError> {
        self.compare_own_chain(service).await?;
        for domain in self.loaded_domains() {
            self.swap_domain(domain);
            let compared = self.compare_own_chain(service).await;
            self.swap_domain(domain);
            compared?;
        }
        self.save()
    }

    /// Whether `rid`'s file belongs to another domain than its own: it sits
    /// in a folder fewer people read, or that was restricted and lets the
    /// same people in, or it left one before its move.
    /// Nothing of it goes out until that move brings it there (§9).
    pub(super) fn belongs_to_fewer(&self, rid: &Id) -> bool {
        let Some(object) = self.state.objects.get(rid) else {
            return false;
        };
        let local = object.local.as_ref();
        local.is_some_and(|local| self.sits_in_a_new_root(&local.path, object.domain))
            || self.left_before_its_move(rid)
    }

    /// Whether `path` lies in another domain than `domain`, where its move
    /// brings it: a restricted folder for a file of the workspace domain,
    /// whoever reads the folder, and otherwise one fewer people read.
    fn sits_in_a_new_root(&self, path: &str, domain: Option<Id>) -> bool {
        let to = domain_of(path, &self.state.roots);
        self.goes_elsewhere(domain, to)
    }

    /// Whether what waits in `from`'s outbox comes back before its file
    /// goes to `to`.
    pub(super) fn goes_elsewhere(&self, from: Option<Id>, to: Option<Id>) -> bool {
        #[cfg(feature = "test-hooks")]
        if self.leaves_copies {
            return false;
        }
        (from.is_none() && to.is_some()) || self.reaches_more(to, from)
    }

    fn sits_with_fewer(&self, path: &str, domain: Option<Id>) -> bool {
        !self.state.roots.is_empty()
            && self.reaches_more(domain_of(path, &self.state.roots), domain)
    }

    /// Whether you took `rid`'s file out of a folder that was restricted
    /// before the folder's managers moved the file into its domain. Their
    /// own devices may take it out: they manage who reads it.
    pub(super) fn left_before_its_move(&self, rid: &Id) -> bool {
        let Some(object) = self.state.objects.get(rid) else {
            return false;
        };
        let synced = object.states.values().filter(|state| state.seq.is_some());
        let latest = synced.max_by_key(|state| state.seq);
        let Some(content) = latest.and_then(|state| state.content.as_ref()) else {
            return false;
        };
        let Some(root) = self
            .awaiting_root(rid, &content.path)
            .filter(|_| !content.delete)
        else {
            return false;
        };
        let manages = self.remote.as_ref().is_some_and(|remote| {
            let policy = remote.policy.head_snapshot();
            policy.manages(&self.credentials.account, &root.domain)
        });
        !manages && self.reaches_more(Some(root.domain), object.domain)
    }

    /// Whether `outgoing` carries what you wrote and never reached the
    /// server, so it can still come back.
    pub(super) fn may_come_back(&self, outgoing: &Outgoing) -> bool {
        let body = &outgoing.record.body;
        let key = OpKey {
            device: body.device,
            counter: body.counter,
        };
        let object = self.state.objects.get(&body.rid);
        let state = object.and_then(|object| object.states.get(&key));
        !outgoing.rewrite && !body.delete && state.is_none_or(|state| state.seq.is_none())
    }

    /// Takes back, in every domain, what fewer people read now.
    fn take_back_everywhere(&mut self) -> Result<(), SyncError> {
        self.take_back_uploads()?;
        for domain in self.loaded_domains() {
            self.in_domain(Some(domain), Self::take_back_uploads)?;
        }
        self.undo_lone_pairs()?;
        Ok(())
    }

    /// Takes back what this device wrote in `rid` and never sent, before
    /// the page that says where the object went applies: the file then
    /// holds an edit sync hasn't read, which goes along with the move or
    /// waits for your answer (§9).
    pub(super) fn take_back_before_move(&mut self, rid: Id) -> Result<(), SyncError> {
        let Some(domain) = self.state.objects.get(&rid).map(|object| object.domain) else {
            return Ok(());
        };
        let active = self.active;
        if let Some(active) = active.filter(|_| active != domain) {
            self.swap_domain(active);
        }
        let taken = self.in_domain(domain, |sync| {
            let mut outbox = sync.state.outbox.iter();
            let waits = outbox.any(|o| o.record.body.rid == rid && sync.may_come_back(o));
            // Your own move of it is a pair, which a refusal undoes.
            let moves = sync
                .state
                .outbox
                .iter()
                .any(|o| o.record.body.rid == rid && o.pair.is_some());
            if waits && !moves {
                sync.take_records_back(rid)?;
            }
            Ok::<_, SyncError>(())
        });
        if let Some(active) = active.filter(|_| active != domain) {
            self.swap_domain(active);
        }
        taken?;
        self.read_file_again(rid);
        Ok(())
    }

    /// The notes you wrote and never sent in a folder that `departures` just
    /// emptied for everyone outside a restricted domain. Someone restricted
    /// that folder, most likely, and this device can't read who may see it,
    /// so the notes wait for your answer (§9).
    pub(super) fn new_where_all_left(&self, departures: &[(Id, Origin)]) -> Vec<Id> {
        let device = self.credentials.keys.device();
        let remote = self.remote.as_ref().filter(|_| self.active.is_none());
        let Some(policy) = remote.map(|remote| remote.policy.head_snapshot()) else {
            return Vec::new();
        };
        let place = |rid: &Id| {
            let object = self.state.objects.get(rid)?;
            Some(object.local.as_ref()?.path.as_str())
        };
        let sent = |object: &Object| object.states.values().any(|state| state.seq.is_some());
        let left: BTreeSet<Id> = departures
            .iter()
            .filter(|(_, target)| !policy.can_read(&device, &target.domain))
            .map(|(rid, _)| *rid)
            .collect();
        let mut new: Vec<Id> = Vec::new();
        for outgoing in &self.state.outbox {
            let rid = outgoing.record.body.rid;
            let never_sent = self.state.objects.get(&rid).is_some_and(|o| !sent(o));
            if never_sent && self.may_come_back(outgoing) && !new.contains(&rid) {
                new.push(rid);
            }
        }
        if left.is_empty() || new.is_empty() {
            return Vec::new();
        }
        let mut emptied: BTreeSet<&str> = left
            .iter()
            .filter_map(place)
            .flat_map(|path| path.match_indices('/').map(|(at, _)| &path[..at]))
            .collect();
        let objects = self.state.objects.iter();
        for (rid, _) in
            objects.filter(|(rid, o)| o.domain.is_none() && sent(o) && !left.contains(rid))
        {
            if let Some(path) = place(rid) {
                emptied.retain(|folder| !beneath(path, folder));
            }
        }
        new.retain(|rid| place(rid).is_some_and(|path| emptied.iter().any(|f| beneath(path, f))));
        new
    }

    /// Takes `rid`'s waiting records out of the active domain's outbox.
    /// Returns whether one was half of a move.
    pub(super) fn take_records_back(&mut self, rid: Id) -> Result<bool, SyncError> {
        let mut gap = None;
        let paired = self.take_records_out(rid, &mut gap)?;
        self.close_gap(gap)?;
        Ok(paired)
    }

    /// Seals what is left in the active domain's outbox again, from the
    /// place of the first record that came out.
    pub(super) fn close_gap(&mut self, gap: Option<Gap>) -> Result<(), SyncError> {
        match gap {
            Some((index, first)) => self.reseal_replacing_or_end(index, &first),
            None => Ok(()),
        }
    }

    /// [`Self::take_records_back`], the last one first, so the file goes
    /// back to the version the first one started from. `gap` keeps the first
    /// place that came free, for [`Self::close_gap`].
    pub(super) fn take_records_out(
        &mut self,
        rid: Id,
        gap: &mut Option<Gap>,
    ) -> Result<bool, SyncError> {
        let text = self.in_text_mode(&rid);
        let local = self.state.objects.get(&rid).and_then(|o| o.local.clone());
        let mut paired = false;
        while let Some(index) = self
            .state
            .outbox
            .iter()
            .rposition(|o| o.record.body.rid == rid && !o.rewrite)
        {
            paired |= self.state.outbox[index].pair.is_some();
            let record = self.give_up(index)?;
            let first = gap.as_ref().map(|(_, first)| first.body.counter);
            if first.is_none_or(|first| record.body.counter < first) {
                *gap = Some((index, record));
            }
        }
        self.state.waiting_for_space.remove(&rid);
        self.sending.taken_back = true;
        // The object is back at its earlier path, and only a walk tells
        // where a file renamed since then is.
        self.finding.walk_again();
        // The file of a note in text mode holds what its document does.
        if text && let Some(object) = self.state.objects.get_mut(&rid) {
            object.local = local;
        }
        Ok(paired)
    }

    /// Has the next capture find in `rid`'s file what sync hasn't read of
    /// it, as an edit or a rename of the version it started from.
    fn read_file_again(&mut self, rid: Id) {
        if self.in_text_mode(&rid) || self.state.held.contains_key(&rid) {
            return;
        }
        let Some(object) = self.state.objects.get_mut(&rid) else {
            return;
        };
        let started = object
            .base
            .and_then(|base| object.states.get(&base)?.content.as_ref())
            .filter(|content| !content.delete)
            .map(|content| (content.path.clone(), content.revision));
        if let (Some(local), Some((path, revision))) = (object.local.as_mut(), started)
            && local.revision == sync_protocol::types::Digest::ZERO
        {
            *local = Local {
                path,
                revision,
                size: u64::MAX,
                modified_ns: 0,
                file_id: local.file_id,
            };
        }
    }

    /// Starts the never sent `rid` again as a new object where its file
    /// sits. One written in a folder that is restricted now, and moved out
    /// since, waits for your answer.
    pub(super) fn start_again(&mut self, rid: Id, was_inside: bool) -> Result<(), SyncError> {
        if self.in_text_mode(&rid) {
            self.write_late_words(rid, 0)?;
            self.end_text(rid)?;
        }
        let Some(object) = self.state.objects.remove(&rid) else {
            return Ok(());
        };
        let Some(local) = object.local else {
            return Ok(());
        };
        let domain = domain_of(&local.path, &self.state.roots);
        if domain == self.active {
            if was_inside && let Ok(found) = self.found_on_disk(&local.path) {
                self.hold_unmapped(&found, domain)?;
            }
            return Ok(());
        }
        self.state.objects.insert(
            random(Id::random())?,
            Object {
                object_id: object.object_id,
                domain,
                local: Some(super::moves::unread(local)),
                ..Object::default()
            },
        );
        Ok(())
    }

    /// Whether `outgoing` has a path in a folder fewer people read, though
    /// its object never reached the server.
    pub(super) fn wrote_inside(&self, outgoing: &Outgoing) -> bool {
        let body = &outgoing.record.body;
        let Some(object) = self.state.objects.get(&body.rid) else {
            return false;
        };
        let key = OpKey {
            device: body.device,
            counter: body.counter,
        };
        let content = object.states.get(&key).and_then(|s| s.content.as_ref());
        object.states.values().all(|state| state.seq.is_none())
            && content.is_some_and(|content| {
                !content.delete && self.sits_with_fewer(&content.path, object.domain)
            })
    }
}
