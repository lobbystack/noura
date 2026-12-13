//! Helpers shared by the runtime's tests.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use orb_runtime::{
    Executor, Exit, Output, OutputChunk, Policy, ProcessId, RunFolders, Sandbox, SandboxStatus,
    StartRequest,
};
use tempfile::TempDir;

/// An app data folder for one test, with symlinks resolved, since the
/// sandbox matches real paths.
pub struct AppData {
    _dir: TempDir,
    pub path: PathBuf,
}

pub fn app_data() -> AppData {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = real(dir.path());
    AppData { _dir: dir, path }
}

/// The path as the runtime resolves its own: symlinks and Windows short
/// names resolved, without the `\\?\` prefix.
pub fn real(path: &Path) -> PathBuf {
    let real = std::fs::canonicalize(path).expect("the path resolves");
    if cfg!(windows) {
        let text = real.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    real
}

pub fn policy(app_data: &AppData) -> Policy {
    Policy::new(RunFolders::create(&app_data.path, "run-1").expect("the run's folders"))
}

/// What CI expects of this runner: `sandboxed` or `unavailable`, from
/// `NOURA_SANDBOX_EXPECTED`. Unset on a developer's computer.
pub fn expectation() -> Option<String> {
    std::env::var("NOURA_SANDBOX_EXPECTED")
        .ok()
        .filter(|value| !value.is_empty())
}

/// The probe's answer, once per test process.
pub fn status() -> &'static SandboxStatus {
    static STATUS: OnceLock<SandboxStatus> = OnceLock::new();
    STATUS.get_or_init(orb_runtime::probe)
}

/// A sandbox for `policy` when this computer has one. When it doesn't,
/// the test checks that CI expected that and returns `None`, so a runner
/// without a sandbox never passes the policy tests by skipping them.
pub fn sandbox(policy: Policy) -> Option<Executor> {
    match (status(), expectation().as_deref()) {
        (SandboxStatus::Sandboxed, Some("unavailable")) => {
            panic!("CI expected no sandbox on this runner, but probe() found one")
        }
        (SandboxStatus::Sandboxed, _) => Some(orb_runtime::sandboxed(policy)),
        (SandboxStatus::Unavailable(why), Some("sandboxed")) => {
            panic!("CI expected a sandbox on this runner: {why}")
        }
        (SandboxStatus::Unavailable(why), Some("unavailable")) => {
            eprintln!("no sandbox here, as CI expected: {why}");
            None
        }
        (SandboxStatus::Unavailable(why), _) => {
            eprintln!("skipped: this computer has no sandbox: {why}");
            None
        }
    }
}

/// A command's whole output and its exit.
#[derive(Debug)]
pub struct Finished {
    pub stdout: String,
    pub stderr: String,
    pub exit: Exit,
    pub chunks: Vec<OutputChunk>,
}

/// Reads a process until it ends, within `limit`.
pub fn finish(sandbox: &dyn Sandbox, id: ProcessId, limit: Duration) -> Finished {
    let deadline = Instant::now() + limit;
    let mut after = 0;
    let mut chunks = Vec::new();
    loop {
        assert!(
            Instant::now() < deadline,
            "the command didn't end in {limit:?}"
        );
        let response = sandbox
            .read(id, after, usize::MAX, Duration::from_millis(200))
            .expect("the read works");
        after = response.next_seq;
        chunks.extend(response.chunks);
        if let Some(exit) = response.exit {
            let mut stdout = Vec::new();
            let mut stderr = Vec::new();
            for chunk in &chunks {
                match &chunk.output {
                    Output::Stdout(bytes) => stdout.extend_from_slice(bytes),
                    Output::Stderr(bytes) => stderr.extend_from_slice(bytes),
                    Output::Dropped { .. } => {}
                }
            }
            return Finished {
                stdout: String::from_utf8_lossy(&stdout).into_owned(),
                stderr: String::from_utf8_lossy(&stderr).into_owned(),
                exit,
                chunks,
            };
        }
    }
}

/// Starts `argv` and reads it to the end.
pub fn run(sandbox: &dyn Sandbox, argv: Vec<String>) -> Finished {
    let id = sandbox
        .start(StartRequest::new(argv))
        .expect("the command starts");
    finish(sandbox, id, Duration::from_secs(120))
}

/// A shell command: `/bin/sh -c` on Unix, a PowerShell script that stops
/// at the first error on Windows. PowerShell parses its command line with
/// the C runtime's rules, which the runtime quotes for; `cmd.exe` doesn't.
pub fn shell(unix: &str, windows: &str) -> Vec<String> {
    if cfg!(windows) {
        powershell(windows)
    } else {
        vec!["/bin/sh".into(), "-c".into(), unix.into()]
    }
}

/// A Windows PowerShell command that stops at the first error. Windows
/// PowerShell 5.1 finds no module by autoloading inside ProcessContainer,
/// so the script imports the two it uses; PowerShell 7 doesn't need this.
pub fn powershell(script: &str) -> Vec<String> {
    vec![
        "powershell".into(),
        "-NoProfile".into(),
        "-NonInteractive".into(),
        "-Command".into(),
        format!(
            "$ErrorActionPreference = 'Stop'; \
             Import-Module Microsoft.PowerShell.Management, Microsoft.PowerShell.Utility; {script}"
        ),
    ]
}

/// A file planted for one test, removed when the guard drops.
pub struct Planted(pub PathBuf);

impl Drop for Planted {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        if let Some(parent) = self.0.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

/// Plants `text` in a new folder in your home, as a stand-in for a secret
/// such as `~/.ssh/config` that a CI runner doesn't have.
pub fn plant_in_home(text: &str) -> Planted {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .expect("a home folder");
    let folder = home.join(format!(".noura-sandbox-test-{}", unique()));
    std::fs::create_dir_all(&folder).expect("a folder in home");
    let file = real(&folder).join("config");
    std::fs::write(&file, text).expect("the planted file");
    Planted(file)
}

pub fn unique() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!(
        "{}-{:x}",
        std::process::id(),
        RandomState::new().hash_one(Instant::now())
    )
}
