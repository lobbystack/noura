//! The Noura sync service (docs/workspace-format/sync-v2.md): one binary
//! with `serve`, `migrate` and `healthcheck`. By default it keeps
//! everything in one data directory: the SQLite database, the server secret
//! beside it, and the daily log files. With a database URL it stores
//! everything in PostgreSQL instead, which several instances can serve at
//! once, each given the same server secret, and keeps only its log files in
//! the data directory.

#![forbid(unsafe_code)]

pub mod accounts;
pub mod billing;
pub mod blobs;
pub mod data;
pub mod http;
pub mod listen;
pub mod logs;
pub mod maintenance;
pub mod postgres;
pub mod rate;
pub mod realtime;
pub mod relay;
pub mod restore;
pub mod tus;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sync_store::{Backend, Limiter, Store};
use sync_store_sqlite::SqliteBackend;
use tokio::net::TcpListener;

pub use accounts::{Accounts, Allowlist, MailTransport, PublicOrigin};
pub use data::{CommandError, Migrated, check_ready, migrate};
pub use http::AppState;
pub use listen::ConnectionLimits;
pub use postgres::Postgres;
pub use rate::{ChannelLimits, RateGate, RateLimits};

/// How `serve` sends mail.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MailConfig {
    /// No transport: sign-up and email sign-in can't work.
    #[default]
    None,
    /// SMTP through lettre, at this URL.
    Smtp(String),
    /// Resend's HTTPS API with this key, at its endpoint or another one.
    Resend {
        /// The API key.
        api_key: String,
        /// Another endpoint than Resend's, such as a relay.
        endpoint: Option<String>,
    },
}

/// What `serve` runs with.
#[derive(Clone, Debug)]
pub struct Config {
    /// The data directory, which holds the log files, and in SQLite mode
    /// the database and the server secret.
    pub data_dir: PathBuf,
    /// The address to listen on.
    pub listen: SocketAddr,
    /// The public origin, such as `https://sync.noura.app`. Without one,
    /// a server on a loopback address serves `http://localhost:{port}`.
    pub origin: Option<String>,
    /// The comma-separated email allowlist; empty admits nobody.
    pub allowed_emails: String,
    /// The sender of sign-in mail.
    pub mail_from: String,
    /// The mail transport.
    pub mail: MailConfig,
    /// The account-web build: `account_web.js`, `account_web_bg.wasm` and
    /// `THIRD_PARTY_NOTICES.txt`.
    pub account_web: Option<PathBuf>,
    /// The PostgreSQL database to use instead of SQLite.
    pub postgres: Option<Postgres>,
    /// Where blob segments live.
    pub blob_store: BlobStoreConfig,
    /// `retained_bytes` and `workspace_quota_bytes` (§19, §20).
    pub retention: sync_store::Retention,
    /// About how much memory the verified policy chains the store keeps
    /// may take.
    pub policy_cache_bytes: u64,
    /// The rate limits (§26).
    pub rate_limits: RateLimits,
    /// The header a trusted proxy sets to the client's IP. Without one the
    /// server counts sign-in per connection and ignores such headers.
    pub trusted_proxy_header: Option<String>,
    /// What one connection can hold.
    pub connections: ConnectionLimits,
    /// The payment provider that sells plans (§20, §26 Billing); without
    /// one every account keeps the operator's settings.
    pub billing: Option<billing::polar::PolarConfig>,
    /// Who sells the plans, which the server needs to sell any.
    pub merchant: Option<billing::Merchant>,
    /// New accounts one client IP starts per UTC day while the server
    /// sells plans; `None` takes the default.
    pub sign_ups_per_day: Option<u64>,
    /// Email domains that may not sign up, one a line, on top of the
    /// built-in disposable ones, while the server sells plans.
    pub blocked_email_domains: String,
}

/// Where `serve` keeps blob segments (§21).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum BlobStoreConfig {
    /// Files under the data directory's `blobs` directory.
    #[default]
    Disk,
    /// An S3 bucket, at an S3-compatible endpoint when one is given, with
    /// credentials from the standard `AWS_*` variables.
    S3 {
        /// The bucket.
        bucket: String,
        /// The endpoint of an S3-compatible service.
        endpoint: Option<String>,
        /// Address the bucket as a subdomain of the endpoint's host.
        virtual_hosted: bool,
    },
}

impl BlobStoreConfig {
    /// Opens the store this names, for the data directory `data_dir`.
    pub fn open(
        &self,
        data_dir: &std::path::Path,
    ) -> Result<Arc<dyn blobs::SegmentStore>, CommandError> {
        match self {
            Self::Disk => Ok(Arc::new(
                blobs::DiskStore::open(&data_dir.join(blobs::BLOB_DIR))
                    .map_err(|e| CommandError(format!("can't open the blob directory: {e}")))?,
            )),
            Self::S3 {
                bucket,
                endpoint,
                virtual_hosted,
            } => Ok(Arc::new(
                blobs::Objects::s3(bucket, endpoint.as_deref(), *virtual_hosted)
                    .map_err(|e| CommandError(format!("can't open the S3 bucket: {e}")))?,
            )),
        }
    }
}

impl Config {
    /// A configuration with no origin, allowlist or mail.
    pub fn new(data_dir: PathBuf, listen: SocketAddr) -> Self {
        Self {
            data_dir,
            listen,
            origin: None,
            allowed_emails: String::new(),
            mail_from: "Noura <noura@localhost>".into(),
            mail: MailConfig::None,
            account_web: None,
            postgres: None,
            blob_store: BlobStoreConfig::Disk,
            retention: sync_store::Retention::default(),
            policy_cache_bytes: sync_store::POLICY_CACHE_BYTES,
            rate_limits: RateLimits::default(),
            trusted_proxy_header: None,
            connections: ConnectionLimits::default(),
            billing: None,
            merchant: None,
            sign_ups_per_day: None,
            blocked_email_domains: String::new(),
        }
    }
}

/// Opens the SQLite store in a ready data directory, with the server secret
/// that account IDs derive from.
pub async fn open_store(config: &Config) -> Result<Store<SqliteBackend>, CommandError> {
    check_ready(&config.data_dir).await?;
    let secret = data::read_secret(&config.data_dir.join(data::SECRET_FILE))?
        .ok_or_else(|| CommandError("the data directory holds no server secret".into()))?;
    let backend = SqliteBackend::open(&data::database_path(&config.data_dir))
        .await
        .map_err(|e| CommandError(format!("can't open the database: {e}")))?;
    Ok(Store::open(backend)
        .await
        .map_err(|e| CommandError(format!("can't open the store: {e}")))?
        .with_secret(secret))
}

/// The public origin `serve` uses: the configured one, which must be HTTPS
/// except on loopback, or `http://localhost:{port}` on a loopback address.
pub fn public_origin(
    configured: Option<&str>,
    bound: SocketAddr,
) -> Result<PublicOrigin, CommandError> {
    match configured {
        Some(origin) => PublicOrigin::parse(origin).map_err(CommandError),
        None if bound.ip().is_loopback() => {
            PublicOrigin::parse(&format!("http://localhost:{}", bound.port())).map_err(CommandError)
        }
        None => Err(CommandError(
            "set NOURA_PUBLIC_ORIGIN to the server's HTTPS origin, such as https://sync.example.com"
                .into(),
        )),
    }
}

/// The account pages for `config` at `origin`.
pub fn accounts_for(config: &Config, origin: PublicOrigin) -> Result<Accounts, CommandError> {
    let mailer: Box<dyn MailTransport> = match &config.mail {
        MailConfig::None => Box::new(accounts::NoMail),
        MailConfig::Smtp(url) => {
            Box::new(accounts::mail::Smtp::from_url(url).map_err(|e| CommandError(e.to_string()))?)
        }
        MailConfig::Resend { api_key, endpoint } => Box::new(accounts::mail::Resend::new(
            api_key.clone(),
            endpoint.clone(),
        )),
    };
    let accounts = Accounts::new(
        origin,
        Allowlist::parse(&config.allowed_emails),
        config.mail_from.clone(),
        mailer,
        config.account_web.clone(),
    );
    Ok(match &config.billing {
        Some(polar) => accounts
            .with_billing(
                Arc::new(billing::polar::Polar::new(polar.clone())),
                config.merchant.clone().ok_or_else(|| {
                    CommandError(
                        "a server that sells plans needs the NOURA_MERCHANT_* settings".into(),
                    )
                })?,
            )
            .with_sign_up_guard(accounts::signups::SignUpGuard::new(
                Some(
                    config
                        .sign_ups_per_day
                        .unwrap_or(accounts::signups::DEFAULT_PER_DAY),
                ),
                &config.blocked_email_domains,
            )),
        None => accounts,
    })
}

/// Serves `state` on `listener` until `shutdown` resolves. A shutdown then
/// closes the realtime channels with 1001 (going away) and waits up to
/// [`realtime::CLOSE_WAIT`] for them, beside the wait for requests in
/// flight.
pub async fn serve_on<B: Backend>(
    state: AppState<B>,
    listener: TcpListener,
    shutdown: impl std::future::Future<Output = ()> + Send + 'static,
    limits: ConnectionLimits,
) {
    let channels = state.channels.clone();
    let (stopped, stopping) = tokio::sync::oneshot::channel::<()>();
    let shutdown = async move {
        shutdown.await;
        let _ = stopped.send(());
    };
    let closing = async {
        if stopping.await.is_ok() {
            channels.close();
            if tokio::time::timeout(realtime::CLOSE_WAIT, channels.closed())
                .await
                .is_err()
            {
                tracing::warn!("a shutdown left realtime channels open");
            }
        }
    };
    tokio::join!(
        listen::serve(http::router(state), listener, shutdown, limits),
        closing
    );
}

/// Serves `store` on a new listener at `address` in the background, for
/// tests, with account pages at `http://localhost:{port}` that admit no
/// sign-up, and returns the bound address.
pub async fn spawn<B: Backend>(store: Arc<Store<B>>, address: &str) -> std::io::Result<SocketAddr> {
    spawn_with(store, address, Accounts::local).await
}

/// Serves `store` on a new listener at `address` in the background, with
/// the account pages `accounts` builds for the origin
/// `http://localhost:{port}` and blob segments in memory, and returns the
/// bound address.
pub async fn spawn_with<B: Backend>(
    store: Arc<Store<B>>,
    address: &str,
    accounts: impl FnOnce(PublicOrigin) -> Accounts,
) -> std::io::Result<SocketAddr> {
    spawn_with_blobs(store, address, accounts, Arc::new(blobs::Objects::memory())).await
}

/// [`spawn_with`] with blob segments in `blobs`, which several instances
/// may share.
pub async fn spawn_with_blobs<B: Backend>(
    store: Arc<Store<B>>,
    address: &str,
    accounts: impl FnOnce(PublicOrigin) -> Accounts,
    blobs: Arc<dyn blobs::SegmentStore>,
) -> std::io::Result<SocketAddr> {
    spawn_limited(store, address, accounts, blobs, RateGate::unlimited()).await
}

/// [`spawn_with_blobs`] with the rate limits of `rate`; the other `spawn`
/// functions count nothing.
pub async fn spawn_limited<B: Backend>(
    store: Arc<Store<B>>,
    address: &str,
    accounts: impl FnOnce(PublicOrigin) -> Accounts,
    blobs: Arc<dyn blobs::SegmentStore>,
    rate: RateGate,
) -> std::io::Result<SocketAddr> {
    let listener = TcpListener::bind(address).await?;
    let bound = listener.local_addr()?;
    let origin = PublicOrigin::parse(&format!("http://localhost:{}", bound.port()))
        .map_err(std::io::Error::other)?;
    let state = AppState {
        store,
        accounts: Arc::new(accounts(origin)),
        blobs,
        rate: Arc::new(rate),
        channels: realtime::Channels::default(),
        relays: relay::Relays::default(),
    };
    let limits = ConnectionLimits::default();
    tokio::spawn(serve_on(state, listener, std::future::pending(), limits));
    Ok(bound)
}

async fn shutdown_signal() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("the terminate signal installs");
        tokio::select! {
            _ = interrupt => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = interrupt.await;
    }
}

/// `sync-server serve`: refuses a database that isn't ready or a public
/// origin that isn't HTTPS away from loopback, then serves until it gets an
/// interrupt or a terminate signal, and closes the database.
pub async fn serve(config: Config) -> Result<(), CommandError> {
    match &config.postgres {
        None => {
            let store = open_store(&config)
                .await?
                .with_retention(config.retention)
                .with_policy_cache_bytes(config.policy_cache_bytes)
                .with_billing(config.billing.is_some());
            grandfathering_decided(&store).await?;
            run(Arc::new(store), &config).await
        }
        Some(database) => {
            let store = postgres::open_store(database)
                .await?
                .with_retention(config.retention)
                .with_policy_cache_bytes(config.policy_cache_bytes)
                .with_billing(config.billing.is_some());
            grandfathering_decided(&store).await?;
            run(Arc::new(store), &config).await
        }
    }
}

/// Refuses to sell plans on a server that holds accounts before the
/// operator decided which plan they keep, so they don't fall to `free` the
/// moment billing starts (§20, Grandfathering). A server that sells no
/// plans never asks.
async fn grandfathering_decided<B: Backend>(store: &Store<B>) -> Result<(), CommandError> {
    if store.billing()
        && store
            .needs_grandfathering()
            .await
            .map_err(|e| CommandError(e.to_string()))?
    {
        return Err(CommandError(
            "this server holds accounts that would fall to the free plan once it sells plans; \
             run `sync-server billing grandfather --plan PLAN` first, with `operator` to keep the \
             limits they have now or `free` to give them none"
                .into(),
        ));
    }
    Ok(())
}

/// What `serve` says at start when nobody can sign up: the mail transport
/// is missing, or the allowlist admits nobody.
fn sign_up_warnings(config: &Config) -> Vec<&'static str> {
    let mut warnings = Vec::new();
    if config.mail == MailConfig::None {
        warnings.push(
            "no mail transport, so nobody can sign up or sign in by email; set NOURA_SMTP_URL or NOURA_RESEND_API_KEY",
        );
    }
    if Allowlist::parse(&config.allowed_emails).is_empty() {
        warnings.push("NOURA_ALLOWED_EMAILS is empty, so nobody can sign up");
    }
    warnings
}

/// The rate gate `config` names.
fn rate_gate(config: &Config) -> Result<RateGate, CommandError> {
    let header = config
        .trusted_proxy_header
        .as_deref()
        .map(str::parse)
        .transpose()
        .map_err(|_| CommandError("NOURA_TRUSTED_PROXY_HEADER isn't a header name".into()))?;
    Ok(RateGate::new(config.rate_limits, header))
}

/// Serves `store` until a signal, or until something only a restart cures
/// happens: the database moved to another restore generation, or the store
/// can't write again. Those end in an error, so the process exits non-zero
/// and its supervisor starts a new one.
pub async fn run<B: Backend>(store: Arc<Store<B>>, config: &Config) -> Result<(), CommandError> {
    let listener = TcpListener::bind(config.listen)
        .await
        .map_err(|e| CommandError(format!("can't listen on {}: {e}", config.listen)))?;
    let bound = listener
        .local_addr()
        .map_err(|e| CommandError(e.to_string()))?;
    let origin = public_origin(config.origin.as_deref(), bound)?;
    let accounts = accounts_for(config, origin)?;
    let rate = rate_gate(config)?;
    if !accounts.has_passkeys() {
        eprintln!(
            "sync-server: passkeys need a domain name in the public origin; the pages offer email links alone"
        );
    }
    for warning in sign_up_warnings(config) {
        eprintln!("sync-server: {warning}");
    }
    let log_dir = config.data_dir.join(data::LOG_DIR);
    logs::init(&log_dir).map_err(|e| CommandError(format!("can't open the log: {e}")))?;
    let pruning = logs::spawn_pruning(log_dir, logs::PRUNE_PERIOD);
    let counters = spawn_counter_pruning(store.backend().limiter());
    let expiry = accounts::spawn_expiry(store.clone());
    let blobs = config.blob_store.open(&config.data_dir)?;
    // The lease comes before the readiness line and before any connection:
    // `restore` and `mark-restored` must see every instance that can serve.
    let instance = sync_protocol::types::Id::random()
        .map_err(|e| CommandError(format!("no randomness: {e}")))?;
    store
        .hold_lease(instance, store.clock().now() + restore::LEASE_SECONDS)
        .await
        .map_err(|e| CommandError(format!("can't take a lease: {e}")))?;
    let (moved, generation_moved) = tokio::sync::oneshot::channel();
    let lease = restore::spawn_lease(store.clone(), instance, restore::LEASE_PERIOD, moved);
    tracing::info!("serving");
    eprintln!("sync-server listening on {bound}");
    let accounts = Arc::new(accounts);
    let maintenance = maintenance::spawn(store.clone(), blobs.clone(), accounts.clone());
    let state = AppState {
        store: store.clone(),
        accounts,
        blobs,
        rate: Arc::new(rate),
        channels: realtime::Channels::default(),
        relays: relay::Relays::default(),
    };
    let (failure, failed) = tokio::sync::oneshot::channel();
    let watched = store.clone();
    let shutdown = async move {
        let cause = tokio::select! {
            () = shutdown_signal() => return,
            Ok(()) = generation_moved => "the database moved to another restore generation",
            () = watched.backend().failed() => "the store's writer stopped",
        };
        tracing::error!(cause, "stopping");
        let _ = failure.send(cause);
    };
    serve_on(state, listener, shutdown, config.connections).await;
    maintenance.abort();
    lease.abort();
    if let Err(error) = store.drop_lease(instance).await {
        tracing::warn!("can't drop the instance's lease: {error}");
    }
    pruning.abort();
    expiry.abort();
    counters.abort();
    store.backend().close().await;
    tracing::info!("stopped");
    match failed.await {
        Ok(cause) => Err(CommandError(format!("{cause}; start the server again"))),
        Err(_) => Ok(()),
    }
}

/// `sync-server blobs migrate-to-s3`: moves every segment of the data
/// directory's disk store into the S3 bucket `target` names, checking each
/// one's hash before it deletes the local copy. A rerun after an
/// interruption finishes the job. Afterwards `serve` reads the bucket.
pub async fn migrate_blobs_to_s3(
    data_dir: &std::path::Path,
    target: &BlobStoreConfig,
) -> Result<blobs::Migration, CommandError> {
    if *target == BlobStoreConfig::Disk {
        return Err(CommandError(
            "set NOURA_S3_BUCKET to the bucket the blobs move to".into(),
        ));
    }
    let from = BlobStoreConfig::Disk.open(data_dir)?;
    let to = target.open(data_dir)?;
    blobs::migrate(from.as_ref(), to.as_ref())
        .await
        .map_err(|e| CommandError(format!("the migration stopped: {e}")))
}

/// Deletes the limiter's counts of ended windows every minute, so no count
/// outlives its window by more than that (§29).
fn spawn_counter_pruning(limiter: Arc<dyn Limiter>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut every = tokio::time::interval(sync_store::limiter::PRUNE_EVERY);
        loop {
            every.tick().await;
            if let Err(error) = limiter.prune().await {
                tracing::warn!("can't prune the rate counters: {error}");
            }
        }
    })
}

/// `sync-server healthcheck`: whether a Noura sync server answers
/// `GET /v2/ready` at `address` within five seconds, which takes a write
/// through its store. An unspecified address checks the loopback address on
/// that port.
pub fn healthcheck(mut address: SocketAddr) -> bool {
    if address.ip().is_unspecified() {
        address.set_ip(match address {
            SocketAddr::V4(_) => std::net::Ipv4Addr::LOCALHOST.into(),
            SocketAddr::V6(_) => std::net::Ipv6Addr::LOCALHOST.into(),
        });
    }
    let timeout = Duration::from_secs(5);
    let check = || -> std::io::Result<bool> {
        let mut stream = TcpStream::connect_timeout(&address, timeout)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        stream
            .write_all(b"GET /v2/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
        let mut response = Vec::new();
        stream.take(64 * 1024).read_to_end(&mut response)?;
        let text = String::from_utf8_lossy(&response).to_ascii_lowercase();
        Ok(text.starts_with("http/1.1 200")
            && text
                .contains(&sync_protocol::messages::RESTORE_GENERATION_HEADER.to_ascii_lowercase()))
    };
    check().unwrap_or(false)
}

/// The libraries the binary links, for `sync-server version`: the SQLite
/// that sqlx bundles and the OpenSSL that webauthn-rs needs, built from
/// source so the Linux server stays one static binary.
pub async fn linked_libraries() -> Result<String, Box<dyn std::error::Error>> {
    let origin = url::Url::parse("https://localhost")?;
    webauthn_rs::WebauthnBuilder::new("localhost", &origin)?.build()?;
    let sqlite = sync_store_sqlite::sqlite_version().await?;
    Ok(format!("SQLite {sqlite}, {}", openssl::version::version()))
}
