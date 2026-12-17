//! Browser state travels with the Orb (ADR 0013, ticket 30): a sign-in on
//! one device is exported, encrypted to the Orb's executors, stored in the
//! Orb's browser-state slot, and imported when a new run of the same Orb
//! starts on a second device.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use app_core::{RunBlobError, RunBlobSite, RunBlobTransport};
use local_core::egress_proxy::{EgressProxy, ProxyOptions, RunNetwork};
use orb_runtime::RunFolders;
use orb_runtime::browser::{BrowserConfig, BrowserRun, OrbBrowser, StorageState};
use serde_json::json;
use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::records::{BlobEnvelope, BlobRef, BrowserStateBody, RunBlobInfoBody, Signed};
use sync_protocol::types::{Digest, Id};

use crate::support::browser::{Sites, chrome};

const ORB: &str = "orb_01jd8x3k9q2m7v4c6b1n0p5r8t";

/// A transport that keeps browser-state blobs in memory, as the server
/// stores one per Orb.
#[derive(Default)]
struct MemoryBlobs(Mutex<HashMap<Id, BrowserStateBody>>);

impl RunBlobTransport for MemoryBlobs {
    fn upload_run_blob(
        &self,
        _workspace: Id,
        _lease: Id,
        _blob_ref: &BlobRef,
        _envelopes: Vec<Signed<BlobEnvelope>>,
        _ciphertext: &[u8],
    ) -> Result<(), RunBlobError> {
        Err(RunBlobError::Invalid("no run blobs here".into()))
    }

    fn download_run_blob(
        &self,
        _workspace: Id,
        _lease: Id,
        _blob: Id,
        _ciphertext_length: u64,
        _ciphertext_digest: Digest,
    ) -> Result<Vec<u8>, RunBlobError> {
        Err(RunBlobError::Invalid("no run blobs here".into()))
    }

    fn run_blob_info(
        &self,
        _workspace: Id,
        _lease: Id,
        _blob: Id,
    ) -> Result<RunBlobInfoBody, RunBlobError> {
        Err(RunBlobError::Invalid("no run blobs here".into()))
    }

    fn put_browser_state(
        &self,
        _workspace: Id,
        orb_key: Id,
        body: BrowserStateBody,
    ) -> Result<(), RunBlobError> {
        self.0.lock().unwrap().insert(orb_key, body);
        Ok(())
    }

    fn read_browser_state(
        &self,
        _workspace: Id,
        orb_key: Id,
    ) -> Result<Option<BrowserStateBody>, RunBlobError> {
        Ok(self.0.lock().unwrap().get(&orb_key).cloned())
    }
}

async fn wait_for(browser: &Arc<OrbBrowser>, tab: orb_runtime::browser::TabId, expression: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let value = browser
            .call(
                tab,
                "Runtime.evaluate",
                json!({"expression": expression, "returnByValue": true}),
            )
            .await;
        if let Ok(answer) = value
            && answer["result"]["value"] == json!(true)
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {expression}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs Chrome for Testing; the toolchains workflow runs it"]
async fn sign_ins_follow_the_orb() {
    // A fixture site that reports whether the browser is signed in and
    // remembers a local-storage value set while signed in.
    let sites = Sites::start(
        |request| match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/login") => (
                "text/html; charset=utf-8".to_owned(),
                "<title>Sign in</title><input id=email name=email><button>Sign in</button>"
                    .to_owned(),
            ),
            ("GET", "/account") => {
                let signed_in = request.cookie("sid").as_deref() == Some("first-device");
                (
                    "text/html; charset=utf-8".to_owned(),
                    format!(
                        "<title>Account</title><p id=state>{}</p><script>document.title = localStorage.getItem('theme') === 'dark' ? 'Account dark' : 'Account light'</script>",
                        if signed_in { "signed in" } else { "signed out" }
                    ),
                )
            }
            _ => (
                "text/html; charset=utf-8".to_owned(),
                "<title>Home</title>".to_owned(),
            ),
        },
    );
    let proxy = EgressProxy::new(ProxyOptions {
        resolver: sites.clone(),
        dialer: sites.clone(),
        ..ProxyOptions::default()
    })
    .unwrap();
    let run_a = proxy.open_run(RunNetwork {
        network: Vec::new(),
        ask: Arc::new(|_| {}),
    });
    let pass_a = run_a.open_browser().unwrap();
    let app_a = tempfile::tempdir().unwrap();
    let folders_a = RunFolders::create(app_a.path(), "run-a").unwrap();
    let browser_a = Arc::new(OrbBrowser::open(BrowserConfig::new(app_a.path(), ORB)).unwrap());
    browser_a
        .use_run(BrowserRun {
            run_id: "run-a".into(),
            chrome: chrome(),
            proxy_url: pass_a.proxy_url(),
            scratch: folders_a.scratch().to_owned(),
        })
        .await
        .unwrap();
    // The first device signs in to the fixture site.
    let tab = browser_a.open_tab("http://shop.test/login").await.unwrap();
    wait_for(&browser_a, tab, "document.title === 'Sign in'").await;
    browser_a
        .call(
            tab,
            "Runtime.evaluate",
            json!({
                "expression": "document.cookie = 'sid=first-device; path=/'; localStorage.setItem('theme', 'dark'); true",
                "returnByValue": true
            }),
        )
        .await
        .unwrap();
    browser_a
        .navigate(tab, "http://shop.test/account")
        .await
        .unwrap();
    wait_for(
        &browser_a,
        tab,
        "document.getElementById('state')?.textContent === 'signed in' && document.title === 'Account dark'",
    )
    .await;
    let state: StorageState = browser_a.export_state().await.unwrap();
    assert!(state.cookies.iter().any(|cookie| cookie.name == "sid"));
    assert!(state.origins.iter().any(|origin| {
        origin.origin == "http://shop.test"
            && origin
                .local_storage
                .iter()
                .any(|item| item.name == "theme" && item.value == "dark")
    }));

    // Two devices of one account, with both cards active executors of the Orb.
    let account = Id::random().unwrap();
    let workspace = Id::random().unwrap();
    let keys_a = DeviceKeys::generate().unwrap();
    let keys_b = DeviceKeys::generate().unwrap();
    let cards = BTreeMap::from([
        (keys_a.device(), keys_a.card(account)),
        (keys_b.device(), keys_b.card(account)),
    ]);
    let blobs = Arc::new(MemoryBlobs::default());
    let site_a = RunBlobSite {
        workspace,
        account,
        keys: keys_a.clone(),
        cards: cards.clone(),
        transport: blobs.clone(),
    };
    let recipients: Vec<_> = cards.values().cloned().collect();
    let hash = site_a
        .upload_browser_state(ORB, &state, &recipients)
        .unwrap();

    // The second device, a new run of the same Orb, downloads the Orb's
    // browser state with its own key and starts signed in.
    let site_b = RunBlobSite {
        workspace,
        account,
        keys: keys_b.clone(),
        cards,
        transport: blobs,
    };
    let (bytes, got_hash) = site_b
        .download_browser_state(ORB)
        .expect("downloads")
        .expect("stored");
    assert_eq!(got_hash, hash);
    assert_eq!(orb_runtime::archive::hash_bytes(&bytes), hash);
    let carried: StorageState = serde_json::from_slice(&bytes).unwrap();

    let run_b = proxy.open_run(RunNetwork {
        network: Vec::new(),
        ask: Arc::new(|_| {}),
    });
    let pass_b = run_b.open_browser().unwrap();
    let app_b = tempfile::tempdir().unwrap();
    let folders_b = RunFolders::create(app_b.path(), "run-b").unwrap();
    let browser_b = Arc::new(OrbBrowser::open(BrowserConfig::new(app_b.path(), ORB)).unwrap());
    browser_b
        .use_run(BrowserRun {
            run_id: "run-b".into(),
            chrome: chrome(),
            proxy_url: pass_b.proxy_url(),
            scratch: folders_b.scratch().to_owned(),
        })
        .await
        .unwrap();
    browser_b.import_state(&carried).await.unwrap();
    let tabs = browser_b.tabs().await.unwrap();
    let account_tab = tabs
        .iter()
        .find(|tab| tab.url == "http://shop.test/account")
        .expect("the signed-in tab reopened on the second device");
    wait_for(
        &browser_b,
        account_tab.id,
        "document.getElementById('state')?.textContent === 'signed in' && document.title === 'Account dark'",
    )
    .await;

    browser_a.close().await;
    browser_b.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn browser_state_slot_travels_through_the_server() {
    use crate::sync_support;
    use app_core::sync::run_blobs::ServerRunBlobs;
    use orb_runtime::browser::StoredCookie;

    let pair = sync_support::pair().await;
    let workspace = pair.sync_a.workspace();
    let account = pair.laptop.credentials.account;
    let cards = pair.sync_a.account_cards(&account);
    let temp = tempfile::tempdir().unwrap();
    let transport_a = ServerRunBlobs::new(
        &pair.server.base,
        &pair.laptop.credentials.session_token,
        temp.path(),
    )
    .unwrap();
    let transport_b = ServerRunBlobs::new(
        &pair.server.base,
        &pair.desktop.credentials.session_token,
        temp.path(),
    )
    .unwrap();
    let site_a = RunBlobSite {
        workspace,
        account,
        keys: pair.laptop.credentials.keys.clone(),
        cards: cards.clone(),
        transport: transport_a,
    };
    let site_b = RunBlobSite {
        workspace,
        account,
        keys: pair.desktop.credentials.keys.clone(),
        cards,
        transport: transport_b,
    };
    let state = StorageState {
        version: 1,
        cookies: vec![StoredCookie {
            name: "sid".into(),
            value: "first-device".into(),
            domain: "shop.test".into(),
            path: "/".into(),
            expires: -1.0,
            http_only: true,
            secure: false,
            same_site: None,
            partition_key: None,
        }],
        origins: Vec::new(),
        tabs: vec!["http://shop.test/account".into()],
    };
    let recipients: Vec<_> = site_a.cards.values().cloned().collect();
    let site_a_upload = site_a.clone();
    let state_upload = state.clone();
    let recipients_upload = recipients.clone();
    let hash = tokio::task::spawn_blocking(move || {
        site_a_upload.upload_browser_state(ORB, &state_upload, &recipients_upload)
    })
    .await
    .unwrap()
    .unwrap();
    let site_b_download = site_b.clone();
    let (bytes, got) =
        tokio::task::spawn_blocking(move || site_b_download.download_browser_state(ORB))
            .await
            .unwrap()
            .unwrap()
            .expect("the slot is there");
    assert_eq!(got, hash);
    let carried: StorageState = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(carried, state);
    assert_eq!(carried.cookies[0].value, "first-device");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_account_cannot_read_the_slot_or_run_blobs() {
    use crate::sync_support::{self, Server};
    use app_core::sync::run_blobs::ServerRunBlobs;
    use orb_runtime::browser::StoredCookie;
    use sync_protocol::records::{LeaseState, RunLease, Signed, lease_id};
    use sync_store::Session;

    let pair = sync_support::pair_of_accounts_on(Server::start().await).await;
    let workspace = pair.sync_a.workspace();
    let account = pair.laptop.credentials.account;
    let other_account = pair.desktop.credentials.account;
    let laptop = pair.laptop.id();
    let desktop = pair.desktop.id();
    let lease = lease_id(&workspace, "orb-run_other_account");
    let record = Signed::sign(
        RunLease {
            workspace,
            lease,
            account,
            epoch: 1,
            holder: Some(laptop),
            previous: Digest::ZERO,
            ttl: 60,
            state: LeaseState::Held,
            signer: laptop,
        },
        pair.laptop.credentials.keys.signing(),
    );
    pair.server
        .store
        .put_lease(
            Session {
                account,
                device: laptop,
                recovery: None,
            },
            workspace,
            lease,
            record,
        )
        .await
        .expect("lease held");

    let temp = tempfile::tempdir().unwrap();
    let laptop_site = RunBlobSite {
        workspace,
        account,
        keys: pair.laptop.credentials.keys.clone(),
        cards: pair.sync_a.account_cards(&account),
        transport: ServerRunBlobs::new(
            &pair.server.base,
            &pair.laptop.credentials.session_token,
            temp.path(),
        )
        .unwrap(),
    };
    let recipients = laptop_site.all_cards();
    let state = StorageState {
        version: 1,
        cookies: vec![StoredCookie {
            name: "sid".into(),
            value: "first-device".into(),
            domain: "shop.test".into(),
            path: "/".into(),
            expires: -1.0,
            http_only: true,
            secure: false,
            same_site: None,
            partition_key: None,
        }],
        origins: Vec::new(),
        tabs: Vec::new(),
    };
    let upload_site = laptop_site.clone();
    let upload_state = state.clone();
    let (archive_hash, state_hash) = tokio::task::spawn_blocking(move || {
        let (archive_hash, _) =
            upload_site.upload_archive(lease, b"the first account's scratch", &recipients)?;
        let state_hash = upload_site.upload_browser_state(ORB, &upload_state, &recipients)?;
        Ok::<_, RunBlobError>((archive_hash, state_hash))
    })
    .await
    .unwrap()
    .unwrap();
    assert_eq!(state_hash.len(), 64);

    let desktop_keys = pair.desktop.credentials.keys.clone();
    let desktop_site = RunBlobSite {
        workspace,
        account: other_account,
        cards: BTreeMap::from([(desktop, desktop_keys.card(other_account))]),
        keys: desktop_keys,
        transport: ServerRunBlobs::new(
            &pair.server.base,
            &pair.desktop.credentials.session_token,
            temp.path(),
        )
        .unwrap(),
    };
    let desktop_download = desktop_site.clone();
    let (archive, state) = tokio::task::spawn_blocking(move || {
        (
            desktop_download.download_archive(lease, &archive_hash),
            desktop_download.download_browser_state(ORB),
        )
    })
    .await
    .unwrap();
    assert!(
        matches!(archive, Err(RunBlobError::Refused(ref code)) if code == "forbidden"),
        "{archive:?}"
    );
    assert!(
        matches!(state, Err(RunBlobError::Refused(ref code)) if code == "forbidden"),
        "{state:?}"
    );
}
