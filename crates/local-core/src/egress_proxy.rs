//! The egress proxy (ADR 0011): the one way out for an Orb's sandboxed
//! commands and its browser.
//!
//! The proxy listens on a loopback port and takes `CONNECT` tunnels and
//! absolute-form `http://` requests, one per client connection. Each
//! request names a pass in its `Proxy-Authorization` header: a run opens
//! one [`ProxyPass`] per command, and one for its browser. A pass serves
//! in one of two modes:
//!
//! - **Command**: a host passes when the Orb's `network` field lists it,
//!   an approval allowed it during the run, or it's a package index the
//!   toolchain manifest names. Any other host fails at once, and the run's
//!   [`AskForHost`] callback hears about it, once per host and run.
//! - **Browser**: public hosts pass, so pages load their resources.
//!
//! In both modes the proxy resolves a name only after the host passes, and
//! refuses the connection when any resolved address is loopback, private,
//! link-local, carrier-grade NAT or cloud metadata, with web access's own
//! checks. A redirect is a new request through the proxy, so every hop
//! meets the same checks. Each pass records what its holder tried to
//! reach, refusals included, so the runtime knows which commands reached
//! the network.

mod http;
mod net;
mod relay;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use parking_lot::Mutex;
use ring::rand::SecureRandom;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use tokio::task::JoinHandle;

pub use net::{Dialer, NetFuture, Resolver, SystemNet};

use crate::web_access::{address_is_local_or_private, host_is_local_or_private};
use http::{Target, TargetHost};
use relay::{Directions, Stop};

/// The most connections one run may hold open through the proxy at once,
/// tunnels and plain requests together.
pub const MAX_TUNNELS_PER_RUN: usize = 256;

/// How long a connection may carry no bytes before the proxy closes it.
pub const TUNNEL_IDLE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// The package indexes commands reach without a grant, until the
/// toolchain manifest (ticket 24) names its own: PyPI and its files, and
/// npm's registry.
pub const PACKAGE_INDEXES: &[&str] = &["pypi.org", "files.pythonhosted.org", "registry.npmjs.org"];

/// The user name in each pass's proxy URL. The proxy ignores it.
pub const PROXY_USER: &str = "noura";

/// The most connections waiting to send their request head. A command
/// without a pass can't hold more than this many open.
const MAX_WAITING: usize = 512;

/// The most distinct attempts a pass records; later ones only count.
const MAX_ATTEMPTS: usize = 256;

/// Bounds on the proxy's connections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProxyLimits {
    /// Open connections per run.
    pub max_tunnels_per_run: usize,
    /// How long a connection may idle.
    pub idle_timeout: Duration,
    /// How long a client may take to send its request head.
    pub head_timeout: Duration,
    /// How long a name may take to resolve.
    pub resolve_timeout: Duration,
    /// How long a connection to the host may take.
    pub connect_timeout: Duration,
}

impl Default for ProxyLimits {
    fn default() -> Self {
        Self {
            max_tunnels_per_run: MAX_TUNNELS_PER_RUN,
            idle_timeout: TUNNEL_IDLE_TIMEOUT,
            head_timeout: Duration::from_secs(30),
            resolve_timeout: Duration::from_secs(10),
            connect_timeout: Duration::from_secs(30),
        }
    }
}

/// Headers the proxy adds to a plain HTTP request, so a command can use a
/// key it never sees (ADR 0011). An added header replaces the client's
/// header of the same name. Nothing adds any yet: tunnels hide their
/// headers, and connectors bring the first use in phase 3.
pub trait InjectedCredentials: Send + Sync {
    fn headers_for(&self, host: &str, port: u16) -> Vec<(String, String)>;
}

/// Adds nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoInjectedCredentials;

impl InjectedCredentials for NoInjectedCredentials {
    fn headers_for(&self, _host: &str, _port: u16) -> Vec<(String, String)> {
        Vec::new()
    }
}

/// How to start a proxy.
#[derive(Clone)]
pub struct ProxyOptions {
    pub limits: ProxyLimits,
    /// Hosts every command reaches without a grant, as `network` entries.
    pub package_indexes: Vec<String>,
    pub resolver: Arc<dyn Resolver>,
    pub dialer: Arc<dyn Dialer>,
    pub credentials: Arc<dyn InjectedCredentials>,
}

impl Default for ProxyOptions {
    fn default() -> Self {
        Self {
            limits: ProxyLimits::default(),
            package_indexes: PACKAGE_INDEXES
                .iter()
                .map(|&host| host.to_owned())
                .collect(),
            resolver: Arc::new(SystemNet),
            dialer: Arc::new(SystemNet),
            credentials: Arc::new(NoInjectedCredentials),
        }
    }
}

/// A host a command tried to reach that its run hasn't allowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostAsk {
    /// A lowercase host name, or an IP address.
    pub host: String,
    pub port: u16,
}

/// Hears each host a run's commands tried to reach without a grant, once
/// per host and run. Ticket 23 turns it into an approval request. The
/// proxy calls it on its own tasks, so it must return quickly.
pub type AskForHost = Arc<dyn Fn(HostAsk) + Send + Sync>;

/// What a run's commands may reach.
#[derive(Clone)]
pub struct RunNetwork {
    /// The Orb's `network` field: host names, and `*.example.com` for
    /// every name under `example.com`.
    pub network: Vec<String>,
    pub ask: AskForHost,
}

/// How a pass's requests are judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassMode {
    /// Granted hosts and package indexes only.
    Command,
    /// Any public host.
    Browser,
}

/// Why the proxy refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// The run hasn't allowed the host. The run's [`AskForHost`] heard
    /// about it.
    NotGranted,
    /// The host is, or resolves to, a loopback, private, link-local,
    /// carrier-grade NAT or metadata address.
    LocalAddress,
    /// The run already holds the most open connections it may.
    TooManyTunnels,
    /// The name didn't resolve.
    Unresolved,
    /// No resolved address answered.
    Unreachable,
    /// The request was neither `CONNECT` nor a plain `http://` request
    /// the proxy forwards.
    Unsupported,
}

impl Refusal {
    fn status(self) -> u16 {
        match self {
            Self::NotGranted | Self::LocalAddress => 403,
            Self::TooManyTunnels => 503,
            Self::Unresolved | Self::Unreachable => 502,
            Self::Unsupported => 501,
        }
    }

    /// The reason the proxy gives the client, for `host`.
    pub fn reason(self, host: &str) -> String {
        match self {
            Self::NotGranted => format!(
                "Noura blocked {host}: this Orb may not reach it yet. Noura asked to allow it; try again once it's allowed."
            ),
            Self::LocalAddress => {
                format!("Noura blocked {host}: Orbs can't reach local or private addresses.")
            }
            Self::TooManyTunnels => {
                "Noura blocked the connection: this run has too many open connections.".into()
            }
            Self::Unresolved => format!("Noura couldn't resolve {host}."),
            Self::Unreachable => format!("Noura couldn't connect to {host}."),
            Self::Unsupported => {
                "Noura's proxy takes CONNECT and plain http:// requests only.".into()
            }
        }
    }
}

/// One host a pass's holder tried to reach.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Attempt {
    pub host: String,
    pub port: u16,
    /// `None` when the proxy connected it.
    pub refused: Option<Refusal>,
}

/// What a pass's holder tried to reach.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NetworkUse {
    /// Distinct attempts, oldest first, up to 256.
    pub attempts: Vec<Attempt>,
    /// Attempts past the 256 kept.
    pub more: usize,
}

impl NetworkUse {
    /// Whether the holder sent anything through the proxy, refused or
    /// not. A command that did produced output that may hold what a
    /// server sent, so ticket 23 labels it untrusted.
    pub fn reached_network(&self) -> bool {
        !self.attempts.is_empty() || self.more > 0
    }

    pub fn refusals(&self) -> impl Iterator<Item = &Attempt> {
        self.attempts
            .iter()
            .filter(|attempt| attempt.refused.is_some())
    }

    fn record(&mut self, attempt: Attempt) {
        if self.attempts.contains(&attempt) {
            return;
        }
        if self.attempts.len() < MAX_ATTEMPTS {
            self.attempts.push(attempt);
        } else {
            self.more += 1;
        }
    }
}

/// The egress proxy. It runs on the Tokio runtime it started on until
/// dropped, which closes every connection.
pub struct EgressProxy {
    shared: Arc<Shared>,
    address: SocketAddr,
    accept: JoinHandle<()>,
}

struct Shared {
    limits: ProxyLimits,
    package_indexes: Mutex<Vec<String>>,
    resolver: Arc<dyn Resolver>,
    dialer: Arc<dyn Dialer>,
    credentials: Arc<dyn InjectedCredentials>,
    /// Each open pass, by the BLAKE3 hash of its token.
    passes: Mutex<HashMap<[u8; 32], Arc<PassState>>>,
    waiting: Arc<Semaphore>,
    shutdown: watch::Sender<bool>,
}

struct RunState {
    network: Vec<String>,
    approved: Mutex<Vec<String>>,
    asked: Mutex<HashSet<String>>,
    ask: AskForHost,
    open: AtomicUsize,
    closed: watch::Sender<bool>,
}

struct PassState {
    mode: PassMode,
    run: Arc<RunState>,
    used: Mutex<NetworkUse>,
    closed: watch::Sender<bool>,
}

impl EgressProxy {
    /// Starts a proxy on `127.0.0.1` at a free port. Call it inside a
    /// Tokio runtime.
    pub async fn start(options: ProxyOptions) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared {
            limits: options.limits,
            package_indexes: Mutex::new(normalize_all(&options.package_indexes)),
            resolver: options.resolver,
            dialer: options.dialer,
            credentials: options.credentials,
            passes: Mutex::new(HashMap::new()),
            waiting: Arc::new(Semaphore::new(MAX_WAITING)),
            shutdown: watch::Sender::new(false),
        });
        let accept = tokio::spawn(accept(listener, Arc::clone(&shared)));
        tracing::debug!(%address, "egress proxy listening");
        Ok(Self {
            shared,
            address,
            accept,
        })
    }

    /// The loopback address commands and the browser reach the proxy at.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Replaces the package indexes commands reach without a grant, as a
    /// new toolchain manifest names them.
    pub fn set_package_indexes(&self, hosts: &[String]) {
        *self.shared.package_indexes.lock() = normalize_all(hosts);
    }

    /// Opens a run. Dropping the [`ProxyRun`] closes its passes and
    /// connections.
    pub fn open_run(&self, network: RunNetwork) -> ProxyRun {
        ProxyRun {
            shared: Arc::clone(&self.shared),
            run: Arc::new(RunState {
                network: normalize_all(&network.network),
                approved: Mutex::new(Vec::new()),
                asked: Mutex::new(HashSet::new()),
                ask: network.ask,
                open: AtomicUsize::new(0),
                closed: watch::Sender::new(false),
            }),
        }
    }
}

impl Drop for EgressProxy {
    fn drop(&mut self) {
        self.accept.abort();
        self.shared.shutdown.send_replace(true);
    }
}

impl fmt::Debug for EgressProxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EgressProxy")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

/// One run's view of the proxy.
pub struct ProxyRun {
    shared: Arc<Shared>,
    run: Arc<RunState>,
}

impl ProxyRun {
    /// Allows `host` for the rest of the run, after you approved it. Takes
    /// a host name, a `*.` pattern or an IP address.
    pub fn allow(&self, host: &str) {
        let host = normalize(host);
        let mut approved = self.run.approved.lock();
        if !approved.contains(&host) {
            approved.push(host.clone());
        }
        self.run.asked.lock().remove(&host);
    }

    /// A pass for one command. Drop it when the command ends: its token
    /// stops working and its connections close.
    pub fn open_command(&self) -> ProxyPass {
        self.open(PassMode::Command)
    }

    /// A pass for the run's browser.
    pub fn open_browser(&self) -> ProxyPass {
        self.open(PassMode::Browser)
    }

    /// How many connections the run holds open.
    pub fn open_tunnels(&self) -> usize {
        self.run.open.load(Ordering::SeqCst)
    }

    fn open(&self, mode: PassMode) -> ProxyPass {
        let mut bytes = [0u8; 32];
        ring::rand::SystemRandom::new()
            .fill(&mut bytes)
            .expect("the system's random number generator works");
        let token = hex(&bytes);
        let key = *blake3::hash(token.as_bytes()).as_bytes();
        let state = Arc::new(PassState {
            mode,
            run: Arc::clone(&self.run),
            used: Mutex::new(NetworkUse::default()),
            closed: watch::Sender::new(false),
        });
        self.shared.passes.lock().insert(key, Arc::clone(&state));
        ProxyPass {
            shared: Arc::clone(&self.shared),
            state,
            key,
            token,
        }
    }
}

impl Drop for ProxyRun {
    fn drop(&mut self) {
        self.run.closed.send_replace(true);
        self.shared
            .passes
            .lock()
            .retain(|_, pass| !Arc::ptr_eq(&pass.run, &self.run));
    }
}

impl fmt::Debug for ProxyRun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxyRun")
            .field("network", &self.run.network)
            .finish_non_exhaustive()
    }
}

/// One command's or one browser's credential for the proxy. Its token
/// works until the pass drops.
pub struct ProxyPass {
    shared: Arc<Shared>,
    state: Arc<PassState>,
    key: [u8; 32],
    token: String,
}

impl ProxyPass {
    /// The secret the holder sends as the password in `Proxy-Authorization:
    /// Basic`. 64 lowercase hexadecimal digits.
    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn mode(&self) -> PassMode {
        self.state.mode
    }

    /// The proxy URL with this pass's credential, for `HTTPS_PROXY` and
    /// its kin.
    pub fn proxy_url(&self, proxy: SocketAddr) -> String {
        format!("http://{PROXY_USER}:{}@{proxy}", self.token)
    }

    /// What the holder tried to reach so far.
    pub fn network_use(&self) -> NetworkUse {
        self.state.used.lock().clone()
    }
}

impl Drop for ProxyPass {
    fn drop(&mut self) {
        self.shared.passes.lock().remove(&self.key);
        self.state.closed.send_replace(true);
    }
}

impl fmt::Debug for ProxyPass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxyPass")
            .field("mode", &self.state.mode)
            .finish_non_exhaustive()
    }
}

async fn accept(listener: TcpListener, shared: Arc<Shared>) {
    loop {
        let (stream, peer) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(error) => {
                // Out of file descriptors or similar: wait, then go on.
                tracing::debug!(%error, "the proxy couldn't accept a connection");
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            }
        };
        if !peer.ip().is_loopback() {
            continue;
        }
        let Ok(permit) = Arc::clone(&shared.waiting).try_acquire_owned() else {
            continue;
        };
        tokio::spawn(serve(Arc::clone(&shared), stream, permit));
    }
}

async fn serve(shared: Arc<Shared>, mut client: TcpStream, permit: OwnedSemaphorePermit) {
    let _ = client.set_nodelay(true);
    let head = tokio::time::timeout(shared.limits.head_timeout, http::read_head(&mut client)).await;
    drop(permit);
    let Ok(Some((head, rest))) = head else {
        return;
    };
    let pass = head
        .proxy_token()
        .and_then(|token| shared.pass(&token))
        .filter(|pass| !*pass.closed.borrow());
    let Some(pass) = pass else {
        let reply = http::refusal(407, "Noura's proxy needs this command's credential.", true);
        let _ = client.write_all(&reply).await;
        return;
    };
    let Some(target) = http::target(&head) else {
        let refusal = Refusal::Unsupported;
        let reply = http::refusal(refusal.status(), &refusal.reason(""), false);
        let _ = client.write_all(&reply).await;
        return;
    };
    let host = target.host.text();
    let opened = shared.open(&pass, &target).await;
    pass.used.lock().record(Attempt {
        host: host.clone(),
        port: target.port,
        refused: opened.as_ref().err().copied(),
    });
    let (upstream, _slot) = match opened {
        Ok(opened) => opened,
        Err(refusal) => {
            tracing::debug!(%host, port = target.port, ?refusal, "the proxy refused a request");
            let reply = http::refusal(refusal.status(), &refusal.reason(&host), false);
            let _ = client.write_all(&reply).await;
            return;
        }
    };
    let stop = Stop::new(vec![
        pass.closed.subscribe(),
        pass.run.closed.subscribe(),
        shared.shutdown.subscribe(),
    ]);
    if stop.is_stopped() {
        return;
    }
    let idle = shared.limits.idle_timeout;
    let mut upstream = upstream;
    if target.origin_form.is_none() {
        if client.write_all(http::CONNECTED).await.is_err()
            || upstream.write_all(&rest).await.is_err()
        {
            return;
        }
        relay::relay(client, upstream, Directions::Both, idle, stop).await;
        return;
    }
    let injected = shared.credentials.headers_for(&host, target.port);
    let Some((upstream_head, body)) = http::upstream_head(&head, &target, &injected) else {
        let refusal = Refusal::Unsupported;
        let reply = http::refusal(refusal.status(), &refusal.reason(&host), false);
        let _ = client.write_all(&reply).await;
        return;
    };
    let early = rest.len().min(usize::try_from(body).unwrap_or(usize::MAX));
    if upstream.write_all(&upstream_head).await.is_err()
        || upstream.write_all(&rest[..early]).await.is_err()
    {
        return;
    }
    let remaining = body.saturating_sub(early as u64);
    if remaining > 0 {
        let mut body_reader = (&mut client).take(remaining);
        let sent = tokio::time::timeout(idle, tokio::io::copy(&mut body_reader, &mut upstream));
        if !matches!(sent.await, Ok(Ok(copied)) if copied == remaining) {
            return;
        }
    }
    relay::relay(client, upstream, Directions::ResponseOnly, idle, stop).await;
}

/// Holds one of a run's open connections until dropped.
struct Slot(Arc<RunState>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.open.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Shared {
    fn pass(&self, token: &str) -> Option<Arc<PassState>> {
        let key = blake3::hash(token.as_bytes());
        self.passes.lock().get(key.as_bytes()).cloned()
    }

    /// Judges a request, then resolves, checks and connects it.
    async fn open(&self, pass: &PassState, target: &Target) -> Result<(TcpStream, Slot), Refusal> {
        self.judge(pass, target)?;
        let addresses = match &target.host {
            TargetHost::Ip(address) => vec![*address],
            TargetHost::Name(name) => {
                let resolved = tokio::time::timeout(
                    self.limits.resolve_timeout,
                    self.resolver.resolve(name, target.port),
                )
                .await;
                match resolved {
                    Ok(Ok(addresses)) if !addresses.is_empty() => addresses,
                    _ => return Err(Refusal::Unresolved),
                }
            }
        };
        // Every answer must be public: a name that resolves to a public
        // and a private address could pick either on the next lookup.
        if addresses
            .iter()
            .any(|&address| address_is_local_or_private(address))
        {
            return Err(Refusal::LocalAddress);
        }
        let slot = self.take_slot(&pass.run)?;
        for address in addresses {
            let socket = SocketAddr::new(address, target.port);
            let connected =
                tokio::time::timeout(self.limits.connect_timeout, self.dialer.connect(socket))
                    .await;
            if let Ok(Ok(stream)) = connected {
                let _ = stream.set_nodelay(true);
                return Ok((stream, slot));
            }
        }
        Err(Refusal::Unreachable)
    }

    /// The decision that comes before any name lookup.
    fn judge(&self, pass: &PassState, target: &Target) -> Result<(), Refusal> {
        let host = target.host.text();
        let local = match &target.host {
            TargetHost::Ip(address) => address_is_local_or_private(*address),
            TargetHost::Name(name) => host_is_local_or_private(url::Host::Domain(name)),
        };
        // A local host never passes, so nobody gets asked about one.
        if local {
            return Err(Refusal::LocalAddress);
        }
        match pass.mode {
            PassMode::Browser => Ok(()),
            PassMode::Command => {
                let run = &pass.run;
                let granted = run.network.iter().any(|entry| covers(entry, &host))
                    || run.approved.lock().iter().any(|entry| covers(entry, &host))
                    || matches!(target.host, TargetHost::Name(_))
                        && self
                            .package_indexes
                            .lock()
                            .iter()
                            .any(|entry| covers(entry, &host));
                if !granted {
                    if run.asked.lock().insert(host.clone()) {
                        (run.ask)(HostAsk {
                            host,
                            port: target.port,
                        });
                    }
                    return Err(Refusal::NotGranted);
                }
                Ok(())
            }
        }
    }

    fn take_slot(&self, run: &Arc<RunState>) -> Result<Slot, Refusal> {
        let max = self.limits.max_tunnels_per_run;
        run.open
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |open| {
                (open < max).then_some(open + 1)
            })
            .map(|_| Slot(Arc::clone(run)))
            .map_err(|_| Refusal::TooManyTunnels)
    }
}

/// Whether the `network` entry `entry` covers `host`: the same host, or a
/// name under a `*.` entry's domain, as the workspace format defines the
/// field.
fn covers(entry: &str, host: &str) -> bool {
    if entry == host {
        return true;
    }
    entry
        .strip_prefix("*.")
        .and_then(|domain| host.strip_suffix(domain))
        .is_some_and(|rest| rest.len() > 1 && rest.ends_with('.'))
}

fn normalize(host: &str) -> String {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    // An IPv6 address as a URL writes it.
    match host
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
    {
        Some(inner) => inner
            .parse::<IpAddr>()
            .map_or(host.clone(), |address| address.to_string()),
        None => host,
    }
}

fn normalize_all(hosts: &[String]) -> Vec<String> {
    let mut out: Vec<String> = hosts.iter().map(|host| normalize(host)).collect();
    out.sort();
    out.dedup();
    out
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(64), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_entries_cover_their_hosts() {
        assert!(covers("example.com", "example.com"));
        assert!(!covers("example.com", "www.example.com"));
        assert!(covers("*.example.com", "www.example.com"));
        assert!(covers("*.example.com", "a.b.example.com"));
        assert!(!covers("*.example.com", "example.com"));
        assert!(!covers("*.example.com", "badexample.com"));
        assert!(!covers("*.example.com", ".example.com"));
    }

    #[test]
    fn hosts_normalize_like_requests() {
        assert_eq!(normalize("Example.COM."), "example.com");
        assert_eq!(normalize("[::1]"), "::1");
        assert_eq!(normalize("*.Example.com"), "*.example.com");
    }

    #[test]
    fn the_defaults_match_the_ticket() {
        let limits = ProxyLimits::default();
        assert_eq!(limits.max_tunnels_per_run, 256);
        assert_eq!(limits.idle_timeout, Duration::from_secs(300));
    }
}
