//! Agent Skills from `.agents/skills` (ADR 0009): the Skills list and
//! which skills reach a run's prompt.
//!
//! Each folder in `.agents/skills` holding a valid `SKILL.md` is a skill.
//! A skill starts off. You turn it on in Settings > Orbs, and the kernel
//! keeps that in the workspace's settings, `.noura/settings/noura.yaml`,
//! with the hash its files had then. A skill whose files change, here, on
//! another device or by another member, turns off and the list marks it
//! Changed until you turn it on again, so no run uses a skill nobody
//! reviewed. Sync carries the skills' folders (v1.md, Skills). Each skill on
//! adds one line to the skills section of a run's prompt, and the model
//! reads its files with `noura__read` when it uses it. Skill scripts don't
//! run in phase 1.

use local_core::{CoreError, SyncedExpect, WorkspaceEngine};
use serde_json::{Map, Value};
use workspace_format::skill::{
    self, KERNEL_SETTINGS_ID, SKILL_FILE, SKILLS_FOLDER, SkillState, parse_skill, skill_hash,
};

use super::prompt::SkillLine;

/// One skill in the Skills list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillRow {
    /// Its folder's name, which a valid skill's `name` matches.
    pub name: String,
    /// What it does, from its `SKILL.md`, when the file is valid.
    pub description: Option<String>,
    /// Why it isn't a skill, such as `description: invalid`, when it
    /// isn't. Such a skill never reaches a prompt.
    pub problem: Option<String>,
    /// Its `SKILL.md`, as a workspace path.
    pub path: String,
    /// The BLAKE3 hash over its files, when Noura could read them.
    pub hash: Option<String>,
    /// The hash's first eight hex digits, as `a41f 09c2`.
    pub short_hash: Option<String>,
    /// It's on: you turned it on, and its files still have the hash they
    /// had then.
    pub on: bool,
    /// You turned it on and its files changed since, so it's off until you
    /// turn it on again.
    pub changed: bool,
}

/// The kernel's settings in the workspace, and the revision they were
/// read at, or none when the file doesn't exist.
pub(crate) fn read_settings(
    engine: &WorkspaceEngine,
) -> Result<(Map<String, Value>, SyncedExpect), CoreError> {
    match engine.read_plugin_settings(KERNEL_SETTINGS_ID)? {
        Some(file) => {
            let settings = workspace_format::parse_plugin_settings(&file.bytes).map_err(|_| {
                CoreError::validation(
                    "settings_invalid",
                    "Noura can't read its settings in .noura/settings/noura.yaml",
                    "skills",
                )
            })?;
            Ok((settings, SyncedExpect::Revision(file.revision)))
        }
        None => Ok((Map::new(), SyncedExpect::Absent)),
    }
}

/// The skills in the workspace, by name.
pub(crate) fn rows(engine: &WorkspaceEngine) -> Result<Vec<SkillRow>, CoreError> {
    let states = match read_settings(engine) {
        Ok((settings, _)) => skill::skill_states(&settings),
        Err(error) => {
            // Every skill reads as off until the file is fixed.
            tracing::warn!(code = %error.code, "the skills list can't be read");
            Default::default()
        }
    };
    let mut rows = Vec::new();
    for name in engine.list_skill_folders()? {
        let path = format!("{SKILLS_FOLDER}/{name}/{SKILL_FILE}");
        let state = states.get(&name).cloned().unwrap_or(SkillState {
            on: false,
            hash: None,
        });
        let mut row = SkillRow {
            name: name.clone(),
            description: None,
            problem: None,
            path,
            hash: None,
            short_hash: None,
            on: false,
            changed: false,
        };
        match engine.read_skill_files(&name) {
            Err(error) => {
                tracing::info!(code = %error.code, "a skill's files can't be read");
                row.problem = Some(match error.code.as_str() {
                    "skill_name_invalid" => "name: invalid".to_owned(),
                    "symlink_escape" => "files: symlink".to_owned(),
                    "skill_too_large" => "files: too_large".to_owned(),
                    _ => "files: unreadable".to_owned(),
                });
            }
            Ok(files) => {
                let hash = skill_hash(
                    files
                        .iter()
                        .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
                );
                row.short_hash = Some(skill::short_hash(&hash));
                let same = state.hash.as_deref() == Some(hash.as_str());
                row.on = state.on && same;
                row.changed = state.on && !same;
                row.hash = Some(hash);
                let file = files
                    .iter()
                    .find(|(path, _)| path == SKILL_FILE)
                    .map(|(_, bytes)| bytes.as_slice());
                match file.map(|bytes| parse_skill(&name, bytes)) {
                    Some(Ok(meta)) => row.description = Some(meta.description),
                    Some(Err(problem)) => row.problem = Some(problem.to_string()),
                    None => row.problem = Some("frontmatter: missing".to_owned()),
                }
            }
        }
        rows.push(row);
    }
    Ok(rows)
}

/// The skills a run's prompt lists: the valid ones you turned on, by
/// name.
pub(crate) fn turned_on(engine: &WorkspaceEngine) -> Vec<SkillLine> {
    match rows(engine) {
        Ok(rows) => rows
            .into_iter()
            .filter(|row| row.on && row.problem.is_none())
            .filter_map(|row| {
                Some(SkillLine {
                    description: row.description?,
                    name: row.name,
                    path: row.path,
                })
            })
            .collect(),
        Err(error) => {
            tracing::warn!(code = %error.code, "the skills can't be listed, so runs go without them");
            Vec::new()
        }
    }
}

/// Turn the skill `name` on or off. Turning it on records its files' hash
/// as they are now, which clears Changed. Only a valid skill turns on.
/// The write fails with `revision_conflict` when the settings changed
/// since Noura read them, as after a change from sync.
pub(crate) fn set_on(engine: &WorkspaceEngine, name: &str, on: bool) -> Result<(), CoreError> {
    let row = rows(engine)?
        .into_iter()
        .find(|row| row.name == name)
        .ok_or_else(|| {
            CoreError::validation("skill_not_found", "No skill has that name", "skills")
        })?;
    if on && row.problem.is_some() {
        return Err(CoreError::validation(
            "skill_invalid",
            "Fix the skill's SKILL.md before you turn it on",
            "skills",
        ));
    }
    let (settings, expected) = read_settings(engine)?;
    let state = SkillState {
        on,
        hash: if on { row.hash } else { None },
    };
    let written = skill::with_skill_state(&settings, name, &state);
    let bytes = workspace_format::serialize_plugin_settings(&written).map_err(|_| {
        CoreError::validation(
            "settings_invalid",
            "The skills list can't be written",
            "skills",
        )
    })?;
    engine.write_plugin_settings(KERNEL_SETTINGS_ID, &bytes, &expected)?;
    Ok(())
}

/// A boolean setting of the kernel's workspace settings, such as
/// `suggestions`, with `default` when the file or key is missing or isn't
/// a boolean. A file that can't be read yields `default`.
pub(crate) fn workspace_switch(engine: &WorkspaceEngine, key: &str, default: bool) -> bool {
    read_settings(engine)
        .ok()
        .and_then(|(settings, _)| settings.get(key).and_then(Value::as_bool))
        .unwrap_or(default)
}

/// Set the kernel's workspace setting `key` to `value`. Fails with
/// `revision_conflict` when the settings file changed since it was read.
pub(crate) fn set_workspace_setting(
    engine: &WorkspaceEngine,
    key: &str,
    value: Value,
) -> Result<(), CoreError> {
    let (mut settings, expected) = read_settings(engine)?;
    settings.insert(key.to_owned(), value);
    let bytes = workspace_format::serialize_plugin_settings(&settings).map_err(|_| {
        CoreError::validation("settings_invalid", "Noura's settings can't be written", key)
    })?;
    engine
        .write_plugin_settings(KERNEL_SETTINGS_ID, &bytes, &expected)
        .map(|_| ())
}

/// Whether `path` is a file of one of the skills in `on`, by name, which
/// `noura__read` may read though it sits in a dot folder.
pub(crate) fn skill_of(path: &str, on: &[String]) -> bool {
    let Some(rest) = path.strip_prefix(&format!("{SKILLS_FOLDER}/")) else {
        return false;
    };
    let Some((name, file)) = rest.split_once('/') else {
        return false;
    };
    !file.is_empty() && on.iter().any(|known| known == name)
}

/// A lightweight metadata hash of `.agents/skills` under `root` so the UI
/// can detect external skill edits without reading or hashing file contents.
pub(crate) fn stamp(root: &std::path::Path) -> u64 {
    use std::hash::{Hash, Hasher};

    let skills_root = root.join(SKILLS_FOLDER);
    if !std::fs::symlink_metadata(&skills_root).is_ok_and(|meta| meta.is_dir()) {
        return 0;
    }
    let mut entries: Vec<(String, bool, u64, u128)> = Vec::new();
    collect_stamp_entries(&skills_root, "", &mut entries);
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    entries.hash(&mut hasher);
    hasher.finish()
}

fn collect_stamp_entries(
    dir: &std::path::Path,
    prefix: &str,
    out: &mut Vec<(String, bool, u64, u128)>,
) {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let relative = if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}/{name}")
        };
        let is_dir = meta.is_dir();
        let modified_nanos = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_nanos());
        out.push((relative.clone(), is_dir, meta.len(), modified_nanos));
        if is_dir {
            collect_stamp_entries(&path, &relative, out);
        }
    }
}
