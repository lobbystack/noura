//! The egress proxy (ADR 0011, ticket 21). A fake resolver gives made-up
//! public addresses, and a fake dialer routes them to servers on this
//! computer, so no test reaches the real network except the ignored live
//! one.
//!
//! Commands run in this computer's sandbox with their own pass's port as
//! their proxy. Where `probe()` finds no sandbox, as on Windows Server,
//! `curl` runs directly with the same proxy URL, after checking that CI
//! expected no sandbox there.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use local_core::egress_proxy::{
    AskForHost, Dialer, EgressProxy, HostAsk, NetFuture, ProxyLimits, ProxyOptions, ProxyPass,
    ProxyRun, Refusal, Resolver, RunNetwork,
};
use orb_runtime::{Policy, RunFolders, Sandbox, SandboxStatus, StartRequest};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

// ---- A fake network --------------------------------------------------

/// Names resolve to the addresses listed, and each public address routes
/// to a server on this computer.
#[derive(Default)]
struct FakeNet {
    names: Mutex<HashMap<String, Vec<IpAddr>>>,
    routes: Mutex<HashMap<IpAddr, SocketAddr>>,
    lookups: Mutex<Vec<String>>,
    dials: Mutex<Vec<SocketAddr>>,
}

impl FakeNet {
    fn name(&self, name: &str, addresses: &[&str]) {
        self.names.lock().unwrap().insert(
            name.to_owned(),
            addresses.iter().map(|a| a.parse().unwrap()).collect(),
        );
    }

    fn route(&self, address: &str, to: SocketAddr) {
        self.routes
            .lock()
            .unwrap()
            .insert(address.parse().unwrap(), to);
    }

    fn looked_up(&self, name: &str) -> bool {
        self.lookups.lock().unwrap().iter().any(|n| n == name)
    }

    fn dialed(&self) -> Vec<SocketAddr> {
        self.dials.lock().unwrap().clone()
    }
}

impl Resolver for FakeNet {
    fn resolve<'a>(&'a self, host: &'a str, _port: u16) -> NetFuture<'a, Vec<IpAddr>> {
        self.lookups.lock().unwrap().push(host.to_owned());
        let answer = self.names.lock().unwrap().get(host).cloned();
        Box::pin(async move {
            answer.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such name"))
        })
    }
}

impl Dialer for FakeNet {
    fn connect(&self, address: SocketAddr) -> NetFuture<'_, TcpStream> {
        self.dials.lock().unwrap().push(address);
        let route = self.routes.lock().unwrap().get(&address.ip()).copied();
        Box::pin(async move {
            match route {
                Some(local) => TcpStream::connect(local).await,
                None => Err(io::Error::new(io::ErrorKind::ConnectionRefused, "no route")),
            }
        })
    }
}

/// A made-up public address that the fake dialer routes to `origin`.
const PUBLIC: &str = "151.101.1.1";
const PUBLIC_2: &str = "151.101.2.2";

// ---- A fake web server -------------------------------------------------

type Handler = Arc<dyn Fn(&str, &str) -> Reply + Send + Sync>;

struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Reply {
    fn text(body: impl Into<String>) -> Self {
        Self {
            status: 200,
            headers: vec![("Content-Type".into(), "text/plain".into())],
            body: body.into().into_bytes(),
        }
    }

    fn redirect(to: &str) -> Self {
        Self {
            status: 302,
            headers: vec![("Location".into(), to.into())],
            body: Vec::new(),
        }
    }
}

/// Answers each request with `handler(host, path)`, one per connection.
async fn origin(handler: Handler) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            let handler = Arc::clone(&handler);
            tokio::spawn(async move {
                let Some((host, path)) = read_request(&mut stream).await else {
                    return;
                };
                let reply = handler(&host, &path);
                let mut out = format!(
                    "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                    reply.status,
                    reply.body.len()
                );
                for (name, value) in &reply.headers {
                    out.push_str(&format!("{name}: {value}\r\n"));
                }
                out.push_str("\r\n");
                let _ = stream.write_all(out.as_bytes()).await;
                let _ = stream.write_all(&reply.body).await;
                let _ = stream.shutdown().await;
            });
        }
    });
    address
}

/// The request's `Host` without its port, and its path.
async fn read_request(stream: &mut TcpStream) -> Option<(String, String)> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    while !buffer.windows(4).any(|w| w == b"\r\n\r\n") {
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    let text = String::from_utf8_lossy(&buffer).into_owned();
    let path = text.split_whitespace().nth(1)?.to_owned();
    let host = text
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("host").then(|| value.trim())
        })?
        .split(':')
        .next()?
        .to_owned();
    Some((host, path))
}

fn hello() -> Handler {
    Arc::new(|host, _| Reply::text(format!("hello from {host}")))
}

// ---- The proxy -----------------------------------------------------------

struct Harness {
    net: Arc<FakeNet>,
    proxy: EgressProxy,
}

async fn harness(limits: ProxyLimits) -> Harness {
    let net = Arc::new(FakeNet::default());
    let proxy = EgressProxy::new(ProxyOptions {
        limits,
        resolver: net.clone(),
        dialer: net.clone(),
        ..ProxyOptions::default()
    })
    .unwrap();
    Harness { net, proxy }
}

/// The hosts a run asked about, in order.
#[derive(Clone, Default)]
struct Asks(Arc<Mutex<Vec<HostAsk>>>);

impl Asks {
    fn callback(&self) -> AskForHost {
        let asks = Arc::clone(&self.0);
        Arc::new(move |ask| asks.lock().unwrap().push(ask))
    }

    fn hosts(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(|ask| ask.host.clone())
            .collect()
    }
}

fn open_run(proxy: &EgressProxy, network: &[&str], asks: &Asks) -> ProxyRun {
    proxy.open_run(RunNetwork {
        network: network.iter().map(|&host| host.to_owned()).collect(),
        ask: asks.callback(),
    })
}

// ---- Raw requests through the proxy ------------------------------------

/// Sends one raw request head to the proxy at `proxy` and returns the
/// status code, the head and the open stream.
async fn raw(proxy: SocketAddr, request_line: &str, host: &str) -> (u16, String, TcpStream) {
    let mut stream = TcpStream::connect(proxy).await.unwrap();
    let head = format!("{request_line}\r\nHost: {host}\r\n\r\n");
    stream.write_all(head.as_bytes()).await.unwrap();
    let (status, text) = read_response_head(&mut stream).await;
    (status, text, stream)
}

async fn read_response_head(stream: &mut TcpStream) -> (u16, String) {
    let mut buffer = Vec::new();
    let mut byte = [0u8; 1];
    while !buffer.ends_with(b"\r\n\r\n") {
        let read = tokio::time::timeout(Duration::from_secs(20), stream.read(&mut byte))
            .await
            .expect("the proxy answers")
            .unwrap();
        assert!(read > 0, "the proxy closed before answering");
        buffer.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&buffer).into_owned();
    let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, text)
}

/// A plain `GET` through `pass`: the status line, and the body when it
/// succeeded.
async fn get(pass: &ProxyPass, url: &str) -> (u16, String) {
    let host = url.split('/').nth(2).unwrap();
    let (status, head, mut stream) =
        raw(pass.address(), &format!("GET {url} HTTP/1.1"), host).await;
    let mut body = String::new();
    let _ = tokio::time::timeout(Duration::from_secs(20), stream.read_to_string(&mut body)).await;
    (status, format!("{head}{body}"))
}

/// A `CONNECT` through `pass`.
async fn connect(pass: &ProxyPass, authority: &str) -> (u16, TcpStream) {
    let (status, _, stream) = raw(
        pass.address(),
        &format!("CONNECT {authority} HTTP/1.1"),
        authority,
    )
    .await;
    (status, stream)
}

/// Waits for `condition`, polling, up to 10 seconds.
async fn eventually(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(Instant::now() < deadline, "the condition never held");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

// ---- Commands in the sandbox -------------------------------------------

/// This computer's sandbox answer, once per process.
fn status() -> &'static SandboxStatus {
    static STATUS: OnceLock<SandboxStatus> = OnceLock::new();
    STATUS.get_or_init(orb_runtime::probe)
}

/// Whether commands run sandboxed here. Panics when CI expected otherwise,
/// so a runner never passes by skipping the sandbox.
fn sandboxed() -> bool {
    let expected = std::env::var("NOURA_SANDBOX_EXPECTED").ok();
    match (status(), expected.as_deref()) {
        (SandboxStatus::Sandboxed, Some("unavailable")) => {
            panic!("CI expected no sandbox on this runner, but probe() found one")
        }
        (SandboxStatus::Sandboxed, _) => true,
        (SandboxStatus::Unavailable(why), Some("sandboxed")) => {
            panic!("CI expected a sandbox on this runner: {why}")
        }
        (SandboxStatus::Unavailable(why), _) => {
            eprintln!("no sandbox here, so commands run directly: {why}");
            false
        }
    }
}

#[derive(Debug)]
struct Ran {
    success: bool,
    stdout: String,
    stderr: String,
}

/// A run's folders in a temporary app data folder.
struct RunPlace {
    _dir: tempfile::TempDir,
    folders: RunFolders,
}

fn run_place() -> RunPlace {
    let dir = tempfile::tempdir().unwrap();
    let path = real(dir.path());
    let folders = RunFolders::create(&path, "run-1").unwrap();
    RunPlace { _dir: dir, folders }
}

fn real(path: &std::path::Path) -> PathBuf {
    let real = std::fs::canonicalize(path).unwrap();
    let text = real.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => real,
    }
}

/// Runs `argv` in the sandbox with `pass`'s port as its proxy, or,
/// without a sandbox, `curl` directly with `-x` and the same proxy URL.
async fn command(pass: &ProxyPass, argv: Vec<String>) -> Ran {
    let proxy = pass.address();
    tokio::task::spawn_blocking(move || {
        if sandboxed() {
            let place = run_place();
            let sandbox = orb_runtime::sandboxed(Policy::new(place.folders.clone()));
            in_sandbox(&sandbox, argv, Some(proxy))
        } else {
            assert_eq!(argv[0], "curl", "without a sandbox only curl runs");
            let output = std::process::Command::new("curl")
                .arg("-x")
                .arg(format!("http://{proxy}"))
                .args(&argv[1..])
                .env_remove("NO_PROXY")
                .env_remove("no_proxy")
                .output()
                .unwrap();
            Ran {
                success: output.status.success(),
                stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            }
        }
    })
    .await
    .unwrap()
}

fn in_sandbox(sandbox: &dyn Sandbox, argv: Vec<String>, proxy: Option<SocketAddr>) -> Ran {
    let id = sandbox
        .start(StartRequest {
            argv,
            proxy,
            ..StartRequest::default()
        })
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(180);
    let mut after = 0;
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    loop {
        assert!(Instant::now() < deadline, "the command didn't end");
        let response = sandbox
            .read(id, after, usize::MAX, Duration::from_millis(200))
            .unwrap();
        after = response.next_seq;
        for chunk in response.chunks {
            match chunk.output {
                orb_runtime::Output::Stdout(bytes) => stdout.extend(bytes),
                orb_runtime::Output::Stderr(bytes) => stderr.extend(bytes),
                orb_runtime::Output::Dropped { .. } => {}
            }
        }
        if let Some(exit) = response.exit {
            return Ran {
                success: exit.success(),
                stdout: String::from_utf8_lossy(&stdout).into_owned(),
                stderr: String::from_utf8_lossy(&stderr).into_owned(),
            };
        }
    }
}

fn curl(args: &[&str]) -> Vec<String> {
    let mut argv = vec!["curl", "-sS", "--max-time", "30"];
    argv.extend_from_slice(args);
    argv.into_iter().map(String::from).collect()
}

// ---- The tests -----------------------------------------------------------

/// A host in `network`, or under a `*.` entry, connects through a tunnel
/// and as a plain request.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn command_mode_allows_granted_hosts() {
    let h = harness(ProxyLimits::default()).await;
    let server = origin(hello()).await;
    h.net.name("granted.example", &[PUBLIC]);
    h.net.name("api.wild.example", &[PUBLIC]);
    h.net.route(PUBLIC, server);
    let asks = Asks::default();
    let run = open_run(&h.proxy, &["granted.example", "*.wild.example"], &asks);

    for target in [
        vec!["http://granted.example/"],
        vec!["--proxytunnel", "http://granted.example/"],
        vec!["--proxytunnel", "http://api.wild.example/"],
    ] {
        let pass = run.open_command().unwrap();
        let ran = command(&pass, curl(&target)).await;
        let host = target.last().unwrap().split('/').nth(2).unwrap();
        assert!(ran.success, "{target:?}: {ran:?}");
        assert_eq!(ran.stdout.trim(), format!("hello from {host}"));
    }
    assert!(asks.hosts().is_empty());
}

/// A host the run hasn't allowed fails at once with the proxy's reason,
/// without a name lookup, and the run asks about it once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unknown_hosts_ask() {
    let h = harness(ProxyLimits::default()).await;
    let server = origin(hello()).await;
    h.net.name("other.example", &[PUBLIC]);
    h.net.route(PUBLIC, server);
    let asks = Asks::default();
    let run = open_run(&h.proxy, &["granted.example"], &asks);

    // A plain request shows the reason as its body.
    let pass = run.open_command().unwrap();
    let ran = command(&pass, curl(&["--fail-with-body", "http://other.example/"])).await;
    assert!(!ran.success, "{ran:?}");
    assert!(
        ran.stdout
            .contains("Noura blocked other.example: this Orb may not reach it yet"),
        "{ran:?}"
    );
    // A tunnel fails with the proxy's 403.
    let ran = command(&pass, curl(&["--proxytunnel", "http://other.example/"])).await;
    assert!(!ran.success, "{ran:?}");
    assert!(ran.stderr.contains("403"), "{ran:?}");
    let refusals: Vec<_> = pass.network_use().refusals().cloned().collect();
    assert!(
        refusals
            .iter()
            .all(|attempt| attempt.refused == Some(Refusal::NotGranted))
    );

    // The same host from another command of the run doesn't ask again; a
    // new host does.
    let second = run.open_command().unwrap();
    let (status, _) = get(&second, "http://other.example/").await;
    assert_eq!(status, 403);
    let (status, _) = get(&second, "http://third.example/").await;
    assert_eq!(status, 403);
    assert_eq!(asks.hosts(), ["other.example", "third.example"]);
    assert_eq!(asks.0.lock().unwrap()[0].port, 80);
    assert!(!h.net.looked_up("other.example"));
    assert!(!h.net.looked_up("third.example"));

    // Once you allow it, the command works when run again.
    run.allow("other.example");
    let ran = command(&pass, curl(&["http://other.example/"])).await;
    assert!(ran.success, "{ran:?}");
    assert_eq!(ran.stdout.trim(), "hello from other.example");
}

/// PyPI and npm pass with an empty `network` field, against a stand-in for
/// each index. `pip download` and `npm view` run where they're installed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn package_indexes_pass() {
    let h = harness(ProxyLimits::default()).await;
    let wheel = Arc::new(tiny_wheel());
    let served = Arc::clone(&wheel);
    let server = origin(Arc::new(move |host, path| {
        index_stand_in(host, path, &served)
    }))
    .await;
    for name in ["pypi.org", "files.pythonhosted.org", "registry.npmjs.org"] {
        h.net.name(name, &[PUBLIC]);
    }
    h.net.route(PUBLIC, server);
    let asks = Asks::default();
    let run = open_run(&h.proxy, &[], &asks);

    for url in [
        "http://pypi.org/simple/",
        "http://files.pythonhosted.org/",
        "http://registry.npmjs.org/",
    ] {
        let pass = run.open_command().unwrap();
        let ran = command(&pass, curl(&["--proxytunnel", url])).await;
        assert!(ran.success, "{url}: {ran:?}");
    }

    if sandboxed() && cfg!(unix) {
        if let Some(wheel) = wheel.as_ref() {
            let pass = run.open_command().unwrap();
            let ran = command(
                &pass,
                vec![
                    "python3".into(),
                    "-m".into(),
                    "pip".into(),
                    "download".into(),
                    "--disable-pip-version-check".into(),
                    "--no-deps".into(),
                    "--no-cache-dir".into(),
                    "--index-url".into(),
                    "http://pypi.org/simple/".into(),
                    "--trusted-host".into(),
                    "pypi.org".into(),
                    "--trusted-host".into(),
                    "files.pythonhosted.org".into(),
                    "-d".into(),
                    "downloads".into(),
                    "nouratiny".into(),
                ],
            )
            .await;
            assert!(ran.success, "pip download: {ran:?}");
            assert!(
                ran.stdout.contains("Saved") || ran.stdout.contains(&wheel.name),
                "{ran:?}"
            );
        } else {
            eprintln!("skipped pip download: no python3 with pip here");
        }
        if which("npm") {
            let pass = run.open_command().unwrap();
            let ran = command(
                &pass,
                vec![
                    "npm".into(),
                    "view".into(),
                    "nouratiny".into(),
                    "version".into(),
                    "--registry".into(),
                    "http://registry.npmjs.org/".into(),
                ],
            )
            .await;
            assert!(ran.success, "npm view: {ran:?}");
            assert_eq!(ran.stdout.trim(), "1.0.0", "{ran:?}");
        } else {
            eprintln!("skipped npm view: no npm here");
        }
    }
    // A tool may try other hosts on its own, such as a version check;
    // those ask as any host does. None of the indexes may.
    let asked = asks.hosts();
    eprintln!("hosts the tools asked about: {asked:?}");
    for index in ["pypi.org", "files.pythonhosted.org", "registry.npmjs.org"] {
        assert!(!asked.iter().any(|host| host == index), "{asked:?}");
    }
}

struct Wheel {
    name: String,
    bytes: Vec<u8>,
}

/// A wheel for a package named `nouratiny`, which this computer's Python
/// builds, or `None` without Python.
fn tiny_wheel() -> Option<Wheel> {
    if !cfg!(unix) || !which("python3") {
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    let name = "nouratiny-1.0-py3-none-any.whl";
    let path = dir.path().join(name);
    let script = r#"
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "w") as z:
    z.writestr("nouratiny/__init__.py", "")
    z.writestr("nouratiny-1.0.dist-info/METADATA", "Metadata-Version: 2.1\nName: nouratiny\nVersion: 1.0\n")
    z.writestr("nouratiny-1.0.dist-info/WHEEL", "Wheel-Version: 1.0\nGenerator: noura-test\nRoot-Is-Purelib: true\nTag: py3-none-any\n")
    z.writestr("nouratiny-1.0.dist-info/RECORD", "")
"#;
    let built = std::process::Command::new("python3")
        .args(["-I", "-c", script])
        .arg(&path)
        .status()
        .ok()?;
    let has_pip = std::process::Command::new("python3")
        .args(["-I", "-m", "pip", "--version"])
        .output()
        .is_ok_and(|output| output.status.success());
    (built.success() && has_pip).then(|| Wheel {
        name: name.into(),
        bytes: std::fs::read(&path).unwrap(),
    })
}

fn which(program: &str) -> bool {
    std::process::Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

/// PyPI's simple index, its files host and npm's registry, for one package.
fn index_stand_in(host: &str, path: &str, wheel: &Option<Wheel>) -> Reply {
    match (host, path) {
        ("pypi.org", "/simple/nouratiny/") => {
            let link = wheel.as_ref().map_or(String::new(), |wheel| {
                let digest = sha256_hex(&wheel.bytes);
                format!(
                    "<a href=\"http://files.pythonhosted.org/packages/{0}#sha256={digest}\">{0}</a>",
                    wheel.name
                )
            });
            Reply {
                status: 200,
                headers: vec![("Content-Type".into(), "text/html".into())],
                body: format!("<!DOCTYPE html><html><body>{link}</body></html>").into_bytes(),
            }
        }
        ("pypi.org", "/simple/nouratiny") => Reply::redirect("/simple/nouratiny/"),
        ("files.pythonhosted.org", path) if path.starts_with("/packages/") => Reply {
            status: 200,
            headers: vec![("Content-Type".into(), "application/octet-stream".into())],
            body: wheel
                .as_ref()
                .map_or_else(Vec::new, |wheel| wheel.bytes.clone()),
        },
        ("registry.npmjs.org", "/nouratiny") => Reply {
            status: 200,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: br#"{"name":"nouratiny","dist-tags":{"latest":"1.0.0"},"versions":{"1.0.0":{"name":"nouratiny","version":"1.0.0","dist":{"tarball":"http://registry.npmjs.org/nouratiny/-/nouratiny-1.0.0.tgz","shasum":"0000000000000000000000000000000000000000"}}},"time":{"1.0.0":"2026-01-01T00:00:00.000Z"}}"#.to_vec(),
        },
        _ => Reply::text(format!("hello from {host}")),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Names that resolve to a local or private address fail in both modes,
/// as do IP literals, and a public host's redirect to one fails at the
/// next hop. Nothing local is ever dialed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn private_addresses_fail() {
    let h = harness(ProxyLimits::default()).await;
    let server = origin(Arc::new(|host, path| match path.strip_prefix("/to/") {
        Some(target) => Reply::redirect(&format!("http://{target}/")),
        None => Reply::text(format!("hello from {host}")),
    }))
    .await;
    h.net.route(PUBLIC, server);
    h.net.name("redirector.example", &[PUBLIC]);
    let cases = [
        ("loopback.example", "127.0.0.1"),
        ("private.example", "10.0.0.1"),
        ("metadata.example", "169.254.169.254"),
        ("unique-local.example", "fd00::1"),
        ("cgnat.example", "100.64.0.1"),
        ("mapped.example", "::ffff:127.0.0.1"),
    ];
    for (name, address) in cases {
        h.net.name(name, &[address]);
    }
    // A name with a public and a private answer fails too.
    h.net.name("mixed.example", &[PUBLIC_2, "10.0.0.1"]);
    h.net.route(PUBLIC_2, server);
    let asks = Asks::default();
    let run = open_run(&h.proxy, &["*.example"], &asks);

    for pass in [run.open_command().unwrap(), run.open_browser().unwrap()] {
        let mode = pass.mode();
        for (name, _) in cases.iter().chain(&[("mixed.example", "")]) {
            let (status, text) = get(&pass, &format!("http://{name}/")).await;
            assert_eq!(status, 403, "{mode:?} {name}: {text}");
            assert!(text.contains("local or private"), "{text}");
            let (status, _) = connect(&pass, &format!("{name}:443")).await;
            assert_eq!(status, 403, "{mode:?} {name}");
        }
        for literal in [
            "127.0.0.1:80",
            "[::1]:80",
            "[::ffff:127.0.0.1]:80",
            "localhost:80",
        ] {
            let (status, _) = connect(&pass, literal).await;
            assert_eq!(status, 403, "{mode:?} {literal}");
        }
        // The public host answers; its redirect to a private one is a new
        // request, which fails.
        let (status, text) = get(&pass, "http://redirector.example/to/private.example").await;
        assert_eq!(status, 302, "{text}");
        assert!(text.contains("Location: http://private.example/"), "{text}");
        let (status, _) = get(&pass, "http://private.example/").await;
        assert_eq!(status, 403);
        let (status, _) = get(&pass, "http://redirector.example/to/127.0.0.1").await;
        assert_eq!(status, 302);
        let (status, _) = get(&pass, "http://127.0.0.1/").await;
        assert_eq!(status, 403);
    }
    // Only the public address was ever dialed.
    assert!(
        h.net
            .dialed()
            .iter()
            .all(|dialed| dialed.ip() == PUBLIC.parse::<IpAddr>().unwrap()),
        "{:?}",
        h.net.dialed()
    );
    // Nobody was asked to allow a local address.
    assert!(asks.hosts().is_empty(), "{:?}", asks.hosts());

    // A sandboxed `curl -L` stops at the private hop too.
    let pass = run.open_command().unwrap();
    let ran = command(
        &pass,
        curl(&[
            "-L",
            "--fail-with-body",
            "http://redirector.example/to/private.example",
        ]),
    )
    .await;
    assert!(!ran.success, "{ran:?}");
    assert!(ran.stdout.contains("local or private"), "{ran:?}");
}

/// Waits until nothing listens on `port`: the test binds it, and holds it so
/// no other test takes it, or a connection to it is refused.
async fn port_closes(port: SocketAddr) -> Option<std::net::TcpListener> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(listener) = std::net::TcpListener::bind(port) {
            return Some(listener);
        }
        if TcpStream::connect(port).await.is_err() {
            return None;
        }
        assert!(Instant::now() < deadline, "the port stayed open");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Each command's pass is its own port, which works only while the pass
/// is open and carries only its own run's grants; the sandbox lets a
/// command reach no other pass's port.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tokens_bind_a_command() {
    let h = harness(ProxyLimits::default()).await;
    let server = origin(hello()).await;
    h.net.name("granted.example", &[PUBLIC]);
    h.net.route(PUBLIC, server);
    let asks = Asks::default();
    let granted = open_run(&h.proxy, &["granted.example"], &asks);
    let other_asks = Asks::default();
    let other = open_run(&h.proxy, &[], &other_asks);

    // A finished command's port closes, and so does its open tunnel.
    let first = granted.open_command().unwrap();
    let stale = first.address();
    let (status, mut tunnel) = connect(&first, "granted.example:80").await;
    assert_eq!(status, 200);
    drop(first);
    // The port closes once the pass's accept task ends. Another test may
    // bind the freed port, so look at once, and hold it once it is free.
    let _held = port_closes(stale).await;
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(10), tunnel.read_to_end(&mut rest)).await;
    assert!(
        closed.is_ok(),
        "the tunnel stayed open after its pass closed"
    );

    // A sandboxed command can't reach another command's port, even when
    // it names that port itself.
    let mine = granted.open_command().unwrap();
    let theirs = other.open_command().unwrap();
    let elsewhere = theirs.address();
    let reach = tokio::task::spawn_blocking({
        let proxy = mine.address();
        move || {
            if !sandboxed() {
                return None;
            }
            let place = run_place();
            let sandbox = orb_runtime::sandboxed(Policy::new(place.folders.clone()));
            Some(in_sandbox(
                &sandbox,
                curl(&[
                    "--fail-with-body",
                    "-x",
                    &format!("http://{elsewhere}"),
                    "http://granted.example/",
                ]),
                Some(proxy),
            ))
        }
    })
    .await
    .unwrap();
    if let Some(ran) = reach {
        assert!(!ran.success, "{ran:?}");
        assert!(!theirs.network_use().reached_network());
    }

    // Another run's command can't use this run's grant, while this run's
    // own command can.
    let (status, _) = get(&theirs, "http://granted.example/").await;
    assert_eq!(status, 403);
    assert_eq!(other_asks.hosts(), ["granted.example"]);
    let (status, text) = get(&mine, "http://granted.example/").await;
    assert_eq!(status, 200, "{text}");

    // Closing the run closes its passes' ports.
    let port = mine.address();
    drop(granted);
    eventually_async(|| async move { TcpStream::connect(port).await.is_err() }).await;

    // A pass never gets a port an earlier pass had.
    let mut seen = std::collections::HashSet::new();
    for _ in 0..64 {
        let pass = other.open_command().unwrap();
        assert!(seen.insert(pass.address().port()), "a port came back");
        assert_ne!(pass.address(), stale);
    }
}

/// Waits for an async `condition`, polling, up to 10 seconds.
async fn eventually_async<F, Fut>(mut condition: F)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition().await {
        assert!(Instant::now() < deadline, "the condition never held");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Each pass records what its command reached, refused attempts included,
/// and a command that sent nothing reports no network use.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reports_network_use() {
    let h = harness(ProxyLimits::default()).await;
    let server = origin(hello()).await;
    h.net.name("granted.example", &[PUBLIC]);
    h.net.name("private.example", &["10.0.0.1"]);
    h.net.route(PUBLIC, server);
    let asks = Asks::default();
    let run = open_run(&h.proxy, &["granted.example", "private.example"], &asks);

    let reached = run.open_command().unwrap();
    let ran = command(
        &reached,
        curl(&["--proxytunnel", "http://granted.example/"]),
    )
    .await;
    assert!(ran.success, "{ran:?}");
    let used = reached.network_use();
    assert!(used.reached_network() && used.connected());
    assert_eq!(used.attempts.len(), 1);
    assert_eq!(used.attempts[0].host, "granted.example");
    assert_eq!(used.attempts[0].port, 80);
    assert_eq!(used.attempts[0].refused, None);

    let refused = run.open_command().unwrap();
    for url in ["http://elsewhere.example/", "http://private.example/"] {
        let ran = command(&refused, curl(&["--fail-with-body", url])).await;
        assert!(!ran.success, "{ran:?}");
    }
    let used = refused.network_use();
    assert!(used.reached_network() && !used.connected());
    let outcomes: Vec<_> = used
        .attempts
        .iter()
        .map(|attempt| (attempt.host.as_str(), attempt.refused))
        .collect();
    assert_eq!(
        outcomes,
        [
            ("elsewhere.example", Some(Refusal::NotGranted)),
            ("private.example", Some(Refusal::LocalAddress)),
        ]
    );

    // A pass whose command sent nothing.
    let quiet = run.open_command().unwrap();
    let ran = command(&quiet, curl(&["--version"])).await;
    assert!(ran.success, "{ran:?}");
    assert!(!quiet.network_use().reached_network());
    // Other commands' use stays theirs.
    assert_eq!(reached.network_use().attempts.len(), 1);
}

/// A run holds at most its limit of open connections, and an idle one
/// closes after the idle timeout. The test uses small limits; the
/// defaults are 256 connections and 5 minutes.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn limits() {
    let defaults = ProxyLimits::default();
    assert_eq!(defaults.max_tunnels_per_run, 256);
    assert_eq!(defaults.idle_timeout, Duration::from_secs(5 * 60));

    // Long enough that a busy CI runner never stalls the busy tunnel
    // below for a whole idle period.
    let idle = Duration::from_secs(2);
    let h = harness(ProxyLimits {
        max_tunnels_per_run: 3,
        idle_timeout: idle,
        ..ProxyLimits::default()
    })
    .await;
    // An echo server, so a tunnel stays open until a side closes it.
    let echo = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let echo_address = echo.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = echo.accept().await {
            tokio::spawn(async move {
                let (mut read, mut write) = stream.into_split();
                let _ = tokio::io::copy(&mut read, &mut write).await;
            });
        }
    });
    h.net.name("echo.example", &[PUBLIC]);
    h.net.route(PUBLIC, echo_address);
    let asks = Asks::default();
    let run = open_run(&h.proxy, &["echo.example"], &asks);
    let other = open_run(&h.proxy, &["echo.example"], &asks);
    let pass = run.open_command().unwrap();

    let mut tunnels = Vec::new();
    for _ in 0..3 {
        let (status, tunnel) = connect(&pass, "echo.example:7").await;
        assert_eq!(status, 200);
        tunnels.push(tunnel);
    }
    assert_eq!(run.open_tunnels(), 3);
    let (status, _) = connect(&pass, "echo.example:7").await;
    assert_eq!(status, 503);
    assert!(
        pass.network_use()
            .refusals()
            .any(|attempt| attempt.refused == Some(Refusal::TooManyTunnels))
    );
    // Another run has its own limit.
    let (status, _other_tunnel) = connect(&other.open_command().unwrap(), "echo.example:7").await;
    assert_eq!(status, 200);

    // A closed tunnel frees its place.
    drop(tunnels.pop());
    eventually(|| run.open_tunnels() == 2).await;
    let (status, tunnel) = connect(&pass, "echo.example:7").await;
    assert_eq!(status, 200);
    tunnels.push(tunnel);

    // A tunnel that keeps talking outlives the idle timeout; the others
    // close.
    let mut busy = tunnels.pop().unwrap();
    let started = Instant::now();
    while started.elapsed() < idle * 5 / 2 {
        busy.write_all(b"ping").await.unwrap();
        let mut echoed = [0u8; 4];
        busy.read_exact(&mut echoed).await.unwrap();
        assert_eq!(&echoed, b"ping");
        tokio::time::sleep(idle / 8).await;
    }
    for mut quiet in tunnels {
        let mut rest = Vec::new();
        let closed =
            tokio::time::timeout(Duration::from_secs(10), quiet.read_to_end(&mut rest)).await;
        assert!(closed.is_ok(), "an idle tunnel stayed open");
    }
    eventually(|| run.open_tunnels() == 1).await;
}

/// The real indexes and a real host, through the proxy and the sandbox.
/// Run it by hand: `cargo test -p local-core --test it
/// proxy::live_package_indexes -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "reaches PyPI, npm and example.com"]
async fn live_package_indexes() {
    assert!(sandboxed(), "the live test needs a sandbox");
    let proxy = EgressProxy::new(ProxyOptions::default()).unwrap();
    let asks = Asks::default();
    let run = open_run(&proxy, &["example.com"], &asks);

    let pass = run.open_command().unwrap();
    // Plain HTTP: macOS's own curl checks some certificates with the
    // system's trust service, which Seatbelt keeps commands from reaching.
    // pip and npm below check theirs with their own roots, over tunnels.
    let ran = command(&pass, curl(&["http://example.com/"])).await;
    println!("curl example.com: {}", ran.success);
    assert!(
        ran.success && ran.stdout.contains("Example Domain"),
        "{ran:?}"
    );

    let pass = run.open_command().unwrap();
    let ran = command(&pass, curl(&["--fail-with-body", "https://www.iana.org/"])).await;
    println!("curl iana.org without a grant: {ran:?}");
    assert!(!ran.success);
    assert_eq!(asks.hosts(), ["www.iana.org"]);

    let pass = run.open_command().unwrap();
    let ran = command(
        &pass, // pip checks certificates with the system's trust service by
        // default, which Seatbelt blocks; its own roots work everywhere.
        [
            "python3",
            "-m",
            "pip",
            "download",
            "--disable-pip-version-check",
            "--use-deprecated=legacy-certs",
            "--no-deps",
            "-d",
            "downloads",
            "six",
        ]
        .map(String::from)
        .to_vec(),
    )
    .await;
    println!("pip download six: {ran:?}");
    assert!(ran.success, "{ran:?}");
    println!("pip reached: {:?}", pass.network_use().attempts);

    let pass = run.open_command().unwrap();
    let ran = command(
        &pass,
        ["npm", "view", "left-pad", "version"]
            .map(String::from)
            .to_vec(),
    )
    .await;
    println!("npm view left-pad: {ran:?}");
    assert!(ran.success, "{ran:?}");
    println!("npm reached: {:?}", pass.network_use().attempts);
}

/// A stand-in for the bridge: it takes requests, holds each until `answer`
/// fires, and says on the channel it returns how each client's side ended.
async fn slow_bridge(
    answer: Arc<tokio::sync::Notify>,
) -> (
    SocketAddr,
    tokio::sync::mpsc::UnboundedReceiver<&'static str>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (said, says) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let (answer, said) = (answer.clone(), said.clone());
            tokio::spawn(async move {
                read_request(&mut stream).await.unwrap();
                let _ = said.send("asked");
                let mut more = [0; 16];
                tokio::select! {
                    () = answer.notified() => {
                        let reply = b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\ndone";
                        let _ = stream.write_all(reply).await;
                    }
                    read = stream.read(&mut more) => {
                        assert!(matches!(read, Ok(0) | Err(_)), "{read:?}");
                        let _ = said.send("left");
                    }
                }
            });
        }
    });
    (address, says)
}

/// Sends `request` through `pass`, and gives the open connection.
async fn sent(pass: &ProxyPass, request: &str) -> TcpStream {
    let mut stream = TcpStream::connect(pass.address()).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    stream
}

async fn whole_answer(mut stream: TcpStream) -> String {
    let mut answer = String::new();
    tokio::time::timeout(Duration::from_secs(30), stream.read_to_string(&mut answer))
        .await
        .expect("an answer or a closed connection")
        .unwrap();
    answer
}

/// A call through the bridge waits past the idle limit, as while it asks
/// you, and the bridge hears when its caller goes. Connections to anywhere
/// else keep the limit, also to a server that a command starts itself, and
/// with the bridge's name in a tunnel or on another port.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_the_bridge_answers_past_the_idle_limit() {
    let idle = Duration::from_millis(500);
    let h = harness(ProxyLimits {
        idle_timeout: idle,
        ..ProxyLimits::default()
    })
    .await;
    let answer = Arc::new(tokio::sync::Notify::new());
    let (bridge, mut says) = slow_bridge(answer.clone()).await;
    let (outside, mut outside_says) = slow_bridge(Arc::default()).await;
    h.net.name("slow.example", &[PUBLIC]);
    h.net.route(PUBLIC, outside);
    let run = open_run(&h.proxy, &["slow.example"], &Asks::default());
    let pass = run.open_command().unwrap();
    assert!(pass.set_local_route("bridge.local", bridge));

    let waiting = sent(&pass, "GET http://bridge.local/call HTTP/1.1\r\n\r\n").await;
    assert_eq!(says.recv().await, Some("asked"));
    let slow = sent(&pass, "GET http://slow.example/ HTTP/1.1\r\n\r\n").await;
    assert_eq!(outside_says.recv().await, Some("asked"));
    // The one to the internet closes at the limit, and the other stays.
    assert_eq!(whole_answer(slow).await, "");
    tokio::time::sleep(idle * 3).await;
    answer.notify_waiters();
    assert!(whole_answer(waiting).await.ends_with("done"));

    // The bridge's name opens nothing but the bridge.
    for request in [
        "CONNECT bridge.local:80 HTTP/1.1\r\n\r\n".to_owned(),
        "GET http://bridge.local:81/ HTTP/1.1\r\n\r\n".to_owned(),
        format!("GET http://{outside}/ HTTP/1.1\r\nHost: bridge.local\r\n\r\n"),
        format!("GET http://{bridge}/ HTTP/1.1\r\nHost: bridge.local\r\n\r\n"),
    ] {
        let refused = whole_answer(sent(&pass, &request).await).await;
        assert!(!refused.contains("done"), "{request}: {refused}");
        assert!(!refused.starts_with("HTTP/1.1 200"), "{request}: {refused}");
    }
    assert!(outside_says.try_recv().is_ok_and(|said| said == "left"));
    assert!(says.try_recv().is_err(), "a request reached the bridge");

    // Its caller goes: the bridge hears at once.
    let left = sent(&pass, "GET http://bridge.local/call HTTP/1.1\r\n\r\n").await;
    assert_eq!(says.recv().await, Some("asked"));
    drop(left);
    let heard = tokio::time::timeout(Duration::from_secs(30), says.recv()).await;
    assert_eq!(heard.expect("the bridge hears"), Some("left"));

    // So does it when the command's pass closes.
    let _open = sent(&pass, "GET http://bridge.local/call HTTP/1.1\r\n\r\n").await;
    assert_eq!(says.recv().await, Some("asked"));
    drop(pass);
    let heard = tokio::time::timeout(Duration::from_secs(30), says.recv()).await;
    assert_eq!(heard.expect("the bridge hears"), Some("left"));
}

/// A request to the bridge can wait for hours, so those have a limit of
/// their own: they take no connection to the internet away, and those take
/// none of the bridge's.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn requests_to_the_bridge_have_a_limit_of_their_own() {
    let h = harness(ProxyLimits {
        max_tunnels_per_run: 2,
        max_bridge_requests_per_run: 3,
        ..ProxyLimits::default()
    })
    .await;
    let (bridge, mut says) = slow_bridge(Arc::default()).await;
    let (outside, mut outside_says) = slow_bridge(Arc::default()).await;
    h.net.name("slow.example", &[PUBLIC]);
    h.net.route(PUBLIC, outside);
    let run = open_run(&h.proxy, &["slow.example"], &Asks::default());
    // The limit counts every command of the run.
    let passes = [run.open_command().unwrap(), run.open_command().unwrap()];
    for pass in &passes {
        assert!(pass.set_local_route("bridge.local", bridge));
    }
    let call = "GET http://bridge.local/call HTTP/1.1\r\n\r\n";
    let away = "GET http://slow.example/ HTTP/1.1\r\n\r\n";

    let mut calls = Vec::new();
    for pass in [&passes[0], &passes[1], &passes[0]] {
        calls.push(sent(pass, call).await);
        assert_eq!(says.recv().await, Some("asked"));
    }
    let refused = whole_answer(sent(&passes[1], call).await).await;
    assert!(refused.starts_with("HTTP/1.1 503"), "{refused}");

    // The internet is still there, up to its own limit.
    let mut open = Vec::new();
    for _ in 0..2 {
        open.push(sent(&passes[0], away).await);
        assert_eq!(outside_says.recv().await, Some("asked"));
    }
    let refused = whole_answer(sent(&passes[0], away).await).await;
    assert!(refused.starts_with("HTTP/1.1 503"), "{refused}");

    // A call that ends makes room for the next, whatever the internet holds.
    drop(calls.pop());
    assert_eq!(says.recv().await, Some("left"));
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let _next = sent(&passes[1], call).await;
        let heard = tokio::time::timeout(Duration::from_millis(500), says.recv()).await;
        if heard == Ok(Some("asked")) {
            break;
        }
        assert!(Instant::now() < deadline, "no room for the next call");
    }
}
