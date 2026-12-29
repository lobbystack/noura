//! The [`Sandbox`] implementation both modes share: it resolves and records
//! each program, keeps each process's output, enforces the time limit and
//! terminates process groups. A [`Launcher`] starts the process, in the
//! sandbox or without one.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use crate::denial;
use crate::error::RuntimeError;
use crate::output::{OUTPUT_CAP, OutputLog, Stream};
use crate::policy::{Limits, Policy};
use crate::programs::{ProgramRecord, resolve_program};
use crate::sandbox::{
    Exit, Mode, ProcessId, ReadResponse, Sandbox, StartRequest, Stdin, WriteStatus,
};

/// How long terminate waits after SIGTERM before SIGKILL.
pub const TERMINATE_GRACE: Duration = Duration::from_secs(2);

/// How long the runtime waits, after a process exits, for output its
/// children still hold open before it reports the exit.
const OUTPUT_GRACE: Duration = Duration::from_millis(300);

/// How often the supervisor checks whether a process exited.
const POLL: Duration = Duration::from_millis(10);

/// The most a terminate waits for the process to be gone.
const TERMINATE_LIMIT: Duration = Duration::from_secs(15);

/// What a launcher needs to start one command.
#[derive(Debug, Clone)]
pub(crate) struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub stdin: Stdin,
    pub limits: Limits,
    /// The command's egress proxy: the start request's, or the policy's.
    pub proxy: Option<std::net::SocketAddr>,
}

/// A started process and its pipes.
pub(crate) struct Launched {
    pub child: Box<dyn ChildProcess>,
    pub stdin: Option<Box<dyn Write + Send>>,
    pub stdout: Box<dyn Read + Send>,
    pub stderr: Box<dyn Read + Send>,
}

/// How a process ended, as the operating system reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RawExit {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

pub(crate) trait ChildProcess: Send {
    /// Reaps the process if it exited.
    fn try_wait(&mut self) -> io::Result<Option<RawExit>>;
    /// Asks the process group to stop: SIGTERM on Unix. Returns `false`
    /// where no such signal exists, as on Windows, so
    /// [`ChildProcess::kill`] follows at once.
    fn interrupt(&mut self) -> io::Result<bool>;
    /// Ends the process group or the job object's processes now.
    fn kill(&mut self) -> io::Result<()>;
    /// Unblocks the output readers when children keep the pipes open.
    fn close_output(&mut self) {}
}

pub(crate) trait Launcher: Send + Sync {
    fn mode(&self) -> Mode;
    fn launch(&self, policy: &Policy, plan: &LaunchPlan) -> Result<Launched, RuntimeError>;
}

/// Runs one run's commands with a launcher. Build one with
/// [`crate::sandboxed`] or [`crate::full_access`].
pub struct Executor {
    launcher: Box<dyn Launcher>,
    policy: Policy,
    processes: Mutex<HashMap<ProcessId, Arc<Process>>>,
    next_id: AtomicU64,
    programs: ProgramRecord,
}

impl Executor {
    pub(crate) fn new(launcher: Box<dyn Launcher>, policy: Policy) -> Self {
        Self {
            launcher,
            policy,
            processes: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            programs: ProgramRecord::default(),
        }
    }

    pub fn policy(&self) -> &Policy {
        &self.policy
    }

    fn process(&self, id: ProcessId) -> Result<Arc<Process>, RuntimeError> {
        lock(&self.processes)
            .get(&id)
            .cloned()
            .ok_or(RuntimeError::UnknownProcess(id))
    }
}

impl Sandbox for Executor {
    fn mode(&self) -> Mode {
        self.launcher.mode()
    }

    fn start(&self, request: StartRequest) -> Result<ProcessId, RuntimeError> {
        let Some((argv0, args)) = request.argv.split_first() else {
            return Err(RuntimeError::EmptyCommand);
        };
        let cwd = request
            .cwd
            .clone()
            .unwrap_or_else(|| self.policy.folders().scratch().to_path_buf());
        let program = resolve_program(argv0, &self.policy.command_path(), &cwd)
            .ok_or_else(|| RuntimeError::ProgramNotFound(argv0.clone()))?;
        if request
            .proxy
            .is_some_and(|address| !address.ip().is_loopback())
        {
            return Err(RuntimeError::ProxyNotLoopback);
        }
        let mut limits = self.policy.limits();
        if let Some(timeout) = request.timeout {
            limits.time = timeout;
        }
        let plan = LaunchPlan {
            program,
            args: args.to_vec(),
            cwd,
            env: self.policy.environment(&request.env),
            stdin: request.stdin,
            limits,
            proxy: request.proxy.or(self.policy.proxy()),
        };
        let launched = self.launcher.launch(&self.policy, &plan)?;
        self.programs.record(&plan.program);
        let id = ProcessId(self.next_id.fetch_add(1, Ordering::Relaxed));
        let sandboxed = self.mode() == Mode::Sandboxed;
        let process = Process::spawn(launched, limits.time, sandboxed);
        lock(&self.processes).insert(id, process);
        tracing::debug!(%id, program = %plan.program.display(), "started a command");
        Ok(id)
    }

    fn read(
        &self,
        id: ProcessId,
        after_seq: u64,
        max_bytes: usize,
        wait: Duration,
    ) -> Result<ReadResponse, RuntimeError> {
        Ok(self.process(id)?.read(after_seq, max_bytes, wait))
    }

    fn write(&self, id: ProcessId, bytes: &[u8]) -> Result<WriteStatus, RuntimeError> {
        Ok(self.process(id)?.write(bytes))
    }

    fn close_stdin(&self, id: ProcessId) -> Result<(), RuntimeError> {
        lock(&self.process(id)?.stdin).take();
        Ok(())
    }

    fn terminate(&self, id: ProcessId) -> Result<(), RuntimeError> {
        self.process(id)?.terminate(Ending::Terminated);
        Ok(())
    }

    fn kill(&self, id: ProcessId) -> Result<(), RuntimeError> {
        let process = self.process(id)?;
        let mut child = lock(&process.child);
        {
            let mut state = lock(&process.state);
            // Once it ended, its number may be another process's.
            if state.exit.is_some() {
                return Ok(());
            }
            state.ending.get_or_insert(Ending::Terminated);
        }
        if let Err(error) = child.kill() {
            tracing::debug!(%error, "couldn't kill a command");
        }
        Ok(())
    }

    fn forget(&self, id: ProcessId) -> Result<(), RuntimeError> {
        let process = self.process(id)?;
        process.terminate(Ending::Terminated);
        lock(&self.processes).remove(&id);
        Ok(())
    }

    fn programs(&self) -> Vec<PathBuf> {
        self.programs.list()
    }
}

impl Drop for Executor {
    fn drop(&mut self) {
        let processes: Vec<_> = lock(&self.processes).drain().map(|(_, p)| p).collect();
        for process in processes {
            process.kill_now();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    Terminated,
    TimedOut,
}

struct Process {
    state: Mutex<State>,
    changed: Condvar,
    child: Mutex<Box<dyn ChildProcess>>,
    stdin: Mutex<Option<Box<dyn Write + Send>>>,
    /// Held by whoever terminates, so a timeout and a terminate call don't
    /// run the SIGTERM and SIGKILL steps twice.
    ending: Mutex<()>,
}

struct State {
    log: OutputLog,
    open_streams: usize,
    mentions_denial: bool,
    raw_exit: Option<RawExit>,
    ending: Option<Ending>,
    /// Set once the exit is known and the output is in.
    exit: Option<Exit>,
}

impl Process {
    fn spawn(launched: Launched, time_limit: Duration, sandboxed: bool) -> Arc<Self> {
        let process = Arc::new(Self {
            state: Mutex::new(State {
                log: OutputLog::new(OUTPUT_CAP),
                open_streams: 2,
                mentions_denial: false,
                raw_exit: None,
                ending: None,
                exit: None,
            }),
            changed: Condvar::new(),
            child: Mutex::new(launched.child),
            stdin: Mutex::new(launched.stdin),
            ending: Mutex::new(()),
        });
        for (stream, reader) in [
            (Stream::Stdout, launched.stdout),
            (Stream::Stderr, launched.stderr),
        ] {
            let process = Arc::clone(&process);
            thread::Builder::new()
                .name("orb-output".into())
                .spawn(move || process.pump(stream, reader))
                .expect("the output thread starts");
        }
        let supervisor = Arc::clone(&process);
        thread::Builder::new()
            .name("orb-process".into())
            .spawn(move || supervisor.supervise(time_limit, sandboxed))
            .expect("the process thread starts");
        process
    }

    fn pump(&self, stream: Stream, mut reader: Box<dyn Read + Send>) {
        let mut buffer = vec![0; 8192];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    let mut state = lock(&self.state);
                    if !state.mentions_denial && denial::mentions_denial(&buffer[..n]) {
                        state.mentions_denial = true;
                    }
                    state.log.push(stream, &buffer[..n]);
                    drop(state);
                    self.changed.notify_all();
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        lock(&self.state).open_streams -= 1;
        self.changed.notify_all();
    }

    fn poll_child(&self) -> ControlFlow<RawExit> {
        let mut child = lock(&self.child);
        match child.try_wait() {
            Ok(Some(raw)) => ControlFlow::Break(raw),
            Ok(None) => ControlFlow::Continue(()),
            Err(error) => {
                // Without a way to watch it, the command can't keep running.
                tracing::warn!(%error, "couldn't check whether a command exited");
                let _ = child.kill();
                ControlFlow::Break(RawExit {
                    code: None,
                    signal: None,
                })
            }
        }
    }

    fn supervise(self: Arc<Self>, time_limit: Duration, sandboxed: bool) {
        let deadline = Instant::now() + time_limit;
        let raw = loop {
            if let ControlFlow::Break(raw) = self.poll_child() {
                break raw;
            }
            if Instant::now() >= deadline {
                let me = Arc::clone(&self);
                // Terminate waits for this thread to see the exit, so it
                // runs on its own thread.
                thread::spawn(move || me.terminate(Ending::TimedOut));
                // Keep polling; terminate's kill makes try_wait return, and
                // an OS status error ends the loop instead of hanging.
                let raw = loop {
                    if let ControlFlow::Break(raw) = self.poll_child() {
                        break raw;
                    }
                    thread::sleep(POLL);
                };
                break raw;
            }
            thread::sleep(POLL);
        };
        let mut state = lock(&self.state);
        state.raw_exit = Some(raw);
        self.changed.notify_all();
        let grace_end = Instant::now() + OUTPUT_GRACE;
        while state.open_streams > 0 {
            let now = Instant::now();
            if now >= grace_end {
                break;
            }
            state = self
                .changed
                .wait_timeout(state, grace_end - now)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        let still_open = state.open_streams > 0;
        drop(state);
        {
            // End any background processes the command left in its process
            // group or job object once the command itself has exited.
            let mut child = lock(&self.child);
            if let Err(error) = child.kill() {
                tracing::debug!(%error, "couldn't kill leftover children of a command");
            }
            if still_open {
                // A child still holds the pipes: stop reading them.
                child.close_output();
            }
        }
        let mut state = lock(&self.state);
        let ending = state.ending;
        state.exit = Some(Exit {
            code: raw.code,
            signal: raw.signal,
            timed_out: ending == Some(Ending::TimedOut),
            terminated: ending == Some(Ending::Terminated),
            sandbox_denied: ending.is_none()
                && denial::likely_denied(sandboxed, raw.code, raw.signal, state.mentions_denial),
        });
        drop(state);
        lock(&self.stdin).take();
        self.changed.notify_all();
    }

    fn read(&self, after_seq: u64, max_bytes: usize, wait: Duration) -> ReadResponse {
        let deadline = Instant::now() + wait;
        let mut state = lock(&self.state);
        loop {
            let chunks = state.log.read(after_seq, max_bytes);
            let next_seq = chunks
                .last()
                .map_or(after_seq, |chunk| chunk.seq.max(after_seq));
            let at_end = next_seq >= state.log.last_seq();
            let exit = state.exit.filter(|_| at_end);
            if !chunks.is_empty() || exit.is_some() {
                return ReadResponse {
                    chunks,
                    next_seq,
                    exit,
                };
            }
            let now = Instant::now();
            if now >= deadline {
                return ReadResponse {
                    chunks,
                    next_seq,
                    exit: None,
                };
            }
            state = self
                .changed
                .wait_timeout(state, deadline - now)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    fn write(&self, bytes: &[u8]) -> WriteStatus {
        let mut stdin = lock(&self.stdin);
        let Some(pipe) = stdin.as_mut() else {
            return WriteStatus::StdinClosed;
        };
        match pipe.write_all(bytes).and_then(|()| pipe.flush()) {
            Ok(()) => WriteStatus::Accepted,
            Err(_) => {
                stdin.take();
                WriteStatus::StdinClosed
            }
        }
    }

    fn terminate(&self, ending: Ending) {
        let _one_at_a_time = lock(&self.ending);
        {
            let mut state = lock(&self.state);
            if state.exit.is_some() {
                return;
            }
            // A process that already exited on its own keeps its exit; the
            // kill below only reaches children it left behind.
            if state.raw_exit.is_none() {
                state.ending.get_or_insert(ending);
            }
        }
        lock(&self.stdin).take();
        let interrupted = match lock(&self.child).interrupt() {
            Ok(sent) => sent,
            Err(error) => {
                tracing::debug!(%error, "couldn't interrupt a command");
                false
            }
        };
        if !(interrupted && self.wait_for_raw_exit(TERMINATE_GRACE))
            && let Err(error) = lock(&self.child).kill()
        {
            tracing::warn!(%error, "couldn't kill a command");
        }
        // The main process may have exited at SIGTERM while a child it
        // started ignores it: kill the rest of the group too.
        if let Err(error) = lock(&self.child).kill() {
            tracing::debug!(%error, "couldn't kill a command's group");
        }
        self.wait_for_exit(TERMINATE_LIMIT);
    }

    fn kill_now(&self) {
        let mut child = lock(&self.child);
        {
            let mut state = lock(&self.state);
            // Once it ended, its group was already cleaned up and its PID
            // may belong to another process.
            if state.exit.is_some() {
                return;
            }
            state.ending.get_or_insert(Ending::Terminated);
        }
        let _ = child.kill();
    }

    fn wait_for_raw_exit(&self, limit: Duration) -> bool {
        self.wait_until(limit, |state| state.raw_exit.is_some())
    }

    fn wait_for_exit(&self, limit: Duration) -> bool {
        self.wait_until(limit, |state| state.exit.is_some())
    }

    fn wait_until(&self, limit: Duration, done: impl Fn(&State) -> bool) -> bool {
        let deadline = Instant::now() + limit;
        let mut state = lock(&self.state);
        while !done(&state) {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            state = self
                .changed
                .wait_timeout(state, deadline - now)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        true
    }
}

fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// The program's path as the sandbox's request format needs it.
pub(crate) fn text(path: &Path) -> Result<String, RuntimeError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| RuntimeError::NonUnicodePath(path.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;

    struct FailingWaitChild {
        fail_after_kill: bool,
        killed: Arc<AtomicBool>,
        kills: Arc<AtomicUsize>,
    }

    impl ChildProcess for FailingWaitChild {
        fn try_wait(&mut self) -> io::Result<Option<RawExit>> {
            if self.fail_after_kill && !self.killed.load(Ordering::SeqCst) {
                return Ok(None);
            }
            Err(io::Error::other("simulated OS status failure"))
        }

        fn interrupt(&mut self) -> io::Result<bool> {
            Ok(false)
        }

        fn kill(&mut self) -> io::Result<()> {
            self.killed.store(true, Ordering::SeqCst);
            self.kills.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    struct NormalChild {
        kills: Arc<AtomicUsize>,
    }

    impl ChildProcess for NormalChild {
        fn try_wait(&mut self) -> io::Result<Option<RawExit>> {
            Ok(Some(RawExit {
                code: Some(0),
                signal: None,
            }))
        }

        fn interrupt(&mut self) -> io::Result<bool> {
            Ok(false)
        }

        fn kill(&mut self) -> io::Result<()> {
            self.kills.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    fn launched(child: Box<dyn ChildProcess>) -> Launched {
        Launched {
            child,
            stdin: None,
            stdout: Box::new(io::empty()),
            stderr: Box::new(io::empty()),
        }
    }

    #[test]
    fn supervise_does_not_deadlock_when_try_wait_fails() {
        let killed = Arc::new(AtomicBool::new(false));
        let kills = Arc::new(AtomicUsize::new(0));
        let child = Box::new(FailingWaitChild {
            fail_after_kill: false,
            killed: Arc::clone(&killed),
            kills: Arc::clone(&kills),
        });
        let process = Process::spawn(launched(child), Duration::from_secs(5), false);
        let response = process.read(0, usize::MAX, Duration::from_secs(2));
        let exit = response.exit.expect("supervise must finish promptly");
        assert_eq!(exit.code, None);
        assert_eq!(exit.signal, None);
        assert!(killed.load(Ordering::SeqCst));
        assert!(kills.load(Ordering::SeqCst) >= 1);
    }

    #[test]
    fn supervise_does_not_hang_when_try_wait_fails_after_timeout() {
        let killed = Arc::new(AtomicBool::new(false));
        let kills = Arc::new(AtomicUsize::new(0));
        let child = Box::new(FailingWaitChild {
            fail_after_kill: true,
            killed: Arc::clone(&killed),
            kills: Arc::clone(&kills),
        });
        let process = Process::spawn(launched(child), Duration::from_millis(20), false);
        let response = process.read(0, usize::MAX, Duration::from_secs(2));
        let exit = response.exit.expect("supervise must finish after timeout");
        assert!(exit.timed_out, "{exit:?}");
        assert!(killed.load(Ordering::SeqCst));
        assert!(kills.load(Ordering::SeqCst) >= 1);
    }

    #[test]
    fn supervise_cleans_up_group_on_normal_exit() {
        let kills = Arc::new(AtomicUsize::new(0));
        let child = Box::new(NormalChild {
            kills: Arc::clone(&kills),
        });
        let process = Process::spawn(launched(child), Duration::from_secs(5), false);
        let response = process.read(0, usize::MAX, Duration::from_secs(2));
        let exit = response.exit.expect("command exited");
        assert_eq!(exit.code, Some(0));
        assert!(!exit.terminated);
        assert!(!exit.timed_out);
        assert_eq!(kills.load(Ordering::SeqCst), 1);
    }
}
