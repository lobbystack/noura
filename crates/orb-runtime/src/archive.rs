//! Run scratch archives and browser state as run blobs (ADR 0013, §35):
//! base and delta tar archives compressed with zstd, their index, the
//! rebuildable folders left out, and the path and hash checks made before
//! anything is unpacked.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

/// The index entry name inside every archive.
pub const INDEX_NAME: &str = "index.json";
/// The archive format version.
pub const ARCHIVE_VERSION: u32 = 2;
/// The default amount of changed bytes that asks for a new base.
pub const BASE_AFTER_CHANGES: u64 = 20 * 1024 * 1024;
/// The default age of a base after which a new one is written.
pub const BASE_AFTER_SECONDS: u64 = 10 * 60;
/// Folder names a base archive leaves out because they can be rebuilt.
pub const DEFAULT_REBUILDABLE: &[&str] = &[
    "node_modules",
    ".venv",
    "target",
    "__pycache__",
    ".pytest_cache",
    ".cache",
    ".npm",
    ".yarn",
    ".pnpm-store",
    ".turbo",
    ".next",
    ".gradle",
];

/// Why an archive failed.
#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    /// A path in an archive or on disk wasn't safe.
    #[error("unsafe archive path: {0}")]
    UnsafePath(String),
    /// The archive's bytes don't match the run record's hash.
    #[error("archive hash differs from the run record")]
    HashMismatch,
    /// The archive's index or tar bytes are malformed.
    #[error("malformed archive: {0}")]
    Malformed(String),
    /// A stored file's bytes didn't match the index.
    #[error("archive entry hash differs from its index: {0}")]
    EntryHash(String),
    /// The filesystem failed.
    #[error("archive I/O failed: {0}")]
    Io(#[from] std::io::Error),
}

/// What an archive index entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    File,
    Symlink,
    Directory,
}

/// One indexed path inside an archive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveEntry {
    /// `scratch/...` or `undo/...`, slash-separated.
    pub path: String,
    /// File, symlink or directory.
    pub kind: EntryKind,
    /// File size, or link target length.
    pub size: u64,
    /// Unix seconds of the last modification.
    pub time: u64,
    /// BLAKE3 hex of a file's bytes or a symlink's target text.
    pub hash: String,
    /// The symlink target, for a symlink.
    pub link_target: Option<String>,
}

/// What kind of archive this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveKind {
    Base,
    Delta,
}

/// A rebuildable folder the destination can restore from its lockfile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RebuildableFolder {
    /// Relative path inside the scratch folder, slash-separated.
    pub path: String,
    /// Relative lockfile path, when one exists.
    pub lockfile: String,
    /// Command that rebuilds the folder.
    pub command: String,
}

/// An archive's index: every file, symlink and directory it carries, the
/// deleted paths of a delta, and the rebuildable folders left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveIndex {
    /// Format version.
    pub version: u32,
    /// Base or delta.
    pub kind: ArchiveKind,
    /// Entries in this archive.
    pub entries: Vec<ArchiveEntry>,
    /// Paths a delta removes, each `scratch/...` or `undo/...`.
    #[serde(default)]
    pub deleted: Vec<String>,
    /// Rebuildable folders left out of the archive.
    #[serde(default)]
    pub rebuildable: Vec<RebuildableFolder>,
}

/// What packing a base or delta found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveSummary {
    /// The index written into the archive.
    pub index: ArchiveIndex,
    /// The archive's BLAKE3 hex hash.
    pub hash: String,
}

/// Whether `path`, with `/` separators, is excluded as a rebuildable
/// folder or beneath one.
fn is_excluded(path: &str, excluded: &BTreeSet<String>) -> bool {
    excluded.iter().any(|folder| {
        path == folder
            || path
                .strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// Checks a slash-separated relative path has no empty, `.` or `..`
/// component, is not absolute, and contains no backslash or NUL.
pub fn validate_relative(path: &str, prefix: Option<&str>) -> Result<String, ArchiveError> {
    let path = match prefix {
        Some(prefix) => path
            .strip_prefix(prefix)
            .ok_or_else(|| ArchiveError::UnsafePath(path.to_owned()))?,
        None => path,
    };
    if path.is_empty() || path.starts_with('/') || path.contains('\\') || path.contains('\0') {
        return Err(ArchiveError::UnsafePath(path.to_owned()));
    }
    let mut parts = Vec::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(ArchiveError::UnsafePath(path.to_owned()));
        }
        parts.push(part);
    }
    Ok(parts.join("/"))
}

/// Reads `root`'s entries into archive entries under `prefix` (`scratch` or
/// `undo`), skipping excluded scratch folders. Symlinks are read without
/// following them.
fn collect_root(
    root: &Path,
    prefix: &str,
    excluded: &BTreeSet<String>,
    entries: &mut Vec<ArchiveEntry>,
) -> Result<(), ArchiveError> {
    if !root.exists() {
        return Ok(());
    }
    let mut stack = vec![(root.to_owned(), String::new())];
    while let Some((folder, relative)) = stack.pop() {
        let read = std::fs::read_dir(&folder)?;
        let mut children: Vec<_> = read.collect::<Result<Vec<_>, _>>()?;
        children.sort_by_key(|entry| entry.file_name());
        for child in children {
            let name = child.file_name().into_string().map_err(|_| {
                ArchiveError::UnsafePath(child.file_name().to_string_lossy().into_owned())
            })?;
            if name.contains('/') || name.contains('\\') || name == "." || name == ".." {
                return Err(ArchiveError::UnsafePath(name));
            }
            let rel = if relative.is_empty() {
                name.clone()
            } else {
                format!("{relative}/{name}")
            };
            if prefix == "scratch" && is_excluded(&rel, excluded) {
                continue;
            }
            let path = child.path();
            let meta = std::fs::symlink_metadata(&path)?;
            let time = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            let full = format!("{prefix}/{rel}");
            if meta.file_type().is_symlink() {
                let target = std::fs::read_link(&path)?;
                let target = target
                    .to_str()
                    .ok_or_else(|| ArchiveError::UnsafePath(full.clone()))?
                    .replace('\\', "/");
                entries.push(ArchiveEntry {
                    path: full,
                    kind: EntryKind::Symlink,
                    size: target.len() as u64,
                    time,
                    hash: blake3::hash(target.as_bytes()).to_hex().to_string(),
                    link_target: Some(target),
                });
            } else if meta.is_dir() {
                entries.push(ArchiveEntry {
                    path: full,
                    kind: EntryKind::Directory,
                    size: 0,
                    time,
                    hash: String::new(),
                    link_target: None,
                });
                stack.push((path, rel));
            } else if meta.is_file() {
                let bytes = std::fs::read(&path)?;
                entries.push(ArchiveEntry {
                    path: full,
                    kind: EntryKind::File,
                    size: meta.len(),
                    time,
                    hash: blake3::hash(&bytes).to_hex().to_string(),
                    link_target: None,
                });
            } else {
                return Err(ArchiveError::UnsafePath(full));
            }
        }
    }
    Ok(())
}

fn find_lockfile(root: &Path, folder: &Path, names: &[&str]) -> Option<String> {
    let mut dir = folder.parent();
    while let Some(parent) = dir {
        for name in names {
            if parent.join(name).is_file() {
                return parent
                    .join(name)
                    .strip_prefix(root)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"));
            }
        }
        if parent == root {
            break;
        }
        dir = parent.parent();
    }
    None
}

/// Finds the rebuildable folders under `root`: the default names and any
/// `declared` paths. Each names its lockfile and rebuild command.
pub fn detect_rebuildable(root: &Path, declared: &[RebuildableFolder]) -> Vec<RebuildableFolder> {
    let mut found = BTreeMap::new();
    for d in declared {
        found.insert(d.path.clone(), d.clone());
    }
    let mut stack = vec![(root.to_owned(), String::new())];
    while let Some((folder, relative)) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&folder) else {
            continue;
        };
        for child in read.flatten() {
            let Ok(name) = child.file_name().into_string() else {
                continue;
            };
            let Ok(meta) = std::fs::symlink_metadata(child.path()) else {
                continue;
            };
            if !meta.is_dir() {
                continue;
            }
            let rel = if relative.is_empty() {
                name.clone()
            } else {
                format!("{relative}/{name}")
            };
            if DEFAULT_REBUILDABLE.contains(&name.as_str()) {
                let (lockfile, command) = match name.as_str() {
                    "node_modules" => (
                        find_lockfile(
                            root,
                            &child.path(),
                            &[
                                "package-lock.json",
                                "npm-shrinkwrap.json",
                                "pnpm-lock.yaml",
                                "yarn.lock",
                            ],
                        )
                        .unwrap_or_default(),
                        "npm ci".to_owned(),
                    ),
                    ".venv" => {
                        if let Some(lock) = find_lockfile(root, &child.path(), &["uv.lock"]) {
                            (lock, "uv sync".to_owned())
                        } else {
                            (
                                find_lockfile(root, &child.path(), &["requirements.txt"])
                                    .unwrap_or_else(|| "requirements.txt".to_owned()),
                                "pip install -r requirements.txt".to_owned(),
                            )
                        }
                    }
                    "target" => (
                        find_lockfile(root, &child.path(), &["Cargo.lock"]).unwrap_or_default(),
                        "cargo build --locked".to_owned(),
                    ),
                    // Build caches are excluded from archives and need no
                    // rebuild command of their own.
                    _ => (String::new(), String::new()),
                };
                found.entry(rel.clone()).or_insert(RebuildableFolder {
                    path: rel,
                    lockfile,
                    command,
                });
                continue;
            }
            stack.push((child.path(), rel));
        }
    }
    found.into_values().collect()
}

fn excluded_set(rebuildable: &[RebuildableFolder]) -> BTreeSet<String> {
    rebuildable.iter().map(|r| r.path.clone()).collect()
}

fn index_bytes(index: &ArchiveIndex) -> Result<Vec<u8>, ArchiveError> {
    serde_json::to_vec(index).map_err(|e| ArchiveError::Malformed(e.to_string()))
}

/// Packs `scratch` and optional `undo` into a base tar.zst archive.
pub fn pack_base(
    scratch: &Path,
    undo: Option<&Path>,
    declared_rebuildable: &[RebuildableFolder],
) -> Result<Vec<u8>, ArchiveError> {
    let rebuildable = detect_rebuildable(scratch, declared_rebuildable);
    let excluded = excluded_set(&rebuildable);
    let mut entries = Vec::new();
    collect_root(scratch, "scratch", &excluded, &mut entries)?;
    if let Some(undo) = undo {
        collect_root(undo, "undo", &BTreeSet::new(), &mut entries)?;
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let index = ArchiveIndex {
        version: ARCHIVE_VERSION,
        kind: ArchiveKind::Base,
        entries,
        deleted: Vec::new(),
        rebuildable,
    };
    pack_indexed(scratch, undo, &index)
}

/// Packs the files added or changed since `base`, and its deleted paths, as
/// a delta tar.zst archive.
pub fn pack_delta(
    base: &ArchiveIndex,
    scratch: &Path,
    undo: Option<&Path>,
    declared_rebuildable: &[RebuildableFolder],
) -> Result<Vec<u8>, ArchiveError> {
    if base.kind != ArchiveKind::Base && base.kind != ArchiveKind::Delta {
        return Err(ArchiveError::Malformed("unknown base archive".into()));
    }
    let rebuildable = detect_rebuildable(scratch, declared_rebuildable);
    let excluded = excluded_set(&rebuildable);
    let mut current = Vec::new();
    collect_root(scratch, "scratch", &excluded, &mut current)?;
    if let Some(undo) = undo {
        collect_root(undo, "undo", &BTreeSet::new(), &mut current)?;
    }
    current.sort_by(|a, b| a.path.cmp(&b.path));
    let base_map: BTreeMap<&str, &ArchiveEntry> =
        base.entries.iter().map(|e| (e.path.as_str(), e)).collect();
    let current_map: BTreeMap<&str, &ArchiveEntry> =
        current.iter().map(|e| (e.path.as_str(), e)).collect();
    let entries: Vec<ArchiveEntry> = current
        .iter()
        .filter(|entry| {
            base_map.get(entry.path.as_str()).is_none_or(|old| {
                old.kind != entry.kind
                    || old.hash != entry.hash
                    || old.link_target != entry.link_target
            })
        })
        .cloned()
        .collect();
    let deleted: Vec<String> = base
        .entries
        .iter()
        .filter(|entry| !current_map.contains_key(entry.path.as_str()))
        .map(|entry| entry.path.clone())
        .collect();
    let index = ArchiveIndex {
        version: ARCHIVE_VERSION,
        kind: ArchiveKind::Delta,
        entries,
        deleted,
        rebuildable,
    };
    pack_indexed(scratch, undo, &index)
}

fn split_archive_path(path: &str) -> Result<(String, String), ArchiveError> {
    let (root, rest) = path
        .split_once('/')
        .ok_or_else(|| ArchiveError::UnsafePath(path.to_owned()))?;
    if root != "scratch" && root != "undo" {
        return Err(ArchiveError::UnsafePath(path.to_owned()));
    }
    let rest = validate_relative(rest, None)?;
    Ok((root.to_owned(), rest))
}

fn pack_indexed(
    scratch: &Path,
    undo: Option<&Path>,
    index: &ArchiveIndex,
) -> Result<Vec<u8>, ArchiveError> {
    let mut tar_bytes = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_bytes);
        let index_bytes = index_bytes(index)?;
        let mut header = tar::Header::new_gnu();
        header.set_size(index_bytes.len() as u64);
        header.set_mode(0o600);
        header.set_mtime(0);
        header.set_cksum();
        builder.append_data(&mut header, INDEX_NAME, index_bytes.as_slice())?;
        for entry in &index.entries {
            let (root, rest) = split_archive_path(&entry.path)?;
            let base = if root == "scratch" {
                scratch
            } else {
                undo.ok_or_else(|| {
                    ArchiveError::Malformed("archive has undo entries but no undo folder".into())
                })?
            };
            let source = base.join(&rest);
            match entry.kind {
                EntryKind::Directory => {
                    let mut header = tar::Header::new_gnu();
                    header.set_entry_type(tar::EntryType::Directory);
                    header.set_size(0);
                    header.set_mode(0o755);
                    header.set_mtime(entry.time);
                    header.set_cksum();
                    builder.append_data(&mut header, &entry.path, std::io::empty())?;
                }
                EntryKind::Symlink => {
                    let target = entry.link_target.as_deref().ok_or_else(|| {
                        ArchiveError::Malformed(format!("symlink {} has no target", entry.path))
                    })?;
                    let mut header = tar::Header::new_gnu();
                    header.set_entry_type(tar::EntryType::Symlink);
                    header.set_size(0);
                    header.set_mode(0o777);
                    header.set_mtime(entry.time);
                    builder.append_link(&mut header, &entry.path, target)?;
                }
                EntryKind::File => {
                    let bytes = std::fs::read(&source)?;
                    let hash = blake3::hash(&bytes).to_hex().to_string();
                    if hash != entry.hash {
                        return Err(ArchiveError::EntryHash(entry.path.clone()));
                    }
                    let mut header = tar::Header::new_gnu();
                    header.set_size(bytes.len() as u64);
                    header.set_mode(0o600);
                    header.set_mtime(entry.time);
                    header.set_cksum();
                    builder.append_data(&mut header, &entry.path, bytes.as_slice())?;
                }
            }
        }
        builder.finish()?;
    }
    let mut encoder = zstd::stream::write::Encoder::new(Vec::new(), 3)
        .map_err(|e| ArchiveError::Malformed(e.to_string()))?;
    encoder.write_all(&tar_bytes)?;
    encoder.finish().map_err(ArchiveError::Io)
}

/// The BLAKE3 hex hash of `bytes`.
pub fn hash_bytes(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Refuses an archive or browser-state blob whose hash differs from the one
/// the run record names.
pub fn check_hash(bytes: &[u8], expected: &str) -> Result<(), ArchiveError> {
    if hash_bytes(bytes).eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err(ArchiveError::HashMismatch)
    }
}

/// One decoded archive entry: its index entry, bytes and symlink target.
type DecodedEntry = (ArchiveEntry, Vec<u8>, Option<String>);

/// Unpacks a zstd-compressed tar archive after decoding it.
fn decode_archive(archive: &[u8]) -> Result<(ArchiveIndex, Vec<DecodedEntry>), ArchiveError> {
    let mut decoder = zstd::stream::read::Decoder::new(archive)
        .map_err(|e| ArchiveError::Malformed(e.to_string()))?;
    let mut tar_bytes = Vec::new();
    decoder.read_to_end(&mut tar_bytes)?;
    let mut tar = tar::Archive::new(std::io::Cursor::new(tar_bytes));
    let mut index: Option<ArchiveIndex> = None;
    let mut files = Vec::new();
    for entry in tar
        .entries()
        .map_err(|e| ArchiveError::Malformed(e.to_string()))?
    {
        let mut entry = entry.map_err(|e| ArchiveError::Malformed(e.to_string()))?;
        let path = entry
            .path()
            .map_err(|e| ArchiveError::Malformed(e.to_string()))?
            .to_str()
            .ok_or_else(|| ArchiveError::UnsafePath("non-UTF-8 tar path".into()))?
            .replace('\\', "/");
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|e| ArchiveError::Malformed(e.to_string()))?;
        if path == INDEX_NAME {
            if index.is_some() {
                return Err(ArchiveError::Malformed("two indexes".into()));
            }
            index = Some(
                serde_json::from_slice(&bytes)
                    .map_err(|e| ArchiveError::Malformed(format!("index: {e}")))?,
            );
            continue;
        }
        validate_archive_path(&path)?;
        let kind = match entry.header().entry_type() {
            tar::EntryType::Regular | tar::EntryType::Continuous => EntryKind::File,
            tar::EntryType::Symlink => EntryKind::Symlink,
            tar::EntryType::Directory => EntryKind::Directory,
            other => {
                return Err(ArchiveError::Malformed(format!(
                    "unsupported tar entry type {other:?}"
                )));
            }
        };
        let link = entry
            .link_name()
            .map_err(|e| ArchiveError::Malformed(e.to_string()))?
            .and_then(|p| p.to_str().map(str::to_owned));
        let time = entry.header().mtime().unwrap_or(0);
        files.push((path, kind, bytes, link, time));
    }
    let index = index.ok_or_else(|| ArchiveError::Malformed("no index".into()))?;
    if index.version != ARCHIVE_VERSION {
        return Err(ArchiveError::Malformed(
            "unsupported archive version".into(),
        ));
    }
    let indexed: BTreeMap<&str, &ArchiveEntry> =
        index.entries.iter().map(|e| (e.path.as_str(), e)).collect();
    let mut decoded = Vec::new();
    let mut seen = BTreeSet::new();
    for (path, kind, bytes, link, _time) in files {
        let entry = (*indexed
            .get(path.as_str())
            .ok_or_else(|| ArchiveError::Malformed(format!("{path} isn't in the index")))?)
        .clone();
        if !seen.insert(path.clone()) {
            return Err(ArchiveError::Malformed(format!("duplicate entry {path}")));
        }
        if entry.kind != kind {
            return Err(ArchiveError::Malformed(format!(
                "{path} has another kind than its index"
            )));
        }
        if kind == EntryKind::File && blake3::hash(&bytes).to_hex().to_string() != entry.hash {
            return Err(ArchiveError::EntryHash(path));
        }
        decoded.push((entry, bytes, link));
    }
    for entry in &index.entries {
        if !seen.contains(&entry.path) {
            return Err(ArchiveError::Malformed(format!(
                "{} is indexed but missing",
                entry.path
            )));
        }
    }
    Ok((index, decoded))
}

/// Validates a `scratch/...` or `undo/...` path in an archive.
pub fn validate_archive_path(path: &str) -> Result<String, ArchiveError> {
    let (root, rest) = path
        .split_once('/')
        .ok_or_else(|| ArchiveError::UnsafePath(path.to_owned()))?;
    if root != "scratch" && root != "undo" {
        return Err(ArchiveError::UnsafePath(path.to_owned()));
    }
    let rest = validate_relative(rest, None)?;
    Ok(format!("{root}/{rest}"))
}

/// Resolves `rel` under `root`, refusing every path that escapes it.
pub fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, ArchiveError> {
    let rel = validate_relative(rel, None)?;
    let mut out = root.to_owned();
    for part in rel.split('/') {
        out.push(part);
    }
    Ok(out)
}

/// Checks no existing component of `path` between `root` and it is a
/// symlink or a non-directory, so a write can't follow a link outside.
fn ensure_parent_safe(root: &Path, rel: &str) -> Result<PathBuf, ArchiveError> {
    let rel = validate_relative(rel, None)?;
    let full = root.join(&rel);
    let mut current = root.to_owned();
    for part in rel.split('/') {
        current.push(part);
        if current == full {
            break;
        }
        match std::fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
                return Err(ArchiveError::UnsafePath(rel.to_owned()));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(ArchiveError::Io(e)),
        }
    }
    Ok(full)
}

/// Checks a symlink target stays inside the archive root when resolved
/// from the link's relative path.
pub fn validate_symlink_target(link_rel: &str, target: &str) -> Result<(), ArchiveError> {
    if target.is_empty()
        || target.starts_with('/')
        || target.contains('\\')
        || target.contains('\0')
    {
        return Err(ArchiveError::UnsafePath(target.to_owned()));
    }
    let parent = link_rel.rsplit_once('/').map_or("", |(p, _)| p);
    let mut parts: Vec<&str> = parent.split('/').filter(|p| !p.is_empty()).collect();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(ArchiveError::UnsafePath(target.to_owned()));
                }
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        // A symlink to the root itself isn't useful and could be abused.
        return Err(ArchiveError::UnsafePath(target.to_owned()));
    }
    Ok(())
}

fn remove_path(path: &Path) -> Result<(), ArchiveError> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {
            std::fs::remove_dir_all(path)?;
        }
        Ok(_) => std::fs::remove_file(path)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(ArchiveError::Io(e)),
    }
    Ok(())
}

/// Unpacks a base or delta archive into `scratch` and optional `undo`. A
/// delta first removes its indexed deleted paths. Every path is checked
/// against `..`, absolute paths and symlinks before anything is written.
pub fn unpack(
    archive: &[u8],
    scratch: &Path,
    undo: Option<&Path>,
) -> Result<ArchiveIndex, ArchiveError> {
    let (index, decoded) = decode_archive(archive)?;
    if !scratch.exists() {
        std::fs::create_dir_all(scratch)?;
    }
    if index.kind == ArchiveKind::Delta {
        for deleted in &index.deleted {
            let path = validate_archive_path(deleted)?;
            let (root, rest) = split_archive_path(&path)?;
            let base = match root.as_str() {
                "scratch" => Some(scratch),
                "undo" => undo,
                _ => None,
            };
            if let Some(base) = base {
                let joined = ensure_parent_safe(base, &rest)?;
                remove_path(&joined)?;
            }
        }
    }
    let mut ordered = decoded;
    ordered.sort_by(|a, b| a.0.path.cmp(&b.0.path));
    for (entry, bytes, link) in ordered {
        let path = validate_archive_path(&entry.path)?;
        let (root, rest) = split_archive_path(&path)?;
        let base = match root.as_str() {
            "scratch" => scratch,
            "undo" => undo.ok_or_else(|| {
                ArchiveError::Malformed("archive has undo entries but no undo folder".into())
            })?,
            _ => unreachable!(),
        };
        let target = ensure_parent_safe(base, &rest)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        match entry.kind {
            EntryKind::Directory => {
                std::fs::create_dir_all(&target)?;
            }
            EntryKind::File => {
                if bytes.len() as u64 != entry.size {
                    return Err(ArchiveError::Malformed(format!(
                        "{} size differs",
                        entry.path
                    )));
                }
                let parent = target.parent().expect("a file has a parent");
                let tmp = parent.join(format!(
                    ".noura-unpack-{}-{}",
                    std::process::id(),
                    blake3::hash(entry.path.as_bytes()).to_hex()
                ));
                std::fs::write(&tmp, &bytes)?;
                if std::fs::symlink_metadata(&target).is_ok() {
                    remove_path(&target)?;
                }
                std::fs::rename(&tmp, &target)?;
            }
            EntryKind::Symlink => {
                let link = link.ok_or_else(|| {
                    ArchiveError::Malformed(format!("{} has no link target", entry.path))
                })?;
                validate_symlink_target(&rest, &link)?;
                if std::fs::symlink_metadata(&target).is_ok() {
                    remove_path(&target)?;
                }
                create_symlink(&link, &target)?;
            }
        }
    }
    Ok(index)
}

#[cfg(unix)]
fn create_symlink(target: &str, path: &Path) -> Result<(), ArchiveError> {
    std::os::unix::fs::symlink(target, path)?;
    Ok(())
}

#[cfg(windows)]
fn create_symlink(target: &str, path: &Path) -> Result<(), ArchiveError> {
    let resolved = path
        .parent()
        .map(|p| p.join(target))
        .unwrap_or_else(|| PathBuf::from(target));
    if resolved.is_dir() {
        std::os::windows::fs::symlink_dir(target, path)?;
    } else {
        std::os::windows::fs::symlink_file(target, path)?;
    }
    Ok(())
}

/// Reads an archive's index without unpacking its files.
pub fn read_index(archive: &[u8]) -> Result<ArchiveIndex, ArchiveError> {
    decode_archive(archive).map(|(index, _)| index)
}

/// Which archive a run record's hash names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunArchiveHashes {
    /// The current base archive's BLAKE3 hash.
    pub base: Option<String>,
    /// The current delta archive's hash.
    pub delta: Option<String>,
    /// The current browser-state blob's hash.
    pub browser_state: Option<String>,
}

impl RunArchiveHashes {
    /// Reads the hashes from a run record's properties.
    pub fn from_values(
        base: Option<&str>,
        delta: Option<&str>,
        browser_state: Option<&str>,
    ) -> Self {
        Self {
            base: base.filter(|s| !s.is_empty()).map(str::to_owned),
            delta: delta.filter(|s| !s.is_empty()).map(str::to_owned),
            browser_state: browser_state.filter(|s| !s.is_empty()).map(str::to_owned),
        }
    }

    /// Checks a downloaded archive before unpacking it.
    pub fn check_base(&self, archive: &[u8]) -> Result<(), ArchiveError> {
        let expected = self.base.as_deref().ok_or(ArchiveError::HashMismatch)?;
        check_hash(archive, expected)
    }

    /// Checks a downloaded delta archive before applying it.
    pub fn check_delta(&self, archive: &[u8]) -> Result<(), ArchiveError> {
        let expected = self.delta.as_deref().ok_or(ArchiveError::HashMismatch)?;
        check_hash(archive, expected)
    }

    /// Checks a downloaded browser-state blob before importing it.
    pub fn check_browser_state(&self, blob: &[u8]) -> Result<(), ArchiveError> {
        let expected = self
            .browser_state
            .as_deref()
            .ok_or(ArchiveError::HashMismatch)?;
        check_hash(blob, expected)
    }
}

/// Decides when to write a new base archive: between steps, after 20 MB of
/// changes or 10 minutes. A call during a step never starts one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseSchedule {
    last: u64,
    changes: u64,
    in_step: bool,
    after_changes: u64,
    after_seconds: u64,
}

impl BaseSchedule {
    /// A schedule whose first base was written at `now` seconds.
    pub fn new(now: u64) -> Self {
        Self {
            last: now,
            changes: 0,
            in_step: false,
            after_changes: BASE_AFTER_CHANGES,
            after_seconds: BASE_AFTER_SECONDS,
        }
    }

    /// Sets the change and age thresholds, for tests.
    pub fn with_limits(mut self, changes: u64, seconds: u64) -> Self {
        self.after_changes = changes;
        self.after_seconds = seconds;
        self
    }

    /// Marks that a step is running: no base may start now.
    pub fn begin_step(&mut self) {
        self.in_step = true;
    }

    /// Marks that the run waits between steps, at `now`, with `changed`
    /// bytes changed since the last base. Returns whether a base is due.
    pub fn end_step(&mut self, now: u64, changed: u64) -> bool {
        self.in_step = false;
        self.changes = self.changes.saturating_add(changed);
        self.due(now)
    }

    /// Whether a base is due at `now`: never during a step, otherwise after
    /// the configured change count or age. A true answer starts a new base.
    pub fn due(&mut self, now: u64) -> bool {
        if self.in_step {
            return false;
        }
        let elapsed = now.saturating_sub(self.last);
        if self.changes >= self.after_changes || elapsed >= self.after_seconds {
            self.last = now;
            self.changes = 0;
            true
        } else {
            false
        }
    }

    /// Whether a step is running.
    pub fn in_step(&self) -> bool {
        self.in_step
    }
}

/// The bytes changed in `scratch` since `base` (or its total file bytes
/// before a first base), excluding the rebuildable folders. Used to decide
/// when 20 MB of changes call for a new base.
pub fn changed_bytes(
    scratch: &Path,
    base: Option<&ArchiveIndex>,
    declared_rebuildable: &[RebuildableFolder],
) -> u64 {
    let rebuildable = detect_rebuildable(scratch, declared_rebuildable);
    let excluded = excluded_set(&rebuildable);
    let mut current = Vec::new();
    if collect_root(scratch, "scratch", &excluded, &mut current).is_err() {
        return 0;
    }
    let size = |entry: &ArchiveEntry| entry.size;
    match base {
        None => current.iter().map(size).sum(),
        Some(base) => {
            let old: BTreeMap<&str, &ArchiveEntry> = base
                .entries
                .iter()
                .filter(|entry| entry.path.starts_with("scratch/"))
                .map(|entry| (entry.path.as_str(), entry))
                .collect();
            let now: BTreeMap<&str, &ArchiveEntry> = current
                .iter()
                .map(|entry| (entry.path.as_str(), entry))
                .collect();
            let mut changed = 0u64;
            for (path, entry) in &now {
                match old.get(path) {
                    Some(before) if before.kind == entry.kind && before.hash == entry.hash => {}
                    Some(before) => changed = changed.saturating_add(size(before).max(size(entry))),
                    None => changed = changed.saturating_add(size(entry)),
                }
            }
            for (path, before) in &old {
                if !now.contains_key(path) {
                    changed = changed.saturating_add(size(before));
                }
            }
            changed
        }
    }
}
