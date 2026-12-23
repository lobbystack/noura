//! The part of an Orb's panel that widens what it may do (ADR 0009, as
//! changed on 2026-12-13): Runs on, Ask before changes and Full access.
//! The AI plugin places it as a kernel host node and Noura draws and
//! handles it, so no plugin can flip these switches. A change made here
//! signs a new grant in the same step, so the Orb never waits for review
//! over it. The default Orb has no file: it shows Ask before changes and
//! Full access, which this device keeps. In a composer the two show as one
//! choice of [`AccessLevel`].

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

/// The Orb file's properties behind the two switches.
const APPROVAL: &str = "approval";
const FULL_ACCESS: &str = "full_access";
/// The MCP servers it may use.
const CONNECTORS: &str = "connectors";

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
    /// The MCP servers this device has and any other the Orb names. Empty
    /// for the default Orb, which uses each one that's on.
    pub connectors: Vec<OrbConnector>,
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
    /// Both switches at once.
    Access(AccessLevel),
    /// A [`RunsOnPlace`]'s ID.
    RunsOn(String),
    /// Whether it may use an MCP server, by the server's ID.
    Connector(String, bool),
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
            Self::RunsOn(_) | Self::Connector(..) => (None, None),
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

/// `allowed` with `choice` applied to it.
fn with_choice(allowed: &Capabilities, choice: &CapabilityChoice) -> Capabilities {
    let mut next = allowed.clone();
    let (ask, full) = choice.switches();
    if let Some(ask) = ask {
        next.approval = mode(ask);
    }
    if let Some(full) = full {
        next.full_access = full;
    }
    if let CapabilityChoice::Connector(id, on) = choice {
        next.connectors = with_connector(&next.connectors, id, *on);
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
                connectors: Vec::new(),
            });
        }
        let engine = self.orb_engine()?;
        let orb = read(&engine, id)?;
        let runs_on = match self.grants.executors(&engine, &orb) {
            Some((executors, here)) => self.runs_on_places(&executors, &here),
            None => Vec::new(),
        };
        Ok(OrbCapabilities {
            orb_id: orb.id.clone(),
            default: false,
            runs_on,
            ask_before_changes: orb.approval == ApprovalMode::Ask,
            full_access: orb.full_access,
            connectors: self.orb_connectors(&orb),
        })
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
            let (ask, full) = match choice {
                CapabilityChoice::RunsOn(_) | CapabilityChoice::Connector(..) => {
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
        let before = engine
            .read_object(&orb.id)
            .map_err(|error| orb_error(error, &orb.id))?;
        let written = self.write_capability(&engine, &orb, &before, choice)?;
        let now = self.system.now();
        // A server you take away leaves the grant too, so nothing but this
        // panel or a review gives it back.
        let narrows = matches!(choice, CapabilityChoice::Connector(id, false)
            if allowed.as_ref().is_some_and(|allowed| allowed.connectors.contains(id)));
        if (narrows
            || self.grants.check(&engine, &written, now) == Err(crate::grants::Pause::Widened))
            && let Some(allowed) = allowed
        {
            let wider = with_choice(&allowed, choice);
            let signed = self.grants.sign(
                &engine,
                &written,
                &wider,
                Consent::Grant,
                &self.grant_time_zone(),
            );
            if let Err(error) = signed {
                // A level is one choice, so without its grant the file goes
                // back to what it held.
                if let CapabilityChoice::Access(_) = choice {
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
        if let CapabilityChoice::Connector(id, on) = choice {
            properties.insert(
                CONNECTORS.to_owned(),
                Value::from(with_connector(&orb.connectors, id, *on)),
            );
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
        for name in [APPROVAL, FULL_ACCESS] {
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
