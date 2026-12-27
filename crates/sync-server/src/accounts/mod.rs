//! The account pages (§7, §29; ADR 0003): sign-up and sign-in with a
//! passkey or a magic link, more passkeys for a signed-in account, and
//! signing out. The pages are askama templates with plain forms, which
//! work without script for magic links. `account-web`, one WebAssembly
//! module the pages load, runs the passkey ceremonies against the JSON
//! routes under `/account/passkeys/`, and webauthn-rs checks them here.
//!
//! Sign-up accepts only allowlisted emails, and the server answers an
//! allowed and a refused email the same way: it mails a link only to an
//! allowed one, after it answered, so the answer takes no longer for an
//! allowed email. An account works only once its email confirms it: a
//! magic link signs up the email that opens it, and a passkey created at
//! sign-up waits for the link mailed to its email. A passkey sign-up for an
//! email that already has an account adds no passkey: the server mails that
//! email a sign-in link instead, and only a signed-in session adds a
//! passkey. Every page response carries a content security policy that
//! blocks inline scripts, and every form post must come from the server's
//! own origin.

pub mod config;
pub mod lang;
pub mod mail;
mod pages;
pub mod plan;
pub mod signups;

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use askama::Template;
use axum::Router;
use axum::body::Body;
use axum::extract::{Path, RawQuery, Request, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, COOKIE, LOCATION, ORIGIN,
    REFERRER_POLICY, SET_COOKIE, X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use sync_protocol::records::share_token_hash;
use sync_protocol::types::{Id, from_base64url, to_base64url, to_hex};
use sync_store::{Backend, CeremonyKind, PasskeyRow, SignInToken, Store};
use webauthn_rs::prelude::{
    CreationChallengeResponse, DiscoverableAuthentication, DiscoverableKey, Passkey,
    PasskeyRegistration, PublicKeyCredential, RegisterPublicKeyCredential, Uuid,
};
use webauthn_rs::{Webauthn, WebauthnBuilder};

pub use config::{Allowlist, PublicOrigin, normalize_email};
pub use mail::{Mail, MailError, MailTransport, NoMail};

use crate::http::{AppState, InternalCause};

/// The cookie that carries a web session's token.
pub const SESSION_COOKIE: &str = "noura_session";

/// The content security policy of every account page and asset: scripts
/// only from the server's own files, and WebAssembly for account-web, so no
/// inline script runs.
pub const CONTENT_POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; \
     connect-src 'self'; style-src 'self'; font-src 'self'; img-src 'self'; form-action 'self'; \
     base-uri 'none'; frame-ancestors 'none'";

/// The largest body an account route reads.
const MAX_ACCOUNT_BODY: usize = 64 * 1024;

/// The files of the account-web build that the server serves, beside those
/// it embeds.
const BUILT_ASSETS: &[(&str, &str)] = &[
    ("account_web.js", "text/javascript; charset=utf-8"),
    ("account_web_bg.wasm", "application/wasm"),
    ("THIRD_PARTY_NOTICES.txt", "text/plain; charset=utf-8"),
];

/// The mail the account pages send after they answered, so an answer takes
/// as long for an email the server mails as for one it doesn't. Tests wait
/// for the sends to end with [`Deliveries::idle`].
#[derive(Clone, Default)]
pub struct Deliveries(Arc<Running>);

#[derive(Default)]
struct Running {
    count: AtomicUsize,
    idle: tokio::sync::Notify,
}

impl Deliveries {
    fn spawn(&self, delivery: impl Future<Output = ()> + Send + 'static) {
        let running = self.0.clone();
        running.count.fetch_add(1, Ordering::SeqCst);
        tokio::spawn(async move {
            delivery.await;
            if running.count.fetch_sub(1, Ordering::SeqCst) == 1 {
                running.idle.notify_waiters();
            }
        });
    }

    /// Waits until every delivery that started has ended.
    pub async fn idle(&self) {
        loop {
            let idle = self.0.idle.notified();
            if self.0.count.load(Ordering::SeqCst) == 0 {
                return;
            }
            idle.await;
        }
    }
}

/// How long to wait before each new try to send a sign-in email, unless the
/// mail service asks for longer.
pub const MAIL_WAITS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(15),
    Duration::from_secs(60),
];

/// How long after the first try the last one may start. Nobody waits longer
/// for the email.
const MAIL_WINDOW: Duration = Duration::from_secs(120);

/// The account pages' settings: the public origin, the allowlist, the
/// mail transport, the passkey relying party and the account-web build.
pub struct Accounts {
    origin: PublicOrigin,
    allowlist: Allowlist,
    mail_from: String,
    mailer: Box<dyn MailTransport>,
    webauthn: Option<Webauthn>,
    assets: Option<PathBuf>,
    deliveries: Deliveries,
    mail_waits: [Duration; 3],
    mail_health: mail::Health,
    plan_wait: Duration,
    billing: Option<Arc<dyn crate::billing::BillingProvider>>,
    merchant: Option<crate::billing::Merchant>,
    sign_ups: Option<signups::SignUpGuard>,
    /// The accounts noted active this month on this instance.
    active: std::sync::Mutex<std::collections::HashMap<Id, u64>>,
}

impl Accounts {
    /// The account pages at `origin`, whose host is the passkeys' relying
    /// party. An origin on an IP address can't hold passkeys, so its pages
    /// offer magic links alone.
    pub fn new(
        origin: PublicOrigin,
        allowlist: Allowlist,
        mail_from: String,
        mailer: Box<dyn MailTransport>,
        assets: Option<PathBuf>,
    ) -> Self {
        let webauthn = WebauthnBuilder::new(&origin.host(), origin.url())
            .and_then(|builder| builder.rp_name("Noura").build())
            .ok();
        Self {
            origin,
            allowlist,
            mail_from,
            mailer,
            webauthn,
            assets,
            deliveries: Deliveries::default(),
            mail_waits: MAIL_WAITS,
            mail_health: mail::Health::default(),
            plan_wait: plan::PLAN_WAIT,
            billing: None,
            merchant: None,
            sign_ups: None,
            active: Default::default(),
        }
    }

    /// Notes that `account` sent an authenticated request, once a month on
    /// each instance, on a server that sells plans (§20, Inactive
    /// accounts).
    pub(crate) async fn note_activity<B: Backend>(&self, store: &Store<B>, account: Id) {
        if !store.billing() {
            return;
        }
        let month = crate::maintenance::month_of(store.clock().now());
        if crate::maintenance::noted(&self.active, account, month) {
            return;
        }
        if let Err(error) = store.note_activity(account, month).await {
            tracing::warn!(cause = %error, "an account's activity couldn't be noted");
        }
    }

    /// Drops `account` from this instance's monthly activity cache.
    pub(crate) fn forget_activity(&self, account: Id) {
        self.active
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&account);
    }

    /// These account pages, checking each sign-up with `guard` (§20).
    pub fn with_sign_up_guard(mut self, guard: signups::SignUpGuard) -> Self {
        self.sign_ups = Some(guard);
        self
    }

    /// Whether the sign-up checks refuse `email`'s domain.
    fn blocks(&self, email: &str) -> bool {
        self.sign_ups
            .as_ref()
            .is_some_and(|guard| guard.blocks(email))
    }

    /// These account pages, selling plans through `provider` (§26,
    /// Billing). The store must give accounts their plans' limits too.
    pub fn with_billing(
        mut self,
        provider: Arc<dyn crate::billing::BillingProvider>,
        merchant: crate::billing::Merchant,
    ) -> Self {
        self.billing = Some(provider);
        self.merchant = Some(merchant);
        self
    }

    /// Who sells the plans, when the server sells them.
    pub fn merchant(&self) -> Option<&crate::billing::Merchant> {
        self.merchant.as_ref()
    }

    /// The payment provider, when the server sells plans.
    pub fn billing(&self) -> Option<&dyn crate::billing::BillingProvider> {
        self.billing.as_deref()
    }

    /// These account pages, counting their deliveries in `deliveries`.
    pub fn with_deliveries(mut self, deliveries: Deliveries) -> Self {
        self.deliveries = deliveries;
        self
    }

    /// These account pages, waiting `waits` instead of [`MAIL_WAITS`], so
    /// that tests don't take minutes.
    pub fn with_mail_waits(mut self, waits: [Duration; 3]) -> Self {
        self.mail_waits = waits;
        self
    }

    /// These account pages, waiting `wait` instead of [`plan::PLAN_WAIT`]
    /// after a payment, for tests.
    pub fn with_plan_wait(mut self, wait: Duration) -> Self {
        self.plan_wait = wait;
        self
    }

    /// Where people write for help: the merchant's address on a server that
    /// sells plans, or empty.
    fn support_email(&self) -> &str {
        self.merchant().map_or("", |merchant| &merchant.email)
    }

    /// What the pages say while mail is down for everyone, or empty.
    fn mail_notice(&self) -> &'static str {
        if self.mail_health.is_down(Instant::now()) {
            pages::MAIL_DOWN
        } else {
            ""
        }
    }

    /// Account pages for tests and local servers: no allowlist and no mail.
    pub fn local(origin: PublicOrigin) -> Self {
        Self::new(
            origin,
            Allowlist::default(),
            "Noura <noura@localhost>".into(),
            Box::new(NoMail),
            None,
        )
    }

    /// The server's public origin.
    pub fn origin(&self) -> &PublicOrigin {
        &self.origin
    }

    /// Whether the relying party for passkeys is set up.
    pub fn has_passkeys(&self) -> bool {
        self.webauthn.is_some()
    }

    fn link(&self, path: &str, token: &SignInToken) -> String {
        format!(
            "{}{path}?token={}",
            self.origin.as_str(),
            to_base64url(token)
        )
    }

    /// A message from the server's sender.
    fn mail(&self, to: &str, subject: &str, text: String) -> Mail {
        let key: [u8; 16] = webauthn_rs::prelude::Uuid::new_v4().into_bytes();
        Mail {
            from: self.mail_from.clone(),
            to: to.to_owned(),
            subject: subject.to_owned(),
            text,
            key: to_hex(&key),
        }
    }

    /// Sends one message from the server's sender.
    pub(crate) async fn send(
        &self,
        to: &str,
        subject: &str,
        text: String,
    ) -> Result<(), MailError> {
        self.mailer.send(&self.mail(to, subject, text)).await
    }
}

impl Accounts {
    /// Sends the queued mail about plans, oldest first, and deletes each
    /// message once it went out. Stops at the first failure, which the
    /// next pass retries. Returns how many went out.
    pub async fn send_billing_mail<B: Backend>(
        &self,
        store: &Store<B>,
    ) -> Result<u64, sync_store::Error> {
        let mut sent = 0;
        for queued in store.billing_mail().await? {
            let mail = queued.mail;
            if let Err(error) = self.send(&mail.recipient, &mail.subject, mail.body).await {
                tracing::error!(cause = %error, "mail about a plan failed to send");
                break;
            }
            store.sent_billing_mail(queued.id).await?;
            sent += 1;
        }
        Ok(sent)
    }

    /// Sends the queued mail about plans after the answer went out.
    pub(crate) fn send_billing_mail_soon<B: Backend>(self: &Arc<Self>, store: &Arc<Store<B>>) {
        let (accounts, store) = (self.clone(), store.clone());
        self.deliveries.spawn(async move {
            if let Err(error) = accounts.send_billing_mail(&store).await {
                tracing::error!(cause = %error, "the queue of mail about plans can't be read");
            }
        });
    }
}

/// How many reset codes, and how many reset attempts, an account gets each
/// 10 minutes.
pub const RESET_ATTEMPTS: sync_store::Limit = sync_store::Limit {
    allowance: 10,
    window: std::time::Duration::from_secs(600),
};

/// The refusal once an account used up [`RESET_ATTEMPTS`].
pub(crate) fn too_many_resets(retry_after: std::time::Duration) -> crate::http::ApiError {
    sync_store::Error::Refused(
        sync_store::Refusal::new("rate_limited", "too many reset attempts")
            .retry_after(retry_after.as_secs().max(1)),
    )
    .into()
}

/// `POST /v2/account/reset-code`: emails a reset code to the account's
/// address (§7).
async fn reset_code<B: Backend>(
    State(state): State<AppState<B>>,
    crate::http::Auth(session): crate::http::Auth,
) -> Result<Response, crate::http::ApiError> {
    let mut key = b"reset-code:".to_vec();
    key.extend_from_slice(&session.account.0);
    let limiter = state.store.backend().limiter();
    if let sync_store::Taken::Refused { retry_after } =
        sync_store::Limiter::take(&*limiter, &key, 1, RESET_ATTEMPTS).await?
    {
        return Err(too_many_resets(retry_after));
    }
    let (code, email) = state.store.issue_reset_code(session).await?;
    let text = format!(
        "Your Noura reset code is {}. It works once, for 10 minutes. If you didn't ask for it, \
         ignore this email.",
        sync_store::devices::user_code_text(&code)
    );
    if state
        .accounts
        .send(&email, "Your Noura reset code", text)
        .await
        .is_err()
    {
        state.store.revoke_reset_code(session).await?;
        return Err(sync_store::Error::internal("the reset code's email failed").into());
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// The account routes.
pub fn routes<B: Backend>() -> Router<AppState<B>> {
    Router::new()
        .route("/", get(root_redirect))
        .route("/v2/account/reset-code", post(reset_code::<B>))
        .route("/account", get(account_page::<B>))
        .route("/account/sign-in", get(sign_in_page::<B>))
        .route("/account/sign-up", get(sign_up_page::<B>))
        .route(
            "/account/email-link",
            get(email_link_page).post(email_link::<B>),
        )
        .route("/account/email-link/use", post(use_email_link::<B>))
        .route("/account/confirm", get(confirm_page).post(confirm::<B>))
        .route("/account/sign-out", post(sign_out::<B>))
        .route("/account/language", get(lang::switch))
        .route(
            "/account/upgrade",
            get(plan::upgrade::<B>).post(plan::checkout::<B>),
        )
        .route("/account/billing", get(plan::portal::<B>))
        .route("/account/return", get(plan::back))
        .route(
            "/account/cancel",
            get(plan::cancel_page::<B>).post(plan::cancel::<B>),
        )
        .route(
            "/account/refund",
            get(plan::refund_page::<B>).post(plan::refund::<B>),
        )
        .route(
            "/account/withdraw",
            get(plan::withdraw_page::<B>).post(plan::withdraw::<B>),
        )
        .route("/billing/{provider}/webhook", post(plan::webhook::<B>))
        .route("/account/passkeys/sign-up/start", post(sign_up_start::<B>))
        .route(
            "/account/passkeys/sign-up/finish",
            post(sign_up_finish::<B>),
        )
        .route("/account/passkeys/sign-in/start", post(sign_in_start::<B>))
        .route(
            "/account/passkeys/sign-in/finish",
            post(sign_in_finish::<B>),
        )
        .route("/account/passkeys/add/start", post(add_start::<B>))
        .route("/account/passkeys/add/finish", post(add_finish::<B>))
        .route("/account/assets/{file}", get(asset::<B>))
        .route("/device", get(device_page::<B>).post(device_code::<B>))
        .route("/device/decide", post(device_decide::<B>))
        .route("/s/{token}", get(share_page::<B>))
        .route("/invite/{token}", get(invite_page::<B>))
        .layer(middleware::from_fn(page_headers))
}

/// `GET /invite/{token}`: the invitation page (§11), which sends a browser
/// visitor to the desktop app. Every answer, the not-found and failure pages
/// included, loads no script, since the link's fragment holds the secret.
async fn invite_page<B: Backend>(
    State(state): State<AppState<B>>,
    Path(token): Path<String>,
) -> Response {
    let page = |status, heading, text| html(status, &pages::Invite { heading, text });
    let gone = || {
        page(
            StatusCode::NOT_FOUND,
            "This invitation doesn't open",
            "The person who invited you revoked it, or it expired after seven days. Ask them for a new link.",
        )
    };
    let Ok(token) = from_base64url::<16>(&token) else {
        return gone();
    };
    match state.store.invitation_context(token).await {
        Ok(_) => page(
            StatusCode::OK,
            "Open this invitation in Noura",
            "Someone invited you to a Noura workspace. Copy this page's address and paste it in the Noura desktop app, under Settings > Account, to see who invited you and join.",
        ),
        Err(sync_store::Error::Refused(_)) => gone(),
        Err(error) => {
            let mut response = page(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Something went wrong",
                "The server couldn't finish. Try again in a moment.",
            );
            response
                .extensions_mut()
                .insert(InternalCause(error.to_string()));
            response
        }
    }
}

/// `GET /s/{token}`: the share viewer page (§24), or a not-found page once
/// the link expired or someone revoked it. The fragment that holds the
/// link's keys never reaches the server.
async fn share_page<B: Backend>(
    State(state): State<AppState<B>>,
    Path(token): Path<String>,
) -> Response {
    let gone = || {
        message(
            StatusCode::NOT_FOUND,
            "This link doesn't open",
            "The link expired, or someone revoked it. Ask the person who shared it for a new one.",
        )
    };
    let Ok(token) = from_base64url::<16>(&token) else {
        return gone();
    };
    match state.store.read_share(token).await {
        Ok(_) => {
            let id = to_hex(&share_token_hash(&token).0);
            html(StatusCode::OK, &pages::Share { id })
        }
        Err(sync_store::Error::Refused(_)) => gone(),
        Err(error) => failure(error),
    }
}

/// `GET /device`: the device page (§7), where you enter the code the
/// desktop app shows once you're signed in.
async fn device_page<B: Backend>(State(state): State<AppState<B>>, headers: HeaderMap) -> Response {
    match signed_in(&state.store, &headers).await {
        Ok(Some(_)) => html(StatusCode::OK, &pages::Device { error: "" }),
        Ok(None) => html(StatusCode::OK, &pages::DeviceSignIn),
        Err(error) => failure(error),
    }
}

fn unknown_code() -> Response {
    html(
        StatusCode::BAD_REQUEST,
        &pages::Device {
            error: "That code doesn't work. Check it against your computer, or sign in again there for a new code. A code works once, within 10 minutes.",
        },
    )
}

/// How many user codes one signed-in account may enter on the device page
/// per window (RFC 8628 §5.1).
const DEVICE_CODE_ENTRIES: sync_store::Limit = sync_store::Limit {
    allowance: 10,
    window: std::time::Duration::from_secs(600),
};

/// `POST /device`: checks the entered code and asks you to confirm it.
async fn device_code<B: Backend>(
    State(state): State<AppState<B>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if !same_origin(&state.accounts, &headers) {
        return cross_origin();
    }
    let account = match signed_in(&state.store, &headers).await {
        Ok(Some((account, _))) => account,
        Ok(None) => return html(StatusCode::OK, &pages::DeviceSignIn),
        Err(error) => return failure(error),
    };
    // RFC 8628 §5.1: each signed-in account tries a few codes per window,
    // so nobody guesses another computer's code.
    let mut key = b"device-code:".to_vec();
    key.extend_from_slice(&account.0);
    let limiter = state.store.backend().limiter();
    match sync_store::Limiter::take(&*limiter, &key, 1, DEVICE_CODE_ENTRIES).await {
        Ok(sync_store::Taken::Allowed) => {}
        Ok(sync_store::Taken::Refused { .. }) => {
            return html(
                StatusCode::TOO_MANY_REQUESTS,
                &pages::Device {
                    error: "You entered too many codes. Wait 10 minutes, then enter the code your computer shows.",
                },
            );
        }
        Err(error) => return failure(error),
    }
    let Some(code) = read_body(body)
        .await
        .and_then(|b| field(&b, "user_code"))
        .and_then(|c| sync_store::devices::normalize_user_code(&c))
    else {
        return unknown_code();
    };
    match state.store.device_grant_waits(&code).await {
        Ok(true) => {}
        Ok(false) => return unknown_code(),
        Err(error) => return failure(error),
    }
    let email = match state.store.account_email(account).await {
        Ok(Some(email)) => email,
        Ok(None) => return html(StatusCode::OK, &pages::DeviceSignIn),
        Err(error) => return failure(error),
    };
    // The decision form carries a confirmation of this entry, so a
    // decision always follows a code entry that the limit above counted.
    let expires = state.store.clock().now() + sync_store::SIGN_IN_TTL;
    let confirmation = match state.store.device_confirmation(account, &code, expires) {
        Ok(confirmation) => to_base64url(&confirmation.0),
        Err(error) => return failure(error),
    };
    html(
        StatusCode::OK,
        &pages::DeviceConfirm {
            email: &email,
            code: &sync_store::devices::user_code_text(&code),
            expires,
            confirmation: &confirmation,
        },
    )
}

/// `POST /device/decide`: approves or refuses the code's sign-in.
async fn device_decide<B: Backend>(
    State(state): State<AppState<B>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if !same_origin(&state.accounts, &headers) {
        return cross_origin();
    }
    let account = match signed_in(&state.store, &headers).await {
        Ok(Some((account, _))) => account,
        Ok(None) => return html(StatusCode::OK, &pages::DeviceSignIn),
        Err(error) => return failure(error),
    };
    let Some(body) = read_body(body).await else {
        return unknown_code();
    };
    let (Some(code), Some(decision)) = (
        field(&body, "user_code").and_then(|c| sync_store::devices::normalize_user_code(&c)),
        field(&body, "decision"),
    ) else {
        return unknown_code();
    };
    let approve = match decision.as_str() {
        "approve" => true,
        "deny" => false,
        _ => return unknown_code(),
    };
    // Only a code entered on the page, which counts against its limit,
    // leads to a decision (RFC 8628 §5.1).
    let expires = field(&body, "expires").and_then(|e| e.parse::<u64>().ok());
    let confirmation = field(&body, "confirmation").and_then(|c| from_base64url::<32>(&c).ok());
    let (Some(expires), Some(confirmation)) = (expires, confirmation) else {
        return unknown_code();
    };
    match state
        .store
        .device_confirmed(account, &code, expires, &confirmation)
    {
        Ok(true) => {}
        Ok(false) => return unknown_code(),
        Err(error) => return failure(error),
    }
    match state
        .store
        .decide_device_grant(account, &code, approve)
        .await
    {
        Ok(true) if approve => message(
            StatusCode::OK,
            "Device signed in",
            "Go back to Noura on your computer. You can close this page.",
        ),
        Ok(true) => message(
            StatusCode::OK,
            "Sign-in refused",
            "Noura on that computer stays signed out.",
        ),
        Ok(false) => unknown_code(),
        Err(error) => failure(error),
    }
}

/// Sets the content security policy and the other page headers on every
/// account response.
async fn page_headers(request: Request, next: Next) -> Response {
    with_page_headers(next.run(request).await)
}

fn with_page_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CONTENT_POLICY),
    );
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    // `strict-origin` keeps a mailed link's token out of every Referer and
    // still lets a form post carry the `Origin` header that `same_origin`
    // checks; `no-referrer` would send `Origin: null`.
    headers.insert(REFERRER_POLICY, HeaderValue::from_static("strict-origin"));
    headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers
        .entry(CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    response
}

/// The refusal of a sign-in request on an account route: JSON for a passkey
/// ceremony, and a page for a form.
pub(crate) fn too_many_sign_ins(route: &str, retry_after: std::time::Duration) -> Response {
    let seconds = retry_after.as_secs().max(1);
    let status = StatusCode::TOO_MANY_REQUESTS;
    let mut response = if route.starts_with("/account/passkeys/") {
        json_reply(
            status,
            json!({
                "error": "rate_limited",
                "message": "Too many sign-in attempts. Wait a minute, then try again.",
                "retry_after_seconds": seconds,
            }),
        )
    } else {
        message(
            status,
            "Too many sign-in attempts",
            "Wait a minute, then try again.",
        )
    };
    response
        .headers_mut()
        .insert(axum::http::header::RETRY_AFTER, HeaderValue::from(seconds));
    with_page_headers(response)
}

fn html(status: StatusCode, page: &impl Template) -> Response {
    match page.render() {
        Ok(body) => (
            status,
            [(
                CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            )],
            body,
        )
            .into_response(),
        Err(error) => failure(error),
    }
}

fn message(status: StatusCode, heading: &str, text: &str) -> Response {
    html(status, &pages::Message { heading, text })
}

/// A store or template failure: a generic page, with the cause for the
/// request log.
fn failure(cause: impl std::fmt::Display) -> Response {
    let mut response = message(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Something went wrong",
        "The server couldn't finish. Try again in a moment.",
    );
    response
        .extensions_mut()
        .insert(InternalCause(cause.to_string()));
    response
}

fn json_reply(status: StatusCode, value: Value) -> Response {
    (
        status,
        [(CONTENT_TYPE, HeaderValue::from_static("application/json"))],
        value.to_string(),
    )
        .into_response()
}

fn json_error(status: StatusCode, code: &str, message: &str) -> Response {
    json_reply(status, json!({ "error": code, "message": message }))
}

fn json_failure(cause: impl std::fmt::Display) -> Response {
    let mut response = json_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "The server couldn't finish. Try again in a moment.",
    );
    response
        .extensions_mut()
        .insert(InternalCause(cause.to_string()));
    response
}

fn redirect(location: &str) -> Response {
    (
        StatusCode::SEE_OTHER,
        [(
            LOCATION,
            HeaderValue::from_str(location).unwrap_or(HeaderValue::from_static("/account")),
        )],
    )
        .into_response()
}

fn session_cookie(accounts: &Accounts, token: &SignInToken) -> HeaderValue {
    let secure = if accounts.origin.is_https() {
        "; Secure"
    } else {
        ""
    };
    HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}={}; Path=/; HttpOnly; SameSite=Strict{secure}",
        to_base64url(token)
    ))
    .expect("a cookie of base64url is a header value")
}

fn cleared_cookie(accounts: &Accounts) -> HeaderValue {
    let secure = if accounts.origin.is_https() {
        "; Secure"
    } else {
        ""
    };
    HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0{secure}"
    ))
    .expect("a header value")
}

fn with_cookie(mut response: Response, cookie: HeaderValue) -> Response {
    response.headers_mut().append(SET_COOKIE, cookie);
    response
}

/// The value of the cookie `name` a request carries.
fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(cookie, _)| *cookie == name)
        .map(|(_, value)| value.to_owned())
}

/// The web session token a request's cookie carries.
fn cookie_token(headers: &HeaderMap) -> Option<SignInToken> {
    cookie_value(headers, SESSION_COOKIE).and_then(|value| from_base64url::<32>(&value).ok())
}

/// The account a request's web session belongs to.
async fn signed_in<B: Backend>(
    store: &Store<B>,
    headers: &HeaderMap,
) -> sync_store::Result<Option<(Id, SignInToken)>> {
    let Some(token) = cookie_token(headers) else {
        return Ok(None);
    };
    Ok(store
        .web_session(&token)
        .await?
        .map(|account| (account, token)))
}

/// Whether a post comes from the server's own pages: browsers send the
/// `Origin` header with every form post and fetch, so a missing or foreign
/// one refuses the request.
fn same_origin(accounts: &Accounts, headers: &HeaderMap) -> bool {
    headers
        .get(ORIGIN)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|origin| origin == accounts.origin.as_str())
}

fn cross_origin() -> Response {
    message(
        StatusCode::FORBIDDEN,
        "Request refused",
        "This form only works from this server's own pages.",
    )
}

async fn read_body(body: Body) -> Option<Vec<u8>> {
    axum::body::to_bytes(body, MAX_ACCOUNT_BODY)
        .await
        .ok()
        .map(|bytes| bytes.to_vec())
}

/// One field of a form body or a query string.
fn field(encoded: &[u8], name: &str) -> Option<String> {
    url::form_urlencoded::parse(encoded)
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

fn token_of(text: Option<String>) -> Option<SignInToken> {
    text.and_then(|t| from_base64url::<32>(&t).ok())
}

/// The user handle of `account`'s passkeys: derived from the server secret,
/// so a sign-up ceremony, which anyone can start with an email, doesn't
/// show the account ID that email gets (§14).
fn user_handle<B: Backend>(store: &Store<B>, account: Id) -> sync_store::Result<Uuid> {
    store.passkey_user_handle(account).map(Uuid::from_bytes)
}

async fn root_redirect() -> Response {
    redirect("/account")
}

async fn sign_in_page<B: Backend>(State(state): State<AppState<B>>) -> Response {
    let mail_notice = state.accounts.mail_notice();
    html(StatusCode::OK, &pages::SignIn { mail_notice })
}

async fn sign_up_page<B: Backend>(State(state): State<AppState<B>>) -> Response {
    let terms_url = state
        .accounts
        .merchant()
        .map(|m| m.terms_en.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("https://noura.app/terms/");
    let privacy_url = "https://noura.app/privacy/";
    html(
        StatusCode::OK,
        &pages::SignUp {
            terms_url,
            privacy_url,
            mail_notice: state.accounts.mail_notice(),
        },
    )
}

/// `GET /account`: the account page. With `paid`, the visit after a payment,
/// it waits for the plan first.
async fn account_page<B: Backend>(
    State(state): State<AppState<B>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Response {
    let store = &state.store;
    let (account, _) = match signed_in(store, &headers).await {
        Ok(Some(found)) => found,
        Ok(None) => return redirect("/account/sign-in"),
        Err(error) => return failure(error),
    };
    let lang = lang::negotiate(&headers);
    let provider = state.accounts.billing();
    let paid = field(query.unwrap_or_default().as_bytes(), "paid").is_some();
    let mut unconfirmed = if paid && provider.is_some() {
        match plan::arrives(&state, account).await {
            // The plain address, so a reload is an ordinary visit.
            Ok(true) => return redirect(plan::BILLING_SECTION),
            Ok(false) => Some(plan::unconfirmed(lang)),
            Err(error) => return failure(error),
        }
    } else {
        None
    };
    let email = match store.account_email(account).await {
        Ok(Some(email)) => email,
        Ok(None) => return redirect("/account/sign-in"),
        Err(error) => return failure(error),
    };
    let passkeys = match store.passkeys(account).await {
        Ok(passkeys) => passkeys.len(),
        Err(error) => return failure(error),
    };
    if let Some(provider) = provider
        && let Some(plan) = plan::chosen_plan(&headers).filter(|plan| provider.sells(plan))
    {
        return plan::resume_upgrade(&state.accounts, &plan);
    }
    // A visit after a sign-in keeps an idle account's workspaces (§20,
    // Inactive accounts), and the mail about plans follows the page's
    // language.
    state.accounts.note_activity(store, account).await;
    if store.billing()
        && let Err(error) = store.set_account_lang(account, lang.code()).await
    {
        return failure(error);
    }
    let passkeys_line = match (lang, passkeys) {
        (lang::Lang::En, 1) => "You have 1 passkey.".to_owned(),
        (lang::Lang::En, n) => format!("You have {n} passkeys."),
        (lang::Lang::Fr, 0 | 1) => format!("Vous avez {passkeys} clé d\u{2019}accès."),
        (lang::Lang::Fr, n) => format!("Vous avez {n} clés d\u{2019}accès."),
        (lang::Lang::Es, 1) => "Tiene 1 clave de acceso.".to_owned(),
        (lang::Lang::Es, n) => format!("Tiene {n} claves de acceso."),
    };
    let section = match provider {
        Some(provider) => {
            let report = match store.account_report(account).await {
                Ok(report) => report,
                Err(error) => return failure(error),
            };
            if plan::is_paid(&report) {
                unconfirmed = None;
            }
            let (ends, choices) = match plan::account_choices(store, account).await {
                Ok(Some((row, choices))) => (row.period_end.filter(|_| row.canceling), choices),
                Ok(None) => (None, crate::billing::Choices::default()),
                Err(error) => return failure(error),
            };
            Some(plan::section(provider, &report, lang, &choices, ends))
        }
        None => None,
    };
    let support_email = state.accounts.support_email();
    let empty = plan::Section {
        plan_id: String::new(),
        plan_name: "",
        usage: String::new(),
        notice: String::new(),
        over_plan: String::new(),
        offers: Vec::new(),
        manage: false,
        cancel: false,
        withdraw: false,
        refund: false,
    };
    let shown = section.as_ref().unwrap_or(&empty);
    let has_both_periods = shown
        .offers
        .iter()
        .any(|offer| offer.yearly_plan.is_some() && offer.monthly_plan.is_some());
    html(
        StatusCode::OK,
        &pages::Account {
            lang: lang.code(),
            title: lang.pick("Your account", "Votre compte", "Su cuenta"),
            account_nav_label: lang.pick("Account", "Compte", "Cuenta"),
            billing_nav_label: lang.pick(
                "Plan & billing",
                "Forfait et facturation",
                "Plan y facturación",
            ),
            back_to_site_label: lang.pick(
                "← Back to noura.app",
                "← Retour à noura.app",
                "← Volver a noura.app",
            ),
            email_label: lang.pick("Email", "Courriel", "Correo electrónico"),
            email: &email,
            passkeys_label: lang.pick("Passkeys", "Clés d\u{2019}accès", "Claves de acceso"),
            passkeys,
            passkeys_line: &passkeys_line,
            add_passkey: lang.pick(
                "Add a passkey",
                "Ajouter une clé d\u{2019}accès",
                "Agregar una clave de acceso",
            ),
            devices_label: lang.pick("Devices", "Appareils", "Dispositivos"),
            devices_desc: lang.pick(
                "Link the Noura desktop app with a one-time code.",
                "Liez l\u{2019}application de bureau Noura avec un code à usage unique.",
                "Vincule la aplicación de escritorio de Noura con un código de un solo uso.",
            ),
            device_link: lang.pick(
                "Sign in a device",
                "Connecter un appareil",
                "Conectar un dispositivo",
            ),
            support_label: lang.pick("Support", "Assistance", "Soporte"),
            support_email,
            email_us_label: lang.pick("Email us", "Nous écrire", "Escríbanos"),
            sign_out: lang.pick("Sign out", "Se déconnecter", "Cerrar sesión"),
            lang_nav_label: lang.pick("Language", "Langue", "Idioma"),
            billing: section.is_some(),
            plan_heading: lang.pick(
                "Plan & billing",
                "Forfait et facturation",
                "Plan y facturación",
            ),
            plan_id: &shown.plan_id,
            plan_name: shown.plan_name,
            usage: &shown.usage,
            notice: &shown.notice,
            over_plan: &shown.over_plan,
            unconfirmed,
            offers: &shown.offers,
            has_both_periods,
            yearly_label: lang.pick("Yearly", "Annuel", "Anual"),
            yearly_save: lang.pick("Save 20%", "-20 %", "-20 %"),
            monthly_label: lang.pick("Monthly", "Mensuel", "Mensual"),
            currency_code: lang.pick("USD", "$ US", "USD"),
            manage: shown.manage,
            manage_label: lang.pick(
                "Manage billing",
                "Gérer la facturation",
                "Gestionar facturación",
            ),
            cancel: shown.cancel,
            cancel_label: lang.pick("Cancel plan", "Résilier le forfait", "Cancelar plan"),
            withdraw: shown.withdraw,
            withdraw_label: lang.pick(
                "Withdraw from contract here",
                "Se rétracter du contrat ici",
                "Desistir del contrato aquí",
            ),
            refund: shown.refund,
            refund_label: lang.pick(
                "Refund last payment",
                "Rembourser le dernier paiement",
                "Reembolsar último pago",
            ),
        },
    )
}

/// `POST /account/email-link`: mails a magic link to an allowed email, and
/// answers every email the same way.
async fn email_link<B: Backend>(
    State(state): State<AppState<B>>,
    client: Option<axum::Extension<signups::ClientKey>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let accounts = &state.accounts;
    if !same_origin(accounts, &headers) {
        return cross_origin();
    }
    let Some(body) = read_body(body).await else {
        return message(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Request refused",
            "The form is too large.",
        );
    };
    let Some(email) = field(&body, "email").as_deref().and_then(normalize_email) else {
        return message(
            StatusCode::BAD_REQUEST,
            "Check the address",
            "Enter an email address, such as you@example.com.",
        );
    };
    if field(&body, "flow").as_deref() == Some("sign-up")
        && field(&body, "terms").as_deref() != Some("yes")
    {
        return message(
            StatusCode::BAD_REQUEST,
            "Accept the terms",
            "Agree to the Terms of Service and Privacy Policy to create an account.",
        );
    }
    if accounts.blocks(&email) {
        return refused_domain();
    }
    let page = pages::CheckEmail {
        email: &email,
        mail_notice: accounts.mail_notice(),
    };
    let answer = html(StatusCode::OK, &page);
    if accounts.allowlist.admits(&email) {
        let (store, accounts) = (state.store.clone(), state.accounts.clone());
        let to = email.clone();
        let client = client.map(|axum::Extension(key)| key);
        state.accounts.deliveries.spawn(async move {
            let Some(evidence) = sign_up_admitted(&store, &accounts, &to, client).await else {
                return;
            };
            let text = |link: &str| {
                format!(
                    "Use this link to sign in to Noura. It works once, within 10 minutes.\n\n{link}\n\nIf you didn't ask to sign in, ignore this email.\n"
                )
            };
            mail_sign_in_link(&store, &accounts, &to, text, evidence).await;
        });
    }
    answer
}

/// The answer for an address at a domain the sign-up checks refuse.
fn refused_domain() -> Response {
    message(
        StatusCode::BAD_REQUEST,
        "Use another address",
        "Noura doesn't take addresses at disposable email services.",
    )
}

/// Whether how a message ends may change what the pages say about mail. It
/// may only when the server would have mailed any address `client` typed.
/// Otherwise a page that changes would tell `client` that an address has an
/// account, or is on the allowlist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Evidence(bool);

/// Whether `email` may get a mail that signs it in: always when it holds an
/// account, and otherwise while `client`'s day has room for a new one. A
/// refusal sends nothing, and the answer already went out.
async fn sign_up_admitted<B: Backend>(
    store: &Store<B>,
    accounts: &Accounts,
    email: &str,
    client: Option<signups::ClientKey>,
) -> Option<Evidence> {
    let open = accounts.allowlist.admits_everyone();
    let Some(guard) = &accounts.sign_ups else {
        return Some(Evidence(open));
    };
    let early = guard.asks_early(store, client).await;
    let evidence = Evidence(open && early);
    let existing = match store.account_id(email) {
        Ok(account) => store.account_email(account).await,
        Err(error) => Err(error),
    };
    match existing {
        Ok(Some(_)) => Some(evidence),
        Ok(None) => {
            // An early request always passes, even when later ones that ran
            // beside it took the day's last accounts.
            let admitted = guard.admit(store, client).await || early;
            if !admitted {
                tracing::warn!("a client passed its daily sign-ups");
            }
            admitted.then_some(evidence)
        }
        Err(error) => {
            tracing::error!(cause = %error, "a sign-up couldn't read its account");
            None
        }
    }
}

/// What a sign-in email's link opens.
#[derive(Clone, Copy)]
enum Mailed {
    /// A magic link.
    Link(SignInToken),
    /// The confirmation of a held passkey.
    Passkey(SignInToken),
}

/// Sends a sign-in email, and tries again after each of the server's waits
/// while the failure may pass. The link's 10 minutes start again with each
/// try, and a link whose email never went out leaves nothing usable behind.
/// The log names only the failure's kind. A restart loses a waiting try.
async fn deliver<B: Backend>(
    store: &Store<B>,
    accounts: &Accounts,
    mail: Mail,
    mailed: Mailed,
    evidence: Evidence,
) {
    let started = Instant::now();
    let mut waits = accounts.mail_waits.iter();
    let note = |sent| {
        if evidence.0 {
            accounts.mail_health.note(sent, Instant::now());
        }
    };
    loop {
        let Err(error) = accounts.mailer.send(&mail).await else {
            note(Ok(()));
            return;
        };
        let wait = error
            .wait()
            .zip(waits.next())
            .map(|(asked, planned)| asked.max(*planned))
            .filter(|wait| *wait <= MAIL_WINDOW.saturating_sub(started.elapsed()));
        let Some(wait) = wait else {
            note(Err(error));
            tracing::error!(cause = %error, "a sign-in email failed to send");
            break;
        };
        tracing::warn!(cause = %error, "a sign-in email waits for another try");
        tokio::time::sleep(wait).await;
        let renewed = match &mailed {
            Mailed::Link(token) => store.renew_magic_link(token).await,
            Mailed::Passkey(token) => store.renew_held_passkey(token).await,
        };
        match renewed {
            Ok(true) => {}
            // Someone used the link, so an earlier try did arrive.
            Ok(false) => return,
            Err(error) => {
                tracing::error!(cause = %error, "a sign-in email failed to send");
                break;
            }
        }
    }
    let dropped = match &mailed {
        Mailed::Link(token) => store.revoke_magic_link(token).await,
        Mailed::Passkey(token) => store.drop_held_passkey(token).await,
    };
    if let Err(error) = dropped {
        tracing::error!(cause = %error, "an unsent sign-in link couldn't be deleted");
    }
}

/// Issues a magic link for `email` and mails it in the message `text`
/// writes around it.
async fn mail_sign_in_link<B: Backend>(
    store: &Store<B>,
    accounts: &Accounts,
    email: &str,
    text: impl FnOnce(&str) -> String,
    evidence: Evidence,
) {
    let token = match store.issue_magic_link(email).await {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(cause = %error, "a sign-in link couldn't be stored");
            return;
        }
    };
    let text = text(&accounts.link("/account/email-link", &token));
    let mail = accounts.mail(email, "Sign in to Noura", text);
    deliver(store, accounts, mail, Mailed::Link(token), evidence).await;
}

/// `GET /account/email-link`: the page a sign-in link opens. It posts the
/// link's token by itself, and opening it uses nothing.
async fn email_link_page(RawQuery(query): RawQuery) -> Response {
    let token = field(query.unwrap_or_default().as_bytes(), "token").unwrap_or_default();
    html(StatusCode::OK, &pages::EmailLink { token: &token })
}

fn expired_link() -> Response {
    message(
        StatusCode::BAD_REQUEST,
        "This link doesn't work anymore",
        "A link works once, within 10 minutes of being sent. Ask for a new one.",
    )
}

/// The email `token` signs in when this browser is signed in to another
/// account.
async fn switches_to<B: Backend>(
    store: &Store<B>,
    headers: &HeaderMap,
    token: &SignInToken,
) -> sync_store::Result<Option<String>> {
    let Some((account, _)) = signed_in(store, headers).await? else {
        return Ok(None);
    };
    let Some(email) = store.magic_link_email(token).await? else {
        return Ok(None);
    };
    Ok((store.account_id(&email)? != account).then_some(email))
}

/// `POST /account/email-link/use`: uses a magic link once, signing up its
/// email when it has no account yet, and starts a web session. The link's
/// page posts by itself, so any site can bring a browser here with a link
/// of its own. A browser that's signed in to another account asks first.
async fn use_email_link<B: Backend>(
    State(state): State<AppState<B>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let accounts = &state.accounts;
    if !same_origin(accounts, &headers) {
        return cross_origin();
    }
    let body = read_body(body).await.unwrap_or_default();
    let Some(token) = token_of(field(&body, "token")) else {
        return expired_link();
    };
    if field(&body, "switch").is_none() {
        match switches_to(&state.store, &headers, &token).await {
            Ok(Some(email)) => {
                return html(
                    StatusCode::OK,
                    &pages::Continue {
                        heading: "Sign in to Noura",
                        action: "/account/email-link/use",
                        token: &to_base64url(&token),
                        button: "Continue",
                        switch_to: &email,
                    },
                );
            }
            Ok(None) => {}
            Err(error) => return failure(error),
        }
    }
    match state.store.sign_in_with_magic_link(&token).await {
        Ok(Some((_, session))) => {
            with_cookie(redirect("/account"), session_cookie(accounts, &session))
        }
        Ok(None) => expired_link(),
        Err(error) => failure(error),
    }
}

/// `GET /account/confirm`: anyone can start a passkey sign-up with someone
/// else's email, so a person has to press the button before that passkey
/// opens the account.
async fn confirm_page(RawQuery(query): RawQuery) -> Response {
    let token = field(query.unwrap_or_default().as_bytes(), "token").unwrap_or_default();
    html(
        StatusCode::OK,
        &pages::Continue {
            heading: "Confirm your email",
            action: "/account/confirm",
            token: &token,
            button: "Confirm and sign in",
            switch_to: "",
        },
    )
}

/// `POST /account/confirm`: confirms the email of a passkey sign-up once,
/// which makes the account and its passkey work, and starts a web session.
async fn confirm<B: Backend>(
    State(state): State<AppState<B>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let accounts = &state.accounts;
    if !same_origin(accounts, &headers) {
        return cross_origin();
    }
    let Some(token) = read_body(body)
        .await
        .and_then(|b| token_of(field(&b, "token")))
    else {
        return expired_link();
    };
    match state.store.confirm_passkey(&token).await {
        Ok(Some((_, session))) => {
            with_cookie(redirect("/account"), session_cookie(accounts, &session))
        }
        Ok(None) => expired_link(),
        Err(error) => failure(error),
    }
}

/// `POST /account/sign-out`: ends the web session.
async fn sign_out<B: Backend>(State(state): State<AppState<B>>, headers: HeaderMap) -> Response {
    let accounts = &state.accounts;
    if !same_origin(accounts, &headers) {
        return cross_origin();
    }
    if let Some(token) = cookie_token(&headers)
        && let Err(error) = state.store.end_web_session(&token).await
    {
        return failure(error);
    }
    with_cookie(redirect("/account/sign-in"), cleared_cookie(accounts))
}

/// A JSON passkey request's body, after the origin check.
async fn json_body(
    accounts: &Accounts,
    headers: &HeaderMap,
    body: Body,
) -> Result<Value, Box<Response>> {
    if !same_origin(accounts, headers) {
        return Err(Box::new(json_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Passkeys work only from this server's own pages.",
        )));
    }
    if accounts.webauthn.is_none() {
        return Err(Box::new(json_error(
            StatusCode::NOT_FOUND,
            "passkeys_unavailable",
            "This server's address can't hold passkeys. Use an email link.",
        )));
    }
    let bytes = read_body(body).await.ok_or_else(|| {
        Box::new(json_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            "The request is too large.",
        ))
    })?;
    serde_json::from_slice(&bytes).map_err(|_| {
        Box::new(json_error(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "The request isn't JSON.",
        ))
    })
}

fn json_email(value: &Value) -> Result<String, Box<Response>> {
    value["email"]
        .as_str()
        .and_then(normalize_email)
        .ok_or_else(|| {
            Box::new(json_error(
                StatusCode::BAD_REQUEST,
                "email_invalid",
                "Enter an email address, such as you@example.com.",
            ))
        })
}

fn json_ceremony(value: &Value) -> Option<Id> {
    value["ceremony"]
        .as_str()
        .and_then(|text| Id::from_base64url(text).ok())
}

fn expired_ceremony() -> Response {
    json_error(
        StatusCode::BAD_REQUEST,
        "ceremony_expired",
        "That took too long. Start again.",
    )
}

fn passkey_refused() -> Response {
    json_error(
        StatusCode::BAD_REQUEST,
        "passkey_invalid",
        "The passkey didn't check out for this server. Try again.",
    )
}

/// Requests a discoverable credential so email-less sign-in finds it.
/// `webauthn-rs`'s `start_passkey_registration` sets `residentKey: discouraged`,
/// which keeps authenticators from storing the user handle needed by
/// `start_discoverable_authentication`.
fn require_discoverable(options: &mut CreationChallengeResponse) {
    if let Some(selection) = options.public_key.authenticator_selection.as_mut() {
        selection.resident_key = Some(
            serde_json::from_value(json!("required"))
                .expect("required is a valid ResidentKeyRequirement"),
        );
        selection.require_resident_key = true;
    }
}

/// `POST /account/passkeys/sign-up/start`: a registration ceremony for an
/// email. Every email gets one, so the answer reveals nothing about the
/// allowlist.
async fn sign_up_start<B: Backend>(
    State(state): State<AppState<B>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let accounts = &state.accounts;
    let value = match json_body(accounts, &headers, body).await {
        Ok(value) => value,
        Err(response) => return *response,
    };
    let email = match json_email(&value) {
        Ok(email) => email,
        Err(response) => return *response,
    };
    if value["terms"].as_bool() != Some(true) {
        return json_error(
            StatusCode::BAD_REQUEST,
            "terms_required",
            "Agree to the Terms of Service and Privacy Policy to create an account.",
        );
    }
    if accounts.blocks(&email) {
        return json_error(
            StatusCode::BAD_REQUEST,
            "email_refused",
            "Noura doesn't take addresses at disposable email services.",
        );
    }
    let (account, handle) = match state
        .store
        .account_id(&email)
        .and_then(|account| Ok((account, user_handle(&state.store, account)?)))
    {
        Ok(found) => found,
        Err(error) => return json_failure(error),
    };
    let webauthn = accounts.webauthn.as_ref().expect("checked in json_body");
    let (mut options, registration) =
        match webauthn.start_passkey_registration(handle, &email, &email, None) {
            Ok(started) => started,
            Err(error) => return json_failure(error),
        };
    require_discoverable(&mut options);
    let state_bytes = match serde_json::to_vec(&registration) {
        Ok(bytes) => bytes,
        Err(error) => return json_failure(error),
    };
    match state
        .store
        .begin_ceremony(
            CeremonyKind::SignUp,
            Some(account),
            Some(email),
            state_bytes,
        )
        .await
    {
        Ok(ceremony) => json_reply(
            StatusCode::OK,
            json!({ "ceremony": ceremony.to_base64url(), "options": options }),
        ),
        Err(error) => json_failure(error),
    }
}

/// `POST /account/passkeys/sign-up/finish`: checks the new passkey and, for
/// an allowed email without an account, holds it and mails the link that
/// confirms the email. An allowed email that has an account gets a sign-in
/// link instead, and the server drops the passkey: whoever made it may not
/// hold that email. Every email gets the same answer, before any mail.
async fn sign_up_finish<B: Backend>(
    State(state): State<AppState<B>>,
    client: Option<axum::Extension<signups::ClientKey>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let accounts = &state.accounts;
    let value = match json_body(accounts, &headers, body).await {
        Ok(value) => value,
        Err(response) => return *response,
    };
    let Some(id) = json_ceremony(&value) else {
        return expired_ceremony();
    };
    let Ok(credential) =
        serde_json::from_value::<RegisterPublicKeyCredential>(value["credential"].clone())
    else {
        return passkey_refused();
    };
    let row = match state.store.finish_ceremony(id, CeremonyKind::SignUp).await {
        Ok(Some(row)) => row,
        Ok(None) => return expired_ceremony(),
        Err(error) => return json_failure(error),
    };
    let Ok(registration) = serde_json::from_slice::<PasskeyRegistration>(&row.state) else {
        return json_failure("a stored ceremony doesn't parse");
    };
    let webauthn = accounts.webauthn.as_ref().expect("checked in json_body");
    let Ok(passkey) = webauthn.finish_passkey_registration(&credential, &registration) else {
        return passkey_refused();
    };
    let email = row.email.unwrap_or_default();
    // The form shows this line.
    let line = match accounts.mail_notice() {
        "" => pages::CONFIRM_EMAIL,
        notice => notice,
    };
    if accounts.allowlist.admits(&email) {
        let bytes = match serde_json::to_vec(&passkey) {
            Ok(bytes) => bytes,
            Err(error) => return json_failure(error),
        };
        let (store, accounts) = (state.store.clone(), state.accounts.clone());
        let credential_id = passkey.cred_id().to_vec();
        let client = client.map(|axum::Extension(key)| key);
        state.accounts.deliveries.spawn(async move {
            let Some(evidence) = sign_up_admitted(&store, &accounts, &email, client).await else {
                return;
            };
            mail_sign_up(&store, &accounts, &email, credential_id, bytes, evidence).await;
        });
    }
    json_reply(
        StatusCode::OK,
        json!({ "status": "check_email", "message": line }),
    )
}

/// Holds a passkey that `email` registered at sign-up and mails the link
/// that confirms it, or, when `email` already has an account, mails a
/// sign-in link and drops the passkey.
async fn mail_sign_up<B: Backend>(
    store: &Store<B>,
    accounts: &Accounts,
    email: &str,
    credential_id: Vec<u8>,
    passkey: Vec<u8>,
    evidence: Evidence,
) {
    let existing = match store.account_id(email) {
        Ok(account) => store.account_email(account).await,
        Err(error) => Err(error),
    };
    match existing {
        Ok(Some(_)) => {
            let text = |link: &str| {
                format!(
                    "Someone tried to sign up for Noura with this address. You already have an account, so Noura didn't add their passkey. To sign in, use this link. It works once, within 10 minutes.\n\n{link}\n\nTo add a passkey, sign in and add it on your account page. If you didn't try to sign up, ignore this email.\n"
                )
            };
            mail_sign_in_link(store, accounts, email, text, evidence).await;
            return;
        }
        Ok(None) => {}
        Err(error) => {
            tracing::error!(cause = %error, "a sign-up couldn't read its account");
            return;
        }
    }
    let token = match store.hold_passkey(email, credential_id, passkey).await {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(cause = %error, "a sign-up passkey couldn't be stored");
            return;
        }
    };
    let text = format!(
        "Confirm your email to finish signing up for Noura with your new passkey. The link works once, within 10 minutes.\n\n{}\n\nIf you didn't sign up, ignore this email.\n",
        accounts.link("/account/confirm", &token)
    );
    let mail = accounts.mail(email, "Confirm your Noura account", text);
    deliver(store, accounts, mail, Mailed::Passkey(token), evidence).await;
}

/// The passkeys of an account, as webauthn-rs reads them.
async fn account_passkeys<B: Backend>(
    store: &Store<B>,
    account: Id,
) -> Result<Vec<Passkey>, Box<Response>> {
    let rows = store
        .passkeys(account)
        .await
        .map_err(|e| Box::new(json_failure(e)))?;
    rows.iter()
        .map(|row| serde_json::from_slice::<Passkey>(&row.passkey))
        .collect::<Result<_, _>>()
        .map_err(|e| Box::new(json_failure(format!("a stored passkey doesn't parse: {e}"))))
}

/// `POST /account/passkeys/sign-in/start`: a discoverable authentication
/// ceremony that identifies the account from the passkey itself.
async fn sign_in_start<B: Backend>(
    State(state): State<AppState<B>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let accounts = &state.accounts;
    if let Err(response) = json_body(accounts, &headers, body).await {
        return *response;
    }
    let webauthn = accounts.webauthn.as_ref().expect("checked in json_body");
    let (mut options, authentication) = match webauthn.start_discoverable_authentication() {
        Ok(started) => started,
        Err(error) => return json_failure(error),
    };
    // `start_discoverable_authentication` sets `mediation: Conditional` for
    // autofill UI; our sign-in button opens the modal passkey picker instead.
    options.mediation = None;
    let state_bytes = match serde_json::to_vec(&authentication) {
        Ok(bytes) => bytes,
        Err(error) => return json_failure(error),
    };
    match state
        .store
        .begin_ceremony(CeremonyKind::SignIn, None, None, state_bytes)
        .await
    {
        Ok(ceremony) => json_reply(
            StatusCode::OK,
            json!({ "ceremony": ceremony.to_base64url(), "options": options }),
        ),
        Err(error) => json_failure(error),
    }
}

/// `POST /account/passkeys/sign-in/finish`: checks the discoverable assertion,
/// moves the passkey's counter and starts a web session.
async fn sign_in_finish<B: Backend>(
    State(state): State<AppState<B>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let accounts = &state.accounts;
    let value = match json_body(accounts, &headers, body).await {
        Ok(value) => value,
        Err(response) => return *response,
    };
    let Some(id) = json_ceremony(&value) else {
        return expired_ceremony();
    };
    let Ok(credential) = serde_json::from_value::<PublicKeyCredential>(value["credential"].clone())
    else {
        return passkey_refused();
    };
    let row = match state.store.finish_ceremony(id, CeremonyKind::SignIn).await {
        Ok(Some(row)) => row,
        Ok(None) => return expired_ceremony(),
        Err(error) => return json_failure(error),
    };
    let Ok(authentication) = serde_json::from_slice::<DiscoverableAuthentication>(&row.state)
    else {
        return json_failure("a stored ceremony doesn't parse");
    };
    let webauthn = accounts.webauthn.as_ref().expect("checked in json_body");
    let Ok((user_id, cred_id)) = webauthn.identify_discoverable_authentication(&credential) else {
        return passkey_refused();
    };
    let stored = match state.store.passkey(cred_id.to_vec()).await {
        Ok(Some(stored)) => stored,
        Ok(None) => return passkey_refused(),
        Err(error) => return json_failure(error),
    };
    match user_handle(&state.store, stored.account) {
        Ok(expected) if expected == user_id => {}
        Ok(_) => return passkey_refused(),
        Err(error) => return json_failure(error),
    }
    let Ok(mut passkey) = serde_json::from_slice::<Passkey>(&stored.passkey) else {
        return json_failure("a stored passkey doesn't parse");
    };
    let Ok(result) = webauthn.finish_discoverable_authentication(
        &credential,
        authentication,
        &[DiscoverableKey::from(&passkey)],
    ) else {
        return passkey_refused();
    };
    if passkey.update_credential(&result) == Some(true) {
        let bytes = match serde_json::to_vec(&passkey) {
            Ok(bytes) => bytes,
            Err(error) => return json_failure(error),
        };
        if let Err(error) = state
            .store
            .update_passkey(stored.credential_id, bytes)
            .await
        {
            return json_failure(error);
        }
    }
    match state.store.start_web_session(stored.account).await {
        Ok(session) => with_cookie(
            json_reply(StatusCode::OK, json!({ "status": "signed_in" })),
            session_cookie(accounts, &session),
        ),
        Err(error) => json_failure(error),
    }
}

fn not_signed_in() -> Response {
    json_error(StatusCode::UNAUTHORIZED, "unauthorized", "Sign in first.")
}

/// `POST /account/passkeys/add/start`: a registration ceremony for another
/// passkey of the signed-in account.
async fn add_start<B: Backend>(
    State(state): State<AppState<B>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let accounts = &state.accounts;
    if let Err(response) = json_body(accounts, &headers, body).await {
        return *response;
    }
    let account = match signed_in(&state.store, &headers).await {
        Ok(Some((account, _))) => account,
        Ok(None) => return not_signed_in(),
        Err(error) => return json_failure(error),
    };
    let email = match state.store.account_email(account).await {
        Ok(Some(email)) => email,
        Ok(None) => return not_signed_in(),
        Err(error) => return json_failure(error),
    };
    let existing = match account_passkeys(&state.store, account).await {
        Ok(passkeys) => passkeys.iter().map(|p| p.cred_id().clone()).collect(),
        Err(response) => return *response,
    };
    let handle = match user_handle(&state.store, account) {
        Ok(handle) => handle,
        Err(error) => return json_failure(error),
    };
    let webauthn = accounts.webauthn.as_ref().expect("checked in json_body");
    let (mut options, registration) =
        match webauthn.start_passkey_registration(handle, &email, &email, Some(existing)) {
            Ok(started) => started,
            Err(error) => return json_failure(error),
        };
    require_discoverable(&mut options);
    let state_bytes = match serde_json::to_vec(&registration) {
        Ok(bytes) => bytes,
        Err(error) => return json_failure(error),
    };
    match state
        .store
        .begin_ceremony(CeremonyKind::AddPasskey, Some(account), None, state_bytes)
        .await
    {
        Ok(ceremony) => json_reply(
            StatusCode::OK,
            json!({ "ceremony": ceremony.to_base64url(), "options": options }),
        ),
        Err(error) => json_failure(error),
    }
}

/// `POST /account/passkeys/add/finish`: checks the new passkey and adds it
/// to the signed-in account.
async fn add_finish<B: Backend>(
    State(state): State<AppState<B>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let accounts = &state.accounts;
    let value = match json_body(accounts, &headers, body).await {
        Ok(value) => value,
        Err(response) => return *response,
    };
    let account = match signed_in(&state.store, &headers).await {
        Ok(Some((account, _))) => account,
        Ok(None) => return not_signed_in(),
        Err(error) => return json_failure(error),
    };
    let Some(id) = json_ceremony(&value) else {
        return expired_ceremony();
    };
    let Ok(credential) =
        serde_json::from_value::<RegisterPublicKeyCredential>(value["credential"].clone())
    else {
        return passkey_refused();
    };
    let row = match state
        .store
        .finish_ceremony(id, CeremonyKind::AddPasskey)
        .await
    {
        Ok(Some(row)) if row.account == Some(account) => row,
        Ok(_) => return expired_ceremony(),
        Err(error) => return json_failure(error),
    };
    let Ok(registration) = serde_json::from_slice::<PasskeyRegistration>(&row.state) else {
        return json_failure("a stored ceremony doesn't parse");
    };
    let webauthn = accounts.webauthn.as_ref().expect("checked in json_body");
    let Ok(passkey) = webauthn.finish_passkey_registration(&credential, &registration) else {
        return passkey_refused();
    };
    let bytes = match serde_json::to_vec(&passkey) {
        Ok(bytes) => bytes,
        Err(error) => return json_failure(error),
    };
    match state
        .store
        .add_passkey(PasskeyRow {
            credential_id: passkey.cred_id().to_vec(),
            account,
            passkey: bytes,
        })
        .await
    {
        Ok(true) => json_reply(StatusCode::OK, json!({ "status": "added" })),
        Ok(false) => json_error(
            StatusCode::CONFLICT,
            "passkey_taken",
            "That passkey already signs in to an account.",
        ),
        Err(error) => json_failure(error),
    }
}

const ACCOUNT_CSS: &str = include_str!("../../assets/account.css");
const ACCOUNT_JS: &str = include_str!("../../assets/account.js");
const EMAIL_LINK_JS: &str = include_str!("../../assets/email_link.js");
const MANROPE_LATIN_WOFF2: &[u8] =
    include_bytes!("../../assets/fonts/manrope-latin-wght-normal.woff2");
const MANROPE_LATIN_EXT_WOFF2: &[u8] =
    include_bytes!("../../assets/fonts/manrope-latin-ext-wght-normal.woff2");

/// `GET /account/assets/{file}`: the page style, fonts and scripts, which
/// the server embeds, and the account-web build with its notices.
async fn asset<B: Backend>(State(state): State<AppState<B>>, Path(file): Path<String>) -> Response {
    let reply_with_cache = |content_type: &'static str, cache: &'static str, body: Vec<u8>| {
        (
            StatusCode::OK,
            [
                (CONTENT_TYPE, HeaderValue::from_static(content_type)),
                (CACHE_CONTROL, HeaderValue::from_static(cache)),
            ],
            body,
        )
            .into_response()
    };
    let reply = |content_type: &'static str, body: Vec<u8>| {
        reply_with_cache(content_type, "no-cache", body)
    };
    match file.as_str() {
        "account.css" => return reply("text/css; charset=utf-8", ACCOUNT_CSS.into()),
        "account.js" => return reply("text/javascript; charset=utf-8", ACCOUNT_JS.into()),
        "email_link.js" => return reply("text/javascript; charset=utf-8", EMAIL_LINK_JS.into()),
        "manrope-latin-wght-normal.woff2" => {
            return reply_with_cache(
                "font/woff2",
                "public, max-age=31536000, immutable",
                MANROPE_LATIN_WOFF2.to_vec(),
            );
        }
        "manrope-latin-ext-wght-normal.woff2" => {
            return reply_with_cache(
                "font/woff2",
                "public, max-age=31536000, immutable",
                MANROPE_LATIN_EXT_WOFF2.to_vec(),
            );
        }
        _ => {}
    }
    let found = BUILT_ASSETS.iter().find(|(name, _)| *name == file);
    let (Some((name, content_type)), Some(dir)) = (found, state.accounts.assets.as_ref()) else {
        return (StatusCode::NOT_FOUND, "no such file").into_response();
    };
    match tokio::fs::read(dir.join(name)).await {
        Ok(bytes) => reply(content_type, bytes),
        Err(_) => (StatusCode::NOT_FOUND, "no such file").into_response(),
    }
}

/// Deletes sign-in rows 10 minutes after the store issued them, checking
/// every 10 seconds, until the server stops.
pub fn spawn_expiry<B: Backend>(store: Arc<Store<B>>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(10));
        loop {
            tick.tick().await;
            if let Err(error) = store.delete_expired().await {
                tracing::error!(cause = %error, "deleting expired sign-in rows failed");
            }
        }
    })
}
