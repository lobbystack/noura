//! Presence on the desktop client (docs/workspace-format/sync-v2.md §23):
//! each collaborator's cursors and selections, encrypted under the presence
//! subkey of the domain's current epoch on a channel derived from the note's
//! `rid`, and gone 30 seconds after their last record.
//!
//! Selections travel as yrs relative positions, so a cursor stays on its
//! character as text changes around it; only the note's document in the
//! sandbox reads them.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use collab_sandbox::{Selected, SharedNote};
use editor_core::text_mode::Moment;
use sync_protocol::codec::{Bytes, List};
use sync_protocol::crypto::random_nonce;
use sync_protocol::messages::{Frame, MAX_SUBSCRIBE};
use sync_protocol::records::{
    MAX_POSITION_LEN, MAX_SELECTIONS, Presence, PresencePayload, PresenceState, Selection, Signed,
    presence_channel, within_clock_window,
};
use sync_protocol::types::{Id, Nonce};

use super::{SyncError, SyncService, WorkspaceSync, random, unix_now};

/// How long a cursor stays after its last record.
pub const CURSOR_LIFETIME: Duration = Duration::from_secs(30);
/// Marker in `Selection::anchor` identifying an encrypted executor presence
/// payload inside `sync-v2.md` §23 `Frame::Presence`.
const EXECUTOR_ANCHOR: &[u8] = b"exec:v1";
/// How often a note's record goes out again while your selection stays
/// put, so a resting cursor stays and someone who just opened the note
/// finds it.
pub const CURSOR_REFRESH: Duration = Duration::from_secs(15);

/// A selection of this device, in UTF-16 offsets of the note's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionRange {
    /// Where the selection starts from.
    pub anchor: u32,
    /// Where the cursor sits.
    pub head: u32,
}

/// How long a name stays beside a cursor that stopped moving.
pub const NAME_SHOWS: Duration = Duration::from_secs(3);
/// How often the names are read again.
const NAMES_EVERY: Duration = Duration::from_secs(5);

/// A collaborator's cursor in a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// The collaborator's device.
    pub device: Id,
    /// Which of the eight cursor colors they show in: the same for each of
    /// a person's devices, and different from everyone else's in the note
    /// while eight people or fewer are in it.
    pub color: u8,
    /// Whether they're typing.
    pub active: bool,
    /// The person's name, for a while after their cursor moved. Your own
    /// other devices have none, nor does a member who gave no name.
    pub name: Option<String>,
    /// Their selections, in UTF-16 offsets of the note's document.
    pub selections: Vec<SelectionRange>,
    /// When the document's offsets were these, for an editor to find them
    /// in the text it shows.
    pub moment: Moment,
    /// When their last record came, which says how long the cursor stays.
    pub heard: Instant,
    /// When the cursor last moved, which says how long the name stays.
    pub moved: Instant,
}

impl Cursor {
    /// The cursor as of `now`, or `None` once it's gone. The sync thread
    /// can be waiting on the network when its time comes.
    pub fn as_of(mut self, now: Instant) -> Option<Self> {
        if now.saturating_duration_since(self.moved) >= NAME_SHOWS {
            self.name = None;
        }
        (now.saturating_duration_since(self.heard) < CURSOR_LIFETIME).then_some(self)
    }

    /// When time alone next changes the cursor.
    pub fn changes_at(&self) -> Instant {
        match self.name {
            Some(_) => self.moved + NAME_SHOWS,
            None => self.heard + CURSOR_LIFETIME,
        }
    }
}

/// What a device last heard from one of a collaborator's sessions.
#[derive(Clone, Debug)]
struct Heard {
    rid: Id,
    state: PresenceState,
    selections: Vec<Selected>,
    /// The selections before, which show while the text these point at
    /// hasn't arrived.
    before: Vec<Selected>,
    at: Instant,
    /// When the selections last changed, or the person last typed.
    moved: Instant,
}

/// What a note's record told of your selections: where they were, what
/// that was in the document, and whether you were typing.
type Told = (Vec<SelectionRange>, Option<Vec<Selected>>, bool);

/// What a folder's sync client keeps of presence, in memory.
#[derive(Debug, Default)]
pub struct PresenceRuntime {
    /// This connection's session, drawn when the channel opens.
    session: Option<Id>,
    sequence: u64,
    /// Each open note's selections as they stand.
    selections: BTreeMap<Id, (Vec<SelectionRange>, bool)>,
    /// What each note's last record told, and when.
    sent: BTreeMap<Id, (Told, Instant)>,
    /// The channels the server knows of.
    subscribed: BTreeSet<Id>,
    /// What each collaborator's session last said.
    heard: BTreeMap<(Id, Id), Heard>,
    /// The names of the people in the notes, and when they were read.
    names: Option<(Instant, BTreeMap<Id, Option<String>>)>,
    /// The note the last presence record told of.
    last_sent: Option<Id>,
    /// The highest sequence seen for each device and session during an
    /// epoch.
    sequences: BTreeMap<(Id, Id, Id, u64), u64>,
    /// This device's own executor presence payload, when acting as a
    /// computer or runner.
    local_executor: Option<crate::ai::ExecutorPresence>,
    /// When this device last advertised `local_executor`.
    executor_sent: Option<(crate::ai::ExecutorPresence, Instant)>,
    /// Online executors of this account heard over realtime presence.
    executors: BTreeMap<(Id, Id), (crate::ai::ExecutorPresence, Instant)>,
}

/// Where the selections are in the note's document, and when. One whose
/// text isn't here yet is left out.
fn located(note: &SharedNote, selections: &[Selected]) -> (Vec<SelectionRange>, Moment) {
    let positions = selections
        .iter()
        .flat_map(|(anchor, head)| [anchor.clone(), head.clone()])
        .collect();
    let Ok((offsets, moment)) = note.locate(positions) else {
        return (Vec::new(), Moment::default());
    };
    let ranges = offsets
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|[anchor, head]| {
            Some(SelectionRange {
                anchor: (*anchor)?,
                head: (*head)?,
            })
        })
        .collect();
    (ranges, moment)
}

impl WorkspaceSync {
    /// A new connection: a new session, with no subscription yet.
    pub fn presence_connected(&mut self) -> Result<(), SyncError> {
        self.presence.session = Some(random(Id::random())?);
        self.presence.sequence = 0;
        self.presence.subscribed.clear();
        self.presence.sent.clear();
        self.presence.executor_sent = None;
        Ok(())
    }

    /// Advertise this device's executor presence payload over realtime sync,
    /// or `None` for client-only devices.
    pub fn set_local_executor(&mut self, presence: Option<crate::ai::ExecutorPresence>) {
        self.presence.local_executor = presence;
    }

    /// Whether periodic presence ticks should run for executor presence even
    /// when no note is open.
    pub fn executor_presence_active(&self) -> bool {
        self.presence.local_executor.is_some()
    }

    /// Online executors of this account heard within [`CURSOR_LIFETIME`].
    pub fn online_executors(&mut self, now: Instant) -> Vec<crate::ai::ExecutorPresence> {
        self.presence
            .executors
            .retain(|_, (_, at)| now.saturating_duration_since(*at) < CURSOR_LIFETIME);
        self.presence
            .executors
            .values()
            .map(|(presence, _)| presence.clone())
            .collect()
    }

    /// Sets this device's selections in the note at `path`.
    pub fn set_selections(&mut self, path: &str, ranges: Vec<SelectionRange>, active: bool) {
        if let Some(rid) = self.rid_at(path) {
            self.set_note_selections(rid, ranges, active);
        }
    }

    /// Sets this device's selections in the note.
    pub fn set_note_selections(&mut self, rid: Id, ranges: Vec<SelectionRange>, active: bool) {
        self.presence.selections.insert(rid, (ranges, active));
    }

    /// Stops telling others of this device's selections in the note.
    pub(super) fn close_presence(&mut self, rid: &Id) {
        self.presence.selections.remove(rid);
        self.presence.sent.remove(rid);
    }

    /// The current epoch's key and record digest for `rid`'s domain.
    fn presence_epoch(
        &mut self,
        rid: &Id,
    ) -> Option<(
        Id,
        u64,
        sync_protocol::types::SecretKey,
        sync_protocol::types::Digest,
    )> {
        let domain = self.object_domain(rid);
        self.in_domain(domain, |sync| {
            let epoch = sync.state.epochs.last()?;
            let key = sync.keys.get(&epoch.body.epoch)?.clone();
            Some((sync.state.domain, epoch.body.epoch, key, epoch.digest()))
        })
    }

    /// The channels of the notes this device has open, plus the workspace's
    /// encrypted executor-presence channel.
    fn wanted_channels(&mut self) -> BTreeMap<Id, Id> {
        let rids: Vec<Id> = self.text_open_notes();
        let mut channels = BTreeMap::new();
        let exec_rid = crate::ai::executor_presence_rid(&self.state.workspace);
        if let Some((_, _, key, _)) = self.presence_epoch(&exec_rid) {
            channels.insert(presence_channel(&key, &exec_rid), exec_rid);
        }
        for rid in rids.into_iter().take(MAX_SUBSCRIBE.saturating_sub(1)) {
            if let Some((_, _, key, _)) = self.presence_epoch(&rid) {
                channels.insert(presence_channel(&key, &rid), rid);
            }
        }
        channels
    }

    /// The frames to send on this tick: a subscribe when the open notes
    /// changed, and a presence record for each note whose selection changed.
    pub fn presence_frames(&mut self) -> Result<Vec<Frame>, SyncError> {
        self.presence_frames_at(Instant::now())
    }

    /// [`Self::presence_frames`] as of `now`.
    pub fn presence_frames_at(&mut self, now: Instant) -> Result<Vec<Frame>, SyncError> {
        let Some(session) = self.presence.session else {
            return Ok(Vec::new());
        };
        let mut frames = Vec::new();
        let channels = self.wanted_channels();
        let wanted: BTreeSet<Id> = channels.keys().copied().collect();
        if wanted != self.presence.subscribed {
            self.presence.subscribed = wanted;
            frames.push(Frame::Subscribe {
                channels: List(self.presence.subscribed.iter().copied().collect()),
            });
        }
        let changed: Vec<(Id, Told)> = self
            .presence
            .selections
            .iter()
            .map(|(rid, (ranges, active))| {
                let selected = self.text_shared(rid).and_then(|note| note.selected());
                (*rid, (ranges.clone(), selected, *active))
            })
            .filter(|(rid, (ranges, selected, active))| {
                self.presence.sent.get(rid).is_none_or(|(sent, at)| {
                    // Letters you type or others add ahead of your caret
                    // move its offset, but not what it sticks to.
                    let same = match selected {
                        Some(_) => sent.1 == *selected,
                        None => sent.0 == *ranges,
                    };
                    !same
                        || sent.2 != *active
                        || now.saturating_duration_since(*at) >= CURSOR_REFRESH
                })
            })
            .collect();
        // At most two records a second, on the 500 ms tick (§23), taking
        // the changed notes in turn so a busy one can't starve the others.
        let next = self
            .presence
            .last_sent
            .and_then(|last| changed.iter().position(|(rid, _)| *rid > last));
        if let Some((rid, told)) = changed.into_iter().nth(next.unwrap_or(0)) {
            self.presence.last_sent = Some(rid);
            if let Some(frame) = self.presence_record(session, rid, &told)? {
                frames.push(frame);
            }
            self.presence.sent.insert(rid, (told, now));
        }
        if let Some(executor) = self.presence.local_executor.clone() {
            let due = self
                .presence
                .executor_sent
                .as_ref()
                .is_none_or(|(sent, at)| {
                    *sent != executor || now.saturating_duration_since(*at) >= CURSOR_REFRESH
                });
            if due && let Some(frame) = self.executor_presence_record(session, &executor)? {
                frames.push(frame);
                self.presence.executor_sent = Some((executor, now));
            }
        }
        Ok(frames)
    }

    fn executor_presence_record(
        &mut self,
        session: Id,
        executor: &crate::ai::ExecutorPresence,
    ) -> Result<Option<Frame>, SyncError> {
        let rid = crate::ai::executor_presence_rid(&self.state.workspace);
        let Some((domain, epoch, key, record)) = self.presence_epoch(&rid) else {
            return Ok(None);
        };
        let encoded =
            serde_json::to_vec(executor).map_err(|error| SyncError::Invalid(error.to_string()))?;
        if encoded.len() > MAX_POSITION_LEN {
            return Ok(None);
        }
        self.presence.sequence += 1;
        let mut body = Presence {
            workspace: self.state.workspace,
            domain,
            epoch,
            device: self.credentials.keys.device(),
            session,
            sequence: self.presence.sequence,
            minute: (unix_now() / 60) as u32,
            channel: presence_channel(&key, &rid),
            nonce: Nonce::ZERO,
            ciphertext: Bytes(Vec::new()),
        };
        let payload = PresencePayload {
            rid,
            state: if executor.active_runs > 0 {
                PresenceState::Active
            } else {
                PresenceState::Idle
            },
            selections: List(vec![Selection {
                anchor: Bytes(EXECUTOR_ANCHOR.to_vec()),
                head: Bytes(encoded),
            }]),
        };
        body.seal_payload(&payload, &key, &record, random(random_nonce())?)
            .map_err(|error| SyncError::Invalid(error.to_string()))?;
        Ok(Some(Frame::Presence {
            record: Signed::sign(body, self.credentials.keys.signing()),
        }))
    }

    fn presence_record(
        &mut self,
        session: Id,
        rid: Id,
        (ranges, selected, active): &Told,
    ) -> Result<Option<Frame>, SyncError> {
        let Some((domain, epoch, key, record)) = self.presence_epoch(&rid) else {
            return Ok(None);
        };
        let Some(note) = self.text_shared(&rid) else {
            return Ok(None);
        };
        let selected = selected.clone().unwrap_or_else(|| {
            let position = |index| note.encode_position(index, true).ok();
            ranges
                .iter()
                .filter_map(|range| Some((position(range.anchor)?, position(range.head)?)))
                .collect()
        });
        let mut selections = Vec::new();
        for (anchor, head) in selected.into_iter().take(MAX_SELECTIONS) {
            if anchor.len() > MAX_POSITION_LEN || head.len() > MAX_POSITION_LEN {
                continue;
            }
            selections.push(Selection {
                anchor: Bytes(anchor),
                head: Bytes(head),
            });
        }
        self.presence.sequence += 1;
        let mut body = Presence {
            workspace: self.state.workspace,
            domain,
            epoch,
            device: self.credentials.keys.device(),
            session,
            sequence: self.presence.sequence,
            minute: (unix_now() / 60) as u32,
            channel: presence_channel(&key, &rid),
            nonce: Nonce::ZERO,
            ciphertext: Bytes(Vec::new()),
        };
        let payload = PresencePayload {
            rid,
            state: if *active {
                PresenceState::Active
            } else {
                PresenceState::Idle
            },
            selections: List(selections),
        };
        body.seal_payload(&payload, &key, &record, random(random_nonce())?)
            .map_err(|error| SyncError::Invalid(error.to_string()))?;
        Ok(Some(Frame::Presence {
            record: Signed::sign(body, self.credentials.keys.signing()),
        }))
    }

    /// Takes in a presence record, or drops it: the receivers' checks of
    /// §23 keep out a record under an old epoch, from outside the clock
    /// window, or that repeats an earlier sequence, as a server that
    /// forwards an old record would send. Returns whether it took it.
    pub fn take_presence(&mut self, record: &Signed<Presence>, now: Instant) -> bool {
        let body = &record.body;
        let channels = self.wanted_channels();
        let Some(rid) = channels.get(&body.channel).copied() else {
            return false;
        };
        let Some((domain, epoch, key, digest)) = self.presence_epoch(&rid) else {
            return false;
        };
        if body.domain != domain
            || body.workspace != self.state.workspace
            || body.epoch != epoch
            || !within_clock_window(body.minute, (unix_now() / 60) as u32)
        {
            return false;
        }
        let signed = self
            .remote
            .as_ref()
            .and_then(|remote| remote.policy.head_snapshot().devices.get(&body.device))
            .is_some_and(|device| record.verify(&device.card.signing_public).is_ok());
        if !signed {
            return false;
        }
        let position = (body.device, body.session, body.domain, body.epoch);
        if self
            .presence
            .sequences
            .get(&position)
            .is_some_and(|seen| body.sequence <= *seen)
        {
            return false;
        }
        let Ok(payload) = body.open_payload(&key, &digest) else {
            return false;
        };
        if payload.rid != rid {
            return false;
        }
        let exec_rid = crate::ai::executor_presence_rid(&self.state.workspace);
        if rid == exec_rid {
            // Only accept executor presence from active devices of our own account.
            let same_account = self
                .remote
                .as_ref()
                .and_then(|remote| remote.policy.head_snapshot().devices.get(&body.device))
                .is_some_and(|device| device.card.account == self.credentials.account);
            if !same_account {
                return false;
            }
            let Some(selection) = payload.selections.0.first() else {
                return false;
            };
            if selection.anchor.0.as_slice() != EXECUTOR_ANCHOR {
                return false;
            }
            let Ok(executor) =
                serde_json::from_slice::<crate::ai::ExecutorPresence>(&selection.head.0)
            else {
                return false;
            };
            if executor.device_id != body.device.to_hex() {
                return false;
            }
            self.presence.sequences.insert(position, body.sequence);
            self.presence
                .executors
                .insert((body.device, body.session), (executor, now));
            return true;
        }
        self.presence.sequences.insert(position, body.sequence);
        let selections: Vec<_> = payload
            .selections
            .iter()
            .map(|s| (s.anchor.0.clone(), s.head.0.clone()))
            .collect();
        // A cursor at rest goes out again in time, which moves nothing.
        let last = self.presence.heard.remove(&(body.device, body.session));
        // Someone who just came in hasn't heard where you are.
        if last.as_ref().is_none_or(|last| last.rid != rid) {
            self.presence.sent.remove(&rid);
        }
        let (before, moved) = match last {
            Some(last) if last.rid == rid && last.selections == selections => {
                (last.before, last.moved)
            }
            Some(last) if last.rid == rid => (last.selections, now),
            _ => (Vec::new(), now),
        };
        self.presence.heard.insert(
            (body.device, body.session),
            Heard {
                rid,
                state: payload.state,
                selections,
                before,
                at: now,
                moved,
            },
        );
        true
    }

    /// `device` changed the note's text, which counts as moving there: its
    /// name shows while the person types.
    pub(super) fn heard_typing(&mut self, rid: &Id, device: &Id) {
        for ((from, _), heard) in &mut self.presence.heard {
            if from == device && heard.rid == *rid {
                heard.moved = Instant::now();
            }
        }
    }

    /// The session ended, so its cursors and executor presence go.
    pub fn presence_gone(&mut self, device: Id, session: Id) {
        self.presence.heard.remove(&(device, session));
        self.presence.executors.remove(&(device, session));
    }

    /// The collaborators' cursors in the note at `path` as of `now`: each
    /// goes 30 seconds after its last record.
    pub fn cursors(&mut self, path: &str, now: Instant) -> Vec<Cursor> {
        match self.rid_at(path) {
            Some(rid) => self.note_cursors(rid, now),
            None => Vec::new(),
        }
    }

    /// The collaborators' cursors in the note as of `now`.
    pub fn note_cursors(&mut self, rid: Id, now: Instant) -> Vec<Cursor> {
        self.presence
            .heard
            .retain(|_, heard| now.saturating_duration_since(heard.at) < CURSOR_LIFETIME);
        let Some(note) = self.text_shared(&rid) else {
            return Vec::new();
        };
        let accounts: BTreeMap<Id, Id> = self
            .presence
            .heard
            .iter()
            .filter(|(_, heard)| heard.rid == rid)
            .map(|((device, _), _)| (*device, self.account_of_device(device).unwrap_or(*device)))
            .collect();
        let people: BTreeSet<Id> = accounts.values().copied().collect();
        let colors = person_colors(&people);
        let names = self.names_of(&people, now);
        let mut cursors = Vec::new();
        for ((device, _), heard) in &self.presence.heard {
            if heard.rid != rid {
                continue;
            }
            let (mut selections, mut moment) = located(&note, &heard.selections);
            if selections.is_empty() && !heard.selections.is_empty() {
                (selections, moment) = located(&note, &heard.before);
            }
            cursors.push(Cursor {
                device: *device,
                color: colors[&accounts[device]],
                active: heard.state == PresenceState::Active,
                name: names
                    .get(&accounts[device])
                    .filter(|_| now.saturating_duration_since(heard.moved) < NAME_SHOWS)
                    .cloned(),
                selections,
                moment,
                heard: heard.at,
                moved: heard.moved,
            });
        }
        cursors
    }

    /// The names of `people` other than you, read again every few seconds.
    fn names_of(&mut self, people: &BTreeSet<Id>, now: Instant) -> BTreeMap<Id, String> {
        let own = self.credentials.account;
        let others = || people.iter().filter(move |account| **account != own);
        let fresh = self.presence.names.as_ref().is_some_and(|(at, names)| {
            now.saturating_duration_since(*at) < NAMES_EVERY
                && others().all(|account| names.contains_key(account))
        });
        if !fresh {
            let names = others()
                .map(|account| (*account, self.name_of(account)))
                .collect();
            self.presence.names = Some((now, names));
        }
        self.presence
            .names
            .iter()
            .flat_map(|(_, names)| names)
            .filter_map(|(account, name)| Some((*account, name.clone()?)))
            .collect()
    }

    /// Acts on the server's refusal of a presence record (§23): rotates a
    /// domain whose rotation is pending when the device holds the key, and
    /// fetches policy and keys otherwise.
    pub(super) async fn presence_refused(
        &mut self,
        service: &mut SyncService,
        code: &str,
    ) -> Result<(), SyncError> {
        match code {
            "rotation_pending" | "epoch_stale" | "forbidden" => {
                match self.refresh(service).await {
                    Ok(()) | Err(SyncError::KeyMissing) => {}
                    Err(error) => return Err(error),
                }
                if code == "rotation_pending"
                    && let Some(remote) = self.remote.as_mut()
                    && service.rotation_pending(remote)
                {
                    service.rotate_if_pending(remote).await?;
                    let remote = self.remote.take().expect("just used");
                    self.adopt(remote)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// How many colors cursors show in.
pub const CURSOR_COLORS: u8 = 8;

/// A color for each person in a note: the one their account ID picks, or
/// the next free one. Colors repeat only past [`CURSOR_COLORS`] people.
fn person_colors(people: &BTreeSet<Id>) -> BTreeMap<Id, u8> {
    let mut taken = [false; CURSOR_COLORS as usize];
    let mut colors = BTreeMap::new();
    for person in people {
        let picked = person.0[0] % CURSOR_COLORS;
        let free = (0..CURSOR_COLORS)
            .map(|step| (picked + step) % CURSOR_COLORS)
            .find(|color| !taken[usize::from(*color)]);
        let color = free.unwrap_or(picked);
        taken[usize::from(color)] = true;
        colors.insert(*person, color);
    }
    colors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_whose_ids_pick_one_color_still_differ() {
        let people: BTreeSet<Id> = [Id([8; 16]), Id([16; 16]), Id([0; 16])].into();
        let colors = person_colors(&people);
        let distinct: BTreeSet<u8> = colors.values().copied().collect();
        assert_eq!(distinct.len(), 3, "{colors:?}");
    }

    #[test]
    fn colors_repeat_only_past_eight_people() {
        let people: BTreeSet<Id> = (0..8).map(|n| Id([n * 8; 16])).collect();
        let distinct: BTreeSet<u8> = person_colors(&people).values().copied().collect();
        assert_eq!(distinct.len(), 8);
        let more: BTreeSet<Id> = (0..12).map(|n| Id([n; 16])).collect();
        assert_eq!(person_colors(&more).len(), 12);
    }
}
