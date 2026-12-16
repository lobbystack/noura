//! The browser in tests (ticket 27): a fake one that serves pages a test
//! describes and records each action, and the real Chrome for Testing
//! behind the real egress proxy, with fixture sites on loopback.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use app_core::{BrowserHost, BrowserNeed, CommandHost};
use local_core::egress_proxy::{Dialer, NetFuture, ProxyOptions, Resolver};
use orb_runtime::browser::{
    Acted, Action, PageError, PageInfo, Pages, Sensitive, Snapshot, SnapshotOptions, SnapshotRef,
    TabId, TabInfo, page::PageFuture, site_of,
};

// ---- A fake browser ------------------------------------------------------

/// One element of a fake page.
#[derive(Debug, Clone, Default)]
pub struct FakeElement {
    pub role: String,
    pub name: String,
    /// What a field holds.
    pub value: Option<String>,
    pub sensitive: Option<Sensitive>,
    /// Where a link goes.
    pub href: Option<String>,
    /// The name it takes once a snapshot showed it, as a page that swaps
    /// what a click hits does.
    pub becomes: Option<String>,
}

impl FakeElement {
    pub fn new(role: &str, name: &str) -> Self {
        Self {
            role: role.to_owned(),
            name: name.to_owned(),
            ..Self::default()
        }
    }
}

/// A fake page: its title, its text and the elements to act on.
#[derive(Debug, Clone, Default)]
pub struct FakePage {
    pub title: String,
    pub text: String,
    pub elements: Vec<FakeElement>,
}

struct Shown {
    url: String,
    /// The references the last snapshot handed out, by element.
    refs: Vec<(String, usize, String)>,
    /// Elements whose names changed after a snapshot.
    names: Vec<String>,
}

/// A browser that shows pages from a map, records each action as
/// `<action> <site>`, and hands back at once when a run waits for you.
pub struct FakeBrowser {
    pages: BTreeMap<String, FakePage>,
    shown: Mutex<Option<Shown>>,
    actions: Mutex<Vec<String>>,
    /// What the model typed, as `<site>: <text>`.
    typed: Mutex<Vec<String>>,
    next: Mutex<usize>,
    /// Whether a wait for you ends at once, as when you take over and
    /// hand back; otherwise the test ends it.
    pub hands_back: bool,
}

impl FakeBrowser {
    pub fn new(pages: BTreeMap<String, FakePage>) -> Arc<Self> {
        Arc::new(Self {
            pages,
            shown: Mutex::new(None),
            actions: Mutex::new(Vec::new()),
            typed: Mutex::new(Vec::new()),
            next: Mutex::new(0),
            hands_back: true,
        })
    }

    /// The same, with waits that only a test ends.
    pub fn waiting(pages: BTreeMap<String, FakePage>) -> Arc<Self> {
        Arc::new(Self {
            hands_back: false,
            ..Arc::into_inner(Self::new(pages)).unwrap()
        })
    }

    /// Each action, as `<action> <site>`.
    pub fn actions(&self) -> Vec<String> {
        self.actions.lock().unwrap().clone()
    }

    /// What the model typed into pages, as `<site>: <text>`.
    pub fn typed(&self) -> Vec<String> {
        self.typed.lock().unwrap().clone()
    }

    /// A host whose browsers are this one.
    pub fn host(self: &Arc<Self>) -> BrowserHost {
        let browser = self.clone();
        BrowserHost::fake(Arc::new(move |_need: &BrowserNeed| {
            Ok(browser.clone() as Arc<dyn Pages>)
        }))
    }

    fn record(&self, action: &str, url: &str) {
        let site = site_of(url).unwrap_or_else(|| url.to_owned());
        self.actions
            .lock()
            .unwrap()
            .push(format!("{action} {site}"));
    }

    fn info(url: &str, page: Option<&FakePage>) -> PageInfo {
        PageInfo {
            tab: TabId(1),
            url: url.to_owned(),
            title: page.map(|page| page.title.clone()).unwrap_or_default(),
            loading: false,
        }
    }

    fn go(&self, url: &str) -> PageInfo {
        let page = self.pages.get(url);
        let names = page
            .map(|page| page.elements.iter().map(|e| e.name.clone()).collect())
            .unwrap_or_default();
        *self.shown.lock().unwrap() = Some(Shown {
            url: url.to_owned(),
            refs: Vec::new(),
            names,
        });
        Self::info(url, page)
    }

    /// The element a reference names, or why it doesn't.
    fn element(&self, reference: &str) -> Result<(String, FakeElement), PageError> {
        let shown = self.shown.lock().unwrap();
        let shown = shown.as_ref().ok_or(PageError::NoPage)?;
        let reference = reference.trim_start_matches('@');
        let Some((_, index, name)) = shown.refs.iter().find(|(id, ..)| id == reference) else {
            return Err(PageError::UnknownRef(reference.to_owned()));
        };
        let page = &self.pages[&shown.url];
        if shown.names[*index] != *name {
            return Err(PageError::StaleRef {
                reference: reference.to_owned(),
                why: "its element changed".to_owned(),
            });
        }
        Ok((shown.url.clone(), page.elements[*index].clone()))
    }
}

impl Pages for FakeBrowser {
    fn open(&self, url: &str, _new_tab: bool) -> PageFuture<'_, PageInfo> {
        let info = self.go(url);
        self.record("open", url);
        Box::pin(async move { Ok(info) })
    }

    fn snapshot(&self, options: SnapshotOptions) -> PageFuture<'_, Snapshot> {
        let outcome = (|| {
            let mut shown = self.shown.lock().unwrap();
            let shown = shown.as_mut().ok_or(PageError::NoPage)?;
            let empty = FakePage::default();
            let page = self.pages.get(&shown.url).unwrap_or(&empty);
            let mut text = String::new();
            if !options.interactive_only {
                text.push_str(&format!("- heading \"{}\" [level=1]\n", page.title));
                for line in page.text.lines().filter(|line| !line.trim().is_empty()) {
                    text.push_str(&format!("- paragraph: {}\n", line.trim()));
                }
            }
            let mut refs = Vec::new();
            shown.refs.clear();
            for (index, element) in page.elements.iter().enumerate() {
                let mut next = self.next.lock().unwrap();
                *next += 1;
                let id = format!("e{next}");
                let name = shown.names[index].clone();
                let mut line = format!("- {} \"{}\" [", element.role, name);
                if let Some(kind) = element.sensitive {
                    line.push_str(&format!("{} field, hidden, ", kind.word()));
                }
                line.push_str(&format!("ref={id}]"));
                if let (Some(value), None) = (&element.value, element.sensitive) {
                    line.push_str(&format!(": {value}"));
                }
                text.push_str(&line);
                text.push('\n');
                refs.push(SnapshotRef {
                    id: id.clone(),
                    role: element.role.clone(),
                    name: name.clone(),
                    sensitive: element.sensitive,
                    href: element.href.clone(),
                });
                shown.refs.push((id, index, name));
            }
            // A page that swaps an element's name does it once a snapshot
            // showed the old one.
            for (index, element) in page.elements.iter().enumerate() {
                if let Some(becomes) = &element.becomes {
                    shown.names[index] = becomes.clone();
                }
            }
            Ok(Snapshot {
                page: Self::info(&shown.url, Some(page)),
                text: text.trim_end().to_owned(),
                refs,
                left_out: 0,
            })
        })();
        Box::pin(async move { outcome })
    }

    fn act(&self, action: Action, site: Option<String>) -> PageFuture<'_, Acted> {
        let outcome = (|| {
            let url = self
                .shown
                .lock()
                .unwrap()
                .as_ref()
                .map(|shown| shown.url.clone())
                .ok_or(PageError::NoPage)?;
            if let Some(site) = &site
                && site_of(&url).as_deref() != Some(site.as_str())
            {
                return Err(PageError::PageChanged { url });
            }
            let mut navigated = false;
            let word = match &action {
                Action::Click { reference } => {
                    let (url, element) = self.element(reference)?;
                    if let Some(href) = element.href {
                        self.record("click", &url);
                        self.go(&href);
                        navigated = true;
                        None
                    } else {
                        Some("click")
                    }
                }
                Action::Type { reference, .. } | Action::Select { reference, .. } => {
                    let (_, element) = self.element(reference)?;
                    if let Some(kind) = element.sensitive {
                        return Err(PageError::Sensitive {
                            reference: Some(reference.clone()),
                            kind,
                        });
                    }
                    if let Action::Type { text, .. } = &action {
                        let site = site_of(&url).unwrap_or_else(|| url.clone());
                        self.typed.lock().unwrap().push(format!("{site}: {text}"));
                    }
                    Some(if matches!(action, Action::Type { .. }) {
                        "type"
                    } else {
                        "select"
                    })
                }
                Action::Upload { reference, .. } => {
                    self.element(reference)?;
                    Some("upload")
                }
                Action::Press { .. } => Some("press"),
                Action::Scroll { .. } => None,
                Action::Back => None,
            };
            if let Some(word) = word {
                self.record(word, &url);
            }
            let now = self
                .shown
                .lock()
                .unwrap()
                .as_ref()
                .map(|shown| shown.url.clone())
                .unwrap_or(url);
            Ok(Acted {
                page: Self::info(&now, self.pages.get(&now)),
                navigated,
                selected: None,
            })
        })();
        Box::pin(async move { outcome })
    }

    fn tabs(&self) -> PageFuture<'_, Vec<TabInfo>> {
        let tabs = self
            .shown
            .lock()
            .unwrap()
            .as_ref()
            .map(|shown| {
                vec![TabInfo {
                    tab: TabId(1),
                    url: shown.url.clone(),
                    title: self
                        .pages
                        .get(&shown.url)
                        .map(|page| page.title.clone())
                        .unwrap_or_default(),
                    active: true,
                }]
            })
            .unwrap_or_default();
        Box::pin(async move { Ok(tabs) })
    }

    fn switch_tab(&self, _tab: TabId) -> PageFuture<'_, PageInfo> {
        Box::pin(async move { Err(PageError::NoPage) })
    }

    fn close_tab(&self, _tab: TabId) -> PageFuture<'_, Vec<TabInfo>> {
        *self.shown.lock().unwrap() = None;
        Box::pin(async move { Ok(Vec::new()) })
    }

    fn screenshot(&self, _reference: Option<String>) -> PageFuture<'_, Vec<u8>> {
        Box::pin(async move { Err(PageError::NotActionable("No screen".into())) })
    }

    fn current(&self) -> PageFuture<'_, Option<PageInfo>> {
        let current = self
            .shown
            .lock()
            .unwrap()
            .as_ref()
            .map(|shown| Self::info(&shown.url, self.pages.get(&shown.url)));
        Box::pin(async move { Ok(current) })
    }

    fn sensitive(&self, reference: &str) -> Option<Sensitive> {
        self.element(reference).ok()?.1.sensitive
    }

    fn notes(&self) -> Vec<String> {
        Vec::new()
    }

    fn handed_back(&self) -> PageFuture<'static, ()> {
        let now = self.hands_back;
        Box::pin(async move {
            if !now {
                std::future::pending::<()>().await;
            }
            Ok(())
        })
    }
}

// ---- Fixture sites behind the real proxy ---------------------------------

/// One request a fixture site got.
#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub host: String,
    pub path: String,
    pub body: String,
    pub headers: Vec<(String, String)>,
}

impl Request {
    /// A request header's value, by case-insensitive name.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// A cookie's value from the request's Cookie header.
    pub fn cookie(&self, name: &str) -> Option<String> {
        self.header("cookie")?.split(';').find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            (key == name).then(|| value.to_owned())
        })
    }
}

type Handler = Arc<dyn Fn(&Request) -> (String, String) + Send + Sync>;

/// Web sites on loopback that the egress proxy reaches by any name: each
/// name resolves to a made-up public address, and every connection goes
/// to one server that answers with `handler`'s content type and body for
/// the request, and records it.
pub struct Sites {
    server: SocketAddr,
    requests: Arc<Mutex<Vec<Request>>>,
}

impl Sites {
    pub fn start(
        handler: impl Fn(&Request) -> (String, String) + Send + Sync + 'static,
    ) -> Arc<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = listener.local_addr().unwrap();
        let requests: Arc<Mutex<Vec<Request>>> = Arc::default();
        let handler: Handler = Arc::new(handler);
        let log = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (handler, log) = (handler.clone(), log.clone());
                std::thread::spawn(move || serve(stream, &handler, &log));
            }
        });
        Arc::new(Self { server, requests })
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }

    /// A command host that runs no command and sends the browser through
    /// the real egress proxy to these sites.
    pub fn commands(self: &Arc<Self>) -> CommandHost {
        CommandHost {
            proxy: ProxyOptions {
                resolver: self.clone(),
                dialer: self.clone(),
                ..ProxyOptions::default()
            },
            ..CommandHost::assumed(true)
        }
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
        let path = match target.split_once("://") {
            Some((_, rest)) => rest
                .find('/')
                .map_or_else(|| "/".to_owned(), |slash| rest[slash..].to_owned()),
            None => target,
        };
        let mut host = String::new();
        let mut length = 0usize;
        let mut close = false;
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
                let (name, value) = (name.trim(), value.trim());
                headers.push((name.to_ascii_lowercase(), value.to_owned()));
                match name.to_ascii_lowercase().as_str() {
                    "host" => host = value.split(':').next().unwrap_or(value).to_owned(),
                    "content-length" => length = value.parse().unwrap_or(0),
                    "connection" => close = value.eq_ignore_ascii_case("close"),
                    _ => {}
                }
            }
        }
        let mut body = vec![0; length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        let request = Request {
            method,
            host,
            path,
            body: String::from_utf8_lossy(&body).into_owned(),
            headers,
        };
        log.lock().unwrap().push(request.clone());
        let (content_type, text) = handler(&request);
        let status = if content_type.is_empty() {
            "404 Not Found"
        } else {
            "200 OK"
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\r\n",
            text.len()
        );
        if writer.write_all(head.as_bytes()).is_err() || writer.write_all(text.as_bytes()).is_err()
        {
            return;
        }
        let _ = writer.flush();
        if close {
            return;
        }
    }
}

impl Resolver for Sites {
    fn resolve<'a>(&'a self, _host: &'a str, _port: u16) -> NetFuture<'a, Vec<IpAddr>> {
        Box::pin(async move { Ok(vec!["151.101.9.9".parse().unwrap()]) })
    }
}

impl Dialer for Sites {
    fn connect(&self, address: SocketAddr) -> NetFuture<'_, tokio::net::TcpStream> {
        let server = self.server;
        // Only plain http reaches the sites, so Chrome's tries at https
        // fail fast.
        let port = address.port();
        Box::pin(async move {
            if port == 80 {
                tokio::net::TcpStream::connect(server).await
            } else {
                Err(std::io::Error::new(
                    std::io::ErrorKind::ConnectionRefused,
                    "no route",
                ))
            }
        })
    }
}

// ---- Chrome for Testing --------------------------------------------------

/// Chrome for Testing, installed once per test process from the signed
/// manifest in `NOURA_TOOLCHAIN_TEST_MANIFEST`, into the cache that
/// `NOURA_BROWSER_TEST_CACHE` names, as orb-runtime's browser tests do.
pub fn chrome() -> PathBuf {
    static CHROME: OnceLock<PathBuf> = OnceLock::new();
    CHROME
        .get_or_init(|| {
            std::thread::spawn(|| {
                tokio::runtime::Runtime::new()
                    .unwrap()
                    .block_on(install_chrome())
            })
            .join()
            .unwrap()
        })
        .clone()
}

async fn install_chrome() -> PathBuf {
    use orb_runtime::toolchains::{ClientOptions, Tool, ToolchainClient};
    let folder = PathBuf::from(std::env::var("NOURA_TOOLCHAIN_TEST_MANIFEST").expect(
        "NOURA_TOOLCHAIN_TEST_MANIFEST names a folder with a signed manifest; see the toolchains workflow",
    ));
    let files: BTreeMap<String, Vec<u8>> = ["manifest.json", "manifest.json.minisig"]
        .iter()
        .map(|name| {
            (
                (*name).to_owned(),
                std::fs::read(folder.join(name)).unwrap(),
            )
        })
        .collect();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut line = String::new();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let _ = reader.read_line(&mut line);
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap_or(0) <= 2 {
                    break;
                }
            }
            let path = line.split_whitespace().nth(1).unwrap_or("/");
            let body = files
                .get(path.trim_start_matches('/'))
                .cloned()
                .unwrap_or_default();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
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
        manifest_url: format!("{base}/manifest.json"),
        signature_url: format!("{base}/manifest.json.minisig"),
        public_key: Some(std::fs::read_to_string(folder.join("manifest.pub")).unwrap()),
        allow_loopback_http: true,
        ..ClientOptions::default()
    };
    let client = ToolchainClient::open(&cache, options).unwrap();
    client.refresh().await.unwrap();
    client
        .open_run()
        .ensure(Tool::Chrome)
        .await
        .unwrap()
        .executable
}
