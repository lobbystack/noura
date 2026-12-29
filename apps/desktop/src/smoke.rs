//! What a `--smoke` run opens: a workspace and app data of its own in the
//! temporary folder, which go when the run ends. It never opens this
//! account's workspaces, settings or search indexes.

use std::path::PathBuf;

use app_core::WorkspaceService;

pub struct Profile(tempfile::TempDir);

impl Profile {
    /// A new profile, whose last workspace is a new one beside it.
    pub fn new() -> Result<Self, String> {
        let folder = tempfile::Builder::new()
            .prefix("noura-smoke-")
            .tempdir()
            .map_err(|error| error.to_string())?;
        let profile = Self(folder);
        WorkspaceService::new(profile.app_data())
            .create(&profile.0.path().join("Workspace"))
            .map_err(|error| error.message)?;
        Ok(profile)
    }

    pub fn app_data(&self) -> PathBuf {
        self.0.path().join("app-data")
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn a_smoke_run_opens_a_workspace_of_its_own_and_leaves_nothing() {
        let profile = Profile::new().unwrap();
        // Tests can't get this account's folder, so this fails if a smoke
        // run asks for it.
        let app_data = crate::app_data(Some(&profile)).unwrap();
        let folder = profile.0.path().canonicalize().unwrap();
        let mut app = app_core::App::launch(&app_data);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.workspace().is_none() || app.is_busy() {
            app.poll();
            assert!(Instant::now() < deadline, "no workspace opened");
            std::thread::sleep(Duration::from_millis(10));
        }
        let root = PathBuf::from(app.workspace().unwrap().root());
        assert!(root.canonicalize().unwrap().starts_with(&folder));
        app.close_window();
        drop(app);
        drop(profile);
        assert!(!folder.exists());
    }
}
