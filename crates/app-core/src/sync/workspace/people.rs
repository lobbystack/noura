//! What a workspace's members call themselves (docs/workspace-format/v1.md,
//! Names of members): each account keeps its name in a settings file of its
//! own, which syncs encrypted like any file, so the server never reads it.
//! A name counts only while the last change of its file came from a device
//! of that account, so no member can rename another.

use local_core::SyncedExpect;
use sync_protocol::types::Id;
use workspace_format::{
    parse_plugin_settings, person_name, person_settings_id, plugin_settings_path,
    serialize_plugin_settings,
};

use super::WorkspaceSync;
use crate::sync::SyncError;

const NAME: &str = "name";

impl WorkspaceSync {
    /// What the member `account` calls itself, when it said so.
    pub fn name_of(&self, account: &Id) -> Option<String> {
        let id = person_settings_id(&account.to_hex());
        let rid = self.rid_at(&plugin_settings_path(&id).ok()?)?;
        if self.state.objects.get(&rid)?.author != Some(*account) {
            return None;
        }
        self.name_in(&id)
    }

    /// Your own name, which counts before it synced.
    pub fn your_name(&self) -> Option<String> {
        self.name_in(&person_settings_id(&self.credentials.account.to_hex()))
    }

    fn name_in(&self, id: &str) -> Option<String> {
        let file = self.engine.read_plugin_settings(id).ok()??;
        let settings = parse_plugin_settings(&file.bytes).ok()?;
        person_name(settings.get(NAME)?.as_str()?)
    }

    /// Tells the workspace's members your name, or takes it back when
    /// `name` holds none. The next round sends it.
    pub fn set_your_name(&mut self, name: &str) -> Result<(), SyncError> {
        let name = person_name(name);
        if name == self.your_name() {
            return Ok(());
        }
        let core = |error| super::core(error);
        let id = person_settings_id(&self.credentials.account.to_hex());
        let file = self.engine.read_plugin_settings(&id).map_err(core)?;
        let mut settings = file
            .as_ref()
            .and_then(|file| parse_plugin_settings(&file.bytes).ok())
            .unwrap_or_default();
        match name {
            Some(name) => settings.insert(NAME.to_owned(), name.into()),
            None => settings.remove(NAME),
        };
        let bytes = serialize_plugin_settings(&settings)
            .map_err(|error| SyncError::Invalid(error.to_string()))?;
        let expected = file.map_or(SyncedExpect::Absent, |file| {
            SyncedExpect::Revision(file.revision)
        });
        self.engine
            .write_plugin_settings(&id, &bytes, &expected)
            .map_err(core)?;
        Ok(())
    }
}
