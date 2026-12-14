//! The toolchain client: holds the newest signed manifest, downloads only
//! what a run asks for, checks each download's size and BLAKE3 hash,
//! unpacks it into `toolchains/<id>/` and shares it across runs.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;

use super::manifest::{
    self, Manifest, ManifestError, Part, Platform, Tool, Toolchain, VerifyOptions,
};
use super::unpack::unpack;
use super::{MANIFEST_PUBLIC_KEY, MANIFEST_URL};

/// How long a toolchain no run used stays in the cache.
pub const UNUSED_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// How often the client fetches the manifest.
pub const REFRESH_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// How soon the client tries again after a failed fetch.
const RETRY_AFTER: Duration = Duration::from_secs(60 * 60);

/// The largest signature file the client reads.
const MAX_SIGNATURE_BYTES: usize = 16 * 1024;

/// Leftovers of an install that never finished go after this long.
const STALE_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// The time, behind a trait so tests can move it.
pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
}

/// The system's clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

/// How to reach and check the manifest.
#[derive(Clone)]
pub struct ClientOptions {
    pub manifest_url: String,
    /// The signature's address; the manifest's with `.minisig` added by
    /// default.
    pub signature_url: String,
    /// The minisign public key manifests must verify under. `None` in a
    /// build without one, where every toolchain is unavailable.
    pub public_key: Option<String>,
    /// The platform whose toolchains runs use. This computer's by default.
    pub platform: Option<Platform>,
    pub clock: Arc<dyn Clock>,
    /// Lets manifests name `http://` addresses on loopback, for tests'
    /// local servers. Never set in a shipped build.
    pub allow_loopback_http: bool,
}

impl Default for ClientOptions {
    /// Noura's published manifest and the key this build carries.
    fn default() -> Self {
        Self {
            manifest_url: MANIFEST_URL.to_owned(),
            signature_url: format!("{MANIFEST_URL}.minisig"),
            public_key: MANIFEST_PUBLIC_KEY.map(str::to_owned),
            platform: Platform::current(),
            clock: Arc::new(SystemClock),
            allow_loopback_http: false,
        }
    }
}

/// Why the client couldn't give a run its toolchain, or couldn't take a
/// new manifest.
#[derive(Debug, thiserror::Error)]
pub enum ToolchainError {
    /// A run asked for a toolchain this device doesn't have and can't get
    /// now. The run's tool reports `toolchain_unavailable`.
    #[error("{tool} isn't available: {reason}")]
    Unavailable { tool: Tool, reason: String },
    /// A fetched manifest failed its checks.
    #[error("{0}")]
    Manifest(#[from] ManifestError),
    /// The manifest couldn't be fetched.
    #[error("couldn't fetch the toolchain manifest: {0}")]
    Fetch(String),
    /// This build carries no manifest key.
    #[error("this build has no toolchain manifest key")]
    NoKey,
    #[error("{context}: {source}")]
    Io {
        context: &'static str,
        #[source]
        source: io::Error,
    },
}

impl ToolchainError {
    /// The error code a run's tool result carries.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable { .. } => "toolchain_unavailable",
            Self::Manifest(_) => "toolchain_manifest_refused",
            Self::Fetch(_) => "toolchain_manifest_unreachable",
            Self::NoKey => "toolchain_manifest_key_missing",
            Self::Io { .. } => "toolchain_io",
        }
    }
}

fn io_error(context: &'static str) -> impl FnOnce(io::Error) -> ToolchainError {
    move |source| ToolchainError::Io { context, source }
}

/// What a refresh did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refresh {
    /// The client took a newer manifest.
    Updated { version: u64 },
    /// The fetched manifest was the one the client holds.
    Unchanged { version: u64 },
}

/// A toolchain ready to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub tool: Tool,
    pub version: String,
    /// The toolchain's BLAKE3 identity, which names its folder.
    pub id: String,
    /// `toolchains/<id>/`.
    pub folder: PathBuf,
    /// The program to run.
    pub executable: PathBuf,
}

/// One toolchain a run used, for its checkpoint (ticket 29).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsedToolchain {
    pub version: String,
    pub id: String,
    /// The program, relative to the toolchain's folder.
    pub executable: String,
}

/// The manifest and toolchains a run used, so another device can install
/// the same ones before it takes the run over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsedToolchains {
    /// The newest manifest version the run took a toolchain from.
    pub manifest_version: Option<u64>,
    pub tools: BTreeMap<Tool, UsedToolchain>,
}

/// The toolchain client for one device. Cheap to clone.
#[derive(Clone)]
pub struct ToolchainClient {
    inner: Arc<Inner>,
}

struct Inner {
    root: PathBuf,
    options: ClientOptions,
    http: reqwest::Client,
    manifest: RwLock<Option<Arc<Manifest>>>,
    last_fetch: Mutex<Option<SystemTime>>,
    /// One gate per toolchain being installed in this process.
    gates: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// How many runs hold each toolchain.
    leases: Mutex<HashMap<String, usize>>,
}

impl ToolchainClient {
    /// Opens the cache in `<app_data>/toolchains` and the manifest it
    /// holds, if that still verifies.
    pub fn open(app_data: &Path, options: ClientOptions) -> Result<Self, ToolchainError> {
        let root = app_data.join("toolchains");
        fs::create_dir_all(root.join(".downloads"))
            .map_err(io_error("couldn't create the toolchain cache"))?;
        fs::create_dir_all(root.join(".locks"))
            .map_err(io_error("couldn't create the toolchain cache"))?;
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .read_timeout(Duration::from_secs(60))
            .user_agent(concat!("Noura/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| ToolchainError::Fetch(error.to_string()))?;
        let client = Self {
            inner: Arc::new(Inner {
                root,
                options,
                http,
                manifest: RwLock::new(None),
                last_fetch: Mutex::new(None),
                gates: Mutex::new(HashMap::new()),
                leases: Mutex::new(HashMap::new()),
            }),
        };
        client.load_held();
        Ok(client)
    }

    /// The cache folder. Sandboxed commands read and run from it
    /// (`Policy::with_read_and_run`).
    pub fn cache(&self) -> &Path {
        &self.inner.root
    }

    /// The platform runs take toolchains for.
    pub fn platform(&self) -> Option<Platform> {
        self.inner.options.platform
    }

    /// The manifest the client holds.
    pub fn manifest(&self) -> Option<Arc<Manifest>> {
        read(&self.inner.manifest).clone()
    }

    fn verify_options(&self) -> VerifyOptions {
        VerifyOptions {
            allow_loopback_http: self.inner.options.allow_loopback_http,
        }
    }

    fn load_held(&self) {
        let Some(key) = &self.inner.options.public_key else {
            return;
        };
        let path = self.inner.root.join("manifest.json");
        let (Ok(bytes), Ok(signature)) = (
            fs::read(&path),
            fs::read_to_string(self.inner.root.join("manifest.json.minisig")),
        ) else {
            return;
        };
        match manifest::verify_with(&bytes, &signature, key, self.verify_options()) {
            Ok(held) => *write(&self.inner.manifest) = Some(Arc::new(held)),
            Err(error) => tracing::warn!(%error, "the held toolchain manifest no longer verifies"),
        }
    }

    /// Whether a day passed since the last successful fetch, or none
    /// happened.
    pub fn refresh_due(&self) -> bool {
        let last = *lock(&self.inner.last_fetch);
        last.is_none_or(|last| {
            self.inner
                .options
                .clock
                .now()
                .duration_since(last)
                .is_ok_and(|age| age >= REFRESH_EVERY)
        })
    }

    /// Fetches the manifest and its signature, checks them, and takes the
    /// manifest when it's newer than the one held.
    pub async fn refresh(&self) -> Result<Refresh, ToolchainError> {
        let key = self
            .inner
            .options
            .public_key
            .clone()
            .ok_or(ToolchainError::NoKey)?;
        let bytes = self
            .fetch_small(
                &self.inner.options.manifest_url,
                manifest::MAX_MANIFEST_BYTES,
            )
            .await?;
        let signature = self
            .fetch_small(&self.inner.options.signature_url, MAX_SIGNATURE_BYTES)
            .await?;
        let signature = String::from_utf8(signature)
            .map_err(|_| ToolchainError::Manifest(ManifestError::BadSignature))?;
        let offered = manifest::verify_with(&bytes, &signature, &key, self.verify_options())?;
        let version = offered.version;
        let held = self.manifest();
        let newer = manifest::accept(held.as_deref(), &offered)?;
        if newer {
            let root = &self.inner.root;
            write_atomically(&root.join("manifest.json.minisig"), signature.as_bytes())
                .map_err(io_error("couldn't keep the toolchain manifest"))?;
            write_atomically(&root.join("manifest.json"), &bytes)
                .map_err(io_error("couldn't keep the toolchain manifest"))?;
            *write(&self.inner.manifest) = Some(Arc::new(offered));
        }
        *lock(&self.inner.last_fetch) = Some(self.inner.options.clock.now());
        Ok(if newer {
            Refresh::Updated { version }
        } else {
            Refresh::Unchanged { version }
        })
    }

    /// Refreshes now, then once a day, and an hour after a failure. Runs
    /// until the task holding it ends; Noura starts it once at launch.
    pub async fn keep_fresh(&self) {
        loop {
            let wait = match self.refresh().await {
                Ok(refresh) => {
                    tracing::debug!(?refresh, "checked the toolchain manifest");
                    REFRESH_EVERY
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't refresh the toolchain manifest");
                    RETRY_AFTER
                }
            };
            tokio::time::sleep(wait).await;
        }
    }

    async fn fetch_small(&self, url: &str, limit: usize) -> Result<Vec<u8>, ToolchainError> {
        let fetch = |error: reqwest::Error| ToolchainError::Fetch(error.without_url().to_string());
        let mut response = self
            .inner
            .http
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(fetch)?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(fetch)? {
            body.extend_from_slice(&chunk);
            if body.len() > limit {
                return Err(ToolchainError::Manifest(ManifestError::TooLarge));
            }
        }
        Ok(body)
    }

    /// The manifest, fetching it first when the client holds none.
    async fn current_manifest(&self) -> Result<Arc<Manifest>, ToolchainError> {
        if let Some(manifest) = self.manifest() {
            return Ok(manifest);
        }
        self.refresh().await?;
        self.manifest()
            .ok_or_else(|| ToolchainError::Fetch("no manifest".into()))
    }

    /// The toolchains of one run. Dropping it lets garbage collection
    /// remove what only it used.
    pub fn open_run(&self) -> RunToolchains {
        RunToolchains {
            client: self.clone(),
            used: Mutex::new(UsedToolchains::default()),
            held: Mutex::new(Vec::new()),
        }
    }

    /// Downloads and unpacks every toolchain the manifest pins for
    /// `platform`, for a runner image (ticket 33) or a setting that
    /// fetches them ahead of time.
    pub async fn prefetch(&self, platform: Platform) -> Result<Vec<Installed>, ToolchainError> {
        let manifest = self.current_manifest().await?;
        let tools = manifest
            .platforms
            .get(&platform)
            .cloned()
            .unwrap_or_default();
        let mut installed = Vec::new();
        for (tool, toolchain) in tools {
            let found = self
                .install(tool, &toolchain)
                .await
                .map_err(|reason| ToolchainError::Unavailable { tool, reason })?;
            installed.push(found);
        }
        Ok(installed)
    }

    /// Installs `toolchain` unless the cache has it, and marks it used.
    async fn install(&self, tool: Tool, toolchain: &Toolchain<Part>) -> Result<Installed, String> {
        let id = toolchain.id();
        let folder = self.inner.root.join(&id);
        let installed = Installed {
            tool,
            version: toolchain.version.clone(),
            id: id.clone(),
            executable: folder.join(&toolchain.executable),
            folder: folder.clone(),
        };
        if !folder.is_dir() {
            let gate = {
                let mut gates = lock(&self.inner.gates);
                Arc::clone(gates.entry(id.clone()).or_default())
            };
            let _gate = gate.lock().await;
            let lock_path = self.inner.root.join(".locks").join(format!("{id}.lock"));
            let _file_lock = tokio::task::spawn_blocking(move || lock_file(&lock_path))
                .await
                .map_err(|error| error.to_string())?
                .map_err(|error| format!("couldn't lock the toolchain cache: {error}"))?;
            if !folder.is_dir() {
                self.unpack_into_cache(tool, toolchain, &id).await?;
            }
        }
        self.touch(&id);
        Ok(installed)
    }

    async fn unpack_into_cache(
        &self,
        tool: Tool,
        toolchain: &Toolchain<Part>,
        id: &str,
    ) -> Result<(), String> {
        let root = &self.inner.root;
        let staging = root.join(format!(".staging-{id}-{}", unique()));
        let result = async {
            fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
            for part in &toolchain.parts {
                let download = self.download(tool, part).await?;
                let into = staging.join(&part.into);
                let format = part.format;
                let unpacked = tokio::task::spawn_blocking({
                    let download = download.clone();
                    move || {
                        fs::create_dir_all(&into)?;
                        unpack(&download, format, &into)
                    }
                })
                .await
                .map_err(|error| error.to_string())?;
                let _ = fs::remove_file(&download);
                unpacked.map_err(|error| format!("couldn't unpack {tool}: {error}"))?;
            }
            if let Some(site) = &toolchain.site_packages {
                enable_site_packages(&staging, site)
                    .map_err(|error| format!("couldn't set up {tool}: {error}"))?;
            }
            let executable = staging.join(&toolchain.executable);
            if !executable.is_file() {
                return Err(format!(
                    "{tool}'s download holds no {}",
                    toolchain.executable
                ));
            }
            if tool == Tool::Chrome {
                configure_chrome_sandbox(&executable).await;
            }
            rename_folder(&staging, &root.join(id))
                .await
                .map_err(|error| error.to_string())
        }
        .await;
        if result.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        result
    }

    /// Downloads one part into `.downloads`, checking its size as it
    /// arrives and its hash at the end. A part that doesn't match is
    /// deleted.
    async fn download(&self, tool: Tool, part: &Part) -> Result<PathBuf, String> {
        let path =
            self.inner
                .root
                .join(".downloads")
                .join(format!("{}-{}.part", part.blake3, unique()));
        let result = self.download_to(part, &path).await;
        if result.is_err() {
            let _ = tokio::fs::remove_file(&path).await;
        }
        result
            .map(|()| path)
            .map_err(|reason| format!("couldn't download {tool}: {reason}"))
    }

    async fn download_to(&self, part: &Part, path: &Path) -> Result<(), String> {
        let mismatch = || "the download didn't match the manifest".to_owned();
        let mut response = self
            .inner
            .http
            .get(&part.url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| error.without_url().to_string())?;
        if response
            .content_length()
            .is_some_and(|length| length != part.size)
        {
            return Err(mismatch());
        }
        let mut file = tokio::fs::File::create(path)
            .await
            .map_err(|error| error.to_string())?;
        let mut hasher = blake3::Hasher::new();
        let mut received: u64 = 0;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| error.without_url().to_string())?
        {
            received += chunk.len() as u64;
            if received > part.size {
                return Err(mismatch());
            }
            hasher.update(&chunk);
            file.write_all(&chunk)
                .await
                .map_err(|error| error.to_string())?;
        }
        file.flush().await.map_err(|error| error.to_string())?;
        if received != part.size || hasher.finalize().to_hex().as_str() != part.blake3 {
            return Err(mismatch());
        }
        Ok(())
    }

    /// Records that a run used toolchain `id` now.
    fn touch(&self, id: &str) {
        let seconds = since_epoch(self.inner.options.clock.now());
        let path = self.inner.root.join(format!("{id}.used"));
        if let Err(error) = write_atomically(&path, seconds.to_string().as_bytes()) {
            tracing::warn!(%error, "couldn't record a toolchain's use");
        }
    }

    /// Removes each toolchain no run used for 30 days and no open run
    /// holds, and leftovers of installs that never finished. Returns the
    /// IDs it removed.
    pub fn collect_garbage(&self) -> io::Result<Vec<String>> {
        let now = self.inner.options.clock.now();
        let root = &self.inner.root;
        let leased: Vec<String> = lock(&self.inner.leases)
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(id, _)| id.clone())
            .collect();
        let mut removed = Vec::new();
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if is_id(&name) && path.is_dir() {
                if leased.contains(&name) {
                    continue;
                }
                let last = fs::read_to_string(root.join(format!("{name}.used")))
                    .ok()
                    .and_then(|text| text.trim().parse::<u64>().ok())
                    .map(|seconds| UNIX_EPOCH + Duration::from_secs(seconds))
                    .or_else(|| entry.metadata().and_then(|m| m.modified()).ok());
                let unused = last
                    .is_none_or(|last| now.duration_since(last).is_ok_and(|age| age >= UNUSED_FOR));
                if unused {
                    remove_tree(&path)?;
                    let _ = fs::remove_file(root.join(format!("{name}.used")));
                    let _ = fs::remove_file(root.join(".locks").join(format!("{name}.lock")));
                    removed.push(name);
                }
            } else if name.starts_with(".staging-") && older_than(&path, now, STALE_AFTER) {
                remove_tree(&path)?;
            }
        }
        for entry in fs::read_dir(root.join(".downloads"))? {
            let path = entry?.path();
            if older_than(&path, now, STALE_AFTER) {
                let _ = fs::remove_file(&path);
            }
        }
        Ok(removed)
    }
}

/// The toolchains one run uses. A run keeps the version it first used of
/// each tool, even when a newer manifest arrives meanwhile.
pub struct RunToolchains {
    client: ToolchainClient,
    used: Mutex<UsedToolchains>,
    held: Mutex<Vec<String>>,
}

impl RunToolchains {
    /// The toolchain `tool` for this computer, installing it on first use.
    /// Fails with `toolchain_unavailable`, naming the tool, when the
    /// device can't get it now, as offline.
    pub async fn ensure(&self, tool: Tool) -> Result<Installed, ToolchainError> {
        let unavailable = |reason: String| ToolchainError::Unavailable { tool, reason };
        let client = &self.client;
        let platform = client
            .platform()
            .ok_or_else(|| unavailable("Noura pins no toolchains for this computer".into()))?;
        let manifest = client
            .current_manifest()
            .await
            .map_err(|error| unavailable(error.to_string()))?;
        // The toolchain this run used before, while this device has it,
        // so a new manifest never changes a tool under a running run.
        let earlier = lock(&self.used).tools.get(&tool).cloned();
        if let Some(earlier) = earlier {
            let folder = client.inner.root.join(&earlier.id);
            if folder.is_dir() {
                client.touch(&earlier.id);
                return Ok(Installed {
                    tool,
                    version: earlier.version,
                    executable: folder.join(&earlier.executable),
                    id: earlier.id,
                    folder,
                });
            }
        }
        let toolchain = manifest
            .toolchain(platform, tool)
            .ok_or_else(|| unavailable(format!("the manifest pins no {tool} for {platform}")))?;
        let installed = client.install(tool, toolchain).await.map_err(unavailable)?;
        self.hold(&installed.id);
        let mut used = lock(&self.used);
        used.manifest_version = Some(
            used.manifest_version
                .map_or(manifest.version, |version| version.max(manifest.version)),
        );
        used.tools.insert(
            tool,
            UsedToolchain {
                version: installed.version.clone(),
                id: installed.id.clone(),
                executable: toolchain.executable.clone(),
            },
        );
        Ok(installed)
    }

    /// The manifest version and toolchains this run used so far.
    pub fn used(&self) -> UsedToolchains {
        lock(&self.used).clone()
    }

    fn hold(&self, id: &str) {
        let mut held = lock(&self.held);
        if held.iter().any(|existing| existing == id) {
            return;
        }
        held.push(id.to_owned());
        *lock(&self.client.inner.leases)
            .entry(id.to_owned())
            .or_default() += 1;
    }
}

impl Drop for RunToolchains {
    fn drop(&mut self) {
        let held = std::mem::take(&mut *lock(&self.held));
        let mut leases = lock(&self.client.inner.leases);
        for id in held {
            if let Some(count) = leases.get_mut(&id) {
                *count = count.saturating_sub(1);
            }
        }
    }
}

/// On Windows, Chrome runs its network service and other helpers in
/// AppContainer sandboxes, which can read Chrome's folder only when its
/// ACL lets them. Chrome's installer grants that, and an unpacked Chrome
/// for Testing in your app data doesn't have it: the network service
/// fails to start and no page loads. Chrome's own `setup.exe` applies the
/// installer's grants to a folder, as Puppeteer does after it unpacks
/// Chrome. It runs before the folder moves into place, so no run starts
/// Chrome without them. A failure leaves Chrome as it is and is logged.
async fn configure_chrome_sandbox(executable: &Path) {
    #[cfg(windows)]
    {
        let Some(folder) = executable.parent() else {
            return;
        };
        let setup = folder.join("setup.exe");
        if !setup.is_file() {
            return;
        }
        let run = tokio::process::Command::new(&setup)
            .arg(format!(
                "--configure-browser-in-directory={}",
                folder.display()
            ))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .status();
        match tokio::time::timeout(std::time::Duration::from_secs(120), run).await {
            Ok(Ok(status)) if status.success() => {}
            outcome => tracing::warn!(
                ?outcome,
                "Chrome's setup.exe couldn't configure its sandbox's access"
            ),
        }
    }
    #[cfg(not(windows))]
    let _ = executable;
}

/// Adds `site` and `import site` to the embeddable Python's `._pth` file,
/// which otherwise keeps `pip` and every package off its path.
fn enable_site_packages(folder: &Path, site: &str) -> io::Result<()> {
    let pth = fs::read_dir(folder)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.extension().is_some_and(|ext| ext == "_pth")
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("python"))
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no ._pth file"))?;
    let mut text = fs::read_to_string(&pth)?;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&site.replace('/', "\\"));
    text.push_str("\nimport site\n");
    fs::write(&pth, text)
}

/// Renames a freshly unpacked folder. On Windows a virus scanner can hold
/// a new file for a moment, which fails the rename with access denied, so
/// the rename tries again for up to 5 seconds.
async fn rename_folder(from: &Path, to: &Path) -> io::Result<()> {
    let mut wait = Duration::from_millis(50);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        match fs::rename(from, to) {
            Err(error)
                if cfg!(windows)
                    && error.kind() == io::ErrorKind::PermissionDenied
                    && std::time::Instant::now() < deadline =>
            {
                tokio::time::sleep(wait).await;
                wait = (wait * 2).min(Duration::from_millis(500));
            }
            result => return result,
        }
    }
}

fn lock_file(path: &Path) -> io::Result<fs::File> {
    use fs2::FileExt;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    file.lock_exclusive()?;
    Ok(file)
}

fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension(format!("tmp-{}", unique()));
    fs::write(&temporary, bytes)?;
    fs::rename(&temporary, path).inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })
}

/// Removes a folder tree, making read-only files writable first, as
/// Windows requires.
fn remove_tree(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) if cfg!(windows) => {
            for entry in walk(path) {
                if let Ok(metadata) = fs::metadata(&entry) {
                    let mut permissions = metadata.permissions();
                    #[allow(clippy::permissions_set_readonly_false)]
                    permissions.set_readonly(false);
                    let _ = fs::set_permissions(&entry, permissions);
                }
            }
            fs::remove_dir_all(path)
        }
        Err(error) => Err(error),
    }
}

fn walk(path: &Path) -> Vec<PathBuf> {
    let mut out = vec![path.to_path_buf()];
    let mut index = 0;
    while index < out.len() {
        if let Ok(entries) = fs::read_dir(&out[index]) {
            out.extend(entries.filter_map(Result::ok).map(|entry| entry.path()));
        }
        index += 1;
    }
    out
}

fn older_than(path: &Path, now: SystemTime, age: Duration) -> bool {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|modified| {
            now.duration_since(modified)
                .is_ok_and(|elapsed| elapsed >= age)
        })
}

fn is_id(name: &str) -> bool {
    name.len() == 64
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn since_epoch(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// A name no other install in this process or another one uses.
fn unique() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos());
    format!(
        "{}-{}-{nanos}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn read<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn write<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
