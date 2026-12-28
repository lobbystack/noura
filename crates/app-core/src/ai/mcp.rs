//! Cloudflare Code Mode MCP client built on `rmcp 3.10.0`.
//!
//! Server definitions live device-locally at `<app_data>/ai/mcp-servers.json`,
//! and the tools you accepted with each server in `ai/mcp-tools.json`. Only
//! Settings writes them: no plugin, model tool, workspace file or synced
//! record reaches [`McpManager::save_config`] and its siblings.
//! API keys, bearer headers, and OAuth tokens live strictly in the OS keychain
//! (`mcp-secret/<server>/<key>`) and are wrapped in [`Zeroizing`] after lookup.
//!
//! The plugins' own tools stand beside the servers as one built-in source,
//! `plugins` (see `ai/plugin_tools.rs`).
//!
//! Zero upfront tool schemas are injected into model prompts:
//! - On desktop runs with `bash`, each command with at least one allowed MCP
//!   server or plugin tool gets an ephemeral loopback bridge
//!   (`NOURA_MCP_URL`) and `orb-runtime`'s `noura-mcp` script, staged in a
//!   folder of its own in `$NOURA_SCRATCH`.
//! - When `bash` is unavailable (mobile or `code: false` Orbs), the run gets
//!   only `mcp_search` and `mcp_call`.

mod connect;
mod known;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod programs;
pub(crate) mod saving;
pub(crate) mod setup;
mod signin;

use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use connect::{Connection, Secrets};

use local_core::CredentialStore;
use parking_lot::Mutex;
use plugin_host::AiToolDefinition;
use rmcp::model::{CallToolRequestParams, Tool};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use workspace_format::{
    orb::{Orb, valid_env_var},
    valid_plugin_id,
};
use zeroize::Zeroizing;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
use super::caller::{Caller, CommandCalls};
use super::{
    plugin_tools,
    run::lease::{FRESH_LOOK, MaySend},
};
use crate::PluginTool;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
use std::{
    net::SocketAddr,
    sync::atomic::{AtomicBool, Ordering},
};

/// Device-local server registry relative to `app_data`.
pub(crate) const SERVERS_FILE: &str = "ai/mcp-servers.json";
/// Virtual host routed through `EgressProxy` to the per-command MCP bridge.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) const BRIDGE_HOST: &str = "noura-mcp.local";
/// Name of the non-bash Code Mode search/describe tool.
pub(crate) const SEARCH_TOOL: &str = "mcp_search";
/// Name of the non-bash Code Mode invoke tool.
pub(crate) const CALL_TOOL: &str = "mcp_call";
/// Default per-connect and per-call timeout in milliseconds.
const DEFAULT_TIMEOUT_MS: u64 = 30_000;
/// Maximum HTTP request body accepted by the ephemeral loopback bridge.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
const MAX_BRIDGE_BODY: usize = 2 * 1024 * 1024;
/// Maximum serialized response bytes returned by one MCP call.
const MAX_RESULT_BYTES: usize = 256 * 1024;

fn default_timeout_ms() -> u64 {
    DEFAULT_TIMEOUT_MS
}

/// Transport definition for one MCP server (no plaintext secret values).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", tag = "transport")]
pub enum McpTransport {
    /// Local child process launched over stdio (desktop only).
    Stdio {
        command: String,
        #[serde(default)]
        args: Vec<String>,
        /// Environment variable names resolved from the OS keychain into the
        /// host-side MCP server subprocess only.
        #[serde(default)]
        env_keys: Vec<String>,
    },
    /// Remote Streamable HTTP server (desktop and mobile).
    StreamableHttp {
        url: String,
        /// HTTP header names resolved from the OS keychain.
        #[serde(default)]
        header_keys: Vec<String>,
        /// The keychain's name for the tokens of a sign-in in the browser.
        #[serde(default)]
        oauth: Option<String>,
    },
}

impl McpTransport {
    /// Whether the server runs on this computer: a program Noura starts,
    /// or one behind a loopback address.
    pub(crate) fn is_on_this_computer(&self) -> bool {
        let McpTransport::StreamableHttp { url, .. } = self else {
            return true;
        };
        setup::checked_url(url).is_some_and(|url| match url.host() {
            Some(url::Host::Domain(name)) => {
                let name = name.trim_end_matches('.');
                name == "localhost" || name.ends_with(".localhost")
            }
            Some(url::Host::Ipv4(address)) => address.is_loopback() || address.is_unspecified(),
            Some(url::Host::Ipv6(address)) => {
                let address = address.to_canonical();
                address.is_loopback() || address.is_unspecified()
            }
            None => false,
        })
    }
}

/// Declarative config for one MCP server stored in `ai/mcp-servers.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpServerConfig {
    /// Server ID matching `orb.connectors` (`[a-z0-9-]`).
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(flatten)]
    pub transport: McpTransport,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
    /// Optional `*` / `?` globs of allowed tool names (empty = all allowed).
    #[serde(default)]
    pub allow_tools: Vec<String>,
    /// Optional `*` / `?` globs of denied tool names (deny wins over allow).
    #[serde(default)]
    pub deny_tools: Vec<String>,
}

impl McpServerConfig {
    /// Validate config fields without storing or logging secret values.
    pub fn validate(&self) -> Result<(), String> {
        if !valid_plugin_id(&self.id) {
            return Err(
                "Use lowercase letters, digits, and hyphens for the MCP server ID.".to_owned(),
            );
        }
        if self.id == plugin_tools::SOURCE {
            return Err("Noura uses this ID for the plugins' tools. Choose another.".to_owned());
        }
        if self.timeout_ms == 0 || self.timeout_ms > 300_000 {
            return Err("Set timeout_ms between 1 and 300000.".to_owned());
        }
        match &self.transport {
            McpTransport::Stdio {
                command, env_keys, ..
            } => {
                if command.trim().is_empty() {
                    return Err("Provide a command for the stdio MCP server.".to_owned());
                }
                for key in env_keys {
                    if !valid_env_var(key) {
                        return Err(format!("The env key `{key}` isn't allowed."));
                    }
                }
            }
            McpTransport::StreamableHttp {
                url,
                header_keys,
                oauth,
            } => {
                let parsed = setup::checked_url(url)
                    .ok_or_else(|| "Enter a valid URL for the MCP server.".to_owned())?;
                match parsed.scheme() {
                    "https" => {}
                    "http" if is_loopback_host(parsed.host_str()) => {}
                    _ => {
                        return Err(
                            "Remote MCP servers must use https:// (http:// is allowed only on loopback)."
                                .to_owned(),
                        );
                    }
                }
                for key in header_keys {
                    if !valid_header_key(key) {
                        return Err(format!("The header key `{key}` isn't allowed."));
                    }
                }
                if let Some(oauth_key) = oauth
                    && (oauth_key.trim().is_empty() || oauth_key.contains('/'))
                {
                    return Err("Provide a valid keychain key name for oauth.".to_owned());
                }
            }
        }
        Ok(())
    }

    /// Whether `tool_name` is permitted by `allow_tools` and `deny_tools`.
    pub fn allows_tool(&self, tool_name: &str) -> bool {
        if self
            .deny_tools
            .iter()
            .any(|pattern| matches_wildcard(pattern, tool_name))
        {
            return false;
        }
        self.allow_tools.is_empty()
            || self
                .allow_tools
                .iter()
                .any(|pattern| matches_wildcard(pattern, tool_name))
    }

    /// Keychain key names referenced by this server config.
    pub fn secret_keys(&self) -> Vec<String> {
        let mut keys = self.key_names();
        if let McpTransport::StreamableHttp {
            oauth: Some(oauth), ..
        } = &self.transport
        {
            keys.push(oauth.clone());
        }
        keys
    }

    /// The keys you typed, by name: all but the tokens of a sign-in.
    pub(crate) fn key_names(&self) -> Vec<String> {
        let mut keys = setup::holes_of(&self.transport);
        match &self.transport {
            McpTransport::Stdio { env_keys, .. } => keys.extend(env_keys.iter().cloned()),
            McpTransport::StreamableHttp { header_keys, .. } => {
                keys.extend(header_keys.iter().cloned());
            }
        }
        keys.sort();
        keys.dedup();
        keys
    }

    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    fn transport_kind(&self) -> &'static str {
        match &self.transport {
            McpTransport::Stdio { .. } => "stdio",
            McpTransport::StreamableHttp { .. } => "streamable_http",
        }
    }

    fn display_name(&self) -> &str {
        self.name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.id)
    }

    fn timeout(&self) -> Duration {
        Duration::from_millis(self.timeout_ms)
    }
}

/// Compact representation of an MCP tool returned by Code Mode search.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpToolSummary {
    pub server: String,
    pub name: String,
    pub signature: String,
    pub description: String,
    /// How many words of the search it holds.
    #[serde(skip)]
    pub(super) found: usize,
}

fn secret_ref(server_id: &str, key: &str) -> String {
    format!("mcp-secret/{server_id}/{key}")
}

fn is_loopback_host(host: Option<&str>) -> bool {
    matches!(host, Some("127.0.0.1" | "localhost" | "[::1]" | "::1"))
}

fn valid_header_key(key: &str) -> bool {
    let trimmed = key.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "host" | "content-length" | "transfer-encoding" | "connection" | "keep-alive" | "upgrade"
    ) || lower.starts_with("proxy-")
    {
        return false;
    }
    reqwest::header::HeaderName::from_bytes(trimmed.as_bytes()).is_ok()
}

/// Match `*` (any sequence) and `?` (any char) against `text`.
fn matches_wildcard(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if let Some((star_pi, star_ti)) = star {
            let next_ti = star_ti + 1;
            star = Some((star_pi, next_ti));
            pi = star_pi + 1;
            ti = next_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Build a compact typed signature like `create_issue(repo: string, title?: string)`.
fn compact_signature(name: &str, schema: &serde_json::Map<String, Value>) -> String {
    let Some(props) = schema.get("properties").and_then(Value::as_object) else {
        return format!("{name}()");
    };
    let required: BTreeSet<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let mut entries: Vec<(&String, &Value)> = props.iter().collect();
    entries.sort_by_key(|(name, _)| *name);
    let mut params = Vec::with_capacity(entries.len().min(12));
    for (param, spec) in entries.iter().take(12) {
        let ty = match spec.get("type") {
            Some(Value::String(kind)) => kind.as_str(),
            Some(Value::Array(kinds)) => kinds
                .iter()
                .filter_map(Value::as_str)
                .next()
                .unwrap_or("any"),
            _ => "any",
        };
        let opt = if required.contains(param.as_str()) {
            ""
        } else {
            "?"
        };
        params.push(format!("{param}{opt}: {ty}"));
    }
    if props.len() > 12 {
        params.push("...".to_owned());
    }
    format!("{name}({})", params.join(", "))
}

/// [`compact_signature`], from a schema as text.
pub(super) fn signature_of(name: &str, schema: &str) -> String {
    let schema: Value = serde_json::from_str(schema).unwrap_or_default();
    compact_signature(name, schema.as_object().unwrap_or(&serde_json::Map::new()))
}

/// How many words of `query` are in one of `texts`.
pub(super) fn found_words(query: &str, texts: &[&str]) -> usize {
    let texts: Vec<String> = texts.iter().map(|text| text.to_ascii_lowercase()).collect();
    query
        .to_ascii_lowercase()
        .split_whitespace()
        .filter(|word| texts.iter().any(|text| text.contains(word)))
        .count()
}

/// The tools of `found` a search for `query` lists: those that hold every
/// word or, when none does, those that hold some, the most first. A model
/// asks in its own words, which a tool's few seldom all hold.
fn best(query: &str, mut found: Vec<McpToolSummary>) -> Vec<McpToolSummary> {
    let words = query.split_whitespace().count();
    if found.iter().any(|tool| tool.found == words) {
        found.retain(|tool| tool.found == words);
    } else {
        found.retain(|tool| tool.found > 0);
        found.sort_by_key(|tool| std::cmp::Reverse(tool.found));
    }
    found
}

/// Whether `tool` is one of the two non-bash Code Mode MCP tools.
pub(crate) fn is_mcp_tool(tool: &str) -> bool {
    matches!(tool, SEARCH_TOOL | CALL_TOOL)
}

/// Two compact Code Mode tools offered only when `bash` is unavailable and the
/// run may use at least one MCP server or plugin tool.
pub(crate) fn definitions() -> Vec<AiToolDefinition> {
    vec![
        AiToolDefinition {
            name: SEARCH_TOOL.to_owned(),
            description:
                "Search the tools of plugins and allowed MCP servers by query, or pass server and \
                          describe to read one tool's full schema."
                    .to_owned(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "server": { "type": "string" },
                    "describe": { "type": "string" }
                },
                "additionalProperties": false
            })
            .to_string(),
        },
        AiToolDefinition {
            name: CALL_TOOL.to_owned(),
            description:
                "Call one tool of a plugin or an allowed MCP server. Use mcp_search first to \
                          find the server, tool name, and arguments."
                    .to_owned(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "server": { "type": "string", "minLength": 1 },
                    "tool": { "type": "string", "minLength": 1 },
                    "arguments": { "type": "object" }
                },
                "required": ["server", "tool"],
                "additionalProperties": false
            })
            .to_string(),
        },
    ]
}

/// Why Noura can't use a server now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpProblem {
    /// No program by that name is on this computer.
    NoProgram,
    /// The program ended or answered something else.
    NotStarted,
    /// The server wants a key and has none.
    NeedsKey,
    /// The server refused the key it got.
    KeyRefused,
    /// The server wants you to sign in, for the first time or again.
    NeedsSignIn,
    /// The server offers no sign-in that Noura can use.
    NoSignIn,
    /// The browser didn't come back signed in.
    SignInFailed,
    /// Nothing answers at the address.
    Unreachable,
    Timeout,
    /// The server reports trouble of its own.
    Busy,
    /// The server sends its callers to another address.
    Moved,
    /// Something answers, but not an MCP server.
    NotMcp,
    /// The address is for a way to connect that Noura doesn't have.
    OldAddress,
}

impl McpProblem {
    /// What went wrong and what to do, in one or two short sentences.
    pub fn message(self) -> &'static str {
        match self {
            Self::NoProgram => "Noura can't find this program. Install it, or type its full path.",
            Self::NotStarted => {
                "The program didn't answer as an MCP server. Check the command and its keys."
            }
            Self::NeedsKey => "This server needs a key. Add it and try again.",
            Self::KeyRefused => "The server didn't accept the key. Check it and try again.",
            Self::NeedsSignIn => "Sign in to use this server.",
            Self::NoSignIn => "Noura can't sign in to this server. Add a key instead.",
            Self::SignInFailed => "The sign-in didn't finish. Try again.",
            Self::Unreachable => {
                "Noura couldn't reach the server. Check the address and your connection."
            }
            Self::Timeout => "The server took too long to answer. Try again.",
            Self::Busy => "The server is down or busy. Try again in a few minutes.",
            Self::Moved => "The server moved to another address. Get the new one and type it here.",
            Self::NotMcp => "No MCP server answers at this address. Check it and try again.",
            Self::OldAddress => {
                "Noura can't use addresses that end in /sse. Try the one that ends in /mcp."
            }
        }
    }

    fn call_error(self, server: &str) -> (u16, String) {
        let code = if self == Self::Timeout { 504 } else { 502 };
        let why = match self {
            Self::NoProgram => "its program isn't on this computer",
            Self::NotStarted => "its program didn't answer",
            Self::NeedsKey => "it needs a key, which the person adds in Settings",
            Self::KeyRefused => "it refused its key, which the person changes in Settings",
            Self::NeedsSignIn | Self::NoSignIn | Self::SignInFailed => {
                "the person has to sign in to it in Settings"
            }
            Self::Unreachable => "nothing answers at its address",
            Self::Timeout => "it timed out",
            Self::Busy => "it's down or busy",
            Self::Moved => "it moved to another address",
            Self::NotMcp | Self::OldAddress => "its address isn't an MCP server",
        };
        (
            code,
            format!("Couldn't connect to MCP server `{server}`: {why}."),
        )
    }
}

/// `problem`, or that you can sign in when it's about a key you didn't give
/// and the server says where.
async fn offer_sign_in(
    config: &McpServerConfig,
    secrets: &Secrets,
    problem: McpProblem,
) -> McpProblem {
    let McpTransport::StreamableHttp {
        url, header_keys, ..
    } = &config.transport
    else {
        return problem;
    };
    let keyless = matches!(problem, McpProblem::NeedsKey | McpProblem::KeyRefused)
        && !header_keys
            .iter()
            .any(|name| name.eq_ignore_ascii_case(setup::AUTHORIZATION));
    if keyless && signin::offered(&setup::filled_url(url, secrets)).await {
        McpProblem::NeedsSignIn
    } else {
        problem
    }
}

/// How a server stands, as its row in Settings shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpState {
    Off,
    /// Noura connects to it now.
    Checking,
    Working,
    Problem(McpProblem),
}

/// One tool of a server, as Settings lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerTool {
    pub name: String,
    pub description: String,
    pub on: bool,
}

/// A tool as the approval gate knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolFacts {
    pub(crate) server_name: String,
    pub(crate) definition: String,
    pub(crate) read_only: bool,
    pub(crate) accepted: bool,
    pub(crate) schema: String,
}

/// Device-local registry and lazy-connecting pool of `rmcp` client sessions.
pub(crate) struct McpManager {
    path: PathBuf,
    credentials: Arc<dyn CredentialStore>,
    configs: Mutex<Vec<McpServerConfig>>,
    known: known::Known,
    states: Mutex<HashMap<String, McpState>>,
    sessions: Mutex<HashMap<String, (McpServerConfig, Arc<Connection>)>>,
    /// One lock per server, held while Noura connects to it, so two calls
    /// at once start one server.
    connecting: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// The connections that are closing, which a quit waits for.
    closing: Mutex<Vec<tokio::task::JoinHandle<()>>>,
    /// Every connection that opened and isn't gone, closing ones included.
    opened: Mutex<Vec<std::sync::Weak<Connection>>>,
    /// Held to read while a server starts, so a quit can wait for that.
    starting: tokio::sync::RwLock<()>,
    /// Set once, as Noura quits: no server starts from then on.
    quitting: tokio::sync::watch::Sender<bool>,
    runtime: tokio::runtime::Handle,
}

impl McpManager {
    pub(crate) fn open(
        app_data: &Path,
        credentials: Arc<dyn CredentialStore>,
        runtime: tokio::runtime::Handle,
    ) -> Self {
        let path = app_data.join(SERVERS_FILE);
        let configs = load_configs(&path);
        Self {
            path,
            credentials,
            configs: Mutex::new(configs),
            known: known::Known::open(app_data),
            states: Mutex::default(),
            sessions: Mutex::default(),
            connecting: Mutex::default(),
            closing: Mutex::default(),
            opened: Mutex::default(),
            starting: tokio::sync::RwLock::default(),
            quitting: tokio::sync::watch::Sender::new(false),
            runtime,
        }
    }

    fn run_blocking<F>(&self, future: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        let runtime = self.runtime.clone();
        if tokio::runtime::Handle::try_current().is_ok() {
            let _ = std::thread::spawn(move || runtime.block_on(future)).join();
        } else {
            runtime.block_on(future);
        }
    }

    /// Close the connection to `id`, if there is one, without waiting.
    fn drop_session(&self, id: &str) {
        let Some((_, connection)) = self.sessions.lock().remove(id) else {
            return;
        };
        let task = self.runtime.spawn(async move { connection.close().await });
        let mut closing = self.closing.lock();
        closing.retain(|task| !task.is_finished());
        closing.push(task);
    }

    pub(crate) fn configs(&self) -> Vec<McpServerConfig> {
        self.configs.lock().clone()
    }

    pub(crate) fn save_config(&self, config: McpServerConfig) -> Result<(), String> {
        config.validate()?;
        let id = config.id.clone();
        let mut configs = self.configs.lock();
        let mut updated = configs.clone();
        let mut moved = false;
        if let Some(slot) = updated.iter_mut().find(|existing| existing.id == id) {
            moved = slot.transport != config.transport;
            *slot = config;
        } else {
            updated.push(config);
        }
        updated.sort_by(|a, b| a.id.cmp(&b.id));
        write_json_file(&self.path, &updated)?;
        *configs = updated;
        drop(configs);
        if moved {
            self.known.forget(&id);
        }
        // The next call connects as the server is now, or not at all once
        // it's off.
        self.states.lock().remove(&id);
        self.drop_session(&id);
        Ok(())
    }

    pub(crate) fn remove_config(&self, id: &str) -> Result<(), String> {
        let mut configs = self.configs.lock();
        let mut updated = configs.clone();
        let pos = updated
            .iter()
            .position(|existing| existing.id == id)
            .ok_or_else(|| "MCP server not found.".to_owned())?;
        let removed = updated.remove(pos);
        write_json_file(&self.path, &updated)?;
        *configs = updated;
        drop(configs);
        self.known.removed(id, &removed.transport);
        for key in removed.secret_keys() {
            if self
                .credentials
                .delete(&secret_ref(&removed.id, &key))
                .is_err()
            {
                tracing::warn!("a removed MCP server's key stayed in the keychain");
            }
        }
        self.states.lock().remove(id);
        self.drop_session(id);
        Ok(())
    }

    /// The dialog for a server you edit.
    pub(crate) fn draft(&self, id: &str) -> Option<setup::McpDraft> {
        let config = self.config_by_id(id)?;
        let saved = self.secrets_configured(id).ok()?;
        Some(setup::McpDraft::of(&config, &saved))
    }

    /// The server and keys `draft` makes, or what to change in it.
    pub(crate) fn build(&self, draft: &setup::McpDraft) -> Result<setup::Built, String> {
        let before = draft.id.as_deref().and_then(|id| self.config_by_id(id));
        if draft.id.is_some() && before.is_none() {
            return Err("This server isn't in Noura anymore. Close this and add it again.".into());
        }
        let mut built = draft.build(before.as_ref(), |_| false)?;
        if before.is_none() {
            let transport = built.config.transport.clone();
            built = draft.build(None, |id| {
                id == plugin_tools::SOURCE
                    || self.config_by_id(id).is_some()
                    || self.known.was_another(id, &transport)
            })?;
        }
        Ok(built)
    }

    /// Connect to a server as you typed it, before Noura keeps anything of
    /// it. A key you left as it is comes from the keychain.
    pub(crate) async fn try_out(&self, built: &mut setup::Built) -> Result<Vec<Tool>, McpProblem> {
        self.unless_quitting(self.try_server(built)).await
    }

    async fn try_server(&self, built: &mut setup::Built) -> Result<Vec<Tool>, McpProblem> {
        let mut secrets = Secrets::new();
        let fresh = built
            .secrets
            .iter()
            .position(|(name, _)| name == signin::SIGN_IN);
        let tokens = match fresh {
            Some(at) => signin::Tokens::in_memory(Some(built.secrets[at].1.clone())),
            None => self.tokens(&built.config.id),
        };
        for key in built.config.key_names() {
            let typed = built.secrets.iter().find(|(name, _)| *name == key);
            let value = match typed {
                Some((_, value)) => Some(value.clone()),
                None => self.secret(&built.config.id, &key),
            };
            secrets.insert(key, value.ok_or(McpProblem::NeedsKey)?);
        }
        let opened = connect::open(&built.config, &secrets, tokens.clone()).await;
        // A refresh during the test replaced the tokens.
        if let (Some(at), Some(value)) = (fresh, tokens.value()) {
            built.secrets[at].1 = value;
        }
        let connection = match opened {
            Ok(connection) => connection,
            Err(problem) => return Err(offer_sign_in(&built.config, &secrets, problem).await),
        };
        let tools = connection.tools.clone();
        connection.close().await;
        Ok(tools)
    }

    /// Sign in to the server of `built` in the browser, which then goes by
    /// the tokens in place of a key.
    pub(crate) async fn sign_in(
        &self,
        built: &mut setup::Built,
        lang: crate::i18n::Lang,
        open: impl FnOnce(&str) -> bool,
    ) -> Result<(), McpProblem> {
        let McpTransport::StreamableHttp {
            url,
            header_keys,
            oauth,
        } = &mut built.config.transport
        else {
            return Err(McpProblem::NoSignIn);
        };
        let secrets: Secrets = built.secrets.iter().cloned().collect();
        let value = signin::sign_in(&setup::filled_url(url, &secrets), lang, open).await?;
        let usual = |name: &str| name.eq_ignore_ascii_case(setup::AUTHORIZATION);
        header_keys.retain(|name| !usual(name));
        *oauth = Some(signin::SIGN_IN.to_owned());
        built
            .secrets
            .retain(|(name, _)| !usual(name) && name != signin::SIGN_IN);
        built.secrets.push((signin::SIGN_IN.to_owned(), value));
        Ok(())
    }

    fn tokens(&self, id: &str) -> signin::Tokens {
        let entry = secret_ref(id, signin::SIGN_IN);
        signin::Tokens::in_keychain(self.credentials.clone(), entry)
    }

    /// Keep a server that you typed, its keys first. `tools` are those it
    /// offered when it was tried, or none when you add it untried.
    pub(crate) fn keep(
        &self,
        built: setup::Built,
        tried: Option<Vec<Tool>>,
    ) -> Result<String, String> {
        let id = built.config.id.clone();
        let before = self.config_by_id(&id);
        for (key, value) in &built.secrets {
            self.credentials
                .set(&secret_ref(&id, key), value)
                .map_err(|_| {
                    "Noura couldn't save the key in your keychain. Try again.".to_owned()
                })?;
        }
        let keys = built.config.secret_keys();
        self.save_config(built.config)?;
        for key in before.iter().flat_map(McpServerConfig::secret_keys) {
            if !keys.contains(&key) {
                let _ = self.credentials.delete(&secret_ref(&id, &key));
            }
        }
        if let Some(tools) = tried {
            self.known.seen(&id, &tools);
            self.states.lock().insert(id.clone(), McpState::Working);
        }
        Ok(id)
    }

    /// Turn a server on or off. Off, it stops now.
    pub(crate) fn turn(&self, id: &str, on: bool) -> Result<(), String> {
        let mut config = self
            .config_by_id(id)
            .ok_or_else(|| "MCP server not found.".to_owned())?;
        config.disabled = !on;
        self.save_config(config)
    }

    /// Turn one tool of a server on or off.
    pub(crate) fn turn_tool(&self, id: &str, tool: &str, on: bool) -> Result<(), String> {
        let mut config = self
            .config_by_id(id)
            .ok_or_else(|| "MCP server not found.".to_owned())?;
        if on {
            // A pattern you wrote in the file may turn off other tools
            // too, which stay off by name.
            let others: Vec<String> = self
                .known
                .tools(id)
                .into_iter()
                .map(|known| known.name)
                .filter(|name| name != tool && !config.allows_tool(name))
                .collect();
            config
                .deny_tools
                .retain(|pattern| !matches_wildcard(pattern, tool));
            config.deny_tools.extend(others);
            if !config.allows_tool(tool) {
                config.allow_tools.push(tool.to_owned());
            }
        } else {
            config.deny_tools.push(tool.to_owned());
        }
        config.deny_tools.sort();
        config.deny_tools.dedup();
        config.validate()?;
        // The connection stays: each call checks the list again.
        let mut configs = self.configs.lock();
        let mut updated = configs.clone();
        if let Some(slot) = updated.iter_mut().find(|existing| existing.id == id) {
            *slot = config.clone();
        }
        write_json_file(&self.path, &updated)?;
        *configs = updated;
        drop(configs);
        if let Some((known, _)) = self.sessions.lock().get_mut(id) {
            *known = config;
        }
        Ok(())
    }

    /// The tools `id` offered when Noura last connected to it.
    pub(crate) fn server_tools(&self, id: &str) -> Vec<McpServerTool> {
        let Some(config) = self.config_by_id(id) else {
            return Vec::new();
        };
        self.known
            .tools(id)
            .into_iter()
            .map(|tool| McpServerTool {
                on: config.allows_tool(&tool.name),
                name: tool.name,
                description: tool.description,
            })
            .collect()
    }

    /// How the server `id` stands, or none until Noura tried it.
    pub(crate) fn state(&self, id: &str) -> Option<McpState> {
        if self.config_by_id(id)?.disabled {
            return Some(McpState::Off);
        }
        self.states.lock().get(id).copied()
    }

    /// The servers that are on and that Noura hasn't tried since it
    /// started, and `again`, which now count as being tried.
    pub(crate) fn untried(&self, again: Option<&str>) -> Vec<String> {
        let configs = self.configs();
        let mut states = self.states.lock();
        configs
            .into_iter()
            .filter(|config| !config.disabled)
            .filter(|config| match states.get(&config.id) {
                None => true,
                Some(McpState::Checking) => false,
                Some(_) => again == Some(config.id.as_str()),
            })
            .map(|config| config.id)
            .collect::<Vec<_>>()
            .into_iter()
            .inspect(|id| {
                states.insert(id.clone(), McpState::Checking);
            })
            .collect()
    }

    /// Connect to `id` to see whether it works. A local server that no run
    /// uses stops again.
    pub(crate) async fn check(&self, id: &str) {
        let Some(config) = self.config_by_id(id).filter(|config| !config.disabled) else {
            return;
        };
        let used = self.sessions.lock().contains_key(id);
        if self.session(&config).await.is_ok()
            && !used
            && matches!(config.transport, McpTransport::Stdio { .. })
        {
            self.drop_session(id);
        }
    }

    fn secret(&self, server_id: &str, key: &str) -> Option<Zeroizing<String>> {
        self.credentials
            .get_optional(&secret_ref(server_id, key))
            .ok()
            .flatten()
            .map(Zeroizing::new)
    }

    pub(crate) fn set_secret(&self, server_id: &str, key: &str, value: &str) -> Result<(), String> {
        let cfg = self
            .config_by_id(server_id)
            .ok_or_else(|| "Add this MCP server before saving a secret.".to_owned())?;
        if !cfg.secret_keys().iter().any(|known| known == key) {
            return Err("Add this key name to the server config first.".to_owned());
        }
        self.credentials
            .set(&secret_ref(server_id, key), value)
            .map_err(|_| "Couldn't save the MCP secret in the keychain.".to_owned())?;
        // The next call connects with the new key.
        self.states.lock().remove(server_id);
        self.drop_session(server_id);
        Ok(())
    }

    pub(crate) fn delete_secret(&self, server_id: &str, key: &str) -> Result<(), String> {
        self.credentials
            .delete(&secret_ref(server_id, key))
            .map_err(|_| "Couldn't remove the MCP secret from the keychain.".to_owned())?;
        self.states.lock().remove(server_id);
        self.drop_session(server_id);
        Ok(())
    }

    pub(crate) fn secrets_configured(
        &self,
        server_id: &str,
    ) -> Result<Vec<(String, bool)>, String> {
        let cfg = self
            .config_by_id(server_id)
            .ok_or_else(|| "MCP server not found.".to_owned())?;
        Ok(cfg
            .secret_keys()
            .into_iter()
            .map(|key| {
                let present = self.secret(server_id, &key).is_some();
                (key, present)
            })
            .collect())
    }

    pub(crate) fn config_by_id(&self, id: &str) -> Option<McpServerConfig> {
        self.configs.lock().iter().find(|c| c.id == id).cloned()
    }

    /// Enabled servers accessible to `orb` (or all enabled servers for plain Chat).
    pub(crate) fn allowed_servers(&self, orb: Option<&Orb>) -> Vec<McpServerConfig> {
        self.configs
            .lock()
            .iter()
            .filter(|cfg| !cfg.disabled)
            .filter(|cfg| {
                #[cfg(any(target_os = "ios", target_os = "android"))]
                if matches!(cfg.transport, McpTransport::Stdio { .. }) {
                    return false;
                }
                // An Orb names each server it may use. No entry stands for
                // all of them, or a server you add later would reach it.
                orb.is_none_or(|orb| orb.connectors.contains(&cfg.id))
            })
            .cloned()
            .collect()
    }

    pub(crate) fn allowed_ids(&self, orb: Option<&Orb>) -> Vec<String> {
        self.allowed_servers(orb)
            .into_iter()
            .map(|cfg| cfg.id)
            .collect()
    }

    /// Close every connection, and wait until each local server ended.
    pub(crate) fn shutdown(&self) {
        let ids: Vec<String> = self.sessions.lock().keys().cloned().collect();
        for id in ids {
            self.drop_session(&id);
        }
        let closing = std::mem::take(&mut *self.closing.lock());
        if closing.is_empty() {
            return;
        }
        self.run_blocking(async move {
            for task in closing {
                let _ = task.await;
            }
        });
    }

    /// Close every connection as Noura quits, those that open now included,
    /// and open none from then on.
    pub(crate) fn quit(&self) {
        self.quitting.send_replace(true);
        drop(self.runtime.block_on(self.starting.write()));
        self.shutdown();
    }

    /// Kill every local server that still runs.
    pub(crate) fn kill(&self) {
        for connection in self.opened.lock().iter().filter_map(|open| open.upgrade()) {
            connection.kill();
        }
    }

    /// Run `starting`, which starts a server. A quit drops it, and with it
    /// what it started.
    async fn unless_quitting<T>(
        &self,
        starting: impl Future<Output = Result<T, McpProblem>>,
    ) -> Result<T, McpProblem> {
        let _starting = self.starting.read().await;
        let mut quitting = self.quitting.subscribe();
        tokio::select! {
            biased;
            _ = quitting.wait_for(|quitting| *quitting) => Err(McpProblem::Unreachable),
            started = starting => started,
        }
    }

    /// The connection to `cfg`, opened when there is none.
    async fn session(&self, cfg: &McpServerConfig) -> Result<Arc<Connection>, McpProblem> {
        self.unless_quitting(self.open_session(cfg)).await
    }

    /// Lazily connect and cache an `rmcp` client session for `cfg`.
    async fn open_session(&self, cfg: &McpServerConfig) -> Result<Arc<Connection>, McpProblem> {
        let lock = self
            .connecting
            .lock()
            .entry(cfg.id.clone())
            .or_default()
            .clone();
        let _connecting = lock.lock().await;
        let live = self
            .sessions
            .lock()
            .get(&cfg.id)
            .filter(|(known, connection)| known.transport == cfg.transport && connection.open())
            .map(|(_, connection)| connection.clone());
        if let Some(connection) = live {
            return Ok(connection);
        }
        self.drop_session(&cfg.id);
        let opened = self.connect(cfg).await;
        let current = |state: McpState| {
            // You may have turned it off or changed it meanwhile.
            let same = self
                .config_by_id(&cfg.id)
                .is_some_and(|now| !now.disabled && now.transport == cfg.transport);
            if same {
                self.states.lock().insert(cfg.id.clone(), state);
            }
            same
        };
        match opened {
            Err(problem) => {
                current(McpState::Problem(problem));
                Err(problem)
            }
            Ok(connection) => {
                if !current(McpState::Working) {
                    connection.close().await;
                    return Err(McpProblem::Unreachable);
                }
                self.known.seen(&cfg.id, &connection.tools);
                let connection = Arc::new(connection);
                {
                    let mut opened = self.opened.lock();
                    opened.retain(|open| open.strong_count() > 0);
                    opened.push(Arc::downgrade(&connection));
                }
                self.sessions
                    .lock()
                    .insert(cfg.id.clone(), (cfg.clone(), connection.clone()));
                Ok(connection)
            }
        }
    }

    async fn connect(&self, cfg: &McpServerConfig) -> Result<Connection, McpProblem> {
        let mut secrets = Secrets::new();
        for key in cfg.key_names() {
            let value = self.secret(&cfg.id, &key).ok_or(McpProblem::NeedsKey)?;
            secrets.insert(key, value);
        }
        connect::open(cfg, &secrets, self.tokens(&cfg.id)).await
    }

    /// What the approval gate goes by for `tool` of the server `server_id`.
    pub(crate) async fn tool_facts(
        &self,
        allowed: &[String],
        server_id: &str,
        tool_name: &str,
    ) -> Result<ToolFacts, (u16, String)> {
        let cfg = self.check_allowed(allowed, server_id, tool_name)?;
        let session = self
            .session(&cfg)
            .await
            .map_err(|problem| problem.call_error(server_id))?;
        let tool = find_tool(&session, server_id, tool_name)?;
        let definition = known::definition(tool);
        let accepted = self.known.tools(server_id).iter().any(|known| {
            known.name == tool_name && known.is_accepted() && known.definition == definition
        });
        Ok(ToolFacts {
            server_name: cfg.display_name().to_owned(),
            read_only: known::reads_only(tool),
            schema: Value::Object((*tool.input_schema).clone()).to_string(),
            definition,
            accepted,
        })
    }

    /// You allowed a call of `tool` as `definition` has it, so it counts
    /// as one you know from now on.
    pub(crate) fn accept_tool(&self, server_id: &str, tool: &str, definition: &str) {
        self.known.accept(server_id, tool, definition);
    }

    pub(crate) async fn search(
        &self,
        allowed: &[String],
        query: &str,
        server_filter: Option<&str>,
    ) -> Result<Vec<McpToolSummary>, (u16, String)> {
        let mut results = Vec::new();
        let targets: Vec<McpServerConfig> = self
            .configs
            .lock()
            .iter()
            .filter(|cfg| !cfg.disabled && allowed.contains(&cfg.id))
            .filter(|cfg| server_filter.is_none_or(|want| want == cfg.id))
            .cloned()
            .collect();
        if let Some(want) = server_filter
            && targets.is_empty()
        {
            return Err((
                403,
                format!("MCP server `{want}` isn't allowed for this run."),
            ));
        }
        let mut problem = None;
        let mut reached = false;
        for cfg in targets {
            let session = match self.session(&cfg).await {
                Ok(session) => session,
                Err(why) => {
                    // One server that's down doesn't hide the others.
                    problem.get_or_insert_with(|| why.call_error(&cfg.id));
                    continue;
                }
            };
            reached = true;
            for tool in &session.tools {
                let name = tool.name.as_ref();
                if !cfg.allows_tool(name) {
                    continue;
                }
                let desc = tool.description.as_deref().unwrap_or_default().trim();
                results.push(McpToolSummary {
                    server: cfg.id.clone(),
                    name: name.to_owned(),
                    signature: compact_signature(name, tool.input_schema.as_ref()),
                    description: first_line(desc, 160),
                    found: found_words(query, &[&cfg.id, name, desc]),
                });
            }
        }
        match problem {
            Some(problem) if !reached => Err(problem),
            _ => Ok(results),
        }
    }

    pub(crate) async fn describe(
        &self,
        allowed: &[String],
        server_id: &str,
        tool_name: &str,
    ) -> Result<Value, (u16, String)> {
        let cfg = self.check_allowed(allowed, server_id, tool_name)?;
        let session = self
            .session(&cfg)
            .await
            .map_err(|problem| problem.call_error(server_id))?;
        let tool = find_tool(&session, server_id, tool_name)?;
        Ok(limited(json!({
            "server": cfg.id,
            "name": tool.name,
            "description": tool.description,
            "input_schema": *tool.input_schema,
        })))
    }

    /// Call `tool_name` of the server `server_id`, once `starts`, asked
    /// right before the call goes out, says that the run may send it and
    /// something still waits for its answer. Connecting to the server alone
    /// can take minutes.
    pub(super) async fn call(
        &self,
        allowed: &[String],
        server_id: &str,
        tool_name: &str,
        arguments: Value,
        starts: &(dyn Fn() -> MaySend + Send + Sync),
    ) -> Result<Value, (u16, String)> {
        let cfg = self.check_allowed(allowed, server_id, tool_name)?;
        let map = match arguments {
            Value::Null => None,
            Value::Object(map) => Some(map),
            _ => return Err((400, "Tool arguments must be a JSON object.".to_owned())),
        };
        let session = self
            .session(&cfg)
            .await
            .map_err(|problem| problem.call_error(server_id))?;
        find_tool(&session, server_id, tool_name)?;
        let mut params = CallToolRequestParams::new(tool_name.to_owned());
        if let Some(map) = map {
            params = params.with_arguments(map);
        }
        loop {
            match starts() {
                MaySend::Now => break,
                MaySend::Later => tokio::time::sleep(FRESH_LOOK).await,
                // Only a caller that is gone, or a run you stopped or that
                // another device took, gets this.
                MaySend::Never => return Err((502, "This run isn't waiting.".to_owned())),
            }
        }
        let result = tokio::time::timeout(cfg.timeout(), session.peer.call_tool(params))
            .await
            .map_err(|_| {
                (
                    504,
                    format!("MCP tool `{server_id}/{tool_name}` timed out."),
                )
            })?
            .map_err(|_| (502, format!("MCP tool `{server_id}/{tool_name}` failed.")))?;
        let value = serde_json::to_value(result)
            .map_err(|_| (502, "Couldn't encode the MCP tool response.".to_owned()))?;
        Ok(limited(value))
    }

    pub(crate) fn check_allowed(
        &self,
        allowed: &[String],
        server_id: &str,
        tool_name: &str,
    ) -> Result<McpServerConfig, (u16, String)> {
        if !allowed.iter().any(|id| id == server_id) {
            return Err((
                403,
                format!("MCP server `{server_id}` isn't allowed for this run."),
            ));
        }
        let cfg = self
            .config_by_id(server_id)
            .filter(|cfg| !cfg.disabled)
            .ok_or_else(|| (404, format!("MCP server `{server_id}` isn't configured.")))?;
        if !cfg.allows_tool(tool_name) {
            return Err((
                403,
                format!("Tool `{tool_name}` is blocked on MCP server `{server_id}`."),
            ));
        }
        Ok(cfg)
    }

    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    pub(crate) fn servers_json(&self, allowed: &[String]) -> Value {
        let items: Vec<Value> = self
            .configs
            .lock()
            .iter()
            .filter(|cfg| !cfg.disabled && allowed.contains(&cfg.id))
            .map(|cfg| {
                json!({
                    "id": cfg.id,
                    "name": cfg.display_name(),
                    "transport": cfg.transport_kind(),
                })
            })
            .collect();
        json!({ "servers": items })
    }
}

fn find_tool<'a>(
    session: &'a Connection,
    server_id: &str,
    tool_name: &str,
) -> Result<&'a Tool, (u16, String)> {
    session
        .tools
        .iter()
        .find(|tool| tool.name == tool_name)
        .ok_or_else(|| {
            (
                404,
                format!("Tool `{tool_name}` wasn't found on `{server_id}`."),
            )
        })
}

/// `value`, or its start as text when it's longer than a run takes in.
pub(super) fn limited(value: Value) -> Value {
    let encoded = value.to_string();
    if encoded.len() <= MAX_RESULT_BYTES {
        return value;
    }
    let end = (0..=MAX_RESULT_BYTES)
        .rev()
        .find(|at| encoded.is_char_boundary(*at))
        .unwrap_or(0);
    let mut cut = json!({ "truncated": true, "raw": &encoded[..end] });
    if failed(&value) {
        cut["isError"] = json!(true);
    }
    cut
}

/// Whether an MCP server answered that its tool failed.
fn failed(answer: &Value) -> bool {
    answer["isError"] == true
}

pub(super) fn first_line(text: &str, limit: usize) -> String {
    let line = text.lines().next().unwrap_or_default().trim();
    if line.chars().count() <= limit {
        line.to_owned()
    } else {
        let cut: String = line.chars().take(limit.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

fn load_configs(path: &Path) -> Vec<McpServerConfig> {
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    let Ok(mut configs) = serde_json::from_slice::<Vec<McpServerConfig>>(&bytes) else {
        tracing::warn!("couldn't parse ai/mcp-servers.json; treating as empty");
        return Vec::new();
    };
    configs.retain(|cfg| cfg.validate().is_ok());
    configs.sort_by(|a, b| a.id.cmp(&b.id));
    configs.dedup_by(|a, b| a.id == b.id);
    configs
}

fn write_json_file(path: &Path, value: &impl Serialize) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| "Couldn't create AI settings folder.")?;
    }
    let bytes =
        serde_json::to_vec_pretty(value).map_err(|_| "Couldn't serialize MCP server settings.")?;
    let mut file = atomic_write_file::AtomicWriteFile::options()
        .open(path)
        .map_err(|_| "Couldn't save MCP server settings.")?;
    use std::io::Write;
    file.write_all(&bytes)
        .and_then(|()| file.commit())
        .map_err(|_| "Couldn't save MCP server settings.".to_owned())
}

// ---------------------------------------------------------------------------
// Desktop ephemeral loopback bridge for `noura-mcp`
// ---------------------------------------------------------------------------

/// What a command's bridge asks the run it belongs to.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) trait BridgeRun: Send + Sync {
    /// The servers the command may use now.
    fn allowed(&self) -> Vec<String>;
    /// Whether it may call a server's tool with these arguments. This may
    /// wait for you, as long as `caller` waits for the answer.
    fn approve(
        &self,
        caller: &Arc<Caller>,
        call: (&str, &str, &Value),
    ) -> Result<(), (u16, String)>;
    /// Whether the run may send a call outside the workspace now.
    fn may_send(&self) -> MaySend;
    /// Look at a call that ends: when you allowed it and it never started,
    /// as its caller or the run went, you hear about it.
    fn ended(&self, caller: &Caller);
    /// Note that the run takes in what `source` said, before it does.
    fn take(&self, source: &str) -> bool;
    /// The plugin tools the command may use now.
    fn plugin_tools(&self) -> Vec<PluginTool>;
    /// Run the plugin tool `tool`, once its gate lets it. This may wait for
    /// you, as long as `caller` waits for the answer, and it notes that the
    /// run takes in the answer.
    fn call_plugin(
        &self,
        caller: &Arc<Caller>,
        tool: &str,
        arguments: &Value,
    ) -> Result<Value, (u16, String)>;
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) struct McpBridge {
    address: SocketAddr,
    nonce: String,
    calls: Arc<CommandCalls>,
    task: tokio::task::JoinHandle<()>,
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl McpBridge {
    pub(crate) fn start(
        runtime: &tokio::runtime::Handle,
        manager: Arc<McpManager>,
        run: Arc<dyn BridgeRun>,
        calls: Arc<CommandCalls>,
    ) -> std::io::Result<Self> {
        let std_listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
        std_listener.set_nonblocking(true)?;
        let address = std_listener.local_addr()?;
        let _guard = runtime.enter();
        let listener = tokio::net::TcpListener::from_std(std_listener)?;
        let nonce = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let expected = nonce.clone();
        let made = calls.clone();
        let task = runtime.spawn(async move {
            loop {
                let Ok((stream, peer)) = listener.accept().await else {
                    break;
                };
                if !peer.ip().is_loopback() {
                    continue;
                }
                let manager = manager.clone();
                let expected = expected.clone();
                let run = run.clone();
                let made = made.clone();
                tokio::spawn(async move {
                    handle_bridge_conn(stream, &expected, manager, run, made).await;
                });
            }
        });
        Ok(Self {
            address,
            nonce,
            calls,
            task,
        })
    }

    pub(crate) fn address(&self) -> SocketAddr {
        self.address
    }

    /// The calls its command makes.
    pub(crate) fn calls(&self) -> &Arc<CommandCalls> {
        &self.calls
    }

    pub(crate) fn url(&self, sandboxed: bool) -> String {
        if sandboxed {
            format!("http://{BRIDGE_HOST}/{}", self.nonce)
        } else {
            format!("http://{}/{}", self.address, self.nonce)
        }
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl Drop for McpBridge {
    fn drop(&mut self) {
        self.task.abort();
        self.calls.end();
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn constant_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes()
        .zip(b.bytes())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn handle_bridge_conn(
    mut stream: tokio::net::TcpStream,
    expected_nonce: &str,
    manager: Arc<McpManager>,
    run: Arc<dyn BridgeRun>,
    calls: Arc<CommandCalls>,
) {
    use tokio::io::AsyncReadExt;
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        match tokio::time::timeout(Duration::from_secs(10), stream.read(&mut chunk)).await {
            Ok(Ok(0)) | Err(_) | Ok(Err(_)) => return,
            Ok(Ok(n)) => {
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos + 4;
                }
                if buf.len() > 64 * 1024 {
                    write_json(&mut stream, 400, &json!({ "error": "headers too large" })).await;
                    return;
                }
            }
        }
    };
    let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let mut lines = head.lines();
    let Some(request_line) = lines.next() else {
        return;
    };
    let mut parts = request_line.split_whitespace();
    let (Some(method), Some(raw_target)) = (parts.next(), parts.next()) else {
        write_json(&mut stream, 400, &json!({ "error": "bad request line" })).await;
        return;
    };
    // Support both origin-form `/<nonce>/...` and absolute-form `http://host/<nonce>/...`.
    let path = if let Some(rest) = raw_target.strip_prefix("http://") {
        rest.find('/').map_or("/", |idx| &rest[idx..])
    } else {
        raw_target
    };
    let path = path.split('?').next().unwrap_or(path);
    let mut content_len = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("content-length")
        {
            content_len = v.trim().parse().unwrap_or(0);
        }
    }
    if content_len > MAX_BRIDGE_BODY {
        write_json(&mut stream, 413, &json!({ "error": "body too large" })).await;
        return;
    }
    while buf.len() - header_end < content_len {
        match tokio::time::timeout(Duration::from_secs(10), stream.read(&mut chunk)).await {
            Ok(Ok(0)) | Err(_) | Ok(Err(_)) => return,
            Ok(Ok(n)) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    let body = &buf[header_end..header_end + content_len];
    let stripped = path.trim_start_matches('/');
    let Some((nonce, route)) = stripped.split_once('/') else {
        write_json(&mut stream, 403, &json!({ "error": "forbidden" })).await;
        return;
    };
    if !constant_eq(nonce, expected_nonce) {
        write_json(&mut stream, 403, &json!({ "error": "forbidden" })).await;
        return;
    }
    // `noura-mcp` sends its words. For Windows PowerShell, which prints in
    // the console's code page, the answer keeps to ASCII.
    let ascii = route == "cli/ascii";
    let (method, route, request) = if ascii || (method, route) == ("POST", "cli") {
        match read_words(body) {
            Ok(Asked::Bridge(method, route, request)) => (method, route, request),
            Ok(Asked::Usage) => {
                write_answer(&mut stream, 200, "text/plain", USAGE).await;
                return;
            }
            Err(why) => {
                write_answer(&mut stream, 400, "text/plain", &why).await;
                return;
            }
        }
    } else {
        let request = serde_json::from_slice(body).unwrap_or_else(|_| json!({}));
        (method, route, request)
    };
    // Reading the run's files and asking you both block.
    let blocking = {
        let run = run.clone();
        tokio::task::spawn_blocking(move || (run.allowed(), run.plugin_tools()))
    };
    let (allowed, plugins) = blocking.await.unwrap_or_default();
    // Whatever it sends now is no request. The end of its side, or an
    // error, says that it went.
    let (mut reading, mut stream) = stream.into_split();
    let gone = Arc::new(AtomicBool::new(false));
    let went = async {
        while matches!(reading.read(&mut chunk).await, Ok(read) if read > 0) {}
        gone.store(true, Ordering::SeqCst);
        // A call under way still ends as it does.
        std::future::pending::<()>().await;
    };
    let made = std::sync::OnceLock::new();
    let answer = async {
        let answer = answer_bridge(
            (method, route),
            &request,
            &manager,
            (&allowed, &plugins),
            &run,
            |name, arguments| {
                let caller = calls.caller(&name, arguments, gone.clone());
                made.get_or_init(|| caller).clone()
            },
        );
        match answer.await {
            Ok((payload, None)) => (200, payload),
            Ok((payload, Some(source))) => {
                let run = run.clone();
                let taken = tokio::task::spawn_blocking(move || run.take(&source))
                    .await
                    .unwrap_or(false);
                if taken && failed(&payload) {
                    (502, payload)
                } else if taken {
                    (200, payload)
                } else {
                    (
                        502,
                        json!({ "error": { "message": "The run couldn't take in the answer." } }),
                    )
                }
            }
            Err((code, message)) => (code, json!({ "error": { "message": message } })),
        }
    };
    let (status, payload) = tokio::select! {
        answer = answer => answer,
        () = went => return,
    };
    if let Some(caller) = made.get() {
        run.ended(caller);
        // Before the program gets it: the command can end right after.
        caller.answered();
    }
    let mut text = payload.to_string();
    if ascii {
        text = escaped(&text);
    }
    let written = write_answer(&mut stream, status, "application/json", &text).await;
    if let Some(caller) = made.get()
        && !written
    {
        caller.unheard();
    }
}

/// How `noura-mcp` is called.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
const USAGE: &str = "usage: noura-mcp servers
       noura-mcp search [query] [server]
       noura-mcp describe <server> <tool>
       noura-mcp call <server> <tool> <json>
<json> holds the tool's arguments: '{}' for none, or - to read them from standard input.";

/// What the words of a `noura-mcp` command ask for.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[derive(Debug, PartialEq)]
enum Asked {
    Usage,
    /// A request to the bridge: its method, route and body.
    Bridge(&'static str, &'static str, Value),
}

/// Read `body`, the words of a `noura-mcp` command, each ended by a zero
/// byte, or say what is wrong with them.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn read_words(body: &[u8]) -> Result<Asked, String> {
    let text = std::str::from_utf8(body).map_err(|_| "noura-mcp: The words aren't UTF-8.")?;
    let words: Vec<&str> = text.split_terminator('\0').collect();
    Ok(match words.as_slice() {
        [] | ["-h" | "--help"] => Asked::Usage,
        ["servers"] => Asked::Bridge("GET", "servers", json!({})),
        ["search"] => Asked::Bridge("POST", "search", json!({ "query": "" })),
        ["search", query] => Asked::Bridge("POST", "search", json!({ "query": query })),
        ["search", query, server] => Asked::Bridge(
            "POST",
            "search",
            json!({ "query": query, "server": server }),
        ),
        ["describe", server, tool] => Asked::Bridge(
            "POST",
            "describe",
            json!({ "server": server, "tool": tool }),
        ),
        ["call", server, tool, arguments] => {
            let arguments: Value = serde_json::from_str(arguments).map_err(|error| {
                format!("noura-mcp: The arguments aren't valid JSON: {error}. Nothing was called.")
            })?;
            Asked::Bridge(
                "POST",
                "call",
                json!({ "server": server, "tool": tool, "arguments": arguments }),
            )
        }
        _ => return Err(USAGE.to_owned()),
    })
}

/// The JSON `text` with every character past ASCII as its `\u` escapes.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn escaped(text: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        if letter.is_ascii() {
            out.push(letter);
        } else {
            for unit in letter.encode_utf16(&mut [0; 2]) {
                let _ = write!(out, "\\u{unit:04x}");
            }
        }
    }
    out
}

/// The tools that match `query` of the source `server`, or of the plugins and
/// every allowed server, and the source of the servers' own words among
/// them. What a plugin says of its tools you accepted with the plugin.
pub(super) async fn search_all(
    manager: &McpManager,
    (allowed, plugins): (&[String], &[PluginTool]),
    query: &str,
    server: Option<&str>,
) -> Result<(Value, Option<String>), (u16, String)> {
    let mut found = Vec::new();
    if server.is_none_or(|server| server == plugin_tools::SOURCE) {
        found = plugin_tools::search(plugins, query);
        if server.is_some() || allowed.is_empty() {
            return Ok((json!({ "tools": best(query, found) }), None));
        }
    }
    match manager.search(allowed, query, server).await {
        Ok(more) => found.extend(more),
        // A server that's down doesn't hide the plugins.
        Err(_) if !found.is_empty() => {}
        Err(why) => return Err(why),
    }
    let source = server.unwrap_or(SEARCH_TOOL).to_owned();
    Ok((json!({ "tools": best(query, found) }), Some(source)))
}

/// What a request to the bridge gives, and the source of the server's own
/// words in it, if it holds any.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn answer_bridge(
    asked: (&str, &str),
    request: &Value,
    manager: &McpManager,
    (allowed, plugins): (&[String], &[PluginTool]),
    run: &Arc<dyn BridgeRun>,
    caller: impl Fn(String, &Value) -> Arc<Caller>,
) -> Result<(Value, Option<String>), (u16, String)> {
    let text = |name: &str| request.get(name).and_then(Value::as_str);
    let server = text("server").unwrap_or_default();
    let tool = text("tool").unwrap_or_default();
    match asked {
        ("GET", "servers") => {
            let mut servers = manager.servers_json(allowed);
            if !plugins.is_empty()
                && let Some(servers) = servers["servers"].as_array_mut()
            {
                servers.insert(0, plugin_tools::source_json());
            }
            Ok((servers, None))
        }
        ("POST", "search") => {
            let query = text("query").unwrap_or_default();
            search_all(manager, (allowed, plugins), query, text("server")).await
        }
        ("POST", "describe") if server == plugin_tools::SOURCE => {
            Ok((plugin_tools::describe(plugins, tool)?, None))
        }
        ("POST", "call") if server == plugin_tools::SOURCE => {
            let run = run.clone();
            let tool = tool.to_owned();
            let arguments = request
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let caller = caller(format!("{server}/{tool}"), &arguments);
            let called =
                tokio::task::spawn_blocking(move || run.call_plugin(&caller, &tool, &arguments))
                    .await;
            called
                .unwrap_or_else(|_| Err((502, "Noura couldn't run this tool.".to_owned())))
                .map(|answer| (answer, None))
        }
        ("POST", "describe") => {
            let schema = manager.describe(allowed, server, tool).await?;
            Ok((schema, Some(format!("{server}/{tool}"))))
        }
        ("POST", "call") => {
            let arguments = request
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            manager.check_allowed(allowed, server, tool)?;
            let caller = caller(format!("{server}/{tool}"), &arguments);
            let approved = {
                let (run, caller) = (run.clone(), caller.clone());
                let (server, tool) = (server.to_owned(), tool.to_owned());
                let arguments = arguments.clone();
                tokio::task::spawn_blocking(move || {
                    run.approve(&caller, (&server, &tool, &arguments))?;
                    // You may have turned the server off while it asked.
                    Ok::<_, (u16, String)>(run.allowed())
                })
            };
            let allowed = approved
                .await
                .unwrap_or_else(|_| Err((403, "This MCP call was denied.".to_owned())))?;
            let starts = || match run.may_send() {
                MaySend::Now if caller.start() => MaySend::Now,
                MaySend::Later if caller.waits() => MaySend::Later,
                _ => MaySend::Never,
            };
            let result = manager
                .call(&allowed, server, tool, arguments, &starts)
                .await?;
            Ok((result, Some(format!("{server}/{tool}"))))
        }
        _ => Err((404, "unknown MCP route".to_owned())),
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn write_json(stream: &mut (impl tokio::io::AsyncWrite + Unpin), status: u16, body: &Value) {
    let _ = write_answer(stream, status, "application/json", &body.to_string()).await;
}

/// Write an answer, and say whether the connection took it.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn write_answer(
    stream: &mut (impl tokio::io::AsyncWrite + Unpin),
    status: u16,
    kind: &str,
    body: &str,
) -> bool {
    use tokio::io::AsyncWriteExt;
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        504 => "Gateway Timeout",
        _ => "Bad Gateway",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let written = stream.write_all(header.as_bytes()).await.is_ok()
        && stream.write_all(body.as_bytes()).await.is_ok();
    stream.shutdown().await.is_ok() && written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_configs_and_glob_matching() {
        let ok = McpServerConfig {
            id: "github".to_owned(),
            name: Some("GitHub".to_owned()),
            transport: McpTransport::StreamableHttp {
                url: "https://example.com/mcp".to_owned(),
                header_keys: vec!["authorization".to_owned()],
                oauth: None,
            },
            disabled: false,
            timeout_ms: 15_000,
            allow_tools: vec!["issue_*".to_owned(), "get_*".to_owned()],
            deny_tools: vec!["issue_delete*".to_owned()],
        };
        assert!(ok.validate().is_ok());
        assert!(ok.allows_tool("issue_list"));
        assert!(!ok.allows_tool("issue_delete_all"));
        assert!(!ok.allows_tool("repo_create"));

        let mut bad_http = ok.clone();
        bad_http.transport = McpTransport::StreamableHttp {
            url: "http://example.com/mcp".to_owned(),
            header_keys: Vec::new(),
            oauth: None,
        };
        assert!(bad_http.validate().is_err());

        let mut bad_env = ok;
        bad_env.transport = McpTransport::Stdio {
            command: "echo".to_owned(),
            args: Vec::new(),
            env_keys: vec!["NOURA_MCP_URL".to_owned()],
        };
        assert!(bad_env.validate().is_err());
    }

    #[test]
    fn a_search_in_the_model_s_own_words_finds_the_nearest_tools() {
        let tool = |name: &str, description: &str| crate::PluginTool {
            plugin_id: "shelf".to_owned(),
            name: name.to_owned(),
            description: description.to_owned(),
            input_schema: "{}".to_owned(),
            read_only: false,
            effect: None,
            idempotency: None,
            network_hosts: Default::default(),
            words: Default::default(),
        };
        let tools = [
            tool("remove", "Remove a book."),
            tool("add", "Add a book to your reading list."),
            tool("theme", "Change the color."),
        ];
        let search = |query: &str| -> Vec<String> {
            best(query, plugin_tools::search(&tools, query))
                .into_iter()
                .map(|tool| tool.name)
                .collect()
        };
        assert_eq!(
            search("create book reading entry"),
            ["shelf__add", "shelf__remove"]
        );
        // The tools that hold every word are the only ones listed.
        assert_eq!(search("add book"), ["shelf__add"]);
        assert_eq!(search("").len(), 3);
        assert!(search("weather").is_empty());
    }

    #[test]
    fn a_command_s_words_ask_the_bridge() {
        let read = |words: &[&str]| {
            let body: String = words.iter().map(|word| format!("{word}\0")).collect();
            read_words(body.as_bytes())
        };
        assert_eq!(read(&[]), Ok(Asked::Usage));
        assert_eq!(
            read(&["search"]),
            Ok(Asked::Bridge("POST", "search", json!({ "query": "" })))
        );
        assert_eq!(
            read(&["call", "a", "b", "{\"c\": \"it's \\\"é\\\"\\n\"}"]),
            Ok(Asked::Bridge(
                "POST",
                "call",
                json!({ "server": "a", "tool": "b", "arguments": { "c": "it's \"é\"\n" } })
            ))
        );
        // What Windows PowerShell leaves of JSON it gives a program.
        let dropped = read(&["call", "a", "b", "{c:1}"]).unwrap_err();
        assert!(dropped.contains("Nothing was called."), "{dropped}");
        for wrong in [
            &["call", "a", "b"][..],
            &["call", "a", "b", "{}", "more"],
            &["describe", "a"],
            &["make"],
        ] {
            assert_eq!(read(wrong), Err(USAGE.to_owned()), "{wrong:?}");
        }
        assert_eq!(escaped("{\"é\":\"🎉\"}"), r#"{"\u00e9":"\ud83c\udf89"}"#);
    }

    #[test]
    fn a_long_failed_answer_still_says_it_failed() {
        let long = "x".repeat(MAX_RESULT_BYTES);
        let cut = limited(json!({ "content": long, "isError": true }));
        assert!(failed(&cut) && cut["truncated"] == true);
        assert!(!failed(&limited(
            json!({ "content": long, "isError": false })
        )));
    }

    #[test]
    fn a_loopback_address_is_on_this_computer() {
        let here = |url: &str| {
            McpTransport::StreamableHttp {
                url: url.to_owned(),
                header_keys: Vec::new(),
                oauth: None,
            }
            .is_on_this_computer()
        };
        for url in [
            "http://localhost:3000/mcp",
            "https://LOCALHOST./mcp",
            "https://notes.localhost/mcp",
            "http://127.0.0.1:3000/mcp",
            "https://127.0.0.2/mcp",
            "http://[::1]:3000/mcp",
            "https://[::ffff:127.0.0.1]/mcp",
        ] {
            assert!(here(url), "{url}");
        }
        for url in [
            "https://example.com/mcp",
            "https://localhost.example.com/mcp",
            "https://192.168.1.20/mcp",
        ] {
            assert!(!here(url), "{url}");
        }
    }

    #[test]
    fn compact_signature_stays_short() {
        let schema = json!({
            "type": "object",
            "properties": {
                "repo": { "type": "string" },
                "title": { "type": "string" },
                "labels": { "type": "array" }
            },
            "required": ["repo", "title"]
        });
        assert_eq!(
            compact_signature("create_issue", schema.as_object().unwrap()),
            "create_issue(labels?: array, repo: string, title: string)"
        );
    }
}
