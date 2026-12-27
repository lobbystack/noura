//! The plugins Noura makes and doesn't carry inside the app. Each one is a
//! file of the GitHub release this build came from, and downloads the
//! first time you add it.
//!
//! The app names the size and SHA-256 of each file, fixed when it was
//! built, and takes nothing else, so a file that matches is as much a part
//! of Noura as the app: it installs with what it declares approved. A
//! download stays in memory until it matches, and the plugin host then
//! puts it in place in one step, so one that stops leaves nothing behind.
//!
//! Noura downloads a plugin that is on in the open workspace and missing
//! here, unless you removed it from this computer, and the matching file
//! of one that an earlier version of Noura left here, which runs until
//! then. The workspace's own list of enabled plugins is what remembers a
//! choice made without internet. An AI tool outside Noura downloads
//! nothing.

use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use plugin_host::{
    Archive, InstallError, InstallErrorCode, MAX_ARCHIVE_BYTES, PinnedArchive, PluginHost,
    Releases, Staged,
};
use semver::Version;

use super::{PluginAction, Plugins, Record, ShippedProblem};
use crate::AppError;

/// The plugins Noura makes that download when you add them: each one's ID,
/// which names its file in the release, and its name.
pub const DOWNLOADED_PLUGINS: [(&str, &str); 6] = [
    ("chat", "Chat"),
    ("dictation", "Dictation"),
    ("graph", "Graph"),
    ("orbs", "Orbs"),
    ("projects", "Projects"),
    ("transcription", "Transcription"),
];

/// Where the files of Noura's releases are.
const RELEASE_FILES: &str = "https://github.com/lobbystack/noura/releases/download";

/// The list of files beside the archives, as
/// `scripts/build-shipped-plugins.sh` writes it.
const LIST_FILE: &str = "plugin-files.txt";

/// Where the updater keeps the files of the version it is about to
/// install, under the app data folder, in a folder for that version.
const WAITING: &str = "plugins/downloads";

/// How long Noura waits before it tries again by itself, after the first
/// download that didn't reach GitHub, the second, and so on.
const RETRY_AFTER: [Duration; 4] = [
    Duration::from_secs(60),
    Duration::from_secs(5 * 60),
    Duration::from_secs(15 * 60),
    Duration::from_secs(60 * 60),
];

/// The plugin files this build of Noura takes, and where they are.
#[derive(Debug, Clone)]
pub struct PluginDownloads {
    /// The running version of Noura.
    version: Version,
    files: Vec<PinnedArchive>,
    place: Place,
}

#[derive(Debug, Clone)]
enum Place {
    /// The release of the running version on GitHub.
    Release,
    /// Another folder of files on GitHub, which a build can name.
    Address(String),
    /// A folder on this computer, for development builds.
    Folder(PathBuf),
}

impl PluginDownloads {
    /// `files` from the release of `version`, the running version of
    /// Noura, or from `address` when the build names another.
    pub fn new(
        version: &str,
        files: Vec<PinnedArchive>,
        address: Option<&str>,
    ) -> Result<Self, String> {
        Self::at(
            version,
            files,
            address.map_or(Place::Release, |address| {
                Place::Address(address.trim_end_matches('/').to_owned())
            }),
        )
    }

    /// The files `scripts/build-shipped-plugins.sh` wrote to `folder`, for
    /// a development build, which has no release.
    pub fn in_folder(version: &str, folder: &Path) -> Result<Self, String> {
        let list = std::fs::read_to_string(folder.join(LIST_FILE))
            .map_err(|error| format!("{LIST_FILE}: {error}"))?;
        let files = PinnedArchive::parse_list(&list)?;
        Self::at(version, files, Place::Folder(folder.to_owned()))
    }

    fn at(version: &str, files: Vec<PinnedArchive>, place: Place) -> Result<Self, String> {
        let version = Version::parse(version).map_err(|error| error.to_string())?;
        Ok(Self {
            version,
            files,
            place,
        })
    }

    fn file(&self, id: &str) -> Option<&PinnedArchive> {
        // A list that names another plugin adds nothing to Noura.
        self.files
            .iter()
            .find(|file| file.id == id && is_downloaded(id))
    }

    /// Get the archive `file`, from the files the updater left here or
    /// from where this build's files are. Only the right bytes come back.
    fn get(
        &self,
        file: &PinnedArchive,
        app_data: &Path,
        releases: &Releases,
        received: &Arc<AtomicU64>,
    ) -> Result<Vec<u8>, InstallError> {
        let waiting = waiting_file(app_data, &self.version, &file.id);
        if let Some(bytes) = read_bounded(&waiting, file.size)
            && file.check(&bytes).is_ok()
        {
            received.store(file.size, Ordering::Relaxed);
            return Ok(bytes);
        }
        let name = PinnedArchive::file_name(&file.id);
        let most = usize::try_from(file.size).unwrap_or(MAX_ARCHIVE_BYTES);
        let bytes = match &self.place {
            Place::Release => {
                let url = format!("{RELEASE_FILES}/v{}/{name}", self.version);
                releases.file(&url, most, received)?
            }
            Place::Address(address) => {
                releases.file(&format!("{address}/{name}"), most, received)?
            }
            Place::Folder(folder) => {
                read_bounded(&folder.join(name), file.size).ok_or_else(|| InstallError {
                    code: InstallErrorCode::DownloadFailed,
                    message: "The folder has no such file.".to_owned(),
                    line: None,
                    column: None,
                    detail: None,
                })?
            }
        };
        file.check(&bytes)?;
        Ok(bytes)
    }
}

/// Where the download of one of Noura's plugins stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginDownload {
    /// Nothing is on its way.
    Idle,
    /// Noura is downloading it, and has this many of its bytes.
    Running { received: u64, total: u64 },
    /// The last try failed.
    Failed(DownloadProblem),
}

/// Why a plugin didn't download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadProblem {
    /// GitHub couldn't be reached, or didn't have the file. Noura tries
    /// again by itself.
    Unreachable,
    /// The file isn't the one this build names.
    WrongFile,
    /// This computer couldn't keep it, as when the disk is full.
    NotSaved,
}

impl DownloadProblem {
    fn of(error: &InstallError) -> Self {
        match error.code {
            InstallErrorCode::DownloadFailed => Self::Unreachable,
            InstallErrorCode::Storage => Self::NotSaved,
            _ => Self::WrongFile,
        }
    }
}

/// A download that runs.
struct Running {
    /// Which download this is, so an answer from one you gave up is
    /// ignored.
    number: u64,
    received: Arc<AtomicU64>,
    total: u64,
}

/// What a download brought: the plugin, matched, compiled and written.
struct Done {
    id: String,
    number: u64,
    result: Result<Staged, InstallError>,
}

/// The service's downloads.
pub(super) struct Downloading {
    from: Option<Arc<PluginDownloads>>,
    running: std::collections::BTreeMap<String, Running>,
    started: u64,
    done: (Sender<Done>, Receiver<Done>),
    problems: std::collections::BTreeMap<String, DownloadProblem>,
    /// Those chosen in the welcome dialog or missing when a workspace
    /// opened, until their first try ends. No row shows them, so a failure
    /// is told once.
    chosen: std::collections::BTreeSet<String>,
    /// A failure was told since Noura started.
    told: bool,
    /// When to try again what didn't reach GitHub.
    retry_at: Option<Instant>,
    /// How many times in a row a download didn't.
    unreached: usize,
}

impl Default for Downloading {
    fn default() -> Self {
        Self {
            from: None,
            running: Default::default(),
            started: 0,
            done: channel(),
            problems: Default::default(),
            chosen: Default::default(),
            told: false,
            retry_at: None,
            unreached: 0,
        }
    }
}

impl Downloading {
    pub(super) fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    pub(super) fn retry_at(&self) -> Option<Instant> {
        self.retry_at
    }

    /// The plugins this build can add.
    pub(super) fn offered(&self) -> impl Iterator<Item = &str> {
        self.from
            .iter()
            .flat_map(|from| &from.files)
            .map(|file| file.id.as_str())
            .filter(|id| is_downloaded(id))
    }

    /// Where the download of the plugin `id` stands, or none for a plugin
    /// this build doesn't download.
    pub(super) fn state(&self, id: &str) -> Option<PluginDownload> {
        self.from.as_ref()?.file(id)?;
        Some(match (self.running.get(id), self.problems.get(id)) {
            (Some(running), _) => PluginDownload::Running {
                received: running.received.load(Ordering::Relaxed).min(running.total),
                total: running.total,
            },
            (None, Some(problem)) => PluginDownload::Failed(*problem),
            (None, None) => PluginDownload::Idle,
        })
    }
}

/// Whether the plugin `id` is one Noura makes and downloads.
pub(super) fn is_downloaded(id: &str) -> bool {
    DOWNLOADED_PLUGINS.iter().any(|(known, _)| *known == id)
}

/// Whether `downloads` names a file for each plugin Noura downloads, and
/// whether each file in `folder`, when given, is that file and holds a
/// plugin that installs and starts here, as
/// [`super::check_shipped_plugins`] checks the ones inside the app.
pub fn check_downloaded_plugins(
    downloads: &PluginDownloads,
    folder: Option<&Path>,
) -> Vec<ShippedProblem> {
    let check = |id: &str| -> Result<(), String> {
        let file = downloads
            .file(id)
            .ok_or("this build names no file for it")?;
        let Some(folder) = folder else {
            return Ok(());
        };
        let bytes = read_bounded(&folder.join(PinnedArchive::file_name(id)), file.size)
            .ok_or("its file is missing or too large")?;
        file.check(&bytes).map_err(|error| error.message)?;
        let host = PluginHost::shared(folder.join(".no-library")).map_err(|error| error.message)?;
        let candidate = Archive::read(&bytes)
            .and_then(|archive| host.inspect_archive_update(id, archive))
            .map_err(|error| error.message)?;
        host.try_start(&candidate)
            .map_err(|error| error.to_string())
    };
    DOWNLOADED_PLUGINS
        .iter()
        .filter_map(|&(id, name)| {
            let reason = check(id).err()?;
            Some(ShippedProblem { name, reason })
        })
        .collect()
}

impl Plugins {
    /// Take the plugins the app doesn't carry from `downloads`, and get
    /// those the open workspace waits for.
    pub(super) fn set_downloads(&mut self, downloads: PluginDownloads) {
        if self.agent {
            return;
        }
        forget_old_files(&self.app_data, &downloads.version);
        self.downloading.from = Some(Arc::new(downloads));
        self.get_missing();
        self.changed();
    }

    /// Download the plugins that are on in the open workspace and that
    /// this computer lacks or holds from another version of Noura.
    pub(super) fn get_wanted(&mut self) {
        let Some(from) = self.downloading.from.clone() else {
            return;
        };
        for id in self.enabled() {
            let Some(file) = from.file(&id) else {
                continue;
            };
            let wanted = match self.records.plugins.get(&id) {
                // You removed it from this computer.
                None => !self.records.shipped_reviewed.contains(&id),
                Some(record) => {
                    record.shipped && record.archive.as_deref() != Some(file.sha256.as_str())
                }
            };
            if wanted {
                self.get(&id);
            }
        }
    }

    /// [`Self::get_wanted`] for a workspace that opens. The first time one
    /// that isn't here doesn't arrive, a notice says so.
    pub(super) fn get_missing(&mut self) {
        self.get_wanted();
        if !self.downloading.told {
            let mut missing = self.enabled();
            missing.retain(|id| !self.records.plugins.contains_key(id));
            self.downloading.chosen.extend(missing);
        }
    }

    /// Start downloading the plugin `id`, unless it's on its way.
    fn get(&mut self, id: &str) {
        let Some(from) = self.downloading.from.clone() else {
            return;
        };
        let Some(file) = from.file(id).cloned() else {
            return;
        };
        if self.downloading.running.contains_key(id) {
            return;
        }
        let host = match self.host() {
            Ok(host) => host,
            Err(error) => {
                tracing::warn!(code = %error.code, "the plugin host didn't start for a download");
                self.download_failed(id, DownloadProblem::NotSaved);
                return;
            }
        };
        self.downloading.started += 1;
        let number = self.downloading.started;
        let received = Arc::new(AtomicU64::new(0));
        let total = file.size;
        let counted = received.clone();
        let releases = self.releases.clone();
        let app_data = self.app_data.clone();
        let sender = self.downloading.done.0.clone();
        let plugin = id.to_owned();
        if !self.in_background("plugin-download", sender, move || Done {
            result: from
                .get(&file, &app_data, &releases, &counted)
                .and_then(|bytes| Archive::read(&bytes))
                .and_then(|archive| host.inspect_archive_update(&plugin, archive))
                .and_then(|candidate| host.stage(&candidate)),
            id: plugin,
            number,
        }) {
            self.download_failed(id, DownloadProblem::NotSaved);
            return;
        }
        self.downloading.problems.remove(id);
        self.downloading.running.insert(
            id.to_owned(),
            Running {
                number,
                received,
                total,
            },
        );
        self.changed();
    }

    /// Add the plugin `id` to this computer and turn it on in the open
    /// workspace, which remembers the choice when the download can't
    /// finish now. Also tries again a download that failed.
    pub(super) fn add(&mut self, id: &str) -> Result<(), AppError> {
        if self.downloading.state(id).is_none() {
            return Err(AppError::new(
                "plugin_not_offered",
                "This copy of Noura can't download that plugin.",
            ));
        }
        self.want(&[id.to_owned()])?;
        if self.enabled().iter().any(|enabled| enabled == id) {
            self.get_wanted();
            return Ok(());
        }
        // Turning it on gets what is missing here.
        self.set_enabled(id, true)
    }

    /// Forget that you removed the plugins `ids` from this computer, now
    /// that you chose them again, and download what the open workspace
    /// waits for.
    pub(super) fn want(&mut self, ids: &[String]) -> Result<(), AppError> {
        let removed: Vec<&String> = ids
            .iter()
            .filter(|id| {
                is_downloaded(id)
                    && !self.records.plugins.contains_key(*id)
                    && self.records.shipped_reviewed.contains(*id)
            })
            .collect();
        if !removed.is_empty() {
            self.save_records(|records| {
                for id in &removed {
                    records.shipped_reviewed.remove(*id);
                }
            })?;
            self.get_wanted();
        }
        Ok(())
    }

    /// You chose the plugins `ids` in the welcome dialog, and their
    /// workspace is open.
    pub(super) fn chose(&mut self, ids: &[String]) -> Result<(), AppError> {
        self.want(ids)?;
        self.downloading.chosen = ids
            .iter()
            .filter(|id| {
                self.downloading.running.contains_key(*id)
                    || self.downloading.problems.contains_key(*id)
            })
            .cloned()
            .collect();
        Ok(())
    }

    /// Whether Noura makes the plugin `id` and installed it.
    pub(super) fn is_noura_made(&self, id: &str) -> bool {
        let record = self.records.plugins.get(id);
        record.is_some_and(|record| record.shipped)
    }

    /// The names of the plugins you chose in the welcome dialog, or that
    /// the workspace lacked as it opened, that didn't arrive, once every
    /// try has ended.
    pub(super) fn take_missed(&mut self) -> Vec<String> {
        if self.downloading.chosen.is_empty() || self.downloading.is_running() {
            return Vec::new();
        }
        let chosen = std::mem::take(&mut self.downloading.chosen);
        let missed: Vec<String> = chosen
            .iter()
            .filter(|id| self.downloading.problems.contains_key(*id))
            .map(|id| self.shown_name(id))
            .collect();
        self.downloading.told |= !missed.is_empty();
        missed
    }

    /// Give up the plugin `id` before it arrived here: its download ends
    /// unheard, and Noura doesn't start another until you add it again.
    pub(super) fn give_up(&mut self, id: &str) -> Result<(), AppError> {
        self.stop_download(id);
        self.save_records(|records| {
            records.shipped_reviewed.insert(id.to_owned());
        })?;
        self.changed();
        Ok(())
    }

    /// Drop what a download of the plugin `id` brings, and the file an
    /// update left for it.
    pub(super) fn stop_download(&mut self, id: &str) {
        self.downloading.running.remove(id);
        self.downloading.problems.remove(id);
        if let Some(from) = &self.downloading.from {
            let _ = std::fs::remove_file(waiting_file(&self.app_data, &from.version, id));
        }
    }

    fn download_failed(&mut self, id: &str, problem: DownloadProblem) {
        self.downloading.problems.insert(id.to_owned(), problem);
        if problem == DownloadProblem::Unreachable && self.downloading.retry_at.is_none() {
            let wait = RETRY_AFTER[self.downloading.unreached.min(RETRY_AFTER.len() - 1)];
            self.downloading.unreached += 1;
            self.downloading.retry_at = Some(Instant::now() + wait);
        }
        self.changed();
    }

    /// Install the plugins that arrived, and try again what is due.
    pub(super) fn poll_downloads(&mut self) {
        while let Ok(done) = self.downloading.done.1.try_recv() {
            let current = self
                .downloading
                .running
                .get(&done.id)
                .is_some_and(|running| running.number == done.number);
            if !current {
                continue;
            }
            self.downloading.running.remove(&done.id);
            let kept = done
                .result
                .map_err(|error| {
                    tracing::warn!(
                        plugin = %done.id,
                        code = error.code.as_str(),
                        message = %error.message,
                        "a plugin didn't download"
                    );
                    DownloadProblem::of(&error)
                })
                .and_then(|staged| {
                    self.keep(&done.id, staged).map_err(|error| {
                        tracing::warn!(plugin = %done.id, code = %error.code, "a downloaded plugin didn't install");
                        DownloadProblem::NotSaved
                    })
                });
            match kept {
                Ok(()) => {
                    self.downloading.unreached = 0;
                    self.stop_download(&done.id);
                    self.changed();
                }
                Err(problem) => self.download_failed(&done.id, problem),
            }
        }
        if self
            .downloading
            .retry_at
            .is_some_and(|due| Instant::now() >= due)
        {
            self.downloading.retry_at = None;
            self.get_wanted();
        }
    }

    /// Install the downloaded build `staged`, or put it in place of the build
    /// an earlier version of Noura left, with what it adds approved. What
    /// you revoked stays revoked. A plugin with the same ID that you
    /// installed yourself stays.
    fn keep(&mut self, id: &str, staged: Staged) -> Result<(), AppError> {
        let sha256 = self
            .downloading
            .from
            .as_ref()
            .and_then(|from| Some(from.file(id)?.sha256.clone()));
        match self.records.plugins.get(id) {
            Some(record) if !record.shipped => return Ok(()),
            Some(_) => {
                let added = self.added(id, staged.manifest());
                self.updates.remove(id);
                self.watchers.remove(id);
                self.apply(id, staged, &added, None)?;
            }
            None => self.install_staged(
                staged,
                Record {
                    shipped: true,
                    ..Record::default()
                },
            )?,
        }
        self.save_records(|records| {
            if let Some(record) = records.plugins.get_mut(id) {
                record.archive = sha256;
                record.folder = None;
            }
        })
    }

    /// The files to download for `version` of Noura before it takes this
    /// one's place: those of the downloaded plugins that are on in the
    /// open workspace.
    pub(super) fn files_for_update(&self, version: &str) -> Option<UpdateFiles> {
        let from = self.downloading.from.as_ref()?;
        let version = Version::parse(version).ok()?;
        if !matches!(from.place, Place::Release) || version <= from.version {
            return None;
        }
        let ids = self
            .enabled()
            .into_iter()
            .filter(|id| {
                is_downloaded(id)
                    && self
                        .records
                        .plugins
                        .get(id)
                        .is_some_and(|record| record.shipped)
            })
            .collect();
        Some(UpdateFiles {
            version,
            ids,
            releases: self.releases.clone(),
            app_data: self.app_data.clone(),
        })
    }

    /// Whether `action` on the plugin `id` only gives up its download.
    pub(super) fn gives_up(&self, id: &str, action: &PluginAction) -> bool {
        *action == PluginAction::Uninstall
            && !self.records.plugins.contains_key(id)
            && self.downloading.state(id).is_some()
    }
}

/// The files the next version of Noura needs for the plugins you use.
pub(super) struct UpdateFiles {
    version: Version,
    ids: Vec<String>,
    releases: Arc<Releases>,
    app_data: PathBuf,
}

impl UpdateFiles {
    /// Download them to where that version looks first. This version
    /// can't tell whether they are the right ones, so it only stores
    /// them: the next one names their hashes, and downloads again what
    /// doesn't match. The first failure ends it, and nothing depends on
    /// it.
    pub(super) fn get(&self) {
        for id in &self.ids {
            let url = format!(
                "{RELEASE_FILES}/v{}/{}",
                self.version,
                PinnedArchive::file_name(id)
            );
            let received = Arc::new(AtomicU64::new(0));
            let bytes = match self.releases.file(&url, MAX_ARCHIVE_BYTES, &received) {
                Ok(bytes) => bytes,
                Err(error) => {
                    tracing::warn!(
                        code = error.code.as_str(),
                        "an update's plugins didn't download ahead of it"
                    );
                    return;
                }
            };
            let file = waiting_file(&self.app_data, &self.version, id);
            if let Err(error) = write_whole(&file, &bytes) {
                tracing::warn!(%error, "an update's plugin wasn't kept");
                return;
            }
        }
    }
}

fn waiting_file(app_data: &Path, version: &Version, id: &str) -> PathBuf {
    app_data
        .join(WAITING)
        .join(version.to_string())
        .join(PinnedArchive::file_name(id))
}

fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut file = atomic_write_file::AtomicWriteFile::open(path)?;
    file.write_all(bytes)?;
    file.commit()
}

/// The file at `path`, unless it is missing, can't be read or holds more
/// than `most` bytes.
fn read_bounded(path: &Path, most: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(most + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= most).then_some(bytes)
}

/// Remove the files that were waiting for versions before `version`.
fn forget_old_files(app_data: &Path, version: &Version) {
    let Ok(entries) = std::fs::read_dir(app_data.join(WAITING)) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let old = entry
            .file_name()
            .to_str()
            .and_then(|name| Version::parse(name).ok())
            .is_some_and(|waiting| waiting < *version);
        if old && let Err(error) = std::fs::remove_dir_all(entry.path()) {
            tracing::warn!(%error, "an earlier update's plugins weren't removed");
        }
    }
}
