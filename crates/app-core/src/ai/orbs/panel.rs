//! The part of an Orb's panel that widens what it may do (ADR 0009, as
//! changed on 2026-12-13): Runs on, Ask before changes and Full access.
//! The AI plugin places it as a kernel host node and Noura draws and
//! handles it, so no plugin can flip these switches. A change made here
//! signs a new grant in the same step, so the Orb never waits for review
//! over it. The default Orb has no file: it shows Ask before changes
//! alone, which this device keeps.

use std::collections::BTreeMap;

use local_core::{ObjectPatch, WorkspaceEngine};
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

/// What the Orb's panel shows of its capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrbCapabilities {
    pub orb_id: String,
    /// The default Orb, which shows Ask before changes alone.
    pub default: bool,
    /// Anywhere, then this device. Empty for the default Orb, and while no
    /// grant of yours counts for the Orb.
    pub runs_on: Vec<RunsOnPlace>,
    pub ask_before_changes: bool,
    pub full_access: bool,
}

/// A switch or a place of the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapabilityChoice {
    AskBeforeChanges(bool),
    FullAccess(bool),
    /// A [`RunsOnPlace`]'s ID.
    RunsOn(String),
}

/// `allowed` with `choice` applied to it.
fn with_choice(allowed: &Capabilities, choice: &CapabilityChoice) -> Capabilities {
    let mut next = allowed.clone();
    match choice {
        CapabilityChoice::AskBeforeChanges(on) => {
            next.approval = if *on {
                ApprovalMode::Ask
            } else {
                ApprovalMode::Auto
            };
        }
        CapabilityChoice::FullAccess(on) => next.full_access = *on,
        CapabilityChoice::RunsOn(_) => {}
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
                full_access: false,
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
        })
    }

    /// Anywhere and this device, the one `executors` name checked. Other
    /// devices and runners join the list once runs can move.
    fn runs_on_places(&self, executors: &Executors, here: &DeviceId) -> Vec<RunsOnPlace> {
        let platform: Platform = self.system.platform();
        vec![
            RunsOnPlace {
                id: ANYWHERE.to_owned(),
                name: "Anywhere".to_owned(),
                current: *executors == Executors::Any,
            },
            RunsOnPlace {
                id: copy::THIS_DEVICE.to_owned(),
                name: copy::this_device(platform).to_owned(),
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
            return match choice {
                CapabilityChoice::AskBeforeChanges(on) => self
                    .set_asks_before_changes(*on)
                    .map_err(|error| ServiceError::Failed(error.message)),
                _ => Err(ServiceError::Failed(
                    "The default Orb doesn't take that.".to_owned(),
                )),
            };
        }
        let engine = self.orb_engine()?;
        let orb = read(&engine, id)?;
        let allowed = self.grants.allowed(&engine, &orb);
        if let CapabilityChoice::RunsOn(place) = choice {
            return self.run_orb_on(&engine, &orb, allowed.as_ref(), place);
        }
        let written = self.write_capability(&engine, &orb, choice)?;
        let now = self.system.now();
        if self.grants.check(&engine, &written, now) == Err(crate::grants::Pause::Widened)
            && let Some(allowed) = allowed
        {
            let wider = with_choice(&allowed, choice);
            self.grants
                .sign(
                    &engine,
                    &written,
                    &wider,
                    Consent::Grant,
                    &self.grant_time_zone(),
                )
                .map_err(|error| ServiceError::Failed(error.0))?;
        }
        self.orb_signal.nudge();
        self.changed();
        Ok(())
    }

    /// Write `choice` to `orb`'s file, and return the Orb it leaves.
    fn write_capability(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
        choice: &CapabilityChoice,
    ) -> Result<Orb, ServiceError> {
        let object = engine
            .read_object(&orb.id)
            .map_err(|error| orb_error(error, &orb.id))?;
        let mut properties = BTreeMap::new();
        let mut remove_properties = Vec::new();
        match choice {
            // Auto is the default, so the file drops `approval` for it.
            CapabilityChoice::AskBeforeChanges(true) => {
                properties.insert(
                    "approval".to_owned(),
                    Value::String(ApprovalMode::Ask.as_str().to_owned()),
                );
            }
            CapabilityChoice::AskBeforeChanges(false) => {
                remove_properties.push("approval".to_owned());
            }
            CapabilityChoice::FullAccess(true) => {
                properties.insert("full_access".to_owned(), Value::Bool(true));
            }
            CapabilityChoice::FullAccess(false) => {
                remove_properties.push("full_access".to_owned());
            }
            CapabilityChoice::RunsOn(_) => return Ok(orb.clone()),
        }
        remove_properties.retain(|name| object.properties.contains_key(name));
        if properties.is_empty() && remove_properties.is_empty() {
            return Ok(orb.clone());
        }
        let written = engine
            .update_object_checked(
                &orb.id,
                ObjectPatch {
                    title: None,
                    body: None,
                    properties,
                    remove_properties,
                    expected_revision: object.revision,
                },
                &orb::orb_registry(),
            )
            .map_err(|error| orb_error(error, &orb.id))?
            .value;
        orb::read_orb(&written).map_err(|problem| super::problem_error(&problem))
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
