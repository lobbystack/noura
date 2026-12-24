//! Opens and closes the connection to one MCP server. A remote server's
//! redirects never leave its origin, so its keys don't either. A local
//! server starts in a process group of its own, which goes as a whole.

use std::{
    collections::HashMap,
    path::PathBuf,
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

    /// Close the connection, and end a local server with everything it
    /// started. Calls still waiting on it fail.
    pub(super) async fn close(&self) {
        self.closed.store(true, Ordering::Release);
        if let Some(mut service) = self.service.lock().await.take() {
            let _ = service.close_with_timeout(CLOSE_WAIT).await;
        }
        if let Some(group) = &self.group {
            group.end();
        }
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
        if self.ended.swap(true, Ordering::AcqRel) {
            return;
        }
        // On Windows the job object ends them as the transport drops.
        #[cfg(unix)]
        if let Some(leader) = i32::try_from(self.leader)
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
        .map_err(|_| McpProblem::Timeout)??;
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

            let program = find_program(command).ok_or(McpProblem::NoProgram)?;
            let mut cmd = tokio::process::Command::new(program);
            cmd.args(args.iter().map(|arg| setup::filled(arg, secrets)));
            cmd.env_clear();
            cmd.envs(std::env::vars_os().filter(|(name, _)| name.to_str().is_some_and(passes_on)));
            cmd.env("PATH", search_path());
            for key in env_keys {
                if let Some(secret) = secrets.get(key) {
                    cmd.env(key, secret.as_str());
                }
            }
            if let Some(home) = home() {
                cmd.current_dir(home);
            }
            let mut cmd = CommandWrap::from(cmd);
            cmd.wrap(process_wrap::tokio::KillOnDrop);
            #[cfg(unix)]
            cmd.wrap(process_wrap::tokio::ProcessGroup::leader());
            #[cfg(windows)]
            cmd.wrap(process_wrap::tokio::JobObject);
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

pub(super) fn home() -> Option<PathBuf> {
    Some(directories::UserDirs::new()?.home_dir().to_owned())
}

/// Where Noura looks for a local server's program: its own `PATH`, then
/// the folders where people install such programs. An app opened from the
/// Dock or a menu gets a `PATH` without them.
fn search_folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    if let Some(home) = home() {
        for folder in [
            ".local/bin",
            ".cargo/bin",
            ".bun/bin",
            ".deno/bin",
            ".volta/bin",
            ".local/share/mise/shims",
            ".asdf/shims",
        ] {
            folders.push(home.join(folder));
        }
        // nvm keeps each version in a folder of its own: the newest first.
        let mut versions: Vec<(Vec<u64>, PathBuf)> =
            std::fs::read_dir(home.join(".nvm/versions/node"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let version = name
                        .trim_start_matches('v')
                        .split('.')
                        .map(|part| part.parse().unwrap_or(0))
                        .collect();
                    (version, entry.path().join("bin"))
                })
                .collect();
        versions.sort_by(|a, b| b.0.cmp(&a.0));
        folders.extend(versions.into_iter().map(|(_, folder)| folder));
    }
    if cfg!(target_os = "macos") {
        folders.push("/opt/homebrew/bin".into());
    }
    if cfg!(unix) {
        folders.push("/usr/local/bin".into());
        folders.push("/usr/bin".into());
        folders.push("/bin".into());
    }
    // A relative folder would run whatever the current folder holds.
    folders.retain(|folder| folder.is_absolute());
    let mut seen = std::collections::HashSet::new();
    folders.retain(|folder| seen.insert(folder.clone()));
    folders
}

fn search_path() -> std::ffi::OsString {
    std::env::join_paths(search_folders()).unwrap_or_default()
}

/// The program that `command` starts, as a full path, or none when this
/// computer has none by that name.
pub(super) fn find_program(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix("~/") {
        return runnable(home()?.join(rest));
    }
    let named = PathBuf::from(command);
    if named.is_absolute() {
        return runnable(named);
    }
    // A name only: `./run` means nothing without a folder to start from.
    if command.contains(['/', '\\']) {
        return None;
    }
    search_folders()
        .into_iter()
        .find_map(|folder| runnable(folder.join(command)))
}

#[cfg(unix)]
fn runnable(path: PathBuf) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let found = std::fs::metadata(&path).ok()?;
    (found.is_file() && found.permissions().mode() & 0o111 != 0).then_some(path)
}

#[cfg(not(unix))]
fn runnable(path: PathBuf) -> Option<PathBuf> {
    if path.is_file() && path.extension().is_some() {
        return Some(path);
    }
    ["exe", "cmd", "bat"].into_iter().find_map(|extension| {
        let mut name = path.clone().into_os_string();
        name.push(".");
        name.push(extension);
        let path = PathBuf::from(name);
        path.is_file().then_some(path)
    })
}
