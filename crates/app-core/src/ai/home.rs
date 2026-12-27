//! Orbs Home: the runs under way and those that ended this week, read
//! from the run records, with what each run on this device does now, and
//! where a new run can start. A run started from Home is a plain chat of
//! the default Orb, or a run in another Orb's thread.
//!
//! [`OrbsHome`] is the view state every client draws; the AI plugin gets
//! it through the `ai` interface's `home`.

use std::sync::{Arc, atomic::Ordering};

use local_core::WorkspaceEngine;
use plugin_host::{AiOrbRunStatus, AiOrbsHome, AiPlace, AiRun, AiRunRow, ServiceError};
use workspace_format::orb::{self, OrbRun, RunStatus};

use super::{Ai, AiRequest, copy, location::Location, lock, orbs, service_error};
use crate::{Platform, i18n::Lang};

/// How far back Home's Done reaches.
const DONE_DAYS: i64 = 7;

/// A run, as a row of Home shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRow {
    pub id: String,
    pub orb: String,
    pub thread: String,
    pub title: String,
    pub status: RunStatus,
    pub quiet: bool,
    /// What it does now, or did last, while it runs on this device.
    pub step: Option<String>,
    /// Where it runs or last ran, or none for another device Noura can't
    /// name yet.
    pub location: Option<Location>,
    /// When it started and ended, in RFC 3339.
    pub started: String,
    pub finished: Option<String>,
    pub changed_files: u32,
    /// How many pages it searched or read.
    pub sources: u32,
    /// How long it worked, such as `14 min`.
    pub duration: String,
    /// Undo run took back what it changed.
    pub undone: bool,
}

/// What Orbs Home shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrbsHome {
    /// No run has started in the workspace yet.
    pub first_run: bool,
    /// No provider is set up, so no run can start.
    pub needs_provider: bool,
    /// How many things wait for you.
    pub waiting: u32,
    /// Where a run can start, this device first.
    pub places: Vec<Location>,
    /// The runs under way, the newest first.
    pub running: Vec<RunRow>,
    /// The runs that ended in the last seven days, the newest first.
    pub done: Vec<RunRow>,
    /// The schedule triggers of every Orb, by next time.
    pub scheduled: Vec<plugin_host::AiScheduleRow>,
    /// Up to three suggestions from `Orbs/Suggested.md`.
    pub suggested: Vec<plugin_host::AiSuggestion>,
    /// More suggestions exist than `suggested` shows.
    pub suggested_more: bool,
    /// Why the suggestions file can't be read, when it can't.
    pub suggestion_problem: Option<String>,
    /// Where Home's composer starts its next run.
    pub composer_place: Location,
}

impl Ai {
    /// What Orbs Home shows now.
    pub(crate) fn orbs_home(&self) -> Result<OrbsHome, ServiceError> {
        let engine = self.engine()?;
        let needs_provider = self.providers()?.is_empty();
        let records = orbs::runs(&engine, None).map_err(service_error)?;
        let first_run = records.is_empty()
            && lock(&self.state).runs.is_empty()
            && engine.list_chats().map_err(service_error)?.is_empty();
        let here = self.executor_value();
        let platform = self.system.platform();
        let titles = Titles::read(&engine);
        let cutoff = self
            .system
            .now()
            .checked_sub(jiff::SignedDuration::from_hours(DONE_DAYS * 24))
            .unwrap_or(jiff::Timestamp::MIN);
        let mut running = Vec::new();
        let mut done = Vec::new();
        let mut waiting_runs = 0;
        for record in &records {
            match record.status {
                RunStatus::Queued | RunStatus::Running => {
                    running.push(self.row(record, &titles, &here, platform))
                }
                RunStatus::Waiting => waiting_runs += 1,
                _ => {
                    let ended = record.finished.as_deref().or(record.started.as_deref());
                    let recent = ended
                        .and_then(|ended| ended.parse::<jiff::Timestamp>().ok())
                        .is_some_and(|ended| ended >= cutoff);
                    if recent {
                        done.push(self.row(record, &titles, &here, platform));
                    }
                }
            }
        }
        let waiting = self.count_waiting(waiting_runs);
        let (suggested, suggested_more, suggestion_problem) = self.home_suggestions();
        let places = self
            .known_places(false)
            .into_iter()
            .filter(|entry| {
                entry.location.is_this_device()
                    || matches!(
                        entry.location,
                        Location::Device { .. } | Location::Runner { .. }
                    ) && entry.unavailable.is_none()
            })
            .map(|entry| entry.location)
            .collect();
        Ok(OrbsHome {
            first_run,
            needs_provider,
            waiting,
            places,
            running,
            done,
            scheduled: self.schedule_rows(),
            suggested,
            suggested_more,
            suggestion_problem,
            composer_place: self.composer_location(),
        })
    }

    /// The runs currently under way, without scanning providers, chats,
    /// suggestions, schedules, or finished runs.
    pub(crate) fn running_orbs(&self) -> Result<Vec<RunRow>, ServiceError> {
        let engine = self.engine()?;
        let records = orbs::runs(&engine, None).map_err(service_error)?;
        let active: Vec<&OrbRun> = records
            .iter()
            .filter(|record| matches!(record.status, RunStatus::Queued | RunStatus::Running))
            .collect();
        if active.is_empty() {
            return Ok(Vec::new());
        }
        let here = self.executor_value();
        let platform = self.system.platform();
        let needs_titles = active
            .iter()
            .any(|record| record.title.as_deref().is_none_or(|t| t.trim().is_empty()));
        let titles = needs_titles.then(|| Titles::read(&engine));
        Ok(active
            .into_iter()
            .map(|record| {
                let title = record
                    .title
                    .clone()
                    .filter(|title| !title.trim().is_empty())
                    .unwrap_or_else(|| {
                        titles
                            .as_ref()
                            .map(|titles| titles.of(record))
                            .unwrap_or_else(|| orbs::DEFAULT_ORB_TITLE.to_owned())
                    });
                let location = self.run_location(&record.id).or_else(|| {
                    let ours = match (&record.executor, here.as_str()) {
                        (None, _) => true,
                        (Some(executor), Some(here)) => executor == here,
                        (Some(_), None) => false,
                    };
                    ours.then_some(Location::ThisDevice(platform))
                });
                let step = lock(&self.state)
                    .runs
                    .get(&record.id)
                    .and_then(|run| run.step.clone());
                RunRow {
                    id: record.id.clone(),
                    orb: record.orb_id.clone(),
                    thread: record.chat_id.clone(),
                    title,
                    status: record.status,
                    quiet: record.quiet,
                    step,
                    location,
                    started: record.started.clone().unwrap_or_default(),
                    finished: record.finished.clone(),
                    changed_files: 0,
                    sources: 0,
                    duration: String::new(),
                    undone: false,
                }
            })
            .collect())
    }

    /// How many things wait for you, with `waiting_runs` runs that reached
    /// a limit, as Home found them.
    fn count_waiting(&self, waiting_runs: u32) -> u32 {
        // Listing the Orbs notes how many wait for review.
        let _ = self.orbs();
        if self.waiting_runs.swap(waiting_runs, Ordering::SeqCst) != waiting_runs {
            self.wake();
        }
        self.waiting_count()
    }

    /// How many things wait for you: the calls that wait for your answer
    /// now (local and remote pending asks), and the Orbs that wait for
    /// review and the runs that reached a limit when the Orbs and Home last
    /// looked.
    pub(crate) fn waiting_count(&self) -> u32 {
        let local_calls: std::collections::HashSet<(String, String)> = {
            let state = lock(&self.state);
            state
                .approvals
                .iter()
                .filter_map(|id| state.runs.get(id))
                .flat_map(|run| {
                    run.waiting_calls()
                        .map(|call| (run.id.clone(), call.clone()))
                })
                .collect()
        };
        let remote_extra = self.engine().ok().map_or(0usize, |engine| {
            self.grants
                .pending_asks(&engine)
                .into_iter()
                .filter(|ask| !local_calls.contains(&(ask.run_id.clone(), ask.call_id.clone())))
                .count()
        });
        let asking =
            u32::try_from(local_calls.len().saturating_add(remote_extra)).unwrap_or(u32::MAX);
        asking
            .saturating_add(self.waiting_review.load(Ordering::SeqCst))
            .saturating_add(self.waiting_runs.load(Ordering::SeqCst))
    }

    /// Note that `review` Orbs wait for review, as the Orbs' list found.
    pub(super) fn note_review(&self, review: usize) {
        let review = u32::try_from(review).unwrap_or(u32::MAX);
        if self.waiting_review.swap(review, Ordering::SeqCst) != review {
            self.wake();
        }
    }

    /// The row of the run `record`, with its live step when it runs on
    /// this device. `here` is this device's executor value.
    fn row(
        &self,
        record: &OrbRun,
        titles: &Titles,
        here: &serde_json::Value,
        platform: Platform,
    ) -> RunRow {
        let step = lock(&self.state)
            .runs
            .get(&record.id)
            .and_then(|run| run.step.clone());
        let title = record
            .title
            .clone()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| titles.of(record));
        let location = self.run_location(&record.id).or_else(|| {
            let ours = match (&record.executor, here.as_str()) {
                (None, _) => true,
                (Some(executor), Some(here)) => executor == here,
                (Some(_), None) => false,
            };
            ours.then_some(Location::ThisDevice(platform))
        });
        RunRow {
            id: record.id.clone(),
            orb: record.orb_id.clone(),
            thread: record.chat_id.clone(),
            title,
            status: record.status,
            quiet: record.quiet,
            step: step.filter(|_| record.status == RunStatus::Running),
            location,
            started: record.started.clone().unwrap_or_default(),
            finished: record.finished.clone(),
            changed_files: changed_files(record),
            sources: sources_count(self.engine().ok().as_deref(), record),
            duration: run_duration(record),
            undone: record.undo == Some(orb::UndoState::Undone),
        }
    }

    /// Note what the run `id` does now, and draw Home again.
    pub(super) fn set_step(&self, id: &str, words: String) {
        let changed = {
            let mut state = lock(&self.state);
            match state.runs.get_mut(id) {
                Some(run) if run.step.as_deref() != Some(words.as_str()) => {
                    run.step = Some(words);
                    true
                }
                _ => false,
            }
        };
        if changed {
            self.changed();
        }
    }

    /// Start a run of the Orb `orb` at `place` with `message`, for the
    /// plugin `plugin`: the default Orb's in a new plain chat, any other's
    /// in its thread. The first run you start asks for permission to
    /// notify you.
    pub(crate) fn start_run(
        self: &Arc<Self>,
        plugin: &str,
        orb: &str,
        message: &str,
        place: &str,
    ) -> Result<AiRun, ServiceError> {
        self.start_run_in(plugin, orb, message, place, None)
    }

    /// [`Self::start_run`], with the default Orb's run in the new chat
    /// `chat`, when it has one already.
    pub(super) fn start_run_in(
        self: &Arc<Self>,
        plugin: &str,
        orb: &str,
        message: &str,
        place: &str,
        chat: Option<String>,
    ) -> Result<AiRun, ServiceError> {
        if message.trim().is_empty() {
            return Err(ServiceError::Failed("The message is empty.".to_owned()));
        }
        if place != copy::THIS_DEVICE {
            if orb == orb::DEFAULT_ORB_ID {
                return Err(ServiceError::NotFound(place.to_owned()));
            }
            let allowed = self
                .known_places(true)
                .into_iter()
                .any(|entry| entry.location.id() == place && entry.unavailable.is_none());
            if !allowed {
                return Err(ServiceError::NotFound(place.to_owned()));
            }
            let engine = self.engine()?;
            if !self.can_queue_remotely(&engine) {
                return Err(ServiceError::Failed(orbs::CLIENT_ONLY_ORB_ERROR.to_owned()));
            }
            let orb_obj = orbs::read(&engine, orb)?;
            let run = self.queue_orb_run(
                &engine,
                plugin,
                &orb_obj,
                message,
                Some(super::chat_title(message)),
                Some(place.to_owned()),
            )?;
            self.ask_to_notify();
            return Ok(run);
        }
        let run = if orb == orb::DEFAULT_ORB_ID {
            let provider = self.default_provider()?;
            let chat = match chat {
                Some(chat) => chat,
                None => self.create_chat()?.id,
            };
            let sent = self.send(
                plugin,
                AiRequest {
                    chat: chat.clone(),
                    provider,
                    message: message.to_owned(),
                    tools: Vec::new(),
                },
            );
            if sent.is_err() {
                lock(&self.state).new_chats.remove(&chat);
            }
            sent?
        } else {
            self.send_to_orb(plugin, orb, message)?
        };
        self.ask_to_notify();
        Ok(run)
    }

    /// The provider the default Orb asks: the one it names while you
    /// still have it, or your first.
    pub(super) fn default_provider(&self) -> Result<String, ServiceError> {
        let providers = self.providers()?;
        let named = lock(&self.default_orb).current().provider.clone();
        named
            .filter(|named| providers.iter().any(|provider| &provider.id == named))
            .or_else(|| providers.first().map(|provider| provider.id.clone()))
            .ok_or_else(|| ServiceError::Failed("Set up a model first.".to_owned()))
    }

    /// Ask the system for permission to notify you, which it does once.
    fn ask_to_notify(&self) {
        let notifier = lock(&self.notifier).clone();
        if let Some(notifier) = notifier {
            notifier.request_permission();
        }
    }
}

/// How many files the run `record` created, edited or deleted, as its
/// activity log lists them, each file once.
pub(super) fn changed_files(record: &OrbRun) -> u32 {
    let log = workspace_format::run_log::RunLog::parse(&record.log);
    let files: std::collections::HashSet<&str> =
        log.changes().map(|change| change.path.as_str()).collect();
    u32::try_from(files.len()).unwrap_or(u32::MAX)
}

/// The names a run without a title of its own takes: its Orb's, or for a
/// plain chat's run, the chat's.
struct Titles {
    orbs: std::collections::HashMap<String, String>,
    chats: std::collections::HashMap<String, String>,
}

impl Titles {
    fn read(engine: &WorkspaceEngine) -> Self {
        let orbs = orbs::list(engine)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|listed| match listed {
                orbs::Listed::Orb(orb, _) => Some((orb.id.clone(), orb.title.clone())),
                orbs::Listed::Broken(..) => None,
            })
            .collect();
        let chats = engine
            .list_chats()
            .unwrap_or_default()
            .into_iter()
            .map(|chat| (chat.id, chat.title))
            .collect();
        Self { orbs, chats }
    }

    fn of(&self, record: &OrbRun) -> String {
        if record.orb_id == orb::DEFAULT_ORB_ID {
            if let Some(title) = self.chats.get(&record.chat_id) {
                return title.clone();
            }
            return orbs::DEFAULT_ORB_TITLE.to_owned();
        }
        self.orbs
            .get(&record.orb_id)
            .cloned()
            .unwrap_or_else(|| orbs::DEFAULT_ORB_TITLE.to_owned())
    }
}

/// `home` as the `ai` interface carries it.
pub(super) fn public_home(home: OrbsHome, platform: Platform, lang: Lang) -> AiOrbsHome {
    AiOrbsHome {
        first_run: home.first_run,
        needs_provider: home.needs_provider,
        waiting: home.waiting,
        places: home
            .places
            .iter()
            .map(|location| public_place(location, platform, lang))
            .collect(),
        running: home
            .running
            .iter()
            .map(|row| public_row(row, platform, lang))
            .collect(),
        done: home
            .done
            .iter()
            .map(|row| public_row(row, platform, lang))
            .collect(),
        scheduled: home.scheduled,
        suggested: home.suggested,
        suggested_more: home.suggested_more,
        suggestion_problem: home
            .suggestion_problem
            .map(|problem| lang.message(&problem).into_owned()),
        composer_place: public_place(&home.composer_place, platform, lang),
    }
}

pub(super) fn public_place(location: &Location, platform: Platform, lang: Lang) -> AiPlace {
    AiPlace {
        id: location.id(),
        name: location.name_in(platform, lang),
    }
}

fn public_row(row: &RunRow, platform: Platform, lang: Lang) -> AiRunRow {
    AiRunRow {
        id: row.id.clone(),
        orb: row.orb.clone(),
        thread: row.thread.clone(),
        title: row.title.clone(),
        status: match row.status {
            RunStatus::Queued | RunStatus::Running => AiOrbRunStatus::Running,
            RunStatus::Succeeded => AiOrbRunStatus::Succeeded,
            RunStatus::Failed => AiOrbRunStatus::Failed,
            RunStatus::Waiting | RunStatus::Interrupted => AiOrbRunStatus::Interrupted,
            RunStatus::Cancelled => AiOrbRunStatus::Cancelled,
        },
        // An undone run says so in place of how it ended, and the files
        // it changed are back as they were.
        status_label: if row.undone {
            copy::undone_in(lang).to_owned()
        } else {
            copy::run_status_in(row.status, row.quiet, lang).to_owned()
        },
        step: row.step.clone(),
        place: row
            .location
            .as_ref()
            .map(|location| public_place(location, platform, lang)),
        started: row.started.clone(),
        finished: row.finished.clone(),
        changed_files: if row.undone { 0 } else { row.changed_files },
        sources: row.sources,
        duration: row.duration.clone(),
    }
}

/// How long `record` worked, as `42 s`, `14 min` or `1 h 5 min`.
pub(super) fn run_duration(record: &OrbRun) -> String {
    if record.seconds > 0 {
        return copy::duration(record.seconds);
    }
    let started = record
        .started
        .as_deref()
        .and_then(|started| started.parse::<jiff::Timestamp>().ok());
    let finished = record
        .finished
        .as_deref()
        .and_then(|finished| finished.parse::<jiff::Timestamp>().ok());
    let seconds = match (started, finished) {
        (Some(started), Some(finished)) => {
            u64::try_from(finished.duration_since(started).as_secs().max(0)).unwrap_or(0)
        }
        _ => 0,
    };
    copy::duration(seconds)
}

/// How many pages the run `record` searched or read, from its chat's
/// messages.
pub(super) fn sources_count(engine: Option<&WorkspaceEngine>, record: &OrbRun) -> u32 {
    let Some(engine) = engine else {
        return 0;
    };
    let Ok(read) = engine.read_chat(&record.chat_id) else {
        return 0;
    };
    let mut urls: Vec<String> = Vec::new();
    for message in read
        .messages
        .iter()
        .filter(|message| message.run_id == record.id)
    {
        if message.kind != local_core::ChatMessageKind::ToolResult {
            continue;
        }
        let Some(tool) = message.tool_name.as_deref() else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&message.content) else {
            continue;
        };
        if tool == "web_search" {
            for found in value
                .get("results")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(url) = found.get("url").and_then(serde_json::Value::as_str) {
                    let key = url.trim_end_matches('/').to_owned();
                    if !urls.contains(&key) {
                        urls.push(key);
                    }
                }
            }
        } else if tool == "web_fetch"
            && let Some(url) = value.get("url").and_then(serde_json::Value::as_str)
        {
            let key = url.trim_end_matches('/').to_owned();
            if !urls.contains(&key) {
                urls.push(key);
            }
        }
    }
    u32::try_from(urls.len()).unwrap_or(u32::MAX)
}
