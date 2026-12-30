//! Loads and compiles plugins on threads of their own, so no window waits
//! for one. Turning a plugin on loads its installed build, and an install
//! or an update compiles the new build and writes it to a work folder.
//! What is left for [`Plugins::poll`], under the service's lock, is to
//! rename that folder into place and swap the running plugin.
//!
//! A plugin has at most one load and one build on its way. Each has a
//! number, and a result whose number is no longer the plugin's current one
//! is dropped: the plugin was turned off, removed or replaced since. A
//! dropped build removes its work folder, and until a result is taken the
//! version that runs keeps running.

use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        Arc, Mutex, PoisonError, Weak,
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    time::{Duration, Instant},
};

use plugin_host::{Candidate, Capability, InstallError, LoadedPlugin, PluginHost, Staged};

use super::{Offer, Plugins, Record, from_install};
use crate::AppError;

/// How long a load runs before its plugin's row shows progress. Compiled
/// code loads well within it, so only a plugin that compiles shows any.
const SHOWN_AFTER: Duration = Duration::from_millis(150);

/// Serialize shipped plugin compilations on mobile so preparing several
/// bundled plugins on first launch or update doesn't starve active Pulley
/// plugin workers.
const SERIALIZE_SHIPPED_BUILDS: bool = cfg!(any(target_os = "ios", target_os = "android"));

/// Work on a plugin that runs on its own thread.
struct Underway {
    /// Which load or build this is.
    number: u64,
    since: Instant,
    /// The plugin should start once this build is in place, or without it
    /// when it fails.
    start_after: bool,
    /// It installs a plugin that comes with Noura.
    shipped: bool,
}

struct Loaded {
    id: String,
    number: u64,
    result: Result<LoadedPlugin, InstallError>,
}

struct Built {
    id: String,
    number: u64,
    purpose: Purpose,
    result: Result<Ready, InstallError>,
}

/// A build a thread finished.
struct Ready {
    digest: String,
    /// None when this very build is installed already.
    staged: Option<Staged>,
}

/// What a build is for.
enum Purpose {
    /// You approved it in the install dialog.
    Install {
        folder: Option<String>,
        release: Option<String>,
        /// Gone once you closed the dialog.
        dialog: Weak<()>,
        answer: Sender<Result<(), AppError>>,
    },
    /// It comes inside the app, in this folder.
    Shipped { folder: String },
    /// It replaces the installed build, with `added` approved.
    Update {
        added: Vec<Capability>,
        release: Option<String>,
        /// You approved the offer, which waits until the build is in.
        offered: bool,
    },
}

/// An install you approved, until it is in place. Dropping it gives the
/// install up.
pub(crate) struct InstallWait {
    answer: Receiver<Result<(), AppError>>,
    _dialog: Arc<()>,
}

impl InstallWait {
    /// How the install ended, once it did.
    pub(crate) fn ended(&self) -> Option<Result<(), AppError>> {
        match self.answer.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(AppError::new(
                "plugin_install_stopped",
                "The install stopped before it finished. Try again.",
            ))),
        }
    }
}

/// The service's loads and builds.
pub(super) struct Preparing {
    started: u64,
    loads: BTreeMap<String, Underway>,
    builds: BTreeMap<String, Underway>,
    loaded: (Sender<Loaded>, Receiver<Loaded>),
    built: (Sender<Built>, Receiver<Built>),
    shipped_turn: Arc<Mutex<()>>,
    #[cfg(feature = "test-hooks")]
    pub(super) gate: Arc<Gate>,
}

/// Holds finished loads and builds back, for a test to change something
/// before their results arrive.
#[cfg(feature = "test-hooks")]
#[derive(Default)]
pub(super) struct Gate {
    closed: std::sync::Mutex<bool>,
    opened: std::sync::Condvar,
}

/// Holds plugins that finished loading, compiling or installing back
/// until it drops.
#[cfg(feature = "test-hooks")]
pub struct HeldPlugins(Arc<Gate>);

#[cfg(feature = "test-hooks")]
impl Drop for HeldPlugins {
    fn drop(&mut self) {
        *super::service::lock(&self.0.closed) = false;
        self.0.opened.notify_all();
    }
}

#[cfg(feature = "test-hooks")]
impl Gate {
    pub(super) fn hold(self: &Arc<Self>) -> HeldPlugins {
        *super::service::lock(&self.closed) = true;
        HeldPlugins(self.clone())
    }

    fn pass(&self) {
        let closed = super::service::lock(&self.closed);
        drop(self.opened.wait_while(closed, |closed| *closed));
    }
}

impl Default for Preparing {
    fn default() -> Self {
        Self {
            started: 0,
            loads: BTreeMap::new(),
            builds: BTreeMap::new(),
            loaded: channel(),
            built: channel(),
            shipped_turn: Arc::new(Mutex::new(())),
            #[cfg(feature = "test-hooks")]
            gate: Arc::default(),
        }
    }
}

impl Preparing {
    pub(super) fn is_running(&self) -> bool {
        !self.loads.is_empty() || !self.builds.is_empty()
    }

    /// Whether the plugin's row shows progress.
    pub(super) fn shows(&self, id: &str) -> bool {
        self.builds.contains_key(id)
            || self
                .loads
                .get(id)
                .is_some_and(|load| load.since.elapsed() >= SHOWN_AFTER)
    }

    /// The plugins that come with Noura and are installing.
    pub(super) fn shipped(&self) -> impl Iterator<Item = &str> {
        self.builds
            .iter()
            .filter(|(_, build)| build.shipped)
            .map(|(id, _)| id.as_str())
    }

    /// Whether a build of the plugin `id` is on its way.
    pub(super) fn builds(&self, id: &str) -> bool {
        self.builds.contains_key(id)
    }

    /// Drop the load of the plugin `id` that is on its way, as when it
    /// stops or another build runs in its place.
    pub(super) fn forget_load(&mut self, id: &str) {
        self.loads.remove(id);
        if let Some(build) = self.builds.get_mut(id) {
            build.start_after = false;
        }
    }

    /// Drop every load, as when another workspace opens.
    pub(super) fn forget_loads(&mut self) {
        self.loads.clear();
        for build in self.builds.values_mut() {
            build.start_after = false;
        }
    }

    /// Drop everything on its way for the plugin `id`, as when you remove
    /// it.
    pub(super) fn forget(&mut self, id: &str) {
        self.loads.remove(id);
        self.builds.remove(id);
    }

    fn underway(&mut self) -> Underway {
        self.started += 1;
        Underway {
            number: self.started,
            since: Instant::now(),
            start_after: false,
            shipped: false,
        }
    }
}

impl Plugins {
    /// Run `work` on a thread of its own, send what it makes to `sender`
    /// and wake the windows. Returns whether the thread started.
    pub(super) fn in_background<T: Send + 'static>(
        &self,
        name: &str,
        sender: Sender<T>,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> bool {
        let wake = self.wake.clone();
        #[cfg(feature = "test-hooks")]
        let gate = self.preparing.gate.clone();
        std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let made = work();
                #[cfg(feature = "test-hooks")]
                gate.pass();
                if sender.send(made).is_ok()
                    && let Some(wake) = wake
                {
                    wake();
                }
            })
            .inspect_err(|error| tracing::warn!(%error, "a plugin's thread didn't start"))
            .is_ok()
    }

    /// Load the installed plugin `id` and start it once its code is ready.
    /// What runs under its ID until then keeps running, and stays when the
    /// load fails. While a build of it is on its way, the plugin starts
    /// after that build instead.
    pub(super) fn start(&mut self, id: &str) {
        self.problems.remove(id);
        if !self.records.plugins.contains_key(id) || self.workspace.is_none() {
            self.stop(id);
            return;
        }
        if let Some(build) = self.preparing.builds.get_mut(id) {
            build.start_after = true;
            return;
        }
        let host = match self.host() {
            Ok(host) => host,
            Err(error) => {
                self.problems.insert(id.to_owned(), error.message);
                self.changed();
                return;
            }
        };
        let load = self.preparing.underway();
        let number = load.number;
        let plugin = id.to_owned();
        let sender = self.preparing.loaded.0.clone();
        if self.in_background("plugin-load", sender, move || Loaded {
            result: host.load(&plugin),
            id: plugin,
            number,
        }) {
            self.preparing.loads.insert(id.to_owned(), load);
        } else {
            self.problems
                .insert(id.to_owned(), "It failed to start.".to_owned());
        }
        self.changed();
    }

    /// Make a build of the plugin `id` ready with `work`, for `purpose`. A
    /// build of it that was on its way is dropped.
    fn build(
        &mut self,
        id: &str,
        purpose: Purpose,
        work: impl FnOnce() -> Result<Ready, InstallError> + Send + 'static,
    ) -> Result<(), AppError> {
        let before = self.preparing.builds.remove(id);
        let build = Underway {
            start_after: before.is_some_and(|before| before.start_after),
            shipped: matches!(purpose, Purpose::Shipped { .. }),
            ..self.preparing.underway()
        };
        let number = build.number;
        let plugin = id.to_owned();
        let sender = self.preparing.built.0.clone();
        if !self.in_background("plugin-build", sender, move || Built {
            result: work(),
            id: plugin,
            number,
            purpose,
        }) {
            if build.start_after {
                self.start(id);
            }
            return Err(AppError::new(
                "plugin_install_stopped",
                "Noura couldn't start the install.",
            ));
        }
        self.preparing.builds.insert(id.to_owned(), build);
        self.changed();
        Ok(())
    }

    /// Install `candidate`, which you approved in the dialog, from the
    /// folder or the release it came from.
    pub(super) fn build_install(
        &mut self,
        candidate: Candidate,
        folder: Option<String>,
        release: Option<String>,
    ) -> Result<InstallWait, AppError> {
        let host = self.host()?;
        let id = candidate.manifest().id.clone();
        if self.preparing.builds(&id) || self.installing.contains(&id) {
            return Err(AppError::new(
                "plugin_installing",
                "Noura is installing this plugin already. Try again once it's done.",
            ));
        }
        let (sender, answer) = channel();
        let dialog = Arc::new(());
        let purpose = Purpose::Install {
            folder,
            release,
            dialog: Arc::downgrade(&dialog),
            answer: sender,
        };
        self.build(&id, purpose, move || stage(&host, &candidate))?;
        Ok(InstallWait {
            answer,
            _dialog: dialog,
        })
    }

    /// Put `candidate` in place of the installed build of the plugin `id`,
    /// with `added` approved. `offer` says that you approved a build that
    /// waited for you, and the release it came from.
    pub(super) fn build_update(
        &mut self,
        id: &str,
        candidate: Candidate,
        added: Vec<Capability>,
        offer: Option<Option<String>>,
    ) -> Result<(), AppError> {
        // The copy inside the app wins over the folder it replaces.
        if self
            .preparing
            .builds
            .get(id)
            .is_some_and(|build| build.shipped)
        {
            return Ok(());
        }
        let host = self.host()?;
        let purpose = Purpose::Update {
            added,
            offered: offer.is_some(),
            release: offer.flatten(),
        };
        self.build(id, purpose, move || stage(&host, &candidate))
    }

    /// Install the plugin `id` from `folder`, inside the app, or make it
    /// replace the installed build when it differs.
    pub(super) fn build_shipped(&mut self, id: &str, folder: &Path) -> Result<(), AppError> {
        let path = folder.to_str().ok_or_else(AppError::unsupported_path)?;
        let host = self.host()?;
        let updates = self.records.plugins.contains_key(id);
        let purpose = Purpose::Shipped {
            folder: path.to_owned(),
        };
        let (plugin, folder) = (id.to_owned(), folder.to_owned());
        let turn = SERIALIZE_SHIPPED_BUILDS.then(|| self.preparing.shipped_turn.clone());
        self.build(id, purpose, move || {
            if updates {
                let digest = host.folder_digest(&folder)?;
                let installed = host.installed(&plugin).map(|(_, digest)| digest);
                if installed.is_ok_and(|installed| installed == digest) {
                    return Ok(Ready {
                        digest,
                        staged: None,
                    });
                }
            }
            let _turn = turn
                .as_ref()
                .map(|turn| turn.lock().unwrap_or_else(PoisonError::into_inner));
            stage(&host, &host.inspect_update(&plugin, &folder)?)
        })
    }

    /// Start the plugins whose code is loaded, and put the finished builds
    /// in place.
    pub(super) fn poll_prepared(&mut self) {
        while let Ok(loaded) = self.preparing.loaded.1.try_recv() {
            if !is_current(&self.preparing.loads, &loaded.id, loaded.number) {
                continue;
            }
            self.preparing.loads.remove(&loaded.id);
            self.changed();
            if !self.is_enabled(&loaded.id) {
                continue;
            }
            match loaded.result {
                Ok(plugin) => self.run(&loaded.id, plugin),
                Err(error) => {
                    self.problems
                        .insert(loaded.id, from_install(&error).message);
                }
            }
        }
        while let Ok(built) = self.preparing.built.1.try_recv() {
            if !is_current(&self.preparing.builds, &built.id, built.number) {
                continue;
            }
            let build = self.preparing.builds.remove(&built.id);
            let start_after = build.is_some_and(|build| build.start_after);
            let generation = self.generation(&built.id);
            self.take_built(&built.id, built.purpose, built.result);
            if start_after
                && self.generation(&built.id) == generation
                && self.is_enabled(&built.id)
                && self.records.plugins.contains_key(&built.id)
            {
                self.start(&built.id);
            }
            self.changed();
        }
    }

    fn take_built(&mut self, id: &str, purpose: Purpose, result: Result<Ready, InstallError>) {
        match purpose {
            Purpose::Install {
                folder,
                release,
                dialog,
                answer,
            } => {
                if dialog.strong_count() == 0 {
                    return;
                }
                let installed = staged(result).and_then(|staged| {
                    let record = Record {
                        folder,
                        release,
                        ..Record::default()
                    };
                    self.install_staged(staged, record)
                });
                let _ = answer.send(installed);
            }
            Purpose::Shipped { folder } => {
                let taken = result
                    .map_err(|error| from_install(&error))
                    .and_then(|ready| self.take_shipped(id, folder, ready));
                if let Err(error) = taken {
                    tracing::warn!(code = %error.code, "a plugin shipping with Noura didn't install");
                    self.problems.insert(id.to_owned(), error.message);
                }
            }
            Purpose::Update {
                added,
                release,
                offered,
            } => {
                let built = staged(result);
                // You declined the offer since, or a newer build took its
                // place.
                if offered
                    && let Ok(staged) = &built
                    && !self
                        .updates
                        .get(id)
                        .is_some_and(|offer: &Offer| offer.candidate.digest() == staged.digest())
                {
                    return;
                }
                let applied =
                    built.and_then(|staged| self.apply(id, staged, &added, release.as_deref()));
                match applied {
                    Ok(()) if offered => {
                        self.updates.remove(id);
                        self.update_checks.remove(id);
                    }
                    Ok(()) => {}
                    // A release from GitHub keeps waiting, so you can try
                    // again.
                    Err(error) if release.is_some() => {
                        self.problems.insert(id.to_owned(), error.message);
                    }
                    Err(error) => {
                        if offered {
                            self.updates.remove(id);
                        }
                        self.failed_update(id, &error);
                    }
                }
            }
        }
    }

    /// Install the plugin `id` from inside the app, or replace its earlier
    /// build with what it adds approved.
    fn take_shipped(&mut self, id: &str, folder: String, ready: Ready) -> Result<(), AppError> {
        match (self.records.plugins.get(id), ready.staged) {
            // You installed it yourself since.
            (Some(record), _) if !record.shipped => return Ok(()),
            (None, Some(staged)) => {
                return self.install_staged(
                    staged,
                    Record {
                        folder: Some(folder),
                        shipped: true,
                        ..Record::default()
                    },
                );
            }
            (None, None) => return Ok(()),
            (Some(_), Some(staged)) => {
                let added = self.added(id, staged.manifest());
                self.updates.remove(id);
                self.apply(id, staged, &added, None)?;
            }
            (Some(_), None) => {}
        }
        let moved = self
            .records
            .plugins
            .get(id)
            .is_some_and(|record| record.folder.as_ref() != Some(&folder));
        if moved {
            self.save_records(|records| {
                if let Some(record) = records.plugins.get_mut(id) {
                    record.folder = Some(folder.clone());
                }
            })?;
        }
        if self.watch_shipped {
            self.watch(id, &folder, ready.digest);
        }
        Ok(())
    }

    fn generation(&self, id: &str) -> Option<u64> {
        self.running.get(id).map(|running| running.generation)
    }

    fn is_enabled(&self, id: &str) -> bool {
        self.enabled().iter().any(|enabled| enabled == id)
    }

    /// Put `staged` in the library: over the build of its plugin there, or
    /// as a new one when there is none, as after someone cleared the
    /// library.
    pub(super) fn put_in_place(
        &mut self,
        host: &PluginHost,
        staged: &mut Staged,
    ) -> Result<(), InstallError> {
        let id = staged.manifest().id.clone();
        if host.is_installed(&id) {
            host.replace(staged)?;
        } else {
            host.place(staged)?;
        }
        // A load that read the build before finds itself outdated.
        self.preparing.loads.remove(&id);
        Ok(())
    }
}

fn is_current(underway: &BTreeMap<String, Underway>, id: &str, number: u64) -> bool {
    underway.get(id).is_some_and(|work| work.number == number)
}

fn stage(host: &PluginHost, candidate: &Candidate) -> Result<Ready, InstallError> {
    let staged = host.stage(candidate)?;
    Ok(Ready {
        digest: staged.digest().to_owned(),
        staged: Some(staged),
    })
}

/// The build of `result`, for work that always stages one.
fn staged(result: Result<Ready, InstallError>) -> Result<Staged, AppError> {
    result
        .map_err(|error| from_install(&error))?
        .staged
        .ok_or_else(|| AppError::new("plugin_install_stopped", "The plugin didn't install."))
}
