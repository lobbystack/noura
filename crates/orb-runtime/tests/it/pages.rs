//! The browser tools' page layer (ticket 27) against Chrome for Testing
//! and fixture sites on loopback: snapshots and their references,
//! actions, sensitive fields and screenshots. Like the controller's
//! tests, these need Chrome from a signed manifest, so they're ignored in
//! the main suite and the toolchains workflow runs them.

use std::sync::Arc;

use orb_runtime::browser::{
    Action, Direction, PageError, PageTools, Pages, Sensitive, SnapshotOptions,
};

use crate::sites::{FakeNet, Harness, Options, Response, Site, eval};

const SHOP: &str = "151.101.2.2";

async fn harness() -> (Harness, PageTools) {
    let h = Harness::start(Arc::new(FakeNet::default()), Options::default()).await;
    let pages = PageTools::new(h.browser.clone());
    (h, pages)
}

fn shop() -> Site {
    Site::start(|request| match request.path.as_str() {
        "/" => Response::html(
            r#"<title>Shop</title>
<h1>Shop</h1>
<button id=b onclick="this.textContent = 'Added'; document.getElementById('n').textContent = 'Cart: 1'">Add to cart</button>
<p id=n>Cart: 0</p>
<a href="/next">Next page</a>
<div onclick="document.title = 'clicked'" style="cursor:pointer">Fancy</div>
<label>Size <select id=size><option value=s>Small</option><option value=m>Medium</option></select></label>
<form action="/search"><label>Search <input name=q></label></form>"#,
        ),
        "/next" => Response::html("<title>Next</title><p>Second page</p>"),
        path if path.starts_with("/search") => Response::html(format!(
            "<title>Results</title><p>You searched {}</p>",
            path.split("q=").nth(1).unwrap_or_default()
        )),
        "/table" => Response::html(
            r#"<title>Table</title><table id=t><tr><th>Plant</th><th>Sun</th></tr></table>
<script>setTimeout(() => { for (const [p, s] of [['Tomato', '6 hours'], ['Basil', '4 hours']]) {
  const row = document.createElement('tr'); row.innerHTML = '<td>' + p + '</td><td>' + s + '</td>';
  document.getElementById('t').appendChild(row); } }, 300);</script>"#,
        ),
        "/many" => {
            let links: String = (0..5000)
                .map(|n| format!("<li><a href='/item/{n}'>Item {n}</a></li>"))
                .collect();
            Response::html(format!("<title>Many</title><h1>Many</h1><ul>{links}</ul>"))
        }
        "/login" => Response::html(
            r#"<title>Sign in</title>
<style>body{margin:0} input{display:block;width:300px;height:30px;margin:10px}</style>
<label>Email <input id=email value="ada@shop.test"></label>
<label>Password <input id=pw type=password value="SECRET-PASSWORD-1"></label>
<label>Card <input id=card autocomplete="cc-number" value="4111111111111111"></label>
<label>Code <input id=code autocomplete="one-time-code" value="SECRET-CODE-9"></label>
<button>Sign in</button>"#,
        ),
        _ => Response::status(404),
    })
}

fn find<'a>(snapshot: &'a orb_runtime::browser::Snapshot, role: &str, name: &str) -> &'a str {
    snapshot
        .refs
        .iter()
        .find(|reference| reference.role == role && reference.name.contains(name))
        .unwrap_or_else(|| panic!("no {role} {name:?} in\n{}", snapshot.text))
        .id
        .as_str()
}

/// References name the same element in later snapshots of the same
/// document, and fail as stale once the page or the element changes.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn references() {
    let site = shop();
    let (h, pages) = harness().await;
    h.host("shop.test", SHOP, &site);
    let page = pages.open("http://shop.test/", false).await.unwrap();
    assert_eq!(page.title, "Shop");
    let first = pages.snapshot(SnapshotOptions::default()).await.unwrap();
    let again = pages.snapshot(SnapshotOptions::default()).await.unwrap();
    assert_eq!(first.refs, again.refs);
    let fancy = find(&first, "generic", "Fancy").to_owned();
    pages
        .act(
            Action::Click {
                reference: fancy.clone(),
            },
            Some("shop.test".into()),
        )
        .await
        .unwrap();
    assert_eq!(
        eval(&h.browser, page.tab, "document.title").await,
        "clicked"
    );
    // The button's label changes when clicked: its reference no longer
    // names what the model saw.
    let button = find(&first, "button", "Add to cart").to_owned();
    pages
        .act(
            Action::Click {
                reference: button.clone(),
            },
            None,
        )
        .await
        .unwrap();
    let changed = pages
        .act(Action::Click { reference: button }, None)
        .await
        .unwrap_err();
    assert_eq!(changed.code(), "stale_ref", "{changed:?}");
    assert!(changed.message().contains("Take a new snapshot"));
    // A navigation retires every reference of the old page.
    let link = find(&first, "link", "Next page").to_owned();
    let acted = pages
        .act(Action::Click { reference: link }, None)
        .await
        .unwrap();
    assert!(acted.navigated);
    assert_eq!(acted.page.title, "Next");
    let gone = pages
        .act(Action::Click { reference: fancy }, None)
        .await
        .unwrap_err();
    assert_eq!(gone.code(), "stale_ref");
    let unknown = pages
        .act(
            Action::Click {
                reference: "e9999".into(),
            },
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(unknown.code(), "unknown_ref");
    // An action approved for one site refuses a page on another.
    let moved = pages
        .act(Action::Back, Some("elsewhere.test".into()))
        .await
        .unwrap_err();
    assert_eq!(moved.code(), "page_changed");
    let back = pages.act(Action::Back, None).await.unwrap();
    assert_eq!(back.page.url, "http://shop.test/");
}

/// Typing, a submit, a list and a table a script draws after load.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn forms_and_tables() {
    let site = shop();
    let (h, pages) = harness().await;
    h.host("shop.test", SHOP, &site);
    pages.open("http://shop.test/", false).await.unwrap();
    let snapshot = pages.snapshot(SnapshotOptions::default()).await.unwrap();
    let size = find(&snapshot, "combobox", "Size").to_owned();
    let picked = pages
        .act(
            Action::Select {
                reference: size.clone(),
                value: "Medium".into(),
            },
            None,
        )
        .await
        .unwrap();
    assert_eq!(picked.selected.as_deref(), Some("Medium"));
    let missing = pages
        .act(
            Action::Select {
                reference: size,
                value: "Huge".into(),
            },
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(missing.code(), "no_option");
    assert!(missing.message().contains("Small"), "{}", missing.message());
    let search = find(&snapshot, "textbox", "Search").to_owned();
    let typed = pages
        .act(
            Action::Type {
                reference: search,
                text: "tomatoes".into(),
                submit: true,
            },
            None,
        )
        .await
        .unwrap();
    assert!(typed.navigated);
    assert_eq!(typed.page.title, "Results");
    pages.open("http://shop.test/table", true).await.unwrap();
    let table = pages.snapshot(SnapshotOptions::default()).await.unwrap();
    assert!(table.text.contains("Basil"), "{}", table.text);
    assert!(table.text.contains("4 hours"), "{}", table.text);
    pages
        .act(
            Action::Scroll {
                direction: Direction::Down,
                reference: None,
            },
            None,
        )
        .await
        .unwrap();
    let tabs = pages.tabs().await.unwrap();
    assert_eq!(tabs.len(), 2);
    assert!(tabs[1].active);
}

/// A page with 5,000 links stays under the cap and says what it left
/// out; `interactive_only` keeps what the model can act on.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn snapshot_cap() {
    let site = shop();
    let (h, pages) = harness().await;
    h.host("shop.test", SHOP, &site);
    pages.open("http://shop.test/many", false).await.unwrap();
    let full = pages.snapshot(SnapshotOptions::default()).await.unwrap();
    assert!(full.text.len() <= 81_000, "{}", full.text.len());
    assert!(full.left_out > 0);
    assert!(
        full.text.contains("It left out"),
        "{}",
        &full.text[full.text.len() - 300..]
    );
    let only = pages
        .snapshot(SnapshotOptions {
            interactive_only: true,
            max_chars: None,
        })
        .await
        .unwrap();
    assert!(!only.text.contains("heading"));
    assert!(only.refs.iter().all(|reference| reference.role == "link"));
}

/// Password, card and one-time-code values never reach a snapshot, the
/// model can't type into those fields or send keys to them, and a
/// screenshot blacks them out.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn sensitive_fields() {
    let site = shop();
    let (h, pages) = harness().await;
    h.host("shop.test", SHOP, &site);
    let page = pages.open("http://shop.test/login", false).await.unwrap();
    let snapshot = pages.snapshot(SnapshotOptions::default()).await.unwrap();
    for secret in ["SECRET-PASSWORD-1", "4111111111111111", "SECRET-CODE-9"] {
        assert!(!snapshot.text.contains(secret), "{}", snapshot.text);
    }
    assert!(snapshot.text.contains("ada@shop.test"), "{}", snapshot.text);
    let password = find(&snapshot, "textbox", "Password").to_owned();
    assert_eq!(pages.sensitive(&password), Some(Sensitive::Password));
    let card = find(&snapshot, "textbox", "Card").to_owned();
    assert_eq!(pages.sensitive(&card), Some(Sensitive::Card));
    let refused = pages
        .act(
            Action::Type {
                reference: password.clone(),
                text: "guess".into(),
                submit: false,
            },
            None,
        )
        .await
        .unwrap_err();
    assert!(
        matches!(
            refused,
            PageError::Sensitive {
                kind: Sensitive::Password,
                ..
            }
        ),
        "{refused:?}"
    );
    // A click into the field then keys: refused too.
    pages
        .act(
            Action::Click {
                reference: card.clone(),
            },
            None,
        )
        .await
        .unwrap();
    let keys = pages
        .act(Action::Press { key: "5".into() }, None)
        .await
        .unwrap_err();
    assert_eq!(keys.code(), "sensitive_field");
    assert_eq!(
        eval(
            &h.browser,
            page.tab,
            "document.getElementById('card').value"
        )
        .await,
        "4111111111111111"
    );
    // The screenshot's pixels over the password field are black.
    let shot = pages.screenshot(None).await.unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(&shot))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    let rect = eval(
        &h.browser,
        page.tab,
        "(() => { const r = document.getElementById('pw').getBoundingClientRect(); \
         return [r.left + r.width / 2, r.top + r.height / 2, innerWidth]; })()",
    )
    .await;
    let scale = f64::from(info.width) / rect[2].as_f64().unwrap();
    let x = (rect[0].as_f64().unwrap() * scale) as usize;
    let y = (rect[1].as_f64().unwrap() * scale) as usize;
    let channels = info.color_type.samples();
    let at = y * info.line_size + x * channels;
    assert_eq!(&pixels[at..at + 3], &[0, 0, 0]);
    let email = find(&snapshot, "textbox", "Email").to_owned();
    let element = pages.screenshot(Some(email)).await.unwrap();
    assert!(element.len() < shot.len());
}

/// A snapshot of a public page through the real network and the real
/// proxy. It reaches the internet, so you run it by hand.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "reaches the internet; run it by hand"]
async fn live_public_snapshot() {
    use local_core::egress_proxy::{EgressProxy, ProxyOptions, RunNetwork};
    use orb_runtime::browser::{BrowserConfig, BrowserRun, OrbBrowser};
    let proxy = EgressProxy::new(ProxyOptions::default()).unwrap();
    let run = proxy.open_run(RunNetwork {
        network: Vec::new(),
        ask: Arc::new(|_| {}),
    });
    let pass = run.open_browser().unwrap();
    let app_data = crate::support::app_data();
    let folders = orb_runtime::RunFolders::create(&app_data.path, "live").unwrap();
    let browser = Arc::new(OrbBrowser::open(BrowserConfig::new(&app_data.path, "live")).unwrap());
    browser
        .use_run(BrowserRun {
            run_id: "live".into(),
            chrome: crate::sites::chrome(),
            proxy_url: pass.proxy_url(),
            scratch: folders.scratch().to_owned(),
        })
        .await
        .unwrap();
    let pages = PageTools::new(browser);
    let page = pages.open("https://example.com/", false).await.unwrap();
    assert!(page.title.contains("Example Domain"), "{page:?}");
    let snapshot = pages.snapshot(SnapshotOptions::default()).await.unwrap();
    println!("{}", snapshot.text);
    assert!(
        snapshot
            .refs
            .iter()
            .any(|reference| reference.role == "link")
    );
}
