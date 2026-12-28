//! Opens and closes the connection to one MCP server. A remote server's
//! redirects never leave its origin, so its keys don't either. A local
//! server starts in a process group of its own, which goes as a whole.

use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use rmcp::{
    Peer, RoleClient, ServiceExt,
    model::{PaginatedRequestParams, Tool},
    service::{ClientInitializeError, RunningService},
    transport::auth::AuthClient,
    transport::streamable_http_client::{
        StreamableHttpClientTransport, StreamableHttpClientTransportConfig, StreamableHttpError,
    },
};
use zeroize::Zeroizing;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
use super::programs;
use super::{McpProblem, McpServerConfig, McpTransport, setup, signin, signin::Tokens};

/// How long a server that closes has to end by itself.
const CLOSE_WAIT: Duration = Duration::from_secs(2);
/// The most redirects one request follows.
const REDIRECTS: usize = 5;
/// The most tools Noura lists from one server, and the most pages it asks
/// for: a server that never stops listing can't fill the memory.
const MAX_TOOLS: usize = 1_000;
const MAX_PAGES: usize = 50;

/// The key values a connection needs, by key name.
pub(super) type Secrets = HashMap<String, Zeroizing<String>>;

/// A live connection to one server.
pub(super) struct Connection {
    pub(super) peer: Peer<RoleClient>,
    pub(super) tools: Vec<Tool>,
    service: tokio::sync::Mutex<Option<RunningService<RoleClient, ()>>>,
    /// The process group of a local server.
    group: Option<Group>,
    closed: AtomicBool,
}

impl Connection {
    /// Whether the server still answers.
    pub(super) fn open(&self) -> bool {
        !self.closed.load(Ordering::Acquire) && !self.peer.is_transport_closed()
    }

    /// Kill a local server with everything it started.
    pub(super) fn kill(&self) {
        if let Some(group) = &self.group {
            group.end();
        }
    }

    /// Close the connection, and end a local server with everything it
    /// started. Calls still waiting on it fail.
    pub(super) async fn close(&self) {
        self.closed.store(true, Ordering::Release);
        if let Some(mut service) = self.service.lock().await.take() {
            let _ = service.close_with_timeout(CLOSE_WAIT).await;
        }
        self.kill();
    }
}

/// The processes of a local server: the one Noura started and those it
/// started in turn, as `npx` and `uvx` do.
#[cfg_attr(not(unix), allow(dead_code))]
struct Group {
    leader: u32,
    ended: AtomicBool,
}

impl Group {
    fn end(&self) {
        // On Windows the job object ends them as the transport drops.
        #[cfg(unix)]
        if !self.ended.swap(true, Ordering::AcqRel)
            && let Some(leader) = i32::try_from(self.leader)
                .ok()
                .and_then(rustix::process::Pid::from_raw)
        {
            let _ = rustix::process::kill_process_group(leader, rustix::process::Signal::KILL);
        }
    }
}

/// A connection that goes without closing, as when you cancel a test,
/// leaves no process behind.
impl Drop for Group {
    fn drop(&mut self) {
        self.end();
    }
}

/// Connect to `cfg` with `secrets` and list its tools.
pub(super) async fn open(
    cfg: &McpServerConfig,
    secrets: &Secrets,
    tokens: Tokens,
) -> Result<Connection, McpProblem> {
    let (service, group) = tokio::time::timeout(cfg.timeout(), start(cfg, secrets, tokens))
        .await
        .map_err(|_| McpProblem::Timeout)?
        .map_err(|problem| match problem {
            McpProblem::NotMcp if is_sse(cfg) => McpProblem::OldAddress,
            problem => problem,
        })?;
    let mut connection = Connection {
        peer: service.peer().clone(),
        tools: Vec::new(),
        service: tokio::sync::Mutex::new(Some(service)),
        group,
        closed: AtomicBool::new(false),
    };
    let tools = tokio::time::timeout(cfg.timeout(), list_tools(&connection.peer)).await;
    match tools {
        Ok(Ok(tools)) => {
            connection.tools = tools;
            Ok(connection)
        }
        failed => {
            connection.close().await;
            Err(if failed.is_err() {
                McpProblem::Timeout
            } else {
                McpProblem::NotMcp
            })
        }
    }
}

/// Whether the address is for the older way to connect, over server-sent
/// events alone, whose addresses end in `/sse`. Services that had one serve
/// `/mcp` in its place.
fn is_sse(cfg: &McpServerConfig) -> bool {
    let McpTransport::StreamableHttp { url, .. } = &cfg.transport else {
        return false;
    };
    let path = url.split(['?', '#']).next().unwrap_or_default();
    path.trim_end_matches('/').ends_with("/sse")
}

async fn list_tools(peer: &Peer<RoleClient>) -> Result<Vec<Tool>, rmcp::ServiceError> {
    let mut tools: Vec<Tool> = Vec::new();
    let mut cursor = None;
    for _ in 0..MAX_PAGES {
        let page = peer
            .list_tools(Some(
                PaginatedRequestParams::default().with_cursor(cursor.take()),
            ))
            .await?;
        tools.extend(
            page.tools
                .into_iter()
                .filter(|tool| valid_tool_name(&tool.name)),
        );
        cursor = page.next_cursor;
        if cursor.is_none() || tools.len() >= MAX_TOOLS {
            break;
        }
    }
    tools.truncate(MAX_TOOLS);
    let mut seen = std::collections::HashSet::new();
    tools.retain(|tool| seen.insert(tool.name.to_string()));
    Ok(tools)
}

/// Whether Noura takes `name` as a tool's name. The name reaches the
/// approval sheet, so it holds no space, no quote and nothing that hides
/// or turns text around.
fn valid_tool_name(name: &str) -> bool {
    (1..=128).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-./".contains(&byte))
}

async fn start(
    cfg: &McpServerConfig,
    secrets: &Secrets,
    tokens: Tokens,
) -> Result<(RunningService<RoleClient, ()>, Option<Group>), McpProblem> {
    match &cfg.transport {
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        McpTransport::Stdio {
            command,
            args,
            env_keys,
        } => {
            use process_wrap::tokio::CommandWrap;
            use rmcp::transport::TokioChildProcess;

            // Asking the shell can take a moment, off the async threads.
            let named = command.clone();
            let (program, path) = tokio::task::spawn_blocking(move || {
                programs::wait();
                (programs::find(&named), programs::search_path())
            })
            .await
            .map_err(|_| McpProblem::NotStarted)?;
            let program = program.ok_or(McpProblem::NoProgram)?;
            let mut cmd = tokio::process::Command::new(program);
            cmd.args(args.iter().map(|arg| setup::filled(arg, secrets)));
            cmd.env_clear();
            cmd.envs(std::env::vars_os().filter(|(name, _)| name.to_str().is_some_and(passes_on)));
            cmd.env("PATH", path);
            for key in env_keys {
                if let Some(secret) = secrets.get(key) {
                    cmd.env(key, secret.as_str());
                }
            }
            if let Some(home) = programs::home() {
                cmd.current_dir(home);
            }
            let mut cmd = CommandWrap::from(cmd);
            cmd.wrap(process_wrap::tokio::KillOnDrop);
            #[cfg(unix)]
            cmd.wrap(process_wrap::tokio::ProcessGroup::leader());
            // Noura has no console, so a program such as `npx` would open a
            // window for its own.
            #[cfg(windows)]
            cmd.wrap(process_wrap::tokio::CreationFlags(
                windows::Win32::System::Threading::CREATE_NO_WINDOW,
            ))
            .wrap(process_wrap::tokio::JobObject);
            // What a server prints there may hold its keys, so it goes
            // nowhere, Noura's log included.
            let (transport, _) = TokioChildProcess::builder(cmd)
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|_| McpProblem::NotStarted)?;
            let group = transport.id().map(|leader| Group {
                leader,
                ended: AtomicBool::new(false),
            });
            match ().serve(transport).await {
                Ok(service) => Ok((service, group)),
                Err(_) => {
                    if let Some(group) = group {
                        group.end();
                    }
                    Err(McpProblem::NotStarted)
                }
            }
        }
        #[cfg(any(target_os = "ios", target_os = "android"))]
        McpTransport::Stdio { .. } => Err(McpProblem::NoProgram),
        McpTransport::StreamableHttp {
            url,
            header_keys,
            oauth,
        } => {
            let url = setup::filled_url(url, secrets);
            let mut config = StreamableHttpClientTransportConfig::with_uri(url.as_str());
            let mut headers = HashMap::new();
            for key in header_keys {
                if let Some(secret) = secrets.get(key)
                    && let (Ok(name), Ok(mut value)) = (
                        reqwest::header::HeaderName::from_bytes(key.as_bytes()),
                        reqwest::header::HeaderValue::from_str(secret.as_str()),
                    )
                {
                    value.set_sensitive(true);
                    headers.insert(name, value);
                }
            }
            if !headers.is_empty() {
                config = config.custom_headers(headers);
            }
            let client = client(cfg.timeout()).map_err(|_| McpProblem::Unreachable)?;
            if oauth.is_some() {
                let manager = signin::signed_in(&url, tokens).await?;
                let client = AuthClient::new(client, manager);
                let transport = StreamableHttpClientTransport::with_client(client, config);
                let service =
                    ().serve(transport)
                        .await
                        .map_err(|error| match problem_of(&error) {
                            McpProblem::KeyRefused => McpProblem::NeedsSignIn,
                            problem => problem,
                        })?;
                return Ok((service, None));
            }
            let transport = StreamableHttpClientTransport::with_client(client, config);
            let service =
                ().serve(transport)
                    .await
                    .map_err(|error| match problem_of(&error) {
                        McpProblem::KeyRefused if secrets.is_empty() => McpProblem::NeedsKey,
                        problem => problem,
                    })?;
            Ok((service, None))
        }
    }
}

/// The HTTP client for one server. It follows a redirect only to the same
/// scheme, host and port, and only the kinds that repeat the request as it
/// was: any other would send the server's keys, or what the AI wrote, to
/// a place you didn't add.
fn client(timeout: Duration) -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(timeout)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let same = attempt
                .previous()
                .first()
                .is_some_and(|first| first.origin() == attempt.url().origin());
            let repeats = matches!(attempt.status().as_u16(), 307 | 308);
            if same && repeats && attempt.previous().len() <= REDIRECTS {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
}

/// What stopped the connection to a remote server, without its words: a
/// server can put anything in them.
fn problem_of(error: &ClientInitializeError) -> McpProblem {
    let ClientInitializeError::TransportError { error, .. } = error else {
        return McpProblem::NotMcp;
    };
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(error.error.as_ref());
    while let Some(error) = source {
        if let Some(error) = error.downcast_ref::<StreamableHttpError<reqwest::Error>>() {
            return http_problem(error);
        }
        source = error.source();
    }
    McpProblem::Unreachable
}

fn http_problem(error: &StreamableHttpError<reqwest::Error>) -> McpProblem {
    match error {
        StreamableHttpError::AuthRequired(_) => McpProblem::KeyRefused,
        StreamableHttpError::InsufficientScope(_) => McpProblem::KeyRefused,
        StreamableHttpError::Auth(_) => McpProblem::Unreachable,
        StreamableHttpError::HttpStatus(_) => McpProblem::Busy,
        StreamableHttpError::Client(error) => match error.status().map(|code| code.as_u16()) {
            Some(401 | 403) => McpProblem::KeyRefused,
            Some(_) => McpProblem::NotMcp,
            None if error.is_timeout() => McpProblem::Timeout,
            None => McpProblem::Unreachable,
        },
        // rmcp words a status without a challenge as `HTTP 401 ...`, and
        // offers nothing else to tell it by.
        StreamableHttpError::UnexpectedServerResponse(words) => {
            let status = words
                .strip_prefix("HTTP ")
                .and_then(|rest| rest.get(..3))
                .and_then(|code| code.parse::<u16>().ok());
            match status {
                Some(401 | 403) => McpProblem::KeyRefused,
                Some(300..=399) => McpProblem::Moved,
                _ => McpProblem::NotMcp,
            }
        }
        _ => McpProblem::NotMcp,
    }
}

/// Whether a local server gets this variable of Noura's own environment.
/// The rest stays with Noura, since it may hold keys that aren't the
/// server's.
#[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
fn passes_on(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.starts_with("LC_")
        || upper.starts_with("XDG_")
        || matches!(
            upper.as_str(),
            "HOME"
                | "USER"
                | "LOGNAME"
                | "SHELL"
                | "LANG"
                | "LANGUAGE"
                | "TERM"
                | "TMPDIR"
                | "TEMP"
                | "TMP"
                | "TZ"
                | "DISPLAY"
                | "WAYLAND_DISPLAY"
                | "DBUS_SESSION_BUS_ADDRESS"
                | "SSH_AUTH_SOCK"
                | "HTTP_PROXY"
                | "HTTPS_PROXY"
                | "ALL_PROXY"
                | "NO_PROXY"
                | "SSL_CERT_FILE"
                | "SSL_CERT_DIR"
                | "NODE_EXTRA_CA_CERTS"
                | "SYSTEMROOT"
                | "SYSTEMDRIVE"
                | "WINDIR"
                | "COMSPEC"
                | "PATHEXT"
                | "USERPROFILE"
                | "USERNAME"
                | "HOMEDRIVE"
                | "HOMEPATH"
                | "APPDATA"
                | "LOCALAPPDATA"
                | "PROGRAMDATA"
                | "PROGRAMFILES"
                | "PROGRAMFILES(X86)"
                | "PROCESSOR_ARCHITECTURE"
        )
}
