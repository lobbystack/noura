//! How a folder's journal saves its state (docs/workspace-format/sync-v2.md
//! §15) without writing all of it each time.
//!
//! The parts of the state that grow with the workspace go to part files
//! under [`STATE_PARTS`], one entry each: every object, every `rid`'s live
//! set, every chain position the verifier keeps, every record the
//! checkpoint chain counts since the latest checkpoint, and every signed
//! record waiting in an outbox. A save appends one part file that holds
//! only the entries that changed since the last save, and of a live set that
//! only took on operations just those, then writes the state file, which
//! holds the rest of the state and lists the part files with their keyed
//! hashes. Writing the state file commits the save: a
//! crash before it leaves the earlier state file, whose part files are
//! still on disk. Once the part files hold more than the first of them, a
//! save compacts them into one.
//!
//! Every part file carries a keyed hash, as every journal file does, and
//! the state file pins each one by that hash, so a part file from another
//! save fails as a changed file would: `sync_journal_rollback`. The
//! credential store's mark judges the state file as before.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sync_protocol::chain::Position;
use sync_protocol::live::{LiveOp, RidState};
use sync_protocol::records::{OpClass, Ref};
use sync_protocol::types::{Digest, Id};

use super::state::{Log, Object, Outgoing, State, Touched, VERSION};
use crate::sync::journal::{Journal, JournalError, STATE_FILE, STATE_PARTS};

/// Part files hold at least this many bytes above the first before a save
/// compacts them.
const COMPACT_FLOOR: u64 = 4 << 20;
/// The most part files a state file lists before a save compacts them.
const MOST_PARTS: usize = 256;

/// The part files a state file lists, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parts {
    /// The files.
    pub files: Vec<PartFile>,
    /// The number the next part file takes.
    pub next: u64,
}

impl Parts {
    /// Whether the state lists no part file, as a journal written before
    /// parts existed doesn't.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.next == 0
    }
}

/// One part file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartFile {
    /// Its number, which names it.
    pub number: u64,
    /// Its keyed hash.
    pub mac: Digest,
    /// Its length.
    pub bytes: u64,
}

fn part_name(number: u64) -> String {
    format!("{STATE_PARTS}/{number}.json")
}

/// One entry the part files hold. Every entry but an object belongs to a
/// domain, the first field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    Object(Id),
    /// The live set of one `rid`.
    Live(Id, Id),
    /// One device's chain position, by counter.
    Position(Id, Id, u64),
    /// A record the checkpoint chain counts, by its sequence.
    Since(Id, u64),
    /// A record in the outbox, by its counter.
    Outgoing(Id, u64),
}

/// An entry as a part file holds it: its value, or `None` once it's gone.
#[derive(Deserialize)]
enum Change {
    Object(Id, Option<Object>),
    Live(Id, Id, Option<RidState>),
    /// The operations a `rid` took on after the first so many.
    LiveMore(Id, Id, usize, Vec<(LiveOp, OpClass)>),
    Position(Id, Id, u64, Option<Position>),
    Since(Id, u64, Option<Ref>),
    Outgoing(Id, u64, Option<Box<Outgoing>>),
}

/// [`Change`], as a save writes it without copying the value.
#[derive(Clone, Copy, Serialize)]
enum ChangeRef<'a> {
    Object(Id, Option<&'a Object>),
    Live(Id, Id, Option<&'a RidState>),
    LiveMore(Id, Id, usize, &'a [(LiveOp, OpClass)]),
    Position(Id, Id, u64, Option<&'a Position>),
    Since(Id, u64, Option<&'a Ref>),
    Outgoing(Id, u64, Option<&'a Outgoing>),
}

impl ChangeRef<'_> {
    fn key(&self) -> Key {
        match *self {
            ChangeRef::Object(rid, _) => Key::Object(rid),
            ChangeRef::Live(domain, rid, _) | ChangeRef::LiveMore(domain, rid, _, _) => {
                Key::Live(domain, rid)
            }
            ChangeRef::Position(domain, device, counter, _) => {
                Key::Position(domain, device, counter)
            }
            ChangeRef::Since(domain, seq, _) => Key::Since(domain, seq),
            ChangeRef::Outgoing(domain, counter, _) => Key::Outgoing(domain, counter),
        }
    }

    /// The digest of the entry's value, which tells a save whether it
    /// changed.
    fn digest(&self) -> Result<[u8; 16], JournalError> {
        match self {
            ChangeRef::Object(_, value) => digest_of(value),
            ChangeRef::Live(_, _, value) => Ok(value.map_or([0; 16], |live| History::of(live).all)),
            ChangeRef::LiveMore(_, _, _, ops) => digest_of(ops),
            ChangeRef::Position(_, _, _, value) => digest_of(value),
            ChangeRef::Since(_, _, value) => digest_of(value),
            ChangeRef::Outgoing(_, _, value) => value.map_or_else(|| digest_of(&()), fingerprint),
        }
    }
}

/// What tells whether a `rid`'s live set changed, and whether it only took
/// on operations: a note keeps every operation of its history, so a save
/// neither writes nor serializes the ones it wrote before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct History {
    ops: usize,
    all: [u8; 16],
}

impl History {
    fn of(live: &RidState) -> Self {
        Self::after(live, 0).1
    }

    /// The digest of the set with its first `ops` operations alone, when it
    /// holds as many, and the whole set's history. An operation's digest
    /// covers its signed fields.
    fn after(live: &RidState, ops: usize) -> (Option<[u8; 16]>, Self) {
        let mut hasher = blake3::Hasher::new();
        hasher.update(&(live.dropped().len() as u64).to_le_bytes());
        for (device, counter) in live.dropped() {
            hasher.update(&device.0);
            hasher.update(&counter.to_le_bytes());
        }
        let short = |hasher: &blake3::Hasher| {
            let mut digest = [0; 16];
            digest.copy_from_slice(&hasher.finalize().as_bytes()[..16]);
            digest
        };
        let mut first = None;
        for (index, (op, class)) in live.ops().iter().enumerate() {
            if index == ops {
                first = Some(short(&hasher));
            }
            let mut fields = [0; 73];
            fields[..16].copy_from_slice(&op.device.0);
            fields[16..24].copy_from_slice(&op.counter.to_le_bytes());
            fields[24..32].copy_from_slice(&op.seq.to_le_bytes());
            fields[32..64].copy_from_slice(&op.digest.0);
            fields[64..72].copy_from_slice(&op.weight.to_le_bytes());
            fields[72] = u8::from(*class == OpClass::State);
            hasher.update(&fields);
        }
        let all = short(&hasher);
        let held = live.ops().len();
        let first = if ops == held { Some(all) } else { first };
        (first, Self { ops: held, all })
    }
}

/// What tells whether a record waiting in an outbox changed, without its
/// ciphertext: its signature, which covers every signed field, and the
/// fields beside the record.
fn fingerprint(outgoing: &Outgoing) -> Result<[u8; 16], JournalError> {
    let Outgoing {
        record,
        reseals,
        rewrite,
        upload,
        uploaded,
        pair,
    } = outgoing;
    digest_of(&(&record.sig, reseals, rewrite, upload, uploaded, pair))
}

/// The change that removes the entry at `key`.
fn removal(key: Key) -> ChangeRef<'static> {
    match key {
        Key::Object(rid) => ChangeRef::Object(rid, None),
        Key::Live(domain, rid) => ChangeRef::Live(domain, rid, None),
        Key::Position(domain, device, counter) => {
            ChangeRef::Position(domain, device, counter, None)
        }
        Key::Since(domain, seq) => ChangeRef::Since(domain, seq, None),
        Key::Outgoing(domain, counter) => ChangeRef::Outgoing(domain, counter, None),
    }
}

/// The first 16 bytes of the BLAKE3 hash of `bytes`.
fn digest_bytes(bytes: &[u8]) -> [u8; 16] {
    let mut digest = [0; 16];
    digest.copy_from_slice(&blake3::hash(bytes).as_bytes()[..16]);
    digest
}

/// The first 16 bytes of the BLAKE3 hash of `value`'s JSON, streamed.
fn digest_of<T: Serialize>(value: &T) -> Result<[u8; 16], JournalError> {
    let mut hasher = blake3::Hasher::new();
    serde_json::to_writer(&mut hasher, value).map_err(|e| JournalError::Io(e.to_string()))?;
    let mut digest = [0; 16];
    digest.copy_from_slice(&hasher.finalize().as_bytes()[..16]);
    Ok(digest)
}

/// Whether `keys` rise strictly, one entry per key.
fn rising(mut keys: impl Iterator<Item = u64>) -> bool {
    let Some(mut last) = keys.next() else {
        return true;
    };
    keys.all(|key| std::mem::replace(&mut last, key) < key)
}

/// Which lists go to part files: each must rise by its key, so its entries
/// come back in order. Signing appends each new record at the next counter
/// and a re-seal keeps its position, and the checkpoint chain counts
/// records in log order, so they always do; a list that doesn't stays in
/// the state file.
#[derive(Clone, Copy)]
struct Lists {
    outboxes: bool,
    since: bool,
}

impl Lists {
    fn of(state: &State) -> Self {
        let logs = || {
            domains(state)
                .into_iter()
                .map(|(_, log, outbox)| (log, outbox))
        };
        Self {
            outboxes: logs()
                .all(|(_, outbox)| rising(outbox.iter().map(|o| o.record.body.counter))),
            since: logs().all(|(log, _)| rising(log.checkpoints.since.iter().map(|r| r.seq))),
        }
    }
}

/// Each domain's log and outbox, in the layout where the state's fields
/// hold the workspace domain.
fn domains(state: &State) -> Vec<(Id, &Log, &Vec<Outgoing>)> {
    std::iter::once((state.domain, &state.log, &state.outbox))
        .chain(
            state
                .restricted
                .values()
                .map(|frame| (frame.domain, &frame.log, &frame.outbox)),
        )
        .collect()
}

/// Every object, as part files hold it.
fn object_entries(state: &State) -> impl Iterator<Item = ChangeRef<'_>> {
    state
        .objects
        .iter()
        .map(|(rid, object)| ChangeRef::Object(*rid, Some(object)))
}

/// Every entry of `state` but the objects that goes to part files.
fn domain_entries(state: &State, lists: Lists) -> Vec<ChangeRef<'_>> {
    let mut all = Vec::with_capacity(state.objects.len() + state.outbox.len());
    for (domain, log, outbox) in domains(state) {
        all.extend(
            log.live
                .entries()
                .iter()
                .map(|(rid, live)| ChangeRef::Live(domain, *rid, Some(live))),
        );
        all.extend(log.verifier.positions().map(|(device, counter, position)| {
            ChangeRef::Position(domain, device, counter, Some(position))
        }));
        if lists.since {
            all.extend(
                log.checkpoints
                    .since
                    .iter()
                    .map(|r| ChangeRef::Since(domain, r.seq, Some(r))),
            );
        }
        if lists.outboxes {
            all.extend(outbox.iter().map(|outgoing| {
                ChangeRef::Outgoing(domain, outgoing.record.body.counter, Some(outgoing))
            }));
        }
    }
    all
}

/// What part files hold of one domain, taken out of the state or read
/// from part files.
#[derive(Default)]
struct DomainParts {
    live: BTreeMap<Id, RidState>,
    positions: BTreeMap<(Id, u64), Position>,
    since: BTreeMap<u64, Ref>,
    outbox: BTreeMap<u64, Outgoing>,
}

impl DomainParts {
    fn is_empty(&self) -> bool {
        self.live.is_empty()
            && self.positions.is_empty()
            && self.since.is_empty()
            && self.outbox.is_empty()
    }
}

/// What part files hold, by domain.
#[derive(Default)]
struct Taken {
    objects: BTreeMap<Id, Object>,
    domains: BTreeMap<Id, DomainParts>,
}

/// Takes out of `state` what goes to part files, leaving what the state
/// file holds.
fn take(state: &mut State, lists: Lists) -> Taken {
    fn take_domain(log: &mut Log, outbox: &mut Vec<Outgoing>, lists: Lists) -> DomainParts {
        DomainParts {
            live: log.live.take_entries(),
            positions: log.verifier.take_positions(),
            since: if lists.since {
                std::mem::take(&mut log.checkpoints.since)
                    .into_iter()
                    .map(|r| (r.seq, r))
                    .collect()
            } else {
                BTreeMap::new()
            },
            outbox: if lists.outboxes {
                std::mem::take(outbox)
                    .into_iter()
                    .map(|o| (o.record.body.counter, o))
                    .collect()
            } else {
                BTreeMap::new()
            },
        }
    }
    let mut taken = Taken {
        objects: state.objects.take_map(),
        domains: BTreeMap::new(),
    };
    taken.domains.insert(
        state.domain,
        take_domain(&mut state.log, &mut state.outbox, lists),
    );
    for frame in state.restricted.values_mut() {
        taken.domains.insert(
            frame.domain,
            take_domain(&mut frame.log, &mut frame.outbox, lists),
        );
    }
    taken
}

/// Puts `taken` into `state`, which must hold none of it already: an entry
/// sits in the state file or in the part files, never both. Returns false
/// when it does, or when a domain or device that `taken` names isn't in
/// the state.
fn put(state: &mut State, taken: Taken) -> bool {
    fn put_domain(log: &mut Log, outbox: &mut Vec<Outgoing>, parts: DomainParts) -> bool {
        if !parts.live.is_empty() {
            if !log.live.entries().is_empty() {
                return false;
            }
            log.live.set_entries(parts.live);
        }
        if !log.verifier.set_positions(parts.positions) {
            return false;
        }
        if !parts.since.is_empty() {
            if !log.checkpoints.since.is_empty() {
                return false;
            }
            log.checkpoints.since = parts.since.into_values().collect();
        }
        if !parts.outbox.is_empty() {
            if !outbox.is_empty() {
                return false;
            }
            *outbox = parts.outbox.into_values().collect();
        }
        true
    }
    let mut fits = true;
    if !taken.objects.is_empty() {
        fits &= state.objects.is_empty();
        state.objects.put_map(taken.objects);
    }
    for (domain, parts) in taken.domains {
        if parts.is_empty() {
            continue;
        }
        fits &= if domain == state.domain {
            put_domain(&mut state.log, &mut state.outbox, parts)
        } else {
            match state.restricted.get_mut(&domain) {
                Some(frame) => put_domain(&mut frame.log, &mut frame.outbox, parts),
                None => false,
            }
        };
    }
    fits
}

/// What the part files hold, as the last save or the load left them: each
/// entry's digest, and the digest of the state file last written.
#[derive(Default)]
pub(crate) struct Saved {
    objects: HashMap<Id, [u8; 16]>,
    rest: HashMap<Key, [u8; 16]>,
    /// How many operations each entry of a live set held.
    ops: HashMap<Key, usize>,
    state_file: Option<[u8; 16]>,
}

impl std::fmt::Debug for Saved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Saved")
            .field("objects", &self.objects.len())
            .field("entries", &self.rest.len())
            .finish()
    }
}

/// What one save changes in [`Saved`] once its state file is on disk.
enum Objects {
    /// Every object's digest.
    All(HashMap<Id, [u8; 16]>),
    /// The digests of the objects the save looked at, `None` for one gone.
    Some(Vec<(Id, Option<[u8; 16]>)>),
}

impl Saved {
    /// Writes `state` durably: a part file with what changed, then the
    /// state file, unless neither changed. `state` must hold the workspace
    /// domain in its fields.
    pub(crate) fn save(
        &mut self,
        journal: &Journal,
        state: &mut State,
    ) -> Result<(), JournalError> {
        #[cfg(feature = "test-hooks")]
        let started = std::time::Instant::now();
        let touched = state.objects.take_touched();
        let saved = self.save_touched(journal, state, &touched);
        if saved.is_err() {
            state.objects.untake(touched);
        }
        #[cfg(feature = "test-hooks")]
        crate::sync::journal::stats::saved(started.elapsed());
        saved
    }

    fn save_touched(
        &mut self,
        journal: &Journal,
        state: &mut State,
        touched: &Touched,
    ) -> Result<(), JournalError> {
        let lists = Lists::of(state);
        let mut parts = state.parts.clone();
        let first = parts.files.first().map_or(0, |f| f.bytes);
        let after: u64 = parts.files.iter().skip(1).map(|f| f.bytes).sum();
        let compact = parts.files.len() > 1
            && (after > first.max(COMPACT_FLOOR) || parts.files.len() >= MOST_PARTS);
        let mut dropped = Vec::new();
        let mut wrote = false;
        let (objects, rest, ops) = {
            let mut changed = Vec::new();
            // The objects a change touched, or all of them.
            let objects = if touched.all || compact {
                let mut now = HashMap::with_capacity(state.objects.len());
                for entry in object_entries(state) {
                    let (ChangeRef::Object(rid, _), digest) = (entry, entry.digest()?) else {
                        continue;
                    };
                    if self.objects.get(&rid) != Some(&digest) {
                        changed.push(entry);
                    }
                    now.insert(rid, digest);
                }
                changed.extend(
                    self.objects
                        .keys()
                        .filter(|rid| !now.contains_key(rid))
                        .map(|rid| removal(Key::Object(*rid))),
                );
                Objects::All(now)
            } else {
                let mut seen = Vec::with_capacity(touched.rids.len());
                for rid in &touched.rids {
                    match state.objects.get(rid) {
                        Some(object) => {
                            let entry = ChangeRef::Object(*rid, Some(object));
                            let digest = entry.digest()?;
                            if self.objects.get(rid) != Some(&digest) {
                                changed.push(entry);
                                seen.push((*rid, Some(digest)));
                            }
                        }
                        None if self.objects.contains_key(rid) => {
                            changed.push(removal(Key::Object(*rid)));
                            seen.push((*rid, None));
                        }
                        None => {}
                    }
                }
                Objects::Some(seen)
            };
            // Every other entry.
            let entries = domain_entries(state, lists);
            let mut rest = HashMap::with_capacity(entries.len());
            let mut ops = HashMap::new();
            for entry in &entries {
                let key = entry.key();
                if let ChangeRef::Live(domain, rid, Some(live)) = *entry {
                    let written = self.ops.get(&key).copied();
                    let (first, now) = History::after(live, written.unwrap_or(0));
                    let before = self.rest.get(&key);
                    if before != Some(&now.all) {
                        changed.push(match written {
                            Some(held) if first.as_ref() == before => {
                                ChangeRef::LiveMore(domain, rid, held, &live.ops()[held..])
                            }
                            _ => *entry,
                        });
                    }
                    ops.insert(key, now.ops);
                    rest.insert(key, now.all);
                    continue;
                }
                let digest = entry.digest()?;
                if self.rest.get(&key) != Some(&digest) {
                    changed.push(*entry);
                }
                rest.insert(key, digest);
            }
            changed.extend(
                self.rest
                    .keys()
                    .filter(|key| !rest.contains_key(key))
                    .map(|key| removal(*key)),
            );
            if compact {
                let whole: Vec<ChangeRef<'_>> = object_entries(state)
                    .chain(entries.iter().copied())
                    .collect();
                let file = write_part(journal, &mut parts, &whole)?;
                dropped = std::mem::replace(&mut parts.files, vec![file]);
                wrote = true;
            } else if !changed.is_empty() {
                let file = write_part(journal, &mut parts, &changed)?;
                parts.files.push(file);
                wrote = true;
            }
            (objects, rest, ops)
        };
        // The state file holds the rest, and commits the save. One that
        // didn't change since the last save stays as it is on disk.
        let taken = take(state, lists);
        let earlier = std::mem::replace(&mut state.parts, parts);
        let written = match serde_json::to_vec(&*state) {
            Ok(json) => {
                let digest = digest_bytes(&json);
                if !wrote && self.state_file == Some(digest) {
                    Ok(digest)
                } else {
                    journal.write_json(STATE_FILE, &json).map(|_| digest)
                }
            }
            Err(error) => Err(JournalError::Io(error.to_string())),
        };
        let back = put(state, taken);
        debug_assert!(back, "a save puts back what it took");
        let state_file = match written {
            Ok(digest) => digest,
            Err(error) => {
                state.parts = earlier;
                return Err(error);
            }
        };
        self.state_file = Some(state_file);
        match objects {
            Objects::All(now) => self.objects = now,
            Objects::Some(seen) => {
                for (rid, digest) in seen {
                    match digest {
                        Some(digest) => self.objects.insert(rid, digest),
                        None => self.objects.remove(&rid),
                    };
                }
            }
        }
        self.rest = rest;
        self.ops = ops;
        for file in dropped {
            journal.remove(&part_name(file.number));
        }
        Ok(())
    }

    /// Reads the state the journal holds, with its part files, or `None`
    /// when it holds none. A part file that's missing, fails its keyed
    /// hash, isn't the one the state file pins, or names an entry the state
    /// file already holds is refused, as a changed state file is. Part
    /// files the state file doesn't list, which a save that didn't commit
    /// left, go.
    pub(crate) fn load(journal: &Journal) -> Result<Option<(State, Saved)>, JournalError> {
        let Some(mut state): Option<State> = journal.read(STATE_FILE)? else {
            return Ok(None);
        };
        let mut taken = Taken::default();
        for file in &state.parts.files {
            let (changes, mac): (Vec<Change>, Digest) = journal
                .read_keyed(&part_name(file.number))?
                .ok_or(JournalError::Refused)?;
            if mac != file.mac {
                return Err(JournalError::Refused);
            }
            for change in changes {
                apply(&mut taken, change)?;
            }
        }
        let mut objects = HashMap::with_capacity(taken.objects.len());
        for (rid, object) in &taken.objects {
            objects.insert(*rid, ChangeRef::Object(*rid, Some(object)).digest()?);
        }
        let mut rest = HashMap::new();
        let mut ops = HashMap::new();
        for (domain, parts) in &taken.domains {
            for (rid, live) in &parts.live {
                ops.insert(Key::Live(*domain, *rid), live.ops().len());
            }
        }
        let mut hold = |change: ChangeRef<'_>| -> Result<(), JournalError> {
            rest.insert(change.key(), change.digest()?);
            Ok(())
        };
        for (domain, parts) in &taken.domains {
            for (rid, live) in &parts.live {
                hold(ChangeRef::Live(*domain, *rid, Some(live)))?;
            }
            for ((device, counter), position) in &parts.positions {
                hold(ChangeRef::Position(
                    *domain,
                    *device,
                    *counter,
                    Some(position),
                ))?;
            }
            for (seq, r) in &parts.since {
                hold(ChangeRef::Since(*domain, *seq, Some(r)))?;
            }
            for (counter, outgoing) in &parts.outbox {
                hold(ChangeRef::Outgoing(*domain, *counter, Some(outgoing)))?;
            }
        }
        // Objects a state file held, as one written before parts existed
        // does, go to part files at the next save.
        let inline = !state.objects.is_empty();
        if !put(&mut state, taken) {
            return Err(JournalError::Refused);
        }
        if inline {
            state.objects.untake(Touched {
                all: true,
                rids: Default::default(),
            });
        }
        let listed: HashSet<String> = state
            .parts
            .files
            .iter()
            .map(|f| format!("{}.json", f.number))
            .collect();
        if let Ok(found) = std::fs::read_dir(journal.dir().join(STATE_PARTS)) {
            for entry in found.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !listed.contains(&name) {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        state.version = VERSION;
        Ok(Some((
            state,
            Saved {
                objects,
                rest,
                ops,
                state_file: None,
            },
        )))
    }
}

/// Applies one change a part file holds; a record kept under another key
/// than its own is refused.
fn apply(taken: &mut Taken, change: Change) -> Result<(), JournalError> {
    fn set<K: Ord, V>(map: &mut BTreeMap<K, V>, key: K, value: Option<V>) {
        match value {
            Some(value) => {
                map.insert(key, value);
            }
            None => {
                map.remove(&key);
            }
        }
    }
    match change {
        Change::Object(rid, object) => set(&mut taken.objects, rid, object),
        Change::Live(domain, rid, live) => {
            set(
                &mut taken.domains.entry(domain).or_default().live,
                rid,
                live,
            );
        }
        Change::LiveMore(domain, rid, held, ops) => {
            let live = taken.domains.entry(domain).or_default().live.get_mut(&rid);
            if !live.is_some_and(|live| live.extend(held, ops)) {
                return Err(JournalError::Refused);
            }
        }
        Change::Position(domain, device, counter, position) => set(
            &mut taken.domains.entry(domain).or_default().positions,
            (device, counter),
            position,
        ),
        Change::Since(domain, seq, r) => {
            if r.as_ref().is_some_and(|r| r.seq != seq) {
                return Err(JournalError::Refused);
            }
            set(&mut taken.domains.entry(domain).or_default().since, seq, r);
        }
        Change::Outgoing(domain, counter, outgoing) => {
            if outgoing
                .as_ref()
                .is_some_and(|o| o.record.body.counter != counter)
            {
                return Err(JournalError::Refused);
            }
            set(
                &mut taken.domains.entry(domain).or_default().outbox,
                counter,
                outgoing.map(|outgoing| *outgoing),
            );
        }
    }
    Ok(())
}

/// Writes `changes` as the next part file of `parts`.
fn write_part(
    journal: &Journal,
    parts: &mut Parts,
    changes: &[ChangeRef<'_>],
) -> Result<PartFile, JournalError> {
    let number = parts.next;
    parts.next += 1;
    let (mac, bytes) = journal.write_keyed(&part_name(number), &changes)?;
    Ok(PartFile { number, mac, bytes })
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};
    use std::sync::Mutex;

    use local_core::SyncCredentials;
    use sync_protocol::chain::{ChainRecord, NoFetch};
    use sync_protocol::codec::{Bytes, Sorted};
    use sync_protocol::live::LiveOp;
    use sync_protocol::records::{Operation, Signed};
    use sync_protocol::types::Nonce;
    use zeroize::Zeroizing;

    use super::super::state::{Frame, Log, Own};
    use super::*;

    #[derive(Default)]
    struct Memory(Mutex<HashMap<String, String>>);

    impl SyncCredentials for Memory {
        fn read(&self, reference: &str) -> local_core::Result<Zeroizing<String>> {
            Ok(self.read_optional(reference)?.unwrap_or_default())
        }
        fn read_optional(&self, reference: &str) -> local_core::Result<Option<Zeroizing<String>>> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .get(reference)
                .cloned()
                .map(Zeroizing::new))
        }
        fn write(&self, reference: &str, value: &str) -> local_core::Result<()> {
            self.0
                .lock()
                .unwrap()
                .insert(reference.into(), value.into());
            Ok(())
        }
    }

    const DEVICE: Id = Id([7; 16]);
    const DOMAIN: Id = Id([3; 16]);
    const RESTRICTED: Id = Id([4; 16]);

    fn empty() -> State {
        State {
            version: VERSION,
            replica: Id([1; 16]),
            server: "https://sync.example".into(),
            account: Id([2; 16]),
            workspace: Id([5; 16]),
            domain: DOMAIN,
            generation: 1,
            policy: Vec::new(),
            epochs: Vec::new(),
            envelope: None,
            name: "Field notes".into(),
            profile: None,
            log: Log::new(DOMAIN),
            own: Own::default(),
            objects: Default::default(),
            outbox: Vec::new(),
            unreadable: Vec::new(),
            held: BTreeMap::new(),
            last_success: None,
            held_roots: Vec::new(),
            roots: Vec::new(),
            restricted: BTreeMap::new(),
            ended_text: BTreeSet::new(),
            archived: Vec::new(),
            refused: Vec::new(),
            removal_hold: false,
            removal_over_limit: false,
            ended_epochs: Vec::new(),
            ended_envelopes: Vec::new(),
            rewrite_epochs: Vec::new(),
            rewrite_others: Vec::new(),
            rewrite_due: 0,
            profile_recheck: false,
            ended: None,
            deferred_moves: BTreeMap::new(),
            moved_away: Vec::new(),
            deleted_away: Vec::new(),
            seen_unread: BTreeSet::new(),
            file_ids: BTreeMap::new(),
            missing: BTreeMap::new(),
            move_due: BTreeMap::new(),
            crossing: BTreeMap::new(),
            gone_at: BTreeMap::new(),
            wanted: BTreeSet::new(),
            moved_in: Vec::new(),
            chats_checked: BTreeSet::new(),
            bootstrap: false,
            bootstrap_progress: None,
            restore: Default::default(),
            waiting_for_space: BTreeSet::new(),
            over_plan: false,
            max_file: None,
            parts: Parts::default(),
        }
    }

    fn rid(n: u32) -> Id {
        let mut bytes = [0; 16];
        bytes[..4].copy_from_slice(&n.to_be_bytes());
        Id(bytes)
    }

    fn object(text: &str) -> Object {
        Object {
            object_id: text.into(),
            ..Object::default()
        }
    }

    fn outgoing(domain: Id, counter: u64) -> Outgoing {
        let keys = sync_key_envelope::v2::DeviceKeys::generate().unwrap();
        let op = Operation {
            workspace: Id([5; 16]),
            domain,
            device: keys.device(),
            counter,
            previous: Digest::ZERO,
            epoch: 1,
            policy_revision: 1,
            policy_head: Digest::ZERO,
            previous_attempt: Digest::ZERO,
            generation: 1,
            checkpoint_seq: 0,
            checkpoint: Digest::ZERO,
            rid: rid(counter as u32),
            delete: false,
            supersedes: Sorted::default(),
            blobs: Sorted::default(),
            nonce: Nonce::ZERO,
            ciphertext: Bytes(vec![9; 64]),
        };
        Outgoing {
            record: Signed::sign(op, keys.signing()),
            reseals: 0,
            rewrite: false,
            upload: None,
            uploaded: false,
            pair: None,
        }
    }

    fn live_op(rid: Id, counter: u64) -> LiveOp {
        LiveOp {
            rid,
            device: DEVICE,
            counter,
            seq: counter,
            digest: Digest([counter as u8; 32]),
            delete: false,
            covers: Vec::new(),
            weight: 10,
        }
    }

    /// A state with objects, live sets and outboxes in two domains.
    fn filled(objects: u32) -> State {
        let mut state = empty();
        for n in 0..objects {
            state.objects.insert(rid(n), object(&format!("note {n}")));
            state.log.live.apply(live_op(rid(n), u64::from(n) + 1));
        }
        state.outbox = (1..=3).map(|c| outgoing(DOMAIN, c)).collect();
        for outgoing in &state.outbox {
            state
                .log
                .verifier
                .process_one(
                    &ChainRecord::from_operation(&outgoing.record, outgoing.record.body.counter),
                    &mut NoFetch,
                )
                .unwrap();
        }
        state.log.checkpoints.since = (1..=3)
            .map(|seq| Ref {
                device: DEVICE,
                counter: seq,
                seq,
                op_digest: Digest([seq as u8; 32]),
            })
            .collect();
        let mut frame = Frame::new(RESTRICTED, 1);
        frame.log.live.apply(live_op(rid(9_000), 1));
        frame.outbox.push(outgoing(RESTRICTED, 4));
        state.restricted.insert(RESTRICTED, frame);
        state
    }

    fn json(state: &State) -> serde_json::Value {
        let mut value = serde_json::to_value(state).unwrap();
        value.as_object_mut().unwrap().remove("parts");
        value
    }

    fn part(journal: &Journal, number: u64) -> std::path::PathBuf {
        journal.dir().join(part_name(number))
    }

    fn open(root: &std::path::Path, secrets: &Memory) -> Journal {
        Journal::open(root, &DEVICE, secrets).unwrap()
    }

    #[test]
    fn a_state_round_trips_through_its_parts() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let mut state = filled(20);
        let before = json(&state);
        let mut saved = Saved::default();
        saved.save(&journal, &mut state).unwrap();
        assert_eq!(json(&state), before, "a save leaves the state as it was");
        let stored: State = journal.read(STATE_FILE).unwrap().unwrap();
        assert!(stored.objects.is_empty() && stored.outbox.is_empty());
        assert!(stored.log.live.entries().is_empty());
        assert_eq!(stored.log.verifier.positions().count(), 0);
        assert!(stored.log.checkpoints.since.is_empty());
        assert_eq!(state.log.verifier.positions().count(), 3);
        let (loaded, _) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&loaded), before);
        assert_eq!(loaded.restricted[&RESTRICTED].outbox.len(), 1);
    }

    #[test]
    fn a_save_writes_only_what_changed() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let mut state = filled(2_000);
        let mut saved = Saved::default();
        saved.save(&journal, &mut state).unwrap();
        let first = state.parts.files[0].bytes;

        // An unchanged state writes no part.
        saved.save(&journal, &mut state).unwrap();
        assert_eq!(state.parts.files.len(), 1);

        // One object changes, one goes, and the outbox's first record is
        // acknowledged.
        state.objects.insert(rid(5), object("edited"));
        state.objects.remove(&rid(6));
        state.outbox.remove(0);
        saved.save(&journal, &mut state).unwrap();
        assert_eq!(state.parts.files.len(), 2);
        assert!(state.parts.files[1].bytes * 100 < first, "a small part");
        let (loaded, mut again) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&loaded), json(&state));

        // The loaded journal knows what its parts hold.
        let mut loaded = loaded;
        again.save(&journal, &mut loaded).unwrap();
        assert_eq!(loaded.parts.files.len(), 2);
    }

    /// A note's history only grows, and each letter someone types saves the
    /// state several times.
    #[test]
    fn a_save_after_one_edit_leaves_a_long_history_alone() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let mut state = filled(2);
        for counter in 100..20_000 {
            state.log.live.apply(live_op(rid(0), counter));
        }
        let mut saved = Saved::default();
        saved.save(&journal, &mut state).unwrap();
        for counter in 20_000..20_003 {
            state.log.live.apply(live_op(rid(0), counter));
            saved.save(&journal, &mut state).unwrap();
        }
        let sizes: Vec<u64> = state.parts.files.iter().map(|f| f.bytes).collect();
        assert_eq!(sizes.len(), 4);
        assert!(sizes[1..].iter().all(|size| *size < 2_000), "{sizes:?}");
        let (mut loaded, mut again) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&loaded), json(&state));

        // A record another attempt replaced rewrites the note's entry, as
        // does a delete the floor dropped.
        loaded
            .log
            .live
            .remove(&rid(0), &live_op(rid(0), 20_001).digest);
        again.save(&journal, &mut loaded).unwrap();
        let (mut last, mut once_more) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&last), json(&loaded));
        let mut delete = live_op(rid(77), 30_000);
        delete.delete = true;
        last.log.live.apply(delete);
        once_more.save(&journal, &mut last).unwrap();
        assert_eq!(last.log.live.apply_floor(0, 40_000, 40_000).len(), 1);
        once_more.save(&journal, &mut last).unwrap();
        let (loaded, _) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&loaded), json(&last));
    }

    #[test]
    fn parts_compact_once_they_outgrow_the_first() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let mut state = filled(10);
        let mut saved = Saved::default();
        for n in 0..(MOST_PARTS as u32 + 5) {
            state
                .objects
                .insert(rid(n % 10), object(&format!("edit {n}")));
            saved.save(&journal, &mut state).unwrap();
        }
        assert!(state.parts.files.len() < MOST_PARTS);
        let on_disk = std::fs::read_dir(journal.dir().join(STATE_PARTS))
            .unwrap()
            .count();
        assert_eq!(
            on_disk,
            state.parts.files.len(),
            "compaction removed the rest"
        );
        let (loaded, _) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&loaded), json(&state));
    }

    #[test]
    fn a_save_cut_short_before_the_state_file_leaves_the_earlier_state() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let mut state = filled(5);
        let mut saved = Saved::default();
        saved.save(&journal, &mut state).unwrap();
        let earlier = json(&state);
        // The part file of a save that never wrote its state file.
        let mut next = state.parts.clone();
        state.objects.insert(rid(1), object("never committed"));
        let file = write_part(
            &journal,
            &mut next,
            &[ChangeRef::Object(rid(1), state.objects.get(&rid(1)))],
        )
        .unwrap();
        assert!(part(&journal, file.number).exists());

        let (loaded, mut saved) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&loaded), earlier);
        assert!(!part(&journal, file.number).exists(), "the stray part goes");
        // The next save takes that number again, and loads.
        let mut loaded = loaded;
        loaded.objects.insert(rid(2), object("committed"));
        saved.save(&journal, &mut loaded).unwrap();
        let (again, _) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&again), json(&loaded));
    }

    #[test]
    fn a_part_that_changed_went_or_came_from_another_journal_is_refused() {
        let secrets = Memory::default();
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let journal_a = open(a.path(), &secrets);
        let journal_b = open(b.path(), &secrets);
        let mut state_a = filled(5);
        let mut state_b = filled(5);
        state_b.objects.insert(rid(1), object("other"));
        Saved::default().save(&journal_a, &mut state_a).unwrap();
        Saved::default().save(&journal_b, &mut state_b).unwrap();

        // A part copied from another journal under the same key keeps a
        // valid keyed hash, but not the one the state file pins.
        let original = std::fs::read(part(&journal_a, 0)).unwrap();
        std::fs::copy(part(&journal_b, 0), part(&journal_a, 0)).unwrap();
        assert!(matches!(
            Saved::load(&journal_a),
            Err(JournalError::Refused)
        ));

        let mut changed = original.clone();
        let last = changed.len() - 2;
        changed[last] ^= 1;
        std::fs::write(part(&journal_a, 0), &changed).unwrap();
        assert!(matches!(
            Saved::load(&journal_a),
            Err(JournalError::Refused)
        ));

        std::fs::remove_file(part(&journal_a, 0)).unwrap();
        assert!(matches!(
            Saved::load(&journal_a),
            Err(JournalError::Refused)
        ));

        std::fs::write(part(&journal_a, 0), &original).unwrap();
        assert!(Saved::load(&journal_a).unwrap().is_some());
    }

    #[test]
    fn a_journal_written_whole_loads_and_its_next_save_moves_it_to_parts() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let state = filled(5);
        journal.write(STATE_FILE, &state).unwrap();
        let (mut loaded, mut saved) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&loaded), json(&state));
        saved.save(&journal, &mut loaded).unwrap();
        let stored: State = journal.read(STATE_FILE).unwrap().unwrap();
        assert!(stored.objects.is_empty());
        let (again, _) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&again), json(&state));
    }

    #[test]
    fn an_entry_in_both_the_state_file_and_a_part_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let mut state = filled(5);
        Saved::default().save(&journal, &mut state).unwrap();
        // The state file as it was written, with an object put back.
        let mut stored: State = journal.read(STATE_FILE).unwrap().unwrap();
        stored.objects.insert(rid(1), object("twice"));
        journal.write(STATE_FILE, &stored).unwrap();
        assert!(matches!(Saved::load(&journal), Err(JournalError::Refused)));
    }

    #[test]
    fn an_outbox_out_of_counter_order_stays_in_the_state_file() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let mut state = filled(3);
        let mut saved = Saved::default();
        saved.save(&journal, &mut state).unwrap();
        state.outbox.swap(0, 1);
        saved.save(&journal, &mut state).unwrap();
        let stored: State = journal.read(STATE_FILE).unwrap().unwrap();
        assert_eq!(stored.outbox.len(), 3);
        let (loaded, mut saved) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&loaded), json(&state));
        // Back in order, it returns to the parts.
        let mut loaded = loaded;
        loaded.outbox.swap(0, 1);
        saved.save(&journal, &mut loaded).unwrap();
        let (again, _) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&again), json(&loaded));
    }

    #[test]
    fn a_part_naming_a_domain_or_device_the_state_file_lacks_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let mut state = filled(5);
        Saved::default().save(&journal, &mut state).unwrap();
        let stored: State = journal.read(STATE_FILE).unwrap().unwrap();

        let mut no_frame = stored.clone();
        no_frame.restricted.clear();
        journal.write(STATE_FILE, &no_frame).unwrap();
        assert!(matches!(Saved::load(&journal), Err(JournalError::Refused)));

        let mut no_devices = stored.clone();
        no_devices.log.verifier = sync_protocol::chain::ChainVerifier::new();
        journal.write(STATE_FILE, &no_devices).unwrap();
        assert!(matches!(Saved::load(&journal), Err(JournalError::Refused)));

        journal.write(STATE_FILE, &stored).unwrap();
        assert!(Saved::load(&journal).unwrap().is_some());
    }

    #[test]
    fn records_counted_out_of_log_order_stay_in_the_state_file() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let mut state = filled(3);
        let mut saved = Saved::default();
        saved.save(&journal, &mut state).unwrap();
        state.log.checkpoints.since.swap(0, 2);
        saved.save(&journal, &mut state).unwrap();
        let stored: State = journal.read(STATE_FILE).unwrap().unwrap();
        assert_eq!(stored.log.checkpoints.since.len(), 3);
        let (loaded, _) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&loaded), json(&state));
    }

    #[test]
    fn a_save_writes_the_objects_a_change_touched_and_nothing_when_none_changed() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = open(root.path(), &secrets);
        let mut state = filled(50);
        let mut saved = Saved::default();
        saved.save(&journal, &mut state).unwrap();
        let file = journal.dir().join(STATE_FILE);

        // Nothing changed: no part and no state file goes to disk.
        std::fs::remove_file(&file).unwrap();
        saved.save(&journal, &mut state).unwrap();
        assert!(!file.exists());
        assert_eq!(state.parts.files.len(), 1);

        // A change through the map writes that object alone.
        state.objects.get_mut(&rid(7)).unwrap().object_id = "edited".into();
        saved.save(&journal, &mut state).unwrap();
        assert!(file.exists());
        let (changes, _): (Vec<Change>, Digest) =
            journal.read_keyed(&part_name(1)).unwrap().unwrap();
        assert!(
            matches!(changes.as_slice(), [Change::Object(r, Some(o))] if *r == rid(7) && o.object_id == "edited"),
            "one object"
        );
        // An object touched but left as it was writes nothing.
        let _ = state.objects.get_mut(&rid(8));
        saved.save(&journal, &mut state).unwrap();
        assert_eq!(state.parts.files.len(), 2);
        let (loaded, _) = Saved::load(&journal).unwrap().unwrap();
        assert_eq!(json(&loaded), json(&state));
    }
}
