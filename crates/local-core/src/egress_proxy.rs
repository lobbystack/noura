//! The egress proxy (ADR 0011): the one way out for an Orb's sandboxed
//! commands and its browser.
//!
//! A run opens one [`ProxyPass`] per command, and one for its browser. Each
//! pass listens on a loopback port of its own and takes `CONNECT` tunnels
//! and absolute-form `http://` requests, one per client connection. The
//! port is the pass's credential: the sandbox lets a command reach only
//! the one port its policy names, so a command can't use another
//! command's pass or another run's grants. A pass serves in one of two
//! modes:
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

use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use parking_lot::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Handle;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use tokio::task::JoinHandle;

pub use net::{Dialer, NetFuture, Resolver, SystemNet};

use crate::web_access::{address_is_local_or_private, host_is_local_or_private};
use http::{Target, TargetHost};
use relay::{Directions, Stop};

/// The most connections one run may hold open through the proxy at once,
/// tunnels and plain requests together.
pub const MAX_TUNNELS_PER_RUN: usize = 256;

/// The most requests to Noura's own bridge that one run may hold open at
/// once. They have a limit of their own, as each can wait hours for you:
/// they never take a connection to the internet away, nor the other way
/// round.
pub const MAX_BRIDGE_REQUESTS_PER_RUN: usize = 64;

/// How long a connection may carry no bytes before the proxy closes it.
pub const TUNNEL_IDLE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// The package indexes commands reach without a grant, until the
/// toolchain manifest (ticket 24) names its own: PyPI and its files, and
/// npm's registry.
pub const PACKAGE_INDEXES: &[&str] = &["pypi.org", "files.pythonhosted.org", "registry.npmjs.org"];

/// The most connections waiting to send their request head, across
/// every pass.
const MAX_WAITING: usize = 512;

/// How many of the latest ports the proxy never hands out again, so a
/// process left over from an ended command can't reach a newer pass that
/// got its old port.
const REMEMBERED_PORTS: usize = 4096;

/// The most distinct attempts a pass records; later ones only count.
const MAX_ATTEMPTS: usize = 256;

/// Bounds on the proxy's connections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProxyLimits {
    /// Open connections per run.
    pub max_tunnels_per_run: usize,
    /// Open requests to the local routes of a run's passes, which don't
    /// count as connections above.
    pub max_bridge_requests_per_run: usize,
    /// How long a connection may idle, except one that waits for the
    /// answer of the pass's local route.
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
            max_bridge_requests_per_run: MAX_BRIDGE_REQUESTS_PER_RUN,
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

/// Decides whether a host name is refused before DNS: true when it carries
/// workspace text.
pub type HostGuard = Arc<dyn Fn(&str) -> bool + Send + Sync>;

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
    /// Whether the holder tried to reach anything through the proxy,
    /// refused or not.
    pub fn reached_network(&self) -> bool {
        !self.attempts.is_empty() || self.more > 0
    }

    /// Whether the proxy connected the holder to a server, so its output
    /// may hold what that server sent. An attempt past the ones kept
    /// counts, since nothing says how it went.
    pub fn connected(&self) -> bool {
        self.more > 0
            || self
                .attempts
                .iter()
                .any(|attempt| attempt.refused.is_none())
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

/// The egress proxy. Its passes run on the Tokio runtime it started on;
/// dropping it closes every connection.
pub struct EgressProxy {
    shared: Arc<Shared>,
}

struct Shared {
    limits: ProxyLimits,
    package_indexes: Mutex<Vec<String>>,
    resolver: Arc<dyn Resolver>,
    dialer: Arc<dyn Dialer>,
    credentials: Arc<dyn InjectedCredentials>,
    runtime: Handle,
    /// The latest ports handed out, oldest first, which the proxy never
    /// hands out again.
    ports: Mutex<VecDeque<u16>>,
    waiting: Arc<Semaphore>,
    shutdown: watch::Sender<bool>,
}

struct RunState {
    network: Mutex<Vec<String>>,
    approved: Mutex<Vec<String>>,
    asked: Mutex<HashSet<String>>,
    /// A host name carrying workspace text is refused unless it was
    /// approved for this run.
    host_guard: Mutex<Option<HostGuard>>,
    ask: AskForHost,
    open: AtomicUsize,
    /// Requests to the local routes of its passes.
    open_bridge: AtomicUsize,
    closed: watch::Sender<bool>,
}

struct PassState {
    mode: PassMode,
    run: Arc<RunState>,
    used: Mutex<NetworkUse>,
    /// Optional per-command virtual host forwarded straight to a host-side
    /// loopback bridge (e.g. `noura-mcp.local` -> MCP Code Mode bridge) for
    /// plain HTTP requests only, without exposing any credential or opening
    /// general loopback access.
    local_route: Mutex<Option<(String, SocketAddr)>>,
    closed: watch::Sender<bool>,
}

impl EgressProxy {
    /// A proxy whose passes run on the current Tokio runtime. Fails
    /// outside one.
    pub fn new(options: ProxyOptions) -> io::Result<Self> {
        let runtime = Handle::try_current().map_err(io::Error::other)?;
        Ok(Self {
            shared: Arc::new(Shared {
                limits: options.limits,
                package_indexes: Mutex::new(normalize_all(&options.package_indexes)),
                resolver: options.resolver,
                dialer: options.dialer,
                credentials: options.credentials,
                runtime,
                ports: Mutex::new(VecDeque::new()),
                waiting: Arc::new(Semaphore::new(MAX_WAITING)),
                shutdown: watch::Sender::new(false),
            }),
        })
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
                network: Mutex::new(normalize_all(&network.network)),
                approved: Mutex::new(Vec::new()),
                asked: Mutex::new(HashSet::new()),
                host_guard: Mutex::new(None),
                ask: network.ask,
                open: AtomicUsize::new(0),
                open_bridge: AtomicUsize::new(0),
                closed: watch::Sender::new(false),
            }),
        }
    }
}

impl Drop for EgressProxy {
    fn drop(&mut self) {
        self.shared.shutdown.send_replace(true);
    }
}

impl fmt::Debug for EgressProxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EgressProxy").finish_non_exhaustive()
    }
}

/// One run's view of the proxy.
pub struct ProxyRun {
    shared: Arc<Shared>,
    run: Arc<RunState>,
}

impl ProxyRun {
    /// Replaces the hosts the Orb's `network` covers, as its file changes
    /// during a run.
    pub fn set_network(&self, network: &[String]) {
        *self.run.network.lock() = normalize_all(network);
    }

    /// After a run takes in untrusted content, forget the hosts it allowed
    /// earlier and the hosts it asked about, so each asks again.
    pub fn taint(&self) {
        self.run.approved.lock().clear();
        self.run.asked.lock().clear();
    }

    /// Sets a guard for host names that carry workspace text: such a host
    /// is refused unless the person allowed it after the taint.
    pub fn set_host_guard(&self, guard: Arc<dyn Fn(&str) -> bool + Send + Sync>) {
        *self.run.host_guard.lock() = Some(guard);
    }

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

    /// A pass for one command, listening on a port of its own. Start the
    /// command with that port as its proxy, and drop the pass when the
    /// command ends: the port closes, and so do its connections.
    pub fn open_command(&self) -> io::Result<ProxyPass> {
        self.open(PassMode::Command)
    }

    /// A pass for the run's browser.
    pub fn open_browser(&self) -> io::Result<ProxyPass> {
        self.open(PassMode::Browser)
    }

    /// How many connections the run holds open.
    pub fn open_tunnels(&self) -> usize {
        self.run.open.load(Ordering::SeqCst)
    }

    fn open(&self, mode: PassMode) -> io::Result<ProxyPass> {
        let listener = self.shared.fresh_listener()?;
        let address = listener.local_addr()?;
        let listener = {
            let _runtime = self.shared.runtime.enter();
            TcpListener::from_std(listener)?
        };
        let state = Arc::new(PassState {
            mode,
            run: Arc::clone(&self.run),
            used: Mutex::new(NetworkUse::default()),
            local_route: Mutex::new(None),
            closed: watch::Sender::new(false),
        });
        let accept = self.shared.runtime.spawn(accept(
            listener,
            Arc::clone(&self.shared),
            Arc::clone(&state),
        ));
        tracing::debug!(%address, ?mode, "opened a proxy pass");
        Ok(ProxyPass {
            state,
            address,
            accept,
        })
    }
}

impl Drop for ProxyRun {
    fn drop(&mut self) {
        self.run.closed.send_replace(true);
    }
}

impl fmt::Debug for ProxyRun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxyRun")
            .field("network", &self.run.network)
            .finish_non_exhaustive()
    }
}

/// One command's or one browser's way through the proxy: a loopback port
/// of its own, open until the pass drops or its run closes.
pub struct ProxyPass {
    state: Arc<PassState>,
    address: SocketAddr,
    accept: JoinHandle<()>,
}

impl ProxyPass {
    /// The pass's loopback address: the proxy for one command
    /// (`StartRequest::proxy` in `orb-runtime`) or the browser.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// The pass as a proxy URL, for `HTTPS_PROXY` and its kin.
    pub fn proxy_url(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn mode(&self) -> PassMode {
        self.state.mode
    }

    /// Route plain `http://<host>/...` requests arriving on this pass to
    /// `address` (which must be loopback), bypassing external egress rules.
    /// Does not permit `CONNECT` tunnels or general loopback access. Only
    /// the host sets the route, and only its requests may wait for an answer
    /// without the idle limit, so a command can't reach anything else that
    /// way.
    pub fn set_local_route(&self, host: &str, address: SocketAddr) -> bool {
        if !address.ip().is_loopback() {
            return false;
        }
        *self.state.local_route.lock() = Some((host.to_ascii_lowercase(), address));
        true
    }

    /// What the holder tried to reach so far.
    pub fn network_use(&self) -> NetworkUse {
        self.state.used.lock().clone()
    }
}

impl Drop for ProxyPass {
    fn drop(&mut self) {
        self.accept.abort();
        self.state.closed.send_replace(true);
    }
}

impl fmt::Debug for ProxyPass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxyPass")
            .field("mode", &self.state.mode)
            .field("address", &self.address)
            .finish()
    }
}

async fn accept(listener: TcpListener, shared: Arc<Shared>, pass: Arc<PassState>) {
    let mut run_closed = pass.run.closed.subscribe();
    let mut shutdown = shared.shutdown.subscribe();
    loop {
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            _ = run_closed.wait_for(|closed| *closed) => return,
            _ = shutdown.wait_for(|closed| *closed) => return,
        };
        let (stream, peer) = match accepted {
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
        tokio::spawn(serve(
            Arc::clone(&shared),
            Arc::clone(&pass),
            stream,
            permit,
        ));
    }
}

async fn serve(
    shared: Arc<Shared>,
    pass: Arc<PassState>,
    mut client: TcpStream,
    permit: OwnedSemaphorePermit,
) {
    let _ = client.set_nodelay(true);
    let head = tokio::time::timeout(shared.limits.head_timeout, http::read_head(&mut client)).await;
    drop(permit);
    let Ok(Some((head, rest))) = head else {
        return;
    };
    if *pass.closed.borrow() || *pass.run.closed.borrow() {
        return;
    }
    let Some(target) = http::target(&head) else {
        let refusal = Refusal::Unsupported;
        let reply = http::refusal(refusal.status(), &refusal.reason(""));
        let _ = client.write_all(&reply).await;
        return;
    };
    let host = target.host.text();
    let local_bridge = target
        .origin_form
        .is_some()
        .then(|| {
            let route = pass.local_route.lock();
            route
                .as_ref()
                .filter(|(allowed_host, _)| {
                    target.port == 80 && host.eq_ignore_ascii_case(allowed_host)
                })
                .map(|(_, addr)| *addr)
        })
        .flatten();
    let (upstream, _slot) = if let Some(addr) = local_bridge {
        match shared.open_bridge(&pass, addr).await {
            Ok(opened) => opened,
            Err(refusal) => {
                let reply = http::refusal(refusal.status(), &refusal.reason(&host));
                let _ = client.write_all(&reply).await;
                return;
            }
        }
    } else {
        let opened = shared.open(&pass, &target).await;
        pass.used.lock().record(Attempt {
            host: host.clone(),
            port: target.port,
            refused: opened.as_ref().err().copied(),
        });
        match opened {
            Ok(opened) => opened,
            Err(refusal) => {
                tracing::debug!(%host, port = target.port, ?refusal, "the proxy refused a request");
                let reply = http::refusal(refusal.status(), &refusal.reason(&host));
                let _ = client.write_all(&reply).await;
                return;
            }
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
    let injected = if local_bridge.is_some() {
        Vec::new()
    } else {
        shared.credentials.headers_for(&host, target.port)
    };
    let Some((upstream_head, body)) = http::upstream_head(&head, &target, &injected) else {
        let refusal = Refusal::Unsupported;
        let reply = http::refusal(refusal.status(), &refusal.reason(&host));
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
    if local_bridge.is_some() {
        relay::relay_answer(client, upstream, stop).await;
    } else {
        relay::relay(client, upstream, Directions::ResponseOnly, idle, stop).await;
    }
}

/// Holds one of a run's open connections until dropped.
struct Slot {
    run: Arc<RunState>,
    of: fn(&RunState) -> &AtomicUsize,
}

impl Slot {
    /// One of the `max` connections that `of` counts for `run`.
    fn take(
        run: &Arc<RunState>,
        of: fn(&RunState) -> &AtomicUsize,
        max: usize,
    ) -> Result<Self, Refusal> {
        of(run)
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |open| {
                (open < max).then_some(open + 1)
            })
            .map(|_| Self {
                run: Arc::clone(run),
                of,
            })
            .map_err(|_| Refusal::TooManyTunnels)
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        (self.of)(&self.run).fetch_sub(1, Ordering::SeqCst);
    }
}

impl Shared {
    /// A loopback listener on a port none of the latest passes had.
    fn fresh_listener(&self) -> io::Result<std::net::TcpListener> {
        // Holding each refused listener until the end keeps the system
        // from handing the same port straight back.
        let mut refused = Vec::new();
        for _ in 0..32 {
            let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let port = listener.local_addr()?.port();
            let mut ports = self.ports.lock();
            if ports.contains(&port) {
                refused.push(listener);
                continue;
            }
            if ports.len() == REMEMBERED_PORTS {
                ports.pop_front();
            }
            ports.push_back(port);
            listener.set_nonblocking(true)?;
            return Ok(listener);
        }
        Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            "no fresh loopback port for a proxy pass",
        ))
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
        let slot = Slot::take(&pass.run, |run| &run.open, self.limits.max_tunnels_per_run)?;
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

    /// Connects a request to the pass's local route at `address`.
    async fn open_bridge(
        &self,
        pass: &PassState,
        address: SocketAddr,
    ) -> Result<(TcpStream, Slot), Refusal> {
        let max = self.limits.max_bridge_requests_per_run;
        let slot = Slot::take(&pass.run, |run| &run.open_bridge, max)?;
        let connected =
            tokio::time::timeout(self.limits.connect_timeout, TcpStream::connect(address)).await;
        let Ok(Ok(stream)) = connected else {
            return Err(Refusal::Unreachable);
        };
        let _ = stream.set_nodelay(true);
        Ok((stream, slot))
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
                let approved = run.approved.lock().iter().any(|entry| covers(entry, &host));
                let guarded = run
                    .host_guard
                    .lock()
                    .as_ref()
                    .is_some_and(|guard| guard(&host))
                    && !run.approved.lock().iter().any(|entry| entry == &host);
                let in_network = run.network.lock().iter().any(|entry| covers(entry, &host));
                let granted = in_network
                    || approved
                    || matches!(target.host, TargetHost::Name(_))
                        && self
                            .package_indexes
                            .lock()
                            .iter()
                            .any(|entry| covers(entry, &host));
                if guarded || !granted {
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
}

/// Whether the `network` entry `entry` covers `host`, by the workspace
/// format's rule for the field.
fn covers(entry: &str, host: &str) -> bool {
    workspace_format::orb::host_covers(entry, host)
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
