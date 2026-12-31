//! Commands in `mxc-sdk`'s sandbox: Seatbelt on macOS, bubblewrap on Linux
//! and ProcessContainer on Windows.

use std::io;

use mxc_sdk::v1::{
    self, ContainerRequest, Containment, FilesystemPolicy, MxcProcess, NetworkAction,
    NetworkEgressPolicy, NetworkIngressPolicy, NetworkPolicy, NetworkRuntimeConfig, SpawnOptions,
    StreamCloser, UiPolicy, WaitResult,
};

use crate::error::RuntimeError;
use crate::executor::{ChildProcess, LaunchPlan, Launched, Launcher, RawExit, text};
use crate::policy::Policy;
use crate::sandbox::{Mode, Stdin};

/// Extra time past the runtime's own limit before `mxc-sdk` kills a
/// command itself, in case the runtime's terminate never ran.
const BACKSTOP_MS: u64 = 30_000;

pub(crate) struct MxcLauncher;

impl Launcher for MxcLauncher {
    fn mode(&self) -> Mode {
        Mode::Sandboxed
    }

    fn launch(&self, policy: &Policy, plan: &LaunchPlan) -> Result<Launched, RuntimeError> {
        let request = container_request(policy, plan)?;
        let mut process =
            v1::spawn(request, SpawnOptions::default()).map_err(|error| RuntimeError::Start {
                detail: error.to_string(),
            })?;
        for warning in process.warnings() {
            tracing::debug!(%warning, "sandbox warning");
        }
        let stdin = process.take_stdin();
        let stdin = match plan.stdin {
            Stdin::Piped => stdin,
            // Dropping the pipe gives the command end-of-file.
            Stdin::Null => None,
        };
        let stdout = process.take_stdout().ok_or_else(|| RuntimeError::Start {
            detail: "the sandbox gave no output pipe".into(),
        })?;
        let stderr = process.take_stderr().ok_or_else(|| RuntimeError::Start {
            detail: "the sandbox gave no error pipe".into(),
        })?;
        let closers = [process.stdout_closer(), process.stderr_closer()]
            .into_iter()
            .flatten()
            .collect();
        #[cfg(windows)]
        let job = match process_job(&process, plan.limits.memory) {
            Ok(job) => job,
            Err(error) => {
                let _ = process.kill();
                return Err(RuntimeError::Start {
                    detail: format!("couldn't put the command in a job object: {error}"),
                });
            }
        };
        Ok(Launched {
            child: Box::new(MxcChild {
                process,
                closers,
                #[cfg(windows)]
                job,
            }),
            stdin,
            stdout,
            stderr,
        })
    }
}

/// The `mxc-sdk` request for one command under `policy`.
pub(crate) fn container_request(
    policy: &Policy,
    plan: &LaunchPlan,
) -> Result<ContainerRequest, RuntimeError> {
    let program = text(&plan.program)?;
    let paths = |list: &[std::path::PathBuf]| -> Result<Vec<String>, RuntimeError> {
        list.iter()
            .filter(|path| path.exists())
            .map(|path| text(path))
            .collect()
    };
    let mut readwrite_paths = vec![text(policy.folders().scratch())?];
    let mut readonly_paths = paths(policy.read_and_run())?;
    // The stage reads everywhere and writes only inside the Orb's
    // `writes`: each backend lets the deepest path's grant win.
    // An exact path in both lists counts as read-only, so a stage that's
    // writable as a whole is only in the first.
    if let Some(stage) = policy.stage() {
        if !stage.writable.contains(&stage.root) {
            readonly_paths.push(text(&stage.root)?);
        }
        readwrite_paths.extend(paths(&stage.writable)?);
        // Dot folders such as `.git` sit deeper than any writable path
        // around them, so their read-only grant wins.
        readonly_paths.extend(paths(&stage.read_only)?);
    }
    let filesystem = FilesystemPolicy {
        readwrite_paths,
        readonly_paths,
        denied_paths: paths(policy.denied())?,
        clear_policy_on_exit: None,
    };
    let timeout_ms = u64::try_from(plan.limits.time.as_millis())
        .unwrap_or(u64::MAX)
        .saturating_add(BACKSTOP_MS);
    Ok(ContainerRequest {
        command: command_line(&program, &plan.args, plan.limits.memory),
        filesystem: Some(filesystem),
        network: Some(network_policy(plan.proxy)),
        ui: Some(ui_policy()),
        timeout_ms: Some(u32::try_from(timeout_ms).unwrap_or(u32::MAX)),
        containment: Containment::Process,
        container_name: None,
        working_directory: Some(text(&plan.cwd)?),
        environment: Some(plan.env.clone()),
        inherit_default_environment: Some(false),
    })
}

/// No clipboard and no input injection. On Windows, commands may make
/// Win32k system calls: `git.exe` and PowerShell load `user32.dll`, and
/// without Win32k they fail to start with STATUS_DLL_INIT_FAILED.
fn ui_policy() -> UiPolicy {
    UiPolicy {
        disable: !cfg!(windows),
        ..UiPolicy::default()
    }
}

/// Outbound traffic is denied except to the command's egress proxy, and
/// nothing can connect in. The proxy URL carries no credential: bubblewrap
/// would pass it on a command line every local user can read, and the
/// port alone names the command's pass.
fn network_policy(proxy: Option<std::net::SocketAddr>) -> NetworkPolicy {
    // ProcessContainer reaches a proxy that runs in Noura's own process,
    // which has no package identity, only with loopback ingress allowed.
    // Windows's filtering platform still limits the command's outbound
    // traffic to the proxy's port.
    let windows_proxy = cfg!(windows) && proxy.is_some();
    let ingress = if windows_proxy {
        NetworkAction::Allow
    } else {
        NetworkAction::Deny
    };
    NetworkPolicy {
        egress: Some(NetworkEgressPolicy {
            default: Some(NetworkAction::Deny),
            allow: None,
            deny: None,
        }),
        ingress: Some(NetworkIngressPolicy {
            default: Some(ingress),
            host_loopback: Some(ingress),
        }),
        runtime_config: proxy.map(|address| NetworkRuntimeConfig {
            network_proxy: Some(format!("http://{address}")),
        }),
    }
}

/// The command `mxc-sdk` runs. Unix backends run it with `/bin/sh -c`,
/// so the line execs the program, after `ulimit -v` on Linux.
/// ProcessContainer passes it to `CreateProcessW` as the command line.
#[cfg(unix)]
fn command_line(program: &str, args: &[String], memory: Option<u64>) -> String {
    let exec = crate::platform::unix::exec_line(program, args);
    match memory {
        Some(bytes) if cfg!(target_os = "linux") => {
            format!("ulimit -v {} || exit 125; {exec}", bytes / 1024)
        }
        _ => exec,
    }
}

#[cfg(windows)]
fn command_line(program: &str, args: &[String], _memory: Option<u64>) -> String {
    crate::platform::windows::command_line(program, args)
}

#[cfg(windows)]
fn process_job(
    process: &MxcProcess,
    memory: Option<u64>,
) -> io::Result<Option<crate::platform::windows::Job>> {
    let job = crate::platform::windows::Job::new(memory)?;
    match job.assign_pid(process.id()) {
        Ok(()) => Ok(Some(job)),
        Err(error) if memory.is_none() => {
            tracing::debug!(%error, "couldn't attach a finished sandbox command to a job object");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

struct MxcChild {
    process: MxcProcess,
    closers: Vec<StreamCloser>,
    /// A second job, nested in `mxc-sdk`'s own, with KILL_ON_JOB_CLOSE and an
    /// optional cap on committed memory.
    #[cfg(windows)]
    job: Option<crate::platform::windows::Job>,
}

impl ChildProcess for MxcChild {
    fn try_wait(&mut self) -> io::Result<Option<RawExit>> {
        match self.process.try_wait_detailed() {
            Ok(None) => Ok(None),
            // A signal shows as -1.
            Ok(Some(WaitResult::Exited(code))) => Ok(Some(RawExit {
                code: (code >= 0 || cfg!(windows)).then_some(code),
                signal: None,
            })),
            Ok(Some(WaitResult::TimedOut)) => Ok(Some(RawExit {
                code: None,
                signal: None,
            })),
            Err(error) => Err(io::Error::other(error.to_string())),
        }
    }

    fn interrupt(&mut self) -> io::Result<bool> {
        // mxc-sdk starts each command as the leader of a new session.
        #[cfg(unix)]
        return crate::platform::unix::signal_group(self.process.id(), libc::SIGTERM)
            .map(|()| true);
        #[cfg(not(unix))]
        Ok(false)
    }

    fn kill(&mut self) -> io::Result<()> {
        let mut first_error = None;
        #[cfg(unix)]
        if let Err(error) = crate::platform::unix::signal_group(self.process.id(), libc::SIGKILL) {
            first_error = Some(error);
        }
        #[cfg(windows)]
        if let Some(job) = &self.job
            && let Err(error) = job.terminate()
        {
            first_error = Some(error);
        }
        // Ends the sandbox's own job or process tree as well.
        let sandbox_result = match self.process.kill() {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::InvalidInput => Ok(()),
            Err(error) => Err(error),
        };
        if let Some(error) = first_error {
            return Err(error);
        }
        sandbox_result
    }

    fn close_output(&mut self) {
        for closer in &self.closers {
            closer.close();
        }
    }
}
