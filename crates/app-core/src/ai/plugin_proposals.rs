//! Review-gated plugin installation proposals (`propose_plugin`): validates a
//! built plugin folder (`plugin.toml` + `.wasm` component) through `plugin-host`
//! without running any plugin code, snapshots it to `<app_data>/plugins/staged/`,
//! and waits for explicit user approval before installing, granting capabilities,
//! enabling, and hot-loading live.

use std::path::{Component, Path, PathBuf};

use jiff::Timestamp;
use local_core::WorkspaceEngine;
use plugin_host::{AiToolDefinition, PluginManifest, ServiceError};
use serde_json::{Value, json};

use super::{Ai, lock, tools::Settled};
use crate::plugins::{CapabilityLine, PluginAction, PluginInstall, PluginSource};

/// Tool name offered to plain Chat for review-gated plugin installation.
pub(super) const PROPOSE_PLUGIN: &str = "propose_plugin";

/// A validated plugin build waiting for user capability approval and install.
#[derive(Debug, Clone)]
pub struct PluginProposal {
    pub id: String,
    pub run_id: String,
    pub chat_id: String,
    pub plugin_id: String,
    pub name: String,
    pub version: String,
    pub folder: String,
    pub capabilities: Vec<CapabilityLine>,
    pub since: Timestamp,
    staged_dir: PathBuf,
    install: PluginInstall,
}

impl PartialEq for PluginProposal {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.plugin_id == other.plugin_id
            && self.version == other.version
            && self.capabilities == other.capabilities
    }
}

impl Eq for PluginProposal {}

pub(super) fn is_plugin_proposal_tool(tool: &str) -> bool {
    tool == PROPOSE_PLUGIN
}

pub(super) fn definition() -> AiToolDefinition {
    AiToolDefinition {
        name: PROPOSE_PLUGIN.to_owned(),
        description: "Validate a built plugin folder (plugin.toml and .wasm) and stage it for \
                      user install approval."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "folder": {
                    "type": "string",
                    "minLength": 1,
                    "description": "Plugin folder path inside $NOURA_SCRATCH or the workspace."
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

fn snapshot_plugin(source: &Path, staged_dir: &Path) -> Result<PluginManifest, String> {
    let manifest_src = source.join("plugin.toml");
    let manifest_text = std::fs::read_to_string(&manifest_src)
        .map_err(|_| "Missing plugin.toml in the plugin folder.".to_owned())?;
    let manifest = PluginManifest::parse(&manifest_text).map_err(|error| format!("{error}"))?;
    let entry_rel = clean_relative(&manifest.entry).ok_or_else(|| {
        "Manifest entry path must be relative inside the plugin folder.".to_owned()
    })?;
    let entry_src = source.join(&entry_rel);
    if !entry_src.is_file() {
        return Err(format!("Missing compiled Wasm file `{}`.", manifest.entry));
    }
    let canon_source =
        std::fs::canonicalize(source).map_err(|_| "Couldn't read the plugin folder.".to_owned())?;
    let canon_entry = std::fs::canonicalize(&entry_src)
        .map_err(|_| format!("Couldn't read `{}`.", manifest.entry))?;
    if !canon_entry.starts_with(&canon_source) {
        return Err("Manifest entry escapes the plugin folder.".to_owned());
    }
    let _ = std::fs::remove_dir_all(staged_dir);
    std::fs::create_dir_all(staged_dir)
        .map_err(|_| "Couldn't create the plugin staging folder.".to_owned())?;
    std::fs::write(staged_dir.join("plugin.toml"), manifest_text.as_bytes())
        .map_err(|_| "Couldn't copy plugin.toml to staging.".to_owned())?;
    let entry_dst = staged_dir.join(&entry_rel);
    if let Some(parent) = entry_dst.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|_| "Couldn't create the staged Wasm directory.".to_owned())?;
    }
    std::fs::copy(&canon_entry, &entry_dst)
        .map_err(|_| "Couldn't copy the compiled Wasm component to staging.".to_owned())?;
    Ok(manifest)
}

impl Ai {
    /// Validate a built plugin folder through `plugin-host` without executing
    /// plugin code, snapshot it to app data, and stage a capability-approval
    /// proposal.
    pub(super) fn propose_plugin_call(
        &self,
        run_id: &str,
        engine: &WorkspaceEngine,
        orb_id: Option<&str>,
        arguments: &Value,
    ) -> Settled {
        if orb_id.is_some() {
            return Settled::Refused {
                code: local_core::PATH_NOT_WRITABLE.to_owned(),
                message: "Only Chat can propose installing plugins.".to_owned(),
                details: json!({ "reason": "orb_cannot_propose_plugin" }),
            };
        }
        let Some(plugins) = lock(&self.plugins)
            .as_ref()
            .and_then(crate::plugins::WeakPluginService::upgrade)
        else {
            return Settled::Failed {
                code: super::tools::TOOL_FAILED,
                message: "The plugin service isn't available.".to_owned(),
            };
        };
        let Some(raw_folder) = arguments
            .get("folder")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
        else {
            return Settled::Failed {
                code: super::tools::TOOL_FAILED,
                message: "Give the plugin folder path.".to_owned(),
            };
        };
        let scratch = {
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            {
                orb_runtime::RunFolders::create(&self.app_data, run_id)
                    .ok()
                    .map(|folders| folders.scratch().to_path_buf())
            }
            #[cfg(any(target_os = "ios", target_os = "android"))]
            {
                let _ = run_id;
                None::<PathBuf>
            }
        };
        let folder = match resolve_folder(raw_folder, scratch.as_deref(), engine.root()) {
            Ok(folder) => folder,
            Err(message) => {
                return Settled::Failed {
                    code: super::tools::TOOL_FAILED,
                    message,
                };
            }
        };
        // Validate manifest + Wasm component ABI via plugin-host first (zero execution).
        let (check, _) = plugins.review(&PluginSource::Folder(folder.clone()));
        if let Some(problem) = check.problem {
            return Settled::Failed {
                code: super::tools::TOOL_FAILED,
                message: problem,
            };
        }
        let id = {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            format!(
                "plugin-proposal_{}_{seq}",
                self.system.now().as_millisecond()
            )
        };
        let staged_dir = self.app_data.join("plugins").join("staged").join(&id);
        let manifest = match snapshot_plugin(&folder, &staged_dir) {
            Ok(manifest) => manifest,
            Err(message) => {
                let _ = std::fs::remove_dir_all(&staged_dir);
                return Settled::Failed {
                    code: super::tools::TOOL_FAILED,
                    message,
                };
            }
        };
        let (install, _) = plugins.review(&PluginSource::Folder(staged_dir.clone()));
        if let Some(problem) = install.problem {
            let _ = std::fs::remove_dir_all(&staged_dir);
            return Settled::Failed {
                code: super::tools::TOOL_FAILED,
                message: problem,
            };
        }
        let chat_id = lock(&self.state)
            .runs
            .get(run_id)
            .map(|run| run.chat.clone())
            .unwrap_or_default();
        let cap_names: Vec<String> = install
            .capabilities
            .iter()
            .map(|line| line.name.clone())
            .collect();
        let proposal = PluginProposal {
            id: id.clone(),
            run_id: run_id.to_owned(),
            chat_id,
            plugin_id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.to_string(),
            folder: raw_folder.to_owned(),
            capabilities: install.capabilities.clone(),
            since: self.system.now(),
            staged_dir,
            install,
        };
        let dropped_dirs: Vec<PathBuf> = {
            let mut state = lock(&self.state);
            let mut old = Vec::new();
            state.plugin_proposals.retain(|existing| {
                if existing.plugin_id == proposal.plugin_id {
                    old.push(existing.staged_dir.clone());
                    false
                } else {
                    true
                }
            });
            state.plugin_proposals.push(proposal);
            old
        };
        for dir in dropped_dirs {
            let _ = std::fs::remove_dir_all(dir);
        }
        self.changed();
        Settled::Answered(
            json!({
                "status": "pending_review",
                "id": id,
                "plugin_id": manifest.id,
                "name": manifest.name,
                "version": manifest.version.to_string(),
                "capabilities": cap_names,
            })
            .to_string(),
        )
    }

    /// Pending plugin install proposals, newest first.
    pub(crate) fn plugin_proposals(&self) -> Vec<PluginProposal> {
        let mut list = lock(&self.state).plugin_proposals.clone();
        list.sort_by_key(|proposal| std::cmp::Reverse(proposal.since));
        list
    }

    /// Approve a staged plugin proposal: install it, record its approved
    /// capabilities, enable it in the open workspace, and hot-load it live.
    pub(crate) fn approve_plugin_proposal(&self, id: &str) -> Result<PluginProposal, ServiceError> {
        let Some(plugins) = lock(&self.plugins)
            .as_ref()
            .and_then(crate::plugins::WeakPluginService::upgrade)
        else {
            return Err(ServiceError::Failed(
                "The plugin service isn't available.".to_owned(),
            ));
        };
        let proposal = {
            let mut state = lock(&self.state);
            let Some(pos) = state.plugin_proposals.iter().position(|item| item.id == id) else {
                return Err(ServiceError::NotFound(id.to_owned()));
            };
            state.plugin_proposals.remove(pos)
        };
        if let Err(error) = plugins.install(&proposal.install) {
            return Err(ServiceError::Failed(error.message));
        }
        if let Err(error) = plugins.act(&proposal.plugin_id, &PluginAction::SetEnabled(true)) {
            return Err(ServiceError::Failed(error.message));
        }
        self.changed();
        Ok(proposal)
    }

    /// Discard a staged plugin proposal without installing or running it.
    pub(crate) fn discard_plugin_proposal(&self, id: &str) -> Result<(), ServiceError> {
        let removed = {
            let mut state = lock(&self.state);
            let Some(pos) = state.plugin_proposals.iter().position(|item| item.id == id) else {
                return Err(ServiceError::NotFound(id.to_owned()));
            };
            state.plugin_proposals.remove(pos)
        };
        let _ = std::fs::remove_dir_all(&removed.staged_dir);
        self.changed();
        Ok(())
    }

    /// Stage a plugin proposal directly from integration tests.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn stage_test_plugin_proposal(&self, folder: &Path) -> Result<String, String> {
        let engine = self.orb_engine().map_err(|error| format!("{error:?}"))?;
        let settled = self.propose_plugin_call(
            "test-run",
            &engine,
            None,
            &json!({ "folder": folder.to_string_lossy() }),
        );
        match settled {
            Settled::Answered(body) => {
                let value: Value = serde_json::from_str(&body).unwrap();
                Ok(value["id"].as_str().unwrap().to_owned())
            }
            Settled::Failed { message, .. } | Settled::Refused { message, .. } => Err(message),
            _ => Err("unexpected state".to_owned()),
        }
    }
}
