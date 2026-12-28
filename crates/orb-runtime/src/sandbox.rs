//! The `Sandbox` trait: the process calls of Codex's `exec-server` (start,
//! read after a sequence number, write to stdin, terminate), which the
//! loop's tools use without knowing whether a sandbox is underneath.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use crate::error::RuntimeError;
use crate::output::OutputChunk;

/// A process this sandbox started. IDs are unique per sandbox and never
/// reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProcessId(pub u64);

impl fmt::Display for ProcessId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Whether commands run in an operating system sandbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `mxc-sdk`'s sandbox with the run's policy.
    Sandboxed,
    /// Full access: the same folders and environment, no sandbox and no
    /// proxy.
    FullAccess,
}

/// Whether a command can read from its standard input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stdin {
    /// Standard input reads end-of-file at once.
    #[default]
    Null,
    /// [`Sandbox::write`] feeds it.
    Piped,
}

/// What to start.
#[derive(Debug, Clone, Default)]
pub struct StartRequest {
    /// The program and its arguments. `argv[0]` is a path, or a name found
    /// on the command's `PATH`.
    pub argv: Vec<String>,
    /// The working folder. `None` means the scratch folder.
    pub cwd: Option<PathBuf>,
    /// Variables to add. The run's own (`HOME`, `NOURA_SCRATCH`, the
    /// temporary folder and `PATH`) win over these.
    pub env: Vec<(String, String)>,
    pub stdin: Stdin,
    /// Overrides the policy's time limit for this command.
    pub timeout: Option<Duration>,
    /// This command's own egress proxy, a loopback address: its proxy
    /// pass's (`local_core::egress_proxy::ProxyPass::address`). The
    /// sandbox lets the command reach that port and no other, so the port
    /// tells the proxy which command and run each request comes from.
    /// Replaces the policy's proxy for this command; Full access ignores
    /// it.
    pub proxy: Option<std::net::SocketAddr>,
}

impl StartRequest {
    pub fn new<I, S>(argv: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            argv: argv.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }
}

/// How a process ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exit {
    /// The exit code. `None` when a signal ended the process on Unix.
    pub code: Option<i32>,
    /// The signal that ended it, on Unix.
    pub signal: Option<i32>,
    /// The runtime ended it at its time limit.
    pub timed_out: bool,
    /// [`Sandbox::terminate`] ended it.
    pub terminated: bool,
    /// The process failed in a way that looks like the sandbox refused
    /// something: an "Operation not permitted" or similar in its output.
    /// A guess, as in Codex; always `false` without a sandbox.
    pub sandbox_denied: bool,
}

impl Exit {
    /// Exited on its own with code 0.
    pub fn success(&self) -> bool {
        self.code == Some(0) && !self.timed_out && !self.terminated
    }
}

/// A read's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadResponse {
    /// The output after the requested sequence number, oldest first.
    pub chunks: Vec<OutputChunk>,
    /// The sequence number to pass to the next read.
    pub next_seq: u64,
    /// Set once the process ended and this read reached the end of its
    /// output.
    pub exit: Option<Exit>,
}

/// What happened to bytes written to a process's standard input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteStatus {
    Accepted,
    /// Standard input wasn't piped, was closed, or the process ended.
    StdinClosed,
}

/// Runs one run's commands. Each run gets its own sandbox, built from that
/// run's [`Policy`](crate::Policy), so a sandbox's program record covers
/// one run.
pub trait Sandbox: Send + Sync {
    fn mode(&self) -> Mode;

    /// Starts a command and returns at once.
    fn start(&self, request: StartRequest) -> Result<ProcessId, RuntimeError>;

    /// Returns the output after `after_seq` (0 for all of it), up to
    /// `max_bytes` in whole chunks and at least one chunk when any is left.
    /// Waits up to `wait` for output or the end when there's nothing new.
    fn read(
        &self,
        id: ProcessId,
        after_seq: u64,
        max_bytes: usize,
        wait: Duration,
    ) -> Result<ReadResponse, RuntimeError>;

    /// Writes to the process's standard input.
    fn write(&self, id: ProcessId, bytes: &[u8]) -> Result<WriteStatus, RuntimeError>;

    /// Closes the process's standard input, so it reads end-of-file.
    fn close_stdin(&self, id: ProcessId) -> Result<(), RuntimeError>;

    /// Ends the process and everything it started: SIGTERM to its process
    /// group on Unix, then SIGKILL 2 seconds later; on Windows, the job
    /// object's processes end at once. Returns once the process is gone.
    fn terminate(&self, id: ProcessId) -> Result<(), RuntimeError>;

    /// Kills the process and everything it started at once, unless it ended.
    /// For a quit whose [`Sandbox::terminate`] took too long.
    fn kill(&self, id: ProcessId) -> Result<(), RuntimeError> {
        self.terminate(id)
    }

    /// Drops an ended process's output. Terminates it first if it still
    /// runs.
    fn forget(&self, id: ProcessId) -> Result<(), RuntimeError>;

    /// The path of each program this run started, in the order of first
    /// start, each once.
    fn programs(&self) -> Vec<PathBuf>;
}
