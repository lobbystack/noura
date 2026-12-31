//! Async CalDAV HTTP client with strict redirect, TLS downgrade, and size caps.

use std::fmt;
use std::time::Duration;

use base64::Engine as _;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, ETAG, IF_MATCH, IF_NONE_MATCH, LOCATION};
use reqwest::{Client, Method, Response, StatusCode, redirect};
use url::Url;
use zeroize::Zeroizing;

use crate::CalDavError;
use crate::url_policy::{check_redirect, normalize_server_url, resolve_href, well_known_url};
use crate::xml::{
    MAX_XML_BYTES, RemoteCalendar, RemoteEventData, RemoteItemMeta, is_valid_sync_token_error,
    parse_calendar_home_href, parse_calendars, parse_multiget_response, parse_principal_href,
    parse_sync_response, propfind_calendars, propfind_home_set, propfind_principal,
    report_calendar_multiget, report_calendar_query_etags_for, report_sync_collection,
};

const MAX_REDIRECTS: usize = 5;
const MULTIGET_BATCH: usize = 50;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// CalDAV Basic authentication credentials with password zeroization on drop.
#[derive(Clone)]
pub struct CalDavCredentials {
    pub username: String,
    pub password: Zeroizing<String>,
}

impl fmt::Debug for CalDavCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CalDavCredentials")
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .finish()
    }
}

impl CalDavCredentials {
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: Zeroizing::new(password.into()),
        }
    }

    fn basic_header(&self) -> Zeroizing<String> {
        let raw = Zeroizing::new(format!("{}:{}", self.username, self.password.as_str()));
        let encoded = base64::engine::general_purpose::STANDARD.encode(raw.as_bytes());
        Zeroizing::new(format!("Basic {encoded}"))
    }
}

/// Output of CalDAV server discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryResult {
    pub server_url: Url,
    pub home_url: Url,
    pub calendars: Vec<RemoteCalendar>,
}

/// Result of checking a remote calendar for changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalendarChanges {
    /// Server `ctag` matches our stored `ctag`, so no items changed.
    Unchanged,
    /// Incremental delta from `sync-collection`.
    Delta {
        changed: Vec<RemoteItemMeta>,
        deleted_hrefs: Vec<String>,
        sync_token: Option<String>,
    },
    /// Full listing from `calendar-query` (items absent from `all` were deleted remotely).
    Full {
        all: Vec<RemoteItemMeta>,
        sync_token: Option<String>,
    },
}

/// Result of uploading an event with `PUT`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PutOutcome {
    Saved { etag: Option<String> },
    Conflict,
}

/// Result of deleting an event with `DELETE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteOutcome {
    Deleted,
    Conflict,
}

/// HTTP client speaking CalDAV (`PROPFIND`, `REPORT`, `PUT`, `DELETE`).
pub struct CalDavClient {
    http: Client,
    credentials: CalDavCredentials,
}

impl CalDavClient {
    /// Build a new CalDAV client that disables automatic redirects so every
    /// redirect hop is validated for HTTPS downgrades and credential stripping.
    pub fn new(credentials: CalDavCredentials) -> Result<Self, CalDavError> {
        let http = Client::builder()
            .redirect(redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .user_agent(concat!("Noura/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| CalDavError::Network)?;
        Ok(Self { http, credentials })
    }

    /// Discover the principal URL, calendar home set, and `VEVENT`-capable calendars.
    pub async fn discover(&self, raw_server_url: &str) -> Result<DiscoveryResult, CalDavError> {
        let server_url = normalize_server_url(raw_server_url)?;
        let principal_body = propfind_principal();

        // Try RFC 6764 well-known discovery first, then the entered URL directly.
        let mut discovery_url = server_url.clone();
        let mut principal_url = None;

        if let Some(wk) = well_known_url(&server_url)
            && wk != server_url
            && let Ok((final_url, resp)) = self
                .send_dav(
                    Method::from_bytes(b"PROPFIND").expect("valid method"),
                    wk,
                    Some("0"),
                    Some(("application/xml; charset=utf-8", principal_body.clone())),
                    &[],
                )
                .await
        {
            if resp.status() == StatusCode::UNAUTHORIZED {
                return Err(CalDavError::Unauthorized);
            }
            if resp.status().is_success() || resp.status() == StatusCode::MULTI_STATUS {
                let text = read_capped_text(resp, MAX_XML_BYTES).await?;
                principal_url = parse_principal_href(&text, &final_url)?;
                discovery_url = final_url;
            }
        }

        if principal_url.is_none() {
            let (final_url, resp) = self
                .send_dav(
                    Method::from_bytes(b"PROPFIND").expect("valid method"),
                    server_url.clone(),
                    Some("0"),
                    Some(("application/xml; charset=utf-8", principal_body)),
                    &[],
                )
                .await?;
            check_auth_status(resp.status())?;
            if resp.status().is_success() || resp.status() == StatusCode::MULTI_STATUS {
                let text = read_capped_text(resp, MAX_XML_BYTES).await?;
                principal_url = parse_principal_href(&text, &final_url)?;
                discovery_url = final_url;
            }
        }

        let target_for_home = principal_url.unwrap_or_else(|| discovery_url.clone());
        let (home_base, home_resp) = self
            .send_dav(
                Method::from_bytes(b"PROPFIND").expect("valid method"),
                target_for_home.clone(),
                Some("0"),
                Some(("application/xml; charset=utf-8", propfind_home_set())),
                &[],
            )
            .await?;
        check_auth_status(home_resp.status())?;

        let home_url =
            if home_resp.status().is_success() || home_resp.status() == StatusCode::MULTI_STATUS {
                let text = read_capped_text(home_resp, MAX_XML_BYTES).await?;
                parse_calendar_home_href(&text, &home_base)?.unwrap_or(target_for_home)
            } else {
                target_for_home
            };

        let (cal_base, cal_resp) = self
            .send_dav(
                Method::from_bytes(b"PROPFIND").expect("valid method"),
                home_url.clone(),
                Some("1"),
                Some(("application/xml; charset=utf-8", propfind_calendars())),
                &[],
            )
            .await?;
        check_auth_status(cal_resp.status())?;
        if !cal_resp.status().is_success() && cal_resp.status() != StatusCode::MULTI_STATUS {
            return Err(CalDavError::DiscoveryFailed);
        }
        let xml = read_capped_text(cal_resp, MAX_XML_BYTES).await?;
        let calendars = parse_calendars(&xml, &cal_base)?;

        Ok(DiscoveryResult {
            server_url,
            home_url,
            calendars,
        })
    }

    /// List changed and deleted items in `calendar` using `sync-collection`, `ctag`,
    /// or `calendar-query` fallback (querying `VEVENT`, `VTODO`, or both depending
    /// on the collection's advertised component support).
    pub async fn list_changed(
        &self,
        calendar: &RemoteCalendar,
        prev_sync_token: Option<&str>,
        prev_ctag: Option<&str>,
    ) -> Result<CalendarChanges, CalDavError> {
        if let Some(token) = prev_sync_token.filter(|t| !t.is_empty()) {
            let body = report_sync_collection(token);
            let (_, resp) = self
                .send_dav(
                    Method::from_bytes(b"REPORT").expect("valid method"),
                    calendar.url.clone(),
                    Some("1"),
                    Some(("application/xml; charset=utf-8", body)),
                    &[],
                )
                .await?;
            check_auth_status(resp.status())?;
            if resp.status().is_success() || resp.status() == StatusCode::MULTI_STATUS {
                let xml = read_capped_text(resp, MAX_XML_BYTES).await?;
                let parsed = parse_sync_response(&xml)?;
                return Ok(CalendarChanges::Delta {
                    changed: parsed.changed,
                    deleted_hrefs: parsed.deleted_hrefs,
                    sync_token: parsed.sync_token.or_else(|| calendar.sync_token.clone()),
                });
            }
            let status = resp.status();
            let err_body = read_capped_text(resp, MAX_XML_BYTES)
                .await
                .unwrap_or_default();
            let should_fallback = matches!(
                status,
                StatusCode::FORBIDDEN
                    | StatusCode::PRECONDITION_FAILED
                    | StatusCode::BAD_REQUEST
                    | StatusCode::NOT_FOUND
                    | StatusCode::METHOD_NOT_ALLOWED
                    | StatusCode::NOT_IMPLEMENTED
            ) || is_valid_sync_token_error(&err_body);
            if !should_fallback {
                return Err(CalDavError::HttpStatus(status.as_u16()));
            }
        } else if let (Some(prev), Some(curr)) = (prev_ctag, calendar.ctag.as_deref())
            && !prev.is_empty()
            && prev == curr
        {
            return Ok(CalendarChanges::Unchanged);
        }

        let mut all = Vec::new();
        let mut sync_token = calendar.sync_token.clone();
        let mut components = Vec::new();
        if calendar.supports_events {
            components.push("VEVENT");
        }
        if calendar.supports_tasks {
            components.push("VTODO");
        }
        if components.is_empty() {
            components.push("VEVENT");
        }
        for component in components {
            let (_, resp) = self
                .send_dav(
                    Method::from_bytes(b"REPORT").expect("valid method"),
                    calendar.url.clone(),
                    Some("1"),
                    Some((
                        "application/xml; charset=utf-8",
                        report_calendar_query_etags_for(component),
                    )),
                    &[],
                )
                .await?;
            check_auth_status(resp.status())?;
            if !resp.status().is_success() && resp.status() != StatusCode::MULTI_STATUS {
                return Err(CalDavError::HttpStatus(resp.status().as_u16()));
            }
            let xml = read_capped_text(resp, MAX_XML_BYTES).await?;
            let parsed = parse_sync_response(&xml)?;
            if parsed.sync_token.is_some() {
                sync_token = parsed.sync_token;
            }
            for item in parsed.changed {
                if !all
                    .iter()
                    .any(|existing: &RemoteItemMeta| existing.href == item.href)
                {
                    all.push(item);
                }
            }
        }
        Ok(CalendarChanges::Full { all, sync_token })
    }

    /// Fetch `.ics` bodies for `hrefs` in batches using `calendar-multiget`.
    pub async fn fetch_events(
        &self,
        calendar_url: &Url,
        hrefs: &[String],
    ) -> Result<Vec<RemoteEventData>, CalDavError> {
        let mut results = Vec::with_capacity(hrefs.len());
        for chunk in hrefs.chunks(MULTIGET_BATCH) {
            let body = report_calendar_multiget(chunk);
            let (_, resp) = self
                .send_dav(
                    Method::from_bytes(b"REPORT").expect("valid method"),
                    calendar_url.clone(),
                    Some("1"),
                    Some(("application/xml; charset=utf-8", body)),
                    &[],
                )
                .await?;
            check_auth_status(resp.status())?;
            if !resp.status().is_success() && resp.status() != StatusCode::MULTI_STATUS {
                return Err(CalDavError::HttpStatus(resp.status().as_u16()));
            }
            let xml = read_capped_text(resp, MAX_XML_BYTES).await?;
            results.extend(parse_multiget_response(&xml)?);
        }
        Ok(results)
    }

    /// Create (`expected_etag == None`, `If-None-Match: *`) or update
    /// (`expected_etag == Some(etag)`, `If-Match: <etag>`) an event resource.
    pub async fn put_event(
        &self,
        event_url: &Url,
        ics: &str,
        expected_etag: Option<&str>,
    ) -> Result<PutOutcome, CalDavError> {
        let extra = match expected_etag {
            Some(etag) => vec![(IF_MATCH, etag.to_owned())],
            None => vec![(IF_NONE_MATCH, "*".to_owned())],
        };
        let (_, resp) = self
            .send_dav(
                Method::PUT,
                event_url.clone(),
                None,
                Some(("text/calendar; charset=utf-8", ics.to_owned())),
                &extra,
            )
            .await?;
        check_auth_status(resp.status())?;
        if resp.status() == StatusCode::PRECONDITION_FAILED {
            return Ok(PutOutcome::Conflict);
        }
        if !resp.status().is_success() {
            return Err(CalDavError::HttpStatus(resp.status().as_u16()));
        }
        let etag = resp
            .headers()
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        Ok(PutOutcome::Saved { etag })
    }

    /// Delete a remote event resource guarded by `If-Match` when an ETag is known.
    pub async fn delete_event(
        &self,
        event_url: &Url,
        expected_etag: Option<&str>,
    ) -> Result<DeleteOutcome, CalDavError> {
        let extra = match expected_etag {
            Some(etag) => vec![(IF_MATCH, etag.to_owned())],
            None => Vec::new(),
        };
        let (_, resp) = self
            .send_dav(Method::DELETE, event_url.clone(), None, None, &extra)
            .await?;
        check_auth_status(resp.status())?;
        if resp.status() == StatusCode::PRECONDITION_FAILED {
            return Ok(DeleteOutcome::Conflict);
        }
        if resp.status().is_success() || resp.status() == StatusCode::NOT_FOUND {
            return Ok(DeleteOutcome::Deleted);
        }
        Err(CalDavError::HttpStatus(resp.status().as_u16()))
    }

    async fn send_dav(
        &self,
        method: Method,
        mut url: Url,
        depth: Option<&str>,
        body: Option<(&str, String)>,
        extra_headers: &[(reqwest::header::HeaderName, String)],
    ) -> Result<(Url, Response), CalDavError> {
        let mut send_auth = true;
        let auth_value = self.credentials.basic_header();

        for _ in 0..=MAX_REDIRECTS {
            let mut req = self.http.request(method.clone(), url.clone());
            if send_auth {
                req = req.header(AUTHORIZATION, auth_value.as_str());
            }
            if let Some(d) = depth {
                req = req.header("Depth", d);
            }
            if let Some((ct, ref content)) = body {
                req = req.header(CONTENT_TYPE, ct).body(content.clone());
            }
            for (name, value) in extra_headers {
                req = req.header(name, value.as_str());
            }
            let resp = req.send().await.map_err(|_| CalDavError::Network)?;
            if !resp.status().is_redirection() {
                return Ok((url, resp));
            }
            let Some(location) = resp.headers().get(LOCATION).and_then(|v| v.to_str().ok()) else {
                return Ok((url, resp));
            };
            let next = resolve_href(&url, location)?;
            let keep_auth = check_redirect(&url, &next)?;
            send_auth = send_auth && keep_auth;
            url = next;
        }

        Err(CalDavError::TooManyRedirects)
    }
}

fn check_auth_status(status: StatusCode) -> Result<(), CalDavError> {
    if status == StatusCode::UNAUTHORIZED {
        Err(CalDavError::Unauthorized)
    } else {
        Ok(())
    }
}

async fn read_capped_text(mut resp: Response, limit: usize) -> Result<String, CalDavError> {
    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|_| CalDavError::Network)? {
        if buf.len().saturating_add(chunk.len()) > limit {
            return Err(CalDavError::ResponseTooLarge);
        }
        buf.extend_from_slice(&chunk);
    }
    String::from_utf8(buf).map_err(|_| CalDavError::MalformedResponse)
}
