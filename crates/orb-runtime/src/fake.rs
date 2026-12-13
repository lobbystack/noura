//! A [`Sandbox`] that runs nothing, for tests of the code that uses one.
//! Each program name gets a scripted result; an unscripted program fails
//! with [`RuntimeError::ProgramNotFound`].

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use crate::error::RuntimeError;
use crate::output::{OutputLog, Stream};
use crate::sandbox::{Exit, Mode, ProcessId, ReadResponse, Sandbox, StartRequest, WriteStatus};

/// What a scripted program prints and how it ends.
#[derive(Debug, Clone)]
pub struct FakeCommand {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// `None` keeps the process running until it's terminated.
    pub exit: Option<Exit>,
}

impl FakeCommand {
    /// Prints `stdout` and exits with `code`.
    pub fn prints(stdout: impl Into<Vec<u8>>, code: i32) -> Self {
        Self {
            stdout: stdout.into(),
            stderr: Vec::new(),
            exit: Some(Exit {
                code: Some(code),
                signal: None,
                timed_out: false,
                terminated: false,
                sandbox_denied: false,
            }),
        }
    }

    /// Runs until terminated.
    pub fn runs() -> Self {
        Self {
            stdout: Vec::new(),
            stderr: Vec::new(),
            exit: None,
        }
    }
}

struct FakeProcess {
    log: OutputLog,
    exit: Option<Exit>,
    stdin: Vec<u8>,
    stdin_open: bool,
}

/// The fake. Scripts are keyed by `argv[0]` as given.
pub struct FakeSandbox {
    mode: Mode,
    scripts: Mutex<HashMap<String, FakeCommand>>,
    started: Mutex<Vec<StartRequest>>,
    processes: Mutex<HashMap<ProcessId, FakeProcess>>,
}

impl FakeSandbox {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            scripts: Mutex::new(HashMap::new()),
            started: Mutex::new(Vec::new()),
            processes: Mutex::new(HashMap::new()),
        }
    }

    /// Scripts what `program` does.
    pub fn script(&self, program: &str, command: FakeCommand) {
        lock(&self.scripts).insert(program.to_owned(), command);
    }

    /// Every request `start` accepted, in order.
    pub fn started(&self) -> Vec<StartRequest> {
        lock(&self.started).clone()
    }

    /// What was written to a process's standard input.
    pub fn stdin(&self, id: ProcessId) -> Vec<u8> {
        lock(&self.processes)
            .get(&id)
            .map(|process| process.stdin.clone())
            .unwrap_or_default()
    }
}

impl Sandbox for FakeSandbox {
    fn mode(&self) -> Mode {
        self.mode
    }

    fn start(&self, request: StartRequest) -> Result<ProcessId, RuntimeError> {
        let program = request.argv.first().ok_or(RuntimeError::EmptyCommand)?;
        let script = lock(&self.scripts)
            .get(program)
            .cloned()
            .ok_or_else(|| RuntimeError::ProgramNotFound(program.clone()))?;
        let mut started = lock(&self.started);
        started.push(request);
        let id = ProcessId(started.len() as u64);
        let mut log = OutputLog::new(crate::output::OUTPUT_CAP);
        if !script.stdout.is_empty() {
            log.push(Stream::Stdout, &script.stdout);
        }
        if !script.stderr.is_empty() {
            log.push(Stream::Stderr, &script.stderr);
        }
        lock(&self.processes).insert(
            id,
            FakeProcess {
                log,
                exit: script.exit,
                stdin: Vec::new(),
                stdin_open: script.exit.is_none(),
            },
        );
        Ok(id)
    }

    fn read(
        &self,
        id: ProcessId,
        after_seq: u64,
        max_bytes: usize,
        _wait: Duration,
    ) -> Result<ReadResponse, RuntimeError> {
        let processes = lock(&self.processes);
        let process = processes.get(&id).ok_or(RuntimeError::UnknownProcess(id))?;
        let chunks = process.log.read(after_seq, max_bytes);
        let next_seq = chunks
            .last()
            .map_or(after_seq, |chunk| chunk.seq.max(after_seq));
        let exit = process.exit.filter(|_| next_seq >= process.log.last_seq());
        Ok(ReadResponse {
            chunks,
            next_seq,
            exit,
        })
    }

    fn write(&self, id: ProcessId, bytes: &[u8]) -> Result<WriteStatus, RuntimeError> {
        let mut processes = lock(&self.processes);
        let process = processes
            .get_mut(&id)
            .ok_or(RuntimeError::UnknownProcess(id))?;
        if !process.stdin_open {
            return Ok(WriteStatus::StdinClosed);
        }
        process.stdin.extend_from_slice(bytes);
        Ok(WriteStatus::Accepted)
    }

    fn close_stdin(&self, id: ProcessId) -> Result<(), RuntimeError> {
        let mut processes = lock(&self.processes);
        let process = processes
            .get_mut(&id)
            .ok_or(RuntimeError::UnknownProcess(id))?;
        process.stdin_open = false;
        Ok(())
    }

    fn terminate(&self, id: ProcessId) -> Result<(), RuntimeError> {
        let mut processes = lock(&self.processes);
        let process = processes
            .get_mut(&id)
            .ok_or(RuntimeError::UnknownProcess(id))?;
        process.stdin_open = false;
        process.exit.get_or_insert(Exit {
            code: None,
            signal: None,
            timed_out: false,
            terminated: true,
            sandbox_denied: false,
        });
        Ok(())
    }

    fn forget(&self, id: ProcessId) -> Result<(), RuntimeError> {
        lock(&self.processes)
            .remove(&id)
            .map(|_| ())
            .ok_or(RuntimeError::UnknownProcess(id))
    }

    fn programs(&self) -> Vec<PathBuf> {
        let mut programs: Vec<PathBuf> = Vec::new();
        for request in lock(&self.started).iter() {
            let program = PathBuf::from(&request.argv[0]);
            if !programs.contains(&program) {
                programs.push(program);
            }
        }
        programs
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}
