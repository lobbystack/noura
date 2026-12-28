//! Run leases on this device (docs/workspace-format/sync-v2.md §34, ADR
//! 0013): one device of your account at a time runs an Orb's run in a
//! workspace that syncs. A run takes its lease when it starts, its holder
//! renews it every 15 seconds with a `ttl` of 60, writes `released` when
//! the run waits for you and `closed` when it ends. While the last renewal
//! the server accepted is older than 45 seconds, the run sends nothing
//! outside the workspace. A workspace without sync takes no lease. The turn
//! of a chat is a lease too (see [`super::turns`]).
//!
//! A run that can't reach the server when it starts goes on and takes its
//! lease once it can. A run whose lease another device took stops at its
//! next step boundary, and one that meets two records at one epoch pauses
//! with `run_lease_forked`.
//!
//! Moving a run, fencing its checkpoints by epoch, and taking over a run a
//! vanished device held come with later work: [`Ai::hand_over_lease`] and
//! [`Ai::lease_epoch`] are where they attach.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Weak};
use std::time::Duration;

use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::records::{
    FRESH_FOR, LEASE_TTL, LeaseState, RENEW_EVERY, RunLease, Signed, forked, lease_id,
};
use sync_protocol::types::{Digest, Id, Key};

use super::machine::{Ending, Event};
use crate::ai::{Ai, lock};

/// The code a run pauses with when the server showed two records at one
/// epoch of its lease.
pub(crate) const LEASE_FORKED: &str = "run_lease_forked";

/// The client error a lease record the server returns reports when no
/// active device of the lease's account signed it (sync-v2.md §26).
pub(crate) const LEASE_FORGED: &str = "sync_lease_forged";

/// How long the keeper waits after a write the server didn't take before
/// it tries again.
const RETRY_AFTER: Duration = Duration::from_secs(1);

/// How long after a write the server didn't answer a chat's message goes on
/// without asking it.
const AWAY_FOR: Duration = Duration::from_secs(30);

/// The most seconds between two writes in a row that failed. A longer gap
/// means that the computer slept, or that nothing had to be written.
const IN_A_ROW: i64 = 30;

/// How often the keeper looks at the leases this device holds.
const KEEPER_TICK: Duration = Duration::from_millis(250);

/// How often a run whose lease is stale looks again before it sends
/// something outside the workspace.
pub(in crate::ai) const FRESH_LOOK: Duration = Duration::from_millis(100);

/// Why a lease write didn't land.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeaseError {
    /// The record doesn't follow the one the server holds, which comes
    /// along when it holds one (`lease_conflict`).
    Conflict(Option<Box<Signed<RunLease>>>),
    /// The server can't be reached now.
    Unreachable,
    /// The server refused the record with this code.
    Refused(String),
}

/// Where a device writes its run lease records: the sync server, or a
/// test's stand-in.
pub trait LeaseTransport: Send + Sync {
    /// `PUT /v2/workspaces/{w}/leases/{lease}` with `record`.
    fn put(&self, record: &Signed<RunLease>) -> Result<(), LeaseError>;

    /// `GET /v2/workspaces/{w}/leases/{lease}`: the lease's record, when the
    /// server holds one.
    fn get(&self, workspace: Id, lease: Id) -> Result<Option<Signed<RunLease>>, LeaseError>;
}

/// The open workspace's sync, as its runs' leases need it: the sync
/// workspace, this device's account and keys, the account's active devices
/// in the workspace, and the way to the server.
#[derive(Clone)]
pub struct LeaseSite {
    /// The sync workspace.
    pub workspace: Id,
    /// This device's account.
    pub account: Id,
    /// This device's keys, which sign its records.
    pub keys: DeviceKeys,
    /// The account's active devices in the workspace, with the signing key
    /// of each one's card. They rank the executors of an Orb whose grant
    /// lets any of them run it, and a lease record the server returns
    /// counts only when one of them signed it.
    pub devices: BTreeMap<Id, Key>,
    /// The way to the server.
    pub transport: Arc<dyn LeaseTransport>,
}

impl LeaseSite {
    /// This device.
    pub fn device(&self) -> Id {
        self.keys.device()
    }

    /// Whether `record`, which the server returned for `lease`, names this
    /// workspace, lease and account and verifies under the card of an
    /// active device of the account.
    fn verifies(&self, lease: Id, record: &Signed<RunLease>) -> bool {
        let body = &record.body;
        body.workspace == self.workspace
            && body.lease == lease
            && body.account == self.account
            && self
                .devices
                .get(&body.signer)
                .is_some_and(|key| record.verify(key).is_ok())
    }

    /// A record of `lease` signed by this device.
    fn sign(
        &self,
        lease: Id,
        epoch: u64,
        holder: Option<Id>,
        state: LeaseState,
        previous: Digest,
    ) -> Signed<RunLease> {
        Signed::sign(
            RunLease {
                workspace: self.workspace,
                lease,
                account: self.account,
                epoch,
                holder,
                previous,
                ttl: LEASE_TTL,
                state,
                signer: self.device(),
            },
            self.keys.signing(),
        )
    }
}

/// Says where the open workspace's runs take their leases, or none while
/// it doesn't sync.
pub(crate) type LeaseSites = Arc<dyn Fn() -> Option<LeaseSite> + Send + Sync>;

/// What a run holds of its lease.
#[derive(Clone)]
struct Holding {
    site: LeaseSite,
    /// The last record the server accepted.
    record: Signed<RunLease>,
    /// When this device sent that record, by the service's clock, in
    /// seconds. Counting from the send, not the answer, keeps the 45
    /// seconds of freshness inside the 60 the server waits before another
    /// device may take the lease over.
    renewed: i64,
    /// The device that held it before, when this one took it over.
    from: Option<Id>,
    /// Its hand-over is on its way to the server: it counts as stale, and
    /// the keeper leaves it alone.
    moving: bool,
}

/// A record a run still has to write, because the server couldn't be
/// reached: the first one of a run that started offline, or the last one
/// of a run that ended.
#[derive(Clone)]
enum Owed {
    /// Take the lease, then hold it.
    Take(Box<LeaseSite>),
    /// Write the lease's last record, `released` or `closed`.
    Last(Box<Holding>, LeaseState),
}

/// The leases of this device's runs.
#[derive(Default)]
pub(crate) struct Leases {
    held: HashMap<String, Holding>,
    owed: HashMap<String, Owed>,
    /// The owed lease that the keeper takes right now, and the last record
    /// it needs when its run ended meanwhile.
    taking: Option<(String, Option<LeaseState>)>,
    /// The client errors lease records from the server reported, once
    /// each.
    problems: Vec<&'static str>,
    /// Until when the keeper writes nothing, after a write the server
    /// didn't take.
    quiet_until: Option<std::time::Instant>,
    /// When the last write went without an answer, until one gets one.
    failed: Option<std::time::Instant>,
    /// Since when the server took none of the writes, and when the last of
    /// them failed, by the service's clock, in seconds.
    failing: Option<(std::time::Instant, i64)>,
    /// Whether the keeper thread runs.
    keeping: bool,
}

impl Leases {
    /// A run needs the lease `name` that the keeper takes for one that
    /// ended: it stays held.
    fn wanted_again(&mut self, name: &str) {
        if let Some((taking, ended)) = &mut self.taking
            && taking == name
        {
            *ended = None;
        }
    }

    /// Since when the server takes no write, at `now`.
    fn failing_at(&self, now: i64) -> Option<std::time::Instant> {
        let (since, last) = self.failing?;
        (0..IN_A_ROW)
            .contains(&now.saturating_sub(last))
            .then_some(since)
    }
}

/// Whether a run may send something outside the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MaySend {
    Now,
    /// Once its lease renews.
    Later,
    /// It stopped, or another device has it.
    Never,
}

/// How taking a lease went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Taken {
    /// This device holds it.
    Held,
    /// The workspace doesn't sync, so the run takes none.
    NoSync,
    /// The server can't be reached: the run takes it once it can.
    Owed,
    /// Another device holds it, or the run ended, as this record says.
    Lost(Option<Box<Signed<RunLease>>>),
}

impl Ai {
    /// Learn where the open workspace's runs take their leases from
    /// `sites`, and keep the leases this device holds from then on.
    pub(crate) fn set_lease_sites(self: &Arc<Self>, sites: LeaseSites) {
        *lock(&self.lease_sites) = Some(sites);
        self.keep_turns();
        let start = !std::mem::replace(&mut lock(&self.leases).keeping, true);
        if start {
            let ai = Arc::downgrade(self);
            let keeper = std::thread::Builder::new()
                .name("run-leases".to_owned())
                .spawn(move || keep_leases(&ai));
            match keeper {
                Ok(thread) => lock(&self.orb_runner).push(thread),
                Err(error) => tracing::warn!(%error, "the run leases' keeper didn't start"),
            }
        }
    }

    /// Where the open workspace's runs take their leases, or none while it
    /// doesn't sync.
    pub(crate) fn lease_site(&self) -> Option<LeaseSite> {
        let sites = lock(&self.lease_sites).clone()?;
        sites()
    }

    /// The service's clock, in seconds.
    fn lease_clock(&self) -> i64 {
        self.system.now().as_second()
    }

    /// Whether the run `run` takes a lease: an Orb's run, not a plain
    /// chat's.
    pub(crate) fn leases_run(&self, run: &str) -> bool {
        lock(&self.state)
            .runs
            .get(run)
            .is_some_and(|known| known.orb.is_some())
    }

    /// Take the lease of the run `run` before it starts or goes on: write
    /// its first record, or, when the server holds one, renew it as its
    /// holder, or take it over once it's released or lapsed. With
    /// `first_only`, as a trigger's firing takes it, only a first record
    /// counts.
    pub(crate) fn take_lease(&self, run: &str, first_only: bool) -> Taken {
        {
            let mut leases = lock(&self.leases);
            leases.wanted_again(run);
            if leases.held.contains_key(run) {
                return Taken::Held;
            }
        }
        let Some(site) = self.lease_site() else {
            return Taken::NoSync;
        };
        let taken = self.take_with(&site, run, first_only);
        if taken == Taken::Owed && !first_only {
            lock(&self.leases)
                .owed
                .insert(run.to_owned(), Owed::Take(Box::new(site)));
        }
        taken
    }

    fn take_with(&self, site: &LeaseSite, run: &str, first_only: bool) -> Taken {
        let lease = lease_id(&site.workspace, run);
        let me = site.device();
        let first = site.sign(lease, 1, Some(me), LeaseState::Held, Digest::ZERO);
        let sent = self.lease_clock();
        let current = match self.put_lease(site, &first) {
            Ok(()) => return self.hold(site, run, first, sent, None),
            Err(LeaseError::Unreachable) => return Taken::Owed,
            Err(LeaseError::Refused(code)) => {
                // A device the server refuses runs as one without sync.
                tracing::warn!(%code, "the server refused a run's lease");
                return Taken::NoSync;
            }
            Err(LeaseError::Conflict(None)) => return Taken::Lost(None),
            Err(LeaseError::Conflict(Some(current))) => current,
        };
        if first_only {
            return Taken::Lost(Some(current));
        }
        let held = &current.body;
        let next = match held.state {
            // This device held it before a quit: it renews it.
            LeaseState::Held if held.holder == Some(me) => site.sign(
                lease,
                held.epoch,
                Some(me),
                LeaseState::Held,
                current.digest(),
            ),
            // It waits for you, or its holder may be gone: take it over.
            LeaseState::Held | LeaseState::Released => site.sign(
                lease,
                held.epoch.saturating_add(1),
                Some(me),
                LeaseState::Held,
                current.digest(),
            ),
            LeaseState::Closed => return Taken::Lost(Some(current)),
        };
        let sent = self.lease_clock();
        match self.put_lease(site, &next) {
            Ok(()) => {
                let from = held.holder.filter(|holder| *holder != me);
                self.hold(site, run, next, sent, from)
            }
            Err(LeaseError::Unreachable) => Taken::Owed,
            Err(LeaseError::Refused(code)) => {
                tracing::warn!(%code, "the server refused a run's lease");
                Taken::NoSync
            }
            Err(LeaseError::Conflict(current)) => Taken::Lost(current),
        }
    }

    /// Take the lease `name` at `site` once the server answers, without
    /// asking it now.
    pub(super) fn owe_lease(&self, name: &str, site: &LeaseSite) -> Taken {
        let mut leases = lock(&self.leases);
        leases.wanted_again(name);
        leases
            .owed
            .insert(name.to_owned(), Owed::Take(Box::new(site.clone())));
        Taken::Owed
    }

    /// Whether the server didn't answer the last write, a moment ago.
    pub(super) fn lease_server_away(&self) -> bool {
        lock(&self.leases)
            .failed
            .is_some_and(|failed| failed.elapsed() < AWAY_FOR)
    }

    /// The device this one took the lease `name` over from.
    pub(super) fn lease_taken_from(&self, name: &str) -> Option<Id> {
        lock(&self.leases)
            .held
            .get(name)
            .and_then(|holding| holding.from)
    }

    /// Renew the lease `name` now, if this device holds it.
    pub(super) fn renew_now(&self, name: &str) {
        let holding = lock(&self.leases).held.get(name).cloned();
        if let Some(holding) = holding {
            self.renew(name, &holding);
        }
    }

    /// This device holds the lease of the run `run` with `record`, which it
    /// sent at `sent`, and took it over from the device `from`.
    fn hold(
        &self,
        site: &LeaseSite,
        run: &str,
        record: Signed<RunLease>,
        sent: i64,
        from: Option<Id>,
    ) -> Taken {
        let renewed = sent;
        lock(&self.leases).held.insert(
            run.to_owned(),
            Holding {
                site: site.clone(),
                record,
                renewed,
                from,
                moving: false,
            },
        );
        Taken::Held
    }

    /// Write `record` at `site`. A record the server answers with that no
    /// active device of the account signed reports `sync_lease_forged`,
    /// and counts as no answer: the run acts on nothing it says, and stops
    /// sending outside the workspace once its renewals lapse (§34).
    fn put_lease(&self, site: &LeaseSite, record: &Signed<RunLease>) -> Result<(), LeaseError> {
        let answer = match site.transport.put(record) {
            Err(LeaseError::Conflict(Some(current)))
                if !site.verifies(record.body.lease, &current) =>
            {
                let mut leases = lock(&self.leases);
                if !leases.problems.contains(&LEASE_FORGED) {
                    tracing::warn!(
                        code = LEASE_FORGED,
                        "the server returned a lease record no device of the account signed"
                    );
                    leases.problems.push(LEASE_FORGED);
                }
                Err(LeaseError::Unreachable)
            }
            answer => answer,
        };
        let (now, at) = (self.lease_clock(), std::time::Instant::now());
        let mut leases = lock(&self.leases);
        leases.failed = matches!(answer, Err(LeaseError::Unreachable)).then_some(at);
        if matches!(
            answer,
            Err(LeaseError::Unreachable | LeaseError::Refused(_))
        ) {
            leases.quiet_until = Some(at + RETRY_AFTER);
            let since = leases.failing_at(now).unwrap_or(at);
            leases.failing = Some((since, now));
        } else {
            leases.failing = None;
        }
        drop(leases);
        answer
    }

    /// Whether the server took no write for `time`, since this computer
    /// woke at the earliest.
    pub(super) fn no_server_for(&self, time: Duration) -> bool {
        let now = self.lease_clock();
        let since = lock(&self.leases).failing_at(now);
        since.is_some_and(|since| since.elapsed() >= time)
    }

    /// Whether the server says that the lease `name` is closed. False when
    /// it doesn't answer.
    pub(in crate::ai) fn lease_closed(&self, name: &str) -> bool {
        let Some(site) = self.turn_site().filter(|_| !self.lease_server_away()) else {
            return false;
        };
        let lease = lease_id(&site.workspace, name);
        let held = site.transport.get(site.workspace, lease);
        if held == Err(LeaseError::Unreachable) {
            lock(&self.leases).failed = Some(std::time::Instant::now());
        }
        matches!(held, Ok(Some(record))
            if site.verifies(lease, &record) && record.body.state == LeaseState::Closed)
    }

    /// The lease ID this device holds for the run `run`, while it holds
    /// one.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn held_lease_id(&self, run: &str) -> Option<Id> {
        lock(&self.leases)
            .held
            .get(run)
            .map(|holding| holding.record.body.lease)
    }

    /// The client errors lease records from the server reported.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn lease_problems(&self) -> Vec<&'static str> {
        lock(&self.leases).problems.clone()
    }

    /// Whether a run that started offline still waits to take its lease.
    pub(crate) fn lease_owed_take(&self, run: &str) -> bool {
        matches!(lock(&self.leases).owed.get(run), Some(Owed::Take(_)))
    }

    /// Whether this device has a place to take leases from, so a run with an
    /// Orb must hold one at its epoch to write checkpoints.
    pub(crate) fn lease_site_present(&self) -> bool {
        self.lease_site().is_some()
    }

    /// The epoch of the lease this device holds for the run `run`, which a
    /// checkpoint names, or none while it holds none.
    pub(crate) fn lease_epoch(&self, run: &str) -> Option<u64> {
        lock(&self.leases)
            .held
            .get(run)
            .map(|holding| holding.record.body.epoch)
    }

    /// Hand the run `run` to the device `to` at the lease's next epoch, so
    /// it takes the run up from its files (ticket 31). This device lets
    /// the run go once the server accepts the record.
    pub(crate) fn hand_over_lease(&self, run: &str, to: Id) -> Result<(), LeaseError> {
        let holding = {
            let mut leases = lock(&self.leases);
            let Some(holding) = leases.held.get_mut(run) else {
                return Err(LeaseError::Refused("not_held".to_owned()));
            };
            holding.moving = true;
            holding.clone()
        };
        let held = &holding.record.body;
        let next = holding.site.sign(
            held.lease,
            held.epoch.saturating_add(1),
            Some(to),
            LeaseState::Held,
            holding.record.digest(),
        );
        if let Err(error) = self.put_lease(&holding.site, &next) {
            // The server may have taken it without its answer coming back:
            // nothing goes out before a renewal says otherwise.
            if let Some(holding) = lock(&self.leases).held.get_mut(run) {
                holding.moving = false;
                holding.renewed = i64::MIN;
            }
            return Err(error);
        }
        self.let_go(run);
        lock(&self.leases).held.remove(run);
        self.send_to_run(run, Event::Release);
        Ok(())
    }

    /// The run `run` sends nothing more from this device, and its questions
    /// go. Called before the lease leaves [`Leases::held`]: a run without a
    /// lease there counts as one that takes none.
    pub(super) fn let_go(&self, run: &str) {
        {
            let mut state = lock(&self.state);
            if let Some(found) = state.runs.get_mut(run) {
                found.let_go = true;
                found.unask_all();
            }
            state.stop_waiting(run);
        }
        self.changed();
    }

    /// Whether the run `run` may send something outside the workspace now.
    pub(in crate::ai) fn may_send(&self, run: &str) -> MaySend {
        // In this order: a run that loses its lease is let go first.
        let fresh = self.lease_fresh(run) && self.turn_fresh(run);
        if !self.run_works(run) {
            MaySend::Never
        } else if fresh {
            MaySend::Now
        } else {
            MaySend::Later
        }
    }

    /// Whether the last renewal of the run's lease that the server accepted
    /// went out within 45 seconds, or the run takes no lease. A clock that
    /// went back since counts as stale, and the keeper renews at once.
    pub(super) fn lease_fresh(&self, run: &str) -> bool {
        let now = self.lease_clock();
        lock(&self.leases).held.get(run).is_none_or(|holding| {
            !holding.moving && (0..FRESH_FOR as i64).contains(&now.saturating_sub(holding.renewed))
        })
    }

    /// Wait until the run `run` may send something outside the workspace,
    /// and say whether it may. While its lease is stale, it goes on waiting
    /// only as long as `waits` says so.
    pub(in crate::ai) fn wait_to_send(&self, run: &str, waits: impl Fn() -> bool) -> bool {
        let mut said = false;
        loop {
            match self.may_send(run) {
                MaySend::Now => return true,
                MaySend::Never => return false,
                MaySend::Later if !waits() => return false,
                MaySend::Later => {}
            }
            if !std::mem::replace(&mut said, true) {
                tracing::info!(
                    "a run holds a call that leaves the workspace until its lease renews"
                );
            }
            std::thread::sleep(FRESH_LOOK);
        }
    }

    /// The run `run` ended with `ending`: its lease turns `released` when
    /// it waits for you, else `closed`.
    pub(crate) fn end_lease(&self, run: &str, ending: &Ending) {
        let state = match ending {
            Ending::Waiting(_) => LeaseState::Released,
            _ => LeaseState::Closed,
        };
        self.end_lease_as(run, state);
    }

    /// Write `state` as the last record of the lease this device holds for
    /// `run`.
    pub(super) fn end_lease_as(&self, run: &str, state: LeaseState) {
        let holding = {
            let mut leases = lock(&self.leases);
            let Some(holding) = leases.held.remove(run) else {
                leases.owed.remove(run);
                // Its first record may be on its way to the server.
                if let Some((taking, ended)) = &mut leases.taking
                    && taking == run
                {
                    *ended = Some(state);
                }
                return;
            };
            holding
        };
        if !self.write_last(&holding, state) {
            lock(&self.leases)
                .owed
                .insert(run.to_owned(), Owed::Last(Box::new(holding), state));
        }
    }

    /// Writes the lease's last record. False when the server can't be
    /// reached, so it waits for the keeper.
    fn write_last(&self, holding: &Holding, state: LeaseState) -> bool {
        let held = &holding.record.body;
        let last = holding.site.sign(
            held.lease,
            held.epoch.saturating_add(1),
            None,
            state,
            holding.record.digest(),
        );
        match self.put_lease(&holding.site, &last) {
            Err(LeaseError::Unreachable) => false,
            // A renewal of this device got there first: this one follows it.
            Err(LeaseError::Conflict(Some(current)))
                if *current != holding.record
                    && current.body.epoch == held.epoch
                    && current.body.holder == held.holder
                    && current.body.state == LeaseState::Held =>
            {
                let renewed = Holding {
                    record: *current,
                    ..holding.clone()
                };
                self.write_last(&renewed, state)
            }
            Err(error) => {
                // Another device took it meanwhile: nothing more to say.
                tracing::info!(?error, "a run's lease ended under another device");
                true
            }
            Ok(()) => true,
        }
    }

    /// The run `run` let its lease go, as another device took it.
    pub(crate) fn drop_lease(&self, run: &str) {
        let mut leases = lock(&self.leases);
        leases.held.remove(run);
        leases.owed.remove(run);
    }

    /// One look at every lease this device holds or owes: renew the ones
    /// due, take the ones a run couldn't take offline, and write the last
    /// records that waited.
    fn tend_leases(&self) {
        if lock(&self.leases)
            .quiet_until
            .is_some_and(|until| std::time::Instant::now() < until)
        {
            return;
        }
        let now = self.lease_clock();
        let due: Vec<(String, Holding)> = lock(&self.leases)
            .held
            .iter()
            .filter(|(_, holding)| {
                !holding.moving
                    && !(0..RENEW_EVERY as i64).contains(&now.saturating_sub(holding.renewed))
            })
            .map(|(run, holding)| (run.clone(), holding.clone()))
            .collect();
        let owed: Vec<(String, Owed)> = lock(&self.leases)
            .owed
            .iter()
            .map(|(run, owed)| (run.clone(), owed.clone()))
            .collect();
        for (run, holding) in due {
            self.renew(&run, &holding);
        }
        for (run, owed) in owed {
            match owed {
                Owed::Take(site) => self.take_owed(&site, &run),
                Owed::Last(holding, state) => {
                    if self.write_last(&holding, state) {
                        lock(&self.leases).owed.remove(&run);
                    }
                }
            }
        }
    }

    /// Take the lease that the run `run` owes, or give it back when the run
    /// ended while the server answered.
    fn take_owed(&self, site: &LeaseSite, run: &str) {
        {
            let mut leases = lock(&self.leases);
            if !leases.owed.contains_key(run) {
                return;
            }
            leases.taking = Some((run.to_owned(), None));
        }
        let taken = self.take_with(site, run, false);
        let ended = lock(&self.leases)
            .taking
            .take()
            .and_then(|(_, ended)| ended);
        if let Some(state) = ended {
            self.end_lease_as(run, state);
            return;
        }
        match taken {
            Taken::Owed => {}
            Taken::Lost(record) => self.lost(run, record.as_deref(), None),
            Taken::Held | Taken::NoSync => {
                lock(&self.leases).owed.remove(run);
            }
        }
    }

    /// Renew the lease of the run `run`.
    fn renew(&self, run: &str, holding: &Holding) {
        let held = &holding.record.body;
        let next = holding.site.sign(
            held.lease,
            held.epoch,
            held.holder,
            LeaseState::Held,
            holding.record.digest(),
        );
        let sent = self.lease_clock();
        match self.put_lease(&holding.site, &next) {
            Ok(()) => {
                let renewed = sent;
                if let Some(holding) = lock(&self.leases).held.get_mut(run) {
                    holding.record = next;
                    holding.renewed = renewed;
                }
            }
            Err(LeaseError::Unreachable) => {}
            Err(LeaseError::Refused(code)) => {
                tracing::warn!(%code, "the server refused a run lease's renewal");
            }
            Err(LeaseError::Conflict(current)) => {
                let current = current.map(|current| *current);
                match &current {
                    // A renewal that landed before its answer got lost: it
                    // holds the lease as before.
                    Some(current)
                        if current.body.epoch == held.epoch
                            && current.body.holder == held.holder
                            && current.body.state == LeaseState::Held =>
                    {
                        if let Some(holding) = lock(&self.leases).held.get_mut(run) {
                            holding.record = current.clone();
                        }
                    }
                    _ => self.lost(run, current.as_ref(), Some(&holding.record)),
                }
            }
        }
    }

    /// The run `run` no longer holds its lease, as `current`, the record
    /// the server holds, shows: a record at the epoch this device held,
    /// with another holder or state, forks the lease and pauses the run;
    /// otherwise the run stops at its next step boundary, for the device
    /// that holds it now.
    fn lost(&self, run: &str, current: Option<&Signed<RunLease>>, ours: Option<&Signed<RunLease>>) {
        // A turn this device never had, or that the server forgot, nobody took.
        if self.lost_turn(run, ours.is_some() && current.is_some()) {
            return;
        }
        self.let_go(run);
        self.drop_lease(run);
        let fork = matches!((ours, current), (Some(ours), Some(current)) if forked(&ours.body, &current.body));
        let event = if fork {
            tracing::warn!("the server shows two records at one epoch of a run's lease");
            Event::Pause(LEASE_FORKED.to_owned())
        } else {
            tracing::info!("another device took a run's lease");
            Event::Release
        };
        self.yours.drop_run(run);
        self.send_to_run(run, event);
    }

    /// Send `event` to the run `run`, while it runs here.
    pub(super) fn send_to_run(&self, run: &str, event: Event) {
        let sender = lock(&self.state)
            .runs
            .get(run)
            .and_then(|known| known.events.clone());
        if let Some(sender) = sender {
            let _ = sender.send(event);
        }
    }

    /// Wait `wait` for each rank among an Orb's executors before taking a
    /// trigger's run.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_rank_wait(&self, wait: Duration) {
        *lock(&self.rank_wait) = wait;
    }

    /// Whether the run `run`, which may take a lease, may start or go on
    /// here: false once another device holds its lease or the run ended.
    pub(crate) fn may_drive(&self, run: &str) -> bool {
        if !self.leases_run(run) {
            return true;
        }
        match self.take_lease(run, false) {
            Taken::Lost(record) => {
                tracing::info!(
                    held = record.is_some(),
                    "another device runs this run, so this one leaves it"
                );
                false
            }
            Taken::Held | Taken::NoSync | Taken::Owed => true,
        }
    }
}

/// The keeper's loop: renew what's due, take what's owed, until the
/// service goes.
fn keep_leases(ai: &Weak<Ai>) {
    loop {
        std::thread::sleep(KEEPER_TICK);
        let Some(ai) = ai.upgrade() else {
            return;
        };
        if ai.orb_signal.stopped() {
            return;
        }
        ai.tend_leases();
    }
}
