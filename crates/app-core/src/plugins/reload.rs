//! Reloads a plugin installed from a folder when a new build lands there.
//!
//! The system's file events make a reload quick, but they aren't enough:
//! macOS can report a save many seconds late, or never. So the watcher
//! also looks at the build's own files every [`WATCH_WAIT`].

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};

use local_core::WatchCoordinator;
use plugin_host::{Candidate, InstallError, PluginHost};

use super::Wake;

/// How long a plugin folder must stay quiet after a change before a reload
/// reads it, so a build tool can finish writing.
const QUIET: Duration = Duration::from_millis(200);

/// How long a reload watcher waits for the system to report a change
/// before it looks at the files itself, and checks whether it should stop.
const WATCH_WAIT: Duration = Duration::from_millis(500);

/// A new build a watcher found in a plugin's folder, or why it can't load.
pub(super) struct Reload {
    pub(super) id: String,
    pub(super) result: Result<Candidate, InstallError>,
    /// The stop flag of the watcher that read it. A watcher can read its
    /// folder after it was told to stop, as when the plugin moved to
    /// another folder, so a reload from a stopped watcher is stale.
    stop: Arc<AtomicBool>,
}

impl Reload {
    /// Whether the watcher that read this has stopped since. A watcher
    /// started in its place reads its own folder when it starts, so
    /// nothing is lost by dropping this.
    pub(super) fn is_stale(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// Stops its reload watcher when dropped.
pub(super) struct Watcher {
    pub(super) stop: Arc<AtomicBool>,
    /// The digest of the build the watcher offered last, shared with it.
    pub(super) offered: Offered,
}

/// The digest of the build a reload watcher offered last. The watcher
/// skips a build with this digest; clearing it makes the next change in
/// the folder offer the build again.
pub(super) type Offered = Arc<Mutex<String>>;

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Watcher {
    /// Offer the build in the folder again when the folder next changes.
    pub(super) fn forget_offered(&self) {
        self.offered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

/// Watch `folder`, where the plugin `id` came from, for new builds, and
/// send each one on `sender`. `installed` is the installed build's digest.
pub(super) fn watch(
    id: &str,
    folder: &str,
    installed: String,
    host: Arc<PluginHost>,
    sender: Sender<Reload>,
    wake: Option<Wake>,
) -> Option<Watcher> {
    let stop = Arc::new(AtomicBool::new(false));
    let offered = Arc::new(Mutex::new(installed));
    let watcher = ReloadWatcher {
        id: id.to_owned(),
        folder: PathBuf::from(folder),
        host,
        offered: offered.clone(),
        sender,
        wake,
        stop: stop.clone(),
    };
    let spawned = std::thread::Builder::new()
        .name("plugin-reload".into())
        .spawn(move || watcher.run());
    match spawned {
        Ok(_) => Some(Watcher { stop, offered }),
        Err(error) => {
            tracing::warn!(%error, "a plugin's folder isn't watched for new builds");
            None
        }
    }
}

/// Watches a plugin's folder and reads each new build there.
struct ReloadWatcher {
    id: String,
    folder: PathBuf,
    host: Arc<PluginHost>,
    /// The digest of the build offered last, which a change must differ
    /// from. It starts as the installed build's.
    offered: Offered,
    sender: Sender<Reload>,
    wake: Option<Wake>,
    stop: Arc<AtomicBool>,
}

impl ReloadWatcher {
    fn offered(&self) -> std::sync::MutexGuard<'_, String> {
        self.offered.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn run(self) {
        let watcher = WatchCoordinator::new(&self.folder, |_| {});
        let mut last_problem: Option<String> = None;
        let mut seen = None;
        // The folder may have changed while Noura wasn't running.
        let mut look = true;
        while !self.stop.load(Ordering::Relaxed) {
            let mut quiet = Duration::ZERO;
            if !look {
                let reported = !watcher
                    .drain_coalesced(WATCH_WAIT)
                    .unwrap_or_default()
                    .is_empty()
                    || watcher.take_overflow();
                let mut stamp = self.host.folder_stamp(&self.folder);
                if !reported && Some(&stamp) == seen.as_ref() {
                    continue;
                }
                // Let the build tool finish writing.
                let waiting = Instant::now();
                while !self.stop.load(Ordering::Relaxed) {
                    let reported = !watcher
                        .drain_coalesced(QUIET)
                        .unwrap_or_default()
                        .is_empty();
                    let now = self.host.folder_stamp(&self.folder);
                    if !reported && now == stamp {
                        break;
                    }
                    stamp = now;
                }
                quiet = waiting.elapsed();
            }
            look = false;
            // Taken before the read, so a save during it shows next time.
            seen = Some(self.host.folder_stamp(&self.folder));
            if self.stop.load(Ordering::Relaxed) {
                return;
            }
            let reading = Instant::now();
            let result = match self.host.folder_digest(&self.folder) {
                Ok(digest) if digest == *self.offered() => continue,
                Ok(_) => self.host.inspect_update(&self.id, &self.folder),
                Err(error) => Err(error),
            };
            tracing::debug!(
                plugin = %self.id,
                ?quiet,
                reading = ?reading.elapsed(),
                loads = result.is_ok(),
                "read a new build of a plugin"
            );
            match &result {
                Ok(candidate) => {
                    *self.offered() = candidate.digest();
                    last_problem = None;
                }
                Err(error) if last_problem.as_ref() == Some(&error.message) => continue,
                Err(error) => last_problem = Some(error.message.clone()),
            }
            let reload = Reload {
                id: self.id.clone(),
                result,
                stop: self.stop.clone(),
            };
            if self.sender.send(reload).is_err() {
                return;
            }
            if let Some(wake) = &self.wake {
                wake();
            }
        }
    }
}
