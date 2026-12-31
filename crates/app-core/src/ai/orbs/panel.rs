//! The part of an Orb's panel that widens what it may do (ADR 0009, as
//! changed on 2026-12-13): Runs on, Access, Connected tools and Routines.
//! The AI plugin places it as a kernel host node and Noura draws and
//! handles it, so no plugin can change these. A change made here signs a
//! new grant in the same step, so the Orb never waits for review over it.
//! The default Orb has no file: this device keeps its access. A grant
//! holds Ask before changes and Full access apart, and you choose both as
//! one [`AccessLevel`].

use std::collections::BTreeMap;

use local_core::{ObjectPatch, WorkspaceEngine, WorkspaceObject};
use plugin_host::ServiceError;
use serde_json::Value;
use workspace_format::{
    grants::{DeviceId, Executors},
    orb::{self, ApprovalMode, Capabilities, Orb},
};

use super::{Ai, orb_error, read};
use crate::{Platform, ai::copy, grants::Consent};

/// The ID of Runs on's first place: any device of your account.
pub const ANYWHERE: &str = "anywhere";

/// The Orb file's properties behind the switches and lists.
const APPROVAL: &str = "approval";
const BROWSER: &str = "browser";
const FULL_ACCESS: &str = "full_access";
/// The MCP servers it may use.
const CONNECTORS: &str = "connectors";
/// Legacy triggers list.
const TRIGGERS: &str = "triggers";
/// Named, per-task, toggleable routines.
const ROUTINES_PROP: &str = "routines";

/// A place Runs on offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunsOnPlace {
    /// [`ANYWHERE`], or [`copy::THIS_DEVICE`] for this device.
    pub id: String,
    /// `Anywhere`, `This Mac`, `This PC` or `This computer`.
    pub name: String,
    /// The Orb's grant names it now.
    pub current: bool,
}

/// An MCP server that the panel offers the Orb.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrbConnector {
    pub id: String,
    /// The name you gave it, or its ID while this device doesn't have it.
    pub name: String,
    /// The Orb may use it.
    pub on: bool,
}

/// A routine of the Orb: either a named, toggleable entry in `routines`
/// (`id: Some(...)`) or a legacy entry in `triggers` (`id: None`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrbRoutine {
    /// Stable routine ID for named routines, or `None` for legacy `triggers`.
    pub id: Option<String>,
    /// Primary title (the routine's name, or its schedule in words for legacy triggers).
    pub title: String,
    /// The trigger as the Orb's file writes it, such as
    /// `schedule 0 9 * * 1-5`.
    pub trigger: String,
    /// The trigger in plain words, such as `Weekdays at 9:00`.
    pub words: String,
    /// Whether this routine is enabled.
    pub enabled: bool,
}

/// What the Orb's panel shows of its capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrbCapabilities {
    pub orb_id: String,
    /// The default Orb, which has no file and no Runs on.
    pub default: bool,
    /// Anywhere, then this device. Empty for the default Orb, and while no
    /// grant of yours counts for the Orb.
    pub runs_on: Vec<RunsOnPlace>,
    pub ask_before_changes: bool,
    pub full_access: bool,
    pub browser: bool,
    /// The MCP servers this device has and any other the Orb names. Empty
    /// for the default Orb, which uses each one that's on.
    pub connectors: Vec<OrbConnector>,
    /// What starts the Orb without you. Empty for the default Orb.
    pub routines: Vec<OrbRoutine>,
    /// Why its schedules won't run, while an enabled schedule has nothing to do.
    pub routines_problem: Option<String>,
    /// Its task-less runs would have nothing to do.
    pub idle: bool,
}

impl OrbCapabilities {
    /// How far the Orb goes before it asks you. Full access decides over
    /// Ask before changes, as it does when a call runs.
    pub fn access(&self) -> AccessLevel {
        if self.full_access {
            AccessLevel::Full
        } else if self.ask_before_changes {
            AccessLevel::Ask
        } else {
            AccessLevel::Auto
        }
    }
}

/// How far an Orb goes before it asks you: Ask before changes and Full
/// access as one choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessLevel {
    /// It asks before every change.
    Ask,
    /// It asks before consequential calls alone, as every Orb starts.
    Auto,
    /// It runs everything but payments. Ask before changes stays as it
    /// was.
    Full,
}

/// A switch or a place of the panel, or a composer's level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapabilityChoice {
    AskBeforeChanges(bool),
    FullAccess(bool),
    Browser(bool),
    /// Both switches at once.
    Access(AccessLevel),
    /// A [`RunsOnPlace`]'s ID.
    RunsOn(String),
    /// Whether it may use an MCP server, by the server's ID.
    Connector(String, bool),
    /// A new legacy routine: a trigger, or a schedule in words, such as
    /// `every day at 8:00`.
    AddRoutine(String),
    /// A new named, per-task routine (enabled by default).
    AddNamedRoutine {
        title: String,
        trigger: String,
        task: Option<String>,
    },
    /// Enable or disable an existing named routine, by its ID.
    ToggleRoutine(String, bool),
    /// Remove a routine, by its routine ID (for named routines) or its
    /// canonical trigger string (for legacy `triggers`).
    RemoveRoutine(String),
}

impl CapabilityChoice {
    /// What Ask before changes and Full access become, each `None` when
    /// it stays as it is.
    fn switches(&self) -> (Option<bool>, Option<bool>) {
        match self {
            Self::AskBeforeChanges(on) => (Some(*on), None),
            Self::FullAccess(on) => (None, Some(*on)),
            Self::Access(AccessLevel::Ask) => (Some(true), Some(false)),
            Self::Access(AccessLevel::Auto) => (Some(false), Some(false)),
            Self::Access(AccessLevel::Full) => (None, Some(true)),
            Self::RunsOn(_)
            | Self::Browser(_)
            | Self::Connector(..)
            | Self::AddRoutine(_)
            | Self::AddNamedRoutine { .. }
            | Self::ToggleRoutine(..)
            | Self::RemoveRoutine(_) => (None, None),
        }
    }
}

fn mode(ask: bool) -> ApprovalMode {
    if ask {
        ApprovalMode::Ask
    } else {
        ApprovalMode::Auto
    }
}

/// `connectors` with the server `id` in it or not.
fn with_connector(connectors: &[String], id: &str, on: bool) -> Vec<String> {
    let mut next: Vec<String> = connectors
        .iter()
        .filter(|known| *known != id)
        .cloned()
        .collect();
    if on {
        next.push(id.to_owned());
        next.sort();
    }
    next
}

/// Whether `trigger` is still actively used by any enabled routine or legacy
/// trigger on `orb`.
fn still_uses_trigger(orb: &Orb, trigger: &str) -> bool {
    orb.triggers.iter().any(|t| t.canonical() == trigger)
        || orb
            .routines
            .iter()
            .any(|r| r.enabled && r.trigger.canonical() == trigger)
}

/// The trigger added or removed by `choice` when changing `before` to `after`:
/// `(added_trigger, removed_trigger)`.
fn trigger_delta(
    before: &Orb,
    after: &Orb,
    choice: &CapabilityChoice,
) -> (Option<String>, Option<String>) {
    match choice {
        CapabilityChoice::AddRoutine(trigger) => (Some(trigger.clone()), None),
        CapabilityChoice::AddNamedRoutine { trigger, .. } => (Some(trigger.clone()), None),
        CapabilityChoice::ToggleRoutine(id, true) => {
            let trigger = after
                .routines
                .iter()
                .find(|r| r.id == *id)
                .map(|r| r.trigger.canonical());
            (trigger, None)
        }
        CapabilityChoice::ToggleRoutine(id, false) => {
            let trigger = before
                .routines
                .iter()
                .find(|r| r.id == *id)
                .map(|r| r.trigger.canonical())
                .filter(|t| !still_uses_trigger(after, t));
            (None, trigger)
        }
        CapabilityChoice::RemoveRoutine(key) => {
            let removed = before
                .routines
                .iter()
                .find(|r| r.id == *key)
                .map(|r| r.trigger.canonical())
                .or_else(|| {
                    before
                        .triggers
                        .iter()
                        .find(|t| t.canonical() == *key)
                        .map(orb::Trigger::canonical)
                })
                .filter(|t| !still_uses_trigger(after, t));
            (None, removed)
        }
        _ => (None, None),
    }
}

/// `allowed` with `choice` applied to it, given the Orb `before` and `after`.
fn with_choice(
    allowed: &Capabilities,
    before: &Orb,
    after: &Orb,
    choice: &CapabilityChoice,
) -> Capabilities {
    let mut next = allowed.clone();
    let (ask, full) = choice.switches();
    if let Some(ask) = ask {
        next.approval = mode(ask);
    }
    if let Some(full) = full {
        next.full_access = full;
    }
    if let CapabilityChoice::Browser(on) = choice {
        next.browser = *on;
    }
    if let CapabilityChoice::Connector(id, on) = choice {
        next.connectors = with_connector(&next.connectors, id, *on);
    }
    let (added, removed) = trigger_delta(before, after, choice);
    if let Some(trigger) = added
        && !next.triggers.contains(&trigger)
    {
        next.triggers.push(trigger);
        next.triggers.sort();
    }
    if let Some(trigger) = removed {
        next.triggers.retain(|known| known != &trigger);
    }
    next
}

impl Ai {
    /// What the panel of the Orb `id` shows of its capabilities.
    pub(crate) fn orb_capabilities(&self, id: &str) -> Result<OrbCapabilities, ServiceError> {
        if id == orb::DEFAULT_ORB_ID {
            return Ok(OrbCapabilities {
                orb_id: id.to_owned(),
                default: true,
                runs_on: Vec::new(),
                ask_before_changes: self.asks_before_changes(),
                full_access: self.default_orb_full_access(),
                browser: self.default_orb_browser(),
                connectors: Vec::new(),
                routines: Vec::new(),
                routines_problem: None,
                idle: false,
            });
        }
        let engine = self.orb_engine()?;
        let orb = read(&engine, id)?;
        // What the Orb's file asks for beyond its grant waits for your
        // review, so neither switch shows it as though you had allowed it.
        let allowed = self.grants.allowed(&engine, &orb);
        let runs_on = match self.grants.executors(&engine, &orb) {
            Some((executors, here)) => self.runs_on_places(&executors, &here),
            None => Vec::new(),
        };
        let mut routines: Vec<OrbRoutine> = orb
            .routines
            .iter()
            .map(|routine| {
                let canonical = routine.trigger.canonical();
                OrbRoutine {
                    id: Some(routine.id.clone()),
                    title: routine.title.clone(),
                    words: copy::trigger_words_in(&canonical, self.lang()),
                    trigger: canonical,
                    enabled: routine.enabled,
                }
            })
            .collect();
        for trigger in &orb.triggers {
            let canonical = trigger.canonical();
            let words = copy::trigger_words_in(&canonical, self.lang());
            routines.push(OrbRoutine {
                id: None,
                title: words.clone(),
                trigger: canonical,
                words,
                enabled: true,
            });
        }
        Ok(OrbCapabilities {
            orb_id: orb.id.clone(),
            default: false,
            runs_on,
            ask_before_changes: orb.approval == ApprovalMode::Ask
                || allowed
                    .as_ref()
                    .is_some_and(|allowed| allowed.approval == ApprovalMode::Ask),
            full_access: orb.full_access
                && allowed.as_ref().is_some_and(|allowed| allowed.full_access),
            browser: orb.browser && allowed.as_ref().is_some_and(|allowed| allowed.browser),
            connectors: self.orb_connectors(&orb),
            routines,
            routines_problem: self.idle_schedules(&engine, &orb),
            idle: self.needs_something_to_do(&engine, &orb).is_err(),
        })
    }

    /// Why `orb`'s schedules won't run, when it has an enabled schedule with
    /// no task of its own and its instructions / Heartbeat are empty.
    fn idle_schedules(&self, engine: &WorkspaceEngine, orb: &Orb) -> Option<String> {
        let scheduled = |trigger: &orb::Trigger| matches!(trigger, orb::Trigger::Schedule(_));
        let needs_body = orb.triggers.iter().any(scheduled)
            || orb.routines.iter().any(|routine| {
                routine.enabled
                    && scheduled(&routine.trigger)
                    && routine
                        .task
                        .as_deref()
                        .is_none_or(|task| task.trim().is_empty())
            });
        if !needs_body
            || !matches!(
                super::heartbeat_status(engine, orb),
                super::Heartbeat::Empty
            )
        {
            return None;
        }
        let words = if orb.instructions.trim().is_empty() {
            copy::IDLE_ROUTINES
        } else {
            copy::IDLE_HEARTBEAT
        };
        Some(self.lang().pick(words[0], words[1], words[2]).to_owned())
    }

    fn orb_connectors(&self, orb: &Orb) -> Vec<OrbConnector> {
        let mut found: Vec<OrbConnector> = self
            .mcp_rows()
            .into_iter()
            .map(|row| OrbConnector {
                on: orb.connectors.contains(&row.id),
                id: row.id,
                name: row.name,
            })
            .collect();
        for id in &orb.connectors {
            if !found.iter().any(|known| known.id == *id) {
                found.push(OrbConnector {
                    id: id.clone(),
                    name: id.clone(),
                    on: true,
                });
            }
        }
        found
    }

    /// Anywhere and this device, the one `executors` name checked. Other
    /// devices and runners join the list once runs can move.
    fn runs_on_places(&self, executors: &Executors, here: &DeviceId) -> Vec<RunsOnPlace> {
        let platform: Platform = self.system.platform();
        vec![
            RunsOnPlace {
                id: ANYWHERE.to_owned(),
                name: self
                    .lang()
                    .pick("Anywhere", "Partout", "En todas partes")
                    .to_owned(),
                current: *executors == Executors::Any,
            },
            RunsOnPlace {
                id: copy::THIS_DEVICE.to_owned(),
                name: copy::this_device_in(platform, self.lang()).to_owned(),
                current: *executors == Executors::Devices(vec![*here]),
            },
        ]
    }

    /// Make `choice` for the Orb `id` from its panel: write the Orb's file
    /// and sign a grant that covers the change, or for Runs on a grant
    /// that names its place, in one step. A change the Orb's grant already
    /// covers signs nothing. An Orb that waits for review over something
    /// else keeps waiting.
    pub(crate) fn choose_orb_capability(
        &self,
        id: &str,
        choice: &CapabilityChoice,
    ) -> Result<(), ServiceError> {
        if id == orb::DEFAULT_ORB_ID {
            if let CapabilityChoice::Browser(on) = choice {
                return self
                    .set_default_orb_browser(*on)
                    .map_err(|error| ServiceError::Failed(error.message));
            }
            let (ask, full) = match choice {
                CapabilityChoice::RunsOn(_)
                | CapabilityChoice::Browser(_)
                | CapabilityChoice::Connector(..)
                | CapabilityChoice::AddRoutine(_)
                | CapabilityChoice::AddNamedRoutine { .. }
                | CapabilityChoice::ToggleRoutine(..)
                | CapabilityChoice::RemoveRoutine(_) => {
                    return Err(ServiceError::Failed(
                        "The default Orb doesn't take that.".to_owned(),
                    ));
                }
                choice => choice.switches(),
            };
            return self
                .set_default_orb_access(ask, full)
                .map_err(|error| ServiceError::Failed(error.message));
        }
        let engine = self.orb_engine()?;
        let orb = read(&engine, id)?;
        let allowed = self.grants.allowed(&engine, &orb);
        if let CapabilityChoice::RunsOn(place) = choice {
            return self.run_orb_on(&engine, &orb, allowed.as_ref(), place);
        }
        // No grant counts, so the switch alone can't allow what the file
        // already asks for.
        if allowed.is_none()
            && ((orb.full_access && choice.switches().1 == Some(true))
                || (orb.browser && matches!(choice, CapabilityChoice::Browser(true))))
        {
            return Err(ServiceError::Failed("Review it first.".to_owned()));
        }
        let written_out;
        let choice = match choice {
            CapabilityChoice::AddRoutine(words) => {
                let trigger = super::written_trigger(words);
                if orb::Trigger::parse(&trigger).is_err() {
                    let words = copy::UNREADABLE_ROUTINE;
                    return Err(ServiceError::Failed(
                        self.lang().pick(words[0], words[1], words[2]).to_owned(),
                    ));
                }
                self.needs_something_to_do(&engine, &orb)?;
                written_out = CapabilityChoice::AddRoutine(trigger);
                &written_out
            }
            CapabilityChoice::AddNamedRoutine {
                title,
                trigger: words,
                task,
            } => {
                let trigger = super::written_trigger(words);
                if orb::Trigger::parse(&trigger).is_err() {
                    let words = copy::UNREADABLE_ROUTINE;
                    return Err(ServiceError::Failed(
                        self.lang().pick(words[0], words[1], words[2]).to_owned(),
                    ));
                }
                let title = title.trim();
                if title.is_empty()
                    || title.chars().any(char::is_control)
                    || title.chars().count() > orb::MAX_ROUTINE_TITLE_CHARS
                {
                    return Err(ServiceError::Failed(
                        self.lang()
                            .pick(
                                "Give the routine a short title.",
                                "Donnez un titre court à la routine.",
                                "Ponle un título corto a la rutina.",
                            )
                            .to_owned(),
                    ));
                }
                let task = task
                    .as_deref()
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                    .map(str::to_owned);
                if task.is_none() {
                    self.needs_something_to_do(&engine, &orb)?;
                }
                written_out = CapabilityChoice::AddNamedRoutine {
                    title: title.to_owned(),
                    trigger,
                    task,
                };
                &written_out
            }
            choice => choice,
        };
        let before = engine
            .read_object(&orb.id)
            .map_err(|error| orb_error(error, &orb.id))?;
        let written = self.write_capability(&engine, &orb, &before, choice)?;
        let now = self.system.now();
        // A server or a routine you disable or take away leaves the grant too,
        // so nothing but this panel or a review gives it back.
        let (_, removed_trigger) = trigger_delta(&orb, &written, choice);
        let narrows = allowed.as_ref().is_some_and(|allowed| match choice {
            CapabilityChoice::Browser(false) => allowed.browser,
            CapabilityChoice::Connector(id, false) => allowed.connectors.contains(id),
            CapabilityChoice::ToggleRoutine(_, false) | CapabilityChoice::RemoveRoutine(_) => {
                removed_trigger
                    .as_ref()
                    .is_some_and(|trigger| allowed.triggers.contains(trigger))
            }
            _ => false,
        });
        if (narrows
            || self.grants.check(&engine, &written, now) == Err(crate::grants::Pause::Widened))
            && let Some(allowed) = allowed
        {
            let next_allowed = with_choice(&allowed, &orb, &written, choice);
            let signed = self.grants.sign(
                &engine,
                &written,
                &next_allowed,
                Consent::Grant,
                &self.grant_time_zone(),
            );
            if let Err(error) = signed {
                // A level or browser toggle is one choice, so without its grant
                // the file goes back to what it held.
                if matches!(
                    choice,
                    CapabilityChoice::Access(_) | CapabilityChoice::Browser(_)
                ) {
                    self.restore_capabilities(&engine, &before)?;
                    self.changed();
                }
                return Err(ServiceError::Failed(error.0));
            }
        }
        self.orb_signal.nudge();
        self.changed();
        Ok(())
    }

    /// Write `choice` to `orb`'s file, which holds `object`, and return the
    /// Orb it leaves.
    fn write_capability(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
        object: &WorkspaceObject,
        choice: &CapabilityChoice,
    ) -> Result<Orb, ServiceError> {
        let mut properties = BTreeMap::new();
        let (ask, full) = choice.switches();
        if let Some(ask) = ask {
            properties.insert(
                APPROVAL.to_owned(),
                Value::String(mode(ask).as_str().to_owned()),
            );
        }
        if let Some(full) = full {
            properties.insert(FULL_ACCESS.to_owned(), Value::Bool(full));
        }
        if let CapabilityChoice::Browser(on) = choice {
            properties.insert(BROWSER.to_owned(), Value::Bool(*on));
        }
        if let CapabilityChoice::Connector(id, on) = choice {
            properties.insert(
                CONNECTORS.to_owned(),
                Value::from(with_connector(&orb.connectors, id, *on)),
            );
        }
        match choice {
            CapabilityChoice::AddRoutine(trigger) => {
                let mut triggers: Vec<String> =
                    orb.triggers.iter().map(orb::Trigger::canonical).collect();
                if !triggers.contains(trigger) {
                    triggers.push(trigger.clone());
                    properties.insert(TRIGGERS.to_owned(), Value::from(triggers));
                }
            }
            CapabilityChoice::AddNamedRoutine {
                title,
                trigger,
                task,
            } => {
                let parsed = orb::Trigger::parse(trigger).map_err(|_| {
                    ServiceError::Failed(
                        self.lang()
                            .pick(
                                "Noura can't read that trigger.",
                                "Noura ne peut pas lire ce déclencheur.",
                                "Noura no puede leer ese disparador.",
                            )
                            .to_owned(),
                    )
                })?;
                let mut routines = orb.routines.clone();
                routines.push(orb::Routine {
                    id: local_core::new_object_id("routine"),
                    title: title.clone(),
                    trigger: parsed,
                    task: task.clone(),
                    enabled: true,
                });
                let values: Vec<Value> = routines.iter().map(orb::Routine::value).collect();
                properties.insert(ROUTINES_PROP.to_owned(), Value::Array(values));
            }
            CapabilityChoice::ToggleRoutine(id, enabled) => {
                let mut routines = orb.routines.clone();
                let Some(routine) = routines.iter_mut().find(|routine| routine.id == *id) else {
                    return Err(ServiceError::NotFound(id.clone()));
                };
                if routine.enabled != *enabled {
                    routine.enabled = *enabled;
                    let values: Vec<Value> = routines.iter().map(orb::Routine::value).collect();
                    properties.insert(ROUTINES_PROP.to_owned(), Value::Array(values));
                }
            }
            CapabilityChoice::RemoveRoutine(key) => {
                if orb.routines.iter().any(|routine| routine.id == *key) {
                    let values: Vec<Value> = orb
                        .routines
                        .iter()
                        .filter(|routine| routine.id != *key)
                        .map(orb::Routine::value)
                        .collect();
                    properties.insert(ROUTINES_PROP.to_owned(), Value::Array(values));
                } else {
                    let triggers: Vec<String> = orb
                        .triggers
                        .iter()
                        .map(orb::Trigger::canonical)
                        .filter(|known| known != key)
                        .collect();
                    if triggers.len() != orb.triggers.len() {
                        properties.insert(TRIGGERS.to_owned(), Value::from(triggers));
                    }
                }
            }
            _ => {}
        }
        if properties
            .iter()
            .all(|(name, value)| object.properties.get(name) == Some(value))
        {
            return Ok(orb.clone());
        }
        let written = engine
            .update_object_checked(
                &orb.id,
                ObjectPatch {
                    title: None,
                    body: None,
                    properties,
                    remove_properties: Vec::new(),
                    expected_revision: object.revision.clone(),
                },
                &orb::orb_registry(),
            )
            .map_err(|error| orb_error(error, &orb.id))?
            .value;
        orb::read_orb(&written).map_err(|problem| super::problem_error(&problem))
    }

    /// Put back the approval mode and Full access that the Orb's file held
    /// as `before`.
    fn restore_capabilities(
        &self,
        engine: &WorkspaceEngine,
        before: &WorkspaceObject,
    ) -> Result<(), ServiceError> {
        let failed = |error| orb_error(error, &before.id);
        let now = engine.read_object(&before.id).map_err(failed)?;
        let mut properties = BTreeMap::new();
        let mut remove_properties = Vec::new();
        for name in [APPROVAL, BROWSER, FULL_ACCESS] {
            match before.properties.get(name) {
                Some(value) => {
                    properties.insert(name.to_owned(), value.clone());
                }
                None => remove_properties.push(name.to_owned()),
            }
        }
        engine
            .update_object_checked(
                &before.id,
                ObjectPatch {
                    title: None,
                    body: None,
                    properties,
                    remove_properties,
                    expected_revision: now.revision,
                },
                &orb::orb_registry(),
            )
            .map_err(failed)?;
        Ok(())
    }

    /// Sign a grant of what `allowed` already allows `orb`, letting the
    /// place `place` run it: any device of your account, or this one.
    fn run_orb_on(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
        allowed: Option<&Capabilities>,
        place: &str,
    ) -> Result<(), ServiceError> {
        let Some(allowed) = allowed else {
            return Err(ServiceError::Failed("Review it first.".to_owned()));
        };
        let here = self
            .grants
            .identity()
            .map_err(|error| ServiceError::Failed(error.0))?
            .device();
        let executors = match place {
            ANYWHERE => Executors::Any,
            copy::THIS_DEVICE => Executors::Devices(vec![here]),
            other => return Err(ServiceError::NotFound(other.to_owned())),
        };
        let current = self.grants.executors(engine, orb).map(|(known, _)| known);
        if current.as_ref() == Some(&executors) {
            return Ok(());
        }
        self.grants
            .sign_for(
                engine,
                orb,
                allowed,
                &executors,
                Consent::Grant,
                &self.grant_time_zone(),
            )
            .map_err(|error| ServiceError::Failed(error.0))?;
        // Runs on changes no file, so nothing else tells the screens.
        self.changed();
        Ok(())
    }
}
