//! The staged workspace (ADR 0011): a command never writes your folder on
//! disk. Each run gets a copy of the files its Orb may read and write in
//! `runs/<run-id>/workspace`, which commands see as `$NOURA_WORKSPACE`.
//!
//! - [`Stage::sync`] stages the files `local-core` chose through its
//!   checked reads, with APFS clones on macOS, reflinks on Linux file
//!   systems that have them, block clones on Windows where the volume
//!   offers them, and copies elsewhere. It records each file's BLAKE3
//!   revision. Called again before each command, it refreshes the files
//!   whose workspace copy changed since.
//! - [`Stage::diff`] lists what a command changed against those
//!   revisions: new, changed and removed files, new folders, and what can
//!   never reach the workspace (symlinks, hard links, names that aren't
//!   UTF-8, devices and pipes).
//! - `local-core` writes the changes back and tells the stage, with
//!   [`Stage::accept`], [`Stage::replace`] or [`Stage::restore`], what the
//!   workspace holds now.
//!
//! The record of the stage lives beside it in `stage.json` and
//! `stage.<generation>.log`. Every call that changes it returns once the
//! change is on disk, so a run picks up its stage after a quit.

mod files;
mod record;

use std::collections::{BTreeMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::error::RuntimeError;
use crate::folders::{RunFolders, real_path};
use files::{Kind, clone_file, facts, revision};
use record::{Entry, Op, Record};

/// The stage's folder in the run's folder.
pub const STAGE_FOLDER: &str = "workspace";

/// The marker a write-back leaves until it finishes.
const WRITING_BACK: &str = "writing-back";

/// One path of the workspace to stage, as `local-core` chose it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageSource {
    /// A file, by its workspace path, `/` between folders, and its place
    /// on disk.
    File { relative: String, path: PathBuf },
    /// A folder, staged even when empty so commands see the tree.
    Folder { relative: String },
}

/// What a [`Stage::sync`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Synced {
    /// Files staged for the first time or again, because the workspace
    /// copy changed.
    pub staged: Vec<String>,
    /// Files that left the workspace, and so the stage.
    pub removed: Vec<String>,
    /// Files that couldn't be staged, with the reason for the log.
    pub skipped: Vec<(String, String)>,
}

/// Why a path in the stage can never reach the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StageRefusal {
    /// A symlink, or on Windows any reparse point.
    Symlink,
    /// A file with more than one name, which may be a file outside the
    /// stage.
    HardLink,
    /// A name that isn't UTF-8, which the workspace can't hold.
    NotUtf8,
    /// A device, a socket or a pipe.
    Special,
}

impl StageRefusal {
    /// The reason's code, as a run's result names it.
    pub fn code(self) -> &'static str {
        match self {
            Self::Symlink => "symlink",
            Self::HardLink => "hard_link",
            Self::NotUtf8 => "not_utf8",
            Self::Special => "special_file",
        }
    }
}

/// One thing a command changed in the stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StagedChange {
    /// A file the stage didn't hold.
    Created { path: String, revision: String },
    /// A staged file whose bytes changed from `base`.
    Edited {
        path: String,
        base: String,
        revision: String,
    },
    /// A staged file that's gone.
    Removed { path: String, base: String },
    /// A folder the stage didn't hold.
    NewFolder { path: String },
    /// Something that never reaches the workspace. `path` is relative to
    /// the stage and may not be UTF-8; `shown` is its lossy form.
    Refused {
        path: PathBuf,
        shown: String,
        why: StageRefusal,
    },
}

impl StagedChange {
    /// The path the change names, as shown.
    pub fn path(&self) -> &str {
        match self {
            Self::Created { path, .. }
            | Self::Edited { path, .. }
            | Self::Removed { path, .. }
            | Self::NewFolder { path } => path,
            Self::Refused { shown, .. } => shown,
        }
    }
}

/// What the sandbox lets commands do in the stage: read all of it, write
/// the paths in `writable`, and only read the paths in `read_only` even
/// inside a writable one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageGrant {
    pub root: PathBuf,
    pub writable: Vec<PathBuf>,
    /// The staged dot folders, such as a project's `.git` or a skill's
    /// folder: the write-back refuses every change in them, so the
    /// sandbox keeps commands from making one.
    pub read_only: Vec<PathBuf>,
}

/// One run's staged workspace.
pub struct Stage {
    run: PathBuf,
    root: PathBuf,
    record: Record,
}

impl Stage {
    /// Opens the stage of the run whose folders are `folders`, or creates
    /// it, empty. `writable` lists the paths commands may write, relative
    /// to the workspace, a file or a folder each; `""` means all of it.
    /// A stage whose record is missing or unreadable starts again empty.
    pub fn open(folders: &RunFolders, writable: Vec<String>) -> Result<Self, RuntimeError> {
        for path in &writable {
            if !path.is_empty() {
                relative_path(path)?;
            }
        }
        let run = folders.root().to_owned();
        let root = run.join(STAGE_FOLDER);
        let record =
            match Record::load(&run).map_err(RuntimeError::io("couldn't read the stage"))? {
                Some(mut record) => {
                    std::fs::create_dir_all(&root)
                        .map_err(RuntimeError::io("couldn't create the stage"))?;
                    if record.state.writable != writable {
                        record
                            .commit(vec![Op::Writable { paths: writable }])
                            .map_err(RuntimeError::io("couldn't write the stage's record"))?;
                    }
                    record
                }
                None => {
                    // Whatever a stage without a record holds is unknown, so
                    // it starts again.
                    remove_any(&root).map_err(RuntimeError::io("couldn't clear the stage"))?;
                    std::fs::create_dir_all(&root)
                        .map_err(RuntimeError::io("couldn't create the stage"))?;
                    Record::create(&run, writable)
                        .map_err(RuntimeError::io("couldn't write the stage's record"))?
                }
            };
        let root = real_path(&root).map_err(RuntimeError::io("couldn't resolve the stage"))?;
        Ok(Self { run, root, record })
    }

    /// The run IDs under `app_data` whose write-back a quit cut short.
    pub fn interrupted(app_data: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(app_data.join("runs")) else {
            return Vec::new();
        };
        let mut runs: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.path().join(WRITING_BACK).exists())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        runs.sort();
        runs
    }

    /// The stage's folder: `$NOURA_WORKSPACE`.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The paths commands may write, relative to the workspace.
    pub fn writable(&self) -> &[String] {
        &self.record.state.writable
    }

    /// Whether commands may write `relative`.
    pub fn is_writable(&self, relative: &str) -> bool {
        self.record.state.writable.iter().any(|path| {
            path.is_empty()
                || relative == path
                || relative
                    .strip_prefix(path.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// What the sandbox grants in the stage: the paths of
    /// [`Stage::writable`] that exist now, and for a path that doesn't
    /// exist yet, such as a file the Orb's `writes` names before it's
    /// written, its nearest folder that does. The write-back still applies
    /// only the named path there and holds anything else a command writes
    /// beside it. Every staged dot folder stays read-only. Call it after
    /// [`Stage::sync`], so the writable folders are there.
    pub fn grant(&self) -> StageGrant {
        let mut writable: Vec<PathBuf> = Vec::new();
        for path in &self.record.state.writable {
            let full = if path.is_empty() {
                self.root.clone()
            } else {
                let Ok(relative) = relative_path(path) else {
                    continue;
                };
                let mut full = self.root.join(relative);
                while !full.exists() && full != self.root {
                    match full.parent() {
                        Some(parent) => full = parent.to_owned(),
                        None => break,
                    }
                }
                full
            };
            if !writable.contains(&full) {
                writable.push(full);
            }
        }
        StageGrant {
            root: self.root.clone(),
            writable,
            read_only: self.dot_folders(),
        }
    }

    /// The outermost staged folders whose name starts with a dot.
    fn dot_folders(&self) -> Vec<PathBuf> {
        let mut found: Vec<&str> = Vec::new();
        for folder in &self.record.state.folders {
            let mut end = 0;
            let mut dotted = None;
            for part in folder.split('/') {
                end += part.len();
                if part.starts_with('.') {
                    dotted = Some(&folder[..end]);
                    break;
                }
                end += 1;
            }
            if let Some(dotted) = dotted
                && !found.contains(&dotted)
            {
                found.push(dotted);
            }
        }
        found
            .into_iter()
            .filter_map(|relative| Some(self.root.join(relative_path(relative).ok()?)))
            .collect()
    }

    /// Where `relative`, a workspace path, sits in the stage.
    pub fn path_of(&self, relative: &str) -> Result<PathBuf, RuntimeError> {
        Ok(self.root.join(relative_path(relative)?))
    }

    /// The revision the stage recorded for `relative`.
    pub fn revision(&self, relative: &str) -> Option<&str> {
        self.record
            .state
            .files
            .get(relative)
            .map(|entry| entry.revision.as_str())
    }

    /// The changes held for an approval, by path, with their reasons.
    pub fn held(&self) -> &BTreeMap<String, String> {
        &self.record.state.held
    }

    /// Holds the change at `relative` until [`Stage::release`]: a sync
    /// leaves it alone and a diff doesn't list it.
    pub fn hold(&mut self, relative: &str, why: &str) -> Result<(), RuntimeError> {
        self.commit(vec![Op::Hold {
            path: relative.to_owned(),
            why: why.to_owned(),
        }])
    }

    pub fn release(&mut self, relative: &str) -> Result<(), RuntimeError> {
        if !self.record.state.held.contains_key(relative) {
            return Ok(());
        }
        self.commit(vec![Op::Release {
            path: relative.to_owned(),
        }])
    }

    /// Stages `sources`, the workspace's files and folders the Orb may
    /// reach, and refreshes the staged files whose workspace copy changed.
    /// A file that left `sources` leaves the stage. A staged file a
    /// command changed and nothing wrote back yet, and a held change, stay
    /// as they are. Returns once the record is on disk.
    pub fn sync(&mut self, sources: &[StageSource]) -> Result<Synced, RuntimeError> {
        let mut ops = Vec::new();
        let mut report = Synced::default();
        let mut wanted: HashSet<&str> = HashSet::new();
        let mut jobs = Vec::new();
        for source in sources {
            match source {
                StageSource::Folder { relative } => {
                    let Ok(path) = self.path_of(relative) else {
                        report
                            .skipped
                            .push((relative.clone(), "invalid path".to_owned()));
                        continue;
                    };
                    if !self.record.state.folders.contains(relative) {
                        match std::fs::create_dir_all(&path) {
                            Ok(()) => ops.push(Op::Folder {
                                path: relative.clone(),
                            }),
                            Err(error) => {
                                report.skipped.push((relative.clone(), error.to_string()));
                            }
                        }
                    }
                }
                StageSource::File { relative, path } => {
                    wanted.insert(relative);
                    if self.record.state.held.contains_key(relative) {
                        continue;
                    }
                    let Ok(staged) = self.path_of(relative) else {
                        report
                            .skipped
                            .push((relative.clone(), "invalid path".to_owned()));
                        continue;
                    };
                    let now = facts(&staged);
                    let job = match (self.record.state.files.get(relative), now) {
                        (None, Err(error)) if error.kind() == io::ErrorKind::NotFound => Job::Fresh,
                        // A file a sync staged before a quit cut it short.
                        (None, Ok(now)) if now.kind == Kind::File => Job::Adopt,
                        (None, _) => continue,
                        (Some(entry), Ok(now))
                            if now.kind == Kind::File && now.stamp == entry.staged =>
                        {
                            match facts(path) {
                                Ok(source) if Some(source.stamp) == entry.source => continue,
                                Ok(_) => Job::Refresh,
                                Err(error) => {
                                    report.skipped.push((relative.clone(), error.to_string()));
                                    continue;
                                }
                            }
                        }
                        // A command changed it, and its change waits for
                        // the write-back.
                        (Some(_), _) => continue,
                    };
                    jobs.push((relative.clone(), path.clone(), staged, job));
                }
            }
        }
        for (relative, entry) in &self.record.state.files {
            if wanted.contains(relative.as_str()) || self.record.state.held.contains_key(relative) {
                continue;
            }
            let Ok(staged) = self.path_of(relative) else {
                continue;
            };
            match facts(&staged) {
                Ok(now) if now.kind == Kind::File && now.stamp == entry.staged => {
                    if let Err(error) = std::fs::remove_file(&staged) {
                        report.skipped.push((relative.clone(), error.to_string()));
                        continue;
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                _ => continue,
            }
            ops.push(Op::Drop {
                path: relative.clone(),
            });
            report.removed.push(relative.clone());
        }
        let done = parallel(&jobs, |(_, source, staged, job)| {
            stage_one(source, staged, *job)
        });
        for ((relative, ..), outcome) in jobs.iter().zip(done) {
            match outcome {
                Ok(Some(entry)) => {
                    report.staged.push(relative.clone());
                    ops.push(Op::Put {
                        path: relative.clone(),
                        entry,
                    });
                }
                Ok(None) => {}
                Err(error) => report.skipped.push((relative.clone(), error.to_string())),
            }
        }
        report.staged.sort();
        report.removed.sort();
        self.commit(ops)?;
        Ok(report)
    }

    /// What commands changed in the stage since it was staged or last
    /// written back, sorted by path. Held changes stay out.
    pub fn diff(&self) -> Result<Vec<StagedChange>, RuntimeError> {
        let state = &self.record.state;
        let mut changes = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut folders = vec![(self.root.clone(), PathBuf::new(), String::new())];
        let failed = RuntimeError::io("couldn't read the stage");
        while let Some((folder, relative_folder, prefix)) = folders.pop() {
            let entries = match std::fs::read_dir(&folder) {
                Ok(entries) => entries,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(failed(error)),
            };
            for entry in entries {
                let entry = entry.map_err(RuntimeError::io("couldn't read the stage"))?;
                let name = entry.file_name();
                let relative_path = relative_folder.join(&name);
                let Some(name) = name.to_str() else {
                    changes.push(StagedChange::Refused {
                        shown: relative_path.to_string_lossy().replace('\\', "/"),
                        path: relative_path,
                        why: StageRefusal::NotUtf8,
                    });
                    continue;
                };
                let relative = if prefix.is_empty() {
                    name.to_owned()
                } else {
                    format!("{prefix}/{name}")
                };
                if state.held.contains_key(&relative) {
                    seen.insert(relative);
                    continue;
                }
                let found = match facts(&entry.path()) {
                    Ok(found) => found,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => return Err(RuntimeError::io("couldn't read the stage")(error)),
                };
                let refused = |why| StagedChange::Refused {
                    path: relative_path.clone(),
                    shown: relative.clone(),
                    why,
                };
                match found.kind {
                    Kind::Symlink => changes.push(refused(StageRefusal::Symlink)),
                    Kind::Other => changes.push(refused(StageRefusal::Special)),
                    Kind::Folder => {
                        if !state.folders.contains(&relative) {
                            changes.push(StagedChange::NewFolder {
                                path: relative.clone(),
                            });
                        }
                        folders.push((entry.path(), relative_path, relative));
                    }
                    Kind::File => {
                        seen.insert(relative.clone());
                        if found.links > 1 {
                            changes.push(refused(StageRefusal::HardLink));
                            continue;
                        }
                        match state.files.get(&relative) {
                            None => changes.push(StagedChange::Created {
                                revision: revision(&entry.path())
                                    .map_err(RuntimeError::io("couldn't read the stage"))?,
                                path: relative,
                            }),
                            Some(recorded) if recorded.staged == found.stamp => {}
                            Some(recorded) => {
                                let now = revision(&entry.path())
                                    .map_err(RuntimeError::io("couldn't read the stage"))?;
                                if now != recorded.revision {
                                    changes.push(StagedChange::Edited {
                                        path: relative,
                                        base: recorded.revision.clone(),
                                        revision: now,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        for (relative, entry) in &state.files {
            if !seen.contains(relative) && !state.held.contains_key(relative) {
                changes.push(StagedChange::Removed {
                    path: relative.clone(),
                    base: entry.revision.clone(),
                });
            }
        }
        changes.sort_by(|left, right| left.path().cmp(right.path()));
        Ok(changes)
    }

    /// Records that the workspace now holds what the stage holds at
    /// `relative`: the bytes whose revision is `revision`, or nothing.
    /// When the staged file no longer has those bytes, the next diff
    /// lists it again.
    pub fn accept(&mut self, relative: &str, revision: Option<&str>) -> Result<(), RuntimeError> {
        let staged = self.path_of(relative)?;
        let op = match revision {
            None => Op::Drop {
                path: relative.to_owned(),
            },
            Some(revision) => {
                let found = facts(&staged).map_err(RuntimeError::io("couldn't read the stage"))?;
                let same = found.kind == Kind::File
                    && files::revision(&staged).is_ok_and(|now| now == revision);
                let mut stamp = found.stamp;
                if !same {
                    // No stamp a file can have, so the diff hashes it.
                    stamp.len = u64::MAX;
                }
                Op::Put {
                    path: relative.to_owned(),
                    entry: Entry {
                        revision: revision.to_owned(),
                        staged: stamp,
                        source: None,
                    },
                }
            }
        };
        let mut ops = vec![op];
        if self.record.state.held.contains_key(relative) {
            ops.push(Op::Release {
                path: relative.to_owned(),
            });
        }
        self.commit(ops)
    }

    /// Records that the workspace now holds the folder `relative`.
    pub fn accept_folder(&mut self, relative: &str) -> Result<(), RuntimeError> {
        self.commit(vec![Op::Folder {
            path: relative.to_owned(),
        }])
    }

    /// Puts `bytes`, which the workspace now holds at `relative`, in the
    /// stage too, as when the write-back gave a new note its ID.
    pub fn replace(&mut self, relative: &str, bytes: &[u8]) -> Result<(), RuntimeError> {
        let staged = self.path_of(relative)?;
        write_new(&staged, bytes).map_err(RuntimeError::io("couldn't write the stage"))?;
        let revision = blake3::hash(bytes).to_hex().to_string();
        self.accept(relative, Some(&revision))
    }

    /// Puts back in the stage what the workspace holds at `relative`: a
    /// clone of `source`, or nothing when it's `None`. Whatever a command
    /// left there goes, a folder with everything in it included.
    pub fn restore(&mut self, relative: &str, source: Option<&Path>) -> Result<(), RuntimeError> {
        let staged = self.path_of(relative)?;
        remove_any(&staged).map_err(RuntimeError::io("couldn't clear a path in the stage"))?;
        let mut ops = Vec::new();
        if self.record.state.held.contains_key(relative) {
            ops.push(Op::Release {
                path: relative.to_owned(),
            });
        }
        match source {
            None if !self.record.state.files.contains_key(relative) => {}
            None => ops.push(Op::Drop {
                path: relative.to_owned(),
            }),
            Some(source) => {
                let entry = stage_one(source, &staged, Job::Fresh)
                    .map_err(RuntimeError::io("couldn't stage a file"))?;
                if let Some(entry) = entry {
                    ops.push(Op::Put {
                        path: relative.to_owned(),
                        entry,
                    });
                }
            }
        }
        self.commit(ops)
    }

    /// Removes `path`, relative to the stage and perhaps not UTF-8, as for
    /// a refused change: a symlink itself, never its target, or a folder
    /// with everything in it.
    pub fn remove(&mut self, path: &Path) -> Result<(), RuntimeError> {
        if path
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
        {
            return Err(RuntimeError::Io {
                context: "a path in the stage isn't valid",
                source: io::Error::from(io::ErrorKind::InvalidInput),
            });
        }
        remove_any(&self.root.join(path)).map_err(RuntimeError::io("couldn't clear the stage"))
    }

    /// Marks a write-back as started, on disk, so the next launch finishes
    /// it after a quit ([`Stage::interrupted`]).
    pub fn begin_write_back(&self) -> Result<(), RuntimeError> {
        // Windows syncs only a file opened for writing.
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(self.run.join(WRITING_BACK))
            .and_then(|marker| marker.sync_all())
            .and_then(|()| record::sync_folder(&self.run))
            .map_err(RuntimeError::io("couldn't mark the write-back"))
    }

    /// Marks the write-back as finished, and folds the record's log into
    /// its snapshot.
    pub fn finish_write_back(&mut self) -> Result<(), RuntimeError> {
        self.record
            .compact()
            .map_err(RuntimeError::io("couldn't write the stage's record"))?;
        match std::fs::remove_file(self.run.join(WRITING_BACK)) {
            Ok(()) => record::sync_folder(&self.run)
                .map_err(RuntimeError::io("couldn't mark the write-back")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(RuntimeError::io("couldn't mark the write-back")(error)),
        }
    }

    /// Deletes the stage and its record, as when the run ends.
    pub fn delete(self) -> Result<(), RuntimeError> {
        remove_any(&self.root).map_err(RuntimeError::io("couldn't remove the stage"))?;
        for name in std::fs::read_dir(&self.run)
            .map_err(RuntimeError::io("couldn't remove the stage"))?
            .flatten()
            .map(|entry| entry.file_name())
        {
            let Some(text) = name.to_str() else { continue };
            if text.starts_with("stage.") || text == WRITING_BACK {
                std::fs::remove_file(self.run.join(&name))
                    .map_err(RuntimeError::io("couldn't remove the stage"))?;
            }
        }
        Ok(())
    }

    fn commit(&mut self, ops: Vec<Op>) -> Result<(), RuntimeError> {
        self.record
            .commit(ops)
            .map_err(RuntimeError::io("couldn't write the stage's record"))
    }
}

/// How [`stage_one`] treats the staged path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    /// Nothing is there yet.
    Fresh,
    /// A sync staged it before a quit and didn't record it: keep it when
    /// it holds the workspace's bytes.
    Adopt,
    /// The workspace copy changed: stage it again.
    Refresh,
}

/// Stages the file at `source` as `staged` and returns its entry, or none
/// when an adopted file differs from the workspace's.
fn stage_one(source: &Path, staged: &Path, job: Job) -> io::Result<Option<Entry>> {
    if let Some(parent) = staged.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let source_stamp = match job {
        Job::Fresh => clone_file(source, staged)?,
        Job::Adopt => {
            let stamp = facts(source)?;
            if stamp.kind != Kind::File || revision(source)? != revision(staged)? {
                return Ok(None);
            }
            stamp.stamp
        }
        Job::Refresh => {
            let name = staged
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let temporary = staged.with_file_name(format!(".{name}.noura-staging"));
            let _ = std::fs::remove_file(&temporary);
            let stamp = clone_file(source, &temporary)?;
            std::fs::rename(&temporary, staged)
                .inspect_err(|_| {
                    let _ = std::fs::remove_file(&temporary);
                })
                .map(|()| stamp)?
        }
    };
    let found = facts(staged)?;
    Ok(Some(Entry {
        revision: revision(staged)?,
        staged: found.stamp,
        source: Some(source_stamp),
    }))
}

/// Writes `bytes` to `path` in place of whatever is there.
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    remove_any(path)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)
}

/// Removes whatever is at `path`, a folder with everything in it, never
/// following a symlink.
fn remove_any(path: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// `relative`, a workspace path with `/` between its parts, as a path
/// that can't leave the stage.
fn relative_path(relative: &str) -> Result<PathBuf, RuntimeError> {
    let invalid = || RuntimeError::Io {
        context: "a workspace path isn't valid in the stage",
        source: io::Error::from(io::ErrorKind::InvalidInput),
    };
    let mut path = PathBuf::new();
    for part in relative.split('/') {
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.contains('\0')
            || (cfg!(windows) && (part.contains('\\') || part.contains(':')))
        {
            return Err(invalid());
        }
        path.push(part);
    }
    if path
        .components()
        .any(|part| !matches!(part, std::path::Component::Normal(_)))
    {
        return Err(invalid());
    }
    Ok(path)
}

/// Runs `work` over `items` on up to eight threads, in order.
fn parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |count| count.get())
        .min(8);
    if threads == 1 || items.len() < 32 {
        return items.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut done = Vec::new();
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(at) else { break };
                    done.push((at, work(item)));
                }
                if let Ok(mut results) = results.lock() {
                    results.extend(done);
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap_or_default();
    results.sort_by_key(|(at, _)| *at);
    results.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use super::relative_path;

    #[test]
    fn workspace_paths_stay_in_the_stage() {
        assert!(relative_path("Notes/Plan.md").is_ok());
        for bad in ["", "/etc", "a//b", "../x", "a/../b", "./a", "a/\0"] {
            assert!(relative_path(bad).is_err(), "{bad:?}");
        }
    }
}
