//! Signing in to a remote MCP server in the browser, as the MCP
//! authorization specification describes it. rmcp finds the sign-in,
//! registers Noura and trades the code with PKCE. Noura opens the browser,
//! waits for it on `127.0.0.1`, and keeps the tokens in the keychain only.

use std::{sync::Arc, time::Duration};

use local_core::CredentialStore as Keychain;
use rmcp::transport::auth::{
    AuthError, AuthorizationManager, AuthorizationMetadata, AuthorizationRequest,
    AuthorizationSession, CredentialRefreshGuard, CredentialStore, StoredCredentials,
};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
};
use url::Url;
use zeroize::Zeroizing;

use super::{McpProblem, is_loopback_host};
use crate::i18n::Lang;

/// The keychain's name for what a sign-in gives.
/// It has a space, so no header or variable takes the same name.
pub(super) const SIGN_IN: &str = "sign in";
/// How long the browser has to come back.
const PATIENCE: Duration = Duration::from_secs(5 * 60);
/// How long the server has to say how to sign in, and to give the tokens.
const SERVER_PATIENCE: Duration = Duration::from_secs(60);
/// How long a connection to the callback has to send its request.
const REQUEST_PATIENCE: Duration = Duration::from_secs(5);
const CALLBACK_PATH: &str = "/callback";
/// The most connections to the callback read at once.
const MAX_CONNECTIONS: usize = 16;

/// Where rmcp reads and writes one server's tokens.
#[derive(Clone)]
pub(super) struct Tokens {
    /// The keychain and the entry in it, or none before Noura keeps them.
    kept: Option<(Arc<dyn Keychain>, String)>,
    held: Arc<parking_lot::Mutex<Option<Zeroizing<String>>>>,
    /// One refresh at a time: a server may take each refresh token once.
    refreshing: Arc<tokio::sync::Mutex<()>>,
}

impl Tokens {
    pub(super) fn in_memory(value: Option<Zeroizing<String>>) -> Self {
        Self {
            kept: None,
            held: Arc::new(parking_lot::Mutex::new(value)),
            refreshing: Arc::default(),
        }
    }

    pub(super) fn in_keychain(keychain: Arc<dyn Keychain>, entry: String) -> Self {
        Self {
            kept: Some((keychain, entry)),
            ..Self::in_memory(None)
        }
    }

    pub(super) fn value(&self) -> Option<Zeroizing<String>> {
        match &self.kept {
            Some((keychain, entry)) => keychain
                .get_optional(entry)
                .ok()
                .flatten()
                .map(Zeroizing::new),
            None => self.held.lock().clone(),
        }
    }
}

#[async_trait::async_trait]
impl CredentialStore for Tokens {
    async fn load(&self) -> Result<Option<StoredCredentials>, AuthError> {
        Ok(self
            .value()
            .and_then(|value| serde_json::from_str(&value).ok()))
    }

    async fn save(&self, credentials: StoredCredentials) -> Result<(), AuthError> {
        let failed = || AuthError::CredentialStoreError("the tokens weren't kept".to_owned());
        let value = Zeroizing::new(serde_json::to_string(&credentials).map_err(|_| failed())?);
        match &self.kept {
            // Gone from the keychain, you removed the server meanwhile.
            Some(_) if self.value().is_none() => Ok(()),
            Some((keychain, entry)) => keychain.set(entry, &value).map_err(|_| failed()),
            None => {
                *self.held.lock() = Some(value);
                Ok(())
            }
        }
    }

    async fn clear(&self) -> Result<(), AuthError> {
        match &self.kept {
            Some((keychain, entry)) => {
                let _ = keychain.delete(entry);
            }
            None => *self.held.lock() = None,
        }
        Ok(())
    }

    async fn acquire_refresh_guard(&self) -> Result<Option<CredentialRefreshGuard>, AuthError> {
        let guard = self.refreshing.clone().lock_owned().await;
        Ok(Some(CredentialRefreshGuard::new(guard)))
    }
}

/// Whether Noura sends a code or a token to `address`, or opens it: only
/// over https, or on this computer when the server is on it too.
fn safe(address: &str, server: &Url) -> bool {
    let local = |url: &Url| is_loopback_host(url.host_str());
    Url::parse(address).is_ok_and(|url| match url.scheme() {
        "https" => true,
        "http" => local(&url) && local(server),
        _ => false,
    })
}

/// Where a server signs people in.
struct Found {
    manager: AuthorizationManager,
    /// It lets Noura register itself.
    registers: bool,
}

/// A manager for the server at `url` that knows where to sign in, or none
/// when the server doesn't say or names an unsafe place.
async fn manager(url: &str, tokens: Tokens) -> Result<Option<Found>, McpProblem> {
    let unreachable = |_| McpProblem::Unreachable;
    let server = Url::parse(url).map_err(|_| McpProblem::NotMcp)?;
    let mut manager = AuthorizationManager::new(server.clone())
        .await
        .map_err(unreachable)?;
    let found = tokio::time::timeout(SERVER_PATIENCE, manager.resolve_metadata())
        .await
        .map_err(|_| McpProblem::Timeout)?;
    let Ok(found) = found else {
        return Ok(None);
    };
    let AuthorizationMetadata {
        authorization_endpoint,
        token_endpoint,
        registration_endpoint,
        ..
    } = &found.metadata;
    let places = [authorization_endpoint, token_endpoint]
        .into_iter()
        .chain(registration_endpoint);
    if !found.source.is_discovered() || !places.into_iter().all(|place| safe(place, &server)) {
        return Ok(None);
    }
    let registers = registration_endpoint.is_some();
    manager.set_metadata(found.metadata);
    manager.set_credential_store(tokens);
    Ok(Some(Found { manager, registers }))
}

/// Whether the server at `url` offers a sign-in that Noura can use.
pub(super) async fn offered(url: &str) -> bool {
    matches!(
        manager(url, Tokens::in_memory(None)).await,
        Ok(Some(Found {
            registers: true,
            ..
        }))
    )
}

/// A manager that adds the tokens of an earlier sign-in to each request
/// and refreshes them.
pub(super) async fn signed_in(
    url: &str,
    tokens: Tokens,
) -> Result<AuthorizationManager, McpProblem> {
    let Found { mut manager, .. } = manager(url, tokens).await?.ok_or(McpProblem::NeedsSignIn)?;
    match manager.initialize_from_store().await {
        Ok(true) => Ok(manager),
        _ => Err(McpProblem::NeedsSignIn),
    }
}

/// Sign in to the server at `url` in the browser that `open` opens, and
/// give what the keychain keeps.
pub(super) async fn sign_in(
    url: &str,
    lang: Lang,
    open: impl FnOnce(&str) -> bool,
) -> Result<Zeroizing<String>, McpProblem> {
    let tokens = Tokens::in_memory(None);
    let Found { manager, .. } = manager(url, tokens.clone())
        .await?
        .filter(|found| found.registers)
        .ok_or(McpProblem::NoSignIn)?;
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|_| McpProblem::SignInFailed)?;
    let port = listener
        .local_addr()
        .map_err(|_| McpProblem::SignInFailed)?
        .port();
    let request = AuthorizationRequest::new(format!("http://127.0.0.1:{port}{CALLBACK_PATH}"))
        .with_client_name("Noura");
    let session =
        tokio::time::timeout(SERVER_PATIENCE, AuthorizationSession::new(manager, request))
            .await
            .map_err(|_| McpProblem::Timeout)?
            // Its words come from the server, so none reach you or the log.
            .map_err(|_| McpProblem::NoSignIn)?;
    let address = session.get_authorization_url();
    let state = Url::parse(address)
        .ok()
        .and_then(|url| {
            url.query_pairs()
                .find(|(name, _)| name == "state")
                .map(|(_, value)| value.into_owned())
        })
        .filter(|state| !state.is_empty())
        .ok_or(McpProblem::NoSignIn)?;
    if !open(address) {
        return Err(McpProblem::SignInFailed);
    }
    let (mut browser, target) =
        tokio::time::timeout(PATIENCE, wait_for_callback(&listener, &state, lang))
            .await
            .map_err(|_| McpProblem::SignInFailed)?;
    let callback = format!("http://127.0.0.1:{port}{target}");
    let traded =
        tokio::time::timeout(SERVER_PATIENCE, session.handle_callback_url(&callback)).await;
    let value = matches!(traded, Ok(Ok(_)))
        .then(|| tokens.value())
        .flatten();
    respond(&mut browser, 200, page(value.is_some(), lang)).await;
    value.ok_or(McpProblem::SignInFailed)
}

/// The words of the browser's page once it comes back.
fn page(done: bool, lang: Lang) -> &'static str {
    if done {
        lang.pick(
            "Signed in. You can close this tab.",
            "Connexion réussie. Vous pouvez fermer cet onglet.",
            "Sesión iniciada. Puedes cerrar esta pestaña.",
        )
    } else {
        lang.pick(
            "Sign-in didn't finish. Go back to Noura to try again.",
            "La connexion n'a pas abouti. Retournez dans Noura pour réessayer.",
            "No se completó el inicio de sesión. Vuelve a Noura para intentarlo de nuevo.",
        )
    }
}

/// Answer the browser until one request comes back to the callback with
/// this attempt's `state`. A request without it, as any page could make,
/// changes nothing, and one that stays silent holds up no other.
async fn wait_for_callback(listener: &TcpListener, state: &str, lang: Lang) -> (TcpStream, String) {
    let mut reading = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept(), if reading.len() < MAX_CONNECTIONS => {
                if let Ok((socket, _)) = accepted {
                    reading.spawn(read_request(socket));
                }
            }
            Some(read) = reading.join_next(), if !reading.is_empty() => {
                let Ok(Some((mut socket, target))) = read else {
                    continue;
                };
                if is_callback(&target, state) {
                    return (socket, target);
                }
                respond(&mut socket, 404, page(false, lang)).await;
            }
        }
    }
}

fn is_callback(target: &str, state: &str) -> bool {
    target
        .strip_prefix(CALLBACK_PATH)
        .and_then(|rest| rest.strip_prefix('?'))
        .is_some_and(|query| {
            url::form_urlencoded::parse(query.as_bytes())
                .any(|(name, value)| name == "state" && value == state)
        })
}

/// The connection and the target of the GET it sent, or nothing when it
/// sends none in time.
async fn read_request(mut socket: TcpStream) -> Option<(TcpStream, String)> {
    let mut bytes = Vec::new();
    let read = async {
        let mut chunk = [0_u8; 2048];
        while !bytes.windows(4).any(|window| window == b"\r\n\r\n") {
            let read = socket.read(&mut chunk).await.ok()?;
            if read == 0 || bytes.len() > 16 * 1024 {
                return None;
            }
            bytes.extend_from_slice(&chunk[..read]);
        }
        Some(())
    };
    tokio::time::timeout(REQUEST_PATIENCE, read).await.ok()??;
    let head = String::from_utf8_lossy(&bytes);
    let mut parts = head.lines().next()?.split(' ');
    (parts.next()? == "GET").then_some(())?;
    let target = parts.next()?.to_owned();
    Some((socket, target))
}

async fn respond(socket: &mut TcpStream, status: u16, words: &str) {
    let response = format!(
        "HTTP/1.1 {status} \r\ncontent-type: text/plain; charset=utf-8\r\n\
         referrer-policy: no-referrer\r\nx-content-type-options: nosniff\r\n\
         cache-control: no-store\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{words}",
        words.len()
    );
    let _ = tokio::time::timeout(REQUEST_PATIENCE, async {
        let _ = socket.write_all(response.as_bytes()).await;
        let _ = socket.shutdown().await;
    })
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_tokens_go_over_https_or_stay_on_this_computer() {
        let far = Url::parse("https://example.com/mcp").unwrap();
        let near = Url::parse("http://127.0.0.1:9000/mcp").unwrap();
        assert!(safe("https://login.example.com/token", &far));
        assert!(safe("http://127.0.0.1:9000/token", &near));
        for address in [
            "http://127.0.0.1:9000/token",
            "http://login.example.com/token",
            "file:///Applications/Calculator.app",
            "javascript:alert(1)",
            "",
        ] {
            assert!(!safe(address, &far), "{address}");
        }
    }

    #[test]
    fn only_this_attempts_callback_counts() {
        assert!(is_callback("/callback?code=a&state=s1", "s1"));
        for target in [
            "/callback?code=a&state=s2",
            "/callback?code=a",
            "/callbacks?state=s1",
            "/?state=s1",
        ] {
            assert!(!is_callback(target, "s1"), "{target}");
        }
    }
}
