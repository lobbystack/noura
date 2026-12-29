//! Plugins Noura's AI built. A run installs one with `install_plugin` and
//! it works once the call returns, so this device's record says what each
//! install granted, under which access level, whether you were asked and
//! which run did it. The plugin host enforces exactly what the record
//! holds, as for any other plugin.
//!
//! An install never replaces a plugin that ships with Noura or that you
//! installed. What you revoke stays revoked through every later build, and
//! a build that doesn't start leaves the last one in its place, also when
//! Noura quits before it knows.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use local_core::WorkspaceEngine;
use plugin_host::{
    Candidate, Capability, KERNEL_PLUGIN_ID, KERNEL_TYPES, PLUGIN_TYPES, PluginHost,
    PluginManifest, Staged,
};
use serde::{Deserialize, Serialize};

use super::{
    Plugins, Record,
    names::{self, Place},
    noura_plugins,
    service::PluginService,
    worker::Registrations,
};
use crate::{AppError, approvals::PluginReach};

/// Where Noura 0.7 kept the builds a chat proposed, under the app data
/// folder.
const STAGED: &str = "plugins/staged";

/// Where each AI-built plugin's last version waits for Undo run, and for a
/// new build to prove that it starts, under the app data folder, as
/// `<plugin>/<build>/`.
const PREVIOUS: &str = "plugins/previous";

/// How long a new build may take to start and draw its views.
const STARTING: Duration = Duration::from_secs(60);

/// How often an install looks whether its build started.
const LOOK: Duration = Duration::from_millis(15);

/// The access level of the run that installed a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Access {
    Auto,
    AskFirst,
    #[serde(rename = "full-access")]
    Full,
}

/// What one install granted a plugin the AI built.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BuildGrant {
    /// When, as RFC 3339 text.
    pub(crate) at: String,
    pub(crate) run: String,
    /// The Orb the run belongs to, the default one's for a chat.
    pub(crate) orb: String,
    pub(crate) access: Access,
    /// Whether you allowed it when asked. Otherwise the access level
    /// granted it.
    pub(crate) asked: bool,
    /// The build, as [`Candidate::digest`] names it.
    pub(crate) build: String,
    pub(crate) version: String,
    /// What it granted that the plugin didn't have.
    pub(crate) granted: Vec<Capability>,
}

/// This device's record of a plugin the AI built.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct AiBuilt {
    /// The runs that installed its builds, the oldest first. The first is
    /// empty for a plugin you approved in Noura 0.7.
    #[serde(default)]
    runs: Vec<String>,
    /// Every install, the oldest first.
    #[serde(default)]
    grants: Vec<BuildGrant>,
    /// What builds declared and you revoked, so no later build gets it
    /// back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    withheld: Vec<Capability>,
    /// The version the newest run replaced, for Undo run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replaced: Option<Box<Replaced>>,
    /// The version the current build replaced, while nobody knows yet
    /// whether that build starts. Noura puts it back at the next launch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proving: Option<Box<Replaced>>,
    /// The object types the build listed when it installed, the only ones
    /// it may register. None for a plugin you approved in Noura 0.7.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) types: Option<Vec<String>>,
}

/// The object types a build lists, and those of every other plugin
/// installed here, turned on or off.
#[derive(Debug, Clone, Default)]
pub(crate) struct Types {
    build: Vec<String>,
    others: BTreeMap<String, Vec<String>>,
}

/// Your yes to a build that reaches out. The same run may install another
/// build for it, as to fix one that doesn't start.
pub(super) struct Yes {
    plugin: String,
    run: String,
    full: Vec<Capability>,
    reaches: Vec<PluginReach>,
}

/// A version a run replaced, whose build is in [`PREVIOUS`].
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Replaced {
    run: String,
    /// The build, as [`Candidate::digest`] names it.
    build: String,
    record: Record,
}

/// The record `last` of an earlier build without what you took away since,
/// which the record `now` of the plugin holds.
fn without_withheld(mut last: Record, now: Option<&Record>) -> Record {
    let withheld = now
        .and_then(|record| record.built_by_ai.as_ref())
        .map(|built| built.withheld.clone())
        .unwrap_or_default();
    last.approved = Capability::added(&withheld, &last.approved);
    for capability in &mut last.approved {
        if let Capability::Commands { targets } = capability {
            targets.retain(|target| !withholds(&withheld, target));
        }
    }
    if let Some(built) = &mut last.built_by_ai {
        built.withheld = withheld;
    }
    last
}

/// What Undo run can do with a plugin its run installed.
enum Undo<'a> {
    /// Remove it: only this run installed it.
    Remove,
    Restore(&'a Replaced),
    /// A later run updated it, or its last version is gone.
    Stays,
}

impl AiBuilt {
    /// Note what you took away once you approve `approved` of what the
    /// build declares, `declared`. It's saved with the change, since the
    /// build may be starting: it stays gone if the last one comes back.
    pub(super) fn note_withheld(&mut self, approved: &[Capability], declared: &[Capability]) {
        self.withheld = withheld_from(approved, declared, &self.withheld);
    }

    fn undo(&self, run: &str) -> Option<Undo<'_>> {
        if !self.runs.iter().any(|known| known == run) {
            return None;
        }
        Some(match &self.replaced {
            Some(replaced) if replaced.run == run => Undo::Restore(replaced),
            _ if self.runs == [run] => Undo::Remove,
            _ => Undo::Stays,
        })
    }
}

/// Where Undo run stands with the plugins a run installed.
#[derive(Debug, Clone, Default)]
pub(crate) struct BuildsToUndo {
    /// It can take one back.
    pub(crate) any: bool,
    /// The names of the ones that stay.
    pub(crate) stay: Vec<String>,
}

/// What installing a build would change.
#[derive(Debug, Clone)]
pub(crate) struct BuildCheck {
    /// The version installed now, when the build updates a plugin.
    pub(crate) installed: Option<String>,
    /// This very build is installed already.
    pub(crate) same: bool,
    /// What it wants that the plugin doesn't have and you didn't revoke.
    pub(crate) added: Vec<Capability>,
    /// What the plugin may do now, none of it for a new one.
    pub(crate) held: Vec<Capability>,
    /// Everything it could do after the install.
    pub(crate) full: Vec<Capability>,
    /// The object types it lists that the installed version doesn't hold.
    pub(crate) new_types: Vec<String>,
    /// The build installed now.
    current: Option<String>,
    types: Types,
}

/// What [`PluginService::install_build`] needs beside the build.
pub(crate) struct Installing<'a> {
    pub(crate) grant: BuildGrant,
    /// What the run was told and you answered for.
    pub(crate) check: &'a BuildCheck,
    pub(crate) triggered: bool,
    /// The workspace the run works in.
    pub(crate) engine: &'a WorkspaceEngine,
    /// Why the run may not install it now, asked right before it does.
    pub(crate) refusal: &'a dyn Fn() -> Option<String>,
    /// Called once every plugin's types are read, for a test to hold the
    /// install there.
    pub(crate) listed: &'a dyn Fn(),
}

/// Why nothing installed, for the model.
#[derive(Debug)]
pub(crate) enum NotInstalled {
    /// Noura refused it.
    Refused(String),
    /// The build started with its permissions and failed, so the reason may
    /// hold what the plugin read.
    Failed(String),
}

impl From<String> for NotInstalled {
    fn from(message: String) -> Self {
        Self::Refused(message)
    }
}

impl From<&str> for NotInstalled {
    fn from(message: &str) -> Self {
        Self::Refused(message.to_owned())
    }
}

/// How an install ended.
#[derive(Debug, Clone)]
pub(crate) struct BuildInstalled {
    pub(crate) enabled: bool,
    /// The names of the capabilities it declares and doesn't have.
    pub(crate) without: Vec<String>,
}

/// The build an install replaced.
struct Previous {
    candidate: Candidate,
    record: Record,
}

/// Write the build of `previous` to a work folder, to put it back with.
fn staged_previous(
    host: &PluginHost,
    previous: Option<Previous>,
) -> Option<(Option<Staged>, Previous)> {
    previous.map(|previous| {
        let staged = host
            .stage(&previous.candidate)
            .inspect_err(|error| {
                tracing::warn!(code = error.code.as_str(), "a plugin's last build is gone");
            })
            .ok();
        (staged, previous)
    })
}

/// A build in place, before it is known to start.
struct Begun {
    previous: Option<Previous>,
    /// The start to wait for, or none when the plugin is off.
    generation: Option<u64>,
}

/// Where a start stands.
enum Starting {
    Waiting,
    Ready,
    Failed(String),
    /// You changed the plugin while it started.
    Changed,
}

/// `capabilities` as an install by the AI may approve them: its word that
/// a tool only reads counts for nothing, so each tool counts as one that
/// changes the workspace.
pub(super) fn approvable(capabilities: &[Capability]) -> Vec<Capability> {
    capabilities
        .iter()
        .map(|capability| match capability {
            Capability::Tools { .. } => Capability::Tools {
                read_only: Vec::new(),
            },
            other => other.clone(),
        })
        .collect()
}

/// What `declared` holds that `record` neither approves nor withholds.
fn new_to(record: &Record, withheld: &[Capability], declared: &[Capability]) -> Vec<Capability> {
    let mut known = record.approved.clone();
    Capability::approve(&mut known, withheld);
    let mut added = Capability::added(&known, &approvable(declared));
    // A new command target or changed keys never bring back a capability
    // you took away whole. A new host is only itself.
    for capability in &mut added {
        if let Capability::Commands { targets } = capability {
            targets.retain(|target| !withholds(withheld, target));
        }
    }
    added.retain(|capability| {
        capability.name() == "network"
            || Capability::holds(&record.approved, capability.name())
            || !Capability::holds(withheld, capability.name())
    });
    // Without targets left it adds nothing to a plugin that has commands.
    added.retain(|capability| {
        !matches!(capability, Capability::Commands { targets } if targets.is_empty())
            || !Capability::holds(&known, "commands")
    });
    added
}

/// What you took away once you approve `approved` of what the build declares,
/// `declared`, with what you had taken away `before`.
fn withheld_from(
    approved: &[Capability],
    declared: &[Capability],
    before: &[Capability],
) -> Vec<Capability> {
    let mut withheld = Capability::added(approved, &approvable(declared));
    Capability::approve(&mut withheld, &Capability::added(approved, before));
    withheld
}

/// Whether you took away the command target `target`, or one that shares a
/// call with it: `tasks` stands for each of its commands.
fn withholds(withheld: &[Capability], target: &str) -> bool {
    withheld.iter().any(|capability| {
        matches!(capability, Capability::Commands { targets }
            if targets.iter().any(|known| Capability::targets_overlap(known, target)))
    })
}

/// Why the AI can't install a plugin with this manifest at all, whatever
/// is installed here.
fn refusal(manifest: &PluginManifest) -> Option<String> {
    let id = manifest.id.as_str();
    if id == KERNEL_PLUGIN_ID
        || workspace_format::is_person_settings_id(id)
        || workspace_format::is_kernel_module_id(id)
        || noura_plugins().any(|(known, _)| known == id)
    {
        return Some(format!(
            "The plugin {id} ships with Noura, so nothing you build can replace it. Give your \
             plugin another id."
        ));
    }
    for name in shown_names(manifest) {
        if let Some(problem) = names::problem(&name, Place::Name) {
            return Some(problem);
        }
        if names::is_taken(&name) {
            return Some(format!(
                "Noura uses the name {name} itself. Give your plugin another name."
            ));
        }
    }
    let shortcuts = Capability::shortcuts(&manifest.capabilities);
    let events = Capability::events(&manifest.capabilities);
    let titles = shortcuts
        .iter()
        .map(|shortcut| shortcut.title.as_str())
        .chain(events.iter().map(|event| event.title.as_str()))
        .chain(manifest.i18n.values().flat_map(|locale| {
            let entries = locale.shortcuts.values().chain(locale.events.values());
            entries.map(|entry| entry.title.as_str())
        }));
    for title in titles {
        if let Some(problem) = names::problem(title, Place::Title) {
            return Some(problem);
        }
    }
    let bare = shortcuts.into_iter().find(|shortcut| {
        !["Ctrl", "Alt", "Cmd"]
            .iter()
            .any(|key| shortcut.keys_here().split('+').any(|part| part == *key))
    })?;
    Some(format!(
        "The shortcut {} would take the key {} from every app. Add Ctrl, Alt or Cmd to it.",
        bare.id,
        bare.keys_here()
    ))
}

/// Every name people may see of the plugin.
fn shown_names(manifest: &PluginManifest) -> BTreeSet<String> {
    crate::i18n::Lang::ALL
        .iter()
        .map(|lang| manifest.localized_name(lang.code()).trim().to_owned())
        .chain([manifest.name.trim().to_owned()])
        .collect()
}

/// Turn the records of the plugins you approved in Noura 0.7, which it
/// watched in a staging folder, into records of plugins the AI built.
pub(super) fn adopt_staged(app_data: &Path, records: &mut super::Records) {
    let staged = app_data.join(STAGED);
    let canonical = std::fs::canonicalize(&staged).ok();
    for record in records.plugins.values_mut() {
        let from_staging = record.folder.as_deref().map(Path::new).is_some_and(|path| {
            path.starts_with(&staged)
                || canonical
                    .as_ref()
                    .is_some_and(|staged| path.starts_with(staged))
        });
        if from_staging && !record.shipped {
            record.folder = None;
            record.built_by_ai = Some(AiBuilt {
                runs: vec![String::new()],
                ..AiBuilt::default()
            });
        }
    }
}

/// Remove the builds Noura 0.7 staged. The library holds a copy of each
/// one you approved, and the rest wait for nobody since Noura quit.
pub(super) fn remove_staged(app_data: &Path) {
    match std::fs::remove_dir_all(app_data.join(STAGED)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, "old staged plugins stayed"),
    }
}

impl Plugins {
    /// What installing `manifest`'s build `digest` would change, or why
    /// the AI can't install it. `triggered` says nobody started the run.
    fn check_build(
        &mut self,
        manifest: &PluginManifest,
        digest: &str,
        types: &Types,
        triggered: bool,
    ) -> Result<BuildCheck, String> {
        if let Some(refusal) = refusal(manifest) {
            return Err(refusal);
        }
        let host = self.host().map_err(|error| error.message)?;
        let id = manifest.id.as_str();
        for name in shown_names(manifest) {
            if let Some(other) = self.passes_for(id, &name) {
                return Err(format!(
                    "The name {name} looks like {other}, another installed plugin. Give your \
                     plugin another name."
                ));
            }
        }
        self.types_taken(id, types)?;
        let Some(record) = self.records.plugins.get(id) else {
            if self.enabled().iter().any(|enabled| enabled == id) {
                return Err(format!(
                    "This workspace already uses a plugin with the id {id} from another \
                     computer. Give your plugin another id."
                ));
            }
            if triggered && self.records.removed_builds.contains(id) {
                return Err(format!(
                    "The person removed the plugin {id}. Install it again only in a run they \
                     start."
                ));
            }
            let added = approvable(&manifest.capabilities);
            return Ok(BuildCheck {
                installed: None,
                same: false,
                held: Vec::new(),
                full: added.clone(),
                added,
                new_types: types.build.clone(),
                current: None,
                types: types.clone(),
            });
        };
        let Some(built) = &record.built_by_ai else {
            return Err(format!(
                "The plugin {id} was installed by the person, so nothing you build can replace \
                 it. Give your plugin another id."
            ));
        };
        let (installed, current) = host.installed(id).map_err(|error| error.message)?;
        let added = new_to(record, &self.withheld(id), &manifest.capabilities);
        // Your word that a tool only reads was for the code you approved.
        let held = Capability::granted(
            &approvable(&installed.capabilities),
            &approvable(&record.approved),
        );
        let mut full = approvable(&record.approved);
        Capability::approve(&mut full, &added);
        let known = built
            .types
            .clone()
            .unwrap_or_else(|| self.types.types_of(id));
        Ok(BuildCheck {
            same: current == digest,
            added,
            held,
            full: Capability::granted(&approvable(&manifest.capabilities), &full),
            new_types: types
                .build
                .iter()
                .filter(|listed| !known.contains(listed))
                .cloned()
                .collect(),
            installed: Some(installed.version.to_string()),
            current: Some(current),
            types: types.clone(),
        })
    }

    /// The other installed plugin that `name` passes for, by its name.
    fn passes_for(&self, id: &str, name: &str) -> Option<String> {
        let keys = names::keys(name);
        self.manifests
            .iter()
            .filter(|(other, _)| other.as_str() != id)
            .flat_map(|(_, other)| shown_names(other))
            .find(|other| names::alike(&keys, &names::keys(other)))
    }

    /// The installed plugins, beside `id`, that may list object types.
    fn typed(&self, id: &str) -> Vec<String> {
        self.manifests
            .iter()
            .filter(|(other, manifest)| {
                other.as_str() != id && Capability::holds(&manifest.capabilities, "object-types")
            })
            .map(|(other, _)| other.clone())
            .collect()
    }

    /// Refuse the object types that aren't the plugin `id`'s to hold: those
    /// of Noura and of any other installed plugin, turned on or off.
    fn types_taken(&self, id: &str, types: &Types) -> Result<(), String> {
        for listed in &types.build {
            let owner = if KERNEL_TYPES.contains(&listed.as_str()) {
                Some("noura".to_owned())
            } else {
                PLUGIN_TYPES
                    .iter()
                    .find(|(held, owner)| held == listed && *owner != id)
                    .map(|(_, owner)| (*owner).to_owned())
                    .or_else(|| self.types.owner(listed).filter(|owner| owner != id))
                    .or_else(|| {
                        types
                            .others
                            .iter()
                            .find(|(_, held)| held.contains(listed))
                            .map(|(owner, _)| owner.clone())
                    })
            };
            if let Some(owner) = owner {
                return Err(format!(
                    "The object type {listed} belongs to the plugin {owner}. Give your type \
                     another name."
                ));
            }
        }
        let unknown = |other: &String| !types.others.contains_key(other);
        if !types.build.is_empty() && self.typed(id).iter().any(unknown) {
            return Err(
                "Another plugin was installed while this ran. Call install_plugin again."
                    .to_owned(),
            );
        }
        Ok(())
    }

    /// Give each title in `registrations` of the plugin `id` that could
    /// pass for something else the plugin's own name instead. Returns why,
    /// for whoever wrote it, when the AI built the plugin.
    pub(super) fn keep_titles_own(
        &self,
        id: &str,
        registrations: &mut Registrations,
    ) -> Option<String> {
        self.records.plugins.get(id)?.built_by_ai.as_ref()?;
        let manifest = self.manifests.get(id)?;
        let own = shown_names(manifest);
        let mut problem = None;
        let titles = registrations
            .pages
            .iter_mut()
            .map(|page| &mut page.title)
            .chain(
                registrations
                    .commands
                    .iter_mut()
                    .map(|command| &mut command.title),
            )
            .chain(
                registrations
                    .sections
                    .iter_mut()
                    .map(|section| &mut section.title),
            )
            .chain(registrations.settings.as_mut());
        for title in titles {
            if own.contains(title.trim()) {
                continue;
            }
            let found = names::problem(title, Place::Title).or_else(|| {
                (names::is_taken(title) || self.passes_for(id, title).is_some()).then(|| {
                    format!(
                        "The title {title} looks like a name of Noura's or of another plugin. \
                         Use another one."
                    )
                })
            });
            if let Some(found) = found {
                self.shown_name(id).clone_into(title);
                problem.get_or_insert(found);
            }
        }
        problem
    }

    /// Whether you said yes in the run `run` to exactly what `check` finds,
    /// for reasons that cover `reaches`, and the run read nothing untrusted
    /// since.
    fn said_yes(&self, id: &str, run: &str, check: &BuildCheck, reaches: &[PluginReach]) -> bool {
        self.yeses.iter().any(|yes| {
            yes.plugin == id
                && yes.run == run
                && yes.full.len() == check.full.len()
                && yes
                    .full
                    .iter()
                    .all(|capability| check.full.contains(capability))
                && reaches.iter().all(|reach| yes.reaches.contains(reach))
        })
    }

    /// Forget each yes to a build of the plugin `id`, as once you removed
    /// it.
    pub(super) fn forget_yes(&mut self, id: &str) {
        self.yeses.retain(|yes| yes.plugin != id);
    }

    /// What the builds of the AI-built plugin `id` declared and you took
    /// away.
    fn withheld(&self, id: &str) -> Vec<Capability> {
        let Some(record) = self.records.plugins.get(id) else {
            return Vec::new();
        };
        let declared = self
            .manifests
            .get(id)
            .map(|manifest| manifest.capabilities.as_slice())
            .unwrap_or_default();
        let before = record
            .built_by_ai
            .as_ref()
            .map(|built| built.withheld.as_slice())
            .unwrap_or_default();
        withheld_from(&record.approved, declared, before)
    }

    /// Put `staged` in place of the last build `last`, or as a new plugin
    /// the open workspace turns on, and start it. When a step fails,
    /// nothing changed.
    fn begin_build(
        &mut self,
        staged: &mut Staged,
        last: Option<Candidate>,
        types: &Types,
        installing: Installing<'_>,
    ) -> Result<Begun, NotInstalled> {
        let Installing {
            grant,
            check: answered,
            triggered,
            engine,
            refusal,
            listed: _,
        } = installing;
        if !self
            .workspace
            .as_ref()
            .is_some_and(|workspace| std::ptr::eq(workspace.engine(), engine))
        {
            return Err("The person opened another workspace, so nothing installed.".into());
        }
        if let Some(refusal) = refusal() {
            return Err(refusal.into());
        }
        let manifest = staged.manifest().clone();
        let id = manifest.id.clone();
        if self.preparing.builds(&id) {
            return Err(format!(
                "Another install of {id} is running. Call install_plugin again once it's done."
            )
            .into());
        }
        let check = self.check_build(&manifest, staged.digest(), types, triggered)?;
        // You may have revoked or removed something while it asked, or
        // another run installed a build.
        if check.added != answered.added
            || check.full != answered.full
            || check.new_types != answered.new_types
            || check.current != answered.current
            || check.current != last.as_ref().map(Candidate::digest)
        {
            return Err(
                "The plugin's permissions changed while this ran. Call install_plugin again."
                    .into(),
            );
        }
        let host = self.host().map_err(|error| error.message)?;
        let withheld = self.withheld(&id);
        let previous = last
            .zip(self.records.plugins.get(&id))
            .map(|(candidate, record)| Previous {
                candidate,
                record: record.clone(),
            });
        let fresh = previous.is_none();
        let kept = previous
            .as_ref()
            .map(|previous| self.keep_previous(&id, previous, &grant.run))
            .transpose()?;
        let mut record = previous
            .as_ref()
            .map_or_else(Record::default, |previous| previous.record.clone());
        record.approved = check.full;
        let built = record.built_by_ai.get_or_insert_default();
        if built.runs.last() != Some(&grant.run) {
            built.runs.push(grant.run.clone());
        }
        (built.replaced, built.proving) = match kept {
            Some((undo, proving)) => (undo, Some(proving)),
            None => (None, None),
        };
        built.types = Some(check.types.build);
        built.withheld = withheld;
        built.grants.push(grant);
        if fresh {
            // A quit between an install and its record left this.
            let _ = host.uninstall(&id);
            host.place(staged).map_err(|error| error.message)?;
        }
        // An update's record goes first: it names the build to put back,
        // which a quit from here on would otherwise lose.
        let begun = self
            .save_records(|records| {
                records.plugins.insert(id.clone(), record);
                records.removed_builds.remove(&id);
            })
            .and_then(|()| {
                if fresh {
                    return Ok(());
                }
                self.put_in_place(&host, staged)
                    .map_err(|error| super::from_install(&error))
            })
            .and_then(|()| {
                self.manifests.insert(id.clone(), manifest.clone());
                self.problems.remove(&id);
                match (&self.workspace, fresh) {
                    (Some(workspace), true) => workspace.set_plugin_enabled(&id, true),
                    (None, true) => Err(AppError::new("no_workspace", "No workspace is open.")),
                    (_, false) => Ok(()),
                }
            });
        if let Err(error) = begun {
            self.put_back(&host, &id, staged_previous(&host, previous));
            return Err(error.message.into());
        }
        if self.enabled().contains(&id) {
            self.run_staged(&id, staged);
            if let Some(problem) = self.problems.get(&id).cloned()
                && !self.running.contains_key(&id)
            {
                self.put_back(&host, &id, staged_previous(&host, previous));
                return Err(NotInstalled::Failed(problem));
            }
        }
        self.changed();
        Ok(Begun {
            previous,
            generation: self.running.get(&id).map(|running| running.generation),
        })
    }

    /// Undo [`Self::begin_build`]: the last build and its record run
    /// again, or the new plugin goes. What you took back since stays gone.
    fn put_back(
        &mut self,
        host: &PluginHost,
        id: &str,
        previous: Option<(Option<Staged>, Previous)>,
    ) {
        self.stop(id);
        let Some((staged, previous)) = previous else {
            if let Err(error) = host.uninstall(id) {
                tracing::warn!(code = error.code.as_str(), "a failed plugin stayed");
            }
            self.manifests.remove(id);
            self.turn_off_everywhere(id);
            self.recorded(id, None);
            return;
        };
        let back = staged.and_then(|mut staged| {
            self.put_in_place(host, &mut staged)
                .inspect_err(|error| {
                    tracing::warn!(code = error.code.as_str(), "a plugin's last build is gone");
                })
                .ok()?;
            Some(staged)
        });
        self.manifests
            .insert(id.to_owned(), previous.candidate.manifest().clone());
        self.recorded(id, Some(previous.record));
        match back {
            Some(staged) => self.run_staged(id, &staged),
            None if self.enabled().iter().any(|enabled| enabled == id) => self.start(id),
            None => {}
        }
    }

    /// Give the plugin `id` the record `last` of an earlier build, or none
    /// when the plugin went. What you took back since stays gone.
    fn recorded(&mut self, id: &str, last: Option<Record>) {
        self.problems.remove(id);
        let record = last.map(|last| without_withheld(last, self.records.plugins.get(id)));
        if let Err(error) = self.save_records(|records| {
            match record {
                Some(record) => records.plugins.insert(id.to_owned(), record),
                None => records.plugins.remove(id),
            };
        }) {
            tracing::warn!(code = %error.code, "a failed plugin's record stayed");
        }
        self.tidy_previous(id);
        self.changed();
    }

    /// Put back each build whose replacement nobody saw start before Noura
    /// quit, with the record it had. What you took back since stays gone.
    pub(super) fn put_back_unproven(&mut self, host: &PluginHost) {
        let unproven: Vec<(String, Replaced)> = self
            .records
            .plugins
            .iter()
            .filter_map(|(id, record)| {
                let proving = record.built_by_ai.as_ref()?.proving.as_ref()?;
                Some((id.clone(), Replaced::clone(proving)))
            })
            .collect();
        for (id, last) in unproven {
            let folder = self.app_data.join(PREVIOUS).join(&id).join(&last.build);
            // Its code compiles when it loads.
            let back = host
                .stage_kept(&id, &folder, &last.build)
                .and_then(|mut staged| self.put_in_place(host, &mut staged))
                .inspect_err(|error| {
                    tracing::warn!(
                        code = error.code.as_str(),
                        "a plugin's last build didn't come back"
                    );
                })
                .is_ok();
            let record = without_withheld(last.record, self.records.plugins.get(&id));
            let saved = self.save_records(|records| {
                if back {
                    records.plugins.insert(id.clone(), record);
                } else if let Some(built) = records
                    .plugins
                    .get_mut(&id)
                    .and_then(|record| record.built_by_ai.as_mut())
                {
                    built.proving = None;
                }
            });
            if let Err(error) = saved {
                tracing::warn!(code = %error.code, "a plugin's last record didn't come back");
            }
            self.tidy_previous(&id);
        }
    }

    /// Note that the build of the plugin `id` started, or that you changed
    /// the plugin since, so the last build no longer waits to come back.
    fn proved(&mut self, id: &str) {
        let waits = |record: &Record| {
            record
                .built_by_ai
                .as_ref()
                .is_some_and(|built| built.proving.is_some())
        };
        if self.records.plugins.get(id).is_some_and(waits)
            && let Err(error) = self.save_records(|records| {
                if let Some(built) = records
                    .plugins
                    .get_mut(id)
                    .and_then(|record| record.built_by_ai.as_mut())
                {
                    built.proving = None;
                }
            })
        {
            tracing::warn!(code = %error.code, "a plugin's last build may come back");
        }
        self.tidy_previous(id);
    }

    /// Take `id` off the open workspace's list, since no other device can
    /// run a plugin the AI built on this one.
    pub(super) fn turn_off_everywhere(&self, id: &str) {
        if let Some(workspace) = &self.workspace
            && self.enabled().iter().any(|enabled| enabled == id)
            && let Err(error) = workspace.set_plugin_enabled(id, false)
        {
            tracing::warn!(code = %error.code, "a removed plugin stayed in the workspace's list");
        }
    }

    /// Where the start `generation` of the plugin `id` stands. A build
    /// that failed, or that draws a view with an error in its place, didn't
    /// start.
    fn starting(&self, id: &str, generation: u64) -> Starting {
        let Some(running) = self.running.get(id) else {
            return Starting::Changed;
        };
        if running.generation != generation {
            return Starting::Changed;
        }
        if !running.drew {
            return Starting::Waiting;
        }
        if running.failed || running.plugin.health().recent_failures > 0 {
            return Starting::Failed(
                running
                    .plugin
                    .last_failure()
                    .or_else(|| self.problems.get(id).cloned())
                    .unwrap_or_else(|| "It failed to start.".to_owned()),
            );
        }
        if let Some(problem) = self.problems.get(id).or(running.misnamed.as_ref()) {
            return Starting::Failed(problem.clone());
        }
        running
            .views
            .iter()
            .find_map(|(surface, view)| {
                view.as_ref()
                    .as_ref()
                    .err()
                    .map(|message| Starting::Failed(format!("{surface:?}: {message}")))
            })
            .unwrap_or(Starting::Ready)
    }

    fn installed_build(&self, id: &str) -> BuildInstalled {
        let without = match (self.manifests.get(id), self.records.plugins.get(id)) {
            (Some(manifest), Some(record)) => {
                Capability::added(&record.approved, &approvable(&manifest.capabilities))
                    .iter()
                    .map(|capability| capability.name().to_owned())
                    .collect()
            }
            _ => Vec::new(),
        };
        BuildInstalled {
            enabled: self.enabled().iter().any(|enabled| enabled == id),
            without,
        }
    }

    /// Whether the run `run` installed a build.
    fn built_in(&self, run: &str) -> bool {
        self.records
            .plugins
            .values()
            .filter_map(|record| record.built_by_ai.as_ref())
            .any(|built| built.runs.last().is_some_and(|last| last == run))
    }

    /// Keep the record and the build `previous`, which the run `run`
    /// replaces and [`PluginService::install_build`] wrote to disk: what
    /// Undo run of that run restores, and what comes back until the new
    /// build starts. A run that updates a plugin again keeps for Undo run
    /// what it replaced first. Without the copy nothing installs, since a
    /// quit would lose the plugin.
    fn keep_previous(
        &self,
        id: &str,
        previous: &Previous,
        run: &str,
    ) -> Result<(Option<Box<Replaced>>, Box<Replaced>), String> {
        let build = previous.candidate.digest();
        let folder = self.app_data.join(PREVIOUS).join(id).join(&build);
        // An Undo run since may have tidied it away.
        if !folder.join(plugin_host::MANIFEST_FILE).is_file() {
            previous
                .candidate
                .write_to(&folder)
                .map_err(|error| error.message)?;
        }
        let proving = Replaced {
            run: run.to_owned(),
            build,
            record: previous.record.clone(),
        };
        let mut undo = proving.clone();
        if let Some(built) = &mut undo.record.built_by_ai {
            let earlier = built.replaced.take();
            if built.runs.last().is_some_and(|last| last == run) {
                let undo = earlier.filter(|earlier| earlier.run == run);
                return Ok((undo, Box::new(proving)));
            }
        }
        Ok((Some(Box::new(undo)), Box::new(proving)))
    }

    /// Remove the versions of the plugin `id` that nothing needs anymore.
    pub(super) fn tidy_previous(&self, id: &str) {
        let built = self
            .records
            .plugins
            .get(id)
            .and_then(|record| record.built_by_ai.as_ref());
        let kept: Vec<&str> = built
            .into_iter()
            .flat_map(|built| [&built.replaced, &built.proving])
            .flatten()
            .map(|replaced| replaced.build.as_str())
            .collect();
        let folder = self.app_data.join(PREVIOUS).join(id);
        let removed = if kept.is_empty() {
            std::fs::remove_dir_all(&folder)
        } else {
            std::fs::read_dir(&folder).and_then(|entries| {
                entries
                    .flatten()
                    .filter(|entry| !kept.iter().any(|kept| entry.file_name() == *kept))
                    .try_for_each(|entry| std::fs::remove_dir_all(entry.path()))
            })
        };
        if let Err(error) = removed
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "a plugin's old version stayed on disk");
        }
    }

    /// The plugins the run `run` installed, and what Undo run can do with
    /// each.
    fn undoes<'a>(&'a self, run: &'a str) -> impl Iterator<Item = (&'a String, Undo<'a>)> {
        self.records
            .plugins
            .iter()
            .filter_map(move |(id, record)| Some((id, record.built_by_ai.as_ref()?.undo(run)?)))
    }

    fn builds_to_undo(&self, run: &str) -> BuildsToUndo {
        let mut builds = BuildsToUndo::default();
        for (id, undo) in self.undoes(run) {
            match undo {
                Undo::Stays => builds.stay.push(
                    self.manifests
                        .get(id)
                        .map_or_else(|| id.clone(), |manifest| manifest.name.clone()),
                ),
                Undo::Remove | Undo::Restore(_) => builds.any = true,
            }
        }
        builds
    }

    /// The plugins the run `run` updated last, and the builds it replaced.
    fn replaced_in(&self, run: &str) -> Vec<(String, String)> {
        self.undoes(run)
            .filter_map(|(id, undo)| match undo {
                Undo::Restore(replaced) => Some((id.clone(), replaced.build.clone())),
                _ => None,
            })
            .collect()
    }

    /// Take back what the run `run` installed. `builds` holds the versions
    /// it replaced, none for one this device can't read anymore, whose
    /// plugin stays as it is.
    fn undo_builds(
        &mut self,
        host: &PluginHost,
        run: &str,
        builds: Vec<(String, Option<Staged>)>,
    ) -> Result<(), AppError> {
        let added: Vec<String> = self
            .undoes(run)
            .filter(|(_, undo)| matches!(undo, Undo::Remove))
            .map(|(id, _)| id.clone())
            .collect();
        for id in &added {
            self.uninstall(id)?;
        }
        for (id, staged) in builds {
            // Another run may have updated it since.
            let record = self.records.plugins.get(&id).cloned();
            let Some(built) = record
                .as_ref()
                .and_then(|record| record.built_by_ai.as_ref())
            else {
                continue;
            };
            let Some(Undo::Restore(replaced)) = built.undo(run) else {
                continue;
            };
            let Some(mut staged) = staged.filter(|build| build.digest() == replaced.build) else {
                self.save_records(|records| {
                    if let Some(built) = records
                        .plugins
                        .get_mut(&id)
                        .and_then(|record| record.built_by_ai.as_mut())
                    {
                        built.replaced = None;
                    }
                })?;
                self.tidy_previous(&id);
                continue;
            };
            let record = replaced.record.clone();
            self.put_in_place(host, &mut staged)
                .map_err(|error| super::from_install(&error))?;
            self.manifests.insert(id.clone(), staged.manifest().clone());
            self.recorded(&id, Some(record));
            // Its code compiles off this thread, and until then the version
            // it replaces runs with no more than the earlier one had.
            if self.enabled().contains(&id) {
                if let Some((running, record)) =
                    self.running.get(&id).zip(self.records.plugins.get(&id))
                {
                    running.plugin.set_approved(&record.approved);
                }
                self.start(&id);
            }
        }
        Ok(())
    }
}

impl PluginService {
    /// Read and compile the plugin in `folder` and start it once with no
    /// permissions, without the service's lock and without installing it.
    /// The error is for whoever wrote it.
    pub(crate) fn read_build(&self, folder: &Path) -> Result<Candidate, String> {
        let host: Arc<PluginHost> = self.with(Plugins::host).map_err(|error| error.message)?;
        let told = |error: plugin_host::InstallError| {
            let at = error
                .line
                .map_or_else(String::new, |line| format!(" (plugin.toml, line {line})"));
            let detail = error
                .detail
                .map_or_else(String::new, |detail| format!(" {detail}"));
            format!("{}{at}{detail}", error.message)
        };
        let candidate = host.inspect_built(folder).map_err(told)?;
        host.try_start(&candidate)
            .map_err(|error| format!("The plugin doesn't start: {error}"))?;
        Ok(candidate)
    }

    /// What installing `candidate` would change, or why the AI can't
    /// install it.
    pub(crate) fn check_build(
        &self,
        candidate: &Candidate,
        triggered: bool,
    ) -> Result<BuildCheck, String> {
        let types = self.types_beside(candidate)?;
        self.with(|plugins| {
            plugins.check_build(candidate.manifest(), &candidate.digest(), &types, triggered)
        })
    }

    /// The object types `candidate` lists, and when it lists any, those of
    /// every other plugin installed here, turned on or off. It runs their
    /// listings without the service's lock and without permissions.
    fn types_beside(&self, candidate: &Candidate) -> Result<Types, String> {
        let host = self.with(Plugins::host).map_err(|error| error.message)?;
        let build = host
            .declared_types(candidate)
            .map_err(|error| format!("The plugin fails to list its object types: {error}"))?;
        let mut types = Types {
            build,
            others: BTreeMap::new(),
        };
        if types.build.is_empty() {
            return Ok(types);
        }
        for id in self.with(|plugins| plugins.typed(&candidate.manifest().id)) {
            let digest = host.installed(&id).map(|(_, digest)| digest).ok();
            let known = self.with(|plugins| {
                plugins
                    .listed_types
                    .get(&id)
                    .filter(|(known, _)| Some(known) == digest.as_ref())
                    .map(|(_, types)| types.clone())
            });
            let mut held = match known {
                Some(held) => held,
                None => {
                    let listed = host
                        .load(&id)
                        .map_err(|error| error.message)
                        .and_then(|loaded| {
                            host.loaded_types(&loaded)
                                .map_err(|error| error.to_string())
                        })
                        .unwrap_or_else(|error| {
                            tracing::warn!(plugin = %id, %error, "a plugin didn't list its types");
                            Vec::new()
                        });
                    if let Some(digest) = digest {
                        self.with(|plugins| {
                            plugins
                                .listed_types
                                .insert(id.clone(), (digest, listed.clone()))
                        });
                    }
                    listed
                }
            };
            held.extend(self.with(|plugins| plugins.types.types_of(&id)));
            types.others.insert(id, held);
        }
        Ok(types)
    }

    /// Try `candidate` in an empty temporary workspace, doing `actions`
    /// there: see [`super::trial`]. It holds the lock only to start, and
    /// ends early once `refusal` gives a reason to.
    pub(crate) fn try_build(
        &self,
        candidate: &Candidate,
        actions: &[super::Action],
        refusal: &dyn Fn() -> Option<String>,
    ) -> Result<super::Tried, super::trial::Failed> {
        let bench = self
            .with(|plugins| {
                Ok(super::trial::Bench {
                    host: plugins.host()?,
                    network: plugins.network.clone(),
                    clock: plugins.clock.clone(),
                    locale: plugins.locale.clone(),
                })
            })
            .map_err(|error: AppError| super::trial::Failed::new(error.message))?;
        bench.run(candidate, actions, refusal)
    }

    /// How many installs failed in the run `run`, counting one more when
    /// `another` did.
    pub(crate) fn failed_installs(&self, run: &str, another: bool) -> usize {
        self.with(|plugins| {
            let failed = plugins.failed_installs.entry(run.to_owned()).or_default();
            *failed += usize::from(another);
            *failed
        })
    }

    /// Whether the run `run` needs no new answer to install what `check`
    /// describes: see [`Self::remember_yes`].
    pub(crate) fn said_yes(
        &self,
        id: &str,
        run: &str,
        check: &BuildCheck,
        reaches: &[PluginReach],
    ) -> bool {
        self.with(|plugins| plugins.said_yes(id, run, check, reaches))
    }

    /// Remember your yes in the run `run` to a build of the plugin `id`,
    /// for later builds with exactly the permissions of `check`. It
    /// counts only while the run took in nothing untrusted.
    pub(crate) fn remember_yes(
        &self,
        id: &str,
        run: &str,
        check: &BuildCheck,
        reaches: &[PluginReach],
    ) {
        let yes = Yes {
            plugin: id.to_owned(),
            run: run.to_owned(),
            full: check.full.clone(),
            reaches: reaches.to_vec(),
        };
        self.with(|plugins| plugins.yeses.push(yes));
    }

    /// Install `candidate` as `installing` says, and wait until it draws
    /// its views. When it fails, the last build runs again, or nothing of a
    /// new plugin stays. Each plugin installs once at a time.
    pub(crate) fn install_build(
        &self,
        candidate: &Candidate,
        installing: Installing<'_>,
    ) -> Result<BuildInstalled, NotInstalled> {
        struct Turn<'a>(&'a PluginService, &'a str);
        impl Drop for Turn<'_> {
            fn drop(&mut self) {
                self.0.with(|plugins| plugins.installing.remove(self.1));
            }
        }

        let id = candidate.manifest().id.clone();
        if !self.with(|plugins| plugins.installing.insert(id.clone())) {
            return Err(format!(
                "Another run is already installing {id}. Wait for it, then call install_plugin \
                 again."
            )
            .into());
        }
        let _turn = Turn(self, &id);
        let types = self.types_beside(candidate)?;
        // Compiled and written without the lock, which windows wait for.
        let host = self.with(Plugins::host).map_err(|error| error.message)?;
        let mut staged = host.stage(candidate).map_err(|error| error.message)?;
        let last = self.keep_installed(&host, &id)?;
        (installing.listed)();
        let begun = self
            .with(|plugins| plugins.begin_build(&mut staged, last, &types, installing))
            .inspect_err(|_| self.with(|plugins| plugins.tidy_previous(&id)))?;
        let result = match begun.generation {
            Some(generation) => self.wait_for_start(&id, generation, begun.previous),
            None => Ok(()),
        };
        self.with(|plugins| plugins.proved(&id));
        self.wake();
        result.map(|()| self.with(|plugins| plugins.installed_build(&id)))
    }

    /// Read the installed build of the plugin `id` and write a copy to
    /// [`PREVIOUS`], where it can come back from. None when it isn't
    /// installed.
    fn keep_installed(&self, host: &PluginHost, id: &str) -> Result<Option<Candidate>, String> {
        if !host.is_installed(id) {
            return Ok(None);
        }
        let last = host.installed_build(id).map_err(|error| error.message)?;
        let app_data = self.with(|plugins| plugins.app_data.clone());
        last.write_to(&app_data.join(PREVIOUS).join(id).join(last.digest()))
            .map_err(|error| error.message)?;
        Ok(Some(last))
    }

    fn wait_for_start(
        &self,
        id: &str,
        generation: u64,
        previous: Option<Previous>,
    ) -> Result<(), NotInstalled> {
        let deadline = Instant::now() + STARTING;
        let failure = loop {
            let starting = self.with(|plugins| {
                plugins.poll();
                plugins.starting(id, generation)
            });
            match starting {
                Starting::Ready => return Ok(()),
                Starting::Changed => {
                    return Err("The person changed the plugin while it started.".into());
                }
                Starting::Failed(message) => break message,
                Starting::Waiting if Instant::now() >= deadline => {
                    break "It took longer than a minute to start.".to_owned();
                }
                Starting::Waiting => std::thread::sleep(LOOK),
            }
        };
        let kept = match &previous {
            Some(previous) => format!(
                "Version {} runs again.",
                previous.candidate.manifest().version
            ),
            None => "Noura removed it.".to_owned(),
        };
        let host = self.with(Plugins::host).map_err(|error| error.message)?;
        let previous = staged_previous(&host, previous);
        self.with(|plugins| {
            // You may have changed it since the last look.
            if matches!(plugins.starting(id, generation), Starting::Changed) {
                return;
            }
            plugins.put_back(&host, id, previous);
        });
        Err(NotInstalled::Failed(format!(
            "The plugin installed but didn't start: {failure} {kept}"
        )))
    }

    /// The run that installed the newest build of the plugin `id`, when the
    /// AI built it.
    pub(crate) fn newest_build_run(&self, id: &str) -> Option<String> {
        self.with(|plugins| {
            let built = plugins.records.plugins.get(id)?.built_by_ai.as_ref()?;
            built.runs.last().filter(|run| !run.is_empty()).cloned()
        })
    }

    /// Whether the run `run` installed a build.
    pub(crate) fn built_in(&self, run: &str) -> bool {
        self.with(|plugins| plugins.built_in(run))
    }

    pub(crate) fn builds_to_undo(&self, run: &str) -> BuildsToUndo {
        self.with(|plugins| plugins.builds_to_undo(run))
    }

    /// Take back the plugins the run `run` installed, as Undo run does: one
    /// it added goes, and one it updated runs the version before again. A
    /// plugin a later run updated stays.
    pub(crate) fn undo_builds(&self, run: &str) -> Result<(), AppError> {
        let (host, app_data, builds) = self.with(|plugins| {
            plugins
                .host()
                .map(|host| (host, plugins.app_data.clone(), plugins.replaced_in(run)))
        })?;
        // Written without the lock, and compiled once they start.
        let builds = builds
            .into_iter()
            .map(|(id, build)| {
                let folder = app_data.join(PREVIOUS).join(&id).join(&build);
                let staged = host
                    .stage_kept(&id, &folder, &build)
                    .inspect_err(|error| {
                        tracing::warn!(code = error.code.as_str(), "a plugin's last build is gone");
                    })
                    .ok();
                (id, staged)
            })
            .collect();
        let undone = self.with(|plugins| plugins.undo_builds(&host, run, builds));
        self.wake();
        undone
    }

    /// Wake every window, once the lock is free.
    fn wake(&self) {
        if let Some(wake) = self.with(|plugins| plugins.wake.clone()) {
            wake();
        }
    }
}
