//! One walk over the visible workspace, shared by reconciliation, index
//! rebuilds, and the file browser listing.

use super::*;

pub(super) type MarkdownIndexEntry = (String, Vec<u8>, FileStamp, ParsedMarkdown);
pub(super) type OtherFileIndexEntry = (String, FileStamp);

/// What one walk of the workspace found.
#[derive(Default)]
pub(super) struct WorkspaceScan {
    /// Markdown files whose bytes changed since they were indexed.
    pub(super) changed: Vec<MarkdownIndexEntry>,
    /// Non-Markdown files whose size or modification time changed since they
    /// were indexed.
    pub(super) changed_files: Vec<OtherFileIndexEntry>,
    /// Visible file paths that still exist, including files that could not be
    /// read and files that iCloud has not downloaded.
    pub(super) seen: HashSet<String>,
    /// Folders the walk could not enter. Indexed files below them are kept.
    pub(super) unreadable_folders: Vec<String>,
    /// The walk failed somewhere it could not attribute to a path, so it
    /// must not treat missing files as deleted.
    pub(super) incomplete: bool,
    pub(super) diagnostics: Vec<crate::Diagnostic>,
    /// Markdown paths whose content lives only in the cloud for now.
    pub(super) not_downloaded: BTreeSet<String>,
    /// Every visible file and folder, when the caller asked for a listing.
    pub(super) entries: Vec<ScannedEntry>,
    /// Markdown paths whose index rows this walk replaced or removed.
    pub(super) touched: Vec<String>,
}

impl WorkspaceScan {
    /// Indexed paths the walk proved absent.
    pub(super) fn removed<'a>(&self, indexed: impl IntoIterator<Item = &'a String>) -> Vec<String> {
        if self.incomplete {
            return Vec::new();
        }
        indexed
            .into_iter()
            .filter(|path| {
                !self.seen.contains(*path)
                    && !self
                        .unreadable_folders
                        .iter()
                        .any(|folder| path.starts_with(&format!("{folder}/")))
            })
            .cloned()
            .collect()
    }
}

pub(super) struct ScannedEntry {
    pub(super) relative_path: String,
    pub(super) name: String,
    pub(super) is_folder: bool,
    pub(super) not_downloaded: bool,
    /// A file's [`file_stamp`], when it's on this disk.
    pub(super) stamp: Option<FileStamp>,
}

/// Findings of the last full walk that do not live in the index.
#[derive(Default)]
pub(super) struct ScanState {
    pub(super) diagnostics: Vec<crate::Diagnostic>,
    pub(super) not_downloaded: BTreeSet<String>,
}

/// How many files a rebuild reads before it writes them to the index, so
/// it never holds the whole workspace in memory.
pub(super) const REBUILD_BATCH: usize = 256;

/// The index rows a full walk changes, in batches of [`REBUILD_BATCH`].
type Batches<'a> =
    &'a mut dyn FnMut(Vec<MarkdownIndexEntry>, Vec<OtherFileIndexEntry>) -> Result<()>;

/// Replace what `index` holds with every visible workspace file, written in
/// batches as the walk reads them. A rebuild writes into a new database and
/// puts it in place only once this returns, so an interrupted rebuild
/// leaves the index it replaces as it was. Returns the files it found
/// malformed.
pub(super) fn scan_into(
    root: &Path,
    ignore_patterns: &[String],
    index: &mut IndexStore,
) -> Result<HashSet<String>> {
    index.replace_markdown(&[])?;
    let ignores = Arc::new(compile_workspace_ignores(root, ignore_patterns)?);
    let mut malformed = HashSet::new();
    let mut write = |markdown_batch: Vec<MarkdownIndexEntry>,
                     other_batch: Vec<OtherFileIndexEntry>| {
        malformed.extend(
            markdown_batch
                .iter()
                .filter(|(_, bytes, _, parsed)| super::reconcile::reads_malformed(bytes, parsed))
                .map(|(path, ..)| path.clone()),
        );
        index.reconcile_files(&markdown_batch, &other_batch, &[])
    };
    let mut scan = scan_with(
        root,
        walker_over(root, ignores, &[root.to_owned()]),
        Some((&HashMap::new(), &HashSet::new())),
        false,
        Some(&mut write),
    )?;
    write(
        std::mem::take(&mut scan.changed),
        std::mem::take(&mut scan.changed_files),
    )?;
    Ok(malformed)
}

/// Each path's stamp in the index, and the paths to re-read regardless.
pub(super) type IndexedFiles<'a> = (&'a HashMap<String, FileStamp>, &'a HashSet<String>);

/// Walk the visible workspace once.
///
/// With `index`, Markdown files whose stamps differ from the indexed ones
/// (or that are `forced`) are read and parsed. Without it
/// the walk only lists entries. Unreadable files and folders become
/// diagnostics instead of aborting the walk, and files that iCloud has not
/// downloaded keep their index rows instead of looking deleted.
pub(super) fn scan_workspace(
    root: &Path,
    ignore_patterns: &[String],
    index: Option<IndexedFiles<'_>>,
    list_entries: bool,
) -> Result<WorkspaceScan> {
    let ignores = Arc::new(compile_workspace_ignores(root, ignore_patterns)?);
    scan_with(
        root,
        walker_over(root, ignores, &[root.to_owned()]),
        index,
        list_entries,
        None,
    )
}

/// The paths one scoped walk covers, and where it starts.
#[derive(Default)]
pub(super) struct Scope {
    /// Each covered path: a file, or a folder with everything under it.
    /// Index rows at or under these paths that the walk doesn't find are
    /// gone.
    pub(super) paths: Vec<String>,
    /// The files and folders the walk starts from, none inside another.
    starts: Vec<PathBuf>,
    /// A path couldn't be checked, so the walk must not treat missing
    /// files as deleted.
    incomplete: bool,
}

/// The scope that covers `requested`, as a full walk would see each path.
/// A path the walk wouldn't show, such as one inside an ignored folder,
/// stays covered and holds nothing. A path that names an entry by another
/// case or through a symbolic link holds nothing either, and the entry's
/// own path joins the scope. An iCloud placeholder and the file it stands
/// for cover each other.
pub(super) fn resolve_scope(
    root: &Path,
    ignores: &ignore::gitignore::Gitignore,
    requested: &[String],
) -> Scope {
    let mut queue = requested.to_vec();
    let mut covered = HashSet::new();
    let mut scope = Scope::default();
    while let Some(path) = queue.pop() {
        if path.is_empty() || !covered.insert(path.clone()) {
            continue;
        }
        scope.paths.push(path.clone());
        let (parent, name) = match path.rsplit_once('/') {
            Some((parent, name)) => (Some(parent), name),
            None => (None, path.as_str()),
        };
        let sibling = |name: &str| match parent {
            Some(parent) => format!("{parent}/{name}"),
            None => name.to_owned(),
        };
        if let Some(real) = placeholder_target(name) {
            queue.push(sibling(real));
        }
        let relative = Path::new(&path);
        if !is_index_candidate(relative) {
            continue;
        }
        let absolute = root.join(relative);
        let metadata = match std::fs::symlink_metadata(&absolute) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if icloud_placeholder(&absolute).exists() {
                    queue.push(sibling(&format!(".{name}.icloud")));
                }
                continue;
            }
            Err(error) => {
                tracing::warn!(path = ?path, %error, "a changed path could not be inspected");
                scope.incomplete = true;
                continue;
            }
        };
        if !(metadata.is_dir() || metadata.is_file())
            || !is_visible_workspace_path(relative, metadata.is_dir(), ignores)
        {
            continue;
        }
        match on_disk_path(root, &absolute) {
            Some(actual) if actual == path => scope.starts.push(absolute),
            Some(actual) => queue.push(actual),
            None => {}
        }
    }
    scope.starts.sort();
    let mut outermost: Vec<PathBuf> = Vec::new();
    for start in std::mem::take(&mut scope.starts) {
        if !outermost.iter().any(|outer| start.starts_with(outer)) {
            outermost.push(start);
        }
    }
    scope.starts = outermost;
    scope
}

/// The workspace-relative path of the entry at `absolute` as the folder
/// that holds it names it, with symbolic links resolved. `None` when the
/// entry lies outside the workspace or has no UTF-8 name.
pub(super) fn on_disk_path(root: &Path, absolute: &Path) -> Option<String> {
    let canonical = std::fs::canonicalize(absolute).ok()?;
    let relative = canonical.strip_prefix(root).ok()?;
    Some(relative.to_str()?.replace('\\', "/"))
}

/// Walk only `scope`, as [`scan_workspace`] walks the whole workspace.
pub(super) fn scan_scope(
    root: &Path,
    ignores: Arc<ignore::gitignore::Gitignore>,
    scope: &Scope,
    index: IndexedFiles<'_>,
) -> WorkspaceScan {
    let mut scan = if scope.starts.is_empty() {
        WorkspaceScan::default()
    } else {
        scan_with(
            root,
            walker_over(root, ignores, &scope.starts),
            Some(index),
            false,
            None,
        )
        .unwrap_or_default()
    };
    scan.incomplete |= scope.incomplete;
    scan
}

/// List only `scope`, as [`scan_workspace`] lists the whole workspace, and
/// read no file. `None` when a path in the scope or under it couldn't be
/// checked, or a name there has no UTF-8 form: only a full walk can say
/// what a listing shows there.
pub(super) fn list_scope(
    root: &Path,
    ignores: Arc<ignore::gitignore::Gitignore>,
    scope: &Scope,
) -> Result<Option<WorkspaceScan>> {
    if scope.incomplete {
        return Ok(None);
    }
    if scope.starts.is_empty() {
        return Ok(Some(WorkspaceScan::default()));
    }
    let scan = scan_with(
        root,
        walker_over(root, ignores, &scope.starts),
        None,
        true,
        None,
    )?;
    Ok((!scan.incomplete && scan.diagnostics.is_empty()).then_some(scan))
}

/// One walk with `walker`. With `batches`, the changed files go there as
/// the walk reads them instead of staying in the result.
fn scan_with(
    root: &Path,
    walker: ignore::Walk,
    index: Option<IndexedFiles<'_>>,
    list_entries: bool,
    mut batches: Option<Batches<'_>>,
) -> Result<WorkspaceScan> {
    let mut scan = WorkspaceScan::default();
    for entry in walker {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                record_walk_error(root, &error, &mut scan);
                continue;
            }
        };
        if entry.path() == root {
            continue;
        }
        let Some(file_type) = entry.file_type() else {
            continue;
        };
        let Ok(relative) = normalized_relative_path(root, entry.path(), "workspace_scan") else {
            unrepresentable_name(root, entry.path(), &mut scan);
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if file_type.is_dir() {
            if list_entries {
                scan.entries.push(ScannedEntry {
                    relative_path: relative,
                    name,
                    is_folder: true,
                    not_downloaded: false,
                    stamp: None,
                });
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if let Some(real_name) = placeholder_target(&name) {
            // `.Note.md.icloud` stands in for `Note.md` until it downloads.
            let real = match relative.rsplit_once('/') {
                Some((parent, _)) => format!("{parent}/{real_name}"),
                None => real_name.to_owned(),
            };
            scan.seen.insert(real.clone());
            if is_markdown_path(&real) {
                scan.not_downloaded.insert(real.clone());
            }
            if list_entries {
                scan.entries.push(ScannedEntry {
                    relative_path: real,
                    name: real_name.to_owned(),
                    is_folder: false,
                    not_downloaded: true,
                    stamp: None,
                });
            }
            continue;
        }
        let markdown = is_markdown_path(&relative);
        let metadata = match entry.metadata() {
            Ok(metadata) => Some(metadata),
            Err(error) => {
                scan.seen.insert(relative.clone());
                if markdown {
                    unreadable_file(&relative, &error.to_string(), &mut scan);
                }
                None
            }
        };
        let dataless = metadata.as_ref().is_some_and(is_dataless);
        if list_entries {
            scan.entries.push(ScannedEntry {
                relative_path: relative.clone(),
                name,
                is_folder: false,
                not_downloaded: dataless,
                stamp: metadata.as_ref().filter(|_| !dataless).map(file_stamp),
            });
        }
        let Some(metadata) = metadata else { continue };
        scan.seen.insert(relative.clone());
        if dataless {
            // Reading would start a download and block; keep the last index.
            if markdown {
                scan.not_downloaded.insert(relative);
            }
            continue;
        }
        let Some((indexed, forced)) = index else {
            continue;
        };
        let stamp = file_stamp(&metadata);
        if !forced.contains(&relative) && indexed.get(&relative) == Some(&stamp) {
            continue;
        }
        if !markdown {
            scan.changed_files.push((relative, stamp));
            if let Some(write) = batches.as_mut()
                && scan.changed.len() + scan.changed_files.len() >= REBUILD_BATCH
            {
                write(
                    std::mem::take(&mut scan.changed),
                    std::mem::take(&mut scan.changed_files),
                )?;
            }
            continue;
        }
        match std::fs::read(entry.path()) {
            Ok(bytes) => {
                let parsed = markdown::parse_markdown(&relative, &bytes);
                scan.changed.push((relative, bytes, stamp, parsed));
                if let Some(write) = batches.as_mut()
                    && scan.changed.len() + scan.changed_files.len() >= REBUILD_BATCH
                {
                    write(
                        std::mem::take(&mut scan.changed),
                        std::mem::take(&mut scan.changed_files),
                    )?;
                }
            }
            Err(error) => unreadable_file(&relative, &error.to_string(), &mut scan),
        }
    }
    Ok(scan)
}

/// Leave a file or folder whose name has no UTF-8 form exactly as it is,
/// and report the folder that holds it, which Noura can name.
fn unrepresentable_name(root: &Path, path: &Path, scan: &mut WorkspaceScan) {
    tracing::warn!("skipped a workspace name that has no UTF-8 form");
    let folder = path
        .parent()
        .and_then(|parent| normalized_relative_path(root, parent, "workspace_scan").ok())
        .filter(|folder| !folder.is_empty());
    scan.diagnostics.push(crate::Diagnostic {
        code: "unsupported_path".into(),
        message: "A file or folder name here has characters Noura can't represent, so Noura \
                  leaves it as it is. Rename it in another app to use it in Noura."
            .into(),
        relative_path: folder,
        object_id: None,
    });
}

fn unreadable_file(relative: &str, reason: &str, scan: &mut WorkspaceScan) {
    tracing::warn!(path = ?relative, reason, "a workspace file could not be read");
    scan.diagnostics.push(crate::Diagnostic {
        code: "unreadable_file".into(),
        message: "This file can't be read. Check that you have permission to open it.".into(),
        relative_path: Some(relative.to_owned()),
        object_id: None,
    });
}

/// Keep walking past a folder or file the walker could not open. The OS
/// reason goes to the log; the diagnostic names the path in plain words.
pub(super) fn record_walk_error(root: &Path, error: &ignore::Error, scan: &mut WorkspaceScan) {
    let path = walk_error_path(error);
    tracing::warn!(path = ?path, %error, "the workspace walk skipped an entry");
    let relative =
        path.and_then(|path| normalized_relative_path(root, path, "workspace_scan").ok());
    let Some(relative) = relative.filter(|relative| !relative.is_empty()) else {
        scan.incomplete = true;
        scan.diagnostics.push(crate::Diagnostic {
            code: "scan_incomplete".into(),
            message: "Some files couldn't be checked. They stay as they were until the next check."
                .into(),
            relative_path: None,
            object_id: None,
        });
        return;
    };
    if path.is_some_and(Path::is_file) {
        scan.seen.insert(relative.clone());
        unreadable_file(&relative, &error.to_string(), scan);
        return;
    }
    scan.diagnostics.push(crate::Diagnostic {
        code: "unreadable_folder".into(),
        message: "This folder can't be opened. Check that you have permission to open it.".into(),
        relative_path: Some(relative.clone()),
        object_id: None,
    });
    scan.unreadable_folders.push(relative);
}

fn walk_error_path(error: &ignore::Error) -> Option<&Path> {
    match error {
        ignore::Error::WithPath { path, .. } => Some(path),
        ignore::Error::WithDepth { err, .. } | ignore::Error::WithLineNumber { err, .. } => {
            walk_error_path(err)
        }
        ignore::Error::Loop { child, .. } => Some(child),
        _ => None,
    }
}

/// Whether the index reads the file at `relative` as Markdown. A Markdown
/// file attached to a chat is an ordinary file.
pub(super) fn is_markdown_path(relative: &str) -> bool {
    workspace_format::chat_files::chat_of_file(relative).is_none()
        && Path::new(relative)
            .extension()
            .and_then(|value| value.to_str())
            == Some("md")
}

/// The file an iCloud placeholder (`.Name.ext.icloud`) stands in for.
pub(super) fn placeholder_target(name: &str) -> Option<&str> {
    name.strip_prefix('.')?
        .strip_suffix(".icloud")
        .filter(|real| !real.is_empty() && !real.starts_with('.'))
        .filter(|_| !workspace_format::is_domain_marker(name))
}

/// Where iCloud keeps the placeholder for a file it has not downloaded.
pub(super) fn icloud_placeholder(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!(".{name}.icloud"))
}

/// Whether the file's content lives only in the cloud, so reading it would
/// start a download and block: a dataless file on macOS, or a file the
/// cloud provider marks offline or recall-on-access on Windows. Getting the
/// metadata reads no content.
pub fn is_online_only(metadata: &std::fs::Metadata) -> bool {
    is_dataless(metadata)
}

/// Read the whole workspace file at `path`, which `relative` names. A file
/// whose content lives only in the cloud, or that only an iCloud
/// placeholder stands for, fails with `file_not_downloaded` and is never
/// read, since reading it would start a download and block.
pub(crate) fn read_downloaded(path: &Path, relative: &str, operation: &str) -> Result<Vec<u8>> {
    ensure_downloaded(path, relative, operation)?;
    std::fs::read(path).map_err(|error| CoreError::io(error, operation, Some(relative)))
}

/// Fail with `file_not_downloaded` when the file at `path` exists only in
/// the cloud, before anything reads it.
pub(crate) fn ensure_downloaded(path: &Path, relative: &str, operation: &str) -> Result<()> {
    let online_only = match std::fs::symlink_metadata(path) {
        Ok(metadata) => is_dataless(&metadata),
        Err(error) => {
            error.kind() == std::io::ErrorKind::NotFound && icloud_placeholder(path).exists()
        }
    };
    if online_only {
        return Err(not_downloaded(relative, operation));
    }
    Ok(())
}

/// The error for a file this device hasn't downloaded from the cloud yet.
pub(crate) fn not_downloaded(relative: &str, operation: &str) -> CoreError {
    let mut error = CoreError::new(
        "file_not_downloaded",
        ErrorCategory::Filesystem,
        "This file isn't downloaded yet. Try again once it is.",
        operation,
    );
    error.retryable = true;
    error.path = Some(relative.to_owned());
    error
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(super) fn is_dataless(metadata: &std::fs::Metadata) -> bool {
    #[cfg(target_os = "ios")]
    use std::os::ios::fs::MetadataExt;
    #[cfg(target_os = "macos")]
    use std::os::macos::fs::MetadataExt;
    const SF_DATALESS: u32 = 0x4000_0000;
    metadata.st_flags() & SF_DATALESS != 0
}

#[cfg(windows)]
pub(super) fn is_dataless(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;
    const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
    const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
    metadata.file_attributes()
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
        != 0
}

#[cfg(not(any(target_os = "macos", target_os = "ios", windows)))]
pub(super) fn is_dataless(_metadata: &std::fs::Metadata) -> bool {
    false
}

/// A file's stamp, as its index row holds it. Windows tells when it last
/// changed a file only for one that's open, which would open every file on
/// each walk, so there a stamp holds the size and modification time alone.
pub(super) fn file_stamp(metadata: &std::fs::Metadata) -> FileStamp {
    #[cfg(unix)]
    let (changed, inode) = {
        use std::os::unix::fs::MetadataExt;
        let changed = metadata
            .ctime()
            .saturating_mul(1_000_000_000)
            .saturating_add(metadata.ctime_nsec());
        (changed, metadata.ino().cast_signed())
    };
    #[cfg(not(unix))]
    let (changed, inode) = (0, 0);
    FileStamp {
        size: metadata.len().min(i64::MAX as u64) as i64,
        modified: modified_ns(metadata),
        changed,
        inode,
    }
}

pub(super) fn modified_ns(metadata: &std::fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_nanos().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

/// Paths the index can contain: nothing under a dot folder, no dot files
/// except iCloud placeholders, and none of the reserved folders. Workspace
/// ignore patterns apply on top of this.
pub(super) fn is_index_candidate(relative: &Path) -> bool {
    let mut components = relative.components().peekable();
    let mut first = true;
    while let Some(component) = components.next() {
        let std::path::Component::Normal(name) = component else {
            return false;
        };
        let name = name.to_string_lossy();
        if first && matches!(name.as_ref(), "node_modules" | "target") {
            return false;
        }
        first = false;
        if name.starts_with('.') {
            let last = components.peek().is_none();
            if !(last && placeholder_target(&name).is_some()) {
                return false;
            }
        }
    }
    true
}

/// Walker over the paths the index and file browser show: the workspace
/// walker minus dot folders and dot files (iCloud placeholders stay).
pub(super) fn index_walker(root: &Path, ignore_patterns: &[String]) -> Result<ignore::Walk> {
    let ignores = Arc::new(compile_workspace_ignores(root, ignore_patterns)?);
    Ok(walker_over(root, ignores, &[root.to_owned()]))
}

/// [`index_walker`] from each of `starts`, which lie in the workspace at
/// `root`. The walker yields each start without checking it.
fn walker_over(
    root: &Path,
    ignores: Arc<ignore::gitignore::Gitignore>,
    starts: &[PathBuf],
) -> ignore::Walk {
    let filter_root = root.to_owned();
    let mut builder = WalkBuilder::new(&starts[0]);
    for start in &starts[1..] {
        builder.add(start);
    }
    builder
        .hidden(false)
        .ignore(false)
        .git_ignore(false)
        .git_global(false)
        .git_exclude(false)
        .parents(false)
        .filter_entry(move |entry| {
            let relative = entry
                .path()
                .strip_prefix(&filter_root)
                .unwrap_or(entry.path());
            if relative.as_os_str().is_empty() {
                return true;
            }
            // A folder whose name has no UTF-8 form is reported once, and
            // nothing inside it can be named either.
            if relative
                .parent()
                .is_some_and(|parent| parent.to_str().is_none())
            {
                return false;
            }
            let is_directory = entry.file_type().is_some_and(|kind| kind.is_dir());
            let name = entry.file_name().to_string_lossy();
            if name.starts_with('.') && (is_directory || placeholder_target(&name).is_none()) {
                return false;
            }
            is_visible_workspace_path(relative, is_directory, &ignores)
        })
        .build()
}

/// The watcher-thread hook that marks the index dirty when a visible path
/// changes. Paths this engine just wrote are skipped: the poller verifies
/// them against the journal and reconciles if they turn out to be external.
pub(super) fn dirty_marker(
    root: PathBuf,
    journal: Arc<Mutex<super::OwnWrites>>,
    watched: Arc<AtomicBool>,
) -> impl Fn(&notify::Event) + Send + Sync + 'static {
    move |event| {
        if watched.load(Ordering::Relaxed) {
            return;
        }
        for path in &event.paths {
            let Ok(relative) = path.strip_prefix(&root) else {
                continue;
            };
            if relative.as_os_str().is_empty() || !is_index_candidate(relative) {
                continue;
            }
            let key = relative.to_string_lossy().replace('\\', "/");
            if journal
                .lock()
                .map(|journal| journal.covers(&key, std::time::Instant::now()))
                .unwrap_or(false)
            {
                continue;
            }
            watched.store(true, Ordering::SeqCst);
            return;
        }
    }
}

pub(super) fn compile_workspace_ignores(
    root: &Path,
    patterns: &[String],
) -> Result<ignore::gitignore::Gitignore> {
    let mut builder = GitignoreBuilder::new(root);
    for pattern in patterns {
        builder.add_line(None, pattern).map_err(|error| {
            tracing::warn!(pattern, %error, "a workspace ignore pattern is invalid");
            let mut value = CoreError::validation(
                "invalid_ignore_pattern",
                "A workspace ignore pattern is invalid",
                "workspace_open",
            );
            value.details = Some(serde_json::json!({ "pattern": pattern }));
            value
        })?;
    }
    builder.build().map_err(|error| {
        tracing::warn!(%error, "the workspace ignore patterns could not be compiled");
        CoreError::validation(
            "invalid_ignore_pattern",
            "The workspace ignore patterns are invalid",
            "workspace_open",
        )
    })
}

pub(super) fn is_visible_workspace_path(
    relative: &Path,
    is_directory: bool,
    ignores: &ignore::gitignore::Gitignore,
) -> bool {
    if relative.as_os_str().is_empty() {
        return true;
    }
    if relative.starts_with(".noura")
        || relative.starts_with(".git")
        || relative.starts_with("node_modules")
        || relative.starts_with("target")
    {
        return false;
    }
    !ignores
        .matched_path_or_any_parents(relative, is_directory)
        .is_ignore()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CreateObjectInput;
    use crate::engine::reconcile::OBJECT_EVENT_BATCH_LIMIT;
    use tempfile::tempdir;

    fn open() -> (tempfile::TempDir, tempfile::TempDir, WorkspaceEngine) {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        (workspace, app_data, engine)
    }

    fn note(engine: &WorkspaceEngine, path: &str) -> WorkspaceObject {
        let created = engine
            .create_object(CreateObjectInput {
                object_type: "note".into(),
                title: "Note".into(),
                body: "Body\n".into(),
                relative_path: Some(path.into()),
                properties: BTreeMap::new(),
            })
            .unwrap();
        engine.get_object(&created.value.id).unwrap().unwrap()
    }

    #[cfg(unix)]
    fn diagnostic_codes(engine: &WorkspaceEngine) -> Vec<(String, Option<String>)> {
        engine
            .state()
            .diagnostics
            .into_iter()
            .map(|diagnostic| (diagnostic.code, diagnostic.relative_path))
            .collect()
    }

    #[cfg(unix)]
    fn set_mode(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_without_permission_is_skipped_and_its_files_stay_indexed() {
        let (workspace, _app, engine) = open();
        let object = note(&engine, "locked/kept.md");
        std::fs::write(workspace.path().join("open.md"), "# Open\n").unwrap();
        let locked = workspace.path().join("locked");
        set_mode(&locked, 0o000);
        // Permission bits do not stop root; nothing to test there.
        if std::fs::read_dir(&locked).is_ok() {
            set_mode(&locked, 0o755);
            return;
        }
        let reconciled = engine.reconcile();
        let entries = engine.list_workspace_entries();
        let codes = diagnostic_codes(&engine);
        let messages = engine.state().diagnostics;
        let kept = engine.get_object(&object.id);
        set_mode(&locked, 0o755);

        reconciled.unwrap();
        assert!(kept.unwrap().is_some());
        assert!(
            entries
                .unwrap()
                .iter()
                .any(|entry| entry.relative_path == "open.md")
        );
        assert!(codes.contains(&("unreadable_folder".into(), Some("locked".into()))));
        // Diagnostics carry plain words; OS error text stays in the log.
        assert!(
            messages
                .iter()
                .all(|diagnostic| !diagnostic.message.contains("os error"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_file_is_skipped_and_keeps_its_index_row() {
        let (workspace, _app, engine) = open();
        let object = note(&engine, "private.md");
        let path = workspace.path().join("private.md");
        std::fs::write(workspace.path().join("fresh.md"), "# Fresh\n").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{text}\nChanged externally\n")).unwrap();
        set_mode(&path, 0o000);
        if std::fs::read(&path).is_ok() {
            set_mode(&path, 0o644);
            return;
        }
        let reconciled = engine.reconcile();
        let kept = engine.get_object(&object.id);
        let codes = diagnostic_codes(&engine);
        let entries = engine.list_workspace_entries();
        set_mode(&path, 0o644);

        reconciled.unwrap();
        assert!(kept.unwrap().is_some());
        assert!(codes.contains(&("unreadable_file".into(), Some("private.md".into()))));
        assert!(
            entries
                .unwrap()
                .iter()
                .any(|entry| entry.relative_path == "fresh.md")
        );
        // Once readable again, the next walk picks up the external change.
        engine.reconcile().unwrap();
        assert!(
            engine
                .get_object(&object.id)
                .unwrap()
                .unwrap()
                .body
                .contains("Changed externally")
        );
        assert!(diagnostic_codes(&engine).is_empty());
    }

    #[test]
    fn an_icloud_placeholder_keeps_the_note_indexed_as_not_downloaded() {
        let (workspace, _app, engine) = open();
        let object = note(&engine, "Journal/today.md");
        let folder = workspace.path().join("Journal");
        std::fs::remove_file(folder.join("today.md")).unwrap();
        std::fs::write(folder.join(".today.md.icloud"), b"bplist").unwrap();
        std::fs::write(folder.join(".later.md.icloud"), b"bplist").unwrap();

        engine.reconcile().unwrap();

        assert!(engine.get_object(&object.id).unwrap().is_some());
        let entries = engine.list_workspace_entries().unwrap();
        let today = entries
            .iter()
            .find(|entry| entry.relative_path == "Journal/today.md")
            .unwrap();
        assert!(today.not_downloaded);
        assert_eq!(today.object_id.as_deref(), Some(object.id.as_str()));
        let later = entries
            .iter()
            .find(|entry| entry.relative_path == "Journal/later.md")
            .unwrap();
        assert!(later.not_downloaded);
        assert!(later.parse_status.is_none());
        assert!(
            !entries
                .iter()
                .any(|entry| entry.relative_path.contains(".icloud"))
        );
        let error = engine.read_raw_markdown("Journal/later.md").unwrap_err();
        assert_eq!(error.code, "file_not_downloaded");

        // Downloading replaces the placeholder with the file.
        std::fs::remove_file(folder.join(".later.md.icloud")).unwrap();
        std::fs::write(folder.join("later.md"), "# Later\n").unwrap();
        engine.reconcile().unwrap();
        let later = engine
            .list_workspace_entries()
            .unwrap()
            .into_iter()
            .find(|entry| entry.relative_path == "Journal/later.md")
            .unwrap();
        assert!(!later.not_downloaded);
        assert!(later.parse_status.is_some());
    }

    #[test]
    fn dot_paths_are_not_indexed_listed_or_reported_as_changes() {
        let (workspace, _app, engine) = open();
        std::fs::create_dir_all(workspace.path().join(".obsidian")).unwrap();
        std::fs::write(workspace.path().join(".obsidian/workspace.json"), b"{}").unwrap();
        std::fs::write(workspace.path().join(".obsidian/notes.md"), b"# Hidden\n").unwrap();
        std::fs::write(workspace.path().join(".DS_Store"), b"x").unwrap();
        std::fs::write(workspace.path().join("visible.md"), b"# Visible\n").unwrap();
        engine.reconcile().unwrap();

        let entries = engine.list_workspace_entries().unwrap();
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.relative_path.as_str())
                .collect::<Vec<_>>(),
            vec!["visible.md"]
        );
        assert_eq!(engine.state().indexed_files, 1);

        let mut events = engine.subscribe();
        let external = engine
            .process_external_changes(vec![
                workspace.path().join(".DS_Store"),
                workspace.path().join(".obsidian/workspace.json"),
                workspace.path().join(".obsidian/notes.md"),
            ])
            .unwrap();
        assert!(external.is_empty());
        assert!(events.try_recv().is_err());
    }

    #[test]
    fn a_changed_file_becomes_visible_once_the_watcher_reports_it() {
        let (workspace, _app, engine) = open();
        engine.reconcile().unwrap();
        assert!(!engine.watched.load(Ordering::SeqCst));
        std::fs::write(workspace.path().join("late.md"), "# Late\n").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !engine.watched.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(engine.watched.load(Ordering::SeqCst));
        engine.reconcile_if_needed().unwrap();
        let indexed = engine
            .index
            .lock()
            .unwrap()
            .workspace_entry_metadata()
            .unwrap();
        assert!(indexed.contains_key("late.md"));
    }

    #[test]
    fn a_watcher_overflow_rescans_and_reports_the_changed_paths() {
        let (workspace, _app, engine) = open();
        engine.reconcile().unwrap();
        std::fs::write(workspace.path().join("missed.md"), "# Missed\n").unwrap();
        // Drop whatever the native watcher queued, then simulate the loss.
        let _ = engine
            .watcher
            .drain_coalesced(std::time::Duration::from_millis(200));
        engine.watcher.simulate_overflow();
        let mut events = engine.subscribe();
        let changed = engine
            .poll_external_changes(std::time::Duration::from_millis(1))
            .unwrap();
        assert_eq!(changed, vec!["missed.md".to_owned()]);
        let mut types = Vec::new();
        while let Ok(event) = events.try_recv() {
            types.push(event.event_type);
        }
        assert!(types.contains(&"file:changed".to_owned()));
    }

    #[test]
    fn bulk_external_changes_arrive_as_one_batched_event() {
        let (workspace, _app, engine) = open();
        engine.reconcile().unwrap();
        for index in 0..(OBJECT_EVENT_BATCH_LIMIT + 8) {
            let id = crate::new_object_id("note");
            std::fs::write(
                workspace.path().join(format!("bulk-{index}.md")),
                format!("---\nid: {id}\ntype: note\n---\n\n# Bulk {index}\n"),
            )
            .unwrap();
        }
        let mut events = engine.subscribe();
        engine.reconcile().unwrap();
        let mut received = Vec::new();
        while let Ok(event) = events.try_recv() {
            received.push(event);
        }
        let batches = received
            .iter()
            .filter(|event| event.event_type == "objects:changed")
            .collect::<Vec<_>>();
        assert_eq!(batches.len(), 1);
        assert_eq!(
            batches[0].payload["changes"].as_array().unwrap().len(),
            OBJECT_EVENT_BATCH_LIMIT + 8
        );
        assert_eq!(batches[0].payload["changes"][0]["event"], "object:created");
        assert!(
            !received
                .iter()
                .any(|event| event.event_type == "object:created")
        );
    }

    #[test]
    fn index_candidates_exclude_dot_paths_but_keep_icloud_placeholders() {
        for (path, expected) in [
            ("note.md", true),
            ("folder/note.md", true),
            ("folder/.note.md.icloud", true),
            (".DS_Store", false),
            (".obsidian/workspace.json", false),
            (".obsidian/.note.md.icloud", false),
            ("folder/.hidden.md", false),
            ("node_modules/pkg/readme.md", false),
            ("target/doc.md", false),
            ("docs/target/doc.md", true),
        ] {
            assert_eq!(is_index_candidate(Path::new(path)), expected, "{path}");
        }
    }
}
