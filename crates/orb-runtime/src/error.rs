use std::path::PathBuf;

use crate::sandbox::ProcessId;

/// What went wrong in the runtime. Messages name the failure; the raw
/// operating system or `mxc-sdk` detail stays in `detail` for the local
/// diagnostic log.
#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    /// A run ID must be 1 to 64 ASCII letters, digits, `-` or `_`, so it
    /// can't name a folder outside `runs/`.
    #[error("the run ID {0:?} is not valid")]
    InvalidRunId(String),
    /// A start request had no program.
    #[error("the command is empty")]
    EmptyCommand,
    /// The program named by `argv[0]` isn't on the command's `PATH`.
    #[error("the program {0:?} wasn't found")]
    ProgramNotFound(String),
    /// No process with this ID was started by this sandbox, or it was
    /// forgotten.
    #[error("no process {0}")]
    UnknownProcess(ProcessId),
    /// The proxy must listen on a loopback address.
    #[error("the egress proxy must listen on loopback")]
    ProxyNotLoopback,
    /// A proxy token holds 1 to 128 ASCII letters, digits, `-` or `_`, so
    /// it fits in a URL as it is.
    #[error("the egress proxy token is not valid")]
    InvalidProxyToken,
    /// A path the sandbox policy needs isn't valid Unicode, which the
    /// sandbox's request format requires.
    #[error("the path {0:?} isn't valid Unicode")]
    NonUnicodePath(PathBuf),
    /// `probe()` reports no usable sandbox on this computer.
    #[error("this computer can't sandbox commands: {0}")]
    Unavailable(String),
    /// The sandbox or the operating system refused to start the command.
    #[error("the command couldn't start")]
    Start { detail: String },
    /// A file operation on the run's folders failed.
    #[error("{context}")]
    Io {
        context: &'static str,
        #[source]
        source: std::io::Error,
    },
}

impl RuntimeError {
    pub(crate) fn io(context: &'static str) -> impl FnOnce(std::io::Error) -> Self {
        move |source| Self::Io { context, source }
    }
}
