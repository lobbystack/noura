//! `install_plugin`: a chat's run, or a run of an Orb that has commands,
//! installs a plugin it built. The plugin works once the call returns.
//!
//! Noura reads the folder once and compiles those bytes, so what you
//! answer for is what installs. What the plugin may reach decides whether
//! it asks, by the run's access level (`docs/architecture/plugin-runtime.md`).

use std::path::{Component, Path, PathBuf};

use local_core::WorkspaceEngine;
use plugin_host::{AiToolCall, AiToolDefinition, Capability};
use serde_json::{Value, json};
use workspace_format::orb::{self, ApprovalMode, EVERYTHING, Orb, StartedBy};

use super::{
    Ai, lock,
    tools::{Settled, TOOL_FAILED},
};
use crate::{
    approvals::{self, Decision, Effect, Facts, PluginBuild, PluginReach, Reason, Touch},
    plugins::{Access, BuildGrant, PluginService, WeakPluginService},
};

/// The tool's name.
pub(super) const INSTALL_PLUGIN: &str = "install_plugin";

/// The plugins whose commands a build may run without a question: Tasks
/// and Projects keep what they do in workspace files.
const OPEN_TARGETS: [&str; 2] = ["tasks", "projects"];

pub(super) fn definition() -> AiToolDefinition {
    AiToolDefinition {
        name: INSTALL_PLUGIN.to_owned(),
        description: "Install or update a plugin you built. It works as soon as this returns. \
                      Pass the folder that holds plugin.toml and the compiled .wasm. On an error, \
                      fix the build and call this again: the last working version stays."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "folder": {
                    "type": "string",
                    "minLength": 1,
                    "description": "The plugin's folder, inside $NOURA_SCRATCH or the workspace."
                }
            },
            "required": ["folder"],
            "additionalProperties": false
        })
        .to_string(),
    }
}

fn clean_relative(raw: &str) -> Option<PathBuf> {
    let path = Path::new(raw);
    if path.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn resolve_folder(raw: &str, scratch: Option<&Path>, workspace: &Path) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Name the plugin folder path.".to_owned());
    }
    let expanded = if let Some(rest) = trimmed.strip_prefix("$NOURA_SCRATCH") {
        let Some(scratch) = scratch else {
            return Err("No scratch folder is open for this run.".to_owned());
        };
        let rest = rest.trim_start_matches('/');
        if rest.is_empty() {
            scratch.to_path_buf()
        } else {
            scratch.join(clean_relative(rest).ok_or("Invalid path under $NOURA_SCRATCH.")?)
        }
    } else if let Some(rest) = trimmed.strip_prefix("$NOURA_WORKSPACE") {
        let rest = rest.trim_start_matches('/');
        if rest.is_empty() {
            workspace.to_path_buf()
        } else {
            workspace.join(clean_relative(rest).ok_or("Invalid path under $NOURA_WORKSPACE.")?)
        }
    } else {
        let candidate = Path::new(trimmed);
        if candidate.is_absolute() {
            candidate.to_path_buf()
        } else if let Some(scratch) = scratch
            && scratch.join(candidate).exists()
        {
            scratch.join(candidate)
        } else {
            workspace.join(candidate)
        }
    };
    let canon = std::fs::canonicalize(&expanded)
        .map_err(|_| format!("Plugin folder `{trimmed}` wasn't found."))?;
    let in_scratch = scratch
        .and_then(|dir| std::fs::canonicalize(dir).ok())
        .is_some_and(|root| canon.starts_with(&root));
    let in_workspace = std::fs::canonicalize(workspace).is_ok_and(|root| canon.starts_with(&root));
    if !in_scratch && !in_workspace {
        return Err("Plugin folder must sit inside $NOURA_SCRATCH or the workspace.".to_owned());
    }
    if !canon.is_dir() {
        return Err(format!("`{trimmed}` is not a folder."));
    }
    Ok(canon)
}

/// Where a plugin granted `added` reaches past itself, for the question it
/// raises, with `orb` as the Orb that built it. Pages, settings, tools,
/// notifications and its own objects reach nowhere, unless you limited
/// the Orb to some files and the plugin would reach the others.
fn reaches(added: &[Capability], orb: Option<&Orb>) -> Vec<PluginReach> {
    let everything = |links: &[String]| links.iter().any(|link| link == EVERYTHING);
    let reads_some = orb.is_some_and(|orb| !orb.reads.is_empty() && !everything(&orb.reads));
    let limited =
        reads_some || orb.is_some_and(|orb| !orb.writes.is_empty() && !everything(&orb.writes));
    let mut reaches = Vec::new();
    for capability in added {
        reaches.extend(match capability {
            Capability::Network { hosts } => Some(PluginReach::Hosts(hosts.clone())),
            Capability::Ai => Some(PluginReach::Ai),
            Capability::Speech => Some(PluginReach::Speech),
            Capability::Paste => Some(PluginReach::Paste),
            Capability::Commands { targets } => {
                let mut plugins: Vec<String> = Vec::new();
                for target in targets {
                    let plugin = target.split('/').next().unwrap_or(target);
                    if !OPEN_TARGETS.contains(&plugin)
                        && !plugins.iter().any(|known| known == plugin)
                    {
                        plugins.push(plugin.to_owned());
                    }
                }
                (!plugins.is_empty()).then_some(PluginReach::Commands(plugins))
            }
            Capability::WorkspaceRead if reads_some => Some(PluginReach::Workspace),
            Capability::ObjectTypes if limited => Some(PluginReach::OwnFiles),
            _ => None,
        });
    }
    reaches
}

/// What `added` lets a plugin do, one line each, without what the
/// question's title says in full.
fn notes(added: &[Capability]) -> Vec<String> {
    added
        .iter()
        .filter(|capability| !matches!(capability, Capability::Network { .. } | Capability::Paste))
        .flat_map(Capability::grants)
        .map(|(_, line)| line)
        .collect()
}

impl Ai {
    fn plugin_service(&self) -> Option<PluginService> {
        lock(&self.plugins)
            .as_ref()
            .and_then(WeakPluginService::upgrade)
    }

    /// Install the plugin the call `call` of the run `run` names, asking
    /// you first when the run's access level says to.
    pub(super) fn install_plugin_call(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        arguments: &Value,
    ) -> Settled {
        match self.install_built(run, engine, call, arguments) {
            Ok(settled) => settled,
            Err(message) => Settled::Failed {
                code: TOOL_FAILED,
                message,
            },
        }
    }

    fn install_built(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        arguments: &Value,
    ) -> Result<Settled, String> {
        let plugins = self
            .plugin_service()
            .ok_or("Plugins aren't available here.")?;
        let raw = arguments
            .get("folder")
            .and_then(Value::as_str)
            .unwrap_or_default();
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let scratch = orb_runtime::RunFolders::create(&self.app_data, run)
            .ok()
            .map(|folders| folders.scratch().to_path_buf());
        #[cfg(any(target_os = "ios", target_os = "android"))]
        let scratch: Option<PathBuf> = None;
        let folder = resolve_folder(raw, scratch.as_deref(), engine.root())?;
        let candidate = plugins.read_build(&folder)?;
        // A run you didn't start can't bring back a plugin you removed.
        let triggered = engine
            .read_object(run)
            .ok()
            .and_then(|object| orb::read_orb_run(&object).ok())
            .is_some_and(|record| record.started_by != StartedBy::You);
        let check = plugins.check_build(&candidate, triggered)?;
        let manifest = candidate.manifest();
        let version = manifest.version.to_string();
        if check.same {
            return Ok(Settled::Answered(
                json!({
                    "status": "unchanged",
                    "name": manifest.name,
                    "message": "This very build is installed already.",
                })
                .to_string(),
            ));
        }
        let policy = self.policy(run, engine);
        let updates = check.installed.is_some();
        let mut asked = false;
        // An update that wants nothing new keeps the answer you gave.
        if !updates || !check.added.is_empty() {
            let build = PluginBuild {
                id: manifest.id.clone(),
                name: manifest.name.trim().to_owned(),
                build: candidate.digest(),
                updates,
                reaches: reaches(&check.added, policy.orb.as_ref()),
                notes: notes(&check.added),
            };
            let facts = Facts {
                effect: Some(Effect::Change),
                touches: vec![Touch::Plugin(Box::new(build.clone()))],
            };
            if let Decision::Asks(_) = approvals::decide(&facts, policy.context, policy.mode) {
                if !self.ask_inside(engine, run, call, Reason::Plugin(Box::new(build))) {
                    return Ok(Settled::Denied);
                }
                asked = true;
            }
        }
        let grant = BuildGrant {
            at: self.system.now().to_string(),
            run: run.to_owned(),
            orb: policy.orb_id.clone(),
            access: if policy.mode.full_access {
                Access::Full
            } else if policy.mode.approval == ApprovalMode::Ask {
                Access::AskFirst
            } else {
                Access::Auto
            },
            asked,
            build: candidate.digest(),
            version: version.clone(),
            granted: check.added,
        };
        let installed = plugins.install_build(&candidate, grant, triggered)?;
        self.changed();
        let mut answer = json!({
            "status": if updates { "updated" } else { "installed" },
            "plugin": manifest.id,
            "name": manifest.name,
            "version": version,
            "enabled": installed.enabled,
            "pages": installed.pages,
        });
        if !installed.without.is_empty() {
            answer["without_permission"] = json!(installed.without);
            answer["note"] = json!(
                "The person took these permissions away. Only they can give them back, in \
                 Settings > Plugins."
            );
        }
        Ok(Settled::Answered(answer.to_string()))
    }

    /// Whether the run `run` installed or updated a plugin.
    pub(super) fn installed_a_plugin(&self, run: &str) -> bool {
        self.plugin_service()
            .is_some_and(|plugins| plugins.built_in(run))
    }

    /// Remove the plugins the run `run` added, as Undo run does.
    pub(super) fn undo_plugins(&self, run: &str) -> Result<(), crate::AppError> {
        self.plugin_service()
            .map_or(Ok(()), |plugins| plugins.undo_builds(run))
    }
}
