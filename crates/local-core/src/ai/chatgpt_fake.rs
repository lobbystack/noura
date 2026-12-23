//! A fake of OpenAI's authorization server and Responses API, on this
//! computer, for tests of Sign in with ChatGPT. It holds the token
//! endpoint to OpenAI's documented rules: a code works once, for the
//! client it was issued to (never `dynamic_agent_client`), with the same
//! redirect URI, the resource and the PKCE verifier; a refresh names the
//! issued client and the resource and no scope. It can refuse codes as
//! OpenAI may for a new registration, signs ID tokens with a synthetic
//! test key, rotates refresh tokens, records each request, and answers
//! with one short answer that calls a tool. Its browser follows Noura
//! back to OpenAI when Noura sends it there. It runs on a thread of its
//! own, so sync and async tests share it. Only test builds have it.

use std::{
    collections::HashMap,
    io::{Read, Write},
    net::TcpStream as StdStream,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use super::chatgpt::ChatGptEndpoints;

/// A synthetic RSA key made for these tests. It signs nothing else.
const KEY: &[u8] = include_bytes!("../../tests/fixtures/chatgpt-test-signing-key.pk8");
/// The client ID the fake issues at registration.
pub const CLIENT: &str = "oaiapp_test_client";
/// The account the fake signs you in to.
pub const SUBJECT: &str = "user_test_subject";
pub const EMAIL: &str = "you@example.com";

/// What the fake has seen, and how it answers.
#[derive(Debug, Default, Clone)]
pub struct FakeState {
    pub issuer: String,
    /// The nonce and PKCE challenge of the sign-in under way.
    pub nonce: String,
    pub challenge: String,
    /// The ID token's `audience`, `nonce` or `signature` to get wrong.
    pub wrong: Option<&'static str>,
    /// The scopes the token response grants.
    pub scope: String,
    /// The refresh token the fake accepts now, and each one it used.
    pub refresh: String,
    pub used: Vec<String>,
    pub refreshes: usize,
    /// The access token the fake accepts now, and how many it issued.
    pub access: String,
    pub issued: usize,
    /// How long each access token lasts, in seconds.
    pub expires_in: u64,
    /// Refuse every refresh, as after you disconnect the app in ChatGPT.
    pub refuse_refresh: bool,
    /// Whether the answer calls `add_task` after its text.
    pub tool_call: bool,
    /// Whether the answer starts with a summary of its thinking, in two
    /// parts.
    pub thinks: bool,
    /// Each revocation: the token and the client ID.
    pub revoked: Vec<(String, String)>,
    /// Each Responses request: its Authorization header and its body.
    pub responses: Vec<(String, Value)>,
    /// The query of each authorization the browser opened, in order.
    pub authorizations: Vec<HashMap<String, String>>,
    /// The fields of each code exchange and each refresh, in order.
    pub exchanges: Vec<HashMap<String, String>>,
    pub refresh_requests: Vec<HashMap<String, String>>,
    /// How many of the next code exchanges to refuse with
    /// `invalid_grant`, as OpenAI can for a new registration.
    pub refuse_codes: usize,
    /// The codes issued and not yet used, with what each was issued for.
    pub pending: HashMap<String, Pending>,
}

/// What an authorization code was issued for: OpenAI exchanges it only for
/// the same client, redirect URI and PKCE verifier, once.
#[derive(Debug, Clone)]
pub struct Pending {
    pub client: String,
    pub redirect: String,
    pub challenge: String,
    pub nonce: String,
}

/// What the browser saw at the end of a sign-in.
#[derive(Debug, Clone)]
pub struct Visit {
    pub status: u16,
    pub body: String,
    pub location: Option<String>,
}

/// The fake, running.
pub struct FakeOpenAi {
    pub endpoints: ChatGptEndpoints,
    state: Arc<Mutex<FakeState>>,
}

impl FakeOpenAi {
    /// Start the fake on a port of this computer.
    pub fn start() -> Self {
        let (ready, port) = std::sync::mpsc::channel();
        let state = Arc::new(Mutex::new(FakeState {
            scope: "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct"
                .into(),
            expires_in: 3600,
            ..FakeState::default()
        }));
        let shared = state.clone();
        std::thread::Builder::new()
            .name("fake-openai".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("a runtime for the fake");
                runtime.block_on(async move {
                    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
                    let _ = ready.send(listener.local_addr().expect("an address"));
                    loop {
                        let Ok((socket, _)) = listener.accept().await else {
                            return;
                        };
                        let state = shared.clone();
                        tokio::spawn(async move { serve(socket, state).await });
                    }
                });
            })
            .expect("the fake's thread");
        let address = port.recv().expect("the fake's address");
        let base = format!("http://{address}");
        state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .issuer
            .clone_from(&base);
        Self {
            endpoints: ChatGptEndpoints {
                issuer: base.clone(),
                api: format!("{base}/v1"),
            },
            state,
        }
    }

    /// What the fake has seen, and its answers to change.
    pub fn state(&self) -> MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Act as the browser for the sign-in at `url`: send a forged callback
    /// with another state first, then come back with a code, following
    /// Noura back to OpenAI when it sends the browser there again. Returns
    /// the status of the last page.
    pub fn come_back(&self, url: &str) -> u16 {
        self.browse(url).status
    }

    /// [`Self::come_back`], with the last page the browser showed.
    pub fn browse(&self, url: &str) -> Visit {
        let mut url = url.to_owned();
        for _ in 0..4 {
            let visit = self.authorize(&url);
            match &visit.location {
                Some(next) if next.starts_with(&self.endpoints.issuer) => url.clone_from(next),
                _ => return visit,
            }
        }
        panic!("Noura sent the browser back to OpenAI too many times");
    }

    /// OpenAI's authorization at `url`, as the browser sees it: a new
    /// registration issues the client and names it in the callback; a
    /// sign-in again with an issued client leaves it out, as OpenAI may.
    fn authorize(&self, url: &str) -> Visit {
        let asked = query(url);
        let redirect = asked.get("redirect_uri").cloned().unwrap_or_default();
        let registering =
            asked.get("client_id").map(String::as_str) == Some("dynamic_agent_client");
        let code = {
            let mut state = self.state();
            state.authorizations.push(asked.clone());
            state.nonce = asked.get("nonce").cloned().unwrap_or_default();
            state.challenge = asked.get("code_challenge").cloned().unwrap_or_default();
            let code = format!("code_{}", state.authorizations.len());
            let pending = Pending {
                client: if registering {
                    CLIENT.to_owned()
                } else {
                    asked.get("client_id").cloned().unwrap_or_default()
                },
                redirect: redirect.clone(),
                challenge: state.challenge.clone(),
                nonce: state.nonce.clone(),
            };
            state.pending.insert(code.clone(), pending);
            code
        };
        let forged = get(&format!(
            "{redirect}?code=code_evil&state=forged&client_id=oaiapp_evil"
        ));
        assert_eq!(forged.status, 400, "a forged callback must fail");
        let client = if registering {
            format!("&client_id={CLIENT}")
        } else {
            String::new()
        };
        get(&format!(
            "{redirect}?code={code}&state={}{client}\
             &scope=chatgpt.tokens.use.direct+email+offline_access+openid+profile+resource.invoke",
            asked.get("state").cloned().unwrap_or_default()
        ))
    }

    /// Act as the browser when you decline: come back with
    /// `access_denied`.
    pub fn decline(&self, url: &str) -> u16 {
        self.decline_page(url).status
    }

    /// [`Self::decline`], with the page the browser showed.
    pub fn decline_page(&self, url: &str) -> Visit {
        let asked = query(url);
        get(&format!(
            "{}?error=access_denied&state={}",
            asked.get("redirect_uri").cloned().unwrap_or_default(),
            asked.get("state").cloned().unwrap_or_default()
        ))
    }
}

/// The query of the address Noura opens in the browser.
pub fn query(url: &str) -> HashMap<String, String> {
    form(url.split_once('?').map_or("", |(_, query)| query))
}

/// A GET to `url` on this computer, as a browser sends it.
fn get(url: &str) -> Visit {
    let failed = Visit {
        status: 0,
        body: String::new(),
        location: None,
    };
    let Ok(parsed) = url::Url::parse(url) else {
        return failed;
    };
    let address = format!(
        "{}:{}",
        parsed.host_str().unwrap_or("127.0.0.1"),
        parsed.port().unwrap_or(80)
    );
    let Ok(mut stream) = StdStream::connect(address) else {
        return failed;
    };
    let target = match parsed.query() {
        Some(query) => format!("{}?{query}", parsed.path()),
        None => parsed.path().to_owned(),
    };
    let request = format!("GET {target} HTTP/1.1\r\nhost: 127.0.0.1\r\nconnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return failed;
    }
    let mut response = String::new();
    let _ = stream.read_to_string(&mut response);
    let (head, body) = response.split_once("\r\n\r\n").unwrap_or((&response, ""));
    Visit {
        status: head
            .split(' ')
            .nth(1)
            .and_then(|status| status.parse().ok())
            .unwrap_or(0),
        body: body.to_owned(),
        location: head.lines().find_map(|line| {
            line.split_once(':')
                .filter(|(name, _)| name.eq_ignore_ascii_case("location"))
                .map(|(_, value)| value.trim().to_owned())
        }),
    }
}

fn form(body: &str) -> HashMap<String, String> {
    url::form_urlencoded::parse(body.as_bytes())
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect()
}

async fn serve(mut socket: TcpStream, state: Arc<Mutex<FakeState>>) {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            break end;
        }
        match socket.read(&mut chunk).await {
            Ok(0) | Err(_) => return,
            Ok(read) => bytes.extend_from_slice(&chunk[..read]),
        }
    };
    let head = String::from_utf8_lossy(&bytes[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or_default().to_owned();
    let headers: HashMap<String, String> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_lowercase(), value.trim().to_owned()))
        .collect();
    let length: usize = headers
        .get("content-length")
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);
    while bytes.len() < head_end + 4 + length {
        match socket.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(read) => bytes.extend_from_slice(&chunk[..read]),
        }
    }
    let body = String::from_utf8_lossy(&bytes[head_end + 4..]).to_string();
    let mut parts = request_line.split(' ');
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let (status, content_type, answer) = {
        let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
        route(method, path, &headers, &body, &mut state)
    };
    let response = format!(
        "HTTP/1.1 {status}\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\n\
         connection: close\r\n\r\n{answer}",
        answer.len()
    );
    let _ = socket.write_all(response.as_bytes()).await;
    let _ = socket.shutdown().await;
}

fn route(
    method: &str,
    path: &str,
    headers: &HashMap<String, String>,
    body: &str,
    fake: &mut FakeState,
) -> (&'static str, &'static str, String) {
    let json_type = "application/json";
    let refuse = |error: &str| {
        (
            "400 Bad Request",
            json_type,
            json!({ "error": error }).to_string(),
        )
    };
    match (method, path) {
        ("GET", "/.well-known/openid-configuration") => (
            "200 OK",
            json_type,
            json!({
                "issuer": fake.issuer,
                "jwks_uri": format!("{}/jwks", fake.issuer),
                "revocation_endpoint": format!("{}/revoke", fake.issuer),
            })
            .to_string(),
        ),
        ("GET", "/jwks") => ("200 OK", json_type, jwks().to_string()),
        ("POST", "/api/accounts/oauth/token") => {
            let fields = form(body);
            match fields.get("grant_type").map(String::as_str) {
                Some("authorization_code") => {
                    fake.exchanges.push(fields.clone());
                    // Each code works once, and only as OpenAI documents:
                    // the issued client, never `dynamic_agent_client`, the
                    // same redirect URI, the resource and the PKCE verifier.
                    let Some(pending) = fields
                        .get("code")
                        .and_then(|code| fake.pending.remove(code))
                    else {
                        return refuse("invalid_grant");
                    };
                    let verifier = fields.get("code_verifier").cloned().unwrap_or_default();
                    let challenge = URL_SAFE_NO_PAD.encode(ring::digest::digest(
                        &ring::digest::SHA256,
                        verifier.as_bytes(),
                    ));
                    let client = fields.get("client_id").map(String::as_str);
                    if client == Some("dynamic_agent_client")
                        || client != Some(pending.client.as_str())
                    {
                        return refuse("invalid_client");
                    }
                    let good = fields.get("redirect_uri") == Some(&pending.redirect)
                        && fields.get("resource").map(String::as_str)
                            == Some("https://api.openai.com/v1")
                        && !fields.contains_key("client_secret")
                        && challenge == pending.challenge;
                    if !good {
                        return refuse("invalid_grant");
                    }
                    if fake.refuse_codes > 0 {
                        fake.refuse_codes -= 1;
                        return refuse("invalid_grant");
                    }
                    let id_token = id_token(fake, &pending.client, &pending.nonce);
                    (
                        "200 OK",
                        json_type,
                        tokens(fake, Some(id_token)).to_string(),
                    )
                }
                Some("refresh_token") => {
                    fake.refreshes += 1;
                    fake.refresh_requests.push(fields.clone());
                    if fields.get("client_id").map(String::as_str) != Some(CLIENT) {
                        return refuse("invalid_client");
                    }
                    if fields.get("resource").map(String::as_str)
                        != Some("https://api.openai.com/v1")
                        || fields.contains_key("scope")
                    {
                        return refuse("invalid_request");
                    }
                    let given = fields.get("refresh_token").cloned().unwrap_or_default();
                    if fake.used.contains(&given) {
                        return refuse("refresh_token_reused");
                    }
                    if fake.refuse_refresh || given != fake.refresh {
                        return refuse("invalid_grant");
                    }
                    fake.used.push(given);
                    ("200 OK", json_type, tokens(fake, None).to_string())
                }
                _ => refuse("unsupported_grant_type"),
            }
        }
        ("POST", "/revoke") => {
            let fields = form(body);
            if fields.get("client_id").map(String::as_str) != Some(CLIENT) {
                return refuse("invalid_client");
            }
            fake.revoked.push((
                fields.get("token").cloned().unwrap_or_default(),
                fields.get("client_id").cloned().unwrap_or_default(),
            ));
            ("200 OK", "text/plain", String::new())
        }
        ("GET", "/v1/models") => (
            "200 OK",
            json_type,
            json!({ "models": [
                { "slug": "gpt-6.2-sol", "display_name": "GPT-6.2 Sol", "visibility": "list" },
                { "slug": "internal", "display_name": "Internal", "visibility": "hide" },
            ] })
            .to_string(),
        ),
        ("POST", "/v1/responses") => {
            let authorization = headers.get("authorization").cloned().unwrap_or_default();
            let body: Value = serde_json::from_str(body).unwrap_or(Value::Null);
            fake.responses.push((authorization.clone(), body));
            if authorization != format!("Bearer {}", fake.access) {
                return (
                    "401 Unauthorized",
                    json_type,
                    json!({ "error": { "code": "invalid_api_key", "message": "x" } }).to_string(),
                );
            }
            (
                "200 OK",
                "text/event-stream",
                answer_events(fake.tool_call, fake.thinks),
            )
        }
        _ => ("404 Not Found", "text/plain", String::new()),
    }
}

/// A token response with a new access token and a new refresh token.
fn tokens(fake: &mut FakeState, id_token: Option<String>) -> Value {
    fake.issued += 1;
    fake.access = format!("access_{}", fake.issued);
    fake.refresh = format!("refresh_{}", fake.issued);
    let mut tokens = json!({
        "access_token": fake.access,
        "refresh_token": fake.refresh,
        "token_type": "Bearer",
        "expires_in": fake.expires_in,
        "scope": fake.scope,
        "earliest_refresh_at": 0,
    });
    if let Some(id_token) = id_token {
        tokens["id_token"] = json!(id_token);
    }
    tokens
}

fn key_pair() -> ring::signature::RsaKeyPair {
    ring::signature::RsaKeyPair::from_pkcs8(KEY).expect("the test key")
}

fn jwks() -> Value {
    let public = ring::rsa::PublicKeyComponents::<Vec<u8>>::from(key_pair().public());
    json!({ "keys": [
        { "kty": "RSA", "kid": "other", "n": URL_SAFE_NO_PAD.encode([1u8; 256]), "e": "AQAB" },
        { "kty": "RSA", "kid": "test-key", "alg": "RS256", "use": "sig",
          "n": URL_SAFE_NO_PAD.encode(&public.n), "e": URL_SAFE_NO_PAD.encode(&public.e) },
    ] })
}

/// An ID token signed with the test key, wrong in the way `fake` says.
fn id_token(fake: &FakeState, client: &str, nonce: &str) -> String {
    let header = URL_SAFE_NO_PAD.encode(json!({ "alg": "RS256", "kid": "test-key" }).to_string());
    let now = super::chatgpt::now();
    let audience = if fake.wrong == Some("audience") {
        "oaiapp_someone_else"
    } else {
        client
    };
    let nonce = if fake.wrong == Some("nonce") {
        "another"
    } else {
        nonce
    };
    let claims = json!({
        "iss": fake.issuer,
        "aud": audience,
        "sub": SUBJECT,
        "email": EMAIL,
        "iat": now,
        "exp": now + 3600,
        "nonce": nonce,
    });
    let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
    let signed = format!("{header}.{payload}");
    let key = key_pair();
    let mut signature = vec![0u8; key.public().modulus_len()];
    key.sign(
        &ring::signature::RSA_PKCS1_SHA256,
        &ring::rand::SystemRandom::new(),
        signed.as_bytes(),
        &mut signature,
    )
    .expect("a signature");
    if fake.wrong == Some("signature") {
        signature[10] ^= 0xff;
    }
    format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature))
}

/// One short answer: with `thinks`, a summary of its thinking, then text,
/// then, with `tool_call`, a call to `add_task` in Noura's namespace.
fn answer_events(tool_call: bool, thinks: bool) -> String {
    let mut events = vec![
        json!({ "type": "response.created", "response": { "id": "resp_1", "status": "in_progress" } }),
    ];
    if thinks {
        for (part, words) in ["**Reading**", "**Adding**"].iter().enumerate() {
            events.push(json!({
                "type": "response.reasoning_summary_part.added", "summary_index": part,
                "part": { "type": "summary_text", "text": "" },
            }));
            events.push(json!({
                "type": "response.reasoning_summary_text.delta", "summary_index": part,
                "delta": words,
            }));
        }
    }
    events.extend([
        json!({ "type": "response.output_text.delta", "delta": "Adding " }),
        json!({ "type": "response.output_text.delta", "delta": "it." }),
    ]);
    if tool_call {
        events.push(json!({ "type": "response.output_item.done", "item": {
            "type": "function_call", "call_id": "call_1", "name": "add_task",
            "namespace": "noura", "arguments": "{\"title\":\"Plant\"}",
        } }));
    }
    events.push(json!({ "type": "response.completed", "response": {
        "id": "resp_1", "status": "completed",
        "usage": { "input_tokens": 11, "output_tokens": 7, "total_tokens": 18 },
    } }));
    events
        .iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap_or("message")
            )
        })
        .collect()
}
