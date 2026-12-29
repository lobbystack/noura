//! The compiled `sync-server` binary against the real desktop client, end to
//! end over HTTP: sign-up by emailed link, the device grant through the
//! account pages' forms, enrollment, approval of a second device, sync both
//! ways with a conflict, live co-editing on the realtime channel, attachments
//! on disk, a share link, an invited second account, restarts by SIGTERM and
//! by SIGKILL, and on PostgreSQL a second instance on the same database.
//!
//! Nothing here reaches into the server's store: the test starts the binary
//! as a process, mails go to a Resend-compatible listener the test hosts, and
//! the default rate limits apply. It is opt-in, since it needs the binary:
//!
//! ```sh
//! cargo build -p sync-server
//! NOURA_E2E_SYNC_SERVER_BIN=$PWD/target/debug/sync-server \
//!   cargo test -p app-core --test it sync_binary::sqlite -- --ignored --nocapture
//! NOURA_E2E_SYNC_SERVER_BIN=$PWD/target/debug/sync-server \
//!   NOURA_E2E_POSTGRES_URL=postgres://postgres@127.0.0.1:54330/postgres \
//!   cargo test -p app-core --test it sync_binary::postgres -- --ignored --nocapture
//! ```
//!
//! Give the binary as an absolute path, since the test runs in the crate's
//! folder. `NOURA_E2E_POSTGRES_URL` names a server where the test may create
//! and drop a database of its own. Both instances on PostgreSQL share one
//! data directory, so they share its disk blob store. Passkeys and the share
//! viewer's decryption need a browser and stay out.

use crate::sync_support::{Desktop, Folder, MemorySecrets, NewDesktop, invite_and_join};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use app_core::sync::approval::{Candidate, CandidateStep};
use app_core::sync::device::{DeviceSignIn, Joined, Pause, SignedIn, join};
use app_core::sync::realtime::Channel;
use app_core::sync::workspace::WorkspaceSync;
use app_core::sync::workspace::text::Entered;
use app_core::sync::{KeptHeads, SyncService};
use collab_sandbox::SandboxDocument;
use editor_core::text_mode::{CollabDocument, Utf16Splice};
use sqlx::Connection as _;

const BIN: &str = "NOURA_E2E_SYNC_SERVER_BIN";
const POSTGRES: &str = "NOURA_E2E_POSTGRES_URL";

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "drives the compiled sync-server; set NOURA_E2E_SYNC_SERVER_BIN"]
async fn sqlite() {
    // Boxed: a debug build's frames outgrow a test thread's 2 MB stack.
    Box::pin(run(None)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "drives the compiled sync-server on PostgreSQL; set NOURA_E2E_SYNC_SERVER_BIN and NOURA_E2E_POSTGRES_URL"]
async fn postgres() {
    let url = std::env::var(POSTGRES).expect("NOURA_E2E_POSTGRES_URL names a PostgreSQL server");
    let database = Database::create(&url).await;
    Box::pin(run(Some(&database))).await;
}

/// A mail transport the server reaches as Resend's API: it keeps each
/// message's recipient and text.
struct MailSink {
    endpoint: String,
    mail: Arc<Mutex<Vec<(String, String)>>>,
}

impl MailSink {
    async fn start() -> Self {
        let mail: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
        let kept = mail.clone();
        let app = axum::Router::new().route(
            "/emails",
            axum::routing::post(move |body: axum::body::Bytes| {
                let kept = kept.clone();
                async move {
                    let message: serde_json::Value =
                        serde_json::from_slice(&body).expect("a JSON message");
                    let to = message["to"][0].as_str().expect("a recipient").to_owned();
                    let text = message["text"].as_str().expect("a text").to_owned();
                    kept.lock().unwrap().push((to, text));
                    r#"{"id":"e2e"}"#
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let endpoint = format!("http://{}/emails", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { endpoint, mail }
    }

    /// The sign-in link in the first mail to `email` after the first
    /// `seen` messages, within 20 seconds.
    async fn link(&self, email: &str, seen: usize) -> String {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(link) = self.find(email, seen) {
                return link;
            }
            assert!(Instant::now() < deadline, "no sign-in mail reached {email}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    fn find(&self, email: &str, seen: usize) -> Option<String> {
        let mail = self.mail.lock().unwrap();
        mail[seen.min(mail.len())..]
            .iter()
            .filter(|(to, _)| to == email)
            .find_map(|(_, text)| {
                let start = text.find("http")?;
                let link = text[start..].split_whitespace().next()?;
                link.contains("/account/email-link?token=")
                    .then(|| link.to_owned())
            })
    }

    fn count(&self) -> usize {
        self.mail.lock().map(|m| m.len()).unwrap_or(0)
    }
}

/// A database of its own on the PostgreSQL server the person running the
/// test named.
struct Database {
    admin: String,
    name: String,
    url: String,
}

impl Database {
    async fn create(admin: &str) -> Self {
        let suffix: [u8; 6] = sync_protocol::crypto::random_array().expect("random");
        let name = format!("noura_e2e_{}", sync_protocol::types::to_hex(&suffix));
        execute(admin, &format!("CREATE DATABASE {name}")).await;
        let (server, _) = admin.rsplit_once('/').expect("a database URL");
        Self {
            admin: admin.to_owned(),
            url: format!("{server}/{name}"),
            name,
        }
    }
}

/// Drops the database when the test ends, whether it passed or panicked.
/// The drop runs on a thread of its own, since `Drop` can't await, and
/// reports a failure instead of panicking: a panic during unwinding aborts.
impl Drop for Database {
    fn drop(&mut self) {
        let admin = self.admin.clone();
        let sql = format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", self.name);
        let dropped = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .ok()?;
            runtime.block_on(async {
                let mut connection = sqlx::PgConnection::connect(&admin).await.ok()?;
                sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
                    .execute(&mut connection)
                    .await
                    .ok()?;
                connection.close().await.ok()
            })
        })
        .join()
        .ok()
        .flatten();
        if dropped.is_none() {
            eprintln!("e2e: the database {} stays; drop it by hand", self.name);
        }
    }
}

async fn execute(url: &str, sql: &str) {
    let mut connection = sqlx::PgConnection::connect(url)
        .await
        .expect("PostgreSQL answers");
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(&mut connection)
        .await
        .expect("the statement runs");
    connection.close().await.expect("closed");
}

/// One `sync-server serve` process, which the test starts, stops and starts
/// again on the same port and data.
struct Instance {
    name: &'static str,
    bin: PathBuf,
    data: PathBuf,
    port: u16,
    postgres: Option<(String, String)>,
    mail: String,
    child: Option<Child>,
    /// Every line the process wrote to stderr, across restarts.
    stderr: Arc<Mutex<Vec<String>>>,
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .unwrap()
        .port()
}

impl Instance {
    fn new(
        name: &'static str,
        data: &Path,
        postgres: Option<(String, String)>,
        mail: &MailSink,
    ) -> Self {
        let bin = std::env::var_os(BIN)
            .map(PathBuf::from)
            .expect("NOURA_E2E_SYNC_SERVER_BIN names the sync-server binary");
        Self {
            name,
            bin,
            data: data.to_owned(),
            port: free_port(),
            postgres,
            mail: mail.endpoint.clone(),
            child: None,
            stderr: Arc::default(),
        }
    }

    fn base(&self) -> String {
        format!("http://localhost:{}", self.port)
    }

    fn listen(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// A command for the binary with the test's environment alone: none of
    /// the caller's `NOURA_*` settings reach it.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.bin);
        command.args(args).arg("--data").arg(&self.data);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("NOURA_") {
                command.env_remove(name);
            }
        }
        if let Some((url, secret)) = &self.postgres {
            command
                .env("NOURA_DATABASE_URL", url)
                .env("NOURA_SERVER_SECRET", secret);
        }
        command
    }

    fn migrate(&self) {
        let output = self.command(&["migrate"]).output().expect("migrate runs");
        assert!(
            output.status.success(),
            "migrate failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        self.stderr.lock().unwrap().extend(
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .map(|l| format!("migrate: {l}")),
        );
    }

    /// Starts `serve` and waits for its readiness line.
    async fn start(&mut self) {
        let mut child = self
            .command(&["serve", "--listen", &self.listen()])
            .env("NOURA_ALLOWED_EMAILS", "*")
            .env("NOURA_RESEND_API_KEY", "e2e")
            .env("NOURA_RESEND_ENDPOINT", &self.mail)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("serve starts");
        let (ready, listening) = std::sync::mpsc::channel();
        let stderr = child.stderr.take().expect("stderr");
        let lines = self.stderr.clone();
        let name = self.name;
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                if line.starts_with("sync-server listening on") {
                    let _ = ready.send(());
                }
                lines.lock().unwrap().push(format!("{name}: {line}"));
            }
        });
        self.child = Some(child);
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if listening.try_recv().is_ok() {
                return;
            }
            if let Some(status) = self.child.as_mut().unwrap().try_wait().expect("a status") {
                panic!(
                    "serve exited with {status}: {:#?}",
                    self.stderr.lock().unwrap()
                );
            }
            assert!(Instant::now() < deadline, "serve never said it listens");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Sends SIGTERM and waits for the process to end on its own.
    async fn terminate(&mut self) -> std::process::ExitStatus {
        let mut child = self.child.take().expect("a running server");
        let sent = Command::new("kill")
            .args(["-TERM", &child.id().to_string()])
            .status()
            .expect("kill runs");
        assert!(sent.success());
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(status) = child.try_wait().expect("a status") {
                return status;
            }
            assert!(Instant::now() < deadline, "serve didn't stop on SIGTERM");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Sends SIGKILL.
    fn kill(&mut self) {
        let mut child = self.child.take().expect("a running server");
        child.kill().expect("killed");
        child.wait().expect("reaped");
    }

    /// The lines of the server's log files.
    fn log_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for entry in std::fs::read_dir(self.data.join("logs"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            lines.extend(text.lines().map(str::to_owned));
        }
        lines
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if std::thread::panicking() {
            for line in self.stderr.lock().map(|l| l.clone()).unwrap_or_default() {
                eprintln!("{line}");
            }
            for line in self.log_lines() {
                eprintln!("{} log: {line}", self.name);
            }
        }
    }
}

/// A browser on the server's account pages, signed in with an emailed link.
struct Browser {
    base: String,
    http: reqwest::Client,
    cookie: String,
}

fn form(fields: &[(&str, &str)]) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish()
}

/// The value of the hidden input `name` on `page`.
fn hidden(page: &str, name: &str) -> String {
    let marker = format!("name=\"{name}\" value=\"");
    let start = page
        .find(&marker)
        .unwrap_or_else(|| panic!("no {name} on {page}"))
        + marker.len();
    page[start..].split('"').next().unwrap().to_owned()
}

impl Browser {
    /// Asks for a link for `email`, opens it from the mail and uses it.
    async fn sign_in(base: &str, mail: &MailSink, email: &str) -> Self {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("a client");
        let seen = mail.count();
        let asked = http
            .post(format!("{base}/account/email-link"))
            .header("origin", base)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(form(&[("email", email)]))
            .send()
            .await
            .expect("the server answers");
        assert_eq!(asked.status(), 200, "{}", asked.text().await.unwrap());
        let link = mail.link(email, seen).await;
        assert!(
            link.starts_with(base),
            "the link {link} is on the server's origin"
        );
        let page = http.get(&link).send().await.expect("the link opens");
        assert_eq!(page.status(), 200);
        let page = page.text().await.unwrap();
        let used = http
            .post(format!("{base}/account/email-link/use"))
            .header("origin", base)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(form(&[("token", &hidden(&page, "token"))]))
            .send()
            .await
            .expect("the server answers");
        assert_eq!(used.status(), 303, "{}", used.text().await.unwrap());
        let cookie = used
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|v| v.starts_with("noura_session="))
            .and_then(|v| v.split(';').next())
            .expect("a session cookie")
            .to_owned();
        Self {
            base: base.to_owned(),
            http,
            cookie,
        }
    }

    async fn post(&self, path: &str, body: String) -> (u16, String) {
        let response = self
            .http
            .post(format!("{}{path}", self.base))
            .header("origin", &self.base)
            .header("cookie", &self.cookie)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .expect("the server answers");
        (response.status().as_u16(), response.text().await.unwrap())
    }

    /// Enters `code` on the device page, checks the page shows the same
    /// code the app shows, and approves it.
    async fn approve(&self, code: &str) {
        let (status, page) = self.post("/device", form(&[("user_code", code)])).await;
        assert_eq!(status, 200, "{page}");
        assert!(page.contains(code), "the page shows the app's code: {page}");
        let (status, page) = self
            .post(
                "/device/decide",
                form(&[
                    ("user_code", &hidden(&page, "user_code")),
                    ("expires", &hidden(&page, "expires")),
                    ("confirmation", &hidden(&page, "confirmation")),
                    ("decision", "approve"),
                ]),
            )
            .await;
        assert_eq!(status, 200, "{page}");
        assert!(page.contains("Device signed in"), "{page}");
    }
}

/// Approves the grant's code in the browser before the app's first poll,
/// then waits as the app does.
struct Approving {
    browser: Browser,
    code: Mutex<Option<String>>,
}

impl Pause for Approving {
    fn pause(
        &self,
        seconds: u64,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            let code = self.code.lock().unwrap().take();
            if let Some(code) = code {
                self.browser.approve(&code).await;
            }
            tokio::time::sleep(Duration::from_secs(seconds)).await;
        })
    }
}

/// Signs a desktop in to `email`'s account through the device grant.
async fn sign_in(base: &str, mail: &MailSink, email: &str) -> SignedIn {
    let browser = Browser::sign_in(base, mail, email).await;
    let grant = DeviceSignIn::start(base, &|_| Ok(()))
        .await
        .expect("the grant starts");
    let pause = Approving {
        browser,
        code: Mutex::new(Some(grant.user_code().to_owned())),
    };
    grant.finish(&pause).await.expect("signed in")
}

/// The first device of a new account: it signs in, enrolls and signs the
/// genesis.
async fn first_desktop(base: &str, mail: &MailSink, email: &str) -> Desktop {
    let signed_in = sign_in(base, mail, email).await;
    let secrets = Arc::new(MemorySecrets::default());
    let Joined::First(credentials) = join(&signed_in, &*secrets).await.expect("enrolled") else {
        panic!("a first device");
    };
    Desktop::connect(base, credentials, secrets, tempfile::tempdir().unwrap()).await
}

/// Another device of `email`'s account, enrolled, with its approval request
/// posted.
async fn new_desktop(base: &str, mail: &MailSink, email: &str) -> NewDesktop {
    let signed_in = sign_in(base, mail, email).await;
    let secrets = Arc::new(MemorySecrets::default());
    let Joined::NeedsApproval { keys, client } =
        join(&signed_in, &*secrets).await.expect("enrolled")
    else {
        panic!("the account has a chain");
    };
    let device = keys.device();
    let candidate = Candidate::request(client, keys, signed_in.account)
        .await
        .expect("the request");
    let state = tempfile::tempdir().unwrap();
    let heads = KeptHeads::open(state.path(), signed_in.account, device, &*secrets).unwrap();
    NewDesktop {
        candidate,
        secrets,
        state,
        heads,
    }
}

/// Approves `new` from `approver` once their codes match.
async fn approve(
    base: &str,
    approver: &mut Desktop,
    mut new: NewDesktop,
    sync: &mut WorkspaceSync,
) -> Desktop {
    let workspaces = std::slice::from_mut(sync.remote_mut().expect("connected"));
    let fingerprint = new.candidate.fingerprint();
    let pending = approver
        .service
        .pending_devices()
        .await
        .expect("listed")
        .into_iter()
        .find(|p| p.fingerprint == fingerprint)
        .expect("the request");
    let mut offer = approver
        .service
        .offer_approval(&pending, workspaces)
        .await
        .expect("offered");
    let CandidateStep::Code(code) = new.candidate.poll().await.expect("polled") else {
        panic!("a code");
    };
    assert_eq!(
        approver.service.approval_code(&mut offer).await.unwrap(),
        Some(code),
        "both devices show the same code"
    );
    new.candidate.confirm();
    approver
        .service
        .confirm_approval(offer, workspaces)
        .await
        .expect("committed");
    new.joined(base).await
}

/// One round, retried while the server can't be reached, as the app's next
/// round would. Returns how many rounds failed first.
async fn round(sync: &mut WorkspaceSync, service: &mut SyncService) -> usize {
    for failed in 0..20 {
        match sync.round(service, 0).await {
            Ok(_) => return failed,
            Err(error) => {
                eprintln!("e2e: a round failed, retrying: {error:?}");
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
    }
    panic!("twenty rounds in a row failed");
}

/// A device's sync, its folder and its service, for rounds in turn.
struct Replica {
    desktop: Desktop,
    folder: Folder,
    sync: WorkspaceSync,
}

impl Replica {
    async fn round(&mut self) -> usize {
        round(&mut self.sync, &mut self.desktop.service).await
    }
}

/// Rounds on every replica in turn, three times. Returns the rounds that
/// failed first.
async fn rounds(replicas: &mut [&mut Replica]) -> usize {
    let mut failed = 0;
    for _ in 0..3 {
        for replica in replicas.iter_mut() {
            failed += replica.round().await;
        }
    }
    failed
}

/// `len` bytes of a PNG with no long run, so nothing compresses them.
fn image(len: usize, seed: u8) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut state = u32::from(seed) + 1;
    while bytes.len() < len {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        bytes.push((state >> 24) as u8);
    }
    bytes
}

/// Every blob segment the server keeps in its data directory.
fn blob_segments(data: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![data.join("blobs")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if !path.to_string_lossy().contains(".partial") {
                found.push(path);
            }
        }
    }
    found
}

fn type_at(document: &mut SandboxDocument, start: usize, text: &str) {
    document.edit(
        vec![Utf16Splice {
            start,
            removed: 0,
            inserted: text.to_owned(),
        }],
        true,
    );
}

/// Hands each frame that arrives within the quiet period to `sync`.
async fn drain(channel: &mut Channel, sync: &mut WorkspaceSync, service: &mut SyncService) {
    while let Ok(frame) = tokio::time::timeout(Duration::from_millis(500), channel.next()).await {
        sync.on_frame(service, &frame.expect("the channel stays open"))
            .await
            .expect("handled");
    }
}

fn read(folder: &Folder, path: &str) -> String {
    String::from_utf8(folder.files()[path].clone()).expect("UTF-8")
}

/// Times each step and prints it.
struct Steps {
    backend: &'static str,
    started: Instant,
    done: Vec<(&'static str, Duration)>,
}

impl Steps {
    fn new(backend: &'static str) -> Self {
        Self {
            backend,
            started: Instant::now(),
            done: Vec::new(),
        }
    }

    fn done(&mut self, step: &'static str) {
        let took = self.started.elapsed();
        eprintln!("e2e[{}]: {step} passed in {took:.1?}", self.backend);
        self.done.push((step, took));
        self.started = Instant::now();
    }
}

async fn run(database: Option<&Database>) {
    let backend = if database.is_some() {
        "postgres"
    } else {
        "sqlite"
    };
    let mut steps = Steps::new(backend);
    let dir = tempfile::tempdir().expect("a temporary directory");
    let data = dir.path().join("data");
    let mail = MailSink::start().await;
    let postgres = database.map(|database| {
        let secret: [u8; 32] = sync_protocol::crypto::random_array().expect("random");
        (database.url.clone(), sync_protocol::types::to_hex(&secret))
    });
    let mut server = Instance::new("one", &data, postgres.clone(), &mail);

    // 1. Health: serve refuses a store that wasn't migrated, then migrate,
    // serve, the health check and the public routes.
    let unmigrated = match database {
        None => server
            .command(&["serve", "--listen", "127.0.0.1:0"])
            .arg("--data")
            .arg(dir.path().join("empty"))
            .output(),
        Some(database) => {
            let empty = Database::create(&database.admin).await;
            Command::new(&server.bin)
                .args(["serve", "--listen", "127.0.0.1:0", "--data"])
                .arg(dir.path().join("empty"))
                .env("NOURA_DATABASE_URL", &empty.url)
                .env("NOURA_SERVER_SECRET", &postgres.as_ref().unwrap().1)
                .output()
        }
    }
    .expect("serve runs");
    assert!(
        !unmigrated.status.success(),
        "serve refuses an unmigrated store"
    );
    eprintln!(
        "e2e[{backend}]: unmigrated serve said: {}",
        String::from_utf8_lossy(&unmigrated.stderr).trim()
    );
    server.migrate();
    server.start().await;
    let healthy = Command::new(&server.bin)
        .args(["healthcheck", "--listen", &server.listen()])
        .status()
        .expect("healthcheck runs");
    assert!(healthy.success(), "healthcheck passes");
    let base = server.base();
    let ready = reqwest::get(format!("{base}/v2/ready")).await.unwrap();
    assert_eq!(ready.status(), 200);
    assert!(
        ready
            .headers()
            .contains_key(sync_protocol::messages::RESTORE_GENERATION_HEADER)
    );
    let limits = reqwest::get(format!("{base}/v2/limits")).await.unwrap();
    assert_eq!(limits.status(), 200);
    assert!(!limits.bytes().await.unwrap().is_empty());
    steps.done("1 health");

    // 2. Sign-up by mailed link, the device grant through the forms, and
    // the first device's workspace with notes and an attachment.
    let ana = "ana@example.com";
    let laptop = first_desktop(&base, &mail, ana).await;
    let mut a = {
        let mut folder = Folder::new("Field notes");
        folder.write("Plan.md", b"# Plan\n");
        folder.write("Notes/Monday.md", b"# Monday\n\nCall the printer.\n");
        folder.write("Notes/Tuesday.md", b"# Tuesday\n");
        folder.write("Images/Photo.png", &image(1_500_000, 1));
        let mut desktop = laptop;
        let sync = WorkspaceSync::turn_on(
            &mut desktop.service,
            folder.engine.clone(),
            "Field notes",
            &mut folder.registry,
        )
        .await
        .expect("sync turns on");
        Replica {
            desktop,
            folder,
            sync,
        }
    };
    a.round().await;
    assert_eq!(a.sync.status().pending, 0, "every file went out");
    let segments = blob_segments(&data);
    assert!(
        !segments.is_empty(),
        "the attachment's segments are on disk"
    );
    steps.done("2 sign-up, grant, first device, workspace");

    // 3. A second device of the same account: sign-in, approval with the
    // code comparison, and the download.
    let new = new_desktop(&base, &mail, ana).await;
    let desktop = approve(&base, &mut a.desktop, new, &mut a.sync).await;
    let mut b = {
        let mut desktop = desktop;
        let mut folder = Folder::new("Copy");
        let sync = WorkspaceSync::download(
            &mut desktop.service,
            folder.engine.clone(),
            a.sync.workspace(),
            &mut folder.registry,
        )
        .await
        .expect("the download starts");
        Replica {
            desktop,
            folder,
            sync,
        }
    };
    rounds(&mut [&mut b, &mut a]).await;
    assert!(
        b.folder.files() == a.folder.files(),
        "the copy matches byte for byte"
    );
    steps.done("3 second device, approval, download");

    // 4. Edits both ways, then both edit one note at once.
    a.folder
        .write("Notes/Monday.md", b"# Monday\n\nCall the printer at 9.\n");
    b.folder.write("Notes/Wednesday.md", b"# Wednesday\n");
    // A plugin's workspace settings, which sync from `.noura/settings`.
    a.folder
        .engine
        .write_plugin_settings(
            "calendar",
            b"hidden_types:\n- task\n",
            &local_core::SyncedExpect::Absent,
        )
        .expect("the settings save");
    rounds(&mut [&mut a, &mut b]).await;
    assert!(a.folder.files() == b.folder.files());
    assert_eq!(
        std::fs::read(b.folder.path(".noura/settings/calendar.yaml")).ok(),
        Some(b"hidden_types:\n- task\n".to_vec())
    );
    assert_eq!(
        read(&b.folder, "Notes/Monday.md"),
        "# Monday\n\nCall the printer at 9.\n"
    );
    a.folder
        .write("Notes/Tuesday.md", b"# Tuesday, as the laptop wrote it\n");
    b.folder
        .write("Notes/Tuesday.md", b"# Tuesday, as the desktop wrote it\n");
    a.round().await;
    b.round().await;
    a.round().await;
    assert_eq!(
        a.sync.status().conflicts,
        1,
        "the laptop holds the conflict"
    );
    assert_eq!(
        b.sync.status().conflicts,
        1,
        "the desktop holds the conflict"
    );
    let conflict = a.sync.conflicts().pop().expect("the conflict");
    let theirs = conflict
        .branches
        .iter()
        .find(|branch| branch.device == b.desktop.id())
        .expect("the desktop's branch")
        .key;
    a.sync.choose(conflict.rid, theirs).expect("chosen");
    rounds(&mut [&mut a, &mut b]).await;
    assert_eq!(a.sync.status().conflicts, 0);
    assert_eq!(b.sync.status().conflicts, 0);
    assert_eq!(
        read(&a.folder, "Notes/Tuesday.md"),
        "# Tuesday, as the desktop wrote it\n"
    );
    assert!(a.folder.files() == b.folder.files(), "both converge");
    steps.done("4 edits both ways and a conflict");

    // 5. Live co-editing on the realtime channel.
    a.folder.write("Live.md", b"# Live\n");
    rounds(&mut [&mut a, &mut b]).await;
    let (entered, doc_a) = a.sync.open_text("Live.md").expect("the note opens");
    assert_eq!(entered, Entered::Yes);
    rounds(&mut [&mut a, &mut b]).await;
    let (entered, doc_b) = b.sync.open_text("Live.md").expect("the note opens");
    assert_eq!(entered, Entered::Yes);
    let (mut doc_a, mut doc_b) = (doc_a.unwrap(), doc_b.unwrap());
    let mut channel_a = Channel::open(a.desktop.service.client(), a.sync.workspace())
        .await
        .expect("the channel opens");
    let mut channel_b = Channel::open(b.desktop.service.client(), b.sync.workspace())
        .await
        .expect("the channel opens");
    type_at(&mut doc_a, 6, " laptop");
    a.round().await;
    drain(&mut channel_b, &mut b.sync, &mut b.desktop.service).await;
    assert_eq!(
        read(&b.folder, "Live.md"),
        "# Live laptop\n",
        "no pull needed"
    );
    drain(&mut channel_a, &mut a.sync, &mut a.desktop.service).await;
    assert_eq!(doc_b.poll().len(), 1);
    type_at(&mut doc_b, 13, " desktop");
    b.round().await;
    drain(&mut channel_a, &mut a.sync, &mut a.desktop.service).await;
    assert_eq!(read(&a.folder, "Live.md"), "# Live laptop desktop\n");
    a.sync.close_text("Live.md").expect("closed");
    b.sync.close_text("Live.md").expect("closed");
    drop((channel_a, channel_b, doc_a, doc_b));
    rounds(&mut [&mut a, &mut b]).await;
    steps.done("5 live co-editing");

    // 6. Attachments over tus into the disk store, both ways.
    let before = blob_segments(&data).len();
    b.folder.write("Images/Photo.png", &image(1_200_000, 2));
    b.folder.write("Docs/Report.pdf", &image(700_000, 3));
    rounds(&mut [&mut b, &mut a]).await;
    assert!(a.folder.files()["Images/Photo.png"] == image(1_200_000, 2));
    assert!(a.folder.files()["Docs/Report.pdf"] == image(700_000, 3));
    assert!(blob_segments(&data).len() > before, "new segments on disk");
    for segment in blob_segments(&data) {
        let bytes = std::fs::read(&segment).unwrap();
        assert!(!bytes.starts_with(b"\x89PNG"), "a segment holds plaintext");
    }
    assert!(a.folder.files() == b.folder.files());
    steps.done("6 attachments");

    // 7. A share link: read without a session, revoked, then gone.
    {
        use app_core::sync::shares::{NewShare, ShareBook, snapshot_of};
        let books = tempfile::tempdir().unwrap();
        let mut book = ShareBook::open(books.path(), a.desktop.id()).expect("the book");
        let (title, markdown) = snapshot_of("Plan", "# Plan\n");
        let created = a
            .desktop
            .service
            .create_share(
                &mut book,
                NewShare {
                    workspace: a.sync.workspace(),
                    domain: a.sync.domain(),
                    note: a.sync.rid_at("Plan.md").expect("Plan.md syncs"),
                    title: &title,
                    markdown: markdown.as_bytes(),
                    days: 7,
                },
            )
            .await
            .expect("the link");
        let (address, _) = created.url.split_once('#').expect("a fragment");
        let (origin, token) = address.split_once("/s/").expect("a share path");
        assert_eq!(origin, base);
        let api = format!("{origin}/v2/shares/{token}");
        let status =
            |url: String| async move { reqwest::get(url).await.unwrap().status().as_u16() };
        assert_eq!(
            status(api.clone()).await,
            200,
            "anyone with the link reads it"
        );
        assert_eq!(
            status(address.to_owned()).await,
            200,
            "the viewer page answers"
        );
        a.desktop
            .service
            .revoke_share(&mut book, a.sync.workspace(), created.link.token_hash, 0)
            .await
            .expect("revoked");
        assert_eq!(status(api).await, 404, "the link ended");
    }
    steps.done("7 share link");

    // 8. A second account: invitation, acceptance, approval, download.
    let mut c = {
        let mut desktop = first_desktop(&base, &mail, "ben@example.com").await;
        let mut book = app_core::sync::invitations::InvitationBook::open(
            a.desktop.state.path(),
            a.desktop.id(),
        )
        .expect("the book opens");
        let (sync, folder) = Box::pin(invite_and_join(
            &mut a.desktop,
            &mut a.sync,
            &mut book,
            &mut desktop,
            sync_protocol::records::Role::Editor,
        ))
        .await;
        Replica {
            desktop,
            folder,
            sync,
        }
    };
    rounds(&mut [&mut c, &mut a, &mut b]).await;
    assert!(
        c.folder.files() == a.folder.files(),
        "the invitee holds the workspace"
    );
    c.folder.write("Notes/From Ben.md", b"# From Ben\n");
    rounds(&mut [&mut c, &mut a, &mut b]).await;
    assert!(a.folder.files() == c.folder.files());
    assert!(b.folder.files() == c.folder.files());
    steps.done("8 second account by invitation");

    // 9. Restarts: SIGTERM, then SIGKILL, each followed by edits on every
    // device.
    // A desktop keeps its realtime channel open, as the app does.
    let mut open = Channel::open(a.desktop.service.client(), a.sync.workspace())
        .await
        .expect("the channel opens");
    // A raw socket beside it reads the close code, which the app's channel
    // doesn't keep.
    let mut raw = {
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        let url = format!(
            "{}/v2/workspaces/{}/realtime",
            base.replace("http://", "ws://"),
            a.sync.workspace().to_base64url()
        );
        let mut request = url.into_client_request().expect("a request");
        request.headers_mut().insert(
            "authorization",
            format!("Bearer {}", a.desktop.credentials.session_token)
                .parse()
                .expect("a header"),
        );
        tokio_tungstenite::connect_async(request)
            .await
            .expect("the raw channel opens")
            .0
    };
    let stopping = Instant::now();
    let status = server.terminate().await;
    eprintln!(
        "e2e[{backend}]: serve exited with {status} on SIGTERM in {:.1?} with a channel open",
        stopping.elapsed()
    );
    assert!(status.success(), "serve exits cleanly on SIGTERM");
    let ended = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Err(error) = open.next().await {
                return error;
            }
        }
    })
    .await;
    eprintln!("e2e[{backend}]: the open channel ended with {ended:?}");
    assert!(ended.is_ok(), "the open channel ends with the server");
    let close = tokio::time::timeout(Duration::from_secs(5), async {
        use futures::StreamExt;
        use tokio_tungstenite::tungstenite::Message;
        loop {
            match raw.next().await {
                Some(Ok(Message::Close(frame))) => return frame,
                Some(Ok(_)) => {}
                ended => panic!("the raw channel ended without a close frame: {ended:?}"),
            }
        }
    })
    .await
    .expect("a close frame")
    .expect("a close code");
    eprintln!("e2e[{backend}]: the server closed the channel with {close:?}");
    assert_eq!(
        close.code,
        tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode::Away
    );
    a.folder
        .write("Notes/Offline.md", b"# Written while the server was down\n");
    let offline = a.sync.round(&mut a.desktop.service, 0).await;
    eprintln!("e2e[{backend}]: a round while the server was down: {offline:?}");
    assert!(
        offline.is_err(),
        "a round reports the server it can't reach"
    );
    server.start().await;
    b.folder
        .write("Notes/After restart.md", b"# After the restart\n");
    let failed = rounds(&mut [&mut a, &mut b, &mut c]).await;
    eprintln!("e2e[{backend}]: {failed} round(s) failed after SIGTERM before one went through");
    assert!(a.folder.files() == b.folder.files());
    assert!(a.folder.files() == c.folder.files());
    c.folder
        .write("Notes/Before kill.md", b"# Before the kill\n");
    c.round().await;
    server.kill();
    server.start().await;
    a.folder.write("Notes/After kill.md", b"# After the kill\n");
    let failed = rounds(&mut [&mut a, &mut b, &mut c]).await;
    eprintln!("e2e[{backend}]: {failed} round(s) failed after SIGKILL before one went through");
    assert!(a.folder.files() == b.folder.files());
    assert!(a.folder.files() == c.folder.files());
    for path in [
        "Notes/Offline.md",
        "Notes/After restart.md",
        "Notes/Before kill.md",
        "Notes/After kill.md",
        "Images/Photo.png",
        "Live.md",
    ] {
        assert!(a.folder.files().contains_key(path), "{path} survived");
    }
    steps.done("9 restarts");

    // 10. Two instances on one PostgreSQL database: the desktop moves to
    // the second, and records and wake-ups cross between them.
    let mut second = None;
    if postgres.is_some() {
        let mut other = Instance::new("two", &data, postgres.clone(), &mail);
        other.start().await;
        let other_base = other.base();
        b.desktop.service = b.desktop.connect_through(&other_base).await;
        b.folder
            .write("Notes/Via two.md", b"# Through the second instance\n");
        rounds(&mut [&mut b, &mut a]).await;
        assert!(a.folder.files() == b.folder.files());
        a.folder.write("Live 2.md", b"# Two\n");
        rounds(&mut [&mut a, &mut b]).await;
        let (entered, doc_a) = a.sync.open_text("Live 2.md").expect("opens");
        assert_eq!(entered, Entered::Yes);
        rounds(&mut [&mut a, &mut b]).await;
        let (entered, doc_b) = b.sync.open_text("Live 2.md").expect("opens");
        assert_eq!(entered, Entered::Yes);
        let (mut doc_a, mut doc_b) = (doc_a.unwrap(), doc_b.unwrap());
        let mut channel_a = Channel::open(a.desktop.service.client(), a.sync.workspace())
            .await
            .expect("the channel opens");
        let mut channel_b = Channel::open(b.desktop.service.client(), b.sync.workspace())
            .await
            .expect("the channel opens");
        type_at(&mut doc_a, 5, " one");
        a.round().await;
        drain(&mut channel_b, &mut b.sync, &mut b.desktop.service).await;
        assert_eq!(
            read(&b.folder, "Live 2.md"),
            "# Two one\n",
            "woken across instances"
        );
        drain(&mut channel_a, &mut a.sync, &mut a.desktop.service).await;
        assert_eq!(doc_b.poll().len(), 1);
        type_at(&mut doc_b, 9, " two");
        b.round().await;
        drain(&mut channel_a, &mut a.sync, &mut a.desktop.service).await;
        assert_eq!(read(&a.folder, "Live 2.md"), "# Two one two\n");
        a.sync.close_text("Live 2.md").expect("closed");
        b.sync.close_text("Live 2.md").expect("closed");
        drop((channel_a, channel_b));
        rounds(&mut [&mut a, &mut b, &mut c]).await;
        assert!(a.folder.files() == b.folder.files());
        assert!(a.folder.files() == c.folder.files());
        second = Some(other);
        steps.done("10 two instances");
    }

    // 11. What the servers wrote: no panic, and every error and warning
    // printed for the report.
    let status = server.terminate().await;
    assert!(status.success());
    let mut instances = vec![&mut server];
    if let Some(other) = second.as_mut() {
        let status = other.terminate().await;
        assert!(status.success());
        instances.push(other);
    }
    let mut lines: Vec<String> = Vec::new();
    for instance in &instances {
        lines.extend(instance.stderr.lock().unwrap().iter().cloned());
    }
    let logged = server.log_lines();
    assert!(
        logged.iter().any(|l| l.contains("serving")),
        "the log directory holds the server's lines"
    );
    lines.extend(logged);
    for line in &lines {
        eprintln!("e2e[{backend}] server: {line}");
    }
    let notable: Vec<&String> = lines
        .iter()
        .filter(|l| {
            let lower = l.to_ascii_lowercase();
            lower.contains("panic") || lower.contains("error") || lower.contains("warn")
        })
        .collect();
    for line in &notable {
        eprintln!("e2e[{backend}] notable: {line}");
    }
    assert!(
        !lines.iter().any(|l| l.contains("panicked")),
        "a server panicked"
    );
    steps.done("11 logs");
    for (step, took) in &steps.done {
        eprintln!("e2e[{backend}] | {step} | {took:.1?}");
    }
}
