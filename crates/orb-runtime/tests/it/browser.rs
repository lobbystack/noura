//! The browser controller against Chrome for Testing, fixture sites on
//! loopback and the real egress proxy in browser mode. Nothing here
//! reaches the internet except `live_public_page`, which you run by hand.
//!
//! Each test needs Chrome from a signed manifest (`sites::chrome`), so
//! they're ignored in the main suite; the toolchains workflow runs them on
//! every platform with `--ignored`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use orb_runtime::browser::{
    Blocked, BrowserError, BrowserEvent, CREDENTIAL_STORE_ARGS, Control, Input, LiveOptions, Note,
    OrbBrowser, Reload, StorageState,
};
use serde_json::Value;

use crate::fixtures::FakeClock;
use crate::sites::{
    Body, FakeNet, Harness, Options, Response, Site, eval, kill, listening_ports, memory_of,
    process_tree, wait_until,
};

/// Made-up public addresses the fake resolver routes to fixture sites.
const SITE: &str = "151.101.1.1";
const SHOP: &str = "151.101.2.2";
const OTHER: &str = "151.101.3.3";

fn simple_site() -> Site {
    Site::start(|request| match request.path.as_str() {
        "/" => Response::html("<title>home</title><p>home</p>"),
        "/page" => Response::html("<title>page</title><p>page</p>"),
        _ => Response::status(404),
    })
}

async fn harness() -> Harness {
    Harness::start(Arc::new(FakeNet::default()), Options::default()).await
}

/// Waits for a note matching `wanted`, for up to 30 seconds, and returns
/// every note seen.
async fn wait_for_note(browser: &OrbBrowser, wanted: impl Fn(&Note) -> bool) -> Vec<Note> {
    let mut seen = Vec::new();
    for _ in 0..300 {
        seen.extend(browser.take_notes());
        if seen.iter().any(&wanted) {
            return seen;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("no such note; saw {seen:?}");
}

/// Chrome's executable and arguments, as the system reports them.
fn command_line(pid: u32) -> (std::path::PathBuf, Vec<String>) {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[sysinfo::Pid::from_u32(pid)]),
        true,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::Always)
            .with_exe(UpdateKind::Always),
    );
    let process = system.process(sysinfo::Pid::from_u32(pid)).unwrap();
    (
        process.exe().map(|exe| exe.to_owned()).unwrap_or_default(),
        process
            .cmd()
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect(),
    )
}

/// Chrome starts from the toolchain cache with the pipe, the proxy and
/// its own profile, and nothing in its process tree listens on a TCP
/// port, so no process on the machine can open a DevTools connection. A
/// Chrome started with a debugging port shows the check finds one.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn no_debugging_port() {
    let site = simple_site();
    let h = harness().await;
    h.host("site.test", SITE, &site);
    let tab = h.browser.open_tab("http://site.test/").await.unwrap();
    wait_until(&h.browser, tab, "document.title === 'home'").await;

    let pid = h.browser.chrome_pid().unwrap();
    let (exe, args) = command_line(pid);
    let chrome = crate::sites::chrome();
    assert_eq!(
        crate::support::real(&exe),
        crate::support::real(&chrome),
        "Chrome runs from the toolchain cache"
    );
    let expected = [
        "--remote-debugging-pipe".to_owned(),
        "--headless".to_owned(),
        format!("--proxy-server={}", h.pass.proxy_url()),
        format!("--user-data-dir={}", h.browser.profile().display()),
    ];
    let store = CREDENTIAL_STORE_ARGS.iter().map(|&arg| arg.to_owned());
    for flag in expected.into_iter().chain(store) {
        assert!(args.contains(&flag), "{flag} missing from {args:?}");
    }
    assert!(
        !args
            .iter()
            .any(|arg| arg.contains("remote-debugging-port") || arg.contains("no-sandbox")),
        "{args:?}"
    );

    let tree = process_tree(pid);
    assert!(tree.len() > 1, "Chrome runs helper processes: {tree:?}");
    let ports = listening_ports(&tree);
    assert!(ports.is_empty(), "Chrome listens on {ports:?}");
    assert!(!h.browser.profile().join("DevToolsActivePort").exists());

    // The check itself works: a Chrome with a port shows up.
    let profile = tempfile::tempdir().unwrap();
    let mut control = std::process::Command::new(&chrome)
        .args([
            "--headless",
            "--remote-debugging-port=0",
            "--no-first-run",
            &format!("--user-data-dir={}", profile.path().display()),
        ])
        .args(CREDENTIAL_STORE_ARGS)
        // An elevated runner's Chrome would otherwise relaunch itself.
        .args(
            cfg!(windows)
                .then_some("--disable-features=AutoDeElevate")
                .into_iter(),
        )
        .arg("about:blank")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let active = profile.path().join("DevToolsActivePort");
    let mut port = None;
    for _ in 0..300 {
        if let Ok(text) = std::fs::read_to_string(&active)
            && let Some(first) = text.lines().next()
            && let Ok(value) = first.parse::<u16>()
        {
            port = Some(value);
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let port = port.expect("a Chrome with a debugging port writes DevToolsActivePort");
    let mut found = Vec::new();
    for _ in 0..50 {
        found = listening_ports(&process_tree(control.id()));
        if found.contains(&port) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    for pid in process_tree(control.id()).into_iter().rev() {
        kill(pid);
    }
    let _ = control.wait();
    assert!(
        found.contains(&port),
        "the scan missed port {port}: {found:?}"
    );
}

/// Pages load through the proxy; an image or a fetch aimed at loopback,
/// the cloud metadata address or a private address gets nothing, and a
/// tab sent straight to loopback gets the proxy's refusal.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn private_addresses_fail() {
    let secret =
        Site::start(|_| Response::html("secret").header("Access-Control-Allow-Origin", "*"));
    let port = secret.address.port();
    let page = format!(
        r#"<title>probes</title>
<script>
window.results = {{}};
function probe(name, url) {{
  return fetch(url).then(r => r.text()).then(t => {{ results[name] = 'loaded:' + t.slice(0, 20); }}, () => {{ results[name] = 'failed'; }});
}}
function img(name, url) {{
  return new Promise(done => {{
    const i = new Image();
    i.onload = () => {{ results[name] = 'loaded'; done(); }};
    i.onerror = () => {{ results[name] = 'failed'; done(); }};
    i.src = url;
  }});
}}
Promise.all([
  probe('loopback', 'http://127.0.0.1:{port}/secret'),
  img('loopback-img', 'http://127.0.0.1:{port}/secret.png'),
  probe('localhost', 'http://localhost:{port}/secret'),
  probe('metadata', 'http://169.254.169.254/latest/meta-data/'),
  img('metadata-img', 'http://169.254.169.254/latest/meta-data/x.png'),
  probe('private', 'http://10.0.0.1/'),
  img('private-img', 'http://192.168.1.1/x.png'),
  probe('private-name', 'http://intranet.test/'),
  probe('public', '/ok'),
]).then(() => {{ window.done = true; }});
</script>"#
    );
    let site = Site::start(move |request| match request.path.as_str() {
        "/" => Response::html(page.clone()),
        "/ok" => Response::html("fine"),
        _ => Response::status(404),
    });
    let h = harness().await;
    h.host("site.test", SITE, &site);
    // A public name that resolves to a private address.
    h.net.name("intranet.test", "10.1.2.3");
    h.net.route("10.1.2.3", secret.address);

    let tab = h.browser.open_tab("http://site.test/").await.unwrap();
    wait_until(&h.browser, tab, "window.done === true").await;
    let results = eval(&h.browser, tab, "JSON.stringify(window.results)").await;
    let results: Value = serde_json::from_str(results.as_str().unwrap()).unwrap();
    println!("probes: {results}");
    assert_eq!(results["public"], "loaded:fine");
    for name in [
        "loopback",
        "loopback-img",
        "localhost",
        "metadata",
        "metadata-img",
        "private",
        "private-img",
        "private-name",
    ] {
        assert_eq!(results[name], "failed", "{name}: {results}");
    }

    // A tab sent to loopback gets the proxy's refusal, not the server.
    let direct = h
        .browser
        .open_tab(&format!("http://127.0.0.1:{port}/secret"))
        .await
        .unwrap();
    wait_until(
        &h.browser,
        direct,
        "document.body && document.body.innerText.includes('Noura blocked')",
    )
    .await;
    assert!(
        secret.requests().is_empty(),
        "the loopback server heard {:?}",
        secret.requests()
    );
    let refused: Vec<String> = h
        .pass
        .network_use()
        .refusals()
        .map(|attempt| attempt.host.clone())
        .collect();
    println!("refused: {refused:?}");
    for host in ["127.0.0.1", "intranet.test"] {
        assert!(
            refused.iter().any(|h| h == host),
            "{host} not in {refused:?}"
        );
    }
}

fn shop() -> Site {
    Site::start(|request| {
        match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/login") => Response::html(
            "<title>login</title><form method=post action=/login><input name=user value=ada><button>Sign in</button></form>",
        ),
        ("POST", "/login") => Response::status(303)
            .header("Location", "/account")
            .header("Set-Cookie", "sid=s3cret-session; HttpOnly; Path=/"),
        ("GET", "/account") => {
            let signed_in = request.cookie("sid").as_deref() == Some("s3cret-session");
            Response::html(format!(
                "<title>account</title><p id=cookie>{}</p><p id=theme></p>\
                 <script>document.getElementById('theme').textContent = localStorage.getItem('theme') || 'none'</script>",
                if signed_in { "signed in" } else { "signed out" }
            ))
        }
        ("GET", "/prefs") => Response::html(
            "<title>prefs</title><script>localStorage.setItem('theme', 'dark'); document.title = 'saved'</script>",
        )
        .header("Set-Cookie", "seen=1; Path=/"),
        _ => Response::status(404),
    }
    })
}

/// A sign-in exported from one device's browser and imported into a fresh
/// profile on another keeps its HttpOnly session cookie, local storage and
/// open tabs. The controller reports the sign-in's cookie change.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn state_round_trips() {
    let shop = shop();
    let other = simple_site();
    let net = Arc::new(FakeNet::default());
    let a = Harness::start(net.clone(), Options::default()).await;
    a.host("shop.test", SHOP, &shop);
    a.host("other.test", OTHER, &other);
    let mut events = a.browser.events();

    let tab = a.browser.open_tab("http://shop.test/login").await.unwrap();
    wait_until(&a.browser, tab, "document.title === 'login'").await;
    eval(&a.browser, tab, "document.forms[0].submit()").await;
    wait_until(
        &a.browser,
        tab,
        "document.title === 'account' && document.getElementById('cookie').textContent === 'signed in'",
    )
    .await;
    let changed = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(BrowserEvent::CookiesChanged { host }) = events.recv().await {
                return host;
            }
        }
    })
    .await
    .expect("a cookie change after the sign-in");
    assert_eq!(changed, "shop.test");

    a.browser
        .navigate(tab, "http://shop.test/prefs")
        .await
        .unwrap();
    wait_until(&a.browser, tab, "document.title === 'saved'").await;
    a.browser
        .navigate(tab, "http://shop.test/account")
        .await
        .unwrap();
    wait_until(
        &a.browser,
        tab,
        "document.getElementById('theme').textContent === 'dark'",
    )
    .await;
    // A cookie set without a form submission isn't reported.
    tokio::time::sleep(Duration::from_secs(1)).await;
    while let Ok(event) = events.try_recv() {
        assert!(
            !matches!(event, BrowserEvent::CookiesChanged { .. }),
            "{event:?}"
        );
    }
    let second = a.browser.open_tab("http://other.test/page").await.unwrap();
    wait_until(&a.browser, second, "document.title === 'page'").await;

    let state = a.browser.export_state().await.unwrap();
    let sid = state
        .cookies
        .iter()
        .find(|cookie| cookie.name == "sid")
        .expect("the session cookie");
    assert!(sid.http_only);
    assert_eq!(sid.value, "s3cret-session");
    assert_eq!(sid.expires, -1.0, "a session cookie");
    let shop_storage = state
        .origins
        .iter()
        .find(|origin| origin.origin == "http://shop.test")
        .expect("shop.test's local storage");
    assert!(
        shop_storage
            .local_storage
            .iter()
            .any(|item| item.name == "theme" && item.value == "dark")
    );
    assert_eq!(
        state.tabs,
        ["http://shop.test/account", "http://other.test/page"]
    );
    assert!(
        !format!("{state:?}").contains("s3cret"),
        "Debug prints no cookie value"
    );

    // The blob travels as bytes.
    let bytes = serde_json::to_vec(&state).unwrap();
    let carried: StorageState = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(carried, state);

    // Another device: a fresh profile, the same sites.
    let b = Harness::start(
        net,
        Options {
            orb_id: "orb-b",
            ..Options::default()
        },
    )
    .await;
    b.browser.import_state(&carried).await.unwrap();
    let tabs = b.browser.tabs().await.unwrap();
    let urls: Vec<&str> = tabs.iter().map(|tab| tab.url.as_str()).collect();
    assert_eq!(urls, ["http://shop.test/account", "http://other.test/page"]);
    let account = tabs[0].id;
    wait_until(
        &b.browser,
        account,
        "document.title === 'account' && document.getElementById('cookie').textContent === 'signed in' && document.getElementById('theme').textContent === 'dark'",
    )
    .await;
    wait_until(&b.browser, tabs[1].id, "document.title === 'page'").await;
    // The import reached no server but the tabs' own: the storage page
    // answered locally.
    assert!(
        shop.requests()
            .iter()
            .all(|request| request.path != "/" || request.method != "GET"),
        "{:?}",
        shop.requests()
    );
}

fn live_site() -> Site {
    Site::start(|request| match request.path.as_str() {
        "/live" => Response::html(
            r#"<title>live</title>
<style>body{margin:0} #b{position:absolute;left:20px;top:20px;width:200px;height:60px}
#f{position:absolute;left:20px;top:120px;width:300px;height:40px} #n{position:absolute;left:20px;top:200px}</style>
<button id=b onclick="window.clicks = (window.clicks || 0) + 1">Press</button>
<input id=f>
<div id=n>0</div>
<script>let i = 0; (function tick() { document.getElementById('n').textContent = ++i; requestAnimationFrame(tick); })();</script>"#,
        ),
        _ => Response::status(404),
    })
}

/// Screencast frames arrive at the requested rate, input from a takeover
/// clicks and types in the page, and the model's calls wait until you hand
/// control back.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn live_view_and_takeover() {
    let site = live_site();
    let h = harness().await;
    h.host("site.test", SITE, &site);
    let tab = h.browser.open_tab("http://site.test/live").await.unwrap();
    wait_until(
        &h.browser,
        tab,
        "Number(document.getElementById('n').textContent) > 10",
    )
    .await;

    let fps = 5;
    let mut live = h
        .browser
        .live_view(LiveOptions {
            max_fps: fps,
            ..LiveOptions::default()
        })
        .await
        .unwrap();
    let first = tokio::time::timeout(Duration::from_secs(20), live.next_frame())
        .await
        .expect("a first frame")
        .unwrap();
    assert_eq!(&first.jpeg[..2], &[0xff, 0xd8], "a JPEG");
    assert_eq!(first.tab, tab);
    // Windows keeps room for a scrollbar.
    assert!(
        (1200.0..=1280.0).contains(&first.viewport_width),
        "{}",
        first.viewport_width
    );
    assert!(first.address.ends_with("/live"), "{}", first.address);
    let window = Duration::from_secs(4);
    let started = std::time::Instant::now();
    let mut frames = 0u32;
    while started.elapsed() < window {
        if tokio::time::timeout(window.saturating_sub(started.elapsed()), live.next_frame())
            .await
            .is_ok()
        {
            frames += 1;
        }
    }
    let expected = fps * window.as_secs() as u32;
    println!("{frames} frames in {window:?} at {fps} fps requested");
    assert!(
        frames >= expected / 2 && frames <= expected + expected / 4 + 1,
        "{frames} frames, {expected} expected"
    );

    // You take over: the model's call waits.
    let takeover = h.browser.take_over().unwrap();
    assert_eq!(h.browser.control(), Control::You);
    assert!(matches!(
        h.browser.take_over(),
        Err(BrowserError::AlreadyTakenOver)
    ));
    let waiting = {
        let browser = &h.browser;
        async move { browser.tabs().await }
    };
    tokio::pin!(waiting);
    assert!(
        tokio::time::timeout(Duration::from_millis(500), &mut waiting)
            .await
            .is_err(),
        "the model's call waits while you have control"
    );
    for input in Input::click(120.0, 50.0) {
        takeover.input(input).await.unwrap();
    }
    for input in Input::click(100.0, 140.0) {
        takeover.input(input).await.unwrap();
    }
    takeover.input(Input::Text("hello".into())).await.unwrap();
    // Frames keep coming while you drive, and say who drives.
    next_frame_where(&mut live, |frame| frame.control == Control::You).await;
    drop(takeover);
    let tabs = tokio::time::timeout(Duration::from_secs(10), waiting)
        .await
        .expect("the model's call runs once you hand back control")
        .unwrap();
    assert_eq!(tabs.len(), 1);
    assert_eq!(h.browser.control(), Control::Orb);
    assert_eq!(eval(&h.browser, tab, "window.clicks").await, 1);
    assert_eq!(
        eval(&h.browser, tab, "document.getElementById('f').value").await,
        "hello"
    );

    // The model's own clicks move the Orb's cursor in the frames.
    for input in Input::click(120.0, 50.0) {
        h.browser.input(tab, input).await.unwrap();
    }
    assert_eq!(eval(&h.browser, tab, "window.clicks").await, 2);
    // Frames queued before the click may still carry no cursor.
    next_frame_where(&mut live, |frame| frame.orb_cursor == Some((120.0, 50.0))).await;
    let (bytes, processes) = memory_of(&process_tree(h.browser.chrome_pid().unwrap()));
    println!(
        "Chrome with one animated tab: {} MB resident over {processes} processes",
        bytes / (1024 * 1024)
    );
}

/// Reads frames until one matches, for up to 10 seconds.
async fn next_frame_where(
    live: &mut orb_runtime::browser::LiveView,
    wanted: impl Fn(&orb_runtime::browser::Frame) -> bool,
) {
    let found = tokio::time::timeout(Duration::from_secs(10), async {
        while let Some(frame) = live.next_frame().await {
            if wanted(&frame) {
                return;
            }
        }
        panic!("the live view ended");
    })
    .await;
    assert!(found.is_ok(), "no matching frame");
}

fn files_site() -> Site {
    let report = vec![b'r'; 2 * 1024 * 1024];
    Site::start(move |request| match request.path.as_str() {
        "/" => Response::html(
            "<title>files</title>\
             <a id=report href=/report.csv>report</a>\
             <a id=huge href=/huge.bin>huge</a>\
             <a id=stream href=/stream.bin>stream</a>",
        ),
        "/report.csv" => Response {
            status: 200,
            headers: vec![
                ("Content-Type".into(), "text/csv".into()),
                (
                    "Content-Disposition".into(),
                    "attachment; filename=\"report.csv\"".into(),
                ),
            ],
            body: Body::Bytes(report.clone()),
        },
        "/huge.bin" => Response {
            status: 200,
            headers: vec![
                ("Content-Type".into(), "application/octet-stream".into()),
                (
                    "Content-Disposition".into(),
                    "attachment; filename=\"huge.bin\"".into(),
                ),
            ],
            body: Body::Stalls {
                length: 600 * 1024 * 1024,
            },
        },
        "/stream.bin" => Response {
            status: 200,
            headers: vec![
                ("Content-Type".into(), "application/octet-stream".into()),
                (
                    "Content-Disposition".into(),
                    "attachment; filename=\"stream.bin\"".into(),
                ),
            ],
            body: Body::Chunks {
                size: 64 * 1024,
                count: 48,
            },
        },
        _ => Response::status(404),
    })
}

fn downloads_folder(h: &Harness) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(h.folders.scratch().join("downloads"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A download lands in the run's scratch folder under its own name; one
/// that says it's past 500 MB is cancelled with a reason, as is one that
/// streams past the limit without saying.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn downloads() {
    let site = files_site();
    let h = harness().await;
    h.host("files.test", SITE, &site);
    let tab = h.browser.open_tab("http://files.test/").await.unwrap();
    wait_until(&h.browser, tab, "document.title === 'files'").await;

    eval(&h.browser, tab, "document.getElementById('report').click()").await;
    let notes = wait_for_note(&h.browser, |note| {
        matches!(note, Note::DownloadFinished { .. })
    })
    .await;
    let Some(Note::DownloadFinished { path, bytes }) = notes
        .iter()
        .find(|note| matches!(note, Note::DownloadFinished { .. }))
    else {
        unreachable!()
    };
    assert_eq!(
        path,
        &h.folders.scratch().join("downloads").join("report.csv")
    );
    assert_eq!(*bytes, 2 * 1024 * 1024);
    assert_eq!(std::fs::metadata(path).unwrap().len(), 2 * 1024 * 1024);

    eval(&h.browser, tab, "document.getElementById('huge').click()").await;
    let notes = wait_for_note(&h.browser, |note| {
        matches!(note, Note::DownloadCancelled { .. })
    })
    .await;
    let Some(Note::DownloadCancelled { name, reason }) = notes
        .iter()
        .find(|note| matches!(note, Note::DownloadCancelled { .. }))
    else {
        unreachable!()
    };
    assert_eq!(name, "huge.bin");
    assert!(reason.contains("500 MB"), "{reason}");
    for _ in 0..50 {
        if downloads_folder(&h) == ["report.csv"] {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(downloads_folder(&h), ["report.csv"]);

    // A smaller limit, and a download that never says its size.
    let small = Harness::start(
        Arc::new(FakeNet::default()),
        Options {
            orb_id: "orb-small",
            config: Box::new(|config| config.max_download = 1024 * 1024),
        },
    )
    .await;
    small.host("files.test", SITE, &site);
    let tab = small.browser.open_tab("http://files.test/").await.unwrap();
    wait_until(&small.browser, tab, "document.title === 'files'").await;
    eval(
        &small.browser,
        tab,
        "document.getElementById('stream').click()",
    )
    .await;
    let notes = wait_for_note(&small.browser, |note| {
        matches!(note, Note::DownloadCancelled { .. })
    })
    .await;
    assert!(
        notes.iter().any(|note| matches!(note, Note::DownloadCancelled { name, reason } if name == "stream.bin" && reason.contains("1 MB"))),
        "{notes:?}"
    );
}

/// Killing Chrome mid-run: the next call starts it again with the same
/// profile, reopens the tab under the same number, and says the page
/// reloaded.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn recovers_from_a_crash() {
    let site = simple_site();
    let h = harness().await;
    h.host("site.test", SITE, &site);
    let mut events = h.browser.events();
    let tab = h.browser.open_tab("http://site.test/page").await.unwrap();
    wait_until(&h.browser, tab, "document.title === 'page'").await;
    h.browser.take_notes();

    let before = h.browser.chrome_pid().unwrap();
    kill(before);
    for _ in 0..100 {
        if !h.browser.is_running() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(!h.browser.is_running());
    let crashed = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(BrowserEvent::Crashed) = events.recv().await {
                return;
            }
        }
    })
    .await;
    assert!(crashed.is_ok(), "the controller reports the crash");

    let tabs = h.browser.tabs().await.unwrap();
    let after = h.browser.chrome_pid().unwrap();
    assert_ne!(before, after);
    assert_eq!(tabs.len(), 1);
    assert_eq!(tabs[0].id, tab);
    assert_eq!(tabs[0].url, "http://site.test/page");
    assert_eq!(
        h.browser.take_notes(),
        [Note::Reloaded {
            reason: Reload::Crashed
        }]
    );
    wait_until(&h.browser, tab, "document.title === 'page'").await;
    let (_, args) = command_line(after);
    assert!(
        args.contains(&format!(
            "--user-data-dir={}",
            h.browser.profile().display()
        )),
        "{args:?}"
    );
}

/// Chrome closes after 5 idle minutes on a fake clock, and every one of
/// its processes goes. While you have control it stays. The next call
/// starts it again with the tabs.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn closes_when_idle() {
    let site = simple_site();
    let clock = FakeClock::new();
    let config_clock = clock.clone();
    let h = Harness::start(
        Arc::new(FakeNet::default()),
        Options {
            config: Box::new(move |config| {
                config.clock = Arc::new(config_clock);
                config.idle_check_every = Duration::from_millis(50);
            }),
            ..Options::default()
        },
    )
    .await;
    h.host("site.test", SITE, &site);
    let tab = h.browser.open_tab("http://site.test/page").await.unwrap();
    wait_until(&h.browser, tab, "document.title === 'page'").await;
    let tree = process_tree(h.browser.chrome_pid().unwrap());
    let (bytes, processes) = memory_of(&tree);
    println!(
        "Chrome with one simple tab: {} MB resident over {processes} processes",
        bytes / (1024 * 1024)
    );
    assert!(bytes > 0);

    // You hold control: no idle close.
    let takeover = h.browser.take_over().unwrap();
    clock.advance(Duration::from_secs(10 * 60));
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(h.browser.is_running());
    drop(takeover);

    clock.advance(Duration::from_secs(4 * 60));
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(h.browser.is_running(), "4 minutes isn't idle enough");
    clock.advance(Duration::from_secs(61));
    for _ in 0..200 {
        if !h.browser.is_running() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        !h.browser.is_running(),
        "Chrome closes after 5 idle minutes"
    );
    let mut left = usize::MAX;
    for _ in 0..100 {
        left = memory_of(&tree).1;
        if left == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(left, 0, "every Chrome process is gone");
    assert_eq!(h.browser.open_addresses(), ["http://site.test/page"]);

    let tabs = h.browser.tabs().await.unwrap();
    assert!(h.browser.is_running());
    assert_eq!(tabs[0].id, tab);
    assert_eq!(
        h.browser.take_notes(),
        [Note::Reloaded {
            reason: Reload::Idle
        }]
    );
    wait_until(&h.browser, tab, "document.title === 'page'").await;
}

/// The controller opens web pages only: Chrome's own pages, files and
/// other schemes stay shut, and the model's raw calls can't navigate or
/// reach the browser around it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn blocked_addresses() {
    let site = simple_site();
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), "file-secret").unwrap();
    let file_url = url::Url::from_file_path(crate::support::real(file.path())).unwrap();
    let h = harness().await;
    h.host("site.test", SITE, &site);

    for (url, reason) in [
        ("chrome://version", Blocked::Scheme),
        (
            "devtools://devtools/bundled/inspector.html",
            Blocked::Scheme,
        ),
        ("view-source:http://site.test/", Blocked::Scheme),
        ("javascript:alert(1)", Blocked::Scheme),
        ("data:text/html,hi", Blocked::Scheme),
        (file_url.as_str(), Blocked::File),
    ] {
        match h.browser.open_tab(url).await {
            Err(BrowserError::Blocked { reason: got, .. }) => assert_eq!(got, reason, "{url}"),
            other => panic!("{url}: {other:?}"),
        }
    }
    let tab = h.browser.open_tab("http://site.test/").await.unwrap();
    wait_until(&h.browser, tab, "document.title === 'home'").await;
    assert!(matches!(
        h.browser.navigate(tab, file_url.as_str()).await,
        Err(BrowserError::Blocked {
            reason: Blocked::File,
            ..
        })
    ));
    // A page can't send itself to a file or to Chrome's own pages either.
    eval(&h.browser, tab, &format!("location.href = '{file_url}'")).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(eval(&h.browser, tab, "document.title").await, "home");
    for (method, params) in [
        (
            "Target.createTarget",
            serde_json::json!({"url": "chrome://version"}),
        ),
        (
            "Page.navigate",
            serde_json::json!({"url": "chrome://version"}),
        ),
        ("Browser.close", serde_json::json!({})),
        ("Storage.getCookies", serde_json::json!({})),
        ("Network.loadNetworkResource", serde_json::json!({})),
    ] {
        assert!(
            matches!(
                h.browser.call(tab, method, params).await,
                Err(BrowserError::Refused(_))
            ),
            "{method}"
        );
    }
}

/// Chrome never asks for the keychain: on macOS and Linux it runs with
/// the flags that keep it out, and the profile it writes, cookies
/// included, stays readable by you alone. On Windows the app data's
/// inherited ACL leaves out every broad group.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn profile_stays_private() {
    let shop = shop();
    let h = harness().await;
    h.host("shop.test", SHOP, &shop);
    let tab = h.browser.open_tab("http://shop.test/login").await.unwrap();
    wait_until(&h.browser, tab, "document.title === 'login'").await;
    eval(&h.browser, tab, "document.forms[0].submit()").await;
    wait_until(&h.browser, tab, "document.title === 'account'").await;
    h.browser
        .navigate(tab, "http://shop.test/prefs")
        .await
        .unwrap();
    wait_until(&h.browser, tab, "document.title === 'saved'").await;
    let (_, args) = command_line(h.browser.chrome_pid().unwrap());
    for flag in CREDENTIAL_STORE_ARGS {
        assert!(
            args.iter().any(|arg| arg == flag),
            "{flag} missing from {args:?}"
        );
    }
    // Closing writes the cookies and local storage to disk.
    h.browser.close().await;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let orb = h.browser.profile().parent().unwrap().to_owned();
        let mode =
            |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(orb.parent().unwrap()), 0o700, "orbs/");
        assert_eq!(mode(&orb), 0o700, "orbs/<orb-id>");
        let mut files = 0;
        let mut pending = vec![h.browser.profile().to_owned()];
        while let Some(folder) = pending.pop() {
            assert_eq!(mode(&folder) & 0o077, 0, "{}", folder.display());
            for entry in std::fs::read_dir(&folder).unwrap().flatten() {
                let kind = entry.file_type().unwrap();
                if kind.is_dir() {
                    pending.push(entry.path());
                } else if kind.is_file() {
                    files += 1;
                    assert_eq!(
                        mode(&entry.path()) & 0o077,
                        0,
                        "{} is readable by others",
                        entry.path().display()
                    );
                }
            }
        }
        assert!(files > 10, "Chrome wrote its profile: {files} files");
        assert!(
            ["Default/Cookies", "Default/Network/Cookies"]
                .iter()
                .any(|cookies| h.browser.profile().join(cookies).is_file()),
            "the cookie store is on disk"
        );
    }
    #[cfg(windows)]
    {
        let output = std::process::Command::new("icacls")
            .arg(h.browser.profile())
            .output()
            .unwrap();
        let acl = String::from_utf8_lossy(&output.stdout).to_lowercase();
        println!("{acl}");
        for broad in ["everyone", "builtin\\users", "authenticated users"] {
            assert!(!acl.contains(broad), "{broad} can read the profile: {acl}");
        }
    }
}

/// A real public page through the system's own network. Run by hand:
/// `cargo test -p orb-runtime --test it browser::live_public_page -- --ignored`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "reaches the public internet; run by hand"]
async fn live_public_page() {
    use local_core::egress_proxy::{EgressProxy, ProxyOptions, RunNetwork};
    use orb_runtime::browser::{BrowserConfig, BrowserRun};
    let proxy = EgressProxy::new(ProxyOptions::default()).unwrap();
    let run = proxy.open_run(RunNetwork {
        network: Vec::new(),
        ask: Arc::new(|_| {}),
    });
    let pass = run.open_browser().unwrap();
    let app_data = crate::support::app_data();
    let folders = orb_runtime::RunFolders::create(&app_data.path, "live").unwrap();
    let browser = OrbBrowser::open(BrowserConfig::new(&app_data.path, "live")).unwrap();
    browser
        .use_run(BrowserRun {
            run_id: "live".into(),
            chrome: crate::sites::chrome(),
            proxy_url: pass.proxy_url(),
            scratch: folders.scratch().to_owned(),
        })
        .await
        .unwrap();
    let tab = browser.open_tab("https://example.com/").await.unwrap();
    wait_until(&browser, tab, "document.title.includes('Example Domain')").await;
    let state = browser.export_state().await.unwrap();
    println!("example.com: {:?}; reached {:?}", state, pass.network_use());
}

/// A second Chrome build to restart on: a copy of the installed one under
/// another path. Files are hard-linked when the disk allows it, so the
/// copy takes little room and time.
fn second_build() -> PathBuf {
    let executable = crate::sites::chrome();
    let folder = crate::sites::chrome_folder();
    let relative = executable.strip_prefix(&folder).unwrap().to_owned();
    let target = crate::support::app_data().path.join("chrome-b");
    clone_tree(&folder, &target);
    target.join(relative)
}

fn clone_tree(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        let dest = to.join(entry.file_name());
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            clone_tree(&path, &dest);
        } else if kind.is_file() {
            if std::fs::hard_link(&path, &dest).is_err() {
                std::fs::copy(&path, &dest).unwrap();
            }
        } else if kind.is_symlink() {
            #[cfg(unix)]
            {
                let target = std::fs::read_link(&path).unwrap();
                let _ = std::os::unix::fs::symlink(target, &dest);
            }
        }
    }
}

fn floor_run(h: &Harness, chrome: PathBuf) -> orb_runtime::browser::BrowserRun {
    orb_runtime::browser::BrowserRun {
        run_id: "run-1".into(),
        chrome,
        proxy_url: h.pass.proxy_url(),
        scratch: h.folders.scratch().to_owned(),
    }
}

/// A browser below `min_chrome` restarts on the new build at a step
/// boundary, keeps its sign-ins and tabs, and the run goes on.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn restarts_below_the_floor() {
    let shop = shop();
    let other = simple_site();
    let h = harness().await;
    h.host("shop.test", SHOP, &shop);
    h.host("other.test", OTHER, &other);
    let tab = h.browser.open_tab("http://shop.test/login").await.unwrap();
    wait_until(&h.browser, tab, "document.title === 'login'").await;
    eval(&h.browser, tab, "document.forms[0].submit()").await;
    wait_until(
        &h.browser,
        tab,
        "document.title === 'account' && document.getElementById('cookie').textContent === 'signed in'",
    )
    .await;
    h.browser
        .navigate(tab, "http://shop.test/prefs")
        .await
        .unwrap();
    wait_until(&h.browser, tab, "document.title === 'saved'").await;
    h.browser
        .navigate(tab, "http://shop.test/account")
        .await
        .unwrap();
    wait_until(
        &h.browser,
        tab,
        "document.getElementById('theme').textContent === 'dark'",
    )
    .await;
    let second = h.browser.open_tab("http://other.test/page").await.unwrap();
    wait_until(&h.browser, second, "document.title === 'page'").await;
    let before = h.browser.version().expect("a running Chrome");
    let pid = h.browser.chrome_pid().unwrap();

    // A floor newer than the running build, with a second build to move to.
    let build = second_build();
    let restarted = h
        .browser
        .restart_below_floor("999.0.0.0", floor_run(&h, build.clone()))
        .await
        .unwrap();
    assert!(restarted);
    assert_ne!(h.browser.chrome_pid().unwrap(), pid);
    assert_eq!(h.browser.version().as_deref(), Some(before.as_str()));

    // The tabs and the sign-in survived the restart.
    let tabs = h.browser.tabs().await.unwrap();
    let urls: Vec<&str> = tabs.iter().map(|tab| tab.url.as_str()).collect();
    assert_eq!(urls, ["http://shop.test/account", "http://other.test/page"]);
    wait_until(
        &h.browser,
        tabs[0].id,
        "document.title === 'account' && document.getElementById('cookie').textContent === 'signed in' && document.getElementById('theme').textContent === 'dark'",
    )
    .await;
    wait_until(&h.browser, tabs[1].id, "document.title === 'page'").await;
    // Once on the new build, later step boundaries leave it alone.
    let again = h
        .browser
        .restart_below_floor("999.0.0.0", floor_run(&h, build))
        .await
        .unwrap();
    assert!(!again);
}

/// A browser at or above `min_chrome` keeps running until its run ends,
/// even when a newer build waits for the next run.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn keeps_running_above_the_floor() {
    let site = simple_site();
    let h = harness().await;
    h.host("site.test", SITE, &site);
    let tab = h.browser.open_tab("http://site.test/").await.unwrap();
    wait_until(&h.browser, tab, "document.title === 'home'").await;
    let version = h.browser.version().expect("a running Chrome");
    assert!(!h.browser.below_floor("1.0.0.0"));
    assert!(!h.browser.below_floor(&version));
    let pid = h.browser.chrome_pid().unwrap();
    let restarted = h
        .browser
        .restart_below_floor("1.0.0.0", floor_run(&h, second_build()))
        .await
        .unwrap();
    assert!(!restarted);
    assert_eq!(h.browser.chrome_pid().unwrap(), pid);
    // The next run's build takes over when that run starts.
    h.browser
        .use_run(floor_run(&h, second_build()))
        .await
        .unwrap();
    let next = h.browser.open_tab("http://site.test/page").await.unwrap();
    wait_until(&h.browser, next, "document.title === 'page'").await;
    assert_ne!(h.browser.chrome_pid().unwrap(), pid);
}
