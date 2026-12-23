//! Cloudflare Code Mode MCP client built on `rmcp 3.10.0`.
//!
//! Server definitions live device-locally at `<app_data>/ai/mcp-servers.json`.
//! API keys, bearer headers, and OAuth tokens live strictly in the OS keychain
//! (`mcp-secret/<server>/<key>`) and are wrapped in [`Zeroizing`] after lookup.
//!
//! Zero upfront MCP tool schemas are injected into model prompts:
//! - On desktop runs with `bash`, each command with at least one allowed MCP
//!   server gets an ephemeral loopback bridge (`NOURA_MCP_URL`) and the
//!   `noura-mcp` CLI staged in `$NOURA_SCRATCH/.noura-bin`.
//! - When `bash` is unavailable (mobile or `code: false` Orbs), the run gets
//!   only `mcp_search` and `mcp_call`.

use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use local_core::CredentialStore;
use parking_lot::Mutex;
use plugin_host::AiToolDefinition;
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, Tool},
    service::RunningService,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;
use workspace_format::{
    orb::{Orb, valid_env_var},
    valid_plugin_id,
};
use zeroize::Zeroizing;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
use std::net::SocketAddr;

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
        /// Optional keychain key name holding an OAuth bearer token.
        #[serde(default)]
        oauth: Option<String>,
    },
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
                let parsed = Url::parse(url)
                    .map_err(|_| "Enter a valid URL for the MCP server.".to_owned())?;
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
        let mut keys = Vec::new();
        match &self.transport {
            McpTransport::Stdio { env_keys, .. } => keys.extend(env_keys.iter().cloned()),
            McpTransport::StreamableHttp {
                header_keys, oauth, ..
            } => {
                keys.extend(header_keys.iter().cloned());
                if let Some(oauth_key) = oauth {
                    keys.push(oauth_key.clone());
                }
            }
        }
        keys.sort();
        keys.dedup();
        keys
    }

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

/// Whether `tool` is one of the two non-bash Code Mode MCP tools.
pub(crate) fn is_mcp_tool(tool: &str) -> bool {
    matches!(tool, SEARCH_TOOL | CALL_TOOL)
}

/// Two compact Code Mode tools offered only when `bash` is unavailable and at
/// least one allowed MCP server is configured.
pub(crate) fn definitions() -> Vec<AiToolDefinition> {
    vec![
        AiToolDefinition {
            name: SEARCH_TOOL.to_owned(),
            description: "Search allowed MCP servers and tools by query, or pass server and \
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
            description: "Call one tool on an allowed MCP server. Use mcp_search first to \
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

struct PooledSession {
    config: McpServerConfig,
    service: RunningService<RoleClient, ()>,
    tools: Vec<Tool>,
}

/// Device-local registry and lazy-connecting pool of `rmcp` client sessions.
pub(crate) struct McpManager {
    path: PathBuf,
    credentials: Arc<dyn CredentialStore>,
    configs: Mutex<Vec<McpServerConfig>>,
    sessions: Arc<tokio::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<PooledSession>>>>>,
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
            sessions: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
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

    pub(crate) fn configs(&self) -> Vec<McpServerConfig> {
        self.configs.lock().clone()
    }

    pub(crate) fn save_config(&self, config: McpServerConfig) -> Result<(), String> {
        config.validate()?;
        let id = config.id.clone();
        let updated = {
            let mut configs = self.configs.lock();
            if let Some(slot) = configs.iter_mut().find(|existing| existing.id == id) {
                *slot = config;
            } else {
                configs.push(config);
            }
            configs.sort_by(|a, b| a.id.cmp(&b.id));
            configs.clone()
        };
        write_configs(&self.path, &updated)?;
        // Drop any cached session so the next call picks up the updated config.
        let sessions = self.sessions.clone();
        self.run_blocking(async move {
            if let Some(session) = sessions.lock().await.remove(&id) {
                let mut guard = session.lock().await;
                let _ = guard.service.close().await;
            }
        });
        Ok(())
    }

    pub(crate) fn remove_config(&self, id: &str) -> Result<(), String> {
        let (removed, updated) = {
            let mut configs = self.configs.lock();
            let pos = configs
                .iter()
                .position(|existing| existing.id == id)
                .ok_or_else(|| "MCP server not found.".to_owned())?;
            let removed = configs.remove(pos);
            (removed, configs.clone())
        };
        write_configs(&self.path, &updated)?;
        for key in removed.secret_keys() {
            let _ = self.credentials.delete(&secret_ref(&removed.id, &key));
        }
        let runtime = self.runtime.clone();
        runtime.block_on(async {
            if let Some(session) = self.sessions.lock().await.remove(id) {
                let mut guard = session.lock().await;
                let _ = guard.service.close().await;
            }
        });
        Ok(())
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
        // Reset any cached session so it reconnects with the rotated secret.
        let sessions = self.sessions.clone();
        let server_id = server_id.to_owned();
        self.run_blocking(async move {
            if let Some(session) = sessions.lock().await.remove(&server_id) {
                let mut guard = session.lock().await;
                let _ = guard.service.close().await;
            }
        });
        Ok(())
    }

    pub(crate) fn delete_secret(&self, server_id: &str, key: &str) -> Result<(), String> {
        self.credentials
            .delete(&secret_ref(server_id, key))
            .map_err(|_| "Couldn't remove the MCP secret from the keychain.".to_owned())
    }

    pub(crate) fn secrets_configured(
        &self,
        server_id: &str,
    ) -> Result<Vec<(String, bool)>, String> {
        let cfg = self
            .config_by_id(server_id)
            .ok_or_else(|| "MCP server not found.".to_owned())?;
        let mut out = Vec::new();
        for key in cfg.secret_keys() {
            let present = self
                .credentials
                .get_optional(&secret_ref(server_id, &key))
                .ok()
                .flatten()
                .is_some();
            out.push((key, present));
        }
        Ok(out)
    }

    fn config_by_id(&self, id: &str) -> Option<McpServerConfig> {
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
                match orb {
                    None => true,
                    Some(orb) => orb
                        .connectors
                        .iter()
                        .any(|entry| entry == &cfg.id || entry == "*"),
                }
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

    pub(crate) fn shutdown(&self) {
        let sessions = self.sessions.clone();
        self.run_blocking(async move {
            let drained: Vec<_> = sessions.lock().await.drain().map(|(_, s)| s).collect();
            for session in drained {
                let mut guard = session.lock().await;
                let _ = guard.service.close().await;
            }
        });
    }

    /// Lazily connect and cache an `rmcp` client session for `cfg`.
    async fn session(
        &self,
        cfg: &McpServerConfig,
    ) -> Result<Arc<tokio::sync::Mutex<PooledSession>>, (u16, String)> {
        if let Some(existing) = self.sessions.lock().await.get(&cfg.id).cloned() {
            let matches = existing.lock().await.config == *cfg;
            if matches {
                return Ok(existing);
            }
            if let Some(old) = self.sessions.lock().await.remove(&cfg.id) {
                let _ = old.lock().await.service.close().await;
            }
        }
        let service = self.connect(cfg).await?;
        let tools = tokio::time::timeout(cfg.timeout(), service.list_all_tools())
            .await
            .map_err(|_| (504, "The MCP server timed out listing tools.".to_owned()))?
            .map_err(|_| (502, "Couldn't list tools from the MCP server.".to_owned()))?;
        let pooled = Arc::new(tokio::sync::Mutex::new(PooledSession {
            config: cfg.clone(),
            service,
            tools,
        }));
        self.sessions
            .lock()
            .await
            .insert(cfg.id.clone(), pooled.clone());
        Ok(pooled)
    }

    async fn connect(
        &self,
        cfg: &McpServerConfig,
    ) -> Result<RunningService<RoleClient, ()>, (u16, String)> {
        match &cfg.transport {
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            McpTransport::Stdio {
                command,
                args,
                env_keys,
            } => {
                let mut cmd = tokio::process::Command::new(command);
                cmd.args(args).kill_on_drop(true);
                for key in env_keys {
                    if let Ok(Some(value)) =
                        self.credentials.get_optional(&secret_ref(&cfg.id, key))
                    {
                        let secret = Zeroizing::new(value);
                        cmd.env(key, secret.as_str());
                    }
                }
                let transport = rmcp::transport::TokioChildProcess::new(cmd)
                    .map_err(|_| (502, format!("Couldn't start MCP server `{}`.", cfg.id)))?;
                tokio::time::timeout(cfg.timeout(), ().serve(transport))
                    .await
                    .map_err(|_| {
                        (
                            504,
                            format!("MCP server `{}` timed out connecting.", cfg.id),
                        )
                    })?
                    .map_err(|_| {
                        (
                            502,
                            format!("MCP server `{}` refused the connection.", cfg.id),
                        )
                    })
            }
            #[cfg(any(target_os = "ios", target_os = "android"))]
            McpTransport::Stdio { .. } => Err((
                400,
                "Local stdio MCP servers aren't supported on mobile.".to_owned(),
            )),
            McpTransport::StreamableHttp {
                url,
                header_keys,
                oauth,
            } => {
                let mut config =
                    rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig::with_uri(
                        url.as_str(),
                    );
                if let Some(oauth_key) = oauth
                    && let Ok(Some(token)) = self
                        .credentials
                        .get_optional(&secret_ref(&cfg.id, oauth_key))
                {
                    let secret = Zeroizing::new(token);
                    config = config.auth_header(secret.as_str());
                }
                let mut headers = HashMap::new();
                for key in header_keys {
                    if let Ok(Some(raw)) = self.credentials.get_optional(&secret_ref(&cfg.id, key))
                    {
                        let secret = Zeroizing::new(raw);
                        if let (Ok(name), Ok(value)) = (
                            reqwest::header::HeaderName::from_bytes(key.as_bytes()),
                            reqwest::header::HeaderValue::from_str(secret.as_str()),
                        ) {
                            headers.insert(name, value);
                        }
                    }
                }
                if !headers.is_empty() {
                    config = config.custom_headers(headers);
                }
                let client = reqwest::Client::builder()
                    .timeout(cfg.timeout())
                    .build()
                    .map_err(|_| (502, "Couldn't open the HTTP client for MCP.".to_owned()))?;
                let transport =
                    rmcp::transport::streamable_http_client::StreamableHttpClientTransport::with_client(
                        client, config,
                    );
                tokio::time::timeout(cfg.timeout(), ().serve(transport))
                    .await
                    .map_err(|_| {
                        (
                            504,
                            format!("MCP server `{}` timed out connecting.", cfg.id),
                        )
                    })?
                    .map_err(|_| {
                        (
                            502,
                            format!("MCP server `{}` refused the connection.", cfg.id),
                        )
                    })
            }
        }
    }

    pub(crate) async fn search(
        &self,
        allowed: &[String],
        query: &str,
        server_filter: Option<&str>,
    ) -> Result<Vec<McpToolSummary>, (u16, String)> {
        let needle = query.trim().to_ascii_lowercase();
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
        for cfg in targets {
            let session = self.session(&cfg).await?;
            let tools = session.lock().await.tools.clone();
            for tool in tools {
                let name = tool.name.as_ref();
                if !cfg.allows_tool(name) {
                    continue;
                }
                let desc = tool
                    .description
                    .as_deref()
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if !needle.is_empty()
                    && !cfg.id.to_ascii_lowercase().contains(&needle)
                    && !name.to_ascii_lowercase().contains(&needle)
                    && !desc.to_ascii_lowercase().contains(&needle)
                {
                    continue;
                }
                results.push(McpToolSummary {
                    server: cfg.id.clone(),
                    name: name.to_owned(),
                    signature: compact_signature(name, tool.input_schema.as_ref()),
                    description: first_line(&desc, 160),
                });
            }
        }
        Ok(results)
    }

    pub(crate) async fn describe(
        &self,
        allowed: &[String],
        server_id: &str,
        tool_name: &str,
    ) -> Result<Value, (u16, String)> {
        let cfg = self.check_allowed(allowed, server_id, tool_name)?;
        let session = self.session(&cfg).await?;
        let guard = session.lock().await;
        let Some(tool) = guard.tools.iter().find(|t| t.name.as_ref() == tool_name) else {
            return Err((
                404,
                format!("Tool `{tool_name}` wasn't found on `{server_id}`."),
            ));
        };
        Ok(json!({
            "server": cfg.id,
            "name": tool.name,
            "description": tool.description,
            "input_schema": *tool.input_schema,
        }))
    }

    pub(crate) async fn call(
        &self,
        allowed: &[String],
        server_id: &str,
        tool_name: &str,
        arguments: Value,
    ) -> Result<Value, (u16, String)> {
        let cfg = self.check_allowed(allowed, server_id, tool_name)?;
        let map = match arguments {
            Value::Null => None,
            Value::Object(map) => Some(map),
            _ => return Err((400, "Tool arguments must be a JSON object.".to_owned())),
        };
        let session = self.session(&cfg).await?;
        let mut params = CallToolRequestParams::new(tool_name.to_owned());
        if let Some(map) = map {
            params = params.with_arguments(map);
        }
        let result = {
            let guard = session.lock().await;
            tokio::time::timeout(cfg.timeout(), guard.service.call_tool(params))
                .await
                .map_err(|_| {
                    (
                        504,
                        format!("MCP tool `{server_id}/{tool_name}` timed out."),
                    )
                })?
                .map_err(|_| (502, format!("MCP tool `{server_id}/{tool_name}` failed.")))?
        };
        let mut value = serde_json::to_value(result)
            .map_err(|_| (502, "Couldn't encode the MCP tool response.".to_owned()))?;
        let encoded = serde_json::to_string(&value).unwrap_or_default();
        if encoded.len() > MAX_RESULT_BYTES {
            let truncated = encoded.chars().take(MAX_RESULT_BYTES).collect::<String>();
            value = json!({ "truncated": true, "raw": truncated });
        }
        Ok(value)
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

fn first_line(text: &str, limit: usize) -> String {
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

fn write_configs(path: &Path, configs: &[McpServerConfig]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| "Couldn't create AI settings folder.")?;
    }
    let bytes = serde_json::to_vec_pretty(configs)
        .map_err(|_| "Couldn't serialize MCP server settings.")?;
    let mut file = atomic_write_file::AtomicWriteFile::options()
        .open(path)
        .map_err(|_| "Couldn't save MCP server settings.")?;
    use std::io::Write;
    file.write_all(&bytes)
        .and_then(|()| file.commit())
        .map_err(|_| "Couldn't save MCP server settings.".to_owned())
}

// ---------------------------------------------------------------------------
// Desktop ephemeral loopback bridge + staged `noura-mcp` helper CLI
// ---------------------------------------------------------------------------

#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) type ApproveMcpFn = Arc<dyn Fn(&str, &str, &Value) -> bool + Send + Sync>;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) type TaintMcpFn = Arc<dyn Fn(&str, &str) + Send + Sync>;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) struct McpBridge {
    address: SocketAddr,
    nonce: String,
    task: tokio::task::JoinHandle<()>,
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl McpBridge {
    pub(crate) fn start(
        runtime: &tokio::runtime::Handle,
        manager: Arc<McpManager>,
        allowed: Vec<String>,
        approve: ApproveMcpFn,
        on_taint: TaintMcpFn,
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
        let task = runtime.spawn(async move {
            loop {
                let Ok((stream, peer)) = listener.accept().await else {
                    break;
                };
                if !peer.ip().is_loopback() {
                    continue;
                }
                let manager = manager.clone();
                let allowed = allowed.clone();
                let expected = expected.clone();
                let approve = approve.clone();
                let on_taint = on_taint.clone();
                tokio::spawn(async move {
                    handle_bridge_conn(stream, &expected, manager, allowed, approve, on_taint)
                        .await;
                });
            }
        });
        Ok(Self {
            address,
            nonce,
            task,
        })
    }

    pub(crate) fn address(&self) -> SocketAddr {
        self.address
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
    allowed: Vec<String>,
    approve: ApproveMcpFn,
    on_taint: TaintMcpFn,
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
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
    let (status, payload) = match (method, route) {
        ("GET", "servers") => (200, manager.servers_json(&allowed)),
        ("POST", "search") => {
            let req: Value = serde_json::from_slice(body).unwrap_or_else(|_| json!({}));
            let query = req.get("query").and_then(Value::as_str).unwrap_or_default();
            let server = req.get("server").and_then(Value::as_str);
            match manager.search(&allowed, query, server).await {
                Ok(tools) => (200, json!({ "tools": tools })),
                Err((code, msg)) => (code, json!({ "error": { "message": msg } })),
            }
        }
        ("POST", "describe") => {
            let req: Value = serde_json::from_slice(body).unwrap_or_else(|_| json!({}));
            let server = req
                .get("server")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let tool = req.get("tool").and_then(Value::as_str).unwrap_or_default();
            match manager.describe(&allowed, server, tool).await {
                Ok(schema) => (200, schema),
                Err((code, msg)) => (code, json!({ "error": { "message": msg } })),
            }
        }
        ("POST", "call") => {
            let req: Value = serde_json::from_slice(body).unwrap_or_else(|_| json!({}));
            let server = req
                .get("server")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let tool = req
                .get("tool")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let args = req.get("arguments").cloned().unwrap_or_else(|| json!({}));
            if let Err((code, msg)) = manager.check_allowed(&allowed, &server, &tool) {
                (code, json!({ "error": { "message": msg } }))
            } else {
                let (s_chk, t_chk, a_chk) = (server.clone(), tool.clone(), args.clone());
                let approved = tokio::task::spawn_blocking(move || approve(&s_chk, &t_chk, &a_chk))
                    .await
                    .unwrap_or(false);
                if !approved {
                    (
                        403,
                        json!({ "error": { "code": "denied", "message": "This MCP call was denied." } }),
                    )
                } else {
                    match manager.call(&allowed, &server, &tool, args).await {
                        Ok(result) => {
                            on_taint(&server, &tool);
                            (200, result)
                        }
                        Err((code, msg)) => (code, json!({ "error": { "message": msg } })),
                    }
                }
            }
        }
        _ => (404, json!({ "error": { "message": "unknown MCP route" } })),
    };
    write_json(&mut stream, status, &payload).await;
    let _ = stream.shutdown().await;
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn write_json(stream: &mut tokio::net::TcpStream, status: u16, body: &Value) {
    use tokio::io::AsyncWriteExt;
    let bytes = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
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
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    let _ = stream.write_all(header.as_bytes()).await;
    let _ = stream.write_all(&bytes).await;
}

/// Stage the tiny `noura-mcp` helper CLI inside `$NOURA_SCRATCH/.noura-bin`.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) fn stage_mcp_cli(scratch: &Path) -> std::io::Result<PathBuf> {
    let bin_dir = scratch.join(".noura-bin");
    std::fs::create_dir_all(&bin_dir)?;
    let path = bin_dir.join("noura-mcp");
    let script = r#"#!/usr/bin/env python3
import json, os, sys, urllib.error, urllib.request

base = os.environ.get("NOURA_MCP_URL", "").rstrip("/")
if not base:
    sys.stderr.write("NOURA_MCP_URL is not set for this command.\n")
    sys.exit(1)

def request(method, route, payload=None):
    data = None if payload is None else json.dumps(payload).encode("utf-8")
    headers = {"Content-Type": "application/json"} if data is not None else {}
    req = urllib.request.Request(f"{base}/{route}", data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return resp.status, resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read().decode("utf-8", "replace")

args = sys.argv[1:]
if not args or args[0] in ("-h", "--help"):
    sys.stdout.write("usage: noura-mcp <servers|search [query]|describe <server> <tool>|call <server> <tool> [json]>\n")
    sys.exit(0)

cmd = args[0]
if cmd == "servers":
    status, body = request("GET", "servers")
elif cmd == "search":
    query = args[1] if len(args) > 1 else ""
    server = args[2] if len(args) > 2 else None
    payload = {"query": query}
    if server:
        payload["server"] = server
    status, body = request("POST", "search", payload)
elif cmd == "describe" and len(args) >= 3:
    status, body = request("POST", "describe", {"server": args[1], "tool": args[2]})
elif cmd == "call" and len(args) >= 3:
    raw = sys.stdin.read() if len(args) < 4 or args[3] == "-" else args[3]
    try:
        parsed = json.loads(raw) if raw.strip() else {}
    except Exception as exc:
        sys.stderr.write(f"invalid JSON arguments: {exc}\n")
        sys.exit(2)
    status, body = request("POST", "call", {"server": args[1], "tool": args[2], "arguments": parsed})
else:
    sys.stderr.write("usage: noura-mcp <servers|search [query]|describe <server> <tool>|call <server> <tool> [json]>\n")
    sys.exit(2)

sys.stdout.write(body)
if not body.endswith("\n"):
    sys.stdout.write("\n")
sys.exit(0 if status == 200 else 1)
"#;
    std::fs::write(&path, script.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(bin_dir)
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
