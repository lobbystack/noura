//! The client journal (docs/workspace-format/sync-v2.md §15): this device's
//! sync state for one folder, in ordinary files under
//! `.noura/sync/<device-id>/`, never only in SQLite and never uploaded.
//!
//! Each journal file carries a BLAKE3 keyed hash under the journal key the
//! credential store keeps, over the file's name and its bytes, so a file
//! that another program changed, or one copied in from another journal
//! file, fails. The client takes a lock on its own journal while the app
//! runs and ignores a journal named for another device. The review store
//! of conflict branches and held local versions sits beside it, as plain
//! copies of the files, which the journal names with their revisions.

use std::io::Write;
use std::path::{Path, PathBuf};

use local_core::SyncCredentials;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sync_protocol::crypto::keyed_hash;
use sync_protocol::types::{Digest, Id, SecretKey};

use super::SyncError;
use super::account_heads::journal_key;

/// The folder every device's journal lives in, under the workspace root.
pub const JOURNALS: &str = ".noura/sync";
/// The journal's state file.
pub const STATE_FILE: &str = "journal.json";
/// The folder of the state file's parts, which it pins by their keyed
/// hashes, so a save writes what changed rather than the whole state.
pub const STATE_PARTS: &str = "state-parts";
/// The file that names the domains whose page may have written files the
/// state file doesn't map yet (§15).
pub const APPLYING_FILE: &str = "applying.json";
/// The folder of conflict branches inside a journal (§16).
pub const CONFLICTS: &str = "conflicts";
/// The folder of held local versions inside a journal (§15).
pub const HELD: &str = "held";
/// The folder of downloaded attachments inside a journal, which sync
/// checks there before it writes them into the workspace (§21).
pub const DOWNLOADS: &str = "downloads";
/// The folder an earlier journal's review store moves to when you connect a
/// folder again (§15).
pub const ARCHIVE: &str = "archive";
const LOCK_FILE: &str = "lock";
/// The folder of the text-mode notes' journal files, in one folder for
/// each replica, so a rebuilt journal never reads those of the one before.
pub const NOTE_LOGS: &str = "notes";
/// How the name of a note's journal file started in 0.7.1, which wrote it
/// whole at each save.
pub const WHOLE_NOTES: &str = "text-";
/// Binds a journal file's keyed hash to journal files.
const MAC_CONTEXT: &[u8] = b"noura.sync.v2 journal file\0";

/// Why a journal can't be read.
#[derive(Debug, thiserror::Error)]
pub enum JournalError {
    /// A journal file's keyed hash fails, or it doesn't parse: the client
    /// refuses it and syncs the folder as after a lost journal.
    #[error("a journal file failed its check")]
    Refused,
    /// Another copy of the app holds this journal.
    #[error("another Noura window or app syncs this folder")]
    Locked,
    /// The workspace's folder went away, or another one took its place.
    #[error("Noura can't find this workspace's folder.")]
    Gone,
    /// The disk failed.
    #[error("the journal can't be read or written: {0}")]
    Io(String),
}

impl From<JournalError> for SyncError {
    fn from(error: JournalError) -> Self {
        match error {
            JournalError::Refused => SyncError::Check("sync_journal_rollback"),
            JournalError::Locked | JournalError::Gone => SyncError::Invalid(error.to_string()),
            JournalError::Io(_) => SyncError::Invalid(error.to_string()),
        }
    }
}

fn io(error: impl std::fmt::Display) -> JournalError {
    JournalError::Io(error.to_string())
}

/// The folder of `device`'s journal in the workspace at `root`.
pub fn folder(root: &Path, device: &Id) -> PathBuf {
    root.join(JOURNALS).join(device.to_hex())
}

/// The devices whose journals sit in the workspace at `root`, other than
/// `device`: the client ignores them (§15).
pub fn other_journals(root: &Path, device: &Id) -> Vec<String> {
    let own = device.to_hex();
    let Ok(entries) = std::fs::read_dir(root.join(JOURNALS)) else {
        return Vec::new();
    };
    let mut found: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
        .filter(|name| name.len() == 32 && Id::from_hex(name).is_some() && *name != own)
        .collect();
    found.sort();
    found
}

/// Where a journal file that grows by its changes ends.
#[derive(Clone, Copy, Debug)]
pub struct LogEnd {
    /// The keyed hash of its last line.
    mac: Digest,
    /// The bytes of its start, before any change.
    start: u64,
    length: u64,
    /// Whether it ends in a whole line.
    whole: bool,
}

impl LogEnd {
    /// The bytes of the file's start.
    pub fn start(&self) -> u64 {
        self.start
    }

    /// The bytes of the changes after it.
    pub fn appended(&self) -> u64 {
        self.length - self.start
    }

    /// Whether the file ends in a whole line.
    pub fn whole(&self) -> bool {
        self.whole
    }
}

/// What binds a change to the file `name` and to the line before it, whose
/// keyed hash is `mac`.
fn after(name: &str, mac: &Digest) -> String {
    format!("{name}+{}", mac.to_hex())
}

/// One device's journal of one folder, locked while it's open.
pub struct Journal {
    dir: PathBuf,
    key: SecretKey,
    _lock: JournalLock,
}

impl std::fmt::Debug for Journal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Journal")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

#[cfg(all(unix, any(target_os = "ios", test)))]
mod open_journals {
    use std::collections::HashMap;
    use std::os::unix::fs::MetadataExt;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Mutex, OnceLock};

    use super::{JournalError, io};

    type LockId = (u64, u64);

    fn open() -> &'static Mutex<HashMap<LockId, u64>> {
        static OPEN: OnceLock<Mutex<HashMap<LockId, u64>>> = OnceLock::new();
        OPEN.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn next_token() -> u64 {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }

    /// An open journal held in this process, keyed by the lock file's device
    /// and inode so another path to the same folder can't open it twice.
    pub(super) struct OpenJournal {
        key: LockId,
        token: u64,
        released: AtomicBool,
    }

    impl OpenJournal {
        pub(super) fn acquire(file: &std::fs::File) -> Result<Self, JournalError> {
            let metadata = file.metadata().map_err(io)?;
            let key = (metadata.dev(), metadata.ino());
            let mut journals = open().lock().unwrap_or_else(|error| error.into_inner());
            if journals.contains_key(&key) {
                return Err(JournalError::Locked);
            }
            let token = next_token();
            journals.insert(key, token);
            Ok(Self {
                key,
                token,
                released: AtomicBool::new(false),
            })
        }

        pub(super) fn release(&self) {
            if self.released.swap(true, Ordering::SeqCst) {
                return;
            }
            let mut journals = open().lock().unwrap_or_else(|error| error.into_inner());
            if journals.get(&self.key) == Some(&self.token) {
                journals.remove(&self.key);
            }
        }
    }

    impl Drop for OpenJournal {
        fn drop(&mut self) {
            self.release();
        }
    }
}

/// The journal's lock. On a phone the process keeps the list itself; a file
/// lock held across suspension makes iOS end Noura. Elsewhere, and on the
/// desktop, the operating system locks the file.
struct JournalLock {
    #[cfg(all(unix, any(target_os = "ios", test)))]
    open: open_journals::OpenJournal,
    file: std::fs::File,
}

impl JournalLock {
    fn acquire(file: std::fs::File) -> Result<Self, JournalError> {
        #[cfg(all(unix, any(target_os = "ios", test)))]
        {
            let open = open_journals::OpenJournal::acquire(&file)?;
            Ok(Self { open, file })
        }
        #[cfg(not(all(unix, any(target_os = "ios", test))))]
        {
            match file.try_lock() {
                Ok(()) => Ok(Self { file }),
                Err(std::fs::TryLockError::WouldBlock) => Err(JournalError::Locked),
                Err(std::fs::TryLockError::Error(error)) => Err(io(error)),
            }
        }
    }

    fn is_same_file(&self, there: &std::fs::Metadata) -> bool {
        self.file
            .metadata()
            .is_ok_and(|opened| is_same_file(&opened, there))
    }

    fn release(&self) {
        #[cfg(all(unix, any(target_os = "ios", test)))]
        self.open.release();
        #[cfg(not(all(unix, any(target_os = "ios", test))))]
        {
            let _ = self.file.unlock();
        }
    }
}

impl Journal {
    /// Opens `device`'s journal in the workspace at `root`, creating its
    /// folder, and takes its lock. Another holder of the lock, such as a
    /// second copy of the app, gets [`JournalError::Locked`].
    pub fn open(
        root: &Path,
        device: &Id,
        credentials: &dyn SyncCredentials,
    ) -> Result<Self, SyncError> {
        let key = journal_key(credentials, device)?;
        if !root.is_dir() {
            return Err(JournalError::Gone.into());
        }
        let dir = folder(root, device);
        std::fs::create_dir_all(&dir).map_err(io)?;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join(LOCK_FILE))
            .map_err(io)?;
        let lock = JournalLock::acquire(lock)?;
        Ok(Self {
            dir,
            key,
            _lock: lock,
        })
    }

    /// Fails unless the journal's folder still is the one this opened: a
    /// write would make a folder that moved away again, or change the
    /// journal of the workspace that took its place.
    pub fn ensure_here(&self) -> Result<(), JournalError> {
        let here = match std::fs::metadata(self.dir.join(LOCK_FILE)) {
            Ok(there) => self._lock.is_same_file(&there),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => self.dir.is_dir(),
            Err(_) => false,
        };
        if here {
            Ok(())
        } else {
            Err(JournalError::Gone)
        }
    }

    /// Where the files this device downloads wait, in the journal's folder.
    pub fn downloads(&self) -> Result<PathBuf, JournalError> {
        self.ensure_here()?;
        Ok(self.dir.join(DOWNLOADS))
    }

    /// The journal's folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Whether the journal holds a state file.
    pub fn exists(&self) -> bool {
        self.dir.join(STATE_FILE).exists()
    }

    /// Reads the journal file `name`, or `None` when there is none. A file
    /// whose keyed hash fails, or that doesn't parse, is refused.
    pub fn read<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, JournalError> {
        Ok(self.read_keyed(name)?.map(|(value, _)| value))
    }

    /// [`Journal::read`], with the file's keyed hash, which a file that
    /// pins this one compares with the hash it recorded.
    pub fn read_keyed<T: DeserializeOwned>(
        &self,
        name: &str,
    ) -> Result<Option<(T, Digest)>, JournalError> {
        let bytes = match std::fs::read(self.dir.join(name)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io(error)),
        };
        let split = bytes
            .iter()
            .position(|b| *b == b'\n')
            .ok_or(JournalError::Refused)?;
        let (mac, json) = (&bytes[..split], &bytes[split + 1..]);
        let mac = std::str::from_utf8(mac)
            .ok()
            .and_then(Digest::from_hex)
            .ok_or(JournalError::Refused)?;
        if self.mac(name, json) != mac {
            return Err(JournalError::Refused);
        }
        serde_json::from_slice(json)
            .map(|value| Some((value, mac)))
            .map_err(|_| JournalError::Refused)
    }

    /// Writes the journal file `name`, with its keyed hash, durably: the
    /// bytes and the folder entry are on disk before this returns.
    pub fn write<T: Serialize>(&self, name: &str, value: &T) -> Result<(), JournalError> {
        self.write_keyed(name, value).map(|_| ())
    }

    /// [`Journal::write`], returning the file's keyed hash and its length.
    pub fn write_keyed<T: Serialize>(
        &self,
        name: &str,
        value: &T,
    ) -> Result<(Digest, u64), JournalError> {
        let json = serde_json::to_vec(value).map_err(io)?;
        self.write_json(name, &json)
    }

    /// Writes `json`, which a caller serialized, as the journal file `name`,
    /// as [`Journal::write_keyed`] does.
    pub fn write_json(&self, name: &str, json: &[u8]) -> Result<(Digest, u64), JournalError> {
        #[cfg(feature = "test-hooks")]
        let started = std::time::Instant::now();
        let mac = self.mac(name, json);
        let mut bytes = mac.to_hex().into_bytes();
        bytes.push(b'\n');
        bytes.extend_from_slice(json);
        self.ensure_here()?;
        durable_write(&self.dir.join(name), &bytes)?;
        #[cfg(feature = "test-hooks")]
        stats::count(name, bytes.len(), started.elapsed());
        Ok((mac, bytes.len() as u64))
    }

    /// Writes `value` whole as the journal file `name`, as
    /// [`Journal::write`] does, for [`Journal::append_log`] to add to: it
    /// ends in a newline, so a torn change can't touch the line before it.
    pub fn start_log<T: Serialize>(&self, name: &str, value: &T) -> Result<LogEnd, JournalError> {
        #[cfg(feature = "test-hooks")]
        let started = std::time::Instant::now();
        let json = serde_json::to_vec(value).map_err(io)?;
        let mac = self.mac(name, &json);
        let bytes = [mac.to_hex().as_bytes(), b"\n", &json, b"\n"].concat();
        self.ensure_here()?;
        durable_write(&self.dir.join(name), &bytes)?;
        #[cfg(feature = "test-hooks")]
        stats::count(name, bytes.len(), started.elapsed());
        let length = bytes.len() as u64;
        Ok(LogEnd {
            mac,
            start: length,
            length,
            whole: true,
        })
    }

    /// Adds `change` to the end of the journal file `name`, durably, unless
    /// the file isn't what `end` says: then it does nothing and returns
    /// `false`, and the caller writes the file whole.
    ///
    /// Each change is a line that carries a keyed hash over the one before
    /// it, so no line can move, change or go missing from the middle.
    pub fn append_log<T: Serialize>(
        &self,
        name: &str,
        end: &mut LogEnd,
        change: &T,
    ) -> Result<bool, JournalError> {
        #[cfg(feature = "test-hooks")]
        let started = std::time::Instant::now();
        let json = serde_json::to_vec(change).map_err(io)?;
        let mac = self.mac(&after(name, &end.mac), &json);
        let line = [mac.to_hex().as_bytes(), b" ", &json, b"\n"].concat();
        self.ensure_here()?;
        let Ok(mut file) = std::fs::OpenOptions::new()
            .append(true)
            .open(self.dir.join(name))
        else {
            return Ok(false);
        };
        if !end.whole || file.metadata().map_err(io)?.len() != end.length {
            return Ok(false);
        }
        // Until the disk has all of it, the file may end in part of a line.
        end.whole = false;
        file.write_all(&line).map_err(io)?;
        file.sync_all().map_err(io)?;
        end.whole = true;
        end.mac = mac;
        end.length += line.len() as u64;
        #[cfg(feature = "test-hooks")]
        stats::count(name, line.len(), started.elapsed());
        Ok(true)
    }

    /// Reads the journal file `name` with every change
    /// [`Journal::append_log`] added, or `None` when there is none.
    ///
    /// A power cut can leave part of the last line. No save returned for
    /// that line, so it's dropped; any other line whose hash fails refuses
    /// the file.
    #[allow(clippy::type_complexity)]
    pub fn read_log<T: DeserializeOwned, C: DeserializeOwned>(
        &self,
        name: &str,
    ) -> Result<Option<(T, Vec<C>, LogEnd)>, JournalError> {
        let bytes = match std::fs::read(self.dir.join(name)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io(error)),
        };
        let mut lines = bytes.split(|b| *b == b'\n');
        // What follows the last newline: nothing, unless a save was cut. A
        // file 0.7.1 wrote ends in its start.
        let tail = lines.next_back().ok_or(JournalError::Refused)?;
        let digest = |hex: &[u8]| std::str::from_utf8(hex).ok().and_then(Digest::from_hex);
        let mut mac = lines.next().and_then(digest).ok_or(JournalError::Refused)?;
        let (start, older) = lines.next().map_or((tail, true), |start| (start, false));
        if self.mac(name, start) != mac {
            return Err(JournalError::Refused);
        }
        let value = serde_json::from_slice(start).map_err(|_| JournalError::Refused)?;
        let start = (mac.to_hex().len() + start.len() + 2) as u64;
        let (mut length, mut whole) = (start, !older && tail.is_empty());
        let mut changes = Vec::new();
        let mut lines = lines.peekable();
        while let Some(line) = lines.next() {
            let read = line
                .iter()
                .position(|b| *b == b' ')
                .and_then(|split| Some((digest(&line[..split])?, &line[split + 1..])))
                .filter(|(given, json)| self.mac(&after(name, &mac), json) == *given);
            match read {
                Some((given, json)) => {
                    changes.push(serde_json::from_slice(json).map_err(|_| JournalError::Refused)?);
                    mac = given;
                    length += 1 + line.len() as u64;
                }
                None if tail.is_empty() && lines.peek().is_none() => whole = false,
                None => return Err(JournalError::Refused),
            }
        }
        let end = LogEnd {
            mac,
            start,
            length,
            whole,
        };
        Ok(Some((value, changes, end)))
    }

    /// Removes the journal file `name`, when it exists, and returns once the
    /// disk no longer lists it.
    pub fn remove_durably(&self, name: &str) -> Result<(), JournalError> {
        self.ensure_here()?;
        let path = self.dir.join(name);
        match std::fs::remove_file(&path) {
            Ok(()) => sync_folder(&path),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(io(error)),
        }
    }

    /// Removes the journal file `name`, when it exists.
    pub fn remove(&self, name: &str) {
        if self.ensure_here().is_ok() {
            let _ = std::fs::remove_file(self.dir.join(name));
        }
    }

    fn mac(&self, name: &str, json: &[u8]) -> Digest {
        let mut input = Vec::with_capacity(MAC_CONTEXT.len() + name.len() + 1 + json.len());
        input.extend_from_slice(MAC_CONTEXT);
        input.extend_from_slice(name.as_bytes());
        input.push(0);
        input.extend_from_slice(json);
        keyed_hash(&self.key, &input)
    }

    /// Keeps `bytes` in the review store at `relative`, such as
    /// `conflicts/<rid>/<digest>`, as a plain copy of the file.
    pub fn keep(&self, relative: &str, bytes: &[u8]) -> Result<(), JournalError> {
        self.ensure_here()?;
        let path = self.dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        #[cfg(feature = "test-hooks")]
        stats::wrote("text/<note>/<edit>", bytes.len());
        durable_write(&path, bytes)
    }

    /// Keeps `bytes`, which hash to `revision`, at `relative` without
    /// waiting for the disk's own cache. They count as kept only once
    /// [`Journal::flush`] returns, so nothing may name them before then. A
    /// crash can leave the file cut short: [`Journal::kept`] refuses it, and
    /// keeping the same bytes again writes it anew.
    pub fn keep_unflushed(
        &self,
        relative: &str,
        revision: &Digest,
        bytes: &[u8],
    ) -> Result<(), JournalError> {
        self.ensure_here()?;
        let path = self.dir.join(relative);
        if self.kept(relative, revision).is_ok() {
            // An earlier attempt may have stopped before the disk had it.
            // Windows syncs only a file that is open for writing.
            let file = std::fs::OpenOptions::new().write(true).open(&path);
            return hand_to_disk(&file.map_err(io)?);
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(io(error)),
            _ => {}
        }
        #[cfg(feature = "test-hooks")]
        stats::wrote("text/<note>/<edit>", bytes.len());
        let mut file = std::fs::File::create_new(&path).map_err(io)?;
        file.write_all(bytes).map_err(io)?;
        hand_to_disk(&file)
    }

    /// Waits until everything [`Journal::keep_unflushed`] kept beside
    /// `relative` is on disk, with its folder entries.
    pub fn flush(&self, relative: &str) -> Result<(), JournalError> {
        let path = self.dir.join(relative);
        // The folder itself may be new, so its own entry goes first.
        #[cfg(unix)]
        if let Some(above) = path.parent().and_then(Path::parent) {
            hand_to_disk(&std::fs::File::open(above).map_err(io)?)?;
        }
        sync_folder(&path)
    }

    /// The bytes the review store keeps at `relative`, when they still have
    /// `revision`; a copy another program changed is refused.
    pub fn kept(&self, relative: &str, revision: &Digest) -> Result<Vec<u8>, JournalError> {
        let bytes = std::fs::read(self.dir.join(relative)).map_err(io)?;
        if sync_protocol::crypto::hash(&bytes) != *revision {
            return Err(JournalError::Refused);
        }
        Ok(bytes)
    }

    /// Keeps the bytes `write` produces at `relative` in the journal folder,
    /// through a temporary file that is on disk, with its folder entry,
    /// before this returns, so a large file streams through without sitting
    /// in memory.
    pub fn keep_with<T, E: From<JournalError>>(
        &self,
        relative: &str,
        write: impl FnOnce(&mut dyn Write) -> Result<T, E>,
    ) -> Result<T, E> {
        self.ensure_here()?;
        let path = self.dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        let mut file = atomic_write_file::AtomicWriteFile::open(&path).map_err(io)?;
        let value = {
            let mut buffered = std::io::BufWriter::with_capacity(1 << 16, &mut file);
            let value = write(&mut buffered)?;
            buffered.flush().map_err(io)?;
            value
        };
        file.sync_all().map_err(io)?;
        file.commit().map_err(io)?;
        sync_folder(&path)?;
        Ok(value)
    }

    /// Keeps a copy of the file at `source` in the review store at
    /// `relative`, streaming it, when its bytes hash to `revision`; a file
    /// that changed meanwhile is refused and nothing is kept.
    pub fn keep_file(
        &self,
        relative: &str,
        source: &Path,
        revision: &Digest,
    ) -> Result<(), JournalError> {
        self.ensure_here()?;
        let path = self.dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        let mut reader = std::fs::File::open(source).map_err(io)?;
        let mut file = atomic_write_file::AtomicWriteFile::open(&path).map_err(io)?;
        let mut hasher = blake3::Hasher::new();
        let mut buffer = vec![0u8; 1 << 16];
        loop {
            let n = std::io::Read::read(&mut reader, &mut buffer).map_err(io)?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
            file.write_all(&buffer[..n]).map_err(io)?;
        }
        if Digest(*hasher.finalize().as_bytes()) != *revision {
            return Err(JournalError::Refused);
        }
        file.sync_all().map_err(io)?;
        file.commit().map_err(io)?;
        sync_folder(&path)
    }

    /// The path of the review store's copy at `relative`, when it still has
    /// `revision`, hashed as it streams; a copy another program changed is
    /// refused.
    pub fn kept_path(&self, relative: &str, revision: &Digest) -> Result<PathBuf, JournalError> {
        let path = self.dir.join(relative);
        if hash_file(&path).map_err(io)? != *revision {
            return Err(JournalError::Refused);
        }
        Ok(path)
    }

    /// Removes the review store's copy at `relative`, once you chose.
    pub fn forget(&self, relative: &str) {
        if self.ensure_here().is_err() {
            return;
        }
        let path = self.dir.join(relative);
        let _ = std::fs::remove_file(&path);
        if let Some(parent) = path.parent()
            && parent != self.dir
        {
            let _ = std::fs::remove_dir(parent);
        }
    }

    /// Removes the folder at `relative` and everything in it.
    pub fn forget_folder(&self, relative: &str) {
        if self.ensure_here().is_ok() {
            let _ = std::fs::remove_dir_all(self.dir.join(relative));
        }
    }

    /// The names of the journal's own files that start with `prefix`.
    pub fn names_with(&self, prefix: &str) -> Vec<String> {
        self.names_in("", prefix)
    }

    /// The names in the journal's folder `folder` that start with `prefix`.
    pub fn names_in(&self, folder: &str, prefix: &str) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.dir.join(folder)) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.starts_with(prefix))
            .collect()
    }

    /// Lets go of the journal's lock, for a folder that starts a new
    /// journal while this one's holder stays alive.
    pub fn release(&self) {
        self._lock.release();
    }

    /// Moves this journal's review store aside to
    /// `.noura/sync/archive/<replica>/`, and removes the rest of the
    /// journal, as connecting a folder again does (§15). Returns the
    /// archive's folder.
    pub fn archive(&self, replica: &Id) -> Result<PathBuf, JournalError> {
        self.ensure_here()?;
        let journals = self
            .dir
            .parent()
            .map(Path::to_owned)
            .ok_or_else(|| JournalError::Io("the journal has no folder above it".into()))?;
        let archive = journals.join(ARCHIVE).join(replica.to_hex());
        std::fs::create_dir_all(&archive).map_err(io)?;
        for review in [CONFLICTS, HELD] {
            let from = self.dir.join(review);
            if from.exists() {
                let to = archive.join(review);
                if to.exists() {
                    std::fs::remove_dir_all(&to).map_err(io)?;
                }
                std::fs::rename(&from, &to).map_err(io)?;
            }
        }
        let _ = std::fs::remove_file(self.dir.join(STATE_FILE));
        let _ = std::fs::remove_dir_all(self.dir.join(STATE_PARTS));
        let _ = std::fs::remove_file(self.dir.join(APPLYING_FILE));
        let _ = std::fs::remove_dir_all(self.dir.join(NOTE_LOGS));
        for name in self.names_with(WHOLE_NOTES) {
            self.remove(&name);
        }
        Ok(archive)
    }
}

/// What this process's journal writes cost, for the scale test's report:
/// each count covers every journal of the process.
#[cfg(feature = "test-hooks")]
pub mod stats {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    /// The writes of one kind of journal file.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Writes {
        /// How many writes.
        pub count: u64,
        /// Their bytes in all.
        pub bytes: u64,
        /// The largest write's bytes.
        pub largest: u64,
        /// Their time in all, serializing, hashing and syncing.
        pub nanos: u64,
        /// The longest write's time.
        pub longest_nanos: u64,
    }

    struct Counter([AtomicU64; 5]);

    impl Counter {
        const fn new() -> Self {
            Self([const { AtomicU64::new(0) }; 5])
        }

        fn add(&self, bytes: u64, nanos: u64) {
            self.0[0].fetch_add(1, Ordering::Relaxed);
            self.0[1].fetch_add(bytes, Ordering::Relaxed);
            self.0[2].fetch_max(bytes, Ordering::Relaxed);
            self.0[3].fetch_add(nanos, Ordering::Relaxed);
            self.0[4].fetch_max(nanos, Ordering::Relaxed);
        }

        fn read(&self) -> Writes {
            let [count, bytes, largest, nanos, longest_nanos] =
                std::array::from_fn(|i| self.0[i].load(Ordering::Relaxed));
            Writes {
                count,
                bytes,
                largest,
                nanos,
                longest_nanos,
            }
        }
    }

    /// The writes and bytes of each kind of file, whatever wrote it.
    static KINDS: std::sync::Mutex<std::collections::BTreeMap<&'static str, (u64, u64)>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());

    /// Counts one write of `bytes` bytes to a file of `kind`.
    pub(crate) fn wrote(kind: &'static str, bytes: usize) {
        let mut kinds = KINDS.lock().unwrap_or_else(|p| p.into_inner());
        let (count, total) = kinds.entry(kind).or_default();
        *count += 1;
        *total += bytes as u64;
    }

    /// Takes the writes and bytes of each kind of file since the last call.
    pub fn take_kinds() -> std::collections::BTreeMap<&'static str, (u64, u64)> {
        std::mem::take(&mut KINDS.lock().unwrap_or_else(|p| p.into_inner()))
    }

    static STATE: Counter = Counter::new();
    static PARTS: Counter = Counter::new();
    static OTHER: Counter = Counter::new();
    static SAVES: Counter = Counter::new();

    /// Counts one whole save of a folder's state, from its first hash to
    /// its state file.
    pub(crate) fn saved(took: Duration) {
        SAVES.add(0, took.as_nanos() as u64);
    }

    pub(super) fn count(name: &str, bytes: usize, took: Duration) {
        wrote(
            if name == super::STATE_FILE {
                "state.json"
            } else if name.starts_with(super::STATE_PARTS) {
                "state/<n>.json"
            } else if name.starts_with(super::NOTE_LOGS) {
                "notes/<note>.log"
            } else if name == super::APPLYING_FILE {
                "applying.json"
            } else {
                "other"
            },
            bytes,
        );
        let counter = if name == super::STATE_FILE {
            &STATE
        } else if name.starts_with(super::STATE_PARTS) {
            &PARTS
        } else {
            &OTHER
        };
        counter.add(bytes as u64, took.as_nanos() as u64);
    }

    /// The writes of the state file, of its parts, and of every other
    /// journal file, then the whole saves of folders' states.
    pub fn read() -> [Writes; 4] {
        [STATE.read(), PARTS.read(), OTHER.read(), SAVES.read()]
    }
}

/// Writes `bytes` to `path` through a temporary file, then syncs the file
/// and the folder that holds it.
pub(crate) fn durable_write(path: &Path, bytes: &[u8]) -> Result<(), JournalError> {
    if let Some(parent) = path.parent() {
        make_folder(parent)?;
    }
    let mut file = atomic_write_file::AtomicWriteFile::open(path).map_err(io)?;
    file.write_all(bytes).map_err(io)?;
    // This syncs the file before it takes the name.
    file.commit().map_err(io)?;
    sync_folder(path)
}

/// Creates `folder` and the folders above it that are missing, and syncs
/// the one that holds each, so a power cut can't take a new folder with
/// what it holds.
fn make_folder(folder: &Path) -> Result<(), JournalError> {
    if folder.is_dir() {
        return Ok(());
    }
    if let Some(above) = folder.parent() {
        make_folder(above)?;
    }
    match std::fs::create_dir(folder) {
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => Err(io(error)),
        _ => sync_folder(folder),
    }
}

/// Whether both are one file. Windows lets nobody move a folder while a file
/// in it is open, so there the path still names the one that was opened.
fn is_same_file(left: &std::fs::Metadata, right: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        left.dev() == right.dev() && left.ino() == right.ino()
    }
    #[cfg(not(unix))]
    {
        left.is_file() && right.is_file()
    }
}

/// Hands a file's bytes to the disk. On macOS they may still sit in the
/// disk's own cache, which syncing any file or folder after them empties;
/// elsewhere they are on disk.
fn hand_to_disk(file: &std::fs::File) -> Result<(), JournalError> {
    #[cfg(target_vendor = "apple")]
    return rustix::fs::fsync(file).map_err(io);
    #[cfg(not(target_vendor = "apple"))]
    file.sync_all().map_err(io)
}

/// Syncs the folder that holds `path`, so its entry is on disk.
fn sync_folder(path: &Path) -> Result<(), JournalError> {
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        std::fs::File::open(parent)
            .and_then(|folder| folder.sync_all())
            .map_err(io)?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// The BLAKE3 hash of the file at `path`, read as it streams.
pub(crate) fn hash_file(path: &Path) -> std::io::Result<Digest> {
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(std::fs::File::open(path)?)?;
    Ok(Digest(*hasher.finalize().as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use zeroize::Zeroizing;

    #[derive(Default)]
    struct Memory(Mutex<HashMap<String, String>>);

    impl SyncCredentials for Memory {
        fn read(&self, reference: &str) -> local_core::Result<Zeroizing<String>> {
            Ok(self.read_optional(reference)?.unwrap_or_default())
        }
        fn read_optional(&self, reference: &str) -> local_core::Result<Option<Zeroizing<String>>> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .get(reference)
                .cloned()
                .map(Zeroizing::new))
        }
        fn write(&self, reference: &str, value: &str) -> local_core::Result<()> {
            self.0
                .lock()
                .unwrap()
                .insert(reference.into(), value.into());
            Ok(())
        }
    }

    #[test]
    fn a_file_round_trips_and_one_that_changed_or_moved_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let device = Id([7; 16]);
        let journal = Journal::open(root.path(), &device, &secrets).unwrap();
        journal.write(STATE_FILE, &vec![1u64, 2, 3]).unwrap();
        assert_eq!(
            journal.read::<Vec<u64>>(STATE_FILE).unwrap(),
            Some(vec![1, 2, 3])
        );
        let path = journal.dir().join(STATE_FILE);
        let bytes = std::fs::read(&path).unwrap();
        let mut changed = bytes.clone();
        *changed.last_mut().unwrap() = b'4';
        std::fs::write(&path, &changed).unwrap();
        assert!(matches!(
            journal.read::<Vec<u64>>(STATE_FILE),
            Err(JournalError::Refused)
        ));
        // A file copied under another journal name fails too.
        std::fs::write(journal.dir().join("other.json"), &bytes).unwrap();
        assert!(matches!(
            journal.read::<Vec<u64>>("other.json"),
            Err(JournalError::Refused)
        ));
        std::fs::write(&path, b"not a journal").unwrap();
        assert!(matches!(
            journal.read::<Vec<u64>>(STATE_FILE),
            Err(JournalError::Refused)
        ));
        assert_eq!(journal.read::<Vec<u64>>("missing.json").unwrap(), None);
    }

    /// A log that a power cut left at any length reads as the last save that
    /// returned, takes the next one, and refuses a line changed in its
    /// middle. One with no change yet is a plain journal file, as 0.7.1
    /// wrote it.
    #[test]
    fn a_log_cut_anywhere_in_its_last_line_keeps_every_earlier_save() {
        const NAME: &str = "notes/1.log";
        type Log = Option<(String, Vec<String>, LogEnd)>;
        let root = tempfile::tempdir().unwrap();
        let journal = Journal::open(root.path(), &Id([9; 16]), &Memory::default()).unwrap();
        let path = journal.dir().join(NAME);
        journal.write(NAME, &"start").unwrap();
        let read = || -> Result<Log, JournalError> { journal.read_log(NAME) };
        let (start, changes, mut end) = read().unwrap().unwrap();
        assert_eq!((start.as_str(), changes.len()), ("start", 0));
        assert!(!journal.append_log(NAME, &mut end, &"a").unwrap());
        let mut end = journal.start_log(NAME, &start).unwrap();
        for change in ["a", "b"] {
            assert!(journal.append_log(NAME, &mut end, &change).unwrap());
        }
        let two = std::fs::read(&path).unwrap();
        assert!(journal.append_log(NAME, &mut end, &"c").unwrap());
        let three = std::fs::read(&path).unwrap();
        assert_eq!(read().unwrap().unwrap().1, ["a", "b", "c"]);
        for cut in two.len()..three.len() {
            for zeros in [0, three.len() - cut] {
                let mut left = three[..cut].to_vec();
                left.resize(cut + zeros, 0);
                std::fs::write(&path, &left).unwrap();
                let (_, changes, mut end) = read().unwrap().unwrap();
                assert_eq!(changes, ["a", "b"], "cut at {cut}");
                assert_eq!(end.whole(), left.len() == two.len());
                assert_eq!(
                    journal.append_log(NAME, &mut end, &"d").unwrap(),
                    end.whole(),
                    "a torn file is written whole"
                );
            }
        }
        // Without the newline before it, the last line reads as a cut one, as
        // a file someone shortened does.
        for at in 0..two.len() - 1 {
            let mut changed = three.clone();
            changed[at] ^= 1;
            std::fs::write(&path, &changed).unwrap();
            assert!(read().is_err(), "a change at {at}");
        }
        // Another program's bytes at the end keep the next save off them.
        std::fs::write(&path, &three).unwrap();
        let (_, _, mut end) = read().unwrap().unwrap();
        std::fs::write(&path, &two).unwrap();
        assert!(!journal.append_log(NAME, &mut end, &"e").unwrap());
    }

    #[test]
    fn an_edit_kept_twice_stays_whole() {
        let root = tempfile::tempdir().unwrap();
        let journal = Journal::open(root.path(), &Id([9; 16]), &Memory::default()).unwrap();
        let (path, bytes) = ("text/1/edit", b"an edit");
        let revision = sync_protocol::crypto::hash(bytes);
        for _ in 0..2 {
            journal.keep_unflushed(path, &revision, bytes).unwrap();
            journal.flush(path).unwrap();
            assert_eq!(journal.kept(path, &revision).unwrap(), bytes);
        }
    }

    #[test]
    fn large_copies_stream_into_the_review_store_and_are_checked_on_the_way_out() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = Journal::open(root.path(), &Id([8; 16]), &secrets).unwrap();
        let bytes: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let revision = sync_protocol::crypto::hash(&bytes);
        let source = root.path().join("download");
        std::fs::write(&source, &bytes).unwrap();

        // A source whose bytes don't match keeps nothing.
        let wrong = sync_protocol::crypto::hash(b"other");
        assert!(matches!(
            journal.keep_file("conflicts/a/b", &source, &wrong),
            Err(JournalError::Refused)
        ));
        assert!(!journal.dir().join("conflicts/a/b").exists());

        journal
            .keep_file("conflicts/a/b", &source, &revision)
            .unwrap();
        let kept = journal.kept_path("conflicts/a/b", &revision).unwrap();
        assert!(std::fs::read(&kept).unwrap() == bytes);
        std::fs::write(&kept, b"changed by another program").unwrap();
        assert!(matches!(
            journal.kept_path("conflicts/a/b", &revision),
            Err(JournalError::Refused)
        ));

        // A streamed write lands whole, or not at all.
        let written: Result<u32, SyncError> = journal.keep_with("uploads/x", |out| {
            out.write_all(&bytes)
                .map_err(|e| SyncError::Invalid(e.to_string()))?;
            Ok(7)
        });
        assert_eq!(written.unwrap(), 7);
        assert!(std::fs::read(journal.dir().join("uploads/x")).unwrap() == bytes);
        let failed: Result<(), SyncError> = journal.keep_with("uploads/y", |out| {
            out.write_all(b"part")
                .map_err(|e| SyncError::Invalid(e.to_string()))?;
            Err(SyncError::Invalid("the file changed".into()))
        });
        assert!(failed.is_err());
        assert!(!journal.dir().join("uploads/y").exists());
    }

    /// Someone swaps two workspaces' folders while both sync.
    #[test]
    #[cfg(unix)]
    fn a_journal_writes_only_where_it_was_opened() {
        let parent = tempfile::tempdir().unwrap();
        let at = |name: &str| parent.path().join(name);
        let secrets = Memory::default();
        let device = Id([7; 16]);
        for name in ["Garden", "Yard"] {
            std::fs::create_dir(at(name)).unwrap();
        }
        let garden = Journal::open(&at("Garden"), &device, &secrets).unwrap();
        let yard = Journal::open(&at("Yard"), &device, &secrets).unwrap();
        let mut end = garden.start_log(STATE_FILE, &"garden").unwrap();
        yard.start_log(STATE_FILE, &"garden").unwrap();
        let before = std::fs::read(yard.dir().join(STATE_FILE)).unwrap();

        std::fs::rename(at("Garden"), at("Away")).unwrap();
        assert!(matches!(
            garden.keep("held/a", b"a"),
            Err(JournalError::Gone)
        ));
        assert!(!at("Garden").exists());
        assert!(Journal::open(&at("Garden"), &device, &secrets).is_err());
        assert!(!at("Garden").exists());

        std::fs::rename(at("Yard"), at("Garden")).unwrap();
        for wrote in [
            garden.write(STATE_FILE, &"new"),
            garden.append_log(STATE_FILE, &mut end, &"new").map(drop),
            garden.keep("held/a", b"a"),
            garden.remove_durably(STATE_FILE),
            garden.downloads().map(drop),
        ] {
            assert!(matches!(wrote, Err(JournalError::Gone)), "{wrote:?}");
        }
        garden.remove(STATE_FILE);
        let state = at("Garden")
            .join(JOURNALS)
            .join(device.to_hex())
            .join(STATE_FILE);
        assert_eq!(std::fs::read(state).unwrap(), before);

        // Back in place, it goes on where it was.
        std::fs::rename(at("Garden"), at("Yard")).unwrap();
        std::fs::rename(at("Away"), at("Garden")).unwrap();
        assert!(garden.append_log(STATE_FILE, &mut end, &"new").unwrap());
    }

    #[test]
    fn a_journal_is_locked_while_open_and_others_are_listed() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let device = Id([7; 16]);
        let journal = Journal::open(root.path(), &device, &secrets).unwrap();
        assert!(matches!(
            Journal::open(root.path(), &device, &secrets),
            Err(SyncError::Invalid(_))
        ));
        drop(journal);
        let journal = Journal::open(root.path(), &device, &secrets).unwrap();
        let other = Id([8; 16]);
        Journal::open(root.path(), &other, &secrets).unwrap();
        assert_eq!(other_journals(root.path(), &device), vec![other.to_hex()]);
        assert!(other_journals(root.path(), &other).contains(&device.to_hex()));
        drop(journal);
    }

    #[test]
    fn the_review_store_keeps_plain_copies_checked_by_revision() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let journal = Journal::open(root.path(), &Id([7; 16]), &secrets).unwrap();
        journal.keep("conflicts/a/b", b"theirs").unwrap();
        let revision = sync_protocol::crypto::hash(b"theirs");
        assert_eq!(journal.kept("conflicts/a/b", &revision).unwrap(), b"theirs");
        std::fs::write(journal.dir().join("conflicts/a/b"), b"edited").unwrap();
        assert!(journal.kept("conflicts/a/b", &revision).is_err());
        journal.keep("held/c/d", b"mine").unwrap();
        let archive = journal.archive(&Id([9; 16])).unwrap();
        assert!(archive.join("conflicts/a/b").exists());
        assert!(archive.join("held/c/d").exists());
    }
    /// A moved workspace keeps its journal locked at the new path, while a
    /// new workspace in the old place opens its own.
    #[test]
    #[cfg(all(unix, any(target_os = "ios", test)))]
    fn a_moved_workspace_keeps_its_journal_and_frees_the_old_place() {
        let parent = tempfile::tempdir().unwrap();
        let at = |name: &str| parent.path().join(name);
        let secrets = Memory::default();
        let device = Id([7; 16]);
        std::fs::create_dir(at("Garden")).unwrap();
        let garden = Journal::open(&at("Garden"), &device, &secrets).unwrap();
        std::fs::rename(at("Garden"), at("Moved")).unwrap();
        assert!(matches!(
            Journal::open(&at("Moved"), &device, &secrets),
            Err(SyncError::Invalid(_))
        ));
        std::fs::create_dir(at("Garden")).unwrap();
        let other = Journal::open(&at("Garden"), &device, &secrets).unwrap();
        drop(other);
        drop(garden);
        let reopened = Journal::open(&at("Moved"), &device, &secrets).unwrap();
        drop(reopened);
    }

    /// Another path to the same folder opens the same lock file, so it is
    /// refused.
    #[test]
    #[cfg(all(unix, any(target_os = "ios", test)))]
    fn another_path_to_the_same_journal_is_refused() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("Garden");
        std::fs::create_dir(&root).unwrap();
        let link = parent.path().join("Link");
        std::os::unix::fs::symlink(&root, &link).unwrap();
        let secrets = Memory::default();
        let device = Id([7; 16]);
        let journal = Journal::open(&root, &device, &secrets).unwrap();
        assert!(matches!(
            Journal::open(&link, &device, &secrets),
            Err(SyncError::Invalid(_))
        ));
        drop(journal);
        let reopened = Journal::open(&link, &device, &secrets).unwrap();
        drop(reopened);
    }

    /// A refused opening leaves no entry, and letting go frees the journal
    /// without making an old holder remove the next one.
    #[test]
    #[cfg(all(unix, any(target_os = "ios", test)))]
    fn a_refused_opening_leaves_nothing_and_release_frees_the_journal() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Memory::default();
        let device = Id([7; 16]);
        let first = Journal::open(root.path(), &device, &secrets).unwrap();
        assert!(matches!(
            Journal::open(root.path(), &device, &secrets),
            Err(SyncError::Invalid(_))
        ));
        drop(first);
        let first = Journal::open(root.path(), &device, &secrets).unwrap();
        first.release();
        let second = Journal::open(root.path(), &device, &secrets).unwrap();
        assert!(matches!(
            Journal::open(root.path(), &device, &secrets),
            Err(SyncError::Invalid(_))
        ));
        drop(first);
        assert!(matches!(
            Journal::open(root.path(), &device, &secrets),
            Err(SyncError::Invalid(_))
        ));
        drop(second);
        let third = Journal::open(root.path(), &device, &secrets).unwrap();
        drop(third);
    }
}
