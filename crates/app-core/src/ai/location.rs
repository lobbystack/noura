//! Where a run runs: the location chip's words, the places a Move menu
//! lists, the one-line confirmation when something stays behind, and the
//! move request that hands the run's lease to another device. Ticket 31
//! supplies the facts of what a run keeps on this computer; here they are
//! a small record the kernel can fill from it and tests can set.

use std::collections::HashMap;

use local_core::{ChatMessage, ChatMessageKind, ChatMessageStatus, WorkspaceEngine};
use plugin_host::{AiRun, ServiceError};
use serde_json::Value;
use sync_protocol::types::Id;
use workspace_format::orb::{OrbRun, RunStatus};

use super::{Ai, lock, orbs};
use crate::{Platform, ai::copy, i18n::Lang};

/// Whether Noura offers to run Orbs away from your computers: Keep Orbs
/// running, Runners, and Noura Cloud as a place to move a run. No server
/// runs them yet, so it stays off; set it to `true` to offer them again.
pub(super) const RUNS_ORBS_ON_SERVERS: bool = false;

/// The stable ID of Noura Cloud as a place.
pub const NOURA_CLOUD: &str = "noura-cloud";

/// Where a run runs, or where a new one can start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// This device, named for its platform.
    ThisDevice(Platform),
    /// Another of your computers, by its sync name.
    Device { id: String, name: String },
    /// Noura's runner in your paid plan.
    NouraCloud,
    /// One of your self-hosted runners.
    Runner { id: String, name: String },
    /// A move to `to` is under way.
    Moving { to: Box<Location> },
}

impl Location {
    /// The place's stable ID.
    pub fn id(&self) -> String {
        match self {
            Self::ThisDevice(_) => copy::THIS_DEVICE.to_owned(),
            Self::Device { id, .. } => id.clone(),
            Self::NouraCloud => NOURA_CLOUD.to_owned(),
            Self::Runner { id, .. } => format!("runner:{id}"),
            Self::Moving { to } => to.id(),
        }
    }

    /// The place's name on `platform`: `This Mac`, a device's name,
    /// `Noura Cloud`, a runner's name, or `Moving…`.
    pub fn name(&self, platform: Platform) -> String {
        self.name_in(platform, Lang::En)
    }

    /// The place's name on `platform`, localized for `lang`.
    pub fn name_in(&self, platform: Platform, lang: Lang) -> String {
        match self {
            Self::ThisDevice(_) => copy::this_device_in(platform, lang).to_owned(),
            Self::Device { name, .. } | Self::Runner { name, .. } => {
                lang.message(name).into_owned()
            }
            Self::NouraCloud => "Noura Cloud".to_owned(),
            Self::Moving { .. } => lang.pick("Moving…", "Déplacement…", "Moviendo…").to_owned(),
        }
    }

    /// Whether this device is the place.
    pub fn is_this_device(&self) -> bool {
        matches!(self, Self::ThisDevice(_))
    }

    /// Whether a move to `to` is under way.
    pub fn is_moving(&self) -> bool {
        matches!(self, Self::Moving { .. })
    }

    /// This location as a run record's `place` stores it.
    pub fn stored(&self) -> String {
        self.id()
    }

    /// The location a run record's `place` names.
    pub fn from_stored(id: &str, platform: Platform) -> Option<Self> {
        if id == copy::THIS_DEVICE {
            return Some(Self::ThisDevice(platform));
        }
        if id == NOURA_CLOUD {
            return Some(Self::NouraCloud);
        }
        if let Some(runner) = id.strip_prefix("runner:") {
            let name = format!("Runner {}", &runner[..runner.len().min(8)]);
            return Some(Self::Runner {
                id: runner.to_owned(),
                name,
            });
        }
        if Id::from_hex(id).is_some() {
            let name = format!("Computer {}", &id[..id.len().min(8)]);
            return Some(Self::Device {
                id: id.to_owned(),
                name,
            });
        }
        None
    }
}

/// Why a place can't be picked now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// The device is off.
    Off,
    /// The device is asleep.
    Asleep,
    /// Noura Cloud needs the paid plan.
    NeedsPlan,
}

impl Unavailable {
    /// The word shown at the place's end: `Off`, `Asleep` or `See plans`.
    pub fn label(self) -> &'static str {
        self.label_in(crate::i18n::Lang::En)
    }

    /// The word shown at the place's end, localized for `lang`.
    pub fn label_in(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::Off => lang.pick("Off", "Inactif", "Apagado"),
            Self::Asleep => lang.pick("Asleep", "En veille", "En reposo"),
            Self::NeedsPlan => lang.pick("See plans", "Voir les forfaits", "Ver planes"),
        }
    }
}

/// One place in a Move menu or a composer's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub location: Location,
    /// Its name, such as `This Mac` or `Home server`.
    pub name: String,
    /// It's where the run runs now.
    pub current: bool,
    /// Why it can't be picked now, if it can't.
    pub unavailable: Option<Unavailable>,
}

/// The location chip and the menu it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveMenu {
    /// Where the run runs now, or a move's destination while it moves.
    pub current: Location,
    /// The run works there now, away from this device.
    pub works_elsewhere: bool,
    pub places: Vec<Place>,
    /// Why the run can't move, in one line such as `Stays on this Mac
    /// while it uses Keynote.`
    pub stuck: Option<String>,
    /// The one-line confirmation, after a pick leaves something behind:
    /// `Stops \`npm test\`.`, `Signs out of github.com.`, or both.
    pub confirm: Option<String>,
}

impl MoveMenu {
    /// The chip's words: `This Mac`, `Moving…`, or `Running on Noura
    /// Cloud` while the run works somewhere else.
    pub fn chip(&self, platform: Platform, lang: Lang) -> String {
        let place = self.current.name_in(platform, lang);
        if !self.works_elsewhere {
            return place;
        }
        match lang {
            Lang::En => format!("Running on {place}"),
            Lang::Fr => format!("En cours sur {place}"),
            Lang::Es => format!("En ejecución en {place}"),
        }
    }

    /// Whether the chip shows a spinner.
    pub fn moving(&self) -> bool {
        self.current.is_moving()
    }
}

/// Why a run can't move from this computer: it uses something only this
/// computer has, as ticket 31's facts will say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StuckReason {
    /// It drives an app through Computer Use.
    UsesApp(String),
    /// It reads or writes files outside the workspace.
    FilesOutside,
    /// It uses the person's own browser.
    OwnBrowser,
}

impl StuckReason {
    /// The line shown in the menu, such as `Stays on this Mac while it
    /// uses Keynote.`
    pub fn line(&self, platform: Platform) -> String {
        let here = copy::this_device_in_a_sentence(platform);
        match self {
            Self::UsesApp(app) => format!("Stays on {here} while it uses {app}."),
            Self::FilesOutside => {
                format!("Stays on {here} while it uses files outside the workspace.")
            }
            Self::OwnBrowser => format!("Stays on {here} while it uses your browser."),
        }
    }
}

/// What a run would leave behind if it moved, and what ties it to this
/// computer. Ticket 31 supplies these facts; tests set them directly.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoveFacts {
    /// A command it keeps running here.
    pub command: Option<String>,
    /// A site whose sign-in stays here.
    pub sign_in_host: Option<String>,
    /// Why it can't move at all, from what it uses on this computer.
    pub stuck: Option<StuckReason>,
}

/// The kind of device advertising executor presence over realtime sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExecutorKind {
    Desktop,
    Runner,
}

/// Lightweight presence payload broadcast by online computers and runners
/// over the encrypted `sync-v2.md` §23 realtime presence channel.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ExecutorPresence {
    /// Device ID as 32 lowercase hex digits.
    pub device_id: String,
    /// Human-readable device or runner name.
    pub label: String,
    /// Whether this executor is a desktop app or a headless runner.
    pub kind: ExecutorKind,
    /// Whether command execution is sandboxed on this device.
    pub sandboxed: bool,
    /// How many Orb runs are currently active on this executor.
    pub active_runs: u32,
}

/// Deterministic presence channel RID for executor availability inside
/// `workspace` (encrypted under the workspace domain's presence subkey).
pub fn executor_presence_rid(workspace: &Id) -> Id {
    let mut hasher = blake3::Hasher::new_derive_key("noura.executor.presence.v1");
    hasher.update(&workspace.0);
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&hasher.finalize().as_bytes()[..16]);
    Id(bytes)
}

/// A place the kernel knows about, with the device a move hands the run's
/// lease to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlaceEntry {
    pub location: Location,
    pub destination: Option<Id>,
    pub unavailable: Option<Unavailable>,
}

/// A place a test adds, with the device its move hands the lease to.
#[cfg(feature = "test-hooks")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestPlace {
    pub location: Location,
    /// The destination device's ID in hex, for a move.
    pub destination: Option<String>,
    pub unavailable: Option<Unavailable>,
}

impl Ai {
    /// Where a new run starts from Home's composer.
    pub(crate) fn composer_location(&self) -> Location {
        let platform = self.system.platform();
        let id = lock(&self.composer_place).clone();
        Location::from_stored(&id, platform).unwrap_or(Location::ThisDevice(platform))
    }

    /// Pick the place a run started from Home's composer starts on.
    pub(crate) fn choose_composer_place(&self, id: &str) -> Result<(), String> {
        let places = self.known_places(true);
        if !places
            .iter()
            .any(|entry| entry.location.id() == id && entry.unavailable.is_none())
        {
            return Err("That place isn't available now.".to_owned());
        }
        *lock(&self.composer_place) = id.to_owned();
        self.changed();
        Ok(())
    }

    /// Update the set of online executors heard over realtime sync presence.
    pub(crate) fn set_executor_presence(&self, entries: Vec<ExecutorPresence>) {
        let mut current = lock(&self.executor_presence);
        if *current == entries {
            return;
        }
        *current = entries;
        drop(current);
        self.changed();
    }

    /// Online executors currently advertising presence for this workspace.
    pub(crate) fn online_executors(&self) -> Vec<ExecutorPresence> {
        lock(&self.executor_presence).clone()
    }

    /// Whether Noura offers to run Orbs away from your computers, as
    /// [`RUNS_ORBS_ON_SERVERS`] says unless a test turns it on.
    pub(crate) fn runs_orbs_on_servers(&self) -> bool {
        self.runs_on_servers
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Offer Orbs a place away from your computers, for tests.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_test_runs_on_servers(&self, on: bool) {
        self.runs_on_servers
            .store(on, std::sync::atomic::Ordering::Relaxed);
        self.changed();
    }

    /// The places a run can move to: this device, online executors from
    /// realtime presence, other known devices and runners, and, once
    /// servers run Orbs, Noura Cloud, which needs the paid plan.
    pub(super) fn known_places(&self, plan_paid: bool) -> Vec<PlaceEntry> {
        let platform = self.system.platform();
        let here = self.executor_value();
        let here_str = here.as_str();
        let mut places = vec![PlaceEntry {
            location: Location::ThisDevice(platform),
            destination: None,
            unavailable: None,
        }];
        for executor in self.online_executors() {
            if here_str == Some(executor.device_id.as_str()) {
                continue;
            }
            let location = match executor.kind {
                ExecutorKind::Desktop => Location::Device {
                    id: executor.device_id.clone(),
                    name: executor.label.clone(),
                },
                ExecutorKind::Runner => Location::Runner {
                    id: executor.device_id.clone(),
                    name: executor.label.clone(),
                },
            };
            if places
                .iter()
                .any(|known| known.location.id() == location.id())
            {
                continue;
            }
            places.push(PlaceEntry {
                location,
                destination: Id::from_hex(&executor.device_id),
                unavailable: None,
            });
        }
        for entry in lock(&self.extra_places).iter() {
            if places
                .iter()
                .any(|known| known.location.id() == entry.location.id())
            {
                continue;
            }
            places.push(entry.clone());
        }
        if self.runs_orbs_on_servers()
            && !places
                .iter()
                .any(|known| matches!(known.location, Location::NouraCloud))
        {
            places.insert(
                1,
                PlaceEntry {
                    location: Location::NouraCloud,
                    destination: None,
                    unavailable: (!plan_paid).then_some(Unavailable::NeedsPlan),
                },
            );
        }
        if !plan_paid {
            for entry in &mut places {
                if matches!(entry.location, Location::NouraCloud) && entry.unavailable.is_none() {
                    entry.unavailable = Some(Unavailable::NeedsPlan);
                }
            }
        }
        places
    }

    fn public_places(
        &self,
        entries: &[PlaceEntry],
        current: &Location,
        platform: Platform,
    ) -> Vec<Place> {
        let current_id = current.id();
        entries
            .iter()
            .map(|entry| Place {
                location: entry.location.clone(),
                name: entry.location.name_in(platform, self.lang()),
                current: entry.location.id() == current_id && !current.is_moving(),
                unavailable: entry.unavailable,
            })
            .collect()
    }

    /// The locations the Orb `orb`'s newest grant allows, each as a
    /// destination device where one is known.
    fn orb_places(&self, run: &str, plan_paid: bool) -> Vec<PlaceEntry> {
        let all = self.known_places(plan_paid);
        let Some(engine) = self.engine().ok() else {
            return all;
        };
        let Some(record) = orbs::runs(&engine, None)
            .ok()
            .and_then(|runs| runs.into_iter().find(|run_known| run_known.id == run))
        else {
            return all;
        };
        if record.orb_id == workspace_format::orb::DEFAULT_ORB_ID {
            return all;
        }
        let Ok(orb) = orbs::read(&engine, &record.orb_id) else {
            return all;
        };
        let Some((executors, _)) = self.grants.executors(&engine, &orb) else {
            return all;
        };
        match executors {
            workspace_format::grants::Executors::Any => all,
            workspace_format::grants::Executors::Devices(devices) => {
                let here = self.executor_value();
                let here = here.as_str();
                all.into_iter()
                    .filter(|entry| match &entry.location {
                        Location::ThisDevice(_) => true,
                        Location::NouraCloud => false,
                        Location::Device { id, .. } | Location::Runner { id, .. } => {
                            entry.destination.is_some_and(|device| {
                                devices.iter().any(|known| known.0 == device.0)
                            }) || here == Some(id.as_str())
                        }
                        Location::Moving { .. } => false,
                    })
                    .collect()
            }
        }
    }

    /// The run `run`'s run record, if the workspace holds one.
    fn run_record(&self, run: &str) -> Option<workspace_format::orb::OrbRun> {
        let engine = self.engine().ok()?;
        orbs::runs(&engine, None)
            .ok()?
            .into_iter()
            .find(|known| known.id == run)
    }

    /// The place the run `run` runs or last ran, or none when the record
    /// names another computer Noura can't name yet.
    pub(crate) fn run_location(&self, run: &str) -> Option<Location> {
        self.on_its_way(run)
            .or_else(|| self.location_of(&self.run_record(run)?))
    }

    /// The place the run `run` is on its way to, if any.
    fn on_its_way(&self, run: &str) -> Option<Location> {
        let to = lock(&self.moving).get(run).cloned()?;
        Some(Location::Moving { to: Box::new(to) })
    }

    /// As [`Ai::run_location`], from the run's `record`. A list of runs has
    /// them all, and finding each one again would read them all each time.
    pub(super) fn location_of(&self, record: &workspace_format::orb::OrbRun) -> Option<Location> {
        if let Some(way) = self.on_its_way(&record.id) {
            return Some(way);
        }
        let platform = self.system.platform();
        // The device that works on it says more than the place it was sent
        // to, which a run started where it works doesn't name.
        if let Some(executor) = &record.executor {
            return Some(if self.ran_here(record) {
                Location::ThisDevice(platform)
            } else {
                self.device_named(executor, record.place.as_deref())
            });
        }
        if let Some(place) = record.place.as_deref() {
            // Devices and runners Noura knows keep their names; another
            // computer's ID alone reads as Computer <id>.
            if let Some(known) = lock(&self.extra_places)
                .iter()
                .find(|entry| entry.location.id() == place)
            {
                return Some(known.location.clone());
            }
            if let Some(location) = Location::from_stored(place, platform) {
                return Some(location);
            }
        }
        Some(Location::ThisDevice(platform))
    }

    /// The other computer or runner with the device ID `executor`, by its
    /// name while Noura knows it. `place` is where the record says its run
    /// went.
    fn device_named(&self, executor: &str, place: Option<&str>) -> Location {
        let platform = self.system.platform();
        let known = self.known_places(true).into_iter().find(|entry| {
            let id = entry.location.id();
            id == executor
                || (place == Some(id.as_str()) && !entry.location.is_this_device())
                || entry
                    .destination
                    .is_some_and(|device| device.to_hex() == executor)
        });
        known
            .map(|entry| entry.location)
            .or_else(|| Location::from_stored(executor, platform))
            .unwrap_or_else(|| Location::Device {
                id: executor.to_owned(),
                name: format!("Computer {}", executor.chars().take(8).collect::<String>()),
            })
    }

    /// The runs another device works on now, as their records say.
    fn runs_elsewhere(&self, engine: &WorkspaceEngine) -> impl Iterator<Item = OrbRun> {
        orbs::runs(engine, None)
            .unwrap_or_default()
            .into_iter()
            .filter(|run| run.status == RunStatus::Running && !self.ran_here(run))
    }

    /// The newest run that works in `chat` on another device.
    pub(super) fn works_elsewhere(&self, engine: &WorkspaceEngine, chat: &str) -> Option<OrbRun> {
        self.runs_elsewhere(engine).find(|run| run.chat_id == chat)
    }

    /// The run `id` as far as the chat's files say, while another device
    /// works on it.
    pub(super) fn read_elsewhere(&self, id: &str) -> Option<AiRun> {
        let engine = self.engine().ok()?;
        let run = self.runs_elsewhere(&engine).find(|run| run.id == id)?;
        let mut shown = self.queued_ai_run(id, &run.chat_id, "");
        if let Some(read) = self.chat_to_draw(&engine, &run.chat_id)
            && let Some(answer) = answer_under_way(&read.messages, id)
        {
            shown.message = Some(answer.id.clone());
            shown.text.clone_from(&answer.content);
        }
        Some(shown)
    }

    /// Whether the plugin `plugin` reaches the run `id`, which isn't one of
    /// this session: another device works on it or will, and it's a plain
    /// chat's of `plugin`'s or an Orb's.
    pub(super) fn own_elsewhere(&self, plugin: &str, id: &str) -> Result<(), ServiceError> {
        self.run_record(id)
            .filter(|run| match run.status {
                RunStatus::Queued => true,
                RunStatus::Running => !self.ran_here(run),
                _ => false,
            })
            .filter(|run| {
                run.orb_id != workspace_format::orb::DEFAULT_ORB_ID || plugin == orbs::CHAT_PLUGIN
            })
            .map(|_| ())
            .ok_or_else(|| ServiceError::NotFound(id.to_owned()))
    }

    fn run_move_facts(&self, run: &str) -> MoveFacts {
        lock(&self.move_facts).get(run).cloned().unwrap_or_default()
    }

    /// What stays behind when `facts` holds a command or a sign-in: the
    /// one-line confirmation, or none when the move is clean.
    fn confirm_line(facts: &MoveFacts) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(command) = &facts.command {
            parts.push(format!("Stops `{command}`."));
        }
        if let Some(host) = &facts.sign_in_host {
            parts.push(format!("Signs out of {host}."));
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    /// The menu on the run `run`'s location chip, or none while Noura
    /// doesn't know the run.
    pub(crate) fn move_menu(&self, run: &str, plan_paid: bool) -> Option<MoveMenu> {
        let current = self.run_location(run)?;
        let works_elsewhere = !current.is_this_device()
            && !current.is_moving()
            && self
                .run_record(run)
                .is_some_and(|record| record.status == RunStatus::Running);
        let platform = self.system.platform();
        let entries = self.orb_places(run, plan_paid);
        let facts = self.run_move_facts(run);
        let stuck = facts
            .stuck
            .as_ref()
            .map(|reason| reason.line(platform))
            .or_else(|| {
                current
                    .is_moving()
                    .then(|| "A move is under way.".to_owned())
            });
        let confirm = lock(&self.pending_moves)
            .get(run)
            .map(|_| Self::confirm_line(&facts).unwrap_or_default());
        Some(MoveMenu {
            places: self.public_places(&entries, &current, platform),
            current,
            works_elsewhere,
            stuck,
            confirm,
        })
    }

    /// The menu on Home's composer location chip. Shows this device and
    /// any online remote executors.
    pub(crate) fn composer_menu(&self, plan_paid: bool) -> MoveMenu {
        let current = self.composer_location();
        let platform = self.system.platform();
        let entries: Vec<PlaceEntry> = self
            .known_places(plan_paid)
            .into_iter()
            .filter(|entry| {
                entry.location.is_this_device()
                    || (matches!(
                        entry.location,
                        Location::Device { .. } | Location::Runner { .. }
                    ) && entry.unavailable.is_none())
            })
            .collect();
        MoveMenu {
            places: self.public_places(&entries, &current, platform),
            current,
            works_elsewhere: false,
            stuck: None,
            confirm: None,
        }
    }

    /// Pick the place `place_id` for the run `run`: move at once when
    /// nothing stays behind, or hold the pick for Move to confirm.
    pub(crate) fn pick_run_place(
        &self,
        run: &str,
        place_id: &str,
        plan_paid: bool,
    ) -> Result<(), String> {
        let menu = self
            .move_menu(run, plan_paid)
            .ok_or_else(|| "Noura can't find this run.".to_owned())?;
        if let Some(stuck) = &menu.stuck {
            return Err(stuck.clone());
        }
        let Some(place) = menu
            .places
            .iter()
            .find(|place| place.location.id() == place_id)
        else {
            return Err("That place isn't allowed for this Orb.".to_owned());
        };
        if let Some(reason) = place.unavailable {
            return Err(reason.label_in(self.lang()).to_owned());
        }
        if place.current {
            return Ok(());
        }
        let entries = self.orb_places(run, plan_paid);
        let Some(entry) = entries
            .into_iter()
            .find(|entry| entry.location.id() == place_id)
        else {
            return Err("That place isn't allowed for this Orb.".to_owned());
        };
        let facts = self.run_move_facts(run);
        if Self::confirm_line(&facts).is_some() {
            lock(&self.pending_moves).insert(run.to_owned(), entry);
            self.changed();
            return Ok(());
        }
        self.perform_move(run, entry, &facts, false)
    }

    /// Send the move the menu held for Move.
    pub(crate) fn confirm_run_move(&self, run: &str, plan_paid: bool) -> Result<(), String> {
        let Some(entry) = lock(&self.pending_moves).remove(run) else {
            return Err("There is no move to confirm.".to_owned());
        };
        let facts = self.run_move_facts(run);
        let _ = plan_paid;
        self.perform_move(run, entry, &facts, false)
    }

    /// Cancel the move the menu held.
    pub(crate) fn cancel_run_move(&self, run: &str) {
        if lock(&self.pending_moves).remove(run).is_some() {
            self.changed();
        }
    }

    /// Hand the run `run`'s lease to `entry`'s device and write in its
    /// record where it runs now and the line its Thread gains.
    fn perform_move(
        &self,
        run: &str,
        entry: PlaceEntry,
        facts: &MoveFacts,
        slept: bool,
    ) -> Result<(), String> {
        let platform = self.system.platform();
        let destination_name = entry.location.name(platform);
        let moving_to = entry.location.clone();
        lock(&self.moving).insert(run.to_owned(), moving_to.clone());
        if let Some(destination) = entry.destination
            && let Err(error) = self.hand_over_lease(run, destination)
            && self.lease_site().is_some()
        {
            lock(&self.moving).remove(run);
            return Err(match error {
                crate::LeaseError::Conflict(_) => "Another device moved this run first.".to_owned(),
                crate::LeaseError::Unreachable => {
                    "Noura can't reach the server to move it.".to_owned()
                }
                crate::LeaseError::Refused(_) => "Noura couldn't hand this run over.".to_owned(),
            });
        }
        let engine = self.engine().map_err(|error| format!("{error:?}"))?;
        let record = self
            .run_record(run)
            .ok_or_else(|| "Noura can't find this run.".to_owned())?;
        let mut line = if slept {
            format!(
                "Moved to {destination_name} while {} slept.",
                copy::this_device_in_a_sentence(platform)
            )
        } else {
            format!("Moved to {destination_name}.")
        };
        if let Some(command) = &facts.command {
            line.push_str(&format!(" `{command}` stopped."));
        }
        if let Some(host) = &facts.sign_in_host {
            line.push_str(&format!(" Signs out of {host}."));
        }
        let here = self.executor_value();
        let executor = entry.destination.map(|device| device.to_hex()).or_else(|| {
            entry
                .location
                .is_this_device()
                .then(|| here.as_str().map(str::to_owned))
                .flatten()
        });
        orbs::update_record(
            &engine,
            run,
            Some(&record.relative_path),
            &[
                ("place", Value::String(entry.location.stored())),
                ("moved_line", Value::String(line)),
                ("executor", executor.map_or(Value::Null, Value::String)),
            ],
        )
        .map_err(|_| "Noura couldn't save where the run went.".to_owned())?;
        lock(&self.moving).remove(run);
        self.changed();
        Ok(())
    }

    /// A computer is about to sleep or shut down. With Keep Orbs running
    /// on, move this device's running Orbs to Noura Cloud or a runner.
    pub(crate) fn system_sleep(&self, keep_on: bool, plan_paid: bool) -> usize {
        if !keep_on {
            return 0;
        }
        let destinations: Vec<PlaceEntry> = lock(&self.extra_places)
            .iter()
            .filter(|entry| match entry.location {
                Location::Runner { .. } | Location::NouraCloud => entry.unavailable.is_none(),
                _ => false,
            })
            .cloned()
            .collect();
        let Some(destination) = destinations.into_iter().next() else {
            return 0;
        };
        let runs: Vec<String> = {
            let state = lock(&self.state);
            state
                .runs
                .keys()
                .filter(|id| state.runs.get(*id).is_some_and(|run| run.orb.is_some()))
                .cloned()
                .collect()
        };
        let mut moved = 0;
        for run in runs {
            if self
                .run_location(&run)
                .is_none_or(|location| !location.is_this_device())
            {
                continue;
            }
            let facts = self.run_move_facts(&run);
            if self
                .perform_move(&run, destination.clone(), &facts, true)
                .is_ok()
            {
                moved += 1;
            }
        }
        let _ = plan_paid;
        moved
    }

    /// Note in the run `run`'s Thread that another device took it over:
    /// `Continued on {place}.`
    #[cfg_attr(
        not(any(test, feature = "test-hooks")),
        expect(dead_code, reason = "a runner taking a run over adds this line")
    )]
    pub(crate) fn mark_continued(&self, run: &str, place: Location) {
        let Ok(engine) = self.engine() else {
            return;
        };
        let Some(record) = self.run_record(run) else {
            return;
        };
        let name = place.name(self.system.platform());
        let line = format!("Continued on {name}.");
        let _ = orbs::update_record(
            &engine,
            run,
            Some(&record.relative_path),
            &[
                ("place", Value::String(place.stored())),
                ("continued_line", Value::String(line)),
            ],
        );
        self.changed();
    }

    /// Add places for tests.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_test_places(&self, places: Vec<TestPlace>) {
        *lock(&self.extra_places) = places
            .into_iter()
            .map(|place| PlaceEntry {
                location: place.location,
                destination: place.destination.as_deref().and_then(Id::from_hex),
                unavailable: place.unavailable,
            })
            .collect();
        self.changed();
    }

    /// Set what a run would leave behind and why it can't move, for tests.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_test_move_facts(&self, run: &str, facts: MoveFacts) {
        lock(&self.move_facts).insert(run.to_owned(), facts);
        self.changed();
    }

    /// Show a move under way, for tests.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_test_moving(&self, run: &str, to: Option<Location>) {
        match to {
            Some(location) => {
                lock(&self.moving).insert(run.to_owned(), location);
            }
            None => {
                lock(&self.moving).remove(run);
            }
        }
        self.changed();
    }
}

/// The answer among `messages` that the run `run` still writes.
pub(super) fn answer_under_way<'a>(
    messages: &'a [ChatMessage],
    run: &str,
) -> Option<&'a ChatMessage> {
    messages.iter().rfind(|message| {
        message.run_id == run
            && message.kind == ChatMessageKind::Assistant
            && message.status == ChatMessageStatus::InProgress
    })
}

/// The moves a run's menu holds until Move confirms.
pub(crate) type PendingMoves = HashMap<String, PlaceEntry>;
