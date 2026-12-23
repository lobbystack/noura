//! What a command may touch: ADR 0011's policy table.
//!
//! | Path | Access |
//! |---|---|
//! | The run's scratch folder | Read and write |
//! | The staged workspace | Read, and write inside the Orb's `writes` |
//! | The toolchain cache | Read and run |
//! | System and application folders | Read and run |
//! | Everything else | Denied |
//!
//! Network goes only to the egress proxy on a loopback port, when one is
//! set: each command's own (`StartRequest::proxy`), or the policy's.
//! Without a proxy, commands have no network.
//!
//! The same policy gives Full access its folders and environment, without
//! the sandbox.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::RuntimeError;
use crate::folders::RunFolders;
use crate::stage::StageGrant;

/// How long a command may run before the runtime ends it.
pub const DEFAULT_TIME_LIMIT: Duration = Duration::from_secs(10 * 60);

/// The default memory cap: address space on Linux, committed memory on
/// Windows. Generous, because Linux counts reserved address space, and
/// runtimes such as V8 reserve several gigabytes they never touch.
pub const DEFAULT_MEMORY_LIMIT: u64 = 16 << 30;

/// Bounds on one command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Wall-clock time before the runtime terminates the command.
    pub time: Duration,
    /// Memory cap in bytes where the platform offers one: `RLIMIT_AS` on
    /// Linux and the job object on Windows. macOS has no enforced cap.
    pub memory: Option<u64>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            time: DEFAULT_TIME_LIMIT,
            memory: Some(DEFAULT_MEMORY_LIMIT),
        }
    }
}

/// The policy for one run's commands.
#[derive(Debug, Clone)]
pub struct Policy {
    folders: RunFolders,
    read_and_run: Vec<PathBuf>,
    path_entries: Vec<PathBuf>,
    denied: Vec<PathBuf>,
    proxy: Option<SocketAddr>,
    limits: Limits,
    stage: Option<StageGrant>,
    docs_dir: Option<PathBuf>,
}

impl Policy {
    /// The platform's defaults for a run: its scratch folder, the system
    /// and application folders, no network and the default limits.
    pub fn new(folders: RunFolders) -> Self {
        let mut read_and_run = application_folders();
        read_and_run.extend(rust_toolchain_folders());
        Self {
            folders,
            read_and_run,
            path_entries: Vec::new(),
            denied: secret_folders(),
            proxy: None,
            limits: Limits::default(),
            stage: None,
            docs_dir: None,
        }
    }

    /// Mounts the read-only bundled documentation folder as `$NOURA_DOCS`.
    pub fn with_docs_dir(mut self, folder: impl Into<PathBuf>) -> Self {
        let folder = folder.into();
        if !self.read_and_run.contains(&folder) {
            self.read_and_run.push(folder.clone());
        }
        self.docs_dir = Some(folder);
        self
    }

    pub fn docs_dir(&self) -> Option<&Path> {
        self.docs_dir.as_deref()
    }

    /// Lets commands read the run's staged workspace and write the paths
    /// `grant` names in it ([`crate::Stage::grant`]), and points
    /// `$NOURA_WORKSPACE` at it.
    pub fn with_stage(mut self, grant: StageGrant) -> Self {
        self.stage = Some(grant);
        self
    }

    pub fn stage(&self) -> Option<&StageGrant> {
        self.stage.as_ref()
    }

    /// Adds a folder commands may read and run from, such as the toolchain
    /// cache (ticket 24).
    pub fn with_read_and_run(mut self, folder: impl Into<PathBuf>) -> Self {
        self.read_and_run.push(folder.into());
        self
    }

    /// Puts a folder at the front of the commands' `PATH`. Pair it with
    /// [`Policy::with_read_and_run`] unless a system folder holds it.
    pub fn with_path_entry(mut self, folder: impl Into<PathBuf>) -> Self {
        self.path_entries.push(folder.into());
        self
    }

    /// Denies a folder even inside a folder the policy allows.
    pub fn with_denied(mut self, folder: impl Into<PathBuf>) -> Self {
        self.denied.push(folder.into());
        self
    }

    /// Lets commands reach the egress proxy at `address`, which must be on
    /// loopback: `local_core::egress_proxy::EgressProxy::address`. Full
    /// access ignores it.
    pub fn with_proxy(mut self, address: SocketAddr) -> Result<Self, RuntimeError> {
        if !address.ip().is_loopback() {
            return Err(RuntimeError::ProxyNotLoopback);
        }
        self.proxy = Some(address);
        Ok(self)
    }

    /// Replaces the default limits.
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    pub fn folders(&self) -> &RunFolders {
        &self.folders
    }

    /// The folders commands may read and run from, beyond the system
    /// folders each sandbox backend already allows.
    pub fn read_and_run(&self) -> &[PathBuf] {
        &self.read_and_run
    }

    pub fn denied(&self) -> &[PathBuf] {
        &self.denied
    }

    pub fn proxy(&self) -> Option<SocketAddr> {
        self.proxy
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// The `PATH` every command gets: the policy's own entries, the
    /// platform's system folders, then the entries of this process's `PATH`
    /// that lie inside a folder the policy allows. A command never sees a
    /// `PATH` entry in your home folder.
    pub fn command_path(&self) -> Vec<PathBuf> {
        let mut entries: Vec<PathBuf> = self.path_entries.clone();
        entries.extend(system_path());
        if let Some(host) = std::env::var_os("PATH") {
            entries.extend(std::env::split_paths(&host).filter(|entry| self.allows_reading(entry)));
        }
        let mut seen = std::collections::HashSet::new();
        entries.retain(|entry| entry.is_absolute() && seen.insert(entry.clone()));
        entries
    }

    /// The environment of every command, sandboxed or not. `extra` comes
    /// first, so the run's own variables (`HOME`, `NOURA_SCRATCH`,
    /// `NOURA_WORKSPACE`, the temporary folder and `PATH`) win over it.
    pub fn environment(&self, extra: &[(String, String)]) -> Vec<(String, String)> {
        let mut env: Vec<(String, String)> = Vec::new();
        let mut set = |key: &str, value: String| {
            env.retain(|(existing, _)| !same_key(existing, key));
            env.push((key.to_owned(), value));
        };
        for name in INHERITED {
            if let Ok(value) = std::env::var(name) {
                set(name, value);
            }
        }
        for (key, value) in extra {
            set(key, value.clone());
        }
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let folders = &self.folders;
        let path = std::env::join_paths(self.command_path())
            .map(|joined| joined.to_string_lossy().into_owned())
            .unwrap_or_default();
        set("PATH", path);
        set("HOME", text(folders.home()));
        set("NOURA_SCRATCH", text(folders.scratch()));
        if let Some(stage) = &self.stage {
            set("NOURA_WORKSPACE", text(&stage.root));
        }
        if let Some(docs_dir) = &self.docs_dir {
            set("NOURA_DOCS", text(docs_dir));
        }
        if cfg!(windows) {
            set("PSModulePath", self.powershell_modules());
            set("USERPROFILE", text(folders.home()));
            set(
                "APPDATA",
                text(&folders.home().join("AppData").join("Roaming")),
            );
            set(
                "LOCALAPPDATA",
                text(&folders.home().join("AppData").join("Local")),
            );
            set("TEMP", text(folders.tmp()));
            set("TMP", text(folders.tmp()));
        } else {
            set("TMPDIR", text(folders.tmp()));
        }
        env
    }

    /// PowerShell's module folders: this process's `PSModulePath` entries
    /// that a command may read, or Windows PowerShell's own.
    fn powershell_modules(&self) -> String {
        let mut entries: Vec<PathBuf> = std::env::var_os("PSModulePath")
            .map(|value| {
                std::env::split_paths(&value)
                    .filter(|entry| entry.is_absolute() && self.allows_reading(entry))
                    .collect()
            })
            .unwrap_or_default();
        if entries.is_empty()
            && let Some(root) = std::env::var_os("SystemRoot")
        {
            entries.push(
                PathBuf::from(root)
                    .join("System32")
                    .join("WindowsPowerShell")
                    .join("v1.0")
                    .join("Modules"),
            );
        }
        std::env::join_paths(entries)
            .map(|joined| joined.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Whether `path` lies in a folder commands may read: the scratch
    /// folder, a read-and-run folder or a system folder.
    fn allows_reading(&self, path: &Path) -> bool {
        let inside = |root: &Path| path.starts_with(root);
        if self.denied.iter().any(|denied| inside(denied)) {
            return false;
        }
        inside(self.folders.scratch())
            || self.read_and_run.iter().any(|root| inside(root))
            || system_folders().iter().any(|root| inside(root))
    }
}

/// Variables a command inherits from Noura's process when set, besides the
/// ones the policy sets itself. Nothing that names a credential or a
/// folder in your home.
#[cfg(not(windows))]
const INHERITED: &[&str] = &["LANG", "LC_ALL", "LC_CTYPE", "TZ"];
#[cfg(windows)]
const INHERITED: &[&str] = &[
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "PATHEXT",
    "OS",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramW6432",
    "CommonProgramFiles",
    "CommonProgramFiles(x86)",
    "ProgramData",
];

/// Windows variable names ignore case.
fn same_key(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// System folders every backend lets a command read and run. They're
/// implicit in each backend's own baseline, so the policy doesn't grant
/// them; `command_path` uses them to filter `PATH`.
fn system_folders() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    let folders = ["/usr", "/bin", "/sbin", "/System", "/Library"]
        .map(PathBuf::from)
        .to_vec();
    #[cfg(target_os = "linux")]
    let folders = ["/usr", "/bin", "/sbin", "/lib", "/lib64", "/etc"]
        .map(PathBuf::from)
        .to_vec();
    #[cfg(windows)]
    let folders = windows_system_folders();
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    let folders = Vec::new();
    folders
}

/// The system folders that start every command's `PATH`.
fn system_path() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    let path = [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/usr/bin",
        "/bin",
        "/usr/sbin",
        "/sbin",
    ]
    .map(PathBuf::from)
    .to_vec();
    #[cfg(target_os = "linux")]
    let path = ["/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"]
        .map(PathBuf::from)
        .to_vec();
    #[cfg(windows)]
    let path = {
        let root =
            PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
        vec![
            root.join("System32"),
            root.clone(),
            root.join("System32").join("Wbem"),
            root.join("System32").join("WindowsPowerShell").join("v1.0"),
        ]
    };
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    let path = Vec::new();
    path
}

/// Application folders outside the backends' baselines that a command may
/// read and run from, where they exist: where Homebrew, MacPorts, Nix and
/// installers put programs such as `git`, `ffmpeg` and `pandoc`. Windows
/// needs none: ProcessContainer already reads `C:\Windows` and the
/// Program Files folders.
fn application_folders() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    let folders = [
        "/Applications",
        "/opt/homebrew",
        "/usr/local",
        "/opt/local",
        "/nix",
    ];
    #[cfg(target_os = "linux")]
    let folders = ["/usr/local", "/opt", "/nix"];
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let folders: [&str; 0] = [];
    folders
        .into_iter()
        .map(PathBuf::from)
        .filter(|folder| folder.exists())
        .collect()
}

/// Read-only Rust toolchain folders (never `~/.cargo/credentials*` or
/// `config.toml`), so commands can compile offline `wasm32-wasip2` plugins
/// without touching host credentials or network.
fn rust_toolchain_folders() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
    else {
        return Vec::new();
    };
    let rustup = std::env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".rustup"));
    let cargo = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".cargo"));
    [rustup, cargo.join("bin"), cargo.join("registry")]
        .into_iter()
        .filter(|path| path.is_dir())
        .collect()
}

/// Folders the sandbox's own rules don't hide well enough.
///
/// On macOS, the folders in your home that hold credentials. The sandbox
/// already denies reading your home; denying these too hides their names
/// from a listing, because Seatbelt lets a command list any folder.
///
/// On Windows, the data folder of the MSIX package this process runs in.
/// Windows makes a packaged app's sandbox a child of its package, so a
/// command could otherwise read and write Noura's own app data. The run's
/// folders sit deeper, so their grants win.
fn secret_folders() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return Vec::new();
        };
        [
            ".ssh",
            ".aws",
            ".gnupg",
            ".kube",
            ".docker",
            ".netrc",
            "Library/Keychains",
            "Library/Cookies",
        ]
        .into_iter()
        .map(|name| home.join(name))
        .filter(|path| path.exists())
        .collect()
    }
    #[cfg(windows)]
    {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        local
            .zip(crate::platform::windows::package_family_name())
            .map(|(local, family)| local.join("Packages").join(family))
            .into_iter()
            .collect()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Vec::new()
}

#[cfg(windows)]
fn windows_system_folders() -> Vec<PathBuf> {
    [
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
    ]
    .into_iter()
    .filter_map(std::env::var_os)
    .map(PathBuf::from)
    .collect()
}
