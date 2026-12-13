//! Whether this computer can sandbox commands.
//!
//! Without a sandbox, each command asks first unless the Orb has Full
//! access (ADR 0011), so the probe errs toward `Unavailable`: an old
//! system, a Linux without unprivileged user namespaces, or any failed
//! `mxc-sdk` check.

use std::fmt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The probe's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxStatus {
    Sandboxed,
    Unavailable(Unavailable),
}

impl SandboxStatus {
    pub fn is_sandboxed(&self) -> bool {
        matches!(self, Self::Sandboxed)
    }
}

/// Why no sandbox is available, with the detail for the diagnostic log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unavailable {
    pub reason: Reason,
    pub detail: String,
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.reason, self.detail)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Windows before 11 24H2 build 26100.9278.
    WindowsTooOld,
    /// macOS before 15.
    MacosTooOld,
    /// Linux refuses unprivileged user namespaces, which bubblewrap needs.
    NoUserNamespaces,
    /// `mxc-sdk` found no usable backend, a missing tool, or a trial command
    /// failed.
    SandboxCheckFailed,
    /// A system `mxc-sdk` doesn't support.
    UnsupportedSystem,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WindowsTooOld => "Windows is older than 11 24H2 build 26100.9278",
            Self::MacosTooOld => "macOS is older than 15",
            Self::NoUserNamespaces => "Linux refuses unprivileged user namespaces",
            Self::SandboxCheckFailed => "the sandbox check failed",
            Self::UnsupportedSystem => "this system has no supported sandbox",
        })
    }
}

/// The operating system and its version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsVersion {
    Macos {
        major: u32,
        minor: u32,
    },
    /// The build and its update revision, such as 26100 and 9278.
    Windows {
        build: u32,
        revision: u32,
    },
    Linux,
    Other,
}

/// What the probe asks the computer. Tests replace it.
pub trait HostChecks {
    fn os_version(&self) -> OsVersion;
    /// A trial `bwrap --unshare-user`: `Err` with bubblewrap's message when
    /// the kernel refuses. `Ok` when bubblewrap is missing, which the
    /// sandbox check reports instead.
    fn user_namespaces(&self) -> Result<(), String>;
    /// `mxc-sdk`'s platform check and a trial command in the sandbox.
    fn sandbox_check(&self) -> Result<(), String>;
}

/// Checks this computer. It runs a trial command, so call it once and keep
/// the answer.
pub fn probe() -> SandboxStatus {
    probe_with(&RealHost)
}

/// The probe's rules over `host`'s answers.
pub fn probe_with(host: &dyn HostChecks) -> SandboxStatus {
    let unavailable =
        |reason, detail: String| SandboxStatus::Unavailable(Unavailable { reason, detail });
    match host.os_version() {
        OsVersion::Macos { major, minor } if major < 15 => {
            return unavailable(Reason::MacosTooOld, format!("macOS {major}.{minor}"));
        }
        OsVersion::Windows { build, revision } if !windows_supported(build, revision) => {
            return unavailable(
                Reason::WindowsTooOld,
                format!("Windows build {build}.{revision}"),
            );
        }
        OsVersion::Linux => {
            if let Err(detail) = host.user_namespaces() {
                return unavailable(Reason::NoUserNamespaces, detail);
            }
        }
        OsVersion::Other => {
            return unavailable(Reason::UnsupportedSystem, std::env::consts::OS.to_owned());
        }
        OsVersion::Macos { .. } | OsVersion::Windows { .. } => {}
    }
    match host.sandbox_check() {
        Ok(()) => SandboxStatus::Sandboxed,
        Err(detail) => unavailable(Reason::SandboxCheckFailed, detail),
    }
}

/// ProcessContainer's first releases: 24H2 and 25H2 from update 9278, 26H2
/// from 9550 and 26H1 from 2804. A build between them, such as an Insider
/// build, passes here and leaves the answer to `mxc-sdk`'s check.
pub fn windows_supported(build: u32, revision: u32) -> bool {
    match build {
        ..26100 => false,
        26100 | 26200 => revision >= 9278,
        26300 => revision >= 9550,
        28000 => revision >= 2804,
        _ => true,
    }
}

struct RealHost;

impl HostChecks for RealHost {
    fn os_version(&self) -> OsVersion {
        os_version()
    }

    fn user_namespaces(&self) -> Result<(), String> {
        let Some(bwrap) = find_on_path("bwrap") else {
            return Ok(());
        };
        let output = run_with_limit(
            Command::new(bwrap).args(["--unshare-user", "--ro-bind", "/", "/", "true"]),
            Duration::from_secs(5),
        )?;
        if output.0 { Ok(()) } else { Err(output.1) }
    }

    fn sandbox_check(&self) -> Result<(), String> {
        sandbox_check()
    }
}

fn sandbox_check() -> Result<(), String> {
    let support = mxc_sdk::v1::platform_support();
    if !support.is_supported {
        return Err(support
            .reason
            .unwrap_or_else(|| "mxc-sdk supports no backend here".into()));
    }
    let native = if cfg!(target_os = "macos") {
        "seatbelt"
    } else if cfg!(target_os = "linux") {
        "bubblewrap"
    } else {
        "processcontainer"
    };
    if !support
        .available_methods
        .iter()
        .any(|method| method == native)
    {
        return Err(format!(
            "{native} isn't available; mxc-sdk offers {:?}",
            support.available_methods
        ));
    }
    // Commands reach the network only through the egress proxy, which
    // needs slirp4netns and iptables on Linux.
    #[cfg(target_os = "linux")]
    if let Some(network) = &support.bubblewrap_network
        && network.proxy_enforcement != mxc_sdk::v1::ProxyEnforcement::Supported
    {
        return Err(format!(
            "bubblewrap can't limit network access to a proxy: {}",
            network.warnings.join("; ")
        ));
    }
    trial_command()
}

/// Runs one command in a throwaway sandbox.
fn trial_command() -> Result<(), String> {
    use mxc_sdk::v1::{self, ContainerRequest, FilesystemPolicy, RunOptions, WaitResult};
    let scratch =
        tempfile_dir().map_err(|error| format!("couldn't create a trial folder: {error}"))?;
    let scratch_text = scratch.to_string_lossy().into_owned();
    let command = if cfg!(windows) {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        format!("\"{root}\\System32\\cmd.exe\" /d /c exit 0")
    } else {
        "exit 0".to_owned()
    };
    let request = ContainerRequest {
        filesystem: Some(FilesystemPolicy {
            readwrite_paths: vec![scratch_text.clone()],
            ..Default::default()
        }),
        timeout_ms: Some(30_000),
        working_directory: Some(scratch_text),
        ..ContainerRequest::new(command)
    };
    let result = v1::run(request, RunOptions::default());
    let _ = std::fs::remove_dir_all(&scratch);
    match result {
        Ok(output) if output.outcome == WaitResult::Exited(0) => Ok(()),
        Ok(output) => Err(format!(
            "the trial command ended with {:?}: {}",
            output.outcome,
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        Err(error) => Err(error.to_string()),
    }
}

fn tempfile_dir() -> std::io::Result<std::path::PathBuf> {
    let base = std::env::temp_dir();
    #[cfg(unix)]
    let base = std::fs::canonicalize(&base)?;
    let unique = format!(
        "noura-sandbox-probe-{}-{:x}",
        std::process::id(),
        rand_seed()
    );
    let path = base.join(unique);
    std::fs::create_dir(&path)?;
    Ok(path)
}

fn rand_seed() -> u64 {
    use std::hash::{BuildHasher, RandomState};
    RandomState::new().hash_one(std::time::SystemTime::now())
}

fn find_on_path(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|folder| folder.join(name))
        .find(|candidate| Path::new(candidate).is_file())
}

/// Runs `command`, killing it past `limit`. Returns whether it succeeded,
/// and its standard error.
fn run_with_limit(command: &mut Command, limit: Duration) -> Result<(bool, String), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut stderr = String::new();
                if let Some(mut pipe) = child.stderr.take() {
                    let _ = std::io::Read::read_to_string(&mut pipe, &mut stderr);
                }
                return Ok((status.success(), stderr.trim().to_owned()));
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{command:?} didn't finish in {limit:?}"));
            }
            Err(error) => return Err(error.to_string()),
        }
    }
}

#[cfg(target_os = "macos")]
fn os_version() -> OsVersion {
    let mut buffer = [0u8; 32];
    let mut len = buffer.len();
    // SAFETY: the name is NUL-terminated and `len` is the buffer's size.
    let result = unsafe {
        libc::sysctlbyname(
            c"kern.osproductversion".as_ptr(),
            buffer.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if result != 0 {
        return OsVersion::Macos { major: 0, minor: 0 };
    }
    let text = String::from_utf8_lossy(&buffer[..len.saturating_sub(1)]).into_owned();
    let mut parts = text.split('.').map(|part| part.parse::<u32>().unwrap_or(0));
    OsVersion::Macos {
        major: parts.next().unwrap_or(0),
        minor: parts.next().unwrap_or(0),
    }
}

#[cfg(target_os = "linux")]
fn os_version() -> OsVersion {
    OsVersion::Linux
}

#[cfg(windows)]
fn os_version() -> OsVersion {
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OSVERSIONINFOW) -> i32;
    }
    // SAFETY: an all-zero OSVERSIONINFOW with its size set is what
    // RtlGetVersion takes, and it never fails for this structure.
    let build = unsafe {
        let mut info: OSVERSIONINFOW = std::mem::zeroed();
        info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
        RtlGetVersion(&mut info);
        info.dwBuildNumber
    };
    OsVersion::Windows {
        build,
        revision: update_revision().unwrap_or(0),
    }
}

/// The update build revision, such as 9278 in 26100.9278, from the
/// registry.
#[cfg(windows)]
fn update_revision() -> Option<u32> {
    use windows_sys::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW,
    };
    let key: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\0"
        .encode_utf16()
        .collect();
    let value: Vec<u16> = "UBR\0".encode_utf16().collect();
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: both names are NUL-terminated and `data` holds a DWORD.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut data).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(data)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn os_version() -> OsVersion {
    OsVersion::Other
}
