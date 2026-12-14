//! Commands for the tests: a sandbox whose commands print what a test
//! scripts, on the fake system's clock, and a fake network behind the
//! real egress proxy, so no test reaches the internet.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_core::{CommandHost, System};
use local_core::egress_proxy::{Dialer, NetFuture, ProxyOptions, Resolver};
use orb_runtime::{
    Exit, Mode, Output, OutputChunk, Policy, ProcessId, ReadResponse, RuntimeError, Sandbox,
    SandboxStatus, StartRequest, WriteStatus,
};

use super::FakeSystem;

/// A made-up public address that every name resolves to, and that the
/// fake dialer routes to the local web server.
pub const PUBLIC: &str = "151.101.1.1";

/// What a command started with.
#[derive(Debug, Clone)]
pub struct Started {
    /// The shell's script: the command, after any lines Noura adds.
    pub script: String,
    pub env: Vec<(String, String)>,
    /// The command's own proxy pass, when it has one.
    pub proxy: Option<SocketAddr>,
    pub mode: Mode,
    /// Its time limit.
    pub timeout: Option<Duration>,
    /// What the policy grants it in the stage, when it has a stage.
    pub stage: Option<orb_runtime::StageGrant>,
}

impl Started {
    /// The value of the variable `key` the command sees.
    pub fn var(&self, key: &str) -> Option<String> {
        self.env
            .iter()
            .rev()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
    }

    /// `$NOURA_WORKSPACE`.
    pub fn workspace(&self) -> PathBuf {
        PathBuf::from(self.var("NOURA_WORKSPACE").expect("a workspace"))
    }
}

/// What a scripted command prints, at what time since it started on the
/// fake clock, and when it ends with what code. `None` runs until stopped.
#[derive(Debug, Clone, Default)]
pub struct Script {
    pub output: Vec<(u64, Vec<u8>)>,
    pub exit: Option<(u64, i32)>,
}

impl Script {
    /// Prints `text` and exits with `code` at once.
    pub fn prints(text: impl Into<Vec<u8>>, code: i32) -> Self {
        Self {
            output: vec![(0, text.into())],
            exit: Some((0, code)),
        }
    }

    /// Prints `text` and runs until it's stopped.
    pub fn runs(text: impl Into<Vec<u8>>) -> Self {
        Self {
            output: vec![(0, text.into())],
            exit: None,
        }
    }
}

type ScriptFn = dyn Fn(&Started) -> Script + Send + Sync;

/// The commands a test's runs start, and how each one ends.
pub struct Fake {
    system: Arc<FakeSystem>,
    script: Arc<ScriptFn>,
    started: Arc<Mutex<Vec<Started>>>,
    /// Commands still running, as `(script, stopped)`.
    processes: Arc<Mutex<Vec<(String, Arc<Mutex<Process>>)>>>,
}

impl Fake {
    /// Each command does what `script` says for what it started with. The
    /// closure runs as the command starts, so it may change the stage or
    /// reach the proxy as the command would.
    pub fn new(
        system: &Arc<FakeSystem>,
        script: impl Fn(&Started) -> Script + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            system: system.clone(),
            script: Arc::new(script),
            started: Arc::new(Mutex::new(Vec::new())),
            processes: Arc::new(Mutex::new(Vec::new())),
        })
    }

    /// Every command started, oldest first.
    pub fn started(&self) -> Vec<Started> {
        self.started.lock().unwrap().clone()
    }

    /// The scripts of the commands still running.
    pub fn running(&self) -> Vec<String> {
        self.processes
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, process)| process.lock().unwrap().ended.is_none())
            .map(|(script, _)| script.clone())
            .collect()
    }

    /// A host whose probe says `status`, with this fake as its sandbox and
    /// `net` behind the proxy.
    pub fn host(self: &Arc<Self>, status: SandboxStatus, net: &Arc<FakeNet>) -> CommandHost {
        let fake = self.clone();
        CommandHost {
            probe: Arc::new(move || status.clone()),
            sandbox: Arc::new(move |policy: Policy, mode: Mode| -> Arc<dyn Sandbox> {
                Arc::new(FakeCommands {
                    fake: fake.clone(),
                    policy,
                    mode,
                    process: Mutex::new(None),
                })
            }),
            toolchains: None,
            proxy: net.options(),
            yield_after: app_core::COMMAND_YIELD_AFTER,
        }
    }
}

/// The sandbox of one command.
struct FakeCommands {
    fake: Arc<Fake>,
    policy: Policy,
    mode: Mode,
    process: Mutex<Option<Arc<Mutex<Process>>>>,
}

struct Process {
    started: jiff::Timestamp,
    script: Script,
    ended: Option<Exit>,
    stdin: Vec<u8>,
}

fn exited(code: Option<i32>, terminated: bool) -> Exit {
    Exit {
        code,
        signal: None,
        timed_out: false,
        terminated,
        sandbox_denied: false,
    }
}

impl FakeCommands {
    fn process(&self) -> Result<Arc<Mutex<Process>>, RuntimeError> {
        self.process
            .lock()
            .unwrap()
            .clone()
            .ok_or(RuntimeError::UnknownProcess(ProcessId(1)))
    }
}

impl Sandbox for FakeCommands {
    fn mode(&self) -> Mode {
        self.mode
    }

    fn start(&self, request: StartRequest) -> Result<ProcessId, RuntimeError> {
        let started = Started {
            script: request.argv.last().cloned().unwrap_or_default(),
            env: self.policy.environment(&request.env),
            proxy: request.proxy,
            mode: self.mode,
            timeout: request.timeout,
            stage: self.policy.stage().cloned(),
        };
        self.fake.started.lock().unwrap().push(started.clone());
        let script = (self.fake.script)(&started);
        let process = Arc::new(Mutex::new(Process {
            started: self.fake.system.now(),
            script,
            ended: None,
            stdin: Vec::new(),
        }));
        self.fake
            .processes
            .lock()
            .unwrap()
            .push((started.script.clone(), process.clone()));
        *self.process.lock().unwrap() = Some(process);
        Ok(ProcessId(1))
    }

    fn read(
        &self,
        _id: ProcessId,
        after_seq: u64,
        _max_bytes: usize,
        wait: Duration,
    ) -> Result<ReadResponse, RuntimeError> {
        let process = self.process()?;
        let mut process = process.lock().unwrap();
        let elapsed = self
            .fake
            .system
            .now()
            .duration_since(process.started)
            .as_secs()
            .max(0) as u64;
        let ready = process
            .script
            .output
            .iter()
            .take_while(|(at, _)| *at <= elapsed)
            .count();
        let chunks: Vec<OutputChunk> = process
            .script
            .output
            .iter()
            .enumerate()
            .take(ready)
            .skip(after_seq as usize)
            .map(|(index, (_, bytes))| OutputChunk {
                seq: index as u64 + 1,
                output: Output::Stdout(bytes.clone()),
            })
            .collect();
        let next_seq = chunks.last().map_or(after_seq, |chunk| chunk.seq);
        if process.ended.is_none()
            && let Some((at, code)) = process.script.exit
            && at <= elapsed
            && ready == process.script.output.len()
        {
            process.ended = Some(exited(Some(code), false));
        }
        let exit = process
            .ended
            .filter(|_| next_seq as usize >= ready.min(process.script.output.len()));
        drop(process);
        if chunks.is_empty() && exit.is_none() {
            std::thread::sleep(wait.min(Duration::from_millis(10)));
        }
        Ok(ReadResponse {
            chunks,
            next_seq,
            exit,
        })
    }

    fn write(&self, _id: ProcessId, bytes: &[u8]) -> Result<WriteStatus, RuntimeError> {
        let process = self.process()?;
        let mut process = process.lock().unwrap();
        if process.ended.is_some() {
            return Ok(WriteStatus::StdinClosed);
        }
        process.stdin.extend_from_slice(bytes);
        Ok(WriteStatus::Accepted)
    }

    fn close_stdin(&self, _id: ProcessId) -> Result<(), RuntimeError> {
        Ok(())
    }

    fn terminate(&self, _id: ProcessId) -> Result<(), RuntimeError> {
        let process = self.process()?;
        let mut process = process.lock().unwrap();
        process.ended.get_or_insert(exited(None, true));
        Ok(())
    }

    fn forget(&self, id: ProcessId) -> Result<(), RuntimeError> {
        self.terminate(id)
    }

    fn programs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

// ---- A fake network ----------------------------------------------------

/// Every name resolves to [`PUBLIC`], which routes to a web server on
/// this computer that answers each request with `page`.
pub struct FakeNet {
    server: SocketAddr,
    lookups: Mutex<Vec<String>>,
}

impl FakeNet {
    pub fn new(page: &str) -> Arc<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = listener.local_addr().unwrap();
        let page = page.to_owned();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let page = page.clone();
                std::thread::spawn(move || answer(stream, &page));
            }
        });
        Arc::new(Self {
            server,
            lookups: Mutex::new(Vec::new()),
        })
    }

    /// The names the proxy resolved, so allowed.
    pub fn lookups(&self) -> Vec<String> {
        self.lookups.lock().unwrap().clone()
    }

    fn options(self: &Arc<Self>) -> ProxyOptions {
        ProxyOptions {
            resolver: self.clone(),
            dialer: self.clone(),
            ..ProxyOptions::default()
        }
    }
}

fn answer(mut stream: TcpStream, page: &str) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|read| read > 0) {
        if line == "\r\n" {
            break;
        }
        line.clear();
    }
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}

impl Resolver for FakeNet {
    fn resolve<'a>(&'a self, host: &'a str, _port: u16) -> NetFuture<'a, Vec<IpAddr>> {
        self.lookups.lock().unwrap().push(host.to_owned());
        Box::pin(async move { Ok(vec![PUBLIC.parse().unwrap()]) })
    }
}

impl Dialer for FakeNet {
    fn connect(&self, _address: SocketAddr) -> NetFuture<'_, tokio::net::TcpStream> {
        let server = self.server;
        Box::pin(tokio::net::TcpStream::connect(server))
    }
}

/// What a command that fetches `http://<host>/` through its proxy pass
/// reads: the response through a `CONNECT` tunnel, or the proxy's
/// refusal.
pub fn fetch(started: &Started, host: &str) -> io::Result<String> {
    let proxy = started.proxy.ok_or_else(|| io::Error::other("no proxy"))?;
    let mut stream = TcpStream::connect(proxy)?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    write!(
        stream,
        "CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n\r\n"
    )?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut status = String::new();
    reader.read_line(&mut status)?;
    if !status.contains(" 200") {
        let mut rest = String::new();
        let _ = reader.read_to_string(&mut rest);
        return Ok(format!("{status}{rest}"));
    }
    let mut line = String::new();
    while reader.read_line(&mut line)? > 0 && line != "\r\n" {
        line.clear();
    }
    write!(stream, "GET / HTTP/1.1\r\nHost: {host}\r\n\r\n")?;
    let mut page = String::new();
    reader.read_to_string(&mut page)?;
    Ok(page)
}

/// The commands a test expects this computer to sandbox, by CI's
/// `NOURA_SANDBOX_EXPECTED`: a computer without a sandbox passes only
/// where CI expects none.
pub fn real_sandbox() -> bool {
    match (
        super::sandbox_status(),
        std::env::var("NOURA_SANDBOX_EXPECTED").ok().as_deref(),
    ) {
        (SandboxStatus::Sandboxed, Some("unavailable")) => {
            panic!("CI expected no sandbox on this runner, but probe() found one")
        }
        (SandboxStatus::Sandboxed, _) => true,
        (SandboxStatus::Unavailable(why), Some("sandboxed")) => {
            panic!("CI expected a sandbox on this runner: {why}")
        }
        (SandboxStatus::Unavailable(why), _) => {
            eprintln!("this computer can't sandbox commands: {why}");
            false
        }
    }
}

/// The probe's answer on a computer without a sandbox, for tests.
pub fn unavailable() -> SandboxStatus {
    SandboxStatus::Unavailable(orb_runtime::Unavailable {
        reason: orb_runtime::Reason::MacosTooOld,
        detail: "a test's computer".to_owned(),
    })
}

/// A file the run's scratch folder holds, by its path there.
pub fn scratch_file(app_data: &std::path::Path, run: &str, relative: &str) -> Option<Vec<u8>> {
    std::fs::read(
        app_data
            .join("runs")
            .join(run)
            .join("scratch")
            .join(relative),
    )
    .ok()
}

/// The first run of the Orb `orb`'s records.
pub fn first_run(root: &std::path::Path) -> Option<String> {
    super::orbs::run_files(root)
        .into_iter()
        .find_map(|(_, text)| super::ai::frontmatter(&text, "id"))
}

/// The values a list property such as `services` holds in a record's
/// frontmatter.
pub fn list_property(text: &str, key: &str) -> Vec<String> {
    let Some((front, _)) = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
    else {
        return Vec::new();
    };
    let mut values = Vec::new();
    let mut inside = false;
    for line in front.lines() {
        if let Some(rest) = line.strip_prefix(&format!("{key}:")) {
            inside = rest.trim().is_empty();
            continue;
        }
        if inside {
            match line.strip_prefix("- ") {
                Some(value) => values.push(value.trim_matches('\'').to_owned()),
                None => inside = false,
            }
        }
    }
    values
}
