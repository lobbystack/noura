//! Fixture web sites for the browser tests: a small HTTP server on
//! loopback, a fake resolver that sends made-up public addresses to it,
//! the real egress proxy in browser mode in front of both, and Chrome for
//! Testing from the toolchain cache.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use local_core::egress_proxy::{
    Dialer, EgressProxy, NetFuture, ProxyOptions, ProxyPass, ProxyRun, Resolver, RunNetwork,
};
use orb_runtime::RunFolders;
use orb_runtime::browser::{BrowserConfig, BrowserRun, OrbBrowser};
use orb_runtime::toolchains::{ClientOptions, Tool, ToolchainClient};

use crate::fixtures;
use crate::support;

// ---- Chrome ------------------------------------------------------------

/// Chrome for Testing from the toolchain cache, installed once per test
/// process from the manifest in `NOURA_TOOLCHAIN_TEST_MANIFEST`
/// (`manifest.json`, `manifest.json.minisig` and `manifest.pub`), the way
/// the toolchains workflow signs it. `NOURA_BROWSER_TEST_CACHE` names an
/// app data folder to keep the cache in between runs.
pub fn chrome() -> PathBuf {
    installed().0.clone()
}

/// The toolchain folder Chrome for Testing was unpacked into; [`chrome`]
/// is a program inside it.
pub fn chrome_folder() -> PathBuf {
    installed().1.clone()
}

fn installed() -> &'static (PathBuf, PathBuf) {
    static CHROME: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    CHROME.get_or_init(|| {
        std::thread::spawn(|| {
            tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(install_chrome())
        })
        .join()
        .unwrap()
    })
}

async fn install_chrome() -> (PathBuf, PathBuf) {
    let folder = PathBuf::from(std::env::var("NOURA_TOOLCHAIN_TEST_MANIFEST").expect(
        "NOURA_TOOLCHAIN_TEST_MANIFEST names a folder with a signed manifest; see the toolchains workflow",
    ));
    let server = fixtures::Server::start();
    server.put(
        "/manifest.json",
        std::fs::read(folder.join("manifest.json")).unwrap(),
    );
    server.put(
        "/manifest.json.minisig",
        std::fs::read(folder.join("manifest.json.minisig")).unwrap(),
    );
    let cache = match std::env::var_os("NOURA_BROWSER_TEST_CACHE") {
        Some(cache) => PathBuf::from(cache),
        None => {
            let folder = tempfile::tempdir().unwrap();
            let path = folder.path().to_owned();
            std::mem::forget(folder);
            path
        }
    };
    let options = ClientOptions {
        manifest_url: server.url("/manifest.json"),
        signature_url: server.url("/manifest.json.minisig"),
        public_key: Some(std::fs::read_to_string(folder.join("manifest.pub")).unwrap()),
        allow_loopback_http: true,
        ..ClientOptions::default()
    };
    let client = ToolchainClient::open(&cache, options).unwrap();
    client.refresh().await.unwrap();
    let installed = client.open_run().ensure(Tool::Chrome).await.unwrap();
    (installed.executable, installed.folder)
}

// ---- A web server -----------------------------------------------------

#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn cookie(&self, name: &str) -> Option<String> {
        self.header("cookie")?.split(';').find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            (key == name).then(|| value.to_owned())
        })
    }
}

pub enum Body {
    Bytes(Vec<u8>),
    /// `count` chunks of `size` bytes, sent chunked with no length.
    Chunks {
        size: usize,
        count: usize,
    },
    /// Declares `length` bytes, sends a few, then waits until the client
    /// goes.
    Stalls {
        length: u64,
    },
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

impl Response {
    pub fn html(body: impl Into<String>) -> Self {
        Self {
            status: 200,
            headers: vec![("Content-Type".into(), "text/html; charset=utf-8".into())],
            body: Body::Bytes(body.into().into_bytes()),
        }
    }

    pub fn status(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Body::Bytes(Vec::new()),
        }
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

type Handler = Arc<dyn Fn(&Request) -> Response + Send + Sync>;

/// An HTTP/1.1 server on loopback that answers with a handler and records
/// each request.
pub struct Site {
    pub address: SocketAddr,
    requests: Arc<Mutex<Vec<Request>>>,
}

impl Site {
    pub fn start(handler: impl Fn(&Request) -> Response + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let requests: Arc<Mutex<Vec<Request>>> = Arc::default();
        let handler: Handler = Arc::new(handler);
        let log = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let (handler, log) = (handler.clone(), log.clone());
                std::thread::spawn(move || serve(stream, &handler, &log));
            }
        });
        Self { address, requests }
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }
}

fn serve(stream: TcpStream, handler: &Handler, log: &Mutex<Vec<Request>>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut writer = stream;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let mut parts = line.split_whitespace();
        let method = parts.next().unwrap_or_default().to_owned();
        let target = parts.next().unwrap_or_default().to_owned();
        // A proxy forwards in origin form; strip a scheme and host anyway.
        let path = match target.split_once("://") {
            Some((_, rest)) => rest
                .find('/')
                .map(|slash| rest[slash..].to_owned())
                .unwrap_or_else(|| "/".into()),
            None => target,
        };
        let mut headers = Vec::new();
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).unwrap_or(0) == 0 {
                return;
            }
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                headers.push((name.trim().to_owned(), value.trim().to_owned()));
            }
        }
        let length = headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, value)| value.parse::<usize>().ok())
            .unwrap_or(0);
        let mut body = vec![0; length];
        // The body is read to keep the connection in step; no test needs it.
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        let request = Request {
            method,
            path,
            headers,
        };
        log.lock().unwrap().push(request.clone());
        let response = handler(&request);
        if write_response(&mut writer, response).is_err() {
            return;
        }
        // The proxy asks for `Connection: close`.
        if request
            .header("connection")
            .is_some_and(|value| value.eq_ignore_ascii_case("close"))
        {
            return;
        }
    }
}

fn write_response(writer: &mut TcpStream, response: Response) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {} X\r\n", response.status);
    for (name, value) in &response.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    match response.body {
        Body::Bytes(bytes) => {
            head.push_str(&format!("Content-Length: {}\r\n\r\n", bytes.len()));
            writer.write_all(head.as_bytes())?;
            writer.write_all(&bytes)?;
        }
        Body::Chunks { size, count } => {
            head.push_str("Transfer-Encoding: chunked\r\n\r\n");
            writer.write_all(head.as_bytes())?;
            let chunk = vec![b'x'; size];
            for _ in 0..count {
                writer.write_all(format!("{size:x}\r\n").as_bytes())?;
                writer.write_all(&chunk)?;
                writer.write_all(b"\r\n")?;
            }
            writer.write_all(b"0\r\n\r\n")?;
        }
        Body::Stalls { length } => {
            head.push_str(&format!("Content-Length: {length}\r\n\r\n"));
            writer.write_all(head.as_bytes())?;
            writer.write_all(&[b'x'; 1024])?;
            writer.flush()?;
            // Hold the connection until the client goes.
            for _ in 0..600 {
                std::thread::sleep(Duration::from_millis(100));
                if writer.write_all(b"x").is_err() {
                    break;
                }
            }
            return Err(std::io::Error::other("stalled"));
        }
    }
    writer.flush()
}

// ---- A fake network ---------------------------------------------------

/// Names resolve to the addresses listed. Port 80 of each made-up public
/// address reaches a site on loopback; anything else is refused, so
/// Chrome's tries at https fail fast and it falls back to http.
#[derive(Default)]
pub struct FakeNet {
    names: Mutex<HashMap<String, Vec<IpAddr>>>,
    routes: Mutex<HashMap<IpAddr, SocketAddr>>,
}

impl FakeNet {
    pub fn name(&self, name: &str, address: &str) {
        self.names
            .lock()
            .unwrap()
            .insert(name.to_owned(), vec![address.parse().unwrap()]);
    }

    pub fn route(&self, address: &str, to: SocketAddr) {
        self.routes
            .lock()
            .unwrap()
            .insert(address.parse().unwrap(), to);
    }
}

impl Resolver for FakeNet {
    fn resolve<'a>(&'a self, host: &'a str, _port: u16) -> NetFuture<'a, Vec<IpAddr>> {
        let answer = self.names.lock().unwrap().get(host).cloned();
        Box::pin(async move {
            answer.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no such name"))
        })
    }
}

impl Dialer for FakeNet {
    fn connect(&self, address: SocketAddr) -> NetFuture<'_, tokio::net::TcpStream> {
        let route = (address.port() == 80)
            .then(|| self.routes.lock().unwrap().get(&address.ip()).copied())
            .flatten();
        Box::pin(async move {
            match route {
                Some(local) => tokio::net::TcpStream::connect(local).await,
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::ConnectionRefused,
                    "no route",
                )),
            }
        })
    }
}

// ---- One Orb's browser behind the proxy -------------------------------

/// A proxy, a run with its browser pass, and an Orb's browser using them.
pub struct Harness {
    pub net: Arc<FakeNet>,
    _app_data: support::AppData,
    pub folders: RunFolders,
    pub browser: Arc<OrbBrowser>,
    pub pass: ProxyPass,
    _run: ProxyRun,
    _proxy: EgressProxy,
}

pub struct Options {
    pub orb_id: &'static str,
    pub config: Box<dyn FnOnce(&mut BrowserConfig)>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            orb_id: "orb-a",
            config: Box::new(|_| {}),
        }
    }
}

impl Drop for Harness {
    /// A failing test also says what the browser asked the proxy for.
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("proxy saw: {:?}", self.pass.network_use());
        }
    }
}

impl Harness {
    pub async fn start(net: Arc<FakeNet>, options: Options) -> Self {
        let proxy = EgressProxy::new(ProxyOptions {
            resolver: net.clone(),
            dialer: net.clone(),
            ..ProxyOptions::default()
        })
        .unwrap();
        let run = proxy.open_run(RunNetwork {
            network: Vec::new(),
            ask: Arc::new(|_| {}),
        });
        let pass = run.open_browser().unwrap();
        let app_data = support::app_data();
        let folders = RunFolders::create(&app_data.path, "run-1").unwrap();
        let mut config = BrowserConfig::new(&app_data.path, options.orb_id);
        (options.config)(&mut config);
        let browser = Arc::new(OrbBrowser::open(config).unwrap());
        browser
            .use_run(BrowserRun {
                run_id: "run-1".into(),
                chrome: chrome(),
                proxy_url: pass.proxy_url(),
                scratch: folders.scratch().to_owned(),
            })
            .await
            .unwrap();
        Self {
            net,
            _app_data: app_data,
            folders,
            browser,
            pass,
            _run: run,
            _proxy: proxy,
        }
    }

    /// Serves `site` as `name` at a made-up public address.
    pub fn host(&self, name: &str, address: &str, site: &Site) {
        self.net.name(name, address);
        self.net.route(address, site.address);
    }
}

/// Evaluates `expression` in a tab and returns its value.
pub async fn eval(
    browser: &OrbBrowser,
    tab: orb_runtime::browser::TabId,
    expression: &str,
) -> serde_json::Value {
    try_eval(browser, tab, expression).await.unwrap()
}

async fn try_eval(
    browser: &OrbBrowser,
    tab: orb_runtime::browser::TabId,
    expression: &str,
) -> Result<serde_json::Value, orb_runtime::browser::BrowserError> {
    let result = browser
        .call(
            tab,
            "Runtime.evaluate",
            serde_json::json!({"expression": expression, "returnByValue": true, "awaitPromise": true}),
        )
        .await?;
    Ok(result["result"]["value"].clone())
}

/// Polls `expression` until it returns `true`, for up to 60 seconds:
/// Chrome under emulation on a busy Windows on Arm runner is slow. A
/// failure says where the tab was and what it showed.
pub async fn wait_until(browser: &OrbBrowser, tab: orb_runtime::browser::TabId, expression: &str) {
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while std::time::Instant::now() < deadline {
        // A page still starting may not answer in time; that's "not yet".
        if let Ok(serde_json::Value::Bool(true)) = try_eval(browser, tab, expression).await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let page = try_eval(
        browser,
        tab,
        "JSON.stringify({href: location.href, ready: document.readyState, title: document.title, text: document.body ? document.body.innerText.slice(0, 300) : null})",
    )
    .await;
    let tabs = browser.tabs().await;
    panic!("{expression} never held. The page: {page:?}. The tabs: {tabs:?}");
}

// ---- Chrome's processes ------------------------------------------------

/// Chrome's main process and every process under it.
pub fn process_tree(root: u32) -> Vec<u32> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};
    let system = System::new_with_specifics(
        RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing().with_memory()),
    );
    let mut system = system;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    let mut tree = vec![root];
    let mut index = 0;
    while index < tree.len() {
        let parent = tree[index];
        for (pid, process) in system.processes() {
            // Windows keeps a dead parent's process ID on its children, and
            // may give that ID to a new process: a child counts only when
            // it started after its parent.
            let parent_start = system
                .process(sysinfo::Pid::from_u32(parent))
                .map(|parent| parent.start_time())
                .unwrap_or(u64::MAX);
            if process.thread_kind().is_none()
                && process.parent().map(|p| p.as_u32()) == Some(parent)
                && process.start_time() >= parent_start
                && pid.as_u32() != std::process::id()
                && !tree.contains(&pid.as_u32())
            {
                tree.push(pid.as_u32());
            }
        }
        index += 1;
    }
    // Linux lists each thread as a task; only processes count.
    tree.retain(|pid| {
        system
            .process(sysinfo::Pid::from_u32(*pid))
            .is_some_and(|process| process.thread_kind().is_none())
    });
    tree
}

/// The resident memory of these processes, in bytes, and how many still
/// run.
pub fn memory_of(pids: &[u32]) -> (u64, usize) {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    let mut bytes = 0;
    let mut alive = 0;
    for pid in pids {
        if let Some(process) = system.process(sysinfo::Pid::from_u32(*pid)) {
            bytes += process.memory();
            alive += 1;
        }
    }
    (bytes, alive)
}

/// The TCP ports these processes listen on.
pub fn listening_ports(pids: &[u32]) -> Vec<u16> {
    #[cfg(target_os = "macos")]
    {
        let list = pids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let output = std::process::Command::new("lsof")
            .args(["-nP", "-a", "-iTCP", "-sTCP:LISTEN", "-p", &list, "-Fn"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.strip_prefix('n'))
            .filter_map(|name| name.rsplit(':').next()?.parse().ok())
            .collect()
    }
    #[cfg(target_os = "linux")]
    {
        // Socket inodes each process holds, then the listening sockets
        // with those inodes.
        let mut inodes = std::collections::HashSet::new();
        for pid in pids {
            let Ok(entries) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
                continue;
            };
            for entry in entries.flatten() {
                if let Ok(target) = std::fs::read_link(entry.path()) {
                    let target = target.to_string_lossy().into_owned();
                    if let Some(inode) = target
                        .strip_prefix("socket:[")
                        .and_then(|rest| rest.strip_suffix(']'))
                    {
                        inodes.insert(inode.to_owned());
                    }
                }
            }
        }
        let mut ports = Vec::new();
        for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
            let Ok(text) = std::fs::read_to_string(table) else {
                continue;
            };
            for line in text.lines().skip(1) {
                let fields: Vec<&str> = line.split_whitespace().collect();
                // st 0A is LISTEN; field 9 is the inode.
                if fields.len() > 9
                    && fields[3] == "0A"
                    && inodes.contains(fields[9])
                    && let Some(port) = fields[1]
                        .rsplit(':')
                        .next()
                        .and_then(|hex| u16::from_str_radix(hex, 16).ok())
                {
                    ports.push(port);
                }
            }
        }
        ports
    }
    #[cfg(windows)]
    {
        let list = pids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let script = format!(
            "Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Where-Object {{ @({list}) -contains $_.OwningProcess }} | ForEach-Object {{ $_.LocalPort }}"
        );
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect()
    }
}

/// Ends a process at once, as a crash would. Never this test process.
pub fn kill(pid: u32) {
    assert_ne!(pid, std::process::id(), "a test tried to end itself");
    #[cfg(unix)]
    {
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status();
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .status();
    }
}
