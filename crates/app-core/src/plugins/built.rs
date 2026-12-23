//! Plugins Noura's AI built. A run installs one with `install_plugin` and
//! it works once the call returns, so this device's record says what each
//! install granted, under which access level, whether you were asked and
//! which run did it. The plugin host enforces exactly what the record
//! holds, as for any other plugin.
//!
//! An install never replaces a plugin that ships with Noura or that you
//! installed. What you revoke stays revoked through every later build, and
//! a build that doesn't start leaves the last one in its place.

use std::{
    collections::BTreeSet,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use plugin_host::{Candidate, Capability, KERNEL_PLUGIN_ID, PluginHost, PluginManifest};
use serde::{Deserialize, Serialize};

use super::{Plugins, Record, SHIPPED_PLUGINS, service::PluginService};
use crate::AppError;

/// Where Noura 0.7 kept the builds a chat proposed, under the app data
/// folder.
const STAGED: &str = "plugins/staged";

/// Where each AI-built plugin's last version waits for Undo run, under the
/// app data folder, as `<plugin>/<build>/`.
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
    /// The installs that asked you or granted something, the oldest first.
    #[serde(default)]
    grants: Vec<BuildGrant>,
    /// What builds declared and you revoked, so no later build gets it
    /// back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    withheld: Vec<Capability>,
    /// The version the newest run replaced, for Undo run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replaced: Option<Box<Replaced>>,
}

/// A version a run replaced, whose build is in [`PREVIOUS`].
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Replaced {
    run: String,
    /// The build, as [`Candidate::digest`] names it.
    build: String,
    record: Record,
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
}

/// How an install ended.
#[derive(Debug, Clone)]
pub(crate) struct BuildInstalled {
    pub(crate) enabled: bool,
    /// The titles of the pages it added to the rail.
    pub(crate) pages: Vec<String>,
    /// The names of the capabilities it declares and doesn't have.
    pub(crate) without: Vec<String>,
}

/// The build an install replaced.
struct Previous {
    candidate: Candidate,
    record: Record,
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
fn approvable(capabilities: &[Capability]) -> Vec<Capability> {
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
    added.retain(|capability| {
        capability.name() == "network"
            || Capability::holds(&record.approved, capability.name())
            || !Capability::holds(withheld, capability.name())
    });
    added
}

/// Why the AI can't install a plugin with this manifest at all, whatever
/// is installed here.
fn refusal(manifest: &PluginManifest) -> Option<String> {
    let id = manifest.id.as_str();
    if id == KERNEL_PLUGIN_ID
        || workspace_format::is_kernel_module_id(id)
        || SHIPPED_PLUGINS.iter().any(|(shipped, _)| *shipped == id)
    {
        return Some(format!(
            "The plugin {id} ships with Noura, so nothing you build can replace it. Give your \
             plugin another id."
        ));
    }
    for name in names(manifest) {
        // The name stands in a question you answer, so it stays a name.
        if name.chars().count() > 40
            || !name
                .chars()
                .all(|char| char.is_alphanumeric() || " -'\u{2019}&+".contains(char))
        {
            return Some(format!(
                "The plugin's name \u{201c}{name}\u{201d} must be at most 40 letters, digits, \
                 spaces, hyphens, apostrophes, & and +."
            ));
        }
        if same_name(&name, "Noura")
            || SHIPPED_PLUGINS
                .iter()
                .any(|(_, shipped)| same_name(&name, shipped))
        {
            return Some(format!(
                "A plugin named {name} ships with Noura. Give your plugin another name."
            ));
        }
    }
    let bare = Capability::shortcuts(&manifest.capabilities)
        .into_iter()
        .find(|shortcut| {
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
fn names(manifest: &PluginManifest) -> BTreeSet<String> {
    crate::i18n::Lang::ALL
        .iter()
        .map(|lang| manifest.localized_name(lang.code()).trim().to_owned())
        .chain([manifest.name.trim().to_owned()])
        .collect()
}

fn same_name(one: &str, other: &str) -> bool {
    one.trim().to_lowercase() == other.trim().to_lowercase()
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
        triggered: bool,
    ) -> Result<BuildCheck, String> {
        if let Some(refusal) = refusal(manifest) {
            return Err(refusal);
        }
        let host = self.host().map_err(|error| error.message)?;
        let id = manifest.id.as_str();
        let taken = self
            .manifests
            .iter()
            .filter(|(other, _)| other.as_str() != id)
            .any(|(_, other)| {
                let others = names(other);
                names(manifest)
                    .iter()
                    .any(|name| others.iter().any(|other| same_name(name, other)))
            });
        if taken {
            return Err(format!(
                "Another installed plugin is named {}. Give your plugin another name.",
                manifest.name
            ));
        }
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
            return Ok(BuildCheck {
                installed: None,
                same: false,
                added: approvable(&manifest.capabilities),
            });
        };
        if record.built_by_ai.is_none() {
            return Err(format!(
                "The plugin {id} was installed by the person, so nothing you build can replace \
                 it. Give your plugin another id."
            ));
        }
        let (installed, current) = host.installed(id).map_err(|error| error.message)?;
        Ok(BuildCheck {
            same: current == digest,
            added: new_to(record, &self.withheld(id), &manifest.capabilities),
            installed: Some(installed.version.to_string()),
        })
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
            .map(|manifest| approvable(&manifest.capabilities))
            .unwrap_or_default();
        let mut withheld = Capability::added(&record.approved, &declared);
        let before = record
            .built_by_ai
            .as_ref()
            .map(|built| built.withheld.as_slice())
            .unwrap_or_default();
        Capability::approve(&mut withheld, &Capability::added(&record.approved, before));
        withheld
    }

    /// Put `candidate` in place of the last build, or as a new plugin the
    /// open workspace turns on, and start it. When a step fails, nothing
    /// changed.
    fn begin_build(
        &mut self,
        candidate: &Candidate,
        grant: BuildGrant,
        triggered: bool,
    ) -> Result<Begun, String> {
        let manifest = candidate.manifest();
        let id = manifest.id.clone();
        let check = self.check_build(manifest, &candidate.digest(), triggered)?;
        // You may have revoked or removed something while it asked.
        if check.added != grant.granted {
            return Err(
                "The plugin's permissions changed while this ran. Call install_plugin again."
                    .to_owned(),
            );
        }
        let host = self.host().map_err(|error| error.message)?;
        let withheld = self.withheld(&id);
        let previous = match self.records.plugins.get(&id) {
            Some(record) => Some(Previous {
                candidate: host.installed_build(&id).map_err(|error| error.message)?,
                record: record.clone(),
            }),
            None => None,
        };
        let fresh = previous.is_none();
        let replaced = previous
            .as_ref()
            .and_then(|previous| self.keep_previous(&id, previous, &grant.run));
        match &previous {
            Some(_) => host.update(candidate),
            None => {
                // A quit between an install and its record left this.
                let _ = host.uninstall(&id);
                host.install(candidate)
            }
        }
        .map_err(|error| error.message)?;
        let mut record = previous
            .as_ref()
            .map_or_else(Record::default, |previous| previous.record.clone());
        Capability::approve(&mut record.approved, &grant.granted);
        record.approved = Capability::granted(&manifest.capabilities, &record.approved);
        let built = record.built_by_ai.get_or_insert_default();
        if built.runs.last() != Some(&grant.run) {
            built.runs.push(grant.run.clone());
        }
        built.replaced = replaced;
        built.withheld = withheld;
        if fresh || grant.asked || !grant.granted.is_empty() {
            built.grants.push(grant);
        }
        let begun = self
            .save_records(|records| {
                records.plugins.insert(id.clone(), record);
                records.removed_builds.remove(&id);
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
            self.put_back(&host, &id, previous);
            return Err(error.message);
        }
        if self.enabled().contains(&id) {
            self.start(&id);
            if let Some(problem) = self.problems.get(&id).cloned()
                && !self.running.contains_key(&id)
            {
                self.put_back(&host, &id, previous);
                return Err(problem);
            }
        }
        self.changed();
        Ok(Begun {
            previous,
            generation: self.running.get(&id).map(|running| running.generation),
        })
    }

    /// Undo [`Self::begin_build`]: the last build and its record run
    /// again, or the new plugin goes.
    fn put_back(&mut self, host: &PluginHost, id: &str, previous: Option<Previous>) {
        self.stop(id);
        self.problems.remove(id);
        let record = match previous {
            Some(previous) => {
                if let Err(error) = host.update(&previous.candidate) {
                    tracing::warn!(code = error.code.as_str(), "a plugin's last build is gone");
                }
                self.manifests
                    .insert(id.to_owned(), previous.candidate.manifest().clone());
                Some(previous.record)
            }
            None => {
                if let Err(error) = host.uninstall(id) {
                    tracing::warn!(code = error.code.as_str(), "a failed plugin stayed");
                }
                self.manifests.remove(id);
                self.turn_off_everywhere(id);
                None
            }
        };
        let installed = record.is_some();
        if let Err(error) = self.save_records(|records| {
            match record {
                Some(record) => records.plugins.insert(id.to_owned(), record),
                None => records.plugins.remove(id),
            };
        }) {
            tracing::warn!(code = %error.code, "a failed plugin's record stayed");
        }
        self.tidy_previous(id);
        if installed && self.enabled().iter().any(|enabled| enabled == id) {
            self.start(id);
        }
        self.changed();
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
        if running.drawn == 0 {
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
        if let Some(problem) = self.problems.get(id) {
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
            pages: self
                .running
                .get(id)
                .map(|running| {
                    running
                        .registrations
                        .pages
                        .iter()
                        .map(|page| page.title.clone())
                        .collect()
                })
                .unwrap_or_default(),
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

    /// Keep the build and the record `previous` for Undo run of the run
    /// `run`, which replaces them. A run that updates a plugin again keeps
    /// what it replaced first. Without the copy the update can't be undone,
    /// which is no reason to refuse it.
    fn keep_previous(&self, id: &str, previous: &Previous, run: &str) -> Option<Box<Replaced>> {
        let mut record = previous.record.clone();
        let built = record.built_by_ai.as_mut()?;
        let earlier = built.replaced.take();
        if built.runs.last().is_some_and(|last| last == run) {
            return earlier.filter(|earlier| earlier.run == run);
        }
        let build = previous.candidate.digest();
        let folder = self.app_data.join(PREVIOUS).join(id).join(&build);
        if let Err(error) = previous.candidate.write_to(&folder) {
            tracing::warn!(
                code = error.code.as_str(),
                "a plugin's last version wasn't kept"
            );
            return None;
        }
        Some(Box::new(Replaced {
            run: run.to_owned(),
            build,
            record,
        }))
    }

    /// Remove the versions of the plugin `id` that Undo run no longer
    /// needs.
    pub(super) fn tidy_previous(&self, id: &str) {
        let kept = self
            .records
            .plugins
            .get(id)
            .and_then(|record| record.built_by_ai.as_ref()?.replaced.as_ref())
            .map(|replaced| replaced.build.as_str());
        let folder = self.app_data.join(PREVIOUS).join(id);
        let removed = match kept {
            None => std::fs::remove_dir_all(&folder),
            Some(kept) => std::fs::read_dir(&folder).and_then(|entries| {
                entries
                    .flatten()
                    .filter(|entry| entry.file_name() != kept)
                    .try_for_each(|entry| std::fs::remove_dir_all(entry.path()))
            }),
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
        builds: Vec<(String, Option<Candidate>)>,
    ) -> Result<(), AppError> {
        let added: Vec<String> = self
            .undoes(run)
            .filter(|(_, undo)| matches!(undo, Undo::Remove))
            .map(|(id, _)| id.clone())
            .collect();
        for id in &added {
            self.uninstall(id)?;
        }
        for (id, candidate) in builds {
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
            let Some(candidate) = candidate.filter(|build| build.digest() == replaced.build) else {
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
            // What you took back since stays gone.
            let withheld = self.withheld(&id);
            let mut record = replaced.record.clone();
            record.approved = Capability::added(&withheld, &record.approved);
            if let Some(built) = &mut record.built_by_ai {
                built.withheld = withheld;
            }
            host.update(&candidate)
                .map_err(|error| super::from_install(&error))?;
            self.put_back(host, &id, Some(Previous { candidate, record }));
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
        let manifest = plugin_host::read_manifest(folder).map_err(told)?;
        let candidate = host.inspect_update(&manifest.id, folder).map_err(told)?;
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
        self.with(|plugins| {
            plugins.check_build(candidate.manifest(), &candidate.digest(), triggered)
        })
    }

    /// Install `candidate` with what `grant` grants it, and wait until it
    /// draws its views. When it fails, the last build runs again, or
    /// nothing of a new plugin stays.
    pub(crate) fn install_build(
        &self,
        candidate: &Candidate,
        grant: BuildGrant,
        triggered: bool,
    ) -> Result<BuildInstalled, String> {
        let id = candidate.manifest().id.clone();
        let begun = self.with(|plugins| plugins.begin_build(candidate, grant, triggered))?;
        let result = match begun.generation {
            Some(generation) => self.wait_for_start(&id, generation, begun.previous),
            None => Ok(()),
        };
        self.wake();
        result.map(|()| {
            self.with(|plugins| {
                plugins.tidy_previous(&id);
                plugins.installed_build(&id)
            })
        })
    }

    fn wait_for_start(
        &self,
        id: &str,
        generation: u64,
        previous: Option<Previous>,
    ) -> Result<(), String> {
        let deadline = Instant::now() + STARTING;
        let failure = loop {
            let starting = self.with(|plugins| {
                plugins.poll();
                plugins.starting(id, generation)
            });
            match starting {
                Starting::Ready => return Ok(()),
                Starting::Changed => {
                    return Err("The person changed the plugin while it started.".to_owned());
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
        self.with(|plugins| -> Result<(), String> {
            // You may have changed it since the last look.
            if matches!(plugins.starting(id, generation), Starting::Changed) {
                return Ok(());
            }
            let host = plugins.host().map_err(|error| error.message)?;
            plugins.put_back(&host, id, previous);
            Ok(())
        })?;
        Err(format!(
            "The plugin installed but didn't start: {failure} {kept}"
        ))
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
        // Compiled without the lock, as an install is.
        let builds = builds
            .into_iter()
            .map(|(id, build)| {
                let folder = app_data.join(PREVIOUS).join(&id).join(&build);
                let candidate = host
                    .inspect_update(&id, &folder)
                    .ok()
                    .filter(|candidate| candidate.digest() == build);
                (id, candidate)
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
