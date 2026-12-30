//! Accounts at seam 4 (§7, §14, §29): sign-up and sign-in with a magic link
//! or a software passkey, a second passkey, the email allowlist, account
//! IDs from the server secret, tokens stored only as hashes, mail through
//! fake SMTP and Resend transports, the account pages' content security
//! policy, and the public origin.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use passkey_authenticator::{
    Authenticator, CredentialStore, DiscoverabilitySupport, StoreInfo, UiHint, UserCheck,
    UserValidationMethod,
};
use passkey_client::{Client as PasskeyClient, DefaultClientData};
use passkey_types::ctap2::{Aaguid, Ctap2Error, StatusCode as Ctap2StatusCode, make_credential};
use passkey_types::webauthn::{
    CredentialCreationOptions, CredentialRequestOptions, PublicKeyCredentialDescriptor,
};
use reqwest::StatusCode;
use reqwest::header::HeaderMap;
use serde_json::{Value, json};
use sqlx::{Connection, Row, SqliteConnection};
use sync_server::accounts::Deliveries;
use sync_server::accounts::mail::{Mail, MailError, MailTransport, Resend, SendFuture, Smtp};
use sync_server::accounts::signups::SignUpGuard;
use sync_server::{Accounts, Allowlist, PublicOrigin, RateGate, RateLimits};
use sync_store::Store;
use sync_store_sqlite::{DATABASE_FILE, SqliteBackend};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Keeps every message it sends.
#[derive(Clone, Default)]
struct Outbox(Arc<Mutex<Vec<Mail>>>);

impl MailTransport for Outbox {
    fn send<'a>(&'a self, mail: &'a Mail) -> SendFuture<'a> {
        self.0.lock().unwrap().push(mail.clone());
        Box::pin(async { Ok(()) })
    }
}

/// Fails every send, as a provider outage would, and counts the tries.
#[derive(Clone, Default)]
struct Broken(Arc<Mutex<usize>>);

impl MailTransport for Broken {
    fn send<'a>(&'a self, _mail: &'a Mail) -> SendFuture<'a> {
        *self.0.lock().unwrap() += 1;
        Box::pin(async { Err(MailError::Unreachable) })
    }
}

/// Holds every send until the test releases it, as a slow provider would.
#[derive(Clone)]
struct Stalled {
    release: Arc<tokio::sync::Semaphore>,
    sent: Outbox,
}

impl Stalled {
    fn new() -> Self {
        Self {
            release: Arc::new(tokio::sync::Semaphore::new(0)),
            sent: Outbox::default(),
        }
    }
}

impl MailTransport for Stalled {
    fn send<'a>(&'a self, mail: &'a Mail) -> SendFuture<'a> {
        Box::pin(async move {
            let _released = self.release.acquire().await;
            self.sent.send(mail).await
        })
    }
}

impl Outbox {
    fn take(&self) -> Vec<Mail> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

/// A server with account pages, its data directory and an HTTP client
/// that behaves like a browser on those pages: it sends the page origin
/// with every post and follows no redirect. The server mails after it
/// answers, so each request also waits for the mail it started.
struct Site {
    base: String,
    origin: String,
    store: Arc<Store<SqliteBackend>>,
    http: reqwest::Client,
    data: PathBuf,
    deliveries: Deliveries,
    _dir: tempfile::TempDir,
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("JSON: {}", self.body))
    }

    /// The web session cookie a response sets, as a request sends it.
    fn session_cookie(&self) -> Option<String> {
        self.headers
            .get_all("set-cookie")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|v| v.starts_with("noura_session=") && !v.contains("Max-Age=0"))
            .map(|v| v.split(';').next().unwrap().to_owned())
    }
}

async fn site(allowed: &str, mailer: Box<dyn MailTransport>) -> Site {
    let dir = tempfile::tempdir().expect("temporary directory");
    let data = dir.path().join("data");
    site_in(dir, data, allowed, mailer).await
}

async fn site_in(
    dir: tempfile::TempDir,
    data: PathBuf,
    allowed: &str,
    mailer: Box<dyn MailTransport>,
) -> Site {
    site_with(dir, data, allowed, mailer, None).await
}

/// A server anyone may sign up on, `per_day` new accounts for each client.
async fn open_site(per_day: u64, mailer: Box<dyn MailTransport>) -> Site {
    let dir = tempfile::tempdir().expect("temporary directory");
    let data = dir.path().join("data");
    let guard = SignUpGuard::new(Some(per_day), "");
    site_with(dir, data, "*", mailer, Some(guard)).await
}

async fn site_with(
    dir: tempfile::TempDir,
    data: PathBuf,
    allowed: &str,
    mailer: Box<dyn MailTransport>,
    guard: Option<SignUpGuard>,
) -> Site {
    sync_server::migrate(&data).await.expect("migrated");
    let store = Arc::new(
        sync_server::open_store(&sync_server::Config::new(
            data.clone(),
            "127.0.0.1:0".parse().unwrap(),
        ))
        .await
        .expect("the store opens"),
    );
    let allowlist = Allowlist::parse(allowed);
    let deliveries = Deliveries::default();
    let counted = deliveries.clone();
    // Only the rate layer names the client whose sign-ups a guard counts.
    let rate = match guard {
        Some(_) => RateGate::new(RateLimits::default(), None),
        None => RateGate::unlimited(),
    };
    let address = sync_server::spawn_limited(
        store.clone(),
        "127.0.0.1:0",
        |origin| {
            let accounts = Accounts::new(
                origin,
                allowlist,
                "Noura <noura@example.com>".into(),
                mailer,
                None,
            )
            .with_deliveries(counted)
            .with_mail_waits([Duration::from_millis(5); 3]);
            match guard {
                Some(guard) => accounts.with_sign_up_guard(guard),
                None => accounts,
            }
        },
        Arc::new(sync_server::blobs::Objects::memory()),
        rate,
    )
    .await
    .expect("serving");
    let base = format!("http://localhost:{}", address.port());
    Site {
        origin: base.clone(),
        base,
        store,
        http: reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap(),
        data,
        deliveries,
        _dir: dir,
    }
}

impl Site {
    async fn send(&self, request: reqwest::RequestBuilder) -> Reply {
        let reply = self.answer(request).await;
        self.deliveries.idle().await;
        reply
    }

    /// The server's answer, without waiting for the mail it sends.
    async fn answer(&self, request: reqwest::RequestBuilder) -> Reply {
        let response = request.send().await.expect("the server answers");
        Reply {
            status: response.status(),
            headers: response.headers().clone(),
            body: response.text().await.expect("a body"),
        }
    }

    async fn get(&self, path: &str, cookie: Option<&str>) -> Reply {
        let mut request = self.http.get(format!("{}{path}", self.base));
        if let Some(cookie) = cookie {
            request = request.header("cookie", cookie);
        }
        self.send(request).await
    }

    async fn form(&self, path: &str, fields: &[(&str, &str)], cookie: Option<&str>) -> Reply {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(fields)
            .finish();
        let mut request = self
            .http
            .post(format!("{}{path}", self.base))
            .header("origin", &self.origin)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body);
        if let Some(cookie) = cookie {
            request = request.header("cookie", cookie);
        }
        self.send(request).await
    }

    async fn json(&self, path: &str, value: Value, cookie: Option<&str>) -> Reply {
        let mut request = self
            .http
            .post(format!("{}{path}", self.base))
            .header("origin", &self.origin)
            .header("content-type", "application/json")
            .body(value.to_string());
        if let Some(cookie) = cookie {
            request = request.header("cookie", cookie);
        }
        self.send(request).await
    }

    fn database(&self) -> PathBuf {
        self.data.join(DATABASE_FILE)
    }

    /// Follows a mailed link: opens its page, then posts the token that
    /// page's form carries, as the button does.
    async fn follow(&self, link: &str) -> Reply {
        let path = link
            .strip_prefix(&self.base)
            .expect("a link to this server");
        let page = self.get(path, None).await;
        assert_eq!(page.status, StatusCode::OK);
        let action = between(&page.body, "action=\"", "\"");
        let token = between(&page.body, "name=\"token\" value=\"", "\"");
        // Opening the page used nothing: a mail scanner that fetches links
        // leaves the link working.
        self.form(&action, &[("token", &token)], None).await
    }
}

fn between(text: &str, start: &str, end: &str) -> String {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("{start} in {text}"))
        + start.len();
    let to = text[from..].find(end).expect("an end") + from;
    text[from..to].to_owned()
}

/// The link in a message.
fn link_in(mail: &Mail) -> String {
    mail.text
        .split_whitespace()
        .find(|word| word.starts_with("http"))
        .expect("a link")
        .to_owned()
}

/// Every BLOB and TEXT value in every table of a database, by table and
/// column.
async fn every_value(database: &Path) -> Vec<(String, String, Vec<u8>)> {
    let mut connection =
        SqliteConnection::connect(&format!("sqlite://{}?mode=ro", database.display()))
            .await
            .expect("the database opens");
    let tables: Vec<String> = sqlx::query("SELECT name FROM sqlite_master WHERE type = 'table'")
        .fetch_all(&mut connection)
        .await
        .unwrap()
        .iter()
        .map(|r| r.get::<String, _>(0))
        .collect();
    let mut values = Vec::new();
    for table in tables {
        let columns: Vec<String> = sqlx::query(sqlx::AssertSqlSafe(format!(
            "PRAGMA table_info(\"{table}\")"
        )))
        .fetch_all(&mut connection)
        .await
        .unwrap()
        .iter()
        .map(|r| r.get::<String, _>("name"))
        .collect();
        for column in columns {
            let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
                "SELECT CAST(\"{column}\" AS BLOB) FROM \"{table}\""
            )))
            .fetch_all(&mut connection)
            .await
            .unwrap();
            for row in rows {
                if let Some(value) = row.get::<Option<Vec<u8>>, _>(0) {
                    values.push((table.clone(), column.clone(), value));
                }
            }
        }
    }
    values
}

async fn columns(database: &Path, table: &str) -> Vec<String> {
    let mut connection =
        SqliteConnection::connect(&format!("sqlite://{}?mode=ro", database.display()))
            .await
            .unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "PRAGMA table_info(\"{table}\")"
    )))
    .fetch_all(&mut connection)
    .await
    .unwrap()
    .iter()
    .map(|r| r.get::<String, _>("name"))
    .collect()
}

async fn count(database: &Path, table: &str) -> i64 {
    let mut connection =
        SqliteConnection::connect(&format!("sqlite://{}?mode=ro", database.display()))
            .await
            .unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*) FROM \"{table}\""
    )))
    .fetch_one(&mut connection)
    .await
    .unwrap()
    .get::<i64, _>(0)
}

/// The answer to a passkey sign-up, whoever the email belongs to.
fn check_email() -> Value {
    json!({
        "status": "check_email",
        "message": "Check your email for the link that confirms your address.",
    })
}

/// Whether HTML holds an attribute such as `onclick=`.
fn has_inline_handler(html: &str) -> bool {
    html.match_indices(" on").any(|(at, _)| {
        let name: String = html[at + 3..]
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        !name.is_empty() && html[at + 3 + name.len()..].starts_with('=')
    })
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

/// A software passkey: an authenticator that approves every request with
/// user verification.
struct Approve;

#[async_trait::async_trait]
impl UserValidationMethod for Approve {
    type PasskeyItem = passkey_types::Passkey;

    async fn check_user<'a>(
        &self,
        _hint: UiHint<'a, Self::PasskeyItem>,
        presence: bool,
        verification: bool,
    ) -> Result<UserCheck, Ctap2Error> {
        Ok(UserCheck {
            presence,
            verification,
        })
    }

    fn is_presence_enabled(&self) -> bool {
        true
    }

    fn is_verification_enabled(&self) -> Option<bool> {
        Some(true)
    }
}

/// A virtual authenticator credential store with full discoverability support:
/// it stores resident keys when requested and returns matching RP credentials
/// when `allow_credentials` is empty (discoverable sign-in).
#[derive(Default)]
struct DiscoverableStore(Vec<passkey_types::Passkey>);

#[async_trait::async_trait]
impl CredentialStore for DiscoverableStore {
    type PasskeyItem = passkey_types::Passkey;

    async fn find_credentials(
        &self,
        allow_credentials: Option<&[PublicKeyCredentialDescriptor]>,
        rp_id: &str,
        user_handle: Option<&[u8]>,
    ) -> Result<Vec<Self::PasskeyItem>, Ctap2StatusCode> {
        let creds: Vec<_> = match allow_credentials {
            Some(allowed) => allowed
                .iter()
                .filter_map(|id| {
                    self.0
                        .iter()
                        .find(|p| p.credential_id == id.id && p.rp_id == rp_id)
                })
                .cloned()
                .collect(),
            None => self
                .0
                .iter()
                .filter(|p| {
                    p.rp_id == rp_id
                        && user_handle.is_none_or(|h| {
                            p.user_handle.as_deref().is_some_and(|u| u.as_slice() == h)
                        })
                })
                .cloned()
                .collect(),
        };
        if creds.is_empty() {
            Err(Ctap2Error::NoCredentials.into())
        } else {
            Ok(creds)
        }
    }

    async fn save_credential(
        &mut self,
        cred: passkey_types::Passkey,
        _user: make_credential::PublicKeyCredentialUserEntity,
        _rp: make_credential::PublicKeyCredentialRpEntity,
        _options: make_credential::Options,
    ) -> Result<(), Ctap2StatusCode> {
        self.0.retain(|p| p.credential_id != cred.credential_id);
        self.0.push(cred);
        Ok(())
    }

    async fn update_credential(
        &mut self,
        cred: &passkey_types::Passkey,
    ) -> Result<(), Ctap2StatusCode> {
        if let Some(existing) = self
            .0
            .iter_mut()
            .find(|p| p.credential_id == cred.credential_id)
        {
            *existing = cred.clone();
        }
        Ok(())
    }

    async fn get_info(&self) -> StoreInfo {
        StoreInfo {
            discoverability: DiscoverabilitySupport::Full,
        }
    }
}

type Passkey = PasskeyClient<
    DiscoverableStore,
    Approve,
    passkey_crypto::AvailableBackend,
    public_suffix::PublicSuffixList,
    (),
>;

fn passkey() -> Passkey {
    PasskeyClient::new(Authenticator::new(
        Aaguid::new_empty(),
        DiscoverableStore::default(),
        Approve,
        passkey_crypto::AvailableBackend,
    ))
    .allows_insecure_localhost(true)
}

/// Creates a credential for the server's registration options, as a
/// browser at `origin` would.
async fn create(passkey: &mut Passkey, origin: &str, options: &Value) -> Value {
    let options: CredentialCreationOptions =
        serde_json::from_value(options.clone()).expect("creation options");
    let origin = url::Url::parse(origin).unwrap();
    let credential = passkey
        .register(&origin, options, DefaultClientData)
        .await
        .expect("the passkey registers");
    serde_json::to_value(credential).unwrap()
}

/// Signs the server's authentication options, as a browser at `origin`
/// would.
async fn assert(passkey: &mut Passkey, origin: &str, options: &Value) -> Value {
    let options: CredentialRequestOptions =
        serde_json::from_value(options.clone()).expect("request options");
    let origin = url::Url::parse(origin).unwrap();
    let credential = passkey
        .authenticate(&origin, options, DefaultClientData)
        .await
        .expect("the passkey signs");
    serde_json::to_value(credential).unwrap()
}

/// Signs up `email` with a passkey and confirms the emailed link. Returns
/// the web session cookie.
async fn passkey_sign_up(site: &Site, outbox: &Outbox, key: &mut Passkey, email: &str) -> String {
    let link = held_passkey_link(site, outbox, key, email).await;
    let confirmed = site.follow(&link).await;
    assert_eq!(
        confirmed.status,
        StatusCode::SEE_OTHER,
        "{}",
        confirmed.body
    );
    assert_eq!(confirmed.headers["location"], "/account");
    confirmed.session_cookie().expect("a session cookie")
}

/// Registers `key` to sign up with `email` and returns the confirmation
/// link the server mailed, which the test hasn't followed.
async fn held_passkey_link(site: &Site, outbox: &Outbox, key: &mut Passkey, email: &str) -> String {
    let started = site
        .json(
            "/account/passkeys/sign-up/start",
            json!({ "email": email, "terms": true }),
            None,
        )
        .await;
    assert_eq!(started.status, StatusCode::OK, "{}", started.body);
    let started = started.json();
    let credential = create(key, &site.origin, &started["options"]).await;
    let finished = site
        .json(
            "/account/passkeys/sign-up/finish",
            json!({ "ceremony": started["ceremony"], "credential": credential }),
            None,
        )
        .await;
    assert_eq!(finished.status, StatusCode::OK, "{}", finished.body);
    assert_eq!(finished.json()["status"], "check_email");
    let mail = outbox.take().pop().expect("a confirmation mail");
    assert_eq!(mail.to, email.to_ascii_lowercase());
    link_in(&mail)
}

/// Signs in with a discoverable passkey without naming an email, returning
/// the reply of the finish step.
async fn passkey_sign_in(site: &Site, key: &mut Passkey) -> Reply {
    let started = site
        .json("/account/passkeys/sign-in/start", json!({}), None)
        .await;
    if started.status != StatusCode::OK {
        return started;
    }
    let started = started.json();
    assert!(
        started["options"]["mediation"].is_null(),
        "modal sign-in omits conditional mediation: {}",
        started["options"]
    );
    let credential = assert(key, &site.origin, &started["options"]).await;
    site.json(
        "/account/passkeys/sign-in/finish",
        json!({ "ceremony": started["ceremony"], "credential": credential }),
        None,
    )
    .await
}

async fn account_page(site: &Site, cookie: &str) -> Reply {
    let page = site.get("/account", Some(cookie)).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    page
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_magic_link_signs_up_once_and_expires_after_ten_minutes() {
    let outbox = Outbox::default();
    let site = site("alice@example.com", Box::new(outbox.clone())).await;

    // Sign up: the link goes to the address, works once, and signs you in.
    let reply = site
        .form(
            "/account/email-link",
            &[("email", " Alice@Example.COM ")],
            None,
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert!(
        reply.body.contains(
            "<p>Check <strong>alice@example.com</strong> for your sign-in link. \
             It expires in 10 minutes.</p>"
        ),
        "{}",
        reply.body
    );
    let mail = outbox.take().pop().expect("a sign-in mail");
    assert_eq!(mail.to, "alice@example.com");
    assert_eq!(mail.subject, "Sign in to Noura");
    let link = link_in(&mail);
    assert!(link.starts_with(&format!("{}/account/email-link?token=", site.base)));
    assert_eq!(count(&site.database(), "magic_links").await, 1);
    let used = site.follow(&link).await;
    assert_eq!(used.status, StatusCode::SEE_OTHER);
    let cookie = used.session_cookie().expect("a session");
    assert!(
        account_page(&site, &cookie)
            .await
            .body
            .contains("alice@example.com")
    );
    // The server deleted the link's row when it was used, and it works once.
    assert_eq!(count(&site.database(), "magic_links").await, 0);
    let again = site.follow(&link).await;
    assert_eq!(again.status, StatusCode::BAD_REQUEST);
    assert!(again.body.contains("work anymore"), "{}", again.body);

    // A later link signs in to the same account.
    site.form(
        "/account/email-link",
        &[("email", "alice@example.com")],
        None,
    )
    .await;
    let cookie = site
        .follow(&link_in(&outbox.take().pop().unwrap()))
        .await
        .session_cookie()
        .unwrap();
    assert!(
        account_page(&site, &cookie)
            .await
            .body
            .contains("alice@example.com")
    );
    assert_eq!(count(&site.database(), "account_emails").await, 1);

    // A link expires 10 minutes after the server issued it.
    site.form(
        "/account/email-link",
        &[("email", "alice@example.com")],
        None,
    )
    .await;
    let late = link_in(&outbox.take().pop().unwrap());
    site.store.clock().advance(Duration::from_secs(601));
    assert_eq!(site.follow(&late).await.status, StatusCode::BAD_REQUEST);

    // The server deletes an unused link's row 10 minutes after it issued it.
    site.form(
        "/account/email-link",
        &[("email", "alice@example.com")],
        None,
    )
    .await;
    outbox.take();
    assert_eq!(count(&site.database(), "magic_links").await, 1);
    // The clock also runs on its own, so the first step stops well short.
    site.store.clock().advance(Duration::from_secs(590));
    assert_eq!(site.store.delete_expired().await.unwrap(), 0);
    site.store.clock().advance(Duration::from_secs(10));
    assert_eq!(site.store.delete_expired().await.unwrap(), 1);
    assert_eq!(count(&site.database(), "magic_links").await, 0);
}

/// A sign-in link opens an empty page whose own script posts the form, and
/// fetching that page, as a mail scanner does, uses nothing. The link that
/// confirms a passkey waits for a person, since anyone may have made it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_sign_in_link_s_page_is_empty_and_a_passkey_s_has_a_button() {
    let outbox = Outbox::default();
    let site = site("ivy@example.com", Box::new(outbox.clone())).await;
    let held = held_passkey_link(&site, &outbox, &mut passkey(), "ivy@example.com").await;
    let page = site.get(held.strip_prefix(&site.base).unwrap(), None).await;
    assert!(page.body.contains("<h1>Confirm your email</h1>"));
    assert!(page.body.contains("Confirm and sign in</button>"));
    assert!(!page.body.contains("email_link.js"), "{}", page.body);

    site.ask_for_link("ivy@example.com").await;
    let link = link_in(&outbox.take().pop().unwrap());
    for _ in 0..3 {
        let page = site.get(link.strip_prefix(&site.base).unwrap(), None).await;
        assert!(page.body.contains("src=\"/account/assets/email_link.js\""));
        let body = page.body.split_once("<body>").unwrap().1;
        assert!(body.trim().starts_with("<form class=\"late\""), "{body}");
        assert!(!body.contains("Noura"), "{body}");
    }
    assert!(site.follow(&link).await.session_cookie().is_some());
}

/// The page posts by itself, so a site could send a signed-in person here
/// with a link to its own account. The server asks before it changes the
/// account, and leaves the link and the session as they are until then.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_link_to_another_account_asks_before_it_signs_in() {
    let site = site("", Box::new(Outbox::default())).await;
    let post = async |token: &str, more: &[(&str, &str)], cookie: Option<&str>| {
        let fields = [&[("token", token)], more].concat();
        site.form("/account/email-link/use", &fields, cookie).await
    };
    let link = async |email: &str| {
        let token = site.store.issue_magic_link(email).await.unwrap();
        sync_protocol::types::to_base64url(&token)
    };
    let ann = post(&link("ann@example.com").await, &[], None).await;
    let ann = ann.session_cookie().expect("signed in");

    // Another link to the same account signs in right away.
    let same = post(&link("Ann@example.com").await, &[], Some(&ann)).await;
    assert_eq!(same.headers["location"], "/account");
    assert!(same.session_cookie().is_some());

    let bob = link("bob@example.com").await;
    for _ in 0..2 {
        let asks = post(&bob, &[], Some(&ann)).await;
        assert_eq!(asks.status, StatusCode::OK);
        assert!(asks.session_cookie().is_none());
        assert!(asks.body.contains("<strong>bob@example.com</strong>"));
        assert!(!asks.body.contains("email_link.js"), "{}", asks.body);
    }
    assert!(
        account_page(&site, &ann)
            .await
            .body
            .contains("ann@example.com")
    );
    let switched = post(&bob, &[("switch", "yes")], Some(&ann)).await;
    let cookie = switched.session_cookie().expect("signed in");
    let page = account_page(&site, &cookie).await.body;
    assert!(page.contains("bob@example.com") && !page.contains("ann@example.com"));

    // A used, expired or broken link says so, signed in or not.
    let late = link("cat@example.com").await;
    site.store.clock().advance(Duration::from_secs(601));
    for token in [bob.as_str(), &late, "x"] {
        for cookie in [None, Some(ann.as_str())] {
            let refused = post(token, &[], cookie).await;
            assert_eq!(refused.status, StatusCode::BAD_REQUEST);
            assert!(refused.body.contains("work anymore"), "{}", refused.body);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_allowlist_admits_only_its_emails_and_answers_every_email_alike() {
    let outbox = Outbox::default();
    let site = site("alice@example.com", Box::new(outbox.clone())).await;
    let allowed = site
        .form(
            "/account/email-link",
            &[("email", "alice@example.com")],
            None,
        )
        .await;
    let refused = site
        .form(
            "/account/email-link",
            &[("email", "mallory@example.com")],
            None,
        )
        .await;
    assert_eq!(allowed.status, refused.status);
    assert_eq!(
        allowed.body.replace("alice@example.com", "EMAIL"),
        refused.body.replace("mallory@example.com", "EMAIL")
    );
    let sent = outbox.take();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "alice@example.com");

    // A passkey sign-up answers alike too, and mails only the allowed email.
    let mut key = passkey();
    for email in ["mallory@example.com", "alice@example.com"] {
        let started = site
            .json(
                "/account/passkeys/sign-up/start",
                json!({ "email": email, "terms": true }),
                None,
            )
            .await;
        assert_eq!(started.status, StatusCode::OK);
        let started = started.json();
        let credential = create(&mut key, &site.origin, &started["options"]).await;
        let finished = site
            .json(
                "/account/passkeys/sign-up/finish",
                json!({ "ceremony": started["ceremony"], "credential": credential }),
                None,
            )
            .await;
        assert_eq!(
            (finished.status, finished.json()),
            (StatusCode::OK, check_email())
        );
    }
    let sent = outbox.take();
    assert_eq!(
        sent.iter().map(|m| m.to.as_str()).collect::<Vec<_>>(),
        ["alice@example.com"]
    );
    assert_eq!(count(&site.database(), "account_emails").await, 0);

    // The server answers before it mails, so an allowed email's answer
    // takes no longer than a refused one's while its mail is still out.
    let stalled = Stalled::new();
    let slow = self::site("alice@example.com", Box::new(stalled.clone())).await;
    let form = |email: &str| {
        let body = format!("email={email}");
        slow.http
            .post(format!("{}/account/email-link", slow.base))
            .header("origin", &slow.origin)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
    };
    let answered = tokio::time::timeout(
        Duration::from_secs(5),
        slow.answer(form("alice@example.com")),
    )
    .await
    .expect("the answer doesn't wait for the mail");
    assert_eq!(answered.status, StatusCode::OK);
    assert!(stalled.sent.take().is_empty(), "the mail is still out");
    stalled.release.add_permits(1);
    slow.deliveries.idle().await;
    assert_eq!(stalled.sent.take().len(), 1);

    // An empty allowlist admits nobody.
    let outbox = Outbox::default();
    let closed = self::site("", Box::new(outbox.clone())).await;
    let reply = closed
        .form(
            "/account/email-link",
            &[("email", "alice@example.com")],
            None,
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert!(outbox.take().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_passkey_signs_up_after_its_email_confirms_and_signs_in_again() {
    let outbox = Outbox::default();
    let site = site("bob@example.com", Box::new(outbox.clone())).await;
    let mut laptop = passkey();

    // Before the email confirms it, the account doesn't work.
    let started = site
        .json(
            "/account/passkeys/sign-up/start",
            json!({ "email": "Bob@Example.com", "terms": true }),
            None,
        )
        .await
        .json();
    assert_eq!(
        started["options"]["publicKey"]["authenticatorSelection"]["residentKey"],
        "required"
    );
    assert_eq!(
        started["options"]["publicKey"]["authenticatorSelection"]["requireResidentKey"],
        true
    );
    let credential = create(&mut laptop, &site.origin, &started["options"]).await;
    site.json(
        "/account/passkeys/sign-up/finish",
        json!({ "ceremony": started["ceremony"], "credential": credential }),
        None,
    )
    .await;
    let mail = outbox.take().pop().expect("a confirmation");
    assert_eq!(mail.subject, "Confirm your Noura account");
    let early = passkey_sign_in(&site, &mut laptop).await;
    assert_eq!(early.status, StatusCode::BAD_REQUEST);
    assert_eq!(early.json()["error"], "passkey_invalid");
    assert_eq!(count(&site.database(), "account_emails").await, 0);

    // The link confirms the email once and signs you in.
    let confirmed = site.follow(&link_in(&mail)).await;
    let cookie = confirmed.session_cookie().expect("a session");
    let page = account_page(&site, &cookie).await;
    assert!(page.body.contains("bob@example.com"));
    assert!(page.body.contains("You have 1 passkey."));
    assert_eq!(
        site.follow(&link_in(&mail)).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(count(&site.database(), "pending_passkeys").await, 0);

    // The passkey signs in again without naming an email, with a new web session.
    let signed_in = passkey_sign_in(&site, &mut laptop).await;
    assert_eq!(signed_in.status, StatusCode::OK, "{}", signed_in.body);
    let second = signed_in.session_cookie().expect("a session");
    assert_ne!(second, cookie);
    assert!(
        account_page(&site, &second)
            .await
            .body
            .contains("bob@example.com")
    );

    // A mismatched user handle is refused cleanly.
    let started = site
        .json("/account/passkeys/sign-in/start", json!({}), None)
        .await
        .json();
    let mut tampered = assert(&mut laptop, &site.origin, &started["options"]).await;
    let wrong_handle = sync_protocol::types::to_base64url(&[0u8; 16]);
    tampered["response"]["userHandle"] = json!(wrong_handle);
    let mismatched = site
        .json(
            "/account/passkeys/sign-in/finish",
            json!({ "ceremony": started["ceremony"], "credential": tampered }),
            None,
        )
        .await;
    assert_eq!(mismatched.status, StatusCode::BAD_REQUEST);
    assert_eq!(mismatched.json()["error"], "passkey_invalid");

    // A ceremony works once.
    let started = site
        .json("/account/passkeys/sign-in/start", json!({}), None)
        .await
        .json();
    let credential = assert(&mut laptop, &site.origin, &started["options"]).await;
    let body = json!({ "ceremony": started["ceremony"], "credential": credential });
    let first = site
        .json("/account/passkeys/sign-in/finish", body.clone(), None)
        .await;
    assert_eq!(first.status, StatusCode::OK);
    let replay = site
        .json("/account/passkeys/sign-in/finish", body, None)
        .await;
    assert_eq!(replay.json()["error"], "ceremony_expired");
}

/// Starts a passkey sign-up for `email` with `key` and returns the
/// finish step's reply.
async fn start_passkey_sign_up(site: &Site, key: &mut Passkey, email: &str) -> Reply {
    let started = site
        .json(
            "/account/passkeys/sign-up/start",
            json!({ "email": email, "terms": true }),
            None,
        )
        .await
        .json();
    let credential = create(key, &site.origin, &started["options"]).await;
    site.json(
        "/account/passkeys/sign-up/finish",
        json!({ "ceremony": started["ceremony"], "credential": credential }),
        None,
    )
    .await
}

/// Anyone can start a passkey sign-up for any address with their own
/// authenticator. For an address that already has an account, the server
/// answers as for any other, adds no passkey and mails that address a
/// sign-in link, so one click on the mail can't hand the account to a
/// stranger's passkey. A passkey held before the address got its account
/// doesn't confirm afterwards either.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_passkey_sign_up_for_an_existing_account_adds_no_passkey() {
    let outbox = Outbox::default();
    let site = site(
        "alice@example.com, bob@example.com",
        Box::new(outbox.clone()),
    )
    .await;
    site.form(
        "/account/email-link",
        &[("email", "alice@example.com")],
        None,
    )
    .await;
    let alice = site
        .follow(&link_in(&outbox.take().pop().unwrap()))
        .await
        .session_cookie()
        .expect("signed up");

    // A stranger signs up with Alice's address and their own passkey.
    let mut stranger = passkey();
    let finished = start_passkey_sign_up(&site, &mut stranger, "alice@example.com").await;
    assert_eq!(
        (finished.status, finished.json()),
        (StatusCode::OK, check_email())
    );
    assert_eq!(count(&site.database(), "pending_passkeys").await, 0);
    let mail = outbox.take().pop().expect("a mail to Alice");
    assert_eq!(mail.to, "alice@example.com");
    assert_eq!(mail.subject, "Sign in to Noura");
    assert!(
        mail.text.contains("didn't add their passkey"),
        "{}",
        mail.text
    );
    let link = link_in(&mail);
    assert!(link.starts_with(&format!("{}/account/email-link?token=", site.base)));

    // The stranger's passkey signs in to nothing, before or after Alice
    // follows the link, which signs her in.
    let refused = passkey_sign_in(&site, &mut stranger).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(refused.json()["error"], "passkey_invalid");
    let signed_in = site
        .follow(&link)
        .await
        .session_cookie()
        .expect("signed in");
    for cookie in [&alice, &signed_in] {
        let page = account_page(&site, cookie).await;
        assert!(page.body.contains("alice@example.com"));
        assert!(page.body.contains("You have 0 passkeys."), "{}", page.body);
    }
    let refused = passkey_sign_in(&site, &mut stranger).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(refused.json()["error"], "passkey_invalid");
    assert_eq!(count(&site.database(), "passkeys").await, 0);

    // A stranger's passkey held for Bob's address before Bob signs up with
    // a link doesn't confirm once his account exists.
    let finished = start_passkey_sign_up(&site, &mut stranger, "bob@example.com").await;
    assert_eq!(finished.status, StatusCode::OK);
    let confirmation = outbox.take().pop().expect("a confirmation");
    assert_eq!(confirmation.subject, "Confirm your Noura account");
    site.form("/account/email-link", &[("email", "bob@example.com")], None)
        .await;
    site.follow(&link_in(&outbox.take().pop().unwrap()))
        .await
        .session_cookie()
        .expect("Bob signed up");
    let late = site.follow(&link_in(&confirmation)).await;
    assert_eq!(late.status, StatusCode::BAD_REQUEST);
    assert!(late.session_cookie().is_none());
    assert_eq!(count(&site.database(), "passkeys").await, 0);
    assert_eq!(count(&site.database(), "pending_passkeys").await, 0);
    let refused = passkey_sign_in(&site, &mut stranger).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(refused.json()["error"], "passkey_invalid");
}

/// A passkey's user handle derives from the server secret, so the sign-up
/// ceremony that anyone can start with an email shows no account ID, and
/// every passkey of the account carries the same handle (§14).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn passkeys_carry_a_user_handle_and_no_account_id() {
    let outbox = Outbox::default();
    let site = site("dana@example.com", Box::new(outbox.clone())).await;
    let account = site.store.account_id("dana@example.com").unwrap();
    let handle = json!(sync_protocol::types::to_base64url(
        &site.store.passkey_user_handle(account).unwrap()
    ));
    let started = site
        .json(
            "/account/passkeys/sign-up/start",
            json!({ "email": "dana@example.com", "terms": true }),
            None,
        )
        .await
        .json();
    let user = &started["options"]["publicKey"]["user"]["id"];
    assert_eq!(user, &handle);
    assert_ne!(
        user,
        &json!(sync_protocol::types::to_base64url(&account.0)),
        "the ceremony shows no account ID"
    );
    let mut key = passkey();
    let cookie = passkey_sign_up(&site, &outbox, &mut key, "dana@example.com").await;
    let added = site
        .json("/account/passkeys/add/start", json!({}), Some(&cookie))
        .await
        .json();
    assert_eq!(added["options"]["publicKey"]["user"]["id"], handle);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_second_passkey_signs_in_like_the_first() {
    let outbox = Outbox::default();
    let site = site("carol@example.com", Box::new(outbox.clone())).await;
    let mut laptop = passkey();
    let cookie = passkey_sign_up(&site, &outbox, &mut laptop, "carol@example.com").await;

    let mut phone = passkey();
    let started = site
        .json("/account/passkeys/add/start", json!({}), Some(&cookie))
        .await;
    assert_eq!(started.status, StatusCode::OK, "{}", started.body);
    let started = started.json();
    assert_eq!(
        started["options"]["publicKey"]["authenticatorSelection"]["residentKey"],
        "required"
    );
    assert_eq!(
        started["options"]["publicKey"]["authenticatorSelection"]["requireResidentKey"],
        true
    );
    let credential = create(&mut phone, &site.origin, &started["options"]).await;
    let added = site
        .json(
            "/account/passkeys/add/finish",
            json!({ "ceremony": started["ceremony"], "credential": credential }),
            Some(&cookie),
        )
        .await;
    assert_eq!(added.json()["status"], "added");
    assert!(
        account_page(&site, &cookie)
            .await
            .body
            .contains("You have 2 passkeys.")
    );

    for key in [&mut laptop, &mut phone] {
        let signed_in = passkey_sign_in(&site, key).await;
        assert_eq!(signed_in.status, StatusCode::OK, "{}", signed_in.body);
        let session = signed_in.session_cookie().unwrap();
        assert!(
            account_page(&site, &session)
                .await
                .body
                .contains("carol@example.com")
        );
    }

    // Adding a passkey needs a web session.
    let refused = site
        .json("/account/passkeys/add/start", json!({}), None)
        .await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn passkeys_bind_to_the_public_origin() {
    let outbox = Outbox::default();
    let site = site("dan@example.com", Box::new(outbox.clone())).await;
    let mut key = passkey();
    let started = site
        .json(
            "/account/passkeys/sign-up/start",
            json!({ "email": "dan@example.com", "terms": true }),
            None,
        )
        .await
        .json();
    // A page at another origin creates the credential.
    let elsewhere = "http://localhost:1";
    let credential = create(&mut key, elsewhere, &started["options"]).await;
    let finished = site
        .json(
            "/account/passkeys/sign-up/finish",
            json!({ "ceremony": started["ceremony"], "credential": credential }),
            None,
        )
        .await;
    assert_eq!(finished.status, StatusCode::BAD_REQUEST);
    assert_eq!(finished.json()["error"], "passkey_invalid");
    assert!(outbox.take().is_empty());

    // Every post must come from the server's own pages.
    let foreign = site
        .http
        .post(format!("{}/account/email-link", site.base))
        .header("origin", "https://evil.example")
        .header("content-type", "application/x-www-form-urlencoded")
        .body("email=dan%40example.com");
    assert_eq!(site.send(foreign).await.status, StatusCode::FORBIDDEN);
    let missing = site
        .http
        .post(format!("{}/account/passkeys/sign-up/start", site.base))
        .body(json!({ "email": "dan@example.com", "terms": true }).to_string());
    assert_eq!(site.send(missing).await.status, StatusCode::FORBIDDEN);
    assert!(outbox.take().is_empty());
}

#[test]
fn the_public_origin_is_https_except_on_loopback() {
    let bound = "127.0.0.1:8080".parse().unwrap();
    let anywhere = "0.0.0.0:8080".parse().unwrap();
    for (configured, address, expected) in [
        (
            Some("https://sync.example.com"),
            anywhere,
            Ok("https://sync.example.com"),
        ),
        (
            Some("http://localhost:8080"),
            bound,
            Ok("http://localhost:8080"),
        ),
        (None, bound, Ok("http://localhost:8080")),
        (Some("http://sync.example.com"), anywhere, Err(())),
        (Some("http://192.168.1.4:8080"), anywhere, Err(())),
        (None, anywhere, Err(())),
    ] {
        let origin = sync_server::public_origin(configured, address);
        assert_eq!(
            origin.as_ref().map(PublicOrigin::as_str).map_err(|_| ()),
            expected,
            "{configured:?} on {address}"
        );
    }
}

#[test]
fn serve_refuses_a_plain_http_origin_away_from_loopback() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let migrated = std::process::Command::new(env!("CARGO_BIN_EXE_sync-server"))
        .args(["migrate", "--data"])
        .arg(&data)
        .output()
        .unwrap();
    assert!(migrated.status.success());
    let served = std::process::Command::new(env!("CARGO_BIN_EXE_sync-server"))
        .args([
            "serve",
            "--listen",
            "127.0.0.1:0",
            "--origin",
            "http://sync.example.com",
            "--data",
        ])
        .arg(&data)
        .output()
        .unwrap();
    assert!(!served.status.success());
    let stderr = String::from_utf8_lossy(&served.stderr);
    assert!(stderr.contains("isn't HTTPS"), "{stderr}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_database_holds_tokens_only_as_hashes_and_no_session_expiry() {
    let outbox = Outbox::default();
    let site = site(
        "erin@example.com,gale@example.com",
        Box::new(outbox.clone()),
    )
    .await;
    let mut key = passkey();
    let passkey_cookie = passkey_sign_up(&site, &outbox, &mut key, "erin@example.com").await;
    // A passkey sign-up whose confirmation link waits in the mail.
    let held = held_passkey_link(&site, &outbox, &mut passkey(), "gale@example.com").await;
    let link_cookie = {
        site.form(
            "/account/email-link",
            &[("email", "erin@example.com")],
            None,
        )
        .await;
        site.follow(&link_in(&outbox.take().pop().unwrap()))
            .await
            .session_cookie()
            .unwrap()
    };
    // An unused link stays in the database until it expires.
    site.form(
        "/account/email-link",
        &[("email", "erin@example.com")],
        None,
    )
    .await;
    let pending_link = link_in(&outbox.take().pop().unwrap());
    // A device session, as ticket 47's device grant will create one.
    let device_token: [u8; 32] = sync_protocol::crypto::random_array().unwrap();
    let account = site.store.account_id("erin@example.com").unwrap();
    site.store
        .create_session(
            device_token,
            sync_store::Session::new(account, sync_protocol::types::Id([7; 16])),
        )
        .await
        .unwrap();

    let tokens: Vec<Vec<u8>> = [&passkey_cookie, &link_cookie]
        .iter()
        .map(|c| c.trim_start_matches("noura_session=").to_owned())
        .chain(
            [&pending_link, &held]
                .map(|link| link.split("token=").nth(1).expect("a token").to_owned()),
        )
        .map(|text| {
            sync_protocol::types::from_base64url::<32>(&text)
                .expect("a 32-byte token")
                .to_vec()
        })
        .chain([device_token.to_vec()])
        .collect();
    // An enrollment challenge, which a recovery proof answers.
    let challenge = site
        .store
        .challenge(sync_store::Session::new(
            account,
            sync_protocol::types::Id([7; 16]),
        ))
        .await
        .unwrap()
        .challenge;
    let values = every_value(&site.database()).await;
    let challenge_hash = sync_protocol::crypto::hash(&challenge.0);
    for (table, column, value) in &values {
        assert!(
            !contains(value, &challenge.0),
            "{table}.{column} holds a challenge"
        );
    }
    assert!(
        values
            .iter()
            .any(|(_, column, value)| column == "challenge_hash" && value == &challenge_hash.0),
        "the challenge's hash is stored"
    );
    for token in &tokens {
        let text = sync_protocol::types::to_base64url(token);
        let hash = sync_protocol::crypto::hash(token);
        for (table, column, value) in &values {
            assert!(
                !contains(value, token) && !contains(value, text.as_bytes()),
                "{table}.{column} holds a token"
            );
        }
        assert!(
            values
                .iter()
                .any(|(_, column, value)| column == "token_hash" && value == &hash.0),
            "the token's hash is stored"
        );
    }
    for table in ["sessions", "web_sessions"] {
        let columns = columns(&site.database(), table).await;
        assert!(
            !columns
                .iter()
                .any(|c| c.contains("expir") || c.contains("time") || c.contains("created")),
            "{table} has {columns:?}"
        );
    }

    // Signing out of the pages ends the web session.
    let out = site
        .form("/account/sign-out", &[], Some(&link_cookie))
        .await;
    assert_eq!(out.status, StatusCode::SEE_OTHER);
    assert_eq!(out.headers["location"], "/account/sign-in");
    let page = site.get("/account", Some(&link_cookie)).await;
    assert_eq!(page.status, StatusCode::SEE_OTHER);
    account_page(&site, &passkey_cookie).await;
    assert_eq!(count(&site.database(), "web_sessions").await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_account_id_derives_from_its_email_under_the_server_secret() {
    let outbox = Outbox::default();
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let first = site_in(
        dir,
        data.clone(),
        "frank@example.com",
        Box::new(outbox.clone()),
    )
    .await;
    first
        .form(
            "/account/email-link",
            &[("email", "Frank@Example.com")],
            None,
        )
        .await;
    first.follow(&link_in(&outbox.take().pop().unwrap())).await;
    let secret: [u8; 32] = std::fs::read(data.join(sync_server::data::SECRET_FILE))
        .unwrap()
        .try_into()
        .unwrap();
    let expected = sync_protocol::ids::account_id(
        &sync_protocol::types::SecretKey(secret),
        "frank@example.com",
    );
    let stored = every_value(&first.database())
        .await
        .into_iter()
        .find(|(table, column, _)| table == "account_emails" && column == "account")
        .map(|(_, _, value)| value)
        .expect("the account row");
    assert_eq!(stored, expected.0);

    // After a restore that lost the account, signing up again with that
    // email under the same secret gets the same ID.
    let restored_dir = tempfile::tempdir().unwrap();
    let restored_data = restored_dir.path().join("data");
    std::fs::create_dir_all(&restored_data).unwrap();
    std::fs::write(restored_data.join(sync_server::data::SECRET_FILE), secret).unwrap();
    let second = site_in(
        restored_dir,
        restored_data,
        "frank@example.com",
        Box::new(outbox.clone()),
    )
    .await;
    second
        .form(
            "/account/email-link",
            &[("email", "frank@EXAMPLE.com")],
            None,
        )
        .await;
    second.follow(&link_in(&outbox.take().pop().unwrap())).await;
    let again = every_value(&second.database())
        .await
        .into_iter()
        .find(|(table, column, _)| table == "account_emails" && column == "account")
        .map(|(_, _, value)| value)
        .unwrap();
    assert_eq!(again, expected.0);
    // The secret lives outside the database: no row holds it.
    for (table, column, value) in every_value(&second.database()).await {
        assert!(
            !contains(&value, &secret),
            "{table}.{column} holds the secret"
        );
    }
}

/// Review of `0eef7d5`: the server lowercases only an email's ASCII letters
/// before it derives the account ID (§14), as `sync-v2-ids.json` pins.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_ascii_letters_lowercase_before_the_account_id_derives() {
    let outbox = Outbox::default();
    let site = site("Åsa@example.se", Box::new(outbox.clone())).await;
    site.form("/account/email-link", &[("email", "ÅSA@Example.SE")], None)
        .await;
    let mail = outbox.take().pop().expect("the address is allowed");
    assert_eq!(mail.to, "Åsa@example.se");
    site.follow(&link_in(&mail)).await;
    // `åsa@example.se` is another address: the allowlist doesn't hold it.
    site.form("/account/email-link", &[("email", "åsa@example.se")], None)
        .await;
    assert!(outbox.take().is_empty());

    let ids: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/workspace-format/fixtures/sync-v2-ids.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let fixture_id = |email: &str| {
        ids["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["kind"] == "account_id" && c["email"] == email)
            .map(|c| c["expect"].as_str().unwrap().to_owned())
            .unwrap()
    };
    assert_eq!(fixture_id("ÅSA@Example.se"), fixture_id("Åsa@example.se"));
    assert_ne!(fixture_id("Åsa@example.se"), fixture_id("åsa@example.se"));
    let secret: [u8; 32] = std::fs::read(site.data.join(sync_server::data::SECRET_FILE))
        .unwrap()
        .try_into()
        .unwrap();
    let stored = every_value(&site.database())
        .await
        .into_iter()
        .find(|(table, column, _)| table == "account_emails" && column == "account")
        .map(|(_, _, value)| value)
        .unwrap();
    assert_eq!(
        stored,
        sync_protocol::ids::account_id(&sync_protocol::types::SecretKey(secret), "ÅSA@Example.se")
            .0
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_failed_send_leaves_no_usable_link() {
    let broken = Broken::default();
    let site = site("gina@example.com", Box::new(broken.clone())).await;
    let reply = site
        .form(
            "/account/email-link",
            &[("email", "gina@example.com")],
            None,
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(count(&site.database(), "magic_links").await, 0);

    let mut key = passkey();
    let started = site
        .json(
            "/account/passkeys/sign-up/start",
            json!({ "email": "gina@example.com", "terms": true }),
            None,
        )
        .await
        .json();
    let credential = create(&mut key, &site.origin, &started["options"]).await;
    let finished = site
        .json(
            "/account/passkeys/sign-up/finish",
            json!({ "ceremony": started["ceremony"], "credential": credential }),
            None,
        )
        .await;
    assert_eq!(finished.status, StatusCode::OK);
    assert_eq!(count(&site.database(), "pending_passkeys").await, 0);
    assert_eq!(*broken.0.lock().unwrap(), 8, "both mails took 4 tries");
}

/// A fake SMTP server that takes messages over plain SMTP and keeps their
/// data.
async fn fake_smtp() -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let received = Arc::new(Mutex::new(Vec::new()));
    let kept = received.clone();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let kept = kept.clone();
            tokio::spawn(async move {
                let (read, mut write) = stream.into_split();
                let mut lines = BufReader::new(read).lines();
                write.write_all(b"220 fake ESMTP\r\n").await.unwrap();
                let mut data: Option<String> = None;
                while let Ok(Some(line)) = lines.next_line().await {
                    if let Some(body) = data.as_mut() {
                        if line == "." {
                            kept.lock().unwrap().push(std::mem::take(body));
                            data = None;
                            write.write_all(b"250 queued\r\n").await.unwrap();
                        } else {
                            body.push_str(&line);
                            body.push('\n');
                        }
                        continue;
                    }
                    let verb = line
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_ascii_uppercase();
                    let answer: &[u8] = match verb.as_str() {
                        "EHLO" | "HELO" => b"250 fake\r\n",
                        "DATA" => {
                            data = Some(String::new());
                            b"354 go ahead\r\n"
                        }
                        "QUIT" => {
                            write.write_all(b"221 bye\r\n").await.unwrap();
                            return;
                        }
                        _ => b"250 ok\r\n",
                    };
                    write.write_all(answer).await.unwrap();
                }
            });
        }
    });
    (port, received)
}

/// A fake Resend endpoint that keeps each request's JSON and answers 200,
/// or, when `fail` is set, 500 with a detail that names the recipient, as
/// providers' errors do.
async fn fake_resend(fail: bool) -> (String, Arc<Mutex<Vec<(String, Value)>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/emails", listener.local_addr().unwrap());
    let received = Arc::new(Mutex::new(Vec::new()));
    let kept = received.clone();
    let app = axum::Router::new().route(
        "/emails",
        axum::routing::post(move |headers: axum::http::HeaderMap, body: String| {
            let kept = kept.clone();
            async move {
                let auth = headers["authorization"].to_str().unwrap().to_owned();
                let body: Value = serde_json::from_str(&body).unwrap();
                let detail = format!("can't deliver to {}", body["to"][0]);
                kept.lock().unwrap().push((auth, body));
                if fail {
                    (axum::http::StatusCode::INTERNAL_SERVER_ERROR, detail)
                } else {
                    (axum::http::StatusCode::OK, "{\"id\":\"1\"}".to_owned())
                }
            }
        }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, received)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn configuration_picks_smtp_or_resend_and_a_failed_send_leaves_no_link() {
    // SMTP through lettre.
    let (port, received) = fake_smtp().await;
    let smtp = Smtp::from_url(&format!("smtp://127.0.0.1:{port}")).unwrap();
    let site = site("hana@example.com", Box::new(smtp)).await;
    site.form(
        "/account/email-link",
        &[("email", "hana@example.com")],
        None,
    )
    .await;
    let message = received
        .lock()
        .unwrap()
        .pop()
        .expect("SMTP got the message");
    assert!(message.contains("Subject: Sign in to Noura"), "{message}");
    // lettre sends the text as quoted-printable, which mail apps decode.
    assert!(message.contains("Content-Transfer-Encoding: quoted-printable"));
    let decoded = message.replace("=\n", "").replace("=3D", "=");
    let link = decoded
        .split_whitespace()
        .find(|w| w.starts_with(&format!("{}/account/email-link?token=", site.base)))
        .expect("the link")
        .to_owned();
    assert_eq!(
        site.follow(&link).await.status,
        StatusCode::SEE_OTHER,
        "{message}"
    );

    // Resend's HTTPS API.
    let (endpoint, received) = fake_resend(false).await;
    let resend = Resend::new("re_test_key".into(), Some(endpoint));
    let site = self::site("hana@example.com", Box::new(resend)).await;
    site.form(
        "/account/email-link",
        &[("email", "hana@example.com")],
        None,
    )
    .await;
    let (auth, body) = received
        .lock()
        .unwrap()
        .pop()
        .expect("Resend got the message");
    assert_eq!(auth, "Bearer re_test_key");
    assert_eq!(body["to"], json!(["hana@example.com"]));
    assert_eq!(body["subject"], "Sign in to Noura");
    let text = body["text"].as_str().unwrap();
    let link = text
        .split_whitespace()
        .find(|w| w.starts_with("http"))
        .unwrap();
    assert_eq!(site.follow(link).await.status, StatusCode::SEE_OTHER);

    // A send that fails leaves no link behind, with either transport, and
    // reports only the failure's kind, never the provider's text.
    let (endpoint, _) = fake_resend(true).await;
    let mail = Mail {
        from: "Noura <noura@example.com>".into(),
        to: "hana@example.com".into(),
        subject: "Sign in to Noura".into(),
        text: "a link".into(),
        key: "a-key".into(),
    };
    let failed = Resend::new("re_test_key".into(), Some(endpoint.clone()))
        .send(&mail)
        .await
        .unwrap_err();
    assert_eq!(
        failed,
        MailError::Status {
            status: 500,
            retry_after: None
        }
    );
    assert!(!failed.to_string().contains("hana"), "{failed}");
    let site = self::site(
        "hana@example.com",
        Box::new(Resend::new("re_test_key".into(), Some(endpoint))),
    )
    .await;
    site.form(
        "/account/email-link",
        &[("email", "hana@example.com")],
        None,
    )
    .await;
    assert_eq!(count(&site.database(), "magic_links").await, 0);
    let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let unreachable = Smtp::from_url(&format!("smtp://127.0.0.1:{port}")).unwrap();
    assert_eq!(
        unreachable.send(&mail).await.unwrap_err(),
        MailError::Unreachable
    );
    let site = self::site(
        "hana@example.com",
        Box::new(Smtp::from_url(&format!("smtp://127.0.0.1:{port}")).unwrap()),
    )
    .await;
    site.form(
        "/account/email-link",
        &[("email", "hana@example.com")],
        None,
    )
    .await;
    assert_eq!(count(&site.database(), "magic_links").await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_pages_are_plain_forms_under_a_policy_that_blocks_inline_scripts() {
    let outbox = Outbox::default();
    let site = site("ivy@example.com", Box::new(outbox.clone())).await;
    site.form("/account/email-link", &[("email", "ivy@example.com")], None)
        .await;
    let link = link_in(&outbox.take().pop().unwrap());
    let cookie = site.follow(&link).await.session_cookie().unwrap();
    let path = link.strip_prefix(&site.base).unwrap().to_owned();
    for (path, cookie) in [
        ("/account/sign-in", None),
        ("/account/sign-up", None),
        ("/account", Some(cookie.as_str())),
        (path.as_str(), None),
        ("/account/confirm?token=x", None),
    ] {
        let page = site.get(path, cookie).await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        let policy = page.headers["content-security-policy"].to_str().unwrap();
        assert!(
            policy.contains("script-src 'self' 'wasm-unsafe-eval'"),
            "{policy}"
        );
        assert!(!policy.contains("unsafe-inline"), "{policy}");
        assert!(policy.contains("font-src 'self'"), "{policy}");
        assert!(policy.contains("default-src 'none'"));
        assert_eq!(page.headers["x-content-type-options"], "nosniff");
        // Every script loads from a file; no element carries an inline
        // handler.
        let mut rest = page.body.as_str();
        while let Some(at) = rest.find("<script") {
            let tag_end = rest[at..].find('>').unwrap() + at;
            assert!(
                rest[at..tag_end].contains(" src=\"/account/assets/"),
                "{path}: inline script"
            );
            assert!(
                rest[tag_end + 1..].starts_with("</script>"),
                "{path}: script body"
            );
            rest = &rest[tag_end..];
        }
        assert!(
            !has_inline_handler(&page.body),
            "{path} holds an inline handler"
        );
        // The email forms post without script.
        assert!(page.body.contains("<form") || path.starts_with("/account/confirm"));
    }
    let sign_in = site.get("/account/sign-in", None).await.body;
    // The email form posts without script; the discoverable passkey form
    // waits hidden for account-web.
    assert!(sign_in.contains("<form class=\"passkey-only\" data-passkey=\"sign-in\" hidden>"));
    assert!(sign_in.contains("<button type=\"button\" data-passkey-start>"));
    assert!(sign_in.contains("<form method=\"post\" action=\"/account/email-link\">"));
    assert!(sign_in.contains("<button type=\"submit\""));

    let sign_up = site.get("/account/sign-up", None).await.body;
    assert!(!sign_up.contains("We email you a link that confirms your address."));
    for asset in [
        "account.css",
        "account.js",
        "email_link.js",
        "manrope-latin-wght-normal.woff2",
        "manrope-latin-ext-wght-normal.woff2",
    ] {
        let reply = site.get(&format!("/account/assets/{asset}"), None).await;
        assert_eq!(reply.status, StatusCode::OK, "{asset}");
        assert!(reply.headers.contains_key("content-security-policy"));
    }
    assert_eq!(
        site.get("/account/assets/..%2Fsecret", None).await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_shared_note_s_report_names_the_note_and_not_its_link() {
    use sync_protocol::types::{to_base64url, to_hex};
    use sync_store::conformance::{Link, World};

    let site = site("", Box::new(Outbox::default())).await;
    let world = World::on(site.store.clone(), 1).await;
    let link = Link::new();
    site.store
        .create_share(
            world.devices[0].session,
            world.workspace,
            link.creation(world.domain, 30, "Tomatoes in May."),
        )
        .await
        .unwrap();
    let token = to_base64url(&link.token);
    let page = site.get(&format!("/s/{token}"), None).await;
    assert_eq!(page.status, StatusCode::OK);

    let start = page.body.find("mailto:").expect("a report link");
    let report = page.body[start..].split('"').next().unwrap();
    assert_eq!(
        report,
        format!(
            "mailto:hello@noura.app?subject=Report%20shared%20note&amp;body=Note%20ID%3A%20{}",
            to_hex(&link.hash().0)
        )
    );
    assert!(
        !page.body.contains(&token),
        "the page holds the link's token"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn root_redirects_to_account() {
    let site = site("", Box::new(sync_server::accounts::NoMail)).await;
    let reply = site.get("/", None).await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER);
    assert_eq!(reply.headers["location"], "/account");
}

/// `POST /v2/account/reset-code` emails 8 characters of the device grant's
/// alphabet to the account's address, and `POST /v2/account/reset` answers
/// a wrong code with `reset_code_invalid` (§7).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reset_code_goes_to_the_accounts_address() {
    use sync_protocol::codec::{Decode, Encode};

    let outbox = Outbox::default();
    let site = site("ana@example.com", Box::new(outbox.clone())).await;
    let store = site.store.clone();
    let link = store
        .issue_magic_link("ana@example.com")
        .await
        .expect("a link");
    let (account, _) = store
        .sign_in_with_magic_link(&link)
        .await
        .expect("signed in")
        .expect("a session");
    let keys = sync_key_envelope::v2::DeviceKeys::generate().expect("random");
    let session = sync_store::Session::new(account, keys.device());
    let token: [u8; 32] = sync_protocol::crypto::random_array().expect("random");
    store
        .create_session(token, session)
        .await
        .expect("a session");
    let bearer = sync_protocol::types::to_base64url(&token);

    let http = reqwest::Client::new();
    let sent = http
        .post(format!("{}/v2/account/reset-code", site.base))
        .bearer_auth(&bearer)
        .send()
        .await
        .expect("answered");
    assert!(sent.status().is_success(), "{}", sent.status());
    let mail = outbox.0.lock().unwrap().last().cloned().expect("a mail");
    assert_eq!(mail.to, "ana@example.com");
    let code = between(&mail.text, "code is ", ".").replace('-', "");
    assert_eq!(code.len(), 8);

    let wrong = sync_protocol::messages::ResetRequest {
        code: sync_protocol::codec::Text("BBBBBBBC".into()),
        genesis: sync_protocol::codec::Nested(sync_key_envelope::v2::genesis_link(&keys, account)),
    };
    let reply = http
        .post(format!("{}/v2/account/reset", site.base))
        .bearer_auth(&bearer)
        .header("content-type", sync_protocol::messages::MEDIA_TYPE)
        .body(wrong.to_bytes())
        .send()
        .await
        .expect("answered");
    assert_eq!(reply.status().as_u16(), 400);
    let body = reply.bytes().await.expect("a body");
    let error = sync_protocol::messages::ErrorBody::from_bytes(&body).expect("an error");
    assert_eq!(error.code.as_str(), "reset_code_invalid");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sign_up_requires_accepting_terms_and_privacy() {
    let outbox = Outbox::default();
    let site = site("ada@example.com", Box::new(outbox.clone())).await;

    let page = site.get("/account/sign-up", None).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("name=\"flow\" value=\"sign-up\""));
    assert!(
        page.body
            .contains("name=\"terms\" type=\"checkbox\" value=\"yes\" required")
    );
    assert!(page.body.contains("https://noura.app/terms/"));
    assert!(page.body.contains("https://noura.app/privacy/"));

    // Email sign-up without terms=yes returns 400 and sends no mail.
    let refused = site
        .form(
            "/account/email-link",
            &[("email", "ada@example.com"), ("flow", "sign-up")],
            None,
        )
        .await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert!(refused.body.contains("Accept the terms"));
    assert!(outbox.take().is_empty());

    // Email sign-up with terms=yes succeeds and sends mail.
    let accepted = site
        .form(
            "/account/email-link",
            &[
                ("email", "ada@example.com"),
                ("flow", "sign-up"),
                ("terms", "yes"),
            ],
            None,
        )
        .await;
    assert_eq!(accepted.status, StatusCode::OK);
    assert_eq!(outbox.take().len(), 1);

    // Passkey sign-up without terms=true returns 400 terms_required.
    let passkey_refused = site
        .json(
            "/account/passkeys/sign-up/start",
            json!({ "email": "ada@example.com" }),
            None,
        )
        .await;
    assert_eq!(passkey_refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(passkey_refused.json()["error"], "terms_required");
}

/// One answer of [`scripted_resend`]: the status, the seconds in
/// `retry-after`, and the error's name.
type Answer = (u16, Option<u64>, &'static str);

/// What a request to [`scripted_resend`] held: its idempotency key and body.
type Asked = Arc<Mutex<Vec<(String, Value)>>>;

/// A fake Resend endpoint that gives each of `answers` once, then 200, and
/// keeps every request.
async fn scripted_resend(answers: &[Answer]) -> (Box<Resend>, Asked) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/emails", listener.local_addr().unwrap());
    let asked = Asked::default();
    let kept = asked.clone();
    let answers = Arc::new(Mutex::new(Vec::from(answers).into_iter()));
    let app = axum::Router::new().route(
        "/emails",
        axum::routing::post(move |headers: axum::http::HeaderMap, body: String| {
            let key = headers["idempotency-key"].to_str().unwrap().to_owned();
            let body = serde_json::from_str(&body).unwrap();
            kept.lock().unwrap().push((key, body));
            let answer = answers.lock().unwrap().next();
            async move {
                let (status, wait, name) = answer.unwrap_or((200, None, ""));
                let mut reply = axum::http::Response::builder().status(status);
                if let Some(seconds) = wait {
                    reply = reply.header("retry-after", seconds);
                }
                reply
                    .body(axum::body::Body::from(json!({ "name": name }).to_string()))
                    .unwrap()
            }
        }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (
        Box::new(Resend::new("re_test_key".into(), Some(url))),
        asked,
    )
}

impl Site {
    async fn ask_for_link(&self, email: &str) -> Reply {
        self.form("/account/email-link", &[("email", email)], None)
            .await
    }
}

/// A passing failure gets another try with the same key and the same
/// message, so Resend sends one email however often it saw the request.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_send_that_fails_once_then_works_sends_one_email() {
    for first in [
        (500, None, "application_error"),
        (409, None, "concurrent_idempotent_requests"),
        (429, None, "rate_limit_exceeded"),
    ] {
        let (resend, asked) = scripted_resend(&[first]).await;
        let site = site("ivy@example.com", resend).await;
        assert_eq!(
            site.ask_for_link("ivy@example.com").await.status,
            StatusCode::OK
        );
        let asked = std::mem::take(&mut *asked.lock().unwrap());
        assert_eq!(asked.len(), 2, "{first:?}");
        assert!(!asked[0].0.is_empty());
        assert_eq!(asked[0], asked[1], "one key and one message");
        let text = asked[1].1["text"].as_str().unwrap();
        let link = text.split_whitespace().find(|w| w.starts_with("http"));
        let used = site.follow(link.unwrap()).await;
        assert!(used.session_cookie().is_some(), "{}", used.body);
    }

    // Another request is another email.
    let (resend, asked) = scripted_resend(&[]).await;
    let site = site("ivy@example.com", resend).await;
    site.ask_for_link("ivy@example.com").await;
    site.ask_for_link("ivy@example.com").await;
    let asked = asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    assert_ne!(asked[0].0, asked[1].0);
}

/// The server waits as long as the mail service asks, gives up when that's
/// past its 2 minutes or after 3 more tries, and doesn't try again what
/// can't pass.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_retry_follows_the_mail_service() {
    let busy = (503, None, "service_unavailable");
    for (answers, tries, waited) in [
        (vec![(429, Some(1), "rate_limit_exceeded")], 2, 1),
        (vec![(429, Some(600), "rate_limit_exceeded")], 1, 0),
        (vec![(429, Some(u64::MAX), "rate_limit_exceeded")], 1, 0),
        (vec![busy; 9], 4, 0),
        (vec![(429, Some(1), "daily_quota_exceeded")], 1, 0),
        (vec![(429, Some(1), "monthly_quota_exceeded")], 1, 0),
        (vec![(422, None, "validation_error")], 1, 0),
        (vec![(403, None, "validation_error")], 1, 0),
    ] {
        let (resend, asked) = scripted_resend(&answers).await;
        let site = site("ivy@example.com", resend).await;
        let start = std::time::Instant::now();
        site.ask_for_link("ivy@example.com").await;
        assert!(start.elapsed() >= Duration::from_secs(waited));
        assert_eq!(asked.lock().unwrap().len(), tries, "{answers:?}");
        let left = i64::from(tries == 2);
        assert_eq!(count(&site.database(), "magic_links").await, left);
    }
}

/// Fails the first try of each message after the store's clock ran for
/// almost 10 minutes, then keeps the message.
#[derive(Clone, Default)]
struct SlowStart {
    store: Arc<std::sync::OnceLock<Arc<Store<SqliteBackend>>>>,
    tried: Arc<Mutex<Vec<String>>>,
    sent: Outbox,
}

impl MailTransport for SlowStart {
    fn send<'a>(&'a self, mail: &'a Mail) -> SendFuture<'a> {
        let mut tried = self.tried.lock().unwrap();
        if tried.contains(&mail.key) {
            return self.sent.send(mail);
        }
        tried.push(mail.key.clone());
        let store = self.store.get().expect("a store");
        store.clock().advance(Duration::from_secs(580));
        Box::pin(async { Err(MailError::Unreachable) })
    }
}

/// A link's 10 minutes count from the email that went out.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_link_sent_late_still_works_for_ten_minutes() {
    let mailer = SlowStart::default();
    let site = site("jo@example.com, kim@example.com", Box::new(mailer.clone())).await;
    assert!(mailer.store.set(site.store.clone()).is_ok());

    site.ask_for_link("jo@example.com").await;
    let magic = link_in(&mailer.sent.take().pop().expect("a link"));
    site.store.clock().advance(Duration::from_secs(580));
    assert!(site.follow(&magic).await.session_cookie().is_some());

    let mut key = passkey();
    start_passkey_sign_up(&site, &mut key, "kim@example.com").await;
    let confirmation = link_in(&mailer.sent.take().pop().expect("a confirmation"));
    site.store.clock().advance(Duration::from_secs(580));
    assert!(site.follow(&confirmation).await.session_cookie().is_some());

    site.ask_for_link("jo@example.com").await;
    let late = link_in(&mailer.sent.take().pop().expect("a link"));
    site.store.clock().advance(Duration::from_secs(601));
    assert_eq!(site.follow(&late).await.status, StatusCode::BAD_REQUEST);
}

/// Fails every send with the failure it holds, or else keeps the message.
#[derive(Clone, Default)]
struct Service {
    failure: Arc<Mutex<Option<MailError>>>,
    sent: Outbox,
}

impl Service {
    fn fail(&self, failure: Option<MailError>) {
        *self.failure.lock().unwrap() = failure;
    }
}

impl MailTransport for Service {
    fn send<'a>(&'a self, mail: &'a Mail) -> SendFuture<'a> {
        match *self.failure.lock().unwrap() {
            Some(error) => Box::pin(async move { Err(error) }),
            None => self.sent.send(mail),
        }
    }
}

const NOTICE: &str = "send email right now. Try again later. Noura works without an account.";

/// Whether the sign-in and sign-up pages both say that mail is down.
async fn says_mail_is_down(site: &Site) -> bool {
    let sign_in = site.get("/account/sign-in", None).await.body;
    let sign_up = site.get("/account/sign-up", None).await.body;
    assert_eq!(sign_in.contains(NOTICE), sign_up.contains(NOTICE));
    sign_in.contains(NOTICE)
}

/// Signs `email` up without spending any of a client's day.
async fn member(site: &Site, email: &str) {
    let link = site.store.issue_magic_link(email).await.unwrap();
    let used = site.store.sign_in_with_magic_link(&link).await.unwrap();
    assert!(used.is_some());
}

/// A used-up quota shows the notice before anyone types an address, and
/// answers a known and an unknown address alike. The next email that goes
/// out takes it down.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_used_up_quota_shows_the_notice_to_every_address_alike() {
    for first in ["known@example.com", "new@example.com"] {
        let service = Service::default();
        let site = open_site(9, Box::new(service.clone())).await;
        member(&site, "known@example.com").await;
        assert!(!says_mail_is_down(&site).await);

        // Whichever address meets the quota first brings up the notice.
        service.fail(Some(MailError::DailyQuota));
        let before = site.ask_for_link(first).await;
        assert!(before.body.contains("Check your email"));
        assert!(says_mail_is_down(&site).await, "{first}");

        let known = site.ask_for_link("known@example.com").await;
        let unknown = site.ask_for_link("other@example.com").await;
        let says = "<h1>We can&#39;t send email</h1>\n\
                    <p>Try again later. Noura works without an account.</p>";
        assert!(known.body.contains(says), "{}", known.body);
        assert_eq!((known.status, &known.body), (unknown.status, &unknown.body));
        let mut key = passkey();
        for email in ["known@example.com", "other@example.com"] {
            let line = start_passkey_sign_up(&site, &mut key, email).await.json();
            assert!(line["message"].as_str().unwrap().contains(NOTICE), "{line}");
        }

        // Mail to one refused address says nothing about the others.
        service.fail(Some(MailError::Refused));
        site.ask_for_link(first).await;
        assert!(says_mail_is_down(&site).await);
        service.fail(None);
        site.ask_for_link(first).await;
        assert_eq!(service.sent.take().len(), 1);
        assert!(!says_mail_is_down(&site).await);
    }
}

/// The notice never moves for a send that only some addresses would get:
/// past a client's day only accounts get mail, and on a server with an
/// allowlist only the addresses on it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_notice_tells_nobody_who_has_an_account() {
    let service = Service::default();
    let site = open_site(1, Box::new(service.clone())).await;
    member(&site, "known@example.com").await;
    site.ask_for_link("first@example.com").await;
    assert_eq!(service.sent.take().len(), 1, "the client's day is full");
    service.fail(Some(MailError::DailyQuota));
    for email in ["known@example.com", "other@example.com"] {
        site.ask_for_link(email).await;
        assert!(!says_mail_is_down(&site).await, "{email}");
    }

    // Nor does the day's count of new accounts show through the notice: the
    // address that came before leaves no trace, known or not.
    let mut shown = Vec::new();
    for before in ["known@example.com", "new@example.com"] {
        let service = Service::default();
        let site = open_site(1, Box::new(service.clone())).await;
        member(&site, "known@example.com").await;
        site.ask_for_link(before).await;
        service.fail(Some(MailError::DailyQuota));
        site.ask_for_link("my-own@example.com").await;
        shown.push(says_mail_is_down(&site).await);
    }
    assert_eq!(shown[0], shown[1]);

    let listed = self::site("alice@example.com", Box::new(service)).await;
    listed.ask_for_link("alice@example.com").await;
    assert!(!says_mail_is_down(&listed).await);
}

/// A known address, an unknown one and one past the client's day get the
/// same bytes back, apart from the address typed, while mail works, while
/// it fails and while the server tries again.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_address_gets_the_same_page() {
    for failure in [None, Some(MailError::Unreachable), Some(MailError::Refused)] {
        let service = Service::default();
        let site = open_site(1, Box::new(service.clone())).await;
        member(&site, "known@example.com").await;
        service.fail(failure);
        let mut answers = Vec::new();
        // The unknown address takes the client's day, so the last is past it.
        for email in [
            "known@example.com",
            "fresh@example.com",
            "extra@example.com",
        ] {
            let request = site
                .http
                .post(format!("{}/account/email-link", site.base))
                .header("origin", &site.origin)
                .header("content-type", "application/x-www-form-urlencoded")
                .body(format!("email={email}"));
            let mut reply = if failure == Some(MailError::Unreachable) {
                site.answer(request).await
            } else {
                site.send(request).await
            };
            reply.headers.remove("date");
            assert!(reply.body.contains(email));
            answers.push((
                reply.status,
                format!("{:?}", reply.headers),
                reply.body.replace(email, "EMAIL"),
            ));
        }
        assert_eq!(answers[0], answers[1], "{failure:?}");
        assert_eq!(answers[0], answers[2], "{failure:?}");
        site.deliveries.idle().await;
        let sent = service.sent.take();
        let to: Vec<_> = sent.iter().map(|mail| mail.to.as_str()).collect();
        match failure {
            None => assert_eq!(to, ["known@example.com", "fresh@example.com"]),
            Some(_) => assert!(to.is_empty()),
        }
    }
}

/// Keeps the log lines of the test's own thread.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Each email that never went out leaves one error line that an alert can
/// match, with the reason and without the address. The runtime has one
/// thread, so the test's subscriber sees the server's lines.
#[tokio::test]
async fn a_failed_send_logs_its_reason_without_the_address() {
    let lines = Lines::default();
    let writer = lines.clone();
    // With one subscriber alive, tracing asks only the thread that first
    // reaches a line whether to log it, and another test's thread says
    // never. A second one makes it ask them all.
    let _second = tracing::Dispatch::new(tracing_subscriber::fmt().finish());
    let _logged = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish(),
    );
    for (failure, reason) in [
        (MailError::DailyQuota, "daily quota is used up"),
        (MailError::MonthlyQuota, "monthly quota is used up"),
        (MailError::Unreachable, "can't be reached"),
    ] {
        let service = Service::default();
        service.fail(Some(failure));
        let site = open_site(9, Box::new(service)).await;
        site.ask_for_link("secret-name@example.com").await;
        let log = String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap();
        let failed: Vec<_> = log
            .lines()
            .filter(|line| line.contains("a sign-in email failed to send"))
            .collect();
        assert_eq!(failed.len(), 1, "{log}");
        assert!(failed[0].contains("ERROR") && failed[0].contains(reason));
        assert!(!log.contains("secret-name"), "{log}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn auth_and_account_pages_localize_and_render_language_switcher() {
    let outbox = Outbox::default();
    let site = site("*", Box::new(outbox.clone())).await;

    let site_ref = &site;
    let get_lang = |path: String, accept: Option<&'static str>, cookie: Option<String>| {
        let mut req = site_ref.http.get(format!("{}{path}", site_ref.base));
        if let Some(accept) = accept {
            req = req.header("accept-language", accept);
        }
        if let Some(cookie) = cookie {
            req = req.header("cookie", cookie);
        }
        async move { site_ref.send(req).await }
    };

    // Sign-in page: EN, FR, ES via Accept-Language + split-pill switcher.
    let en = get_lang("/account/sign-in".into(), Some("en-US,en;q=0.9"), None).await;
    assert_eq!(en.status, StatusCode::OK);
    assert!(en.body.contains("<html lang=\"en\">"));
    assert!(en.body.contains("<h1>Sign in</h1>"));
    assert!(en.body.contains("Sign in with a passkey"));
    assert!(en.body.contains("class=\"lang-switcher\""));
    assert!(en.body.contains("class=\"flag-badge\""));
    assert!(en.body.contains("English"));
    assert!(en.body.contains("Français"));
    assert!(en.body.contains("Español"));
    assert!(
        en.body
            .contains("/account/language?to=fr&amp;back=/account/sign-in")
    );
    assert!(!has_inline_handler(&en.body));

    let fr = get_lang("/account/sign-in".into(), Some("fr-CA,en;q=0.8"), None).await;
    assert!(fr.body.contains("<html lang=\"fr\">"), "{}", fr.body);
    assert!(fr.body.contains("<h1>Connexion</h1>"), "{}", fr.body);
    assert!(fr.body.contains("Courriel"), "{}", fr.body);
    assert!(fr.body.contains("Créer un compte"), "{}", fr.body);

    let es = get_lang("/account/sign-in".into(), Some("es-MX,es;q=0.9"), None).await;
    assert!(es.body.contains("<html lang=\"es\">"), "{}", es.body);
    assert!(es.body.contains("<h1>Iniciar sesión</h1>"), "{}", es.body);
    assert!(es.body.contains("Correo electrónico"), "{}", es.body);
    assert!(es.body.contains("Crear una cuenta"), "{}", es.body);

    // Sign-up page: localized headings, legal links, and switcher.
    let fr_up = get_lang("/account/sign-up".into(), Some("fr"), None).await;
    assert!(fr_up.body.contains("<html lang=\"fr\">"));
    assert!(fr_up.body.contains("<h1>Créer un compte</h1>"));
    assert!(fr_up.body.contains("https://noura.app/fr/terms/"));
    assert!(fr_up.body.contains("https://noura.app/fr/privacy/"));
    assert!(
        fr_up
            .body
            .contains("/account/language?to=es&amp;back=/account/sign-up")
    );

    let es_up = get_lang("/account/sign-up".into(), Some("es"), None).await;
    assert!(es_up.body.contains("<html lang=\"es\">"));
    assert!(es_up.body.contains("<h1>Crear una cuenta</h1>"));
    assert!(es_up.body.contains("https://noura.app/es/terms/"));
    assert!(es_up.body.contains("https://noura.app/es/privacy/"));

    // Check-email response after submitting email-link form in FR and ES.
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs([("email", "ada@example.com")])
        .finish();
    let check_fr = site
        .send(
            site.http
                .post(format!("{}/account/email-link", site.base))
                .header("origin", &site.origin)
                .header("accept-language", "fr")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(body.clone()),
        )
        .await;
    assert_eq!(check_fr.status, StatusCode::OK);
    assert!(check_fr.body.contains("<html lang=\"fr\">"));
    assert!(check_fr.body.contains("<h1>Vérifiez vos courriels</h1>"));

    let check_es = site
        .send(
            site.http
                .post(format!("{}/account/email-link", site.base))
                .header("origin", &site.origin)
                .header("accept-language", "es")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(body),
        )
        .await;
    assert_eq!(check_es.status, StatusCode::OK);
    assert!(check_es.body.contains("<html lang=\"es\">"));
    assert!(check_es.body.contains("<h1>Revisa tu correo</h1>"));

    // Language switcher redirects cleanly to allowed local pages and rejects open redirects.
    let switched = site
        .get("/account/language?to=fr&back=/account/sign-in", None)
        .await;
    assert_eq!(switched.status, StatusCode::SEE_OTHER);
    assert_eq!(
        switched
            .headers
            .get("location")
            .and_then(|v| v.to_str().ok()),
        Some("/account/sign-in")
    );
    let evil = site
        .get("/account/language?to=fr&back=//evil.example/phish", None)
        .await;
    assert_eq!(
        evil.headers.get("location").and_then(|v| v.to_str().ok()),
        Some("/account")
    );

    // Account page renders the split-pill language switcher with flags and native labels.
    let link = site
        .store
        .issue_magic_link("ada@example.com")
        .await
        .unwrap();
    let (_, session_token) = site
        .store
        .sign_in_with_magic_link(&link)
        .await
        .unwrap()
        .unwrap();
    let cookie = format!(
        "noura_session={}",
        sync_protocol::types::to_base64url(&session_token)
    );
    let account = get_lang("/account".into(), Some("fr"), Some(cookie)).await;
    assert_eq!(account.status, StatusCode::OK);
    assert!(account.body.contains("class=\"lang-switcher\""));
    assert!(account.body.contains("class=\"flag-badge\""));
    assert!(account.body.contains("<span>English</span>"));
    assert!(account.body.contains("<span>Français</span>"));
    assert!(account.body.contains("<span>Español</span>"));
    assert!(
        account
            .body
            .contains("/account/language?to=en&amp;back=/account")
    );
    assert!(
        account
            .body
            .contains("/account/language?to=fr&amp;back=/account")
    );
    assert!(
        account
            .body
            .contains("/account/language?to=es&amp;back=/account")
    );
    assert!(!has_inline_handler(&account.body));
}
