//! The sync service for protocol v2 (docs/workspace-format/sync-v2.md): it
//! creates remote workspaces, and fetches and checks each workspace's
//! policy, epochs and keys before anything trusts them.
//!
//! Account chains come from the server (§7). The service judges each one
//! against the heads the device keeps ([`account_heads`]), so a server that
//! forks or rolls back a chain gets caught, and it trusts a workspace only
//! through an anchor or a change its own account's active device signed
//! (§8).
//!
//! [`workspace::WorkspaceSync`] keeps the journal and the outbox, and
//! syncs the workspace's files through this service.

pub mod account_heads;
pub mod approval;
mod blobs;
pub mod checkpoints;
pub mod device;
pub mod device_list;
pub mod device_names;
pub mod heads;
pub mod invitations;
pub mod joining;
pub mod journal;
pub mod leases;
pub mod marks;
pub mod members;
pub mod realtime;
pub mod recovery;
pub mod registry;
pub mod relay;
pub mod removal;
pub mod reset;
mod routes;
pub mod run_blobs;
pub mod shares;
pub mod upkeep;
pub mod workspace;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use local_core::SyncCredentials;
use sync_key_envelope::v2::{DeviceKeys, EnvelopeHeader, unwrap, wrap};
use sync_protocol::account::AccountChain;
use sync_protocol::codec::{Bytes, Decode, Encode, List, Nested, Sorted, Text};
use sync_protocol::crypto::random_nonce;
use sync_protocol::keys::{
    EnvelopeVerdict, EpochChain, EpochParams, FailedEnvelopes, after_failed_envelopes, build_epoch,
    check_envelope, walk_lineage,
};
use sync_protocol::messages::{
    ChainAppendRequest, ChainAppendResponse, ChainCursor, ChainsRequest, ChainsResponse, ErrorBody,
    KeyRecord, KeysResponse, LimitsResponse, MEDIA_TYPE, Page, PageStatus, PolicyResponse,
    PullCursor, PullRequest, PullResponse, PushRequest, PushResponse, RESTORE_GENERATION_HEADER,
    RecordRef,
};

pub use account_heads::{Anchor, KeptHeads};
/// The credential store of v2 device secrets on this computer.
pub use local_core::DeviceKeychain;
use sync_protocol::policy::{AccountChains, PolicyChain, RecoveryStage};
use sync_protocol::records::{
    AccountHead, AccountLink, Card, Envelope, Epoch, EpochBundle, PolicyChange, PolicyKind,
    Profile, ProfilePayload, Signed,
};
use sync_protocol::types::{Digest, Id, Nonce, SecretKey};

/// Why a sync call failed.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    /// The server doesn't advertise protocol 2 (§2).
    #[error("the server speaks sync protocol {0}, not 2")]
    ProtocolUnsupported(u16),
    /// The server refused the request with a §26 error code.
    #[error("the server refused the request: {code}")]
    Refused {
        /// The error code.
        code: String,
        /// The HTTP status.
        status: u16,
        /// The code's detail.
        detail: Option<Vec<u8>>,
    },
    /// The server couldn't be reached, or answered outside the protocol.
    #[error("the sync server can't be reached: {0}")]
    Network(String),
    /// A record failed a client check; the code is a client error of §26,
    /// such as `sync_chain_gap`.
    #[error("{0}")]
    Check(&'static str),
    /// A local value can't take part in sync, such as a path that breaks the
    /// rules of §13.
    #[error("{0}")]
    Invalid(String),
    /// A file changed between the read and the write, so the write left
    /// it alone (`revision_conflict`).
    #[error("A file changed while Noura worked on it. Noura tries again.")]
    FileChanged,
    /// A sign-in through the browser ended without a session (§7).
    #[error("{0}")]
    SignIn(device::SignInEnd),
    /// The key of a domain's current epoch hasn't reached this device yet,
    /// such as an envelope still on its way: no verified check failed, and
    /// the device holds its cursor until the key arrives (§9, §13).
    #[error("the key of the current epoch hasn't arrived yet")]
    KeyMissing,
    /// A device removed the recovery kit's identity, so the kit can't
    /// recover; you reset your devices instead (§12).
    #[error(
        "This kit was removed and can't recover your account. Reset your devices to start over."
    )]
    KitRevoked,
}

impl SyncError {
    /// This error's check code as a new error, or a copy of what it says.
    pub(crate) fn clone_check(&self) -> Self {
        match self {
            Self::Check(code) => Self::Check(code),
            other => Self::Invalid(other.to_string()),
        }
    }

    /// Whether the device already waited out [`SILENCE`] for the server.
    pub(crate) fn waited_out(&self) -> bool {
        matches!(self, Self::Network(what) if what == NO_ANSWER || what == WENT_SILENT)
    }

    /// The server's error code, for a refusal.
    pub fn code(&self) -> Option<&str> {
        match self {
            SyncError::Refused { code, .. } => Some(code),
            SyncError::Check(code) => Some(code),
            _ => None,
        }
    }
}

/// A failure on this computer: `what` is the sentence you read, and
/// `detail`, such as an operating system error, goes to the diagnostic log.
pub(crate) fn local_failure(what: &str, detail: impl std::fmt::Display) -> SyncError {
    tracing::warn!(%detail, "{what}");
    SyncError::Invalid(what.to_owned())
}

/// A path that breaks the rules of §13, by the rule's name.
pub(crate) fn bad_path(rule: impl std::fmt::Display) -> SyncError {
    local_failure(
        "A file's path can't sync, because its name doesn't work on every computer.",
        rule,
    )
}

fn network(error: impl std::fmt::Display) -> SyncError {
    SyncError::Network(error.to_string())
}

fn random<T>(value: Result<T, sync_protocol::crypto::RandomError>) -> Result<T, SyncError> {
    value.map_err(|e| SyncError::Invalid(format!("no randomness: {e}")))
}

/// What a device needs to sync: its account, its keys, its session token
/// and the head from which it verified its own account chain.
#[derive(Clone)]
pub struct DeviceCredentials {
    /// The device's account.
    pub account: Id,
    /// The device's signing and X-Wing keys.
    pub keys: DeviceKeys,
    /// The session token's 43 characters.
    pub session_token: String,
    /// The head from which the device verified its own chain: the genesis
    /// it signed, or the approver's head of the offer that approved it
    /// (§8, Verifying the chain).
    pub reference_head: AccountHead,
}

impl DeviceCredentials {
    pub fn card(&self) -> Card {
        self.keys.card(self.account)
    }
}

/// An HTTP client for the v2 API.
#[derive(Clone)]
pub struct SyncClient {
    http: reqwest::Client,
    base: String,
    token: String,
    generation: Arc<AtomicU64>,
}

/// How long the server may take to answer, or go silent within an answer,
/// before the device gives the connection up. After sleep or a change of
/// network nothing tells a device that its connection is gone.
const SILENCE: std::time::Duration = std::time::Duration::from_secs(20);
/// What a request says that got no answer in that time.
const NO_ANSWER: &str = "the server didn't answer in time";
/// What an answer says that stopped for that time.
const WENT_SILENT: &str = "the connection went silent";
/// The slowest upload a request waits for, in bytes a second.
const SLOWEST_UPLOAD: u64 = 4 * 1024;

/// The next piece of `response`'s body, unless the connection went silent.
pub(crate) async fn next_piece(
    response: &mut reqwest::Response,
) -> Result<Option<impl std::ops::Deref<Target = [u8]> + use<>>, SyncError> {
    match tokio::time::timeout(SILENCE, response.chunk()).await {
        Ok(piece) => piece.map_err(network),
        Err(_) => Err(network(WENT_SILENT)),
    }
}

/// How many times one request waits out `rate_limited` before it reports it.
pub(crate) const RATE_RETRIES: u32 = 8;
/// The longest wait a request sits out. A longer one, such as the expiry of
/// a pending approval request, reaches the caller.
const LONGEST_RATE_WAIT: u64 = 60;

/// What came of one push.
#[derive(Debug)]
pub(crate) enum Pushed {
    /// The server took it.
    Taken(PushResponse),
    /// The device is over a rate limit for this long.
    Wait(std::time::Duration),
}

/// How long to wait before sending a request again that `error` refused,
/// when it says to wait out a rate limit (§26).
fn rate_wait(error: &ErrorBody) -> Option<std::time::Duration> {
    (error.code.as_str() == "rate_limited")
        .then_some(error.retry_after_seconds)
        .flatten()
        .filter(|seconds| *seconds <= LONGEST_RATE_WAIT)
        .map(std::time::Duration::from_secs)
}

impl SyncClient {
    /// Connects to the server at `base`, such as `https://sync.noura.app`,
    /// and refuses one that doesn't advertise protocol 2.
    pub async fn connect(base: &str, token: &str) -> Result<Self, SyncError> {
        let mut client = Self {
            http: reqwest::Client::new(),
            base: base.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
            generation: Arc::new(AtomicU64::new(0)),
        };
        let limits: LimitsResponse =
            Box::pin(client.call(reqwest::Method::GET, "/v2/limits", None)).await?;
        if limits.protocol != sync_protocol::PROTOCOL_VERSION {
            return Err(SyncError::ProtocolUnsupported(limits.protocol));
        }
        client
            .generation
            .store(limits.restore_generation, Ordering::Relaxed);
        Ok(client)
    }

    /// Leaves the connections this client keeps, which are gone when the
    /// device slept or changed networks. The next request opens its own.
    pub fn forget_connections(&mut self) {
        self.http = reqwest::Client::new();
    }

    /// The restore generation the server reported last.
    pub fn restore_generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    /// Asks for the server's restore generation, for a device that sends
    /// nothing else while a rollback holds it.
    pub async fn ask_generation(&mut self) -> Result<u64, SyncError> {
        let limits: LimitsResponse = self.call(reqwest::Method::GET, "/v2/limits", None).await?;
        self.generation
            .store(limits.restore_generation, Ordering::Relaxed);
        Ok(limits.restore_generation)
    }

    async fn call<T: Decode>(
        &mut self,
        method: reqwest::Method,
        path: &str,
        body: Option<Vec<u8>>,
    ) -> Result<T, SyncError> {
        let bytes = Box::pin(self.send(method, path, body)).await?;
        T::from_bytes(&bytes).map_err(network)
    }

    /// A call to a route whose success returns an empty body.
    async fn call_empty(
        &mut self,
        method: reqwest::Method,
        path: &str,
        body: Option<Vec<u8>>,
    ) -> Result<(), SyncError> {
        Box::pin(self.send(method, path, body)).await.map(|_| ())
    }

    async fn send(
        &mut self,
        method: reqwest::Method,
        path: &str,
        body: Option<Vec<u8>>,
    ) -> Result<Vec<u8>, SyncError> {
        Box::pin(self.send_and_wait(method, path, body, 0)).await
    }

    /// [`Self::send`] for a request the server may hold for `held` seconds.
    async fn send_and_wait(
        &mut self,
        method: reqwest::Method,
        path: &str,
        body: Option<Vec<u8>>,
        held: u32,
    ) -> Result<Vec<u8>, SyncError> {
        let sent = body.as_ref().map_or(0, Vec::len);
        let mut retries = 0;
        loop {
            let request = self.request(method.clone(), path, body.clone());
            match Box::pin(self.exchange(request, sent, held)).await? {
                Ok(bytes) => return Ok(bytes),
                Err((error, status)) => {
                    if retries < RATE_RETRIES
                        && let Some(wait) = rate_wait(&error)
                    {
                        retries += 1;
                        tokio::time::sleep(wait).await;
                        continue;
                    }
                    return Err(SyncError::Refused {
                        code: error.code.0,
                        status,
                        detail: error.detail.map(|d| d.0),
                    });
                }
            }
        }
    }

    /// A request of this session with `body`.
    fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Vec<u8>>,
    ) -> reqwest::RequestBuilder {
        let mut request = self.http.request(method, format!("{}{path}", self.base));
        if !self.token.is_empty() {
            request = request.bearer_auth(&self.token);
        }
        match body {
            Some(body) => request.header("content-type", MEDIA_TYPE).body(body),
            None => request,
        }
    }

    /// One request's bytes, or its §26 refusal with the HTTP status.
    async fn exchange(
        &mut self,
        request: reqwest::RequestBuilder,
        sent: usize,
        held: u32,
    ) -> Result<Result<Vec<u8>, (ErrorBody, u16)>, SyncError> {
        let mut response = Box::pin(self.answer(request, sent, held)).await?;
        let status = response.status();
        if let Some(generation) = response
            .headers()
            .get(RESTORE_GENERATION_HEADER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| sync_protocol::types::from_decimal(v).ok())
        {
            self.generation.store(generation, Ordering::Relaxed);
        }
        let bytes = Box::pin(self.body(&mut response)).await?;
        if !status.is_success() {
            let error = ErrorBody::from_bytes(&bytes).map_err(network)?;
            return Ok(Err((error, status.as_u16())));
        }
        Ok(Ok(bytes))
    }

    /// The answer to `request`, which sends `sent` bytes and which the
    /// server may hold for `held` seconds. When none comes, the next
    /// request opens a connection of its own.
    pub(crate) async fn answer(
        &mut self,
        request: reqwest::RequestBuilder,
        sent: usize,
        held: u32,
    ) -> Result<reqwest::Response, SyncError> {
        let upload = std::time::Duration::from_secs(sent as u64 / SLOWEST_UPLOAD);
        let limit = SILENCE + upload + std::time::Duration::from_secs(held.into());
        // Box the reqwest/hyper future onto the heap so callers don't carry
        // hyper's large connection state machine on small stacks (1 MiB on
        // Windows, 2 MiB on Linux).
        match Box::pin(tokio::time::timeout(limit, Box::pin(request.send()))).await {
            Ok(response) => response.map_err(network),
            Err(_) => {
                self.forget_connections();
                Err(network(NO_ANSWER))
            }
        }
    }

    /// The whole body of `response`.
    pub(crate) async fn body(
        &mut self,
        response: &mut reqwest::Response,
    ) -> Result<Vec<u8>, SyncError> {
        let mut bytes = Vec::new();
        loop {
            match Box::pin(next_piece(response)).await {
                Ok(Some(piece)) => bytes.extend_from_slice(&piece),
                Ok(None) => return Ok(bytes),
                Err(error) => {
                    self.forget_connections();
                    return Err(error);
                }
            }
        }
    }

    /// `POST /v2/workspaces`.
    pub async fn create_workspace(
        &mut self,
        records: Vec<RecordRef>,
    ) -> Result<PushResponse, SyncError> {
        let body = PushRequest {
            records: List(records),
        }
        .to_bytes();
        self.call(reqwest::Method::POST, "/v2/workspaces", Some(body))
            .await
    }

    /// `POST /v2/workspaces/{w}/ops`.
    pub async fn push(
        &mut self,
        workspace: Id,
        records: Vec<RecordRef>,
    ) -> Result<PushResponse, SyncError> {
        let body = PushRequest {
            records: List(records),
        }
        .to_bytes();
        let path = format!("/v2/workspaces/{}/ops", workspace.to_base64url());
        self.call(reqwest::Method::POST, &path, Some(body)).await
    }

    /// [`Self::push`] for records other people may no longer get by the time
    /// a rate limit ends: it says how long to wait instead of sending the
    /// same bytes again, so the caller looks first (§15).
    pub(crate) async fn push_once(
        &mut self,
        workspace: Id,
        records: Vec<RecordRef>,
    ) -> Result<Pushed, SyncError> {
        let body = PushRequest {
            records: List(records),
        }
        .to_bytes();
        let path = format!("/v2/workspaces/{}/ops", workspace.to_base64url());
        let sent = body.len();
        let request = self.request(reqwest::Method::POST, &path, Some(body));
        match Box::pin(self.exchange(request, sent, 0)).await? {
            Ok(bytes) => PushResponse::from_bytes(&bytes)
                .map(Pushed::Taken)
                .map_err(network),
            Err((error, status)) => match rate_wait(&error) {
                Some(wait) => Ok(Pushed::Wait(wait)),
                None => Err(SyncError::Refused {
                    code: error.code.0,
                    status,
                    detail: error.detail.map(|d| d.0),
                }),
            },
        }
    }

    /// `POST /v2/workspaces/{w}/pull`.
    pub async fn pull(
        &mut self,
        workspace: Id,
        cursors: Vec<PullCursor>,
        wait_seconds: u32,
    ) -> Result<PullResponse, SyncError> {
        let body = PullRequest {
            cursors: List(cursors),
            wait_seconds,
        }
        .to_bytes();
        let path = format!("/v2/workspaces/{}/pull", workspace.to_base64url());
        let bytes =
            Box::pin(self.send_and_wait(reqwest::Method::POST, &path, Some(body), wait_seconds))
                .await?;
        PullResponse::from_bytes(&bytes).map_err(network)
    }

    /// `GET /v2/workspaces/{w}/policy?after={revision}`.
    pub async fn policy(&mut self, workspace: Id, after: u64) -> Result<PolicyResponse, SyncError> {
        let path = format!(
            "/v2/workspaces/{}/policy?after={after}",
            workspace.to_base64url()
        );
        self.call(reqwest::Method::GET, &path, None).await
    }

    /// `GET /v2/workspaces/{w}/keys?after={key_seq}&recipient={device}`.
    pub async fn keys(
        &mut self,
        workspace: Id,
        after: u64,
        recipient: Id,
    ) -> Result<KeysResponse, SyncError> {
        let path = format!(
            "/v2/workspaces/{}/keys?after={after}&recipient={}",
            workspace.to_base64url(),
            recipient.to_base64url()
        );
        self.call(reqwest::Method::GET, &path, None).await
    }

    /// `POST /v2/accounts/chain`: appends links to the session's account
    /// chain, in order and all or none.
    pub async fn append_chain(
        &mut self,
        links: Vec<Signed<AccountLink>>,
    ) -> Result<ChainAppendResponse, SyncError> {
        let body = ChainAppendRequest {
            links: List(links.into_iter().map(Nested).collect()),
        }
        .to_bytes();
        self.call(reqwest::Method::POST, "/v2/accounts/chain", Some(body))
            .await
    }

    /// `POST /v2/accounts/chains`: links after each cursor of the chains the
    /// session may read.
    pub async fn read_chains(
        &mut self,
        cursors: Vec<ChainCursor>,
    ) -> Result<ChainsResponse, SyncError> {
        let body = ChainsRequest {
            cursors: List(cursors),
        }
        .to_bytes();
        self.call(reqwest::Method::POST, "/v2/accounts/chains", Some(body))
            .await
    }

    /// Every link of one chain, page by page: the account's current chain
    /// when `genesis` is absent. Returns the links and the chain's genesis.
    /// A read that met a new restore generation reports
    /// `sync_restore_generation`, because the device compares what it kept
    /// after a restore rather than judging a chain as forked (§14).
    pub async fn whole_chain(
        &mut self,
        account: Id,
        genesis: Option<Digest>,
    ) -> Result<(Vec<Signed<AccountLink>>, Digest), SyncError> {
        let seen = self.restore_generation();
        let mut links: Vec<Signed<AccountLink>> = Vec::new();
        let mut genesis = genesis;
        loop {
            let after = links.len() as u64;
            let response = self
                .read_chains(vec![ChainCursor {
                    account,
                    genesis,
                    after,
                }])
                .await?;
            let page = response
                .pages
                .0
                .into_iter()
                .next()
                .filter(|p| p.account == account && genesis.is_none_or(|g| g == p.genesis))
                .ok_or_else(|| SyncError::Network("the chain page names another chain".into()))?;
            genesis = Some(page.genesis);
            let more = !page.links.0.is_empty();
            links.extend(page.links.0.into_iter().map(|l| l.0));
            if self.restore_generation() > seen {
                return Err(SyncError::Check("sync_restore_generation"));
            }
            if links.len() as u64 >= page.head_seqno || !more {
                return Ok((links, page.genesis));
            }
        }
    }
}

/// Verifies the links the server served for `account`'s chain under
/// `genesis`, which the device doesn't keep yet: links of another chain
/// report `sync_account_unauthorized`, as a chain that breaks a rule does.
fn verify_served(
    account: Id,
    genesis: Digest,
    links: &[Signed<AccountLink>],
    listed_elsewhere: &BTreeSet<Id>,
) -> Result<AccountChain, SyncError> {
    let chain = AccountChain::verify(links, listed_elsewhere)
        .map_err(|e| SyncError::Check(e.client_code()))?;
    if chain.account() != account || chain.genesis() != genesis {
        return Err(SyncError::Check("sync_account_unauthorized"));
    }
    Ok(chain)
}

/// The policies of the account's workspaces that this device accepted, for
/// rebuilding kept heads that were rolled back (§15): each workspace whose
/// credential store mark keeps a policy head, its log read up to that head,
/// which must be the one the mark keeps, and verified against the account
/// chains it records. The mark, which a rolled-back folder can't touch,
/// anchors each log, as it does when the device opens the workspace (§8),
/// and nothing past it enters: the device judges later changes and heads
/// as it opens each workspace. A workspace whose log stops short of the
/// mark, holds another change there, or doesn't verify is left out, and
/// opening it reports why.
async fn marked_policies(
    client: &mut SyncClient,
    credentials: &DeviceCredentials,
    secrets: &dyn SyncCredentials,
) -> Result<Vec<PolicyChain>, SyncError> {
    let device = credentials.keys.device();
    let listed = client.workspaces().await?;
    let mut logs = Vec::new();
    for info in listed.workspaces.iter() {
        let Some(mark) = marks::Mark::read(secrets, &device, &info.workspace)? else {
            continue;
        };
        let Ok(revision) = usize::try_from(mark.policy_revision) else {
            continue;
        };
        if revision == 0 {
            continue;
        }
        let mut changes: Vec<Signed<PolicyChange>> = Vec::new();
        while changes.len() < revision {
            let response = client.policy(info.workspace, changes.len() as u64).await?;
            if response.changes.0.is_empty() {
                break;
            }
            changes.extend(response.changes.0.into_iter().map(|c| c.0));
        }
        changes.truncate(revision);
        if changes.len() == revision && changes[revision - 1].digest() == mark.policy_head {
            logs.push(changes);
        }
    }
    let recorded: BTreeSet<(Id, Digest)> = logs
        .iter()
        .flatten()
        .flat_map(|change| change.body.heads.iter())
        .map(|head| (head.account, head.genesis))
        .collect();
    let mut served: BTreeMap<Id, BTreeMap<Digest, Vec<Signed<AccountLink>>>> = BTreeMap::new();
    for (account, genesis) in recorded {
        match client.whole_chain(account, Some(genesis)).await {
            Ok((links, _)) => {
                served.entry(account).or_default().insert(genesis, links);
            }
            // A chain the session may no longer read is one no log verifies
            // with.
            Err(SyncError::Refused { status: 404, .. }) => {}
            Err(error) => return Err(error),
        }
    }
    let mut chains = AccountChains::new();
    for (account, of_account) in &served {
        for (genesis, links) in of_account {
            let listed: BTreeSet<Id> = of_account
                .iter()
                .filter(|(other, _)| *other != genesis)
                .filter_map(|(_, links)| AccountChain::verify(links, &BTreeSet::new()).ok())
                .flat_map(|chain| chain.listed_devices())
                .collect();
            if let Ok(chain) = verify_served(*account, *genesis, links, &listed) {
                chains.insert(chain);
            }
        }
    }
    Ok(logs
        .iter()
        .filter_map(|changes| PolicyChain::verify(changes, &chains).ok())
        .collect())
}

/// The epoch records a device accepted for a domain, their keys, and the
/// envelope of the latest epoch.
pub(crate) type LoadedKeys = (
    EpochChain,
    BTreeMap<u64, SecretKey>,
    Option<Signed<Envelope>>,
);

/// The chains a workspace's log records, as [`SyncService::recorded_chains`]
/// judged them.
struct RecordedChains {
    /// Every chain, the device's own included.
    chains: AccountChains,
    /// The chains under geneses the device didn't keep, which enter only
    /// through the verified policy.
    fresh: Vec<AccountChain>,
    /// The chains taken short of their kept heads, as (account, genesis).
    short: Vec<(Id, Digest)>,
}

/// A remote workspace this device created or verified, with its verified
/// policy, the workspace domain's current key and the domain's log state.
pub struct RemoteWorkspace {
    /// The workspace ID.
    pub workspace: Id,
    /// The workspace domain.
    pub domain: Id,
    policy: PolicyChain,
    epochs: EpochChain,
    key: SecretKey,
    keys: BTreeMap<u64, SecretKey>,
    /// The envelope of the latest epoch that this device accepted, kept
    /// still wrapped in its journal (§15).
    envelope: Option<Signed<Envelope>>,
    /// The latest checkpoint of the workspace domain this device accepted,
    /// as an approval offer anchors it, with its restore generation (§10).
    checkpoint: Option<(sync_protocol::records::CheckpointAnchor, u64)>,
    /// The current epoch and key of each restricted domain the device
    /// reads, so a change that brings a card in wraps for it there too
    /// (§8).
    restricted: BTreeMap<Id, (u64, SecretKey)>,
}

impl RemoteWorkspace {
    /// The current epoch's key.
    pub(crate) fn current_key(&self) -> SecretKey {
        self.key.clone()
    }

    /// Replaces the restricted domains' current epochs and keys.
    pub(crate) fn set_restricted(&mut self, keys: Vec<(Id, u64, SecretKey)>) {
        self.restricted = keys
            .into_iter()
            .map(|(domain, epoch, key)| (domain, (epoch, key)))
            .collect();
    }

    /// The accepted policy head's revision.
    pub fn policy_revision(&self) -> u64 {
        self.policy.head().0
    }

    /// The verified policy.
    pub fn policy(&self) -> &PolicyChain {
        &self.policy
    }

    /// The workspace domain's latest accepted epoch number.
    pub fn epoch(&self) -> u64 {
        self.epochs.latest().map_or(0, |e| e.record.body.epoch)
    }

    /// Whether the device holds the key of the workspace domain's epoch
    /// `epoch`.
    #[cfg(feature = "test-hooks")]
    pub fn holds_key(&self, epoch: u64) -> bool {
        self.keys.contains_key(&epoch)
    }

    /// A workspace whose policy and keys the device verified, before it
    /// pulls anything.
    pub(crate) fn from_parts(
        workspace: Id,
        domain: Id,
        policy: PolicyChain,
        epochs: EpochChain,
        keys: BTreeMap<u64, SecretKey>,
        envelope: Option<Signed<Envelope>>,
    ) -> Result<Self, SyncError> {
        let key = epochs
            .latest()
            .and_then(|latest| keys.get(&latest.record.body.epoch).cloned())
            .ok_or(SyncError::Check("sync_key_mismatch"))?;
        Ok(Self {
            workspace,
            domain,
            policy,
            epochs,
            key,
            keys,
            envelope,
            checkpoint: None,
            restricted: BTreeMap::new(),
        })
    }
}

/// The credential store the sync service keeps the journal key and the
/// own-account head in.
pub type Secrets = Arc<dyn SyncCredentials + Send + Sync>;

/// The sync service of one device.
pub struct SyncService {
    client: SyncClient,
    credentials: DeviceCredentials,
    heads: KeptHeads,
    secrets: Secrets,
    /// The digest of the one approval offer this device keeps outstanding
    /// (§10).
    outstanding: Option<Digest>,
    /// The recovery identity a recovery proved, until the recovered device
    /// is active in each workspace (§12).
    recovery: Option<DeviceKeys>,
    /// Whether a recovery appended `recover_device` and its `remove` links
    /// haven't committed yet, while the device trusts no workspace beyond
    /// the kit's and those step 3 verified (§12).
    recovery_removing: bool,
    /// True once the server answered `404` / `not_found` on a device-name route,
    /// so we stop retrying on older servers without raising an error banner.
    device_names_unsupported: bool,
}

impl SyncService {
    /// Connects to the server at `base` with `credentials`, judging account
    /// chains against `heads`, which keeps its own-account head and its key
    /// in `secrets`.
    pub async fn connect(
        base: &str,
        credentials: DeviceCredentials,
        heads: KeptHeads,
        secrets: Secrets,
    ) -> Result<Self, SyncError> {
        let client = SyncClient::connect(base, &credentials.session_token).await?;
        Ok(Self {
            client,
            credentials,
            heads,
            secrets,
            outstanding: None,
            recovery: None,
            recovery_removing: false,
            device_names_unsupported: false,
        })
    }

    /// Connects as [`SyncService::connect`] does, with the heads the device
    /// keeps in `dir`. Kept heads that were rolled back, whose file fails
    /// its keyed hash or whose own-account head lies below the one the
    /// credential store keeps (`sync_journal_rollback`), are rebuilt first
    /// from the logs of the workspaces this device trusted (§15), as
    /// [`marked_policies`] reads them. The rebuilt heads never fall below
    /// the credential store's own-account head, and its refusals stay, so
    /// a server that serves a chain cut back below either is still refused
    /// when the device judges the chain.
    pub async fn connect_keeping(
        base: &str,
        credentials: DeviceCredentials,
        dir: &std::path::Path,
        secrets: Secrets,
    ) -> Result<Self, SyncError> {
        let (account, device) = (credentials.account, credentials.keys.device());
        let heads = match KeptHeads::open(dir, account, device, &*secrets) {
            Err(SyncError::Check("sync_journal_rollback")) => {
                tracing::warn!("this computer's account heads were rolled back; rebuilding them");
                let mut client = SyncClient::connect(base, &credentials.session_token).await?;
                let policies = marked_policies(&mut client, &credentials, &*secrets).await?;
                KeptHeads::rebuild_from(dir, account, device, policies.iter(), &*secrets)?
            }
            opened => opened?,
        };
        Self::connect(base, credentials, heads, secrets).await
    }

    /// The device's credentials.
    pub fn credentials(&self) -> &DeviceCredentials {
        &self.credentials
    }

    /// The credential store the service keeps its secrets in.
    pub fn secrets(&self) -> Secrets {
        self.secrets.clone()
    }

    /// The heads the device keeps, to change.
    pub fn kept_heads_mut(&mut self) -> &mut KeptHeads {
        &mut self.heads
    }

    /// The heads the device keeps.
    pub fn kept_heads(&self) -> &KeptHeads {
        &self.heads
    }

    /// The HTTP client, for routes the service doesn't wrap yet.
    pub fn client(&mut self) -> &mut SyncClient {
        &mut self.client
    }

    /// Opens this device's local BLAKE3-authenticated device name cache.
    pub fn device_name_cache(&self) -> Option<device_names::DeviceNameCache> {
        let dir = self.heads.state_dir()?;
        Some(device_names::DeviceNameCache::open(
            dir,
            self.heads.mac_key(),
            self.client.restore_generation(),
        ))
    }

    /// Fetches and verifies encrypted device names for the account (§7).
    /// Returns `None` when an older server doesn't support device names yet.
    pub async fn fetch_device_names(
        &mut self,
        chain: &AccountChain,
        pending_cards: &BTreeMap<Id, Card>,
    ) -> Result<Option<device_names::VerifiedDeviceNames>, SyncError> {
        if self.device_names_unsupported {
            return Ok(None);
        }
        let response = match self.client.device_names(None).await {
            Ok(response) => response,
            Err(error) if device_names::is_unsupported_device_names(&error) => {
                self.device_names_unsupported = true;
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let mut cache = self.device_name_cache();
        let own_card = self.credentials.card();
        let verified = device_names::verify_device_names_response(
            &response,
            self.credentials.account,
            chain,
            pending_cards,
            &self.credentials.keys,
            &own_card,
            cache.as_mut(),
        );
        Ok(Some(verified))
    }

    /// Publishes or updates this device's encrypted name if needed (when the
    /// effective name changed, when the server holds no name for this device,
    /// when `force` is true, or when any active card on `chain` is missing from
    /// this device's `wrapped_for`). Returns the updated verified map if fetched
    /// or `Ok(())`.
    pub async fn sync_own_device_name(
        &mut self,
        chain: &AccountChain,
        effective_name: Option<&str>,
        server_entry: Option<&device_names::DecryptedDeviceName>,
        force: bool,
    ) -> Result<(), SyncError> {
        if self.device_names_unsupported {
            return Ok(());
        }
        let Some(clean_name) =
            effective_name.and_then(sync_protocol::records::sanitize_device_name)
        else {
            return Ok(());
        };
        let mut cache = self.device_name_cache();
        let head = chain.head_seqno();
        let active_cards: Vec<Card> = chain
            .active_at(head)
            .into_iter()
            .map(|s| s.card.clone())
            .collect();
        let missing_recipient = server_entry.is_some_and(|entry| {
            active_cards
                .iter()
                .any(|card| !entry.wrapped_for.contains(&card.device))
        });
        let cached_name = cache
            .as_ref()
            .and_then(|c| c.own_published_name().map(str::to_owned));
        let server_name = server_entry.map(|e| e.name.as_str());
        let needs_publish = force
            || server_entry.is_none()
            || server_name != Some(clean_name.as_str())
            || cached_name.as_deref() != Some(clean_name.as_str())
            || missing_recipient;
        if !needs_publish {
            return Ok(());
        }
        let current_rev = server_entry
            .map_or(0, |e| e.revision)
            .max(cache.as_ref().map_or(0, |c| c.own_published_revision()));
        let next_rev = current_rev.saturating_add(1).max(1);
        match device_names::publish_own_device_name(
            &mut self.client,
            &self.credentials.keys,
            self.credentials.account,
            &active_cards,
            &clean_name,
            next_rev,
        )
        .await?
        {
            device_names::PublishOutcome::Published { revision, .. } => {
                if let Some(cache) = cache.as_mut() {
                    cache.record_own_publish(self.credentials.keys.device(), revision, clean_name);
                }
            }
            device_names::PublishOutcome::Unsupported => {
                self.device_names_unsupported = true;
            }
        }
        Ok(())
    }

    /// Backfills missing device name envelopes for `only_recipients` (or every
    /// active card on `chain` when `None`). Ignores `404` on older servers.
    pub async fn backfill_device_names_for(
        &mut self,
        chain: &AccountChain,
        only_recipients: Option<&[Card]>,
    ) {
        if self.device_names_unsupported {
            return;
        }
        let pending = BTreeMap::new();
        let Ok(Some(verified)) = self.fetch_device_names(chain, &pending).await else {
            return;
        };
        if let Err(error) = device_names::backfill_missing_envelopes(
            &mut self.client,
            &self.credentials.keys,
            self.credentials.account,
            chain,
            &verified,
            only_recipients,
        )
        .await
        {
            tracing::debug!(?error, "device name envelope backfill skipped");
        }
    }

    /// Appends links this device signed to its account's chain, then takes
    /// the chain again from the server.
    pub async fn append_links(
        &mut self,
        links: Vec<Signed<AccountLink>>,
    ) -> Result<AccountChain, SyncError> {
        let digests: Vec<Digest> = links.iter().map(|l| l.digest()).collect();
        self.client.append_chain(links).await?;
        for digest in digests {
            self.heads.witness(digest, &*self.secrets)?;
        }
        self.own_chain().await
    }

    /// The device's own account chain from the server: the chain its
    /// reference head lies on, judged against the head the device keeps of
    /// it, or, before it keeps one, entered from that reference head. A
    /// refusal stops every workspace.
    pub async fn own_chain(&mut self) -> Result<AccountChain, SyncError> {
        if let Some(code) = self.heads.stopped([]) {
            return Err(SyncError::Check(code));
        }
        let account = self.credentials.account;
        let genesis = self.credentials.reference_head.genesis;
        let before = self.client.restore_generation();
        let (links, _) = self.client.whole_chain(account, Some(genesis)).await?;
        let mut served = BTreeMap::new();
        served.insert(genesis, links);
        let listed = self.listed_elsewhere(account, genesis, &served).await?;
        if self.client.restore_generation() > before {
            return Err(SyncError::Check("sync_restore_generation"));
        }
        let links = &served[&genesis];
        let secrets = self.secrets.clone();
        if self.heads.kept(&account, &genesis).is_some() {
            return self
                .heads
                .accept(account, genesis, links, &listed, &*secrets);
        }
        let chain = verify_served(account, genesis, links, &listed)?;
        self.heads.enter(
            &chain,
            Anchor::Own(&self.credentials.reference_head),
            &*secrets,
        )?;
        Ok(chain)
    }

    /// The accounts sharing a workspace with this device whose current
    /// chain isn't one it keeps, each with the chain's genesis digest, the
    /// new fingerprint: a reset no workspace of this device accepted yet
    /// (§7). It reads what every member device may read, so every role
    /// shows it, and it trusts nothing: no key goes to the new cards.
    pub async fn changed_chains(&mut self) -> Vec<(Id, Digest)> {
        let mut changed = Vec::new();
        for account in self.heads.other_accounts() {
            let cursor = ChainCursor {
                account,
                genesis: None,
                after: u64::MAX,
            };
            let Ok(response) = self.client.read_chains(vec![cursor]).await else {
                continue;
            };
            let Some(page) = response.pages.0.into_iter().next() else {
                continue;
            };
            let kept = self.heads.kept_of(&account);
            if page.account != account || kept.iter().any(|h| h.genesis == page.genesis) {
                continue;
            }
            // The new fingerprint is that of a chain that verifies.
            if let Ok((links, genesis)) = self.client.whole_chain(account, Some(page.genesis)).await
                && AccountChain::verify(&links, &BTreeSet::new()).is_ok()
            {
                changed.push((account, genesis));
            }
        }
        changed
    }

    /// Reads `account`'s chain under `genesis` after the realtime channel
    /// said it moved (§7, §23), and keeps its later head, which the
    /// device then records in the workspaces it shares with the account
    /// (§8). The device's own chain is judged as [`SyncService::own_chain`]
    /// judges it; a chain the device doesn't keep enters only through a
    /// verified policy, so the hint alone reads nothing.
    pub async fn follow_account(&mut self, account: Id, genesis: Digest) -> Result<(), SyncError> {
        if account == self.credentials.account {
            self.own_chain().await?;
            return Ok(());
        }
        if self.heads.kept(&account, &genesis).is_none() {
            return Ok(());
        }
        let before = self.client.restore_generation();
        let (links, _) = self.client.whole_chain(account, Some(genesis)).await?;
        let mut served = BTreeMap::new();
        served.insert(genesis, links);
        let listed = self.listed_elsewhere(account, genesis, &served).await?;
        if self.client.restore_generation() > before {
            return Err(SyncError::Check("sync_restore_generation"));
        }
        let secrets = self.secrets.clone();
        self.heads
            .accept(account, genesis, &served[&genesis], &listed, &*secrets)?;
        Ok(())
    }

    /// The device IDs that the chains of `account` other than `genesis`
    /// list, among those the device keeps and those in `served`, by
    /// genesis: no link may list one of them again (§7).
    async fn listed_elsewhere(
        &mut self,
        account: Id,
        genesis: Digest,
        served: &BTreeMap<Digest, Vec<Signed<AccountLink>>>,
    ) -> Result<BTreeSet<Id>, SyncError> {
        let mut others: BTreeSet<Digest> = self
            .heads
            .kept_of(&account)
            .iter()
            .map(|h| h.genesis)
            .collect();
        others.extend(served.keys().copied());
        others.remove(&genesis);
        let mut listed = BTreeSet::new();
        for other in others {
            let links = match served.get(&other) {
                Some(links) => links.clone(),
                None => match self.client.whole_chain(account, Some(other)).await {
                    Ok((links, _)) => links,
                    // A chain the session may no longer read, such as one
                    // of an account it shares no workspace with anymore.
                    Err(SyncError::Refused { status: 404, .. }) => continue,
                    Err(error) => return Err(error),
                },
            };
            // A chain that fails its own checks gets refused where the
            // device judges it; the devices it lists still count here.
            if let Ok(chain) = AccountChain::verify(&links, &BTreeSet::new()) {
                listed.extend(chain.listed_devices());
            }
        }
        Ok(listed)
    }

    /// Verifies the chains a workspace's policy records, other than the
    /// device's own: each chain under a kept genesis must extend the kept
    /// head, and the others enter only when the verified policy names them
    /// where a new chain may enter (§7). Another account's chain that the
    /// server serves only up to a head the log records, below the kept
    /// head, is taken short; the returned list names those chains, which
    /// [`SyncService::check_short`] judges once the policy verifies.
    async fn recorded_chains(
        &mut self,
        own: &AccountChain,
        changes: &[Signed<PolicyChange>],
    ) -> Result<RecordedChains, SyncError> {
        let mut chains = AccountChains::new();
        chains.insert(own.clone());
        let mut reach: BTreeMap<(Id, Digest), u64> = BTreeMap::new();
        for head in changes.iter().flat_map(|c| c.body.heads.iter()) {
            let highest = reach.entry((head.account, head.genesis)).or_default();
            *highest = (*highest).max(head.seqno);
        }
        let recorded: BTreeSet<(Id, Digest)> = reach
            .keys()
            .copied()
            .filter(|(account, genesis)| !(*account == own.account() && *genesis == own.genesis()))
            .collect();
        let mut served: BTreeMap<Id, BTreeMap<Digest, Vec<Signed<AccountLink>>>> = BTreeMap::new();
        for (account, genesis) in &recorded {
            let (links, _) = self.client.whole_chain(*account, Some(*genesis)).await?;
            served.entry(*account).or_default().insert(*genesis, links);
        }
        let mut fresh = Vec::new();
        let mut short = Vec::new();
        let secrets = self.secrets.clone();
        for (account, genesis) in recorded {
            let of_account = &served[&account];
            let listed = self.listed_elsewhere(account, genesis, of_account).await?;
            let links = &of_account[&genesis];
            let chain = match self.heads.kept(&account, &genesis) {
                Some(kept) if account != own.account() && (links.len() as u64) < kept.seqno => {
                    let chain = self.heads.accept_short(
                        account,
                        genesis,
                        links,
                        &listed,
                        reach[&(account, genesis)],
                        &*secrets,
                    )?;
                    short.push((account, genesis));
                    chain
                }
                Some(_) => self
                    .heads
                    .accept(account, genesis, links, &listed, &*secrets)?,
                None => {
                    let chain = verify_served(account, genesis, links, &listed)?;
                    fresh.push(chain.clone());
                    chain
                }
            };
            chains.insert(chain);
        }
        Ok(RecordedChains {
            chains,
            fresh,
            short,
        })
    }

    /// Judges the chains [`SyncService::recorded_chains`] took short
    /// against the workspace's verified `policy` (§7): the server serves in
    /// full, to the workspace's devices, the chain the policy names for a
    /// current member, so such a chain served short was cut back below the
    /// kept head, `sync_account_forked`. A policy that moved on while the
    /// device read the chains may have removed that member, so the device
    /// then asks again before it refuses.
    async fn check_short(
        &mut self,
        policy: &PolicyChain,
        short: &[(Id, Digest)],
    ) -> Result<(), SyncError> {
        let snapshot = policy.head_snapshot();
        if !snapshot.is_device(&self.credentials.keys.device()) {
            return Ok(());
        }
        let Some((account, _)) = short.iter().find(|(account, genesis)| {
            !self.heads.excused(account)
                && snapshot
                    .members
                    .get(account)
                    .is_some_and(|member| member.head.genesis == *genesis)
        }) else {
            return Ok(());
        };
        let (revision, _) = policy.head();
        let now = self.client.policy(policy.workspace(), revision).await?;
        if self.workspace_uncompared(policy.workspace()) {
            return Err(SyncError::Check("sync_restore_generation"));
        }
        if now.head_revision > revision {
            return Err(SyncError::Network(
                "the workspace's policy changed while it opened; open it again".into(),
            ));
        }
        let secrets = self.secrets.clone();
        Err(self.heads.refuse_short(*account, &*secrets))
    }

    /// Keeps the heads a verified policy brings in, checks the heads it
    /// records under kept geneses, notes the chain it names for each member,
    /// and refuses a workspace that a refused chain stops.
    fn take_policy(
        &mut self,
        policy: &PolicyChain,
        chains: &AccountChains,
        fresh: Vec<AccountChain>,
    ) -> Result<(), SyncError> {
        let secrets = self.secrets.clone();
        for chain in &fresh {
            self.heads
                .enter(chain, Anchor::Workspace(policy), &*secrets)?;
        }
        let revision = policy.head().0;
        for head in policy.recorded_heads(revision) {
            if let Some(chain) = chains.get(&head.account, &head.genesis) {
                self.heads.check_recorded(chain, head, &*secrets)?;
            }
        }
        // The chains the workspace names for its members now; a workspace
        // the device's account left names none it keeps watch on.
        let snapshot = policy.head_snapshot();
        if snapshot.members.contains_key(&self.credentials.account) {
            self.heads.name_members(
                policy.workspace(),
                snapshot
                    .members
                    .iter()
                    .map(|(account, member)| (*account, member.head.genesis)),
            )?;
        } else {
            self.heads.forget_workspace(policy.workspace())?;
        }
        self.check_stops(policy)
    }

    fn check_stops(&self, policy: &PolicyChain) -> Result<(), SyncError> {
        let members = policy.head_snapshot().members.keys().copied();
        match self.heads.stopped_in(&policy.workspace(), members) {
            Some(code) => Err(SyncError::Check(code)),
            None => Ok(()),
        }
    }

    /// Whether `workspace` writes and judges nothing on this device for
    /// now, as the mark its sync keeps in the credential store says: a
    /// restore stopped it, or it has yet to compare the server's generation
    /// (§14). A workspace with no folder here has nothing to compare. A
    /// credential store that fails counts as a hold.
    pub fn workspace_held(&self, workspace: Id) -> bool {
        let device = self.credentials.keys.device();
        match marks::Mark::read(&*self.secrets, &device, &workspace) {
            Ok(mark) => mark.is_some_and(|m| m.holds(self.client.restore_generation())),
            Err(error) => {
                tracing::warn!(kind = ?error.code(), "the stored sync mark can't be read");
                true
            }
        }
    }

    /// Whether `workspace` has a stored mark that has not yet compared the
    /// server's current restore generation (§14).
    fn workspace_uncompared(&self, workspace: Id) -> bool {
        let device = self.credentials.keys.device();
        let generation = self.client.restore_generation();
        match marks::Mark::read(&*self.secrets, &device, &workspace) {
            Ok(Some(mark)) => mark.compared_generation < generation,
            Ok(None) => false,
            Err(error) => {
                tracing::warn!(kind = ?error.code(), "the stored sync mark can't be read");
                true
            }
        }
    }

    /// Creates a remote workspace named `name`: its genesis records the
    /// account chain's head and makes the account its owner, with the
    /// workspace domain's first epoch, an envelope for every active card of
    /// the account at that head, and the encrypted profile.
    pub async fn create_workspace(&mut self, name: &str) -> Result<RemoteWorkspace, SyncError> {
        let chain = self.own_chain().await?;
        let keys = &self.credentials.keys;
        let workspace = random(Id::random())?;
        let domain = random(Id::random())?;
        let genesis = Signed::sign(
            PolicyChange {
                workspace,
                revision: 1,
                previous: Digest::ZERO,
                signer: keys.device(),
                heads: Sorted::new(vec![chain.head()])
                    .map_err(|e| SyncError::Invalid(e.name().to_owned()))?,
                kind: PolicyKind::Genesis {
                    workspace_domain: domain,
                },
            },
            keys.signing(),
        );
        let mut chains = AccountChains::new();
        chains.insert(chain.clone());
        let policy = PolicyChain::from_genesis(&genesis, &chains)
            .map_err(|e| SyncError::Check(e.client_code()))?;
        let readers = policy.head_snapshot().readers(&domain);
        let key = random(SecretKey::random())?;
        let epoch = Signed::sign(
            build_epoch(
                &EpochParams {
                    workspace,
                    domain,
                    epoch: 1,
                    previous: Digest::ZERO,
                    policy_revision: 1,
                    policy_head: genesis.digest(),
                    rotating_device: keys.device(),
                    recipients: readers.clone(),
                },
                &key,
                None,
                Nonce::ZERO,
            ),
            keys.signing(),
        );
        let mut records = vec![
            RecordRef::Policy(genesis.clone()),
            RecordRef::EpochBundle(EpochBundle {
                epoch: Nested(epoch.clone()),
                recipients: Sorted::new(readers.iter().copied().collect())
                    .map_err(|e| SyncError::Invalid(e.name().to_owned()))?,
            }),
        ];
        let mut own_envelope = None;
        for device in &readers {
            let card = &policy.head_snapshot().devices[device].card;
            let envelope = wrap(
                &EnvelopeHeader {
                    workspace,
                    domain,
                    epoch: 1,
                    wrapping_device: keys.device(),
                },
                &key,
                card,
                keys,
            )
            .map_err(|e| SyncError::Invalid(e.to_string()))?;
            if *device == keys.device() {
                own_envelope = Some(envelope.clone());
            }
            records.push(RecordRef::Envelope(envelope));
        }
        let mut profile = Profile {
            workspace,
            profile_revision: 1,
            epoch: 1,
            policy_revision: 1,
            policy_head: genesis.digest(),
            signer: keys.device(),
            nonce: Nonce::ZERO,
            ciphertext: Bytes(Vec::new()),
        };
        profile.seal_payload(
            &ProfilePayload {
                name: Text::new(name).map_err(|e| SyncError::Invalid(e.name().to_owned()))?,
            },
            &key,
            &epoch.digest(),
            random(random_nonce())?,
        );
        let profile = Signed::sign(profile, keys.signing());
        records.push(RecordRef::Profile(profile.clone()));
        self.client.create_workspace(records).await?;
        self.heads
            .name(workspace, chain.account(), chain.genesis())?;
        self.heads.first_trusted(workspace, 1, &*self.secrets)?;

        let mut epochs = EpochChain::new(workspace, domain);
        epochs
            .accept(&epoch, &key, &policy)
            .map_err(|e| SyncError::Check(e.client_code()))?;
        Ok(RemoteWorkspace {
            workspace,
            domain,
            policy,
            epochs,
            keys: BTreeMap::from([(1, key.clone())]),
            key,
            envelope: own_envelope,
            checkpoint: None,
            restricted: BTreeMap::new(),
        })
    }

    /// The latest checkpoint of `domain` that a sync of `workspace` on
    /// this device accepted, as the credential store's mark keeps it, with
    /// its restore generation.
    fn marked_checkpoint(
        &self,
        workspace: Id,
        domain: Id,
    ) -> Result<Option<(sync_protocol::records::CheckpointAnchor, u64)>, SyncError> {
        let mark = marks::Mark::read(&*self.secrets, &self.credentials.keys.device(), &workspace)?;
        Ok(mark
            .and_then(|mark| mark.domains.get(&domain).cloned())
            .filter(|d| d.checkpoint_seq > 0)
            .map(|d| {
                (
                    sync_protocol::records::CheckpointAnchor {
                        domain,
                        covered_seq: d.checkpoint_seq,
                        checkpoint: d.checkpoint,
                    },
                    d.checkpoint_generation,
                )
            }))
    }

    /// The anchor an approval offer or a recovery kit gives `remote`'s
    /// workspace domain (§10, §12): the latest checkpoint this device
    /// accepted there, read again from the mark, since the workspace's sync
    /// may have accepted a later one since `remote` opened. Before the
    /// first, a `covered_seq` of 0 and 32 zero bytes in the current
    /// generation.
    pub(crate) fn checkpoint_anchor(
        &self,
        remote: &RemoteWorkspace,
    ) -> Result<(sync_protocol::records::CheckpointAnchor, u64), SyncError> {
        let marked = self.marked_checkpoint(remote.workspace, remote.domain)?;
        let newest = [marked, remote.checkpoint.clone()]
            .into_iter()
            .flatten()
            .max_by_key(|(anchor, generation)| (*generation, anchor.covered_seq));
        Ok(newest.unwrap_or((
            sync_protocol::records::CheckpointAnchor {
                domain: remote.domain,
                covered_seq: 0,
                checkpoint: Digest::ZERO,
            },
            self.client.restore_generation(),
        )))
    }

    /// Opens a remote workspace from the server: fetches its policy chain
    /// and every account chain the policy records, judges each chain the
    /// device keeps a head of against that head, or, when the policy no
    /// longer names it for a current member, against the links it kept up
    /// to the head the log records (§7), verifies the policy, which must
    /// match an anchor the device keeps for it or record this account's
    /// head in a change that a device of the account, active at the head
    /// the device keeps, signed (§8), then fetches the workspace domain's
    /// current epoch record and this device's envelope from `keys/current`,
    /// checks the key, and derives the earlier epochs' keys through
    /// lineage (§9).
    pub async fn open_workspace(&mut self, workspace: Id) -> Result<RemoteWorkspace, SyncError> {
        self.open_workspace_with(workspace, true).await
    }

    /// [`SyncService::open_workspace`] for a new device, which takes the
    /// current epoch record from `keys/current` and fetches older ones
    /// through `epochs/{epoch}` only once something it reads names one
    /// ([`SyncService::older_epochs`], §18 step 1).
    pub async fn open_workspace_current(
        &mut self,
        workspace: Id,
    ) -> Result<RemoteWorkspace, SyncError> {
        self.open_workspace_with(workspace, false).await
    }

    async fn open_workspace_with(
        &mut self,
        workspace: Id,
        lineage: bool,
    ) -> Result<RemoteWorkspace, SyncError> {
        let policy = self.verified_policy(workspace).await?;
        let domain = policy.head_snapshot().workspace_domain;
        let recipient = self.credentials.keys.clone();
        // Opening, the device holds no epoch of the domain yet (§9).
        let (epochs, keys, envelope) = self
            .load_keys_with(workspace, domain, &policy, &recipient, false, None, lineage)
            .await?;
        let key = epochs
            .latest()
            .and_then(|latest| keys.get(&latest.record.body.epoch).cloned())
            .ok_or(SyncError::Check("sync_key_mismatch"))?;
        let checkpoint = self.marked_checkpoint(workspace, domain)?;
        let mut remote = RemoteWorkspace {
            workspace,
            domain,
            policy,
            epochs,
            key,
            keys,
            envelope,
            checkpoint,
            restricted: BTreeMap::new(),
        };
        if lineage {
            self.load_restricted(&mut remote, &recipient).await?;
        }
        Ok(remote)
    }

    /// Loads the current key of each restricted domain `recipient` reads,
    /// so a change signed in `remote` wraps for new cards there too (§8).
    /// A domain whose envelope hasn't arrived stays out; a change that needs
    /// it then waits.
    pub(crate) async fn load_restricted(
        &mut self,
        remote: &mut RemoteWorkspace,
        recipient: &DeviceKeys,
    ) -> Result<(), SyncError> {
        let device = recipient.device();
        let snapshot = remote.policy.head_snapshot().clone();
        for (domain, entry) in &snapshot.domains {
            if !entry.restricted || !snapshot.can_read(&device, domain) {
                continue;
            }
            self.load_restricted_key(remote, *domain, recipient).await?;
        }
        Ok(())
    }

    /// Loads the current key of the restricted `domain`. One whose envelope
    /// hasn't arrived changes nothing.
    pub(crate) async fn load_restricted_key(
        &mut self,
        remote: &mut RemoteWorkspace,
        domain: Id,
        recipient: &DeviceKeys,
    ) -> Result<(), SyncError> {
        let loaded = self
            .load_keys(remote.workspace, domain, &remote.policy, recipient, true)
            .await;
        let (epochs, keys, _) = match loaded {
            Ok(loaded) => loaded,
            Err(SyncError::KeyMissing) => return Ok(()),
            Err(error) => return Err(error),
        };
        if let Some(epoch) = epochs.latest().map(|e| e.record.body.epoch)
            && let Some(key) = keys.get(&epoch)
        {
            remote.restricted.insert(domain, (epoch, key.clone()));
        }
        Ok(())
    }

    /// Fetches and verifies a workspace's whole policy chain, as
    /// [`SyncService::open_workspace`] describes, and keeps the heads it
    /// brings in.
    pub(crate) async fn verified_policy(
        &mut self,
        workspace: Id,
    ) -> Result<PolicyChain, SyncError> {
        let before = self.client.restore_generation();
        let own = self.own_chain().await?;
        let changes = self.policy_changes(workspace).await?;
        if self.client.restore_generation() > before && self.workspace_held(workspace) {
            return Err(SyncError::Check("sync_restore_generation"));
        }
        let RecordedChains {
            chains,
            fresh,
            short,
        } = self.recorded_chains(&own, &changes).await?;
        if self.client.restore_generation() > before && self.workspace_held(workspace) {
            return Err(SyncError::Check("sync_restore_generation"));
        }
        let policy = PolicyChain::verify(&changes, &chains)
            .map_err(|e| SyncError::Check(e.client_code()))?;
        if policy.workspace() != workspace {
            return Err(SyncError::Check("sync_workspace_unverified"));
        }
        // The revision after which the device alerts you to the changes
        // other devices of your account signed: an anchor's head, the
        // genesis it signed itself, or, trusted through another device's
        // change, the whole log (§7).
        let trusted_after = match self.heads.anchor(&workspace) {
            Some((revision, head)) => {
                let change = policy
                    .change(revision)
                    .ok_or(SyncError::Check("sync_policy_rollback"))?;
                if change.digest() != head {
                    return Err(SyncError::Check("sync_policy_forked"));
                }
                revision
            }
            None => {
                let stage = match (&self.recovery, self.recovery_removing) {
                    (None, _) => RecoveryStage::Done,
                    (Some(_), false) => RecoveryStage::Review,
                    (Some(_), true) => RecoveryStage::Removing,
                };
                if policy
                    .recovery_anchor(&own, &self.credentials.reference_head, stage)
                    .is_none()
                {
                    // The policy head in the credential store's mark anchors
                    // a workspace the device trusted before, also once the
                    // sibling whose change it trusted is gone (§8, §15): the
                    // hash chain fixes the prefix up to it.
                    let mark = marks::Mark::read(
                        &*self.secrets,
                        &self.credentials.keys.device(),
                        &workspace,
                    )?;
                    let anchored = mark.is_some_and(|mark| {
                        mark.policy_revision > 0
                            && policy.change(mark.policy_revision).map(|c| c.digest())
                                == Some(mark.policy_head)
                    });
                    if !anchored {
                        return Err(SyncError::Check("sync_workspace_unverified"));
                    }
                }
                let created = policy
                    .change(1)
                    .is_some_and(|genesis| genesis.body.signer == self.credentials.keys.device());
                u64::from(created)
            }
        };
        self.check_short(&policy, &short).await?;
        self.take_policy(&policy, &chains, fresh)?;
        self.heads
            .first_trusted(workspace, trusted_after, &*self.secrets)?;
        Ok(policy)
    }

    /// Every policy change of a workspace, page by page; a server that
    /// stops short of its own head reports `sync_policy_rollback`.
    pub(crate) async fn policy_changes(
        &mut self,
        workspace: Id,
    ) -> Result<Vec<Signed<PolicyChange>>, SyncError> {
        let mut changes: Vec<Signed<PolicyChange>> = Vec::new();
        loop {
            let response = self.client.policy(workspace, changes.len() as u64).await?;
            let more = !response.changes.0.is_empty();
            changes.extend(response.changes.0.into_iter().map(|c| c.0));
            if changes.len() as u64 >= response.head_revision {
                if changes.len() as u64 != response.head_revision {
                    return Err(SyncError::Check("sync_policy_rollback"));
                }
                return Ok(changes);
            }
            if !more {
                return Err(SyncError::Check("sync_policy_rollback"));
            }
        }
    }

    /// The epoch records and keys of `domain` that `recipient` holds: the
    /// current epoch record and the first of its envelopes from
    /// `keys/current` that passes, checked under its wrapping device's
    /// card, and every earlier key derived through lineage and checked
    /// against its own record's `key_check`, each record accepted in order
    /// against `policy` (§9).
    ///
    /// When every envelope fails, `accepted_earlier` tells what comes next
    /// (§9, Re-wrapping): a device that accepted no earlier epoch of the
    /// domain asks for a re-wrap at once and reports `sync_key_mismatch`
    /// until a key holder answers. One that did reports `sync_key_mismatch`
    /// too, and [`SyncService::refresh_keys_at`] then signs a replacement.
    pub(crate) async fn load_keys(
        &mut self,
        workspace: Id,
        domain: Id,
        policy: &PolicyChain,
        recipient: &DeviceKeys,
        accepted_earlier: bool,
    ) -> Result<LoadedKeys, SyncError> {
        self.load_keys_at(workspace, domain, policy, recipient, accepted_earlier, None)
            .await
    }

    /// [`SyncService::load_keys`], with the revision of the latest policy
    /// entry before the current epoch's entry, once a pulled page carried
    /// it: an envelope whose wrapper could read the domain there passes
    /// even when it can't at the accepted head (§9, Envelopes). A missing
    /// envelope, or one that waits for that entry, is no failure:
    /// [`SyncError::KeyMissing`].
    pub(crate) async fn load_keys_at(
        &mut self,
        workspace: Id,
        domain: Id,
        policy: &PolicyChain,
        recipient: &DeviceKeys,
        accepted_earlier: bool,
        entry_revision: Option<u64>,
    ) -> Result<LoadedKeys, SyncError> {
        self.load_keys_with(
            workspace,
            domain,
            policy,
            recipient,
            accepted_earlier,
            entry_revision,
            true,
        )
        .await
    }

    /// [`SyncService::load_keys_at`]; with `lineage` false, the current
    /// epoch record and its key alone, as a new device takes them before
    /// anything names an older epoch (§18, step 1).
    #[allow(clippy::too_many_arguments)]
    async fn load_keys_with(
        &mut self,
        workspace: Id,
        domain: Id,
        policy: &PolicyChain,
        recipient: &DeviceKeys,
        accepted_earlier: bool,
        entry_revision: Option<u64>,
        lineage: bool,
    ) -> Result<LoadedKeys, SyncError> {
        let card = recipient.card(self.credentials.account);
        let current = self
            .client
            .current_keys(workspace, recipient.device())
            .await?;
        let mut record = None;
        let mut envelopes = Vec::new();
        for entry in current.entries.0 {
            match entry.record {
                KeyRecord::Epoch(epoch) if epoch.body.domain == domain => record = Some(epoch),
                KeyRecord::Envelope(env)
                    if env.body.domain == domain && env.body.recipient == recipient.device() =>
                {
                    envelopes.push(env)
                }
                _ => {}
            }
        }
        let record = record.ok_or(SyncError::KeyMissing)?;
        let envelopes: Vec<Signed<Envelope>> = envelopes
            .into_iter()
            .filter(|e| e.body.epoch == record.body.epoch)
            .collect();
        if envelopes.is_empty() {
            return Err(SyncError::KeyMissing);
        }
        // The first envelope that passes, in key order (§9). One whose
        // wrapper waits for the epoch's entry isn't a failure yet.
        let mut waiting = false;
        let accepted = envelopes.iter().find_map(|envelope| {
            let key = unwrap(&envelope.body, recipient, &card).ok()?;
            let verdict = check_envelope(
                envelope,
                &record.body,
                &key,
                &card,
                policy,
                policy.head().0,
                entry_revision,
            )
            .ok()?;
            waiting |= verdict == EnvelopeVerdict::Wait;
            (verdict == EnvelopeVerdict::Accept).then(|| (key, envelope.clone()))
        });
        let Some((key, envelope)) = accepted else {
            if waiting {
                return Err(SyncError::KeyMissing);
            }
            if after_failed_envelopes(accepted_earlier) == FailedEnvelopes::Rewrap {
                self.client
                    .rewrap(workspace, domain, record.body.epoch)
                    .await?;
            }
            return Err(SyncError::Check("sync_key_mismatch"));
        };
        if !lineage {
            let mut epochs = EpochChain::new(workspace, domain);
            epochs
                .start_at(&record, &key, policy)
                .map_err(|e| SyncError::Check(e.client_code()))?;
            let keys = BTreeMap::from([(record.body.epoch, key)]);
            return Ok((epochs, keys, Some(envelope)));
        }
        let lineage: Vec<Signed<Epoch>> = self
            .client
            .epochs(workspace, domain, record.body.epoch)
            .await?
            .epochs
            .0
            .into_iter()
            .map(|e| e.0)
            .collect();
        if lineage.first() != Some(&record)
            || lineage
                .last()
                .is_none_or(|first| !first.body.previous.is_zero())
        {
            return Err(SyncError::Check("sync_key_mismatch"));
        }
        let derived =
            walk_lineage(&lineage, &key).map_err(|e| SyncError::Check(e.client_code()))?;
        let mut epochs = EpochChain::new(workspace, domain);
        let mut keys = BTreeMap::new();
        for (record, key) in lineage.iter().rev().zip(derived.iter().rev()) {
            epochs
                .accept(record, key, policy)
                .map_err(|e| SyncError::Check(e.client_code()))?;
            keys.insert(record.body.epoch, key.clone());
        }
        Ok((epochs, keys, Some(envelope)))
    }

    /// Walks the workspace domain's epoch records back from the oldest
    /// that `remote` holds until it holds `epoch`, a replacement ended it,
    /// or the chain starts (§18, step 1): `epochs/{epoch}` returns the
    /// oldest held record and as many earlier ones as fit one response,
    /// whose keys come from the held key through lineage. Each record is
    /// accepted against the policy and against the one after it.
    pub async fn older_epochs(
        &mut self,
        remote: &mut RemoteWorkspace,
        epoch: u64,
    ) -> Result<(), SyncError> {
        loop {
            if remote.epochs.get(epoch).is_some() || remote.epochs.ended_at(epoch).is_some() {
                return Ok(());
            }
            let oldest = remote
                .epochs
                .oldest()
                .ok_or(SyncError::Check("sync_key_mismatch"))?
                .record
                .clone();
            if oldest.body.epoch < epoch || oldest.body.previous.is_zero() {
                return Err(SyncError::Check("sync_key_mismatch"));
            }
            let key = remote
                .keys
                .get(&oldest.body.epoch)
                .cloned()
                .ok_or(SyncError::Check("sync_key_mismatch"))?;
            let lineage: Vec<Signed<Epoch>> = self
                .client
                .epochs(remote.workspace, remote.domain, oldest.body.epoch)
                .await?
                .epochs
                .0
                .into_iter()
                .map(|e| e.0)
                .collect();
            if lineage.first() != Some(&oldest) || lineage.len() < 2 {
                return Err(SyncError::Check("sync_key_mismatch"));
            }
            let derived =
                walk_lineage(&lineage, &key).map_err(|e| SyncError::Check(e.client_code()))?;
            for (record, key) in lineage.iter().zip(derived.iter()).skip(1) {
                remote
                    .epochs
                    .accept_older(record, key, &remote.policy)
                    .map_err(|e| SyncError::Check(e.client_code()))?;
                remote.keys.insert(record.body.epoch, key.clone());
            }
        }
    }
}

/// Checks a pull page against the client's cursor, then its shape (§15). A
/// head below the cursor means the server went back (§14): it answers such
/// a cursor with `complete_through` at the cursor, above its head, so the
/// shape check alone would only call the page malformed.
fn check_page(page: &Page, cursor: u64) -> Result<(), SyncError> {
    if page.status == PageStatus::Ok && page.head < cursor {
        return Err(SyncError::Check("sync_server_rollback"));
    }
    // A status 2 page whose cursor isn't below its floor claims a
    // compaction that didn't happen (§15, §30).
    if page.status == PageStatus::Compacted && cursor >= page.retention_floor {
        return Err(SyncError::Check("sync_manifest_rollback"));
    }
    page.check_shape()
        .map_err(|_| SyncError::Network("the pull page breaks §15".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(after: u64, complete_through: u64, head: u64) -> Page {
        Page {
            domain: Id([1; 16]),
            status: PageStatus::Ok,
            after,
            complete_through,
            head,
            retention_floor: 0,
            checkpoint_seq: 0,
            restore_generation: 1,
            policy_revision: 1,
            checkpoint_due: 0,
            entries: Default::default(),
        }
    }

    /// A server put back by file copy answers a cursor above its head with
    /// `complete_through` at the cursor, so the client checks the head
    /// against its cursor before the page's shape.
    #[test]
    fn a_head_below_the_cursor_is_a_server_rollback() {
        assert!(matches!(
            check_page(&page(5, 5, 3), 5),
            Err(SyncError::Check("sync_server_rollback"))
        ));
        check_page(&page(3, 5, 5), 3).expect("a page that moves the cursor");
        check_page(&page(5, 5, 5), 5).expect("a page at the head");
        assert!(matches!(
            check_page(&page(3, 6, 5), 3),
            Err(SyncError::Network(_))
        ));
    }
}
