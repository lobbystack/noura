//! What an AI tool outside Noura, such as Claude Desktop or Cursor,
//! reaches through MCP: one workspace, with the same search, file rules
//! and plugins as the app. It runs beside the app on this device's app
//! data, so the two share the workspace's index and write lock, and each
//! sees the other's changes as outside edits. The plugins the workspace
//! enables start with this device's approvals, and only those that may
//! offer tools offer them.

use std::{
    path::Path,
    sync::{Arc, Condvar, Mutex, PoisonError},
    time::{Duration, Instant},
};

use crate::{
    AppError, NoSystem, PluginTool, System, Workspace, WorkspaceService,
    plugins::{PluginService, Plugins, SystemClock, SystemLocale},
    preferences::PreferencesStore,
    watch::{Rescans, Snapshot, Watch},
};

/// How long the enabled plugins have to say what they offer once their
/// code loaded. A plugin that hasn't answered by then offers no tools.
const PLUGIN_START_WAIT: Duration = Duration::from_secs(30);

/// A workspace as an AI tool outside Noura uses it. Searches and reads
/// go through [`Workspace`], as the app's do, and so do note changes,
/// which reach disk before they return.
pub struct AgentWorkspace {
    workspace: Arc<Workspace>,
    plugins: Arc<PluginService>,
    /// Set once the plugins finished starting, so their tools are known.
    started: Arc<Started>,
    /// Keeps the index in step with the folder while the app isn't
    /// running.
    _watch: Option<Watch>,
    /// This app data folder's credential profile, opened before any
    /// credential item is read.
    _profile_keys: Arc<local_core::ProfileKeys>,
}

/// Whether the plugins finished starting.
#[derive(Default)]
struct Started {
    done: Mutex<bool>,
    changed: Condvar,
}

impl Started {
    fn finish(&self) {
        *self.done.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.changed.notify_all();
    }

    fn wait(&self) {
        let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        while !*done {
            done = self
                .changed
                .wait(done)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn is_done(&self) -> bool {
        *self.done.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Marks the start finished when dropped, after a panic too, so nobody
/// waits for a start that ended.
struct Finished<'a>(&'a Started);

impl Drop for Finished<'_> {
    fn drop(&mut self) {
        self.0.finish();
    }
}

impl AgentWorkspace {
    /// Open the workspace in `folder`, with per-device state in
    /// `app_data`, and start the plugins it enables that this device
    /// installed and approved. The folder must hold a workspace already,
    /// and the recent list stays as it is. The plugins start on a thread
    /// of their own, so the workspace answers before their code loads;
    /// [`Self::plugin_tools`] and [`Self::call_plugin_tool`] wait for them.
    pub fn open(app_data: impl AsRef<Path>, folder: &Path) -> Result<Self, AppError> {
        Self::open_with_vault(
            app_data,
            folder,
            Arc::new(NoSystem),
            Arc::new(local_core::SystemVault),
        )
    }

    /// [`Self::open`], with `system` for the clock plugins read.
    pub fn open_with(
        app_data: impl AsRef<Path>,
        folder: &Path,
        system: Arc<dyn System>,
    ) -> Result<Self, AppError> {
        let vault = system.credential_vault();
        Self::open_with_vault(app_data, folder, system, vault)
    }

    fn open_with_vault(
        app_data: impl AsRef<Path>,
        folder: &Path,
        system: Arc<dyn System>,
        vault: Arc<dyn local_core::CredentialVault>,
    ) -> Result<Self, AppError> {
        let app_data = app_data.as_ref();
        let profile_keys = match local_core::ProfileKeys::open(app_data, vault.clone()) {
            Ok(keys) => keys,
            Err(error) => {
                tracing::warn!(code = %error.code, "the profile of the app data folder couldn't be opened");
                return Err(AppError::new(
                    "profile_unavailable",
                    "Noura couldn't open this app data folder's profile.",
                ));
            }
        };
        if let Err(error) = profile_keys.ensure_migrated() {
            tracing::warn!(code = %error.code, "the credential migration didn't finish in MCP mode");
        }
        let service = WorkspaceService::with_system(app_data, system.clone());
        let workspace = Arc::new(service.open_existing(folder)?);
        let watch = match Snapshot::of(workspace.engine(), workspace.root()) {
            Ok((snapshot, counts)) => Watch::start(
                workspace.shared_engine(),
                workspace.root().to_owned(),
                snapshot,
                counts,
                Rescans::default(),
                Box::new(|_| true),
            ),
            Err(error) => {
                tracing::warn!(code = %error.code, "the workspace isn't watched for outside edits");
                None
            }
        };
        let mut plugins = Plugins::for_agent(app_data);
        let language = Arc::new(std::sync::RwLock::new(
            PreferencesStore::new(app_data).load().language,
        ));
        plugins.set_clock(Arc::new(SystemClock(system.clone())));
        plugins.set_locale(Arc::new(SystemLocale { system, language }));
        let plugins = Arc::new(PluginService::new(plugins));
        let started = Arc::new(Started::default());
        let start = {
            let (plugins, started, workspace) =
                (plugins.clone(), started.clone(), workspace.clone());
            move || {
                let _finished = Finished(&started);
                start_plugins(&plugins, workspace);
            }
        };
        if let Err(error) = std::thread::Builder::new()
            .name("agent-plugins".into())
            .spawn(start.clone())
        {
            tracing::warn!(%error, "the plugins' thread didn't start");
            start();
        }
        Ok(Self {
            workspace,
            plugins,
            started,
            _watch: watch,
            _profile_keys: profile_keys,
        })
    }

    /// The open workspace, whose search, reads and note changes the tool
    /// uses.
    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    /// The tools of the plugins that started: each plugin the workspace
    /// enabled when it opened, which holds the `tools` capability on this
    /// device. Waits for the plugins to finish starting.
    pub fn plugin_tools(&self) -> Vec<PluginTool> {
        self.started.wait();
        self.plugins.frame().tools().to_vec()
    }

    /// Whether the plugins finished starting, so [`Self::plugin_tools`]
    /// answers at once.
    pub fn plugins_started(&self) -> bool {
        self.started.is_done()
    }

    /// Call the tool `name` of the plugin `plugin_id` with JSON
    /// `arguments`, and wait for its answer. Arguments that don't match
    /// the tool's schema never reach the plugin, and neither does a call
    /// once the plugin was turned off in the workspace or lost the `tools`
    /// capability on this device. A plugin that crashes or runs past its
    /// limits answers with an error, and its next call starts afresh.
    /// Waits for the plugins to finish starting.
    pub fn call_plugin_tool(
        &self,
        plugin_id: &str,
        name: &str,
        arguments: &str,
    ) -> Result<String, AppError> {
        self.started.wait();
        self.plugins.agent_call_tool(plugin_id, name, arguments)
    }
}

/// Start the plugins `workspace` enables, and wait up to
/// [`PLUGIN_START_WAIT`] for them to say what they offer. The service's
/// lock is taken a moment at a time while they answer.
fn start_plugins(plugins: &PluginService, workspace: Arc<Workspace>) {
    plugins.open_workspace(Some(workspace));
    let deadline = Instant::now() + PLUGIN_START_WAIT;
    loop {
        let (frame, _) = plugins.poll(None);
        if !frame.is_working() && !frame.is_checking() {
            return;
        }
        if Instant::now() >= deadline {
            tracing::warn!("a plugin didn't say what it offers in time");
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
