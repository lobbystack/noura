//! Starting Chrome with its two debugging pipes, and stopping it with
//! every process it started.
//!
//! On macOS and Linux, Chrome reads commands on file descriptor 3 and
//! writes on 4, and runs in a process group of its own so the controller
//! can end the whole tree. On Windows the pipes are inherited handles that
//! `--remote-debugging-io-pipes` names, and Chrome runs in a job object
//! (`windows.rs`).

use std::io;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

/// How Chrome starts.
#[derive(Debug, Clone)]
pub(crate) struct Launch {
    pub executable: PathBuf,
    pub profile: PathBuf,
    pub proxy_url: String,
    pub window: (u32, u32),
}

impl Launch {
    /// Chrome's flags. No flag opens a debugging port, and none turns off
    /// Chrome's own sandbox.
    pub fn args(&self) -> Vec<String> {
        let mut args = vec![
            "--headless".to_owned(),
            "--remote-debugging-pipe".to_owned(),
            format!("--user-data-dir={}", self.profile.display()),
            format!("--proxy-server={}", self.proxy_url),
            // Chrome sends loopback addresses around any proxy unless told
            // otherwise; this sends them to the proxy, which refuses them.
            "--proxy-bypass-list=<-loopback>".to_owned(),
            // WebRTC would otherwise send UDP around the proxy.
            "--force-webrtc-ip-handling-policy=disable_non_proxied_udp".to_owned(),
            "--no-first-run".to_owned(),
            "--no-default-browser-check".to_owned(),
            "--disable-default-apps".to_owned(),
            format!("--window-size={},{}", self.window.0, self.window.1),
        ];
        args.extend(
            super::CREDENTIAL_STORE_ARGS
                .iter()
                .map(|&arg| arg.to_owned()),
        );
        // Chrome started from an elevated process on Windows relaunches
        // itself unelevated, which would leave the pipes behind.
        // Playwright turns that off too.
        if cfg!(windows) {
            args.push("--disable-features=AutoDeElevate".to_owned());
        }
        // The first tab opens blank rather than on chrome://newtab.
        args.push("about:blank".to_owned());
        args
    }
}

/// A running Chrome and the processes it started.
pub(crate) struct ChromeProcess {
    pid: u32,
    exited: watch::Receiver<bool>,
    #[cfg(windows)]
    child: Arc<super::windows::Child>,
}

/// The two ends the controller keeps.
pub(crate) struct Pipes {
    pub to_chrome: std::io::PipeWriter,
    pub from_chrome: std::io::PipeReader,
}

impl ChromeProcess {
    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn has_exited(&self) -> bool {
        *self.exited.borrow()
    }

    /// Resolves once the main process has exited.
    pub async fn exited(&self) {
        let mut exited = self.exited.clone();
        let _ = exited.wait_for(|exited| *exited).await;
    }

    /// Ends Chrome and every process it started, and waits up to `wait`
    /// for the main process to go.
    pub async fn kill(&self, wait: Duration) {
        self.kill_tree();
        let _ = tokio::time::timeout(wait, self.exited()).await;
        // Helpers that outlived the main process go too.
        self.kill_tree();
    }

    #[cfg(unix)]
    fn kill_tree(&self) {
        // Chrome leads its own process group, whose ID is its PID.
        // SAFETY: killpg takes plain integers.
        unsafe { libc::killpg(self.pid as libc::pid_t, libc::SIGKILL) };
    }

    #[cfg(windows)]
    fn kill_tree(&self) {
        let _ = self.child.kill();
    }
}

impl Drop for ChromeProcess {
    fn drop(&mut self) {
        if !self.has_exited() {
            self.kill_tree();
        }
    }
}

/// Starts Chrome with its pipes.
pub(crate) fn spawn(launch: &Launch) -> io::Result<(ChromeProcess, Pipes)> {
    std::fs::create_dir_all(&launch.profile)?;
    spawn_platform(&launch.executable, &launch.args())
}

#[cfg(unix)]
fn spawn_platform(executable: &Path, args: &[String]) -> io::Result<(ChromeProcess, Pipes)> {
    use std::os::fd::AsRawFd;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    // Both ends are close-on-exec; the child gets its two ends as 3 and 4
    // through dup2, which clears the flag on the copies only.
    let (chrome_reads, to_chrome) = std::io::pipe()?;
    let (from_chrome, chrome_writes) = std::io::pipe()?;
    let read_fd = chrome_reads.as_raw_fd();
    let write_fd = chrome_writes.as_raw_fd();
    let mut command = Command::new(executable);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: only async-signal-safe calls (umask, setpgid, fcntl, dup2)
    // between fork and exec.
    unsafe {
        command.pre_exec(move || {
            // Chrome creates its profile owner-only: folders 0700, files
            // 0600.
            libc::umask(0o077);
            if libc::setpgid(0, 0) != 0 {
                return Err(io::Error::last_os_error());
            }
            // Move both above 4 first, so one dup2 can't overwrite the
            // other's source.
            let high_read = libc::fcntl(read_fd, libc::F_DUPFD_CLOEXEC, 10);
            let high_write = libc::fcntl(write_fd, libc::F_DUPFD_CLOEXEC, 10);
            if high_read < 0 || high_write < 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::dup2(high_read, 3) < 0 || libc::dup2(high_write, 4) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn()?;
    drop(chrome_reads);
    drop(chrome_writes);
    let pid = child.id();
    // The waiter reaps the process with waitpid, so the Child handle goes
    // unused; std never waits on drop.
    drop(child);
    let (exited_sender, exited) = watch::channel(false);
    std::thread::Builder::new()
        .name("noura-chrome-wait".into())
        .spawn(move || {
            let mut status = 0;
            loop {
                // SAFETY: waits for our own child.
                let result = unsafe { libc::waitpid(pid as libc::pid_t, &mut status, 0) };
                if result >= 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                    break;
                }
            }
            exited_sender.send_replace(true);
        })?;
    Ok((
        ChromeProcess { pid, exited },
        Pipes {
            to_chrome,
            from_chrome,
        },
    ))
}

#[cfg(windows)]
fn spawn_platform(executable: &Path, args: &[String]) -> io::Result<(ChromeProcess, Pipes)> {
    let (child, pipes) = super::windows::Child::spawn(executable, args)?;
    let child = Arc::new(child);
    let pid = child.id();
    let (exited_sender, exited) = watch::channel(false);
    let waiter = child.clone();
    std::thread::Builder::new()
        .name("noura-chrome-wait".into())
        .spawn(move || {
            let _ = waiter.wait();
            exited_sender.send_replace(true);
        })?;
    Ok((ChromeProcess { pid, exited, child }, pipes))
}
