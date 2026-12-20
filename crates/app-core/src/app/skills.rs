//! The Skills list in Settings > Orbs: the skills in `.agents/skills`,
//! each with its on or off switch, which the kernel keeps in the
//! workspace's settings. No plugin draws or writes it.

use super::{App, Change};
use crate::{AppError, SkillRow};

impl App {
    /// The open workspace's skills, by name. None without a workspace.
    pub fn skills(&self) -> Vec<SkillRow> {
        let Some(workspace) = self.workspace() else {
            return Vec::new();
        };
        crate::ai::skills::rows(workspace.engine()).unwrap_or_else(|error| {
            tracing::warn!(code = %error.code, "the skills can't be listed");
            Vec::new()
        })
    }

    /// A lightweight metadata stamp of `.agents/skills` for cache invalidation.
    pub fn skills_stamp(&self) -> u64 {
        self.workspace().map_or(0, |ws| {
            crate::ai::skills::stamp(std::path::Path::new(ws.root()))
        })
    }

    /// Turn the skill `name` on or off for the workspace's runs. Turning
    /// it on takes its files as they are now. A run that already started
    /// keeps the skills it started with.
    pub fn set_skill_on(&mut self, name: &str, on: bool) -> Result<(), AppError> {
        let workspace = self
            .workspace()
            .ok_or_else(|| AppError::new("no_workspace", "Open a workspace first."))?;
        let changed = crate::ai::skills::set_on(workspace.engine(), name, on).map_err(|error| {
            tracing::warn!(code = %error.code, "a skill kept its switch");
            match error.code.as_str() {
                "skill_invalid" => AppError::new(
                    "skill_invalid",
                    "Fix the skill's SKILL.md, then turn it on.",
                ),
                "revision_conflict" => AppError::new(
                    "settings_changed",
                    "The skills list changed on another device. Try again.",
                ),
                _ => AppError::new("skill_not_saved", "Noura couldn't save the skills list."),
            }
        });
        self.listeners.emit(Change::Settings);
        changed
    }

    /// Open the skill `name`'s `SKILL.md` in this computer's app for
    /// Markdown files.
    pub fn open_skill(&mut self, name: &str) -> Result<(), AppError> {
        let Some(row) = self.skills().into_iter().find(|row| row.name == name) else {
            return Err(AppError::new(
                "skill_not_found",
                "That skill isn't there anymore.",
            ));
        };
        let workspace = self
            .workspace()
            .ok_or_else(|| AppError::new("no_workspace", "Open a workspace first."))?;
        let path = std::path::Path::new(workspace.root()).join(&row.path);
        self.system.open_file(&path).map_err(|error| {
            tracing::warn!(%error, "the default app didn't open a skill");
            AppError::new("open_failed", "No app on this computer opens this file.")
        })
    }
}
