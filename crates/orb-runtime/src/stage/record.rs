//! The stage's record: each staged file's revision and stamps, the
//! staged folders, the changes held for an approval and the paths
//! commands may write. A snapshot in `stage.json` and the changes since
//! in `stage.<generation>.log`, one JSON line each, synced before a call
//! returns. Each snapshot starts a new generation, so a log a quit left
//! behind beside a newer snapshot is never read again.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::files::Stamp;

pub(super) const SNAPSHOT: &str = "stage.json";

fn log_name(generation: u64) -> String {
    format!("stage.{generation}.log")
}

/// How many lines the log may hold before the snapshot takes them in.
const COMPACT_AFTER: usize = 2048;

const VERSION: u32 = 1;

/// What the stage holds of one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    /// The BLAKE3 revision of the staged bytes, which the workspace held
    /// when they were staged or written back.
    pub revision: String,
    /// The staged copy's stamp then.
    pub staged: Stamp,
    /// The workspace file's stamp then, or none when unknown, as after a
    /// write-back, which the next refresh settles by revision.
    pub source: Option<Stamp>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct State {
    pub version: u32,
    /// Names the log that follows this snapshot.
    pub generation: u64,
    /// Paths commands may write, relative to the stage; `""` is all of it.
    pub writable: Vec<String>,
    pub files: BTreeMap<String, Entry>,
    pub folders: BTreeSet<String>,
    /// Changes waiting for an approval, by path, with the caller's reason.
    pub held: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Op {
    Put { path: String, entry: Entry },
    Drop { path: String },
    Folder { path: String },
    DropFolder { path: String },
    Hold { path: String, why: String },
    Release { path: String },
    Writable { paths: Vec<String> },
}

impl State {
    fn apply(&mut self, op: Op) {
        match op {
            Op::Put { path, entry } => {
                self.files.insert(path, entry);
            }
            Op::Drop { path } => {
                self.files.remove(&path);
            }
            Op::Folder { path } => {
                self.folders.insert(path);
            }
            Op::DropFolder { path } => {
                self.folders.remove(&path);
            }
            Op::Hold { path, why } => {
                self.held.insert(path, why);
            }
            Op::Release { path } => {
                self.held.remove(&path);
            }
            Op::Writable { paths } => self.writable = paths,
        }
    }
}

/// The record of one stage, in the run's folder.
pub(super) struct Record {
    folder: PathBuf,
    pub state: State,
    lines: usize,
}

impl Record {
    /// Reads the record in `folder`. `Ok(None)` when there is none, or
    /// when its snapshot can't be read: the stage then starts again.
    pub fn load(folder: &Path) -> io::Result<Option<Self>> {
        let snapshot = match std::fs::read(folder.join(SNAPSHOT)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let Ok(mut state) = serde_json::from_slice::<State>(&snapshot) else {
            tracing::warn!("the stage's record couldn't be read; staging again");
            return Ok(None);
        };
        if state.version != VERSION {
            return Ok(None);
        }
        if let Some(previous) = state.generation.checked_sub(1) {
            let _ = std::fs::remove_file(folder.join(log_name(previous)));
        }
        let mut lines = 0;
        match File::open(folder.join(log_name(state.generation))) {
            Ok(log) => {
                for line in io::BufReader::new(log).lines() {
                    let line = line?;
                    // A line a quit cut short was never synced, so the
                    // change it names wasn't reported done.
                    let Ok(op) = serde_json::from_str::<Op>(&line) else {
                        break;
                    };
                    state.apply(op);
                    lines += 1;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        Ok(Some(Self {
            folder: folder.to_owned(),
            state,
            lines,
        }))
    }

    /// An empty record in `folder`, on disk before this returns.
    pub fn create(folder: &Path, writable: Vec<String>) -> io::Result<Self> {
        let mut record = Self {
            folder: folder.to_owned(),
            state: State {
                version: VERSION,
                writable,
                ..State::default()
            },
            lines: 0,
        };
        record.compact()?;
        Ok(record)
    }

    /// Applies `ops` and logs them, synced, before it returns.
    pub fn commit(&mut self, ops: Vec<Op>) -> io::Result<()> {
        if ops.is_empty() {
            return Ok(());
        }
        let mut text = String::new();
        for op in &ops {
            text.push_str(&serde_json::to_string(op).map_err(io::Error::other)?);
            text.push('\n');
        }
        let count = ops.len();
        for op in ops {
            self.state.apply(op);
        }
        if self.lines + count > COMPACT_AFTER {
            return self.compact();
        }
        let mut log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.folder.join(log_name(self.state.generation)))?;
        log.write_all(text.as_bytes())?;
        log.sync_all()?;
        if self.lines == 0 {
            sync_folder(&self.folder)?;
        }
        self.lines += count;
        Ok(())
    }

    /// Writes the whole state as the snapshot and empties the log.
    pub fn compact(&mut self) -> io::Result<()> {
        let old = self.state.generation;
        self.state.generation = old + 1;
        let bytes = serde_json::to_vec(&self.state).map_err(io::Error::other)?;
        let temporary = self.folder.join(format!("{SNAPSHOT}.tmp"));
        {
            let mut file = File::create(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        std::fs::rename(&temporary, self.folder.join(SNAPSHOT))?;
        sync_folder(&self.folder)?;
        match std::fs::remove_file(self.folder.join(log_name(old))) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        self.lines = 0;
        Ok(())
    }
}

/// Makes the names in `folder` durable. Windows syncs names with the
/// files themselves.
pub(super) fn sync_folder(folder: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        File::open(folder)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = folder;
        Ok(())
    }
}
