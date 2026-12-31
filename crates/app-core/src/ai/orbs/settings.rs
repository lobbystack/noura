//! The default Orb's provider, model, effort and approval mode. The
//! default Orb has no file, and provider IDs belong to each device, so
//! this device keeps them in its app data beside the providers.
//!
//! The approval mode used to live in `ai/chats.json` as Settings > AI's
//! "Ask before the AI changes your workspace". The first launch that
//! finds that file moves its choice here and removes it.

use std::path::Path;

use serde::{Deserialize, Serialize};
use workspace_format::orb::Effort;

use crate::store::JsonStore;

/// Where the default Orb's settings live in the app data.
const FILE: &str = "ai/default-orb.json";

/// What the default Orb asks with.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DefaultOrb {
    /// A provider ID on this device, or none for your first provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) provider: Option<String>,
    /// A model in place of the provider's own, or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) model: Option<String>,
    /// How hard that model reasons, as an Orb's file names it, or none
    /// for the model's own default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    effort: Option<String>,
    /// `ask` when it asks before each change it could undo, or none for
    /// `auto`, as every Orb starts (ADR 0009).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approval: Option<String>,
    /// Whether plain chats run commands without the sandbox and skip most
    /// approval prompts. Off by default.
    #[serde(default)]
    full_access: bool,
    /// Whether plain chats offer browser tools. Off by default so plain
    /// runs stay small.
    #[serde(default)]
    browser: bool,
}

impl DefaultOrb {
    pub(crate) fn effort(&self) -> Option<Effort> {
        self.effort.as_deref().and_then(Effort::parse)
    }

    pub(crate) fn set_effort(&mut self, effort: Option<Effort>) {
        self.effort = effort.map(|effort| effort.as_str().to_owned());
    }

    /// Whether it asks before each change it could undo.
    pub(crate) fn asks_before_changes(&self) -> bool {
        self.approval.as_deref() == Some("ask")
    }

    pub(crate) fn set_asks_before_changes(&mut self, on: bool) {
        self.approval = on.then(|| "ask".to_owned());
    }

    /// Whether plain chats have Full access on this device.
    pub(crate) fn full_access(&self) -> bool {
        self.full_access
    }

    pub(crate) fn set_full_access(&mut self, on: bool) {
        self.full_access = on;
    }

    /// Whether plain chats offer browser tools on this device.
    pub(crate) fn browser(&self) -> bool {
        self.browser
    }

    pub(crate) fn set_browser(&mut self, on: bool) {
        self.browser = on;
    }
}

/// Where Settings > AI kept whether plain chats ask before changes.
const OLD_ASKING_FILE: &str = "ai/chats.json";

#[derive(Deserialize)]
struct OldAsking {
    #[serde(default)]
    ask_before_changes: bool,
}

/// The default Orb's settings and the file that holds them.
pub(crate) struct Settings {
    store: JsonStore<DefaultOrb>,
    current: DefaultOrb,
}

impl Settings {
    /// The settings `app_data` holds, or none chosen when it holds none or
    /// they can't be read.
    pub(crate) fn load(app_data: &Path) -> Self {
        let store = JsonStore::new(app_data.join(FILE), "the default Orb's settings");
        let mut settings = Self {
            current: store.load(),
            store,
        };
        settings.move_old_asking(&app_data.join(OLD_ASKING_FILE));
        settings
    }

    /// Take the choice Settings > AI kept at `old`, if it's there, and
    /// remove that file once the choice is saved here.
    fn move_old_asking(&mut self, old: &Path) {
        let Ok(bytes) = std::fs::read(old) else {
            return;
        };
        let asked = serde_json::from_slice::<OldAsking>(&bytes)
            .map(|old| old.ask_before_changes)
            .unwrap_or(false);
        if asked && !self.current.asks_before_changes() {
            let mut next = self.current.clone();
            next.set_asks_before_changes(true);
            if let Err(error) = self.save(next) {
                tracing::warn!(%error, "the default Orb's approval mode wasn't moved");
                return;
            }
        }
        if let Err(error) = std::fs::remove_file(old) {
            tracing::warn!(%error, "the old AI chats setting stayed");
        }
    }

    pub(crate) fn current(&self) -> &DefaultOrb {
        &self.current
    }

    /// Keep `next`, once its bytes are on disk.
    pub(crate) fn save(&mut self, next: DefaultOrb) -> std::io::Result<()> {
        self.store.save(&next)?;
        self.current = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_reopen_as_they_were_saved() {
        let app_data = tempfile::tempdir().unwrap();
        let mut settings = Settings::load(app_data.path());
        assert_eq!(settings.current(), &DefaultOrb::default());
        let mut next = DefaultOrb {
            provider: Some("claude".into()),
            model: Some("claude-opus-5-5".into()),
            ..DefaultOrb::default()
        };
        next.set_effort(Some(Effort::High));
        next.set_browser(true);
        settings.save(next.clone()).unwrap();
        let reopened = Settings::load(app_data.path());
        assert_eq!(reopened.current(), &next);
        assert_eq!(reopened.current().effort(), Some(Effort::High));
        assert!(!reopened.current().asks_before_changes());
        assert!(reopened.current().browser());
    }

    #[test]
    fn the_old_ask_switch_moves_here_once() {
        let app_data = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(app_data.path().join("ai")).unwrap();
        let old = app_data.path().join(OLD_ASKING_FILE);
        std::fs::write(&old, br#"{"ask_before_changes":true}"#).unwrap();

        let settings = Settings::load(app_data.path());
        assert!(settings.current().asks_before_changes());
        assert!(!old.exists());

        // Turned off later, it stays off across launches.
        let mut settings = settings;
        let mut next = settings.current().clone();
        next.set_asks_before_changes(false);
        settings.save(next).unwrap();
        assert!(
            !Settings::load(app_data.path())
                .current()
                .asks_before_changes()
        );
    }

    #[test]
    fn an_old_switch_left_off_moves_nothing() {
        let app_data = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(app_data.path().join("ai")).unwrap();
        let old = app_data.path().join(OLD_ASKING_FILE);
        std::fs::write(&old, b"not json").unwrap();
        assert!(
            !Settings::load(app_data.path())
                .current()
                .asks_before_changes()
        );
        assert!(!old.exists());
    }
}
