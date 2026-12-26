//! The runtime that runs an Orb's commands (ADR 0011).
//!
//! Each run gets folders in the app data ([`RunFolders`]) and a
//! [`Policy`]. A [`Sandbox`] runs the run's commands one process at a time:
//! [`sandboxed`] puts each in `mxc-sdk`'s sandbox, and [`full_access`] runs
//! it without one, with the same folders and environment. [`probe`] says
//! whether this computer can sandbox commands at all. [`browser`] runs
//! each Orb's Chrome for Testing.
//!
//! The crate depends on no UI crate and not on `app-core`; `app-core`
//! serves its commands to Orbs as the `noura__run` tool.

pub mod archive;
#[cfg(target_os = "macos")]
mod audit_token;
pub mod browser;
mod denial;
mod error;
mod executor;
pub mod fake;
mod folders;
mod full_access;
mod noura_mcp;
mod output;
mod platform;
mod policy;
mod probe;
mod programs;
mod sandbox;
mod sandboxed;
mod shell;
pub mod stage;
pub mod toolchains;

pub use error::RuntimeError;
pub use executor::{Executor, TERMINATE_GRACE};
pub use folders::{MAX_RUN_ID_LEN, RunFolders};
pub use noura_mcp::NouraMcp;
pub use output::{MAX_CHUNK, OUTPUT_CAP, Output, OutputChunk, Stream};
pub use policy::{DEFAULT_MEMORY_LIMIT, DEFAULT_TIME_LIMIT, Limits, Policy};
pub use probe::{
    HostChecks, OsVersion, Reason, SandboxStatus, Unavailable, probe, probe_with, windows_supported,
};
pub use programs::{ProgramRecord, resolve_program};
pub use sandbox::{Exit, Mode, ProcessId, ReadResponse, Sandbox, StartRequest, Stdin, WriteStatus};
pub use shell::shell;
pub use stage::{Stage, StageGrant, StageRefusal, StageSource, StagedChange, Synced};

/// A sandbox for one run's commands in `mxc-sdk`. Check [`probe`] first;
/// on a computer it reports `Unavailable`, each start fails.
pub fn sandboxed(policy: Policy) -> Executor {
    Executor::new(Box::new(sandboxed::MxcLauncher), policy)
}

/// Full access: one run's commands without the sandbox, with the same
/// folders, environment and limits.
pub fn full_access(policy: Policy) -> Executor {
    Executor::new(Box::new(full_access::FullAccessLauncher), policy)
}

/// Whether this build of `mxc-sdk` can send Microsoft its Required
/// diagnostic events. Always `false` in Noura's builds, which set
/// `MXC_TELEMETRY_COMPONENT_PATH` empty; the release test checks it.
pub fn mxc_telemetry_routed() -> bool {
    mxc_sdk::mxc_telemetry::REQUIRED_COLLECTION_ELIGIBLE || mxc_sdk::mxc_telemetry::IS_UTC_ROUTED
}
