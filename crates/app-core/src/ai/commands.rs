//! Commands in a run (ADR 0011): `bash` runs a shell command and
//! `bash_poll` follows one that's still running.
//!
//! A command runs in `orb-runtime`'s sandbox with the run's scratch folder,
//! a staged copy of the workspace (`$NOURA_WORKSPACE`) and the egress proxy
//! as its only network. After it ends, `local-core` writes its changes
//! back through the run's activity log: removals and writes outside the
//! Orb's `writes` wait for your approval, asked from inside the call, and
//! so does each host the proxy refused. Full access runs the command as
//! you, in the workspace folder itself, with no sandbox and no proxy. On a
//! computer without a sandbox, each command asks first and then runs
//! unsandboxed over the stage.
//!
//! A command still running after 10 seconds yields: the call returns its
//! output so far and a session, and `noura__run_poll` reads more, writes
//! to its input or stops it, as Codex's unified exec does. A background
//! command is a service: the run's record lists it with the command that
//! starts it again, and it runs until the run ends.
//!
//! The model gets up to 16 KB of each call's output, its head and tail;
//! the whole output goes to `$NOURA_SCRATCH/.output/<call>.log`. Output
//! of a command that reached the network, or that ran where Noura can't
//! tell, is untrusted and taints the run.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use local_core::egress_proxy::{
    EgressProxy, NetworkUse, ProxyOptions, ProxyPass, ProxyRun, Refusal, RunNetwork,
};
use local_core::{Reach, StageScope, WorkspaceEngine, WriteBack, WrittenBack};
use orb_runtime::toolchains::{ClientOptions, Installed, RunToolchains, Tool, ToolchainClient};
use orb_runtime::{
    Exit, Mode, Output, Policy, ProcessId, RunFolders, Sandbox, SandboxStatus, Stage, StartRequest,
    Stdin,
};
use plugin_host::{AiToolCall, AiToolDefinition};
use serde_json::{Value, json};
use workspace_format::orb::{self, EVERYTHING, Orb, Service};

use super::{Ai, lock, tools::Settled};
use crate::approvals::{self, Decision, Reason};

/// The command tool's name.
pub(crate) const RUN: &str = "bash";

/// The tool that follows a command still running.
pub(crate) const POLL: &str = "bash_poll";

/// How long a command runs before its call yields.
pub const YIELD_AFTER: Duration = Duration::from_secs(10);

/// The most output one call returns to the model.
pub const MAX_OUTPUT: usize = 16 * 1024;

/// The longest a poll waits.
const MAX_WAIT: Duration = Duration::from_secs(30);

/// The longest time limit a command may ask for.
const MAX_TIMEOUT: Duration = Duration::from_secs(60 * 60);

/// How long a service may run: until its run ends.
const SERVICE_TIMEOUT: Duration = Duration::from_secs(24 * 60 * 60);

/// How long one read of a command's output waits for more.
const READ_WAIT: Duration = Duration::from_millis(100);

/// How long a background command's call watches it start.
const SERVICE_START: Duration = Duration::from_secs(1);

/// The longest command line the tool takes.
const MAX_COMMAND: usize = 64 * 1024;

/// Makes the sandbox for one command, from its policy, in a mode.
pub type MakeSandbox = Arc<dyn Fn(Policy, Mode) -> Arc<dyn Sandbox> + Send + Sync>;

/// What this computer runs commands with: whether it can sandbox them, the
/// sandbox itself, the toolchains and the egress proxy. The desktop app
/// passes the real ones with the toolchains on; tests replace any part.
#[derive(Clone)]
pub struct CommandHost {
    /// Whether this computer can sandbox commands. Noura asks once.
    pub probe: Arc<dyn Fn() -> SandboxStatus + Send + Sync>,
    pub sandbox: MakeSandbox,
    /// The toolchain manifest's client options, or none to run without
    /// toolchains, on the programs this computer has.
    pub toolchains: Option<ClientOptions>,
    pub proxy: ProxyOptions,
    /// How long a command runs before its call yields.
    pub yield_after: Duration,
}

impl CommandHost {
    /// This computer's sandbox and proxy, without toolchains.
    pub fn system() -> Self {
        Self {
            probe: Arc::new(orb_runtime::probe),
            sandbox: Arc::new(|policy, mode| -> Arc<dyn Sandbox> {
                match mode {
                    Mode::Sandboxed => Arc::new(orb_runtime::sandboxed(policy)),
                    Mode::FullAccess => Arc::new(orb_runtime::full_access(policy)),
                }
            }),
            toolchains: None,
            proxy: ProxyOptions::default(),
            yield_after: YIELD_AFTER,
        }
    }

    /// This computer's sandbox and proxy, without toolchains, taking
    /// `sandboxed` for the probe's answer instead of running its trial
    /// command: for a host with no operating system services, or a test
    /// that runs no command.
    pub fn assumed(sandboxed: bool) -> Self {
        let status = if sandboxed {
            SandboxStatus::Sandboxed
        } else {
            SandboxStatus::Unavailable(orb_runtime::Unavailable {
                reason: orb_runtime::Reason::SandboxCheckFailed,
                detail: "no operating system services".to_owned(),
            })
        };
        Self {
            probe: Arc::new(move || status.clone()),
            ..Self::system()
        }
    }

    /// The same, with the toolchains Noura's signed manifest pins.
    pub fn with_toolchains(mut self) -> Self {
        self.toolchains = Some(ClientOptions::default());
        self
    }
}

/// The command tools, as the model sees them.
pub(super) fn definitions() -> Vec<AiToolDefinition> {
    let shell = if cfg!(windows) {
        "Windows PowerShell"
    } else {
        "sh"
    };
    vec![
        AiToolDefinition {
            name: RUN.to_owned(),
            description: format!(
                "Run a shell command and return its output. It runs in {shell} in your scratch \
                 folder, $NOURA_SCRATCH, which is also $HOME. $NOURA_WORKSPACE holds a copy of the \
                 workspace: what you change there reaches the person's files once the command \
                 ends, and removals ask first. python3, pip, node and npm are on the PATH. A \
                 command still running after 10 seconds returns a session to follow with \
                 bash_poll. Give `background` to keep a server running until the run ends."
            ),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "command": { "type": "string", "minLength": 1 },
                    "timeout_ms": { "type": "integer", "minimum": 1000, "maximum": 3_600_000 },
                    "background": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string", "minLength": 1, "maxLength": 64 },
                            "restart": { "type": "string", "minLength": 1 }
                        },
                        "required": ["name"],
                        "additionalProperties": false
                    }
                },
                "required": ["command"],
                "additionalProperties": false
            })
            .to_string(),
        },
        AiToolDefinition {
            name: POLL.to_owned(),
            description: "Follow a command that's still running. Read more of its output, \
                          write to its input, or stop it."
                .to_owned(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session": { "type": "string", "minLength": 1 },
                    "wait_ms": { "type": "integer", "minimum": 0, "maximum": 30_000 },
                    "input": { "type": "string" },
                    "stop": { "type": "boolean" }
                },
                "required": ["session"],
                "additionalProperties": false
            })
            .to_string(),
        },
    ]
}

/// Whether `tool`, one of Noura's own, is a command tool.
pub(super) fn is_command_tool(tool: &str) -> bool {
    matches!(tool, RUN | POLL)
}

/// Pick an installed rustup toolchain that carries `wasm32-wasip2`, preferring
/// the toolchain pinned by Noura (`1.99.*`) so `cargo build --target wasm32-wasip2`
/// works immediately inside the sandbox even when `default` lacks the target.
fn wasm_rustup_toolchain(rustup_home: &Path) -> Option<String> {
    let toolchains = rustup_home.join("toolchains");
    let entries = std::fs::read_dir(toolchains).ok()?;
    let mut found: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.join("lib/rustlib/wasm32-wasip2").is_dir() {
                entry.file_name().into_string().ok()
            } else {
                None
            }
        })
        .collect();
    found.sort();
    found
        .iter()
        .find(|name| name.starts_with("1.99."))
        .cloned()
        .or_else(|| found.into_iter().next())
}

/// The command line a call to `noura__run` with `arguments` runs, for its
/// approval.
pub(super) fn command_line(arguments: &Value) -> Option<String> {
    arguments
        .get("command")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// The commands of every run on this device.
pub(crate) struct Commands {
    app_data: PathBuf,
    host: Mutex<CommandHost>,
    /// Whether this computer can sandbox commands, once the probe that
    /// starts with the service answers.
    status: Arc<Mutex<Option<SandboxStatus>>>,
    runtime: OnceLock<tokio::runtime::Runtime>,
    proxy: Mutex<Option<Arc<EgressProxy>>>,
    toolchains: Mutex<Option<ToolchainClient>>,
    runs: Mutex<HashMap<String, Arc<RunCommands>>>,
}

impl Commands {
    pub(crate) fn new(app_data: &Path, host: CommandHost) -> Self {
        let commands = Self {
            app_data: app_data.to_owned(),
            host: Mutex::new(host),
            status: Arc::new(Mutex::new(None)),
            runtime: OnceLock::new(),
            proxy: Mutex::new(None),
            toolchains: Mutex::new(None),
            runs: Mutex::new(HashMap::new()),
        };
        commands.open_toolchains();
        commands.start_probe();
        commands
    }

    /// Ask the probe in the background, which runs a trial command, so
    /// the first run that needs the answer rarely waits for it.
    fn start_probe(&self) {
        let status = self.status.clone();
        let probe = lock(&self.host).probe.clone();
        let started = std::thread::Builder::new()
            .name("sandbox-probe".to_owned())
            .spawn(move || {
                let mut status = lock(&status);
                if status.is_none() {
                    *status = Some(probe());
                }
            });
        if let Err(error) = started {
            tracing::warn!(%error, "the sandbox probe didn't start in the background");
        }
    }

    /// Run commands with `host` from now on.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_host(&self, host: CommandHost) {
        *lock(&self.host) = host;
        *lock(&self.status) = None;
        *lock(&self.proxy) = None;
        *lock(&self.toolchains) = None;
        self.open_toolchains();
        self.start_probe();
    }

    /// Open the toolchain client and keep its manifest fresh, when the
    /// host has toolchains.
    fn open_toolchains(&self) {
        let Some(options) = lock(&self.host).toolchains.clone() else {
            return;
        };
        match ToolchainClient::open(&self.app_data, options) {
            Ok(client) => {
                let fresh = client.clone();
                self.runtime()
                    .spawn(async move { fresh.keep_fresh().await });
                *lock(&self.toolchains) = Some(client);
            }
            Err(error) => tracing::warn!(%error, "the toolchain cache didn't open"),
        }
    }

    fn host(&self) -> CommandHost {
        lock(&self.host).clone()
    }

    /// Whether this computer can sandbox commands, asked once.
    pub(crate) fn status(&self) -> SandboxStatus {
        let mut status = lock(&self.status);
        if let Some(known) = status.as_ref() {
            return known.clone();
        }
        let probe = lock(&self.host).probe.clone();
        let found = probe();
        if let SandboxStatus::Unavailable(why) = &found {
            tracing::info!(%why, "this computer can't sandbox commands, so each one asks first");
        }
        *status = Some(found.clone());
        found
    }

    pub(super) fn runtime(&self) -> &tokio::runtime::Runtime {
        self.runtime.get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("orb-commands")
                .enable_all()
                .build()
                .expect("the commands' runtime starts")
        })
    }

    /// The egress proxy, started on first use, with the package indexes
    /// the toolchain manifest names.
    fn proxy(&self) -> std::io::Result<Arc<EgressProxy>> {
        let mut proxy = lock(&self.proxy);
        let proxy = match proxy.as_ref() {
            Some(proxy) => proxy.clone(),
            None => {
                let options = lock(&self.host).proxy.clone();
                let _inside = self.runtime().enter();
                let started = Arc::new(EgressProxy::new(options)?);
                *proxy = Some(started.clone());
                started
            }
        };
        if let Some(manifest) = self.toolchain_client().and_then(|client| client.manifest()) {
            proxy.set_package_indexes(&manifest.package_indexes);
        }
        Ok(proxy)
    }

    pub(super) fn toolchain_client(&self) -> Option<ToolchainClient> {
        lock(&self.toolchains).clone()
    }

    /// Let toolchains no run used for a month go.
    pub(crate) fn collect_garbage(&self) {
        if let Some(client) = self.toolchain_client()
            && let Err(error) = client.collect_garbage()
        {
            tracing::warn!(%error, "old toolchains stayed");
        }
    }

    /// The run `run`'s commands, opened on its first command.
    pub(super) fn open_run(
        &self,
        run: &str,
        network: &[String],
    ) -> Result<Arc<RunCommands>, String> {
        let mut runs = lock(&self.runs);
        if let Some(open) = runs.get(run) {
            if let Some(proxy) = &open.proxy {
                proxy.set_network(network);
            }
            return Ok(open.clone());
        }
        let folders = RunFolders::create(&self.app_data, run).map_err(|error| error.to_string())?;
        for folder in [".output", ".home/.noura"] {
            std::fs::create_dir_all(folders.scratch().join(folder))
                .map_err(|error| error.to_string())?;
        }
        let certs = write_certificates(&folders);
        let proxy = match self.proxy() {
            Ok(proxy) => Some(proxy.open_run(RunNetwork {
                network: network.to_vec(),
                // The proxy refuses the host at once; the call asks once
                // the command ends.
                ask: Arc::new(|_| {}),
            })),
            Err(error) => {
                tracing::warn!(%error, "the egress proxy didn't start");
                None
            }
        };
        let opened = Arc::new(RunCommands {
            folders,
            certs,
            stage: Mutex::new(None),
            proxy,
            toolchains: self.toolchain_client().map(|client| client.open_run()),
            programs: Mutex::new(Vec::new()),
            sessions: Mutex::new(BTreeMap::new()),
            next_session: AtomicU64::new(1),
            asked_hosts: Mutex::new(Vec::new()),
            tainted_allowed: Mutex::new(HashSet::new()),
        });
        runs.insert(run.to_owned(), opened.clone());
        Ok(opened)
    }

    fn run(&self, run: &str) -> Option<Arc<RunCommands>> {
        lock(&self.runs).get(run).cloned()
    }

    /// End the run `run`'s commands: every process it still runs stops,
    /// and its stage goes unless `keep` says the run only waits.
    fn close_run(&self, run: &str, keep: bool) -> bool {
        let Some(closed) = lock(&self.runs).remove(run) else {
            return false;
        };
        let sessions: Vec<Arc<Session>> = std::mem::take(&mut *lock(&closed.sessions))
            .into_values()
            .collect();
        let had_services = sessions.iter().any(|session| session.service.is_some());
        for session in sessions {
            let _ = session.sandbox.forget(session.process);
            lock(&session.pass).take();
            lock(&session.mcp_bridge).take();
        }
        if !keep
            && let Some(stage) = lock(&closed.stage).take()
            && let Err(error) = stage.0.delete()
        {
            tracing::warn!(%error, "a run's stage stayed");
        }
        had_services
    }
}

/// One run's commands.
pub(super) struct RunCommands {
    pub(super) folders: RunFolders,
    /// The trusted roots for commands on macOS, where the sandbox keeps
    /// them from the system's trust service.
    certs: Option<PathBuf>,
    /// The stage and the scope it was opened for, once a sandboxed or
    /// unsandboxed command needs it.
    stage: Mutex<Option<(Stage, StageScope)>>,
    /// The run's way through the egress proxy, or none when it didn't
    /// start.
    pub(super) proxy: Option<ProxyRun>,
    pub(super) toolchains: Option<RunToolchains>,
    /// The programs the run started, each once.
    programs: Mutex<Vec<String>>,
    sessions: Mutex<BTreeMap<String, Arc<Session>>>,
    next_session: AtomicU64,
    /// The hosts this run asked you about already.
    asked_hosts: Mutex<Vec<String>>,
    /// Hosts allowed after this run took in untrusted content.
    tainted_allowed: Mutex<HashSet<String>>,
}

/// A command still running, which a poll follows.
struct Session {
    id: String,
    sandbox: Arc<dyn Sandbox>,
    process: ProcessId,
    mode: Mode,
    /// The command's proxy pass, dropped once it ends.
    pass: Mutex<Option<ProxyPass>>,
    /// Per-command ephemeral loopback MCP bridge, dropped once the command ends.
    mcp_bridge: Mutex<Option<super::mcp::McpBridge>>,
    /// The sequence number of the last output read.
    seq: Mutex<u64>,
    /// Where its whole output goes.
    log: PathBuf,
    /// The log as the model reads its name.
    log_name: String,
    service: Option<Service>,
    /// Its stage held a file labelled member or download, so its output is
    /// untrusted however little else Noura can see.
    untrusted_stage: bool,
}

impl Session {
    /// Whether it may hold what a server sent, as its use of the network
    /// `network` says, or ran where Noura can't see its network. A command
    /// whose every connection was refused heard from no server.
    fn took_in(&self, network: &NetworkUse) -> bool {
        self.mode == Mode::FullAccess || network.connected() || self.untrusted_stage
    }
}

/// A call's output: the first and last bytes, for the model, and how many
/// came in all.
#[derive(Default)]
struct Cut {
    head: Vec<u8>,
    tail: VecDeque<u8>,
    total: usize,
}

impl Cut {
    fn push(&mut self, bytes: &[u8]) {
        self.total += bytes.len();
        let half = MAX_OUTPUT / 2;
        let room = half.saturating_sub(self.head.len());
        let (head, rest) = bytes.split_at(room.min(bytes.len()));
        self.head.extend_from_slice(head);
        self.tail.extend(rest);
        while self.tail.len() > half {
            self.tail.pop_front();
        }
    }

    /// The output for the model: whole when it fits, otherwise its head
    /// and tail with a line that says how much went to the log.
    fn text(&self, log: &str) -> (String, bool) {
        let tail: Vec<u8> = self.tail.iter().copied().collect();
        if self.total <= MAX_OUTPUT {
            let mut all = self.head.clone();
            all.extend_from_slice(&tail);
            return (String::from_utf8_lossy(&all).into_owned(), false);
        }
        let cut = self.total - self.head.len() - tail.len();
        (
            format!(
                "{}\n[Noura cut {cut} bytes here. The whole output is in {log}.]\n{}",
                lossy_head(&self.head),
                lossy_tail(&tail)
            ),
            true,
        )
    }
}

/// `bytes` as text, without a character the cut split at its end.
fn lossy_head(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(error) if error.error_len().is_none() => {
            String::from_utf8_lossy(&bytes[..error.valid_up_to()]).into_owned()
        }
        Err(_) => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// `bytes` as text, without a character the cut split at its start.
fn lossy_tail(bytes: &[u8]) -> String {
    let start = bytes
        .iter()
        .take(4)
        .position(|byte| (*byte & 0b1100_0000) != 0b1000_0000)
        .unwrap_or(0);
    String::from_utf8_lossy(&bytes[start..]).into_owned()
}

/// How a call follows its command.
enum Follow {
    /// Until it ends, or until the system's clock reads this time.
    Until(jiff::Timestamp),
    /// A background command: for this long, then it keeps running.
    Starting(Duration),
}

/// What a command did during one call.
struct Followed {
    cut: Cut,
    exit: Option<Exit>,
    stopped: bool,
}

/// The tools a command needs from the toolchains, by the programs and
/// scripts it names.
fn wanted_tools(command: &str) -> Vec<Tool> {
    let mut tools = Vec::new();
    let mut want = |tool| {
        if !tools.contains(&tool) {
            tools.push(tool);
        }
    };
    let mut has_node_cmd = false;
    let mut has_js_ext = false;
    let mut has_componentize_qjs = false;
    for word in command.split(|c: char| {
        c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | ')' | '"' | '\'' | '`' | '$')
    }) {
        let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
        let name = name.strip_suffix(".exe").unwrap_or(name);
        let python = matches!(name, "python" | "python3" | "pip" | "pip3")
            || name.starts_with("python3.")
            || name.ends_with(".py");
        if matches!(name, "node" | "npm" | "npx") {
            has_node_cmd = true;
        }
        if [".js", ".mjs", ".cjs"]
            .iter()
            .any(|end| name.ends_with(end))
        {
            has_js_ext = true;
        }
        if name == "componentize-qjs" {
            has_componentize_qjs = true;
        }
        if python {
            want(Tool::Python);
        }
        if matches!(name, "uv" | "uvx") {
            want(Tool::Uv);
        }
    }
    if has_node_cmd || (has_js_ext && !has_componentize_qjs) {
        want(Tool::Node);
    }
    if has_componentize_qjs {
        want(Tool::ComponentizeQjs);
    }
    tools
}

/// The folder whose programs a toolchain puts on the `PATH`.
fn bin_folder(installed: &Installed) -> PathBuf {
    installed
        .executable
        .parent()
        .map_or_else(|| installed.folder.clone(), Path::to_path_buf)
}

/// Write this computer's trusted roots for a run's commands, on macOS:
/// the sandbox keeps commands from the system's trust service, which
/// would fetch addresses outside the proxy, so programs that check
/// certificates read this file instead.
fn write_certificates(folders: &RunFolders) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        use base64::Engine as _;
        let found = rustls_native_certs::load_native_certs();
        if found.certs.is_empty() {
            tracing::warn!("no trusted roots for commands");
            return None;
        }
        let mut pem = String::new();
        for cert in &found.certs {
            let encoded = base64::engine::general_purpose::STANDARD.encode(cert.as_ref());
            pem.push_str("-----BEGIN CERTIFICATE-----\n");
            for line in encoded.as_bytes().chunks(64) {
                pem.push_str(std::str::from_utf8(line).unwrap_or_default());
                pem.push('\n');
            }
            pem.push_str("-----END CERTIFICATE-----\n");
        }
        let path = folders.home().join(".noura").join("certificates.pem");
        match std::fs::write(&path, pem) {
            Ok(()) => Some(path),
            Err(error) => {
                tracing::warn!(%error, "the trusted roots for commands weren't written");
                None
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = folders;
        None
    }
}

/// The program and arguments that run `command` in the shell: `sh -c`,
/// or Windows PowerShell with the modules it doesn't load by itself in
/// the sandbox. `pip` runs as `python -m pip` where the toolchain gives
/// Python.
fn shell(command: &str, python: bool) -> Vec<String> {
    if cfg!(windows) {
        let mut script = String::from(
            "Import-Module Microsoft.PowerShell.Management, Microsoft.PowerShell.Utility\n",
        );
        if python {
            script.push_str(
                "function python3 { python.exe @args }\n\
                 function pip { python.exe -m pip @args }\n\
                 function pip3 { python.exe -m pip @args }\n",
            );
        }
        script.push_str("$global:LASTEXITCODE = 0\n");
        script.push_str(command);
        script.push_str(
            "\nif (-not $?) { if ($LASTEXITCODE) { exit $LASTEXITCODE } else { exit 1 } }\n\
             exit $LASTEXITCODE",
        );
        vec![
            "powershell".to_owned(),
            "-NoProfile".to_owned(),
            "-NonInteractive".to_owned(),
            "-Command".to_owned(),
            script,
        ]
    } else {
        let script = if python {
            format!(
                "pip() {{ python3 -m pip \"$@\"; }}\npip3() {{ python3 -m pip \"$@\"; }}\n{command}"
            )
        } else {
            command.to_owned()
        };
        vec!["/bin/sh".to_owned(), "-c".to_owned(), script]
    }
}

/// A call ID as a file name.
fn file_name(call: &str) -> String {
    let name: String = call
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(100)
        .collect();
    if name.is_empty() {
        "call".to_owned()
    } else {
        name
    }
}

/// The paths an Orb's links reach, for its stage: a linked object's file,
/// or the folder of an object named after its folder, such as a
/// project's, or a folder a link names. A link to a file that doesn't
/// exist yet names that file, so a command may create it.
fn reach_of(engine: &WorkspaceEngine, orb: &Orb, links: &[String]) -> Vec<String> {
    let mut paths = Vec::new();
    for link in links {
        let path = match engine.resolve_link(Some(&orb.relative_path), link) {
            Ok(Some(target)) => {
                let folder = orb::orb_home(&target);
                let named_after = Path::new(&target)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .is_some_and(|stem| folder.rsplit('/').next() == Some(stem));
                if named_after && !folder.is_empty() {
                    folder.to_owned()
                } else {
                    target
                }
            }
            _ => {
                let named = workspace_format::links::property_link(link)
                    .unwrap_or(link)
                    .trim_matches('/')
                    .to_owned();
                let folder_or_file = named.is_empty()
                    || engine.root().join(&named).is_dir()
                    || Path::new(&named).extension().is_some();
                if folder_or_file {
                    named
                } else {
                    format!("{named}.md")
                }
            }
        };
        if !path.is_empty() && !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

/// What a run's stage holds and what its commands may write: the Orb's
/// `reads` and `writes`, the whole workspace for the default Orb, and
/// each skill that's on, read-only.
fn stage_scope(engine: &WorkspaceEngine, orb: Option<&Orb>, skills: &[String]) -> StageScope {
    let hidden = skills
        .iter()
        .map(|name| format!(".agents/skills/{name}"))
        .collect();
    let Some(orb) = orb else {
        return StageScope {
            orb: None,
            reads: Reach::Everything,
            writes: Reach::Everything,
            hidden,
        };
    };
    let reads = if orb.reads.is_empty() {
        Reach::Everything
    } else {
        Reach::Paths(reach_of(engine, orb, &orb.reads))
    };
    let writes = if orb.writes.iter().any(|link| link == EVERYTHING) {
        Reach::Everything
    } else {
        Reach::Paths(reach_of(engine, orb, &orb.writes))
    };
    StageScope {
        orb: Some(orb.relative_path.clone()),
        reads,
        writes,
        hidden,
    }
}

/// A failed call's result.
fn failed(code: &'static str, message: impl Into<String>) -> Settled {
    Settled::Failed {
        code,
        message: message.into(),
    }
}

/// What a command's write-back did, for the model.
fn changes_value(report: &WriteBack, approved: &[String], declined: &[String]) -> Value {
    let written: Vec<Value> = report
        .written
        .iter()
        .map(|written| match written {
            WrittenBack::Created { path, .. } => json!({ "created": path }),
            WrittenBack::Edited { path } => json!({ "edited": path }),
            WrittenBack::Removed { path } => json!({ "removed": path }),
            WrittenBack::Folder { path } => json!({ "folder": path }),
            WrittenBack::Conflict { path, copy } => json!({
                "conflict": path,
                "copy": copy,
                "note": "The person changed this file meanwhile. Theirs stays; yours is in the copy.",
            }),
            WrittenBack::Kept { path } => json!({
                "kept": path,
                "note": "The person changed this file meanwhile, so it stays.",
            }),
        })
        .collect();
    let refused: Vec<Value> = report
        .refused
        .iter()
        .map(|refused| {
            json!({ "path": refused.path, "reason": refused.reason, "message": refused.message })
        })
        .collect();
    let mut value = json!({});
    if !written.is_empty() {
        value["written"] = Value::Array(written);
    }
    if !refused.is_empty() {
        value["refused"] = Value::Array(refused);
    }
    if !approved.is_empty() {
        value["approved"] = json!(approved);
    }
    if !declined.is_empty() {
        value["declined"] = json!(declined);
        value["declined_note"] =
            json!("The person declined these changes. They stay as they were.");
    }
    value
}

impl Ai {
    /// Whether this computer can sandbox commands.
    pub(crate) fn commands_sandboxed(&self) -> bool {
        matches!(self.commands.status(), SandboxStatus::Sandboxed)
    }

    /// Run commands with `host` from now on.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_command_host(&self, host: CommandHost) {
        self.commands.set_host(host);
    }

    /// Run a call to one of the command tools.
    pub(super) fn command_call(&self, run: &str, tool: &str, call: &AiToolCall) -> Settled {
        let Some(workspace) = self.workspace() else {
            return failed(super::tools::TOOL_FAILED, "No workspace is open.");
        };
        let engine = workspace.shared_engine();
        let arguments: Value = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
        let answer = match tool {
            RUN => self.run_command(run, &engine, call, &arguments),
            _ => self.poll_command(run, &engine, call, &arguments),
        };
        match answer {
            Ok(value) => Settled::Answered(value.to_string()),
            Err(settled) => settled,
        }
    }

    /// The run `run`'s Orb, or none for the default Orb's plain chats, and
    /// the skills on in its prompt.
    fn command_context(&self, run: &str, engine: &WorkspaceEngine) -> (Option<Orb>, Vec<String>) {
        let (orb_id, skills) = lock(&self.state).runs.get(run).map_or_else(
            || (None, Vec::new()),
            |known| {
                (
                    known.orb.as_ref().map(|job| job.orb_id.clone()),
                    known
                        .prompt
                        .as_ref()
                        .map(|prompt| {
                            prompt
                                .skills
                                .iter()
                                .map(|skill| skill.name.clone())
                                .collect()
                        })
                        .unwrap_or_default(),
                )
            },
        );
        let orb = orb_id.and_then(|id| super::orbs::read(engine, &id).ok());
        (orb, skills)
    }

    fn run_command(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        arguments: &Value,
    ) -> Result<Value, Settled> {
        let invalid = |message: &str| failed("invalid_arguments", message);
        let command = command_line(arguments)
            .filter(|command| !command.trim().is_empty())
            .ok_or_else(|| invalid("Give the command to run."))?;
        if command.len() > MAX_COMMAND {
            return Err(invalid("The command is longer than 64 KB."));
        }
        let timeout = arguments
            .get("timeout_ms")
            .and_then(Value::as_u64)
            .map(|millis| Duration::from_millis(millis).clamp(Duration::from_secs(1), MAX_TIMEOUT));
        let service = match arguments.get("background") {
            None | Some(Value::Null) => None,
            Some(background) => {
                let name = background
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|name| Service::valid_name(name))
                    .ok_or_else(|| {
                        invalid(
                            "A background command's name holds 1 to 64 letters, digits, spaces, \
                             '-', '_' and '.'.",
                        )
                    })?;
                let restart = background
                    .get("restart")
                    .and_then(Value::as_str)
                    .unwrap_or(&command)
                    .replace(['\r', '\n'], " ");
                Some(Service {
                    name: name.to_owned(),
                    restart,
                })
            }
        };
        let (orb, skills) = self.command_context(run, engine);
        if orb.as_ref().is_some_and(|orb| !orb.code) {
            return Err(failed(
                super::tools::TOOL_NOT_FOUND,
                "This Orb doesn't run commands.",
            ));
        }
        let full_access = orb
            .as_ref()
            .map_or_else(|| self.default_orb_full_access(), |orb| orb.full_access);
        let sandboxed = !full_access && self.commands_sandboxed();
        let network = orb
            .as_ref()
            .map(|orb| orb.network.clone())
            .unwrap_or_default();
        let commands = self
            .commands
            .open_run(run, &network)
            .map_err(|message| failed(super::tools::TOOL_FAILED, message))?;
        let host = self.commands.host();

        // Toolchains, installed on first use.
        let mut notes: Vec<String> = Vec::new();
        let mut path_entries: Vec<PathBuf> = Vec::new();
        let mut python = false;
        if let Some(toolchains) = &commands.toolchains {
            for tool in wanted_tools(&command) {
                match self.commands.runtime().block_on(toolchains.ensure(tool)) {
                    Ok(installed) => {
                        python |= tool == Tool::Python;
                        path_entries.push(bin_folder(&installed));
                    }
                    Err(error) => {
                        tracing::info!(code = error.code(), %error, "a toolchain wasn't available");
                        notes.push(format!(
                            "toolchain_unavailable: {tool} isn't available now, so the command \
                             uses this computer's own, if it has one."
                        ));
                    }
                }
            }
        }

        // The stage, refreshed from the workspace, unless the command runs
        // in the workspace itself.
        let mut policy = Policy::new(commands.folders.clone());
        let mut untrusted_stage = false;
        if !full_access {
            let scope = stage_scope(engine, orb.as_ref(), &skills);
            let mut held = lock(&commands.stage);
            let reopen = held
                .as_ref()
                .is_none_or(|(stage, _)| stage.writable() != scope.writable().as_slice());
            if reopen {
                held.take();
                let stage = Stage::open(&commands.folders, scope.writable())
                    .map_err(|error| failed(super::tools::TOOL_FAILED, error.to_string()))?;
                *held = Some((stage, scope.clone()));
            }
            let Some((stage, kept)) = held.as_mut() else {
                return Err(failed(super::tools::TOOL_FAILED, "The stage didn't open."));
            };
            *kept = scope.clone();
            let sources = engine
                .stage_sources(&scope)
                .map_err(|error| failed(super::tools::TOOL_FAILED, error.message))?;
            let stage_step = engine
                .read_object(run)
                .ok()
                .and_then(|object| workspace_format::orb::read_orb_run(&object).ok())
                .map(|record| record.step)
                .unwrap_or(0);
            if let Some(workspace) = self.workspace() {
                for source in &sources {
                    if let orb_runtime::StageSource::File { relative, .. } = source {
                        let label = match workspace.last_author(relative) {
                            crate::authorship::Author::Member(_) => Some("member".to_owned()),
                            crate::authorship::Author::Unknown => Some("member".to_owned()),
                            crate::authorship::Author::You => workspace
                                .is_download(relative)
                                .then(|| "download".to_owned()),
                        };
                        if let Some(label) = label {
                            untrusted_stage = true;
                            if let Err(error) = self.note_untrusted(
                                run,
                                engine,
                                workspace_format::orb::UntrustedEntry {
                                    step: stage_step,
                                    label,
                                    source: relative.clone(),
                                },
                            ) {
                                tracing::warn!(
                                    code = %error.code,
                                    "a run record missed an untrusted stage file"
                                );
                            }
                        }
                    }
                }
            }
            let synced = stage
                .sync(&sources)
                .map_err(|error| failed(super::tools::TOOL_FAILED, error.to_string()))?;
            for (path, why) in &synced.skipped {
                tracing::debug!(path, why, "a file wasn't staged");
            }
            policy = policy.with_stage(stage.grant());
        }
        if let Some(client) = self.commands.toolchain_client() {
            policy = policy.with_read_and_run(client.cache());
        }
        if let Some(docs_dir) = &self.docs_dir {
            policy = policy.with_docs_dir(docs_dir);
        }
        for entry in &path_entries {
            policy = policy.with_path_entry(entry);
        }
        let mut rust_env: Vec<(String, String)> = Vec::new();
        if let Some(home) = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
        {
            let rustup = std::env::var_os("RUSTUP_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".rustup"));
            let cargo = std::env::var_os("CARGO_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".cargo"));
            let cargo_bin = cargo.join("bin");
            if cargo_bin.is_dir() {
                policy = policy.with_path_entry(cargo_bin);
            }
            if rustup.is_dir() {
                rust_env.push(("RUSTUP_HOME".into(), rustup.to_string_lossy().into_owned()));
                if let Some(toolchain) = wasm_rustup_toolchain(&rustup) {
                    rust_env.push(("RUSTUP_TOOLCHAIN".into(), toolchain));
                }
            }
            let registry = cargo.join("registry");
            if registry.is_dir() {
                let scratch_cargo = commands.folders.scratch().join(".cargo");
                if std::fs::create_dir_all(&scratch_cargo).is_ok() {
                    #[cfg(unix)]
                    {
                        let link = scratch_cargo.join("registry");
                        if !link.exists() {
                            let _ = std::os::unix::fs::symlink(&registry, &link);
                        }
                    }
                    rust_env.push((
                        "CARGO_HOME".into(),
                        scratch_cargo.to_string_lossy().into_owned(),
                    ));
                    rust_env.push(("CARGO_NET_OFFLINE".into(), "true".into()));
                }
            }
        }
        let time = match (&service, timeout) {
            (Some(_), _) => SERVICE_TIMEOUT,
            (None, Some(timeout)) => timeout,
            (None, None) => orb_runtime::DEFAULT_TIME_LIMIT,
        };
        let limits = orb_runtime::Limits {
            time,
            ..policy.limits()
        };
        policy = policy.with_limits(limits);

        let mode = if sandboxed {
            Mode::Sandboxed
        } else {
            Mode::FullAccess
        };
        let pass = if full_access {
            None
        } else {
            commands
                .proxy
                .as_ref()
                .and_then(|proxy| proxy.open_command().ok())
        };
        let mut env: Vec<(String, String)> = vec![
            ("GIT_TERMINAL_PROMPT".into(), "0".into()),
            ("PIP_DISABLE_PIP_VERSION_CHECK".into(), "1".into()),
            ("PYTHONUNBUFFERED".into(), "1".into()),
        ];
        env.extend(rust_env);
        if !full_access {
            // git reads the staged `.git`, which commands can't write.
            env.extend([
                ("GIT_OPTIONAL_LOCKS".into(), "0".into()),
                ("GIT_CONFIG_COUNT".into(), "1".into()),
                ("GIT_CONFIG_KEY_0".into(), "safe.directory".into()),
                ("GIT_CONFIG_VALUE_0".into(), "*".into()),
            ]);
        } else if let Some(workspace) = self.workspace() {
            env.push((
                "NOURA_WORKSPACE".into(),
                workspace
                    .shared_engine()
                    .root()
                    .to_string_lossy()
                    .into_owned(),
            ));
        }
        if let Some(pass) = &pass {
            env.push(("NODE_USE_ENV_PROXY".into(), "1".into()));
            for key in [
                "HTTP_PROXY",
                "HTTPS_PROXY",
                "ALL_PROXY",
                "http_proxy",
                "https_proxy",
            ] {
                env.push((key.into(), pass.proxy_url()));
            }
        }
        if let Some(certs) = &commands.certs
            && sandboxed
        {
            let certs = certs.to_string_lossy().into_owned();
            for key in [
                "SSL_CERT_FILE",
                "CURL_CA_BUNDLE",
                "REQUESTS_CA_BUNDLE",
                "PIP_CERT",
                "NODE_EXTRA_CA_CERTS",
            ] {
                env.push((key.into(), certs.clone()));
            }
            env.push(("PIP_USE_DEPRECATED".into(), "legacy-certs".into()));
        }

        if let Some(orb) = &orb {
            for (key, value) in self.orb_env_values(engine, orb) {
                env.retain(|(existing, _)| existing != &key);
                env.push((key, value));
            }
        }
        // A host name carrying workspace text is refused before DNS even
        // when the Orb's `network` holds it, so it asks every time.
        if let Some(proxy) = &commands.proxy {
            let policy = self.policy(run, engine);
            let private = policy.private.clone();
            let trusted = policy.trusted.clone();
            let untrusted = policy.untrusted_text.clone();
            proxy.set_host_guard(Arc::new(move |host: &str| {
                !crate::approvals::workspace_text_sources(host, &private, &trusted, &untrusted)
                    .0
                    .is_empty()
            }));
        }
        let allowed_mcp = self.mcp.allowed_ids(orb.as_ref());
        let mut mcp_bridge = None;
        if !allowed_mcp.is_empty() {
            match super::mcp::stage_mcp_cli(commands.folders.scratch()) {
                Ok(bin_dir) => {
                    policy = policy.with_path_entry(bin_dir);
                    let run_id = run.to_owned();
                    let orb_approve = orb.clone();
                    let run_taint = run.to_owned();
                    let ai_approve = self.weak_self();
                    let ai_taint = self.weak_self();
                    let approve = Arc::new(move |server: &str, tool: &str, args: &Value| -> bool {
                        let Some(ai) = ai_approve.upgrade() else {
                            return false;
                        };
                        let Ok(engine) = ai.engine() else {
                            return false;
                        };
                        if !ai.should_ask_mcp(&engine, &run_id, orb_approve.as_ref()) {
                            return true;
                        }
                        let fake_call = AiToolCall {
                            id: format!("mcp-{server}-{tool}"),
                            name: format!("mcp:{server}/{tool}"),
                            arguments: args.to_string(),
                        };
                        ai.ask_inside(
                            &engine,
                            &run_id,
                            &fake_call,
                            crate::approvals::Reason::External,
                        )
                    });
                    let on_taint = Arc::new(move |server: &str, tool: &str| {
                        let Some(ai) = ai_taint.upgrade() else {
                            return;
                        };
                        let Ok(engine) = ai.engine() else {
                            return;
                        };
                        let step = engine
                            .read_object(&run_taint)
                            .ok()
                            .and_then(|obj| workspace_format::orb::read_orb_run(&obj).ok())
                            .map(|rec| rec.step)
                            .unwrap_or(0);
                        let _ = ai.note_untrusted(
                            &run_taint,
                            &engine,
                            workspace_format::orb::UntrustedEntry {
                                step,
                                label: "mcp".to_owned(),
                                source: format!("{server}/{tool}"),
                            },
                        );
                    });
                    match super::mcp::McpBridge::start(
                        self.commands.runtime().handle(),
                        self.mcp.clone(),
                        allowed_mcp,
                        approve,
                        on_taint,
                    ) {
                        Ok(bridge) => {
                            let via_proxy = pass.as_ref().is_some_and(|p| {
                                p.set_local_route(super::mcp::BRIDGE_HOST, bridge.address())
                            });
                            env.push(("NOURA_MCP_URL".into(), bridge.url(via_proxy)));
                            mcp_bridge = Some(bridge);
                        }
                        Err(error) => {
                            tracing::warn!(%error, "the MCP loopback bridge didn't start");
                        }
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "the noura-mcp helper script didn't stage");
                }
            }
        }
        let log_file = format!("{}.log", file_name(&call.id));
        let log = commands.folders.scratch().join(".output").join(&log_file);
        let log_name = format!("$NOURA_SCRATCH/.output/{log_file}");
        let sandbox = (host.sandbox)(policy, mode);
        let request = StartRequest {
            argv: shell(&command, python),
            cwd: None,
            env,
            stdin: Stdin::Piped,
            timeout: Some(time),
            proxy: pass.as_ref().map(ProxyPass::address),
        };
        // Read the clock before the process starts: a test that sees its
        // command started then advances the fake clock expects the yield
        // window to count from when the command started, not from whenever
        // this thread next runs.
        let started_at = self.system.now();
        let process = match sandbox.start(request) {
            Ok(process) => process,
            Err(error) => {
                return Err(failed(
                    "command_not_started",
                    format!("The command didn't start: {error}"),
                ));
            }
        };
        let number = commands.next_session.fetch_add(1, Ordering::Relaxed);
        let session = Arc::new(Session {
            id: format!("s{number}"),
            sandbox,
            process,
            mode,
            pass: Mutex::new(pass),
            mcp_bridge: Mutex::new(mcp_bridge),
            seq: Mutex::new(0),
            log,
            log_name,
            service: service.clone(),
            untrusted_stage,
        });
        lock(&commands.sessions).insert(session.id.clone(), session.clone());
        {
            let started: Vec<String> = session
                .sandbox
                .programs()
                .into_iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect();
            let mut programs = lock(&commands.programs);
            for program in started {
                if !programs.contains(&program) {
                    programs.push(program);
                }
            }
        }
        self.note_services(run, engine, &commands);
        if let Some(service) = &service {
            tracing::debug!(name = %service.name, "a run started a service");
        }
        let follow = match &service {
            Some(_) => Follow::Starting(SERVICE_START),
            None => Follow::Until(
                started_at
                    .checked_add(host.yield_after)
                    .unwrap_or(started_at),
            ),
        };
        let followed = self.follow(run, &session, follow);
        let mut result = self.finish_call(run, engine, call, &commands, &session, followed);
        if !notes.is_empty() {
            result["notes"] = json!(notes);
        }
        Ok(result)
    }

    fn poll_command(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        arguments: &Value,
    ) -> Result<Value, Settled> {
        let id = arguments
            .get("session")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let commands = self.commands.run(run);
        let session = commands
            .as_ref()
            .and_then(|commands| lock(&commands.sessions).get(id).cloned());
        let (Some(commands), Some(session)) = (commands, session) else {
            return Err(failed(
                "session_not_found",
                "No command runs under this session. It ended, or the run stopped it.",
            ));
        };
        let mut notes = Vec::new();
        if let Some(input) = arguments.get("input").and_then(Value::as_str) {
            match session.sandbox.write(session.process, input.as_bytes()) {
                Ok(orb_runtime::WriteStatus::Accepted) => {}
                _ => notes.push("The command no longer reads its input."),
            }
        }
        let stop = arguments
            .get("stop")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if stop {
            let _ = session.sandbox.terminate(session.process);
        }
        let wait = arguments
            .get("wait_ms")
            .and_then(Value::as_u64)
            .map_or(YIELD_AFTER, Duration::from_millis)
            .min(MAX_WAIT);
        let wait = if stop { Duration::ZERO } else { wait };
        let until = self
            .system
            .now()
            .checked_add(wait)
            .unwrap_or_else(|_| self.system.now());
        let followed = self.follow(run, &session, Follow::Until(until));
        let mut result = self.finish_call(run, engine, call, &commands, &session, followed);
        if !notes.is_empty() {
            result["notes"] = json!(notes);
        }
        Ok(result)
    }

    /// Read `session`'s output into its log until it ends or `follow`
    /// says to stop reading. Stop ends the command.
    fn follow(&self, run: &str, session: &Session, follow: Follow) -> Followed {
        let mut cut = Cut::default();
        let mut log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&session.log)
            .inspect_err(|error| tracing::warn!(%error, "a command's log didn't open"))
            .ok();
        let started = std::time::Instant::now();
        let mut stopped = false;
        loop {
            let stopping = lock(&self.state)
                .runs
                .get(run)
                .is_none_or(|known| known.stopping);
            if stopping && !stopped {
                stopped = true;
                let _ = session.sandbox.terminate(session.process);
            }
            let after = *lock(&session.seq);
            let read = match session
                .sandbox
                .read(session.process, after, usize::MAX, READ_WAIT)
            {
                Ok(read) => read,
                Err(error) => {
                    tracing::warn!(%error, "a command's output couldn't be read");
                    return Followed {
                        cut,
                        exit: Some(Exit {
                            code: None,
                            signal: None,
                            timed_out: false,
                            terminated: true,
                            sandbox_denied: false,
                        }),
                        stopped,
                    };
                }
            };
            *lock(&session.seq) = read.next_seq;
            for chunk in read.chunks {
                let bytes: Vec<u8> = match chunk.output {
                    Output::Stdout(bytes) | Output::Stderr(bytes) => bytes,
                    Output::Dropped { bytes } => {
                        format!("\n[{bytes} bytes of output were dropped.]\n").into_bytes()
                    }
                };
                if let Some(log) = log.as_mut() {
                    let _ = log.write_all(&bytes);
                }
                cut.push(&bytes);
            }
            if let Some(exit) = read.exit {
                return Followed {
                    cut,
                    exit: Some(exit),
                    stopped,
                };
            }
            let done = match &follow {
                Follow::Until(until) => self.system.now() >= *until,
                Follow::Starting(window) => started.elapsed() >= *window,
            };
            if done && !stopped {
                return Followed {
                    cut,
                    exit: None,
                    stopped,
                };
            }
        }
    }

    /// The result of a call that followed `session`: its output, how it
    /// ended or the session that follows it, and, once it ended, what its
    /// write-back and its network did, after the approvals they needed.
    fn finish_call(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        commands: &RunCommands,
        session: &Session,
        followed: Followed,
    ) -> Value {
        let (output, cut) = followed.cut.text(&session.log_name);
        let mut result = json!({ "output": output });
        if cut {
            result["log"] = json!(session.log_name);
        }
        let network = lock(&session.pass)
            .as_ref()
            .map(ProxyPass::network_use)
            .unwrap_or_default();
        if session.took_in(&network) {
            result["untrusted"] = json!("command");
        }
        if let Some(hosts) = self.ask_for_hosts(run, engine, call, commands, &network) {
            result["network"] = hosts;
        }
        let Some(exit) = followed.exit else {
            result["session"] = json!(session.id);
            result["running"] = json!(true);
            if let Some(service) = &session.service {
                result["service"] = json!(service.name);
            }
            return result;
        };
        lock(&commands.sessions).remove(&session.id);
        let _ = session.sandbox.forget(session.process);
        lock(&session.pass).take();
        lock(&session.mcp_bridge).take();
        if session.service.is_some() {
            self.note_services(run, engine, commands);
        }
        result["exit_code"] = json!(exit.code);
        if let Some(signal) = exit.signal {
            result["signal"] = json!(signal);
        }
        if exit.timed_out {
            result["timed_out"] = json!(true);
        }
        if followed.stopped || exit.terminated {
            result["stopped"] = json!(true);
        }
        if exit.sandbox_denied {
            result["sandbox_denied"] = json!(true);
            result["sandbox_note"] = json!(
                "The sandbox may have refused something. Commands write only the scratch folder \
                 and the parts of $NOURA_WORKSPACE this Orb may change."
            );
        }
        #[cfg(windows)]
        if !exit.success()
            && let Some(reason) = orb_runtime::toolchains::smart_app_control::explain(
                &output,
                orb_runtime::toolchains::smart_app_control::state(),
            )
        {
            result["smart_app_control"] = json!(reason);
        }
        if let Some(changes) = self.write_back_command(run, engine, call, commands) {
            result["changes"] = changes;
        }
        result
    }

    /// Ask about each host the proxy refused that the run's grants don't
    /// cover, once per host and run, and allow each one you allowed for
    /// the rest of the run. Returns what the command reached, for the
    /// model.
    fn ask_for_hosts(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        commands: &RunCommands,
        network: &NetworkUse,
    ) -> Option<Value> {
        if !network.reached_network() {
            return None;
        }
        let mut reached = Vec::new();
        let mut refused = Vec::new();
        let mut allowed = Vec::new();
        let mut declined = Vec::new();
        let policy = self.policy(run, engine);
        let orb = policy.orb.clone();
        let tainted = policy.context.tainted;
        let package_index = |host: &str| {
            let manifest = self
                .commands
                .toolchain_client()
                .and_then(|client| client.manifest())
                .map(|manifest| manifest.package_indexes.clone())
                .unwrap_or_default();
            local_core::egress_proxy::PACKAGE_INDEXES
                .iter()
                .map(|&host| host.to_owned())
                .chain(manifest)
                .any(|entry| host_entry_covers(&entry, host))
        };
        let in_network = |host: &str| {
            orb.as_ref().is_some_and(|orb| {
                orb.network
                    .iter()
                    .any(|entry| host_entry_covers(entry, host))
            })
        };
        // Ask about `host` for `reason` unless this call already asked or a
        // fresh approval of yours covers it; returns whether it may reach.
        let allow = |host: &str, reason: Reason, asked: &mut Vec<String>| -> Option<bool> {
            if asked.iter().any(|known| known == host) {
                return None;
            }
            asked.push(host.to_owned());
            let allowed_now = match approvals::decide(
                &approvals::Facts {
                    effect: Some(approvals::Effect::Change),
                    touches: vec![approvals::Touch::Host(host.to_owned())],
                },
                policy.context,
                policy.mode,
            ) {
                Decision::Runs => true,
                Decision::Asks(_) => self.ask_inside(engine, run, call, reason),
            };
            Some(allowed_now)
        };
        for attempt in &network.attempts {
            // A stretch that only appears in an untrusted result doesn't
            // make a host name carry workspace text.
            let carries = policy.match_text(&attempt.host, true).is_some();
            let in_net = in_network(&attempt.host);
            let pkg = package_index(&attempt.host);
            if carries {
                // A host name that carries workspace text always asks.
                let already = lock(&commands.tainted_allowed).contains(&attempt.host);
                if already && attempt.refused.is_none() {
                    reached.push(attempt.host.clone());
                    continue;
                }
                let mut asked = lock(&commands.asked_hosts);
                let reason = Reason::TaintedHost {
                    host: attempt.host.clone(),
                    carries: true,
                };
                if let Some(allowed_now) = allow(&attempt.host, reason, &mut asked) {
                    if allowed_now {
                        if let Some(proxy) = &commands.proxy {
                            proxy.allow(&attempt.host);
                        }
                        lock(&commands.tainted_allowed).insert(attempt.host.clone());
                        allowed.push(attempt.host.clone());
                    } else {
                        declined.push(attempt.host.clone());
                    }
                    drop(asked);
                    if attempt.refused.is_none() {
                        // The proxy let it through before the ask; it
                        // reached only what it already sent.
                        reached.push(attempt.host.clone());
                    }
                } else {
                    drop(asked);
                    if let Some(other) = attempt.refused
                        && other != Refusal::NotGranted
                    {
                        refused.push(json!({
                            "host": attempt.host,
                            "reason": other.reason(&attempt.host),
                        }));
                    } else if attempt.refused.is_some() {
                        refused.push(json!({
                            "host": attempt.host,
                            "reason": Refusal::NotGranted.reason(&attempt.host),
                        }));
                    }
                }
                continue;
            }
            match attempt.refused {
                None => {
                    let needs_ask = tainted && !in_net && !pkg;
                    if needs_ask && !lock(&commands.tainted_allowed).contains(&attempt.host) {
                        let mut asked = lock(&commands.asked_hosts);
                        let reason = Reason::TaintedHost {
                            host: attempt.host.clone(),
                            carries: false,
                        };
                        if let Some(allowed_now) = allow(&attempt.host, reason, &mut asked) {
                            if allowed_now {
                                if let Some(proxy) = &commands.proxy {
                                    proxy.allow(&attempt.host);
                                }
                                lock(&commands.tainted_allowed).insert(attempt.host.clone());
                                allowed.push(attempt.host.clone());
                            } else {
                                declined.push(attempt.host.clone());
                            }
                            drop(asked);
                            reached.push(attempt.host.clone());
                        }
                    } else {
                        reached.push(attempt.host.clone());
                    }
                }
                Some(other) if other != Refusal::NotGranted => {
                    refused.push(json!({
                        "host": attempt.host,
                        "reason": other.reason(&attempt.host),
                    }));
                }
                Some(_) => {
                    // The proxy refused it: a new host before untrusted
                    // content, a host that asks again after it, or a host
                    // in the Orb's `network` or a package index that a
                    // tainted run asks about again.
                    if tainted && (in_net || pkg) {
                        // Hosts in `network` and the package indexes don't
                        // ask after untrusted content. The proxy granted
                        // them unless the host name guard refused, and that
                        // carries workspace text, handled above.
                        refused.push(json!({
                            "host": attempt.host,
                            "reason": Refusal::NotGranted.reason(&attempt.host),
                        }));
                        continue;
                    }
                    let reason = if tainted {
                        Reason::TaintedHost {
                            host: attempt.host.clone(),
                            carries: false,
                        }
                    } else {
                        Reason::NewHost(attempt.host.clone())
                    };
                    let mut asked = lock(&commands.asked_hosts);
                    if let Some(allowed_now) = allow(&attempt.host, reason, &mut asked) {
                        if allowed_now {
                            if let Some(proxy) = &commands.proxy {
                                proxy.allow(&attempt.host);
                            }
                            lock(&commands.tainted_allowed).insert(attempt.host.clone());
                            allowed.push(attempt.host.clone());
                        } else {
                            declined.push(attempt.host.clone());
                        }
                    } else {
                        drop(asked);
                        refused.push(json!({
                            "host": attempt.host,
                            "reason": Refusal::NotGranted.reason(&attempt.host),
                        }));
                    }
                }
            }
        }
        let mut value = json!({});
        if !reached.is_empty() {
            value["reached"] = json!(reached);
        }
        if !refused.is_empty() {
            value["refused"] = Value::Array(refused);
        }
        if !allowed.is_empty() {
            value["allowed"] = json!(allowed);
            value["allowed_note"] = json!(
                "The person allowed these hosts for this run. Run the command again to reach them."
            );
        }
        if !declined.is_empty() {
            value["declined"] = json!(declined);
            value["declined_note"] = json!("The person declined these hosts.");
        }
        Some(value)
    }

    /// Bring what the run's commands changed in its stage into the
    /// workspace, asking about each change the write-back held, on this
    /// thread, which holds the call's run scope.
    fn write_back_command(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        commands: &RunCommands,
    ) -> Option<Value> {
        let mut held = lock(&commands.stage);
        let (stage, scope) = held.as_mut()?;
        let mut report = match engine.write_back(stage, scope) {
            Ok(report) => report,
            Err(error) => {
                tracing::warn!(code = %error.code, "a command's changes weren't written back");
                return Some(json!({
                    "error": {
                        "code": error.code,
                        "message": "The command's changes didn't reach the workspace yet. Noura tries again after the next command.",
                    }
                }));
            }
        };
        let mut approved = Vec::new();
        let mut declined = Vec::new();
        for change in std::mem::take(&mut report.held) {
            let facts = approvals::held_change_facts(&change);
            let policy = self.policy(run, engine);
            let allow = match approvals::decide(&facts, policy.context, policy.mode) {
                Decision::Runs => true,
                Decision::Asks(reason) => self.ask_inside(engine, run, call, reason),
            };
            if allow {
                match engine.apply_held(stage, scope, &change.path) {
                    Ok(applied) => {
                        report.written.extend(applied.written);
                        report.refused.extend(applied.refused);
                        approved.push(change.path);
                    }
                    Err(error) => {
                        tracing::warn!(code = %error.code, "an approved change didn't land");
                        declined.push(change.path);
                    }
                }
            } else {
                if let Err(error) = engine.drop_held(stage, &change.path) {
                    tracing::warn!(code = %error.code, "a declined change stayed in the stage");
                }
                declined.push(change.path);
            }
        }
        let value = changes_value(&report, &approved, &declined);
        (value.as_object().is_some_and(|object| !object.is_empty())).then_some(value)
    }

    /// Write the services the run keeps running, the programs it started,
    /// its rebuildable folders and the toolchains it used to its record.
    fn note_services(&self, run: &str, engine: &WorkspaceEngine, commands: &RunCommands) {
        let Some(hint) = self.record_path(run) else {
            return;
        };
        let services: Vec<Value> = lock(&commands.sessions)
            .values()
            .filter_map(|session| session.service.as_ref())
            .map(|service| Value::String(service.entry()))
            .collect();
        let programs: Vec<Value> = lock(&commands.programs)
            .iter()
            .cloned()
            .map(Value::String)
            .collect();
        let rebuildable: Vec<Value> =
            orb_runtime::archive::detect_rebuildable(commands.folders.scratch(), &[])
                .into_iter()
                .map(|folder| {
                    workspace_format::orb::RunRebuildable {
                        path: folder.path,
                        lockfile: folder.lockfile,
                        command: folder.command,
                    }
                    .value()
                })
                .collect();
        let (manifest_version, toolchains) = match &commands.toolchains {
            Some(toolchains) => {
                let used = toolchains.used();
                let entries: Vec<Value> = used
                    .tools
                    .iter()
                    .map(|(tool, chain)| {
                        Value::String(
                            workspace_format::orb::Toolchain {
                                tool: tool.name().to_ascii_lowercase(),
                                version: chain.version.clone(),
                                id: chain.id.clone(),
                            }
                            .entry(),
                        )
                    })
                    .collect();
                (
                    used.manifest_version.map_or(Value::Null, Value::from),
                    entries,
                )
            }
            None => (Value::Null, Vec::new()),
        };
        match super::orbs::update_record(
            engine,
            run,
            hint.as_deref(),
            &[
                ("services", Value::Array(services)),
                ("programs", Value::Array(programs)),
                ("rebuildable", Value::Array(rebuildable)),
                ("manifest_version", manifest_version),
                ("toolchains", Value::Array(toolchains)),
            ],
        ) {
            Ok(path) => self.record_moved(run, path),
            Err(error) => tracing::warn!(code = %error.code, "a run's environment wasn't recorded"),
        }
    }

    /// Whether a command of the run `run` whose end the model hasn't read
    /// took in untrusted content. It may have put some in the run's folder.
    pub(crate) fn took_in_unread(&self, run: &str) -> bool {
        self.commands.run(run).is_some_and(|commands| {
            lock(&commands.sessions).values().any(|session| {
                let network = lock(&session.pass)
                    .as_ref()
                    .map(ProxyPass::network_use)
                    .unwrap_or_default();
                session.took_in(&network)
            })
        })
    }

    /// After the run `run` took in untrusted content, clear its command
    /// proxy's earlier approvals and asks so each host asks again.
    pub(crate) fn taint_run_commands(&self, run: &str) {
        if let Some(commands) = self.commands.run(run) {
            lock(&commands.asked_hosts).clear();
            lock(&commands.tainted_allowed).clear();
            if let Some(proxy) = &commands.proxy {
                proxy.taint();
            }
        }
    }

    /// The run `run` ended, or waits for you when `waiting`: its commands
    /// stop, and its stage goes once it ended.
    pub(crate) fn end_commands(&self, run: &str, waiting: bool) {
        if !self.commands.close_run(run, waiting) {
            return;
        }
        if let Ok(engine) = self.engine() {
            let hint = self.record_path(run);
            if let Err(error) = super::orbs::update_record(
                &engine,
                run,
                hint.flatten().as_deref(),
                &[("services", Value::Array(Vec::new()))],
            ) {
                tracing::warn!(code = %error.code, "a run's services stayed in its record");
            }
        }
    }

    /// At launch: finish the write-backs a quit cut short, and let the
    /// stages of runs that ended go. A change the write-back holds stays
    /// in the stage for the run, which asks again when it goes on.
    pub(crate) fn tend_commands(&self, engine: &Arc<WorkspaceEngine>, records: &[orb::OrbRun]) {
        let app_data = &self.commands.app_data;
        for run in Stage::interrupted(app_data) {
            let Some(record) = records.iter().find(|record| record.id == run) else {
                continue;
            };
            let Ok(folders) = RunFolders::create(app_data, &run) else {
                continue;
            };
            let orb = (record.orb_id != orb::DEFAULT_ORB_ID)
                .then(|| super::orbs::read(engine, &record.orb_id).ok())
                .flatten();
            let scope = stage_scope(engine, orb.as_ref(), &[]);
            let Ok(mut stage) = Stage::open(&folders, scope.writable()) else {
                continue;
            };
            // The write-back's changes join the run's activity log under a
            // key of their own.
            let key = format!("{run}-write-back");
            let opened = engine.open_run_scope(&run, &key, Some(&record.relative_path));
            match opened.map(|_scope| engine.write_back(&mut stage, &scope)) {
                Ok(Ok(report)) => tracing::info!(
                    written = report.written.len(),
                    held = report.held.len(),
                    "finished a write-back a quit cut short"
                ),
                Ok(Err(error)) | Err(error) => {
                    tracing::warn!(code = %error.code, "a write-back a quit cut short didn't finish");
                }
            }
        }
        let runs_folder = app_data.join("runs");
        let Ok(entries) = std::fs::read_dir(&runs_folder) else {
            return;
        };
        for entry in entries.flatten() {
            let Some(run) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let live = records.iter().any(|record| {
                record.id == run
                    && matches!(
                        record.status,
                        orb::RunStatus::Queued | orb::RunStatus::Running | orb::RunStatus::Waiting
                    )
            });
            let ours = records.iter().any(|record| record.id == run);
            if live || !ours || !entry.path().join(orb_runtime::stage::STAGE_FOLDER).exists() {
                continue;
            }
            if let Ok(folders) = RunFolders::create(app_data, &run)
                && let Ok(stage) = Stage::open(&folders, Vec::new())
                && let Err(error) = stage.delete()
            {
                tracing::warn!(%error, "an ended run's stage stayed");
            }
        }
        self.commands.collect_garbage();
    }
}

/// Whether a `network` entry covers `host`, by the Orb format's host rule.
fn host_entry_covers(entry: &str, host: &str) -> bool {
    workspace_format::orb::host_covers(entry, host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_output_keeps_its_head_and_tail() {
        let mut cut = Cut::default();
        let line = "0123456789abcdef\n".repeat(64);
        for _ in 0..40 {
            cut.push(line.as_bytes());
        }
        let (text, was_cut) = cut.text("$NOURA_SCRATCH/.output/c.log");
        assert!(was_cut);
        assert!(text.len() <= MAX_OUTPUT + 200, "{}", text.len());
        assert!(text.starts_with("0123456789abcdef\n"));
        assert!(text.contains("The whole output is in $NOURA_SCRATCH/.output/c.log"));
        let mut short = Cut::default();
        short.push(b"done\n");
        assert_eq!(short.text("log"), ("done\n".to_owned(), false));
    }

    #[test]
    fn a_cut_never_splits_a_character() {
        let mut cut = Cut::default();
        cut.push("é".repeat(MAX_OUTPUT).as_bytes());
        let (text, _) = cut.text("log");
        assert!(!text.contains('\u{fffd}'), "{text}");
    }

    #[test]
    fn commands_name_the_toolchains_they_need() {
        assert_eq!(wanted_tools("python3 -c 'print(1)'"), [Tool::Python]);
        assert_eq!(
            wanted_tools("cd app && npm install && node server.js"),
            [Tool::Node]
        );
        assert_eq!(
            wanted_tools("$NOURA_WORKSPACE/.agents/skills/forms/scripts/fill.py"),
            [Tool::Python]
        );
        assert_eq!(
            wanted_tools("pip install requests; uv --version"),
            [Tool::Python, Tool::Uv]
        );
        assert_eq!(
            wanted_tools(
                "componentize-qjs --wit plugin.wit --world plugin --js src/entry.js --sync --stub-wasi --opt-size -o dist/plugin.wasm"
            ),
            [Tool::ComponentizeQjs]
        );
        assert_eq!(
            wanted_tools("node build.js && componentize-qjs --wit plugin.wit --js out.js"),
            [Tool::Node, Tool::ComponentizeQjs]
        );
        assert!(wanted_tools("git status && ls -la").is_empty());
    }
}
