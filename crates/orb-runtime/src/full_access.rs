//! Full access: commands run as you, with the run's folders and
//! environment, without the sandbox or the proxy (ADR 0011). The process
//! still gets its own process group or job object, so terminate and the
//! limits work as in the sandbox.

use std::io;
use std::process::{Child, Command, Stdio};

use crate::error::RuntimeError;
use crate::executor::{ChildProcess, LaunchPlan, Launched, Launcher, RawExit};
use crate::policy::Policy;
use crate::sandbox::{Mode, Stdin};

pub(crate) struct FullAccessLauncher;

impl Launcher for FullAccessLauncher {
    fn mode(&self) -> Mode {
        Mode::FullAccess
    }

    fn launch(&self, _policy: &Policy, plan: &LaunchPlan) -> Result<Launched, RuntimeError> {
        let mut command = Command::new(&plan.program);
        command
            .args(&plan.args)
            .env_clear()
            .envs(plan.env.iter().map(|(key, value)| (key, value)))
            .current_dir(&plan.cwd)
            .stdin(match plan.stdin {
                Stdin::Null => Stdio::null(),
                Stdin::Piped => Stdio::piped(),
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        configure(&mut command, plan);
        #[cfg(target_os = "linux")]
        let spawn_result = crate::platform::linux::spawn_with_pdeathsig(command);
        #[cfg(not(target_os = "linux"))]
        let spawn_result = command.spawn();
        let mut child = spawn_result.map_err(|error| RuntimeError::Start {
            detail: error.to_string(),
        })?;
        #[cfg(windows)]
        let job = match join_job(&child, plan.limits.memory) {
            Ok(job) => job,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RuntimeError::Start {
                    detail: format!("couldn't put the command in a job object: {error}"),
                });
            }
        };
        let stdin = child
            .stdin
            .take()
            .map(|pipe| Box::new(pipe) as Box<dyn io::Write + Send>);
        let stdout = Box::new(child.stdout.take().expect("stdout is piped"));
        let stderr = Box::new(child.stderr.take().expect("stderr is piped"));
        Ok(Launched {
            child: Box::new(PlainChild {
                child,
                #[cfg(unix)]
                exited: false,
                #[cfg(unix)]
                cleaned: false,
                #[cfg(windows)]
                job,
            }),
            stdin,
            stdout,
            stderr,
        })
    }
}

#[cfg(unix)]
fn configure(command: &mut Command, plan: &LaunchPlan) {
    use std::os::unix::process::CommandExt;
    // Its own group, so terminate reaches everything the command starts.
    command.process_group(0);
    #[cfg(target_os = "linux")]
    if let Some(memory) = plan.limits.memory {
        let limit = libc::rlimit {
            rlim_cur: memory,
            rlim_max: memory,
        };
        // SAFETY: setrlimit is async-signal-safe, and `limit` is copied
        // into the closure before the fork.
        unsafe {
            command.pre_exec(move || {
                if libc::setrlimit(libc::RLIMIT_AS, &limit) == 0 {
                    Ok(())
                } else {
                    Err(io::Error::last_os_error())
                }
            });
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = plan;
}

#[cfg(windows)]
fn configure(command: &mut Command, _plan: &LaunchPlan) {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW};
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
}

#[cfg(windows)]
fn join_job(child: &Child, memory: Option<u64>) -> io::Result<crate::platform::windows::Job> {
    use std::os::windows::io::AsRawHandle;

    let job = crate::platform::windows::Job::new(memory)?;
    job.assign_handle(child.as_raw_handle())?;
    Ok(job)
}

struct PlainChild {
    child: Child,
    #[cfg(unix)]
    exited: bool,
    #[cfg(unix)]
    cleaned: bool,
    #[cfg(windows)]
    job: crate::platform::windows::Job,
}

#[cfg(unix)]
impl Drop for PlainChild {
    fn drop(&mut self) {
        if !self.cleaned {
            let _ = crate::platform::unix::signal_group(self.child.id(), libc::SIGKILL);
        }
    }
}

impl ChildProcess for PlainChild {
    fn try_wait(&mut self) -> io::Result<Option<RawExit>> {
        let status = self.child.try_wait()?;
        #[cfg(unix)]
        if status.is_some() {
            self.exited = true;
        }
        Ok(status.map(|status| RawExit {
            code: status.code(),
            #[cfg(unix)]
            signal: std::os::unix::process::ExitStatusExt::signal(&status),
            #[cfg(not(unix))]
            signal: None,
        }))
    }

    fn interrupt(&mut self) -> io::Result<bool> {
        #[cfg(unix)]
        return crate::platform::unix::signal_group(self.child.id(), libc::SIGTERM).map(|()| true);
        #[cfg(not(unix))]
        Ok(false)
    }

    fn kill(&mut self) -> io::Result<()> {
        #[cfg(unix)]
        {
            let result = crate::platform::unix::signal_group(self.child.id(), libc::SIGKILL);
            if self.exited {
                self.cleaned = true;
            }
            result
        }
        #[cfg(windows)]
        {
            self.job.terminate()
        }
        #[cfg(not(any(unix, windows)))]
        {
            self.child.kill()
        }
    }
}
