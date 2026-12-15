//! Sign-ins as a storageState: every cookie, each origin's local storage
//! and the open tabs, in Playwright's format with the tabs added.
//!
//! A Chrome profile can't move between machines, because Chrome encrypts
//! its cookies with a key the operating system holds. The state travels
//! instead (ADR 0013): `Storage.getCookies` reads every cookie, HttpOnly
//! ones included, and `DOMStorage` reads each origin's local storage from
//! a page of that origin. The controller opens such a page in a tab of its
//! own and answers its request locally through `Fetch`, so reading or
//! writing local storage reaches no server.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::cdp::{CdpError, Event};
use super::{BrowserError, Inner, MAX_STORAGE_ORIGINS, Result, Session, TabId};

/// The format version this build writes.
pub const STATE_VERSION: u32 = 1;

/// An Orb's sign-ins and open tabs. It holds credentials: keep it out of
/// workspace files, logs and SQLite, and encrypt it before it leaves the
/// device (ticket 30). `Debug` prints counts only.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageState {
    pub version: u32,
    pub cookies: Vec<StoredCookie>,
    pub origins: Vec<OriginStorage>,
    /// The open tabs' addresses, in order.
    pub tabs: Vec<String>,
}

impl fmt::Debug for StorageState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StorageState")
            .field("version", &self.version)
            .field("cookies", &self.cookies.len())
            .field("origins", &self.origins.len())
            .field("tabs", &self.tabs.len())
            .finish()
    }
}

/// One cookie, as Playwright stores it.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredCookie {
    pub name: String,
    pub value: String,
    /// A leading dot covers subdomains; without one the cookie belongs to
    /// that host only.
    pub domain: String,
    pub path: String,
    /// Seconds since 1970, or -1 for a cookie that lasts the session.
    pub expires: f64,
    pub http_only: bool,
    pub secure: bool,
    /// `Strict`, `Lax` or `None`, when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_site: Option<String>,
    /// The top-level site of a partitioned cookie, as CDP gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition_key: Option<Value>,
}

impl fmt::Debug for StoredCookie {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredCookie")
            .field("name", &self.name)
            .field("domain", &self.domain)
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// One origin's local storage.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OriginStorage {
    /// Such as `https://example.com`.
    pub origin: String,
    pub local_storage: Vec<StorageItem>,
}

impl fmt::Debug for OriginStorage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OriginStorage")
            .field("origin", &self.origin)
            .field("items", &self.local_storage.len())
            .finish()
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageItem {
    pub name: String,
    pub value: String,
}

pub(super) async fn export(inner: &Arc<Inner>, session: &Session) -> Result<StorageState> {
    let answer = session
        .cdp
        .call("Storage.getCookies", json!({}), None)
        .await
        .map_err(BrowserError::cdp("Storage.getCookies"))?;
    let cookies: Vec<StoredCookie> = answer["cookies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(read_cookie)
        .collect();
    let tabs = inner
        .tabs
        .lock()
        .expect("tabs")
        .list
        .iter()
        .map(|tab| tab.url.clone())
        .collect::<Vec<_>>();

    // Every origin a tab visited, each open tab's, and each cookie's.
    let mut candidates: BTreeSet<String> = inner.origins.lock().expect("origins").clone();
    for url in &tabs {
        if let Some(origin) = web_origin(url) {
            candidates.insert(origin);
        }
    }
    for cookie in &cookies {
        let host = cookie.domain.trim_start_matches('.');
        if host.is_empty() {
            continue;
        }
        candidates.insert(format!("https://{host}"));
        if !cookie.secure {
            candidates.insert(format!("http://{host}"));
        }
    }

    let mut origins = Vec::new();
    if !candidates.is_empty() {
        let page = StoragePage::open(inner, session).await?;
        let result = async {
            for origin in candidates.iter().take(MAX_STORAGE_ORIGINS) {
                if !page.visit(origin).await {
                    continue;
                }
                let items = page
                    .call(
                        "DOMStorage.getDOMStorageItems",
                        json!({"storageId": {"securityOrigin": origin, "isLocalStorage": true}}),
                    )
                    .await;
                let Ok(items) = items else {
                    continue;
                };
                let local_storage: Vec<StorageItem> = items["entries"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|pair| {
                        Some(StorageItem {
                            name: pair.get(0)?.as_str()?.to_owned(),
                            value: pair.get(1)?.as_str()?.to_owned(),
                        })
                    })
                    .collect();
                if !local_storage.is_empty() {
                    origins.push(OriginStorage {
                        origin: origin.clone(),
                        local_storage,
                    });
                }
            }
            Ok::<(), BrowserError>(())
        }
        .await;
        page.close().await;
        result?;
    }
    Ok(StorageState {
        version: STATE_VERSION,
        cookies,
        origins,
        tabs,
    })
}

pub(super) async fn import(inner: &Arc<Inner>, state: &StorageState) -> Result<()> {
    // A fresh profile: nothing of the old one stays.
    inner.close_session(None).await;
    {
        let mut tabs = inner.tabs.lock().expect("tabs");
        tabs.list.clear();
    }
    inner.active.send_replace(None);
    inner.origins.lock().expect("origins").clear();
    inner.reload.lock().expect("reload").take();
    if inner.profile.exists() {
        std::fs::remove_dir_all(&inner.profile)
            .map_err(BrowserError::io("couldn't clear the browser's profile"))?;
    }
    super::create_private_dir(&inner.profile)?;

    let session = inner.ensure_session().await?;
    let cookies: Vec<Value> = state.cookies.iter().map(cookie_param).collect();
    if !cookies.is_empty() {
        // A browser process that just started can be slow to take its
        // first browser-wide command, as Chrome on Windows Server is; a
        // timeout tries again before giving up.
        let mut attempt = 0;
        loop {
            attempt += 1;
            match session
                .cdp
                .call("Storage.setCookies", json!({"cookies": cookies}), None)
                .await
            {
                Ok(_) => break,
                Err(CdpError::Timeout) if attempt < 3 => {
                    tokio::time::sleep(Duration::from_millis(500 * attempt)).await;
                }
                Err(error) => {
                    return Err(BrowserError::cdp("Storage.setCookies")(error));
                }
            }
        }
    }
    let with_items: Vec<&OriginStorage> = state
        .origins
        .iter()
        .filter(|origin| !origin.local_storage.is_empty())
        .collect();
    if !with_items.is_empty() {
        let page = StoragePage::open(inner, &session).await?;
        let result = async {
            for origin in with_items {
                if !page.visit(&origin.origin).await {
                    continue;
                }
                for item in &origin.local_storage {
                    page.call(
                        "DOMStorage.setDOMStorageItem",
                        json!({
                            "storageId": {"securityOrigin": origin.origin, "isLocalStorage": true},
                            "key": item.name,
                            "value": item.value,
                        }),
                    )
                    .await?;
                }
                inner
                    .origins
                    .lock()
                    .expect("origins")
                    .insert(origin.origin.clone());
            }
            Ok::<(), BrowserError>(())
        }
        .await;
        page.close().await;
        result?;
    }

    // The tabs open last, so their pages find the cookies and storage.
    if state.tabs.is_empty() {
        return Ok(());
    }
    let ids: Vec<(TabId, String)> = {
        let mut tabs = inner.tabs.lock().expect("tabs");
        tabs.list.clear();
        state
            .tabs
            .iter()
            .map(|url| (tabs.add(None, url.clone()), url.clone()))
            .collect()
    };
    inner.active.send_replace(ids.first().map(|(id, _)| *id));
    inner.restore_tabs(&session, ids).await
}

fn read_cookie(cookie: &Value) -> Option<StoredCookie> {
    let expires = if cookie["session"].as_bool() == Some(true) {
        -1.0
    } else {
        cookie["expires"].as_f64().unwrap_or(-1.0)
    };
    Some(StoredCookie {
        name: cookie["name"].as_str()?.to_owned(),
        value: cookie["value"].as_str()?.to_owned(),
        domain: cookie["domain"].as_str()?.to_owned(),
        path: cookie["path"].as_str().unwrap_or("/").to_owned(),
        expires,
        http_only: cookie["httpOnly"].as_bool().unwrap_or(false),
        secure: cookie["secure"].as_bool().unwrap_or(false),
        same_site: cookie["sameSite"].as_str().map(str::to_owned),
        partition_key: cookie
            .get("partitionKey")
            .filter(|key| !key.is_null())
            .cloned(),
    })
}

/// `Storage.setCookies`' form of a cookie. A host-only cookie is set by
/// URL, which keeps it host-only; a `domain` would widen it to subdomains.
fn cookie_param(cookie: &StoredCookie) -> Value {
    let mut param = json!({
        "name": cookie.name,
        "value": cookie.value,
        "path": cookie.path,
        "secure": cookie.secure,
        "httpOnly": cookie.http_only,
    });
    if cookie.domain.starts_with('.') {
        param["domain"] = json!(cookie.domain);
    } else {
        let scheme = if cookie.secure { "https" } else { "http" };
        param["url"] = json!(format!("{scheme}://{}{}", cookie.domain, cookie.path));
    }
    if cookie.expires >= 0.0 {
        param["expires"] = json!(cookie.expires);
    }
    if let Some(same_site) = &cookie.same_site {
        param["sameSite"] = json!(same_site);
    }
    if let Some(key) = &cookie.partition_key {
        param["partitionKey"] = key.clone();
    }
    param
}

fn web_origin(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.origin().ascii_serialization())
}

/// A tab of the controller's own, never listed, whose requests the
/// controller answers with an empty page.
struct StoragePage<'a> {
    session: &'a Session,
    target: String,
    id: String,
    /// The origin `visit` is loading; requests elsewhere fail.
    expected: Arc<std::sync::Mutex<String>>,
    answering: tokio::task::JoinHandle<()>,
}

impl<'a> StoragePage<'a> {
    async fn open(inner: &Inner, session: &'a Session) -> Result<Self> {
        let created = session
            .cdp
            .call("Target.createTarget", json!({"url": "about:blank"}), None)
            .await
            .map_err(BrowserError::cdp("Target.createTarget"))?;
        let target = created["targetId"].as_str().unwrap_or_default().to_owned();
        inner
            .internal
            .lock()
            .expect("internal")
            .insert(target.clone());
        let attached = session
            .cdp
            .call(
                "Target.attachToTarget",
                json!({"targetId": target, "flatten": true}),
                None,
            )
            .await
            .map_err(BrowserError::cdp("Target.attachToTarget"))?;
        let id = attached["sessionId"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        inner.internal.lock().expect("internal").insert(id.clone());
        let wanted = id.clone();
        let mut paused = session.cdp.subscribe(move |event: &Event| {
            event.method == "Fetch.requestPaused"
                && event.session.as_deref() == Some(wanted.as_str())
        });
        let cdp = session.cdp.clone();
        let answer_id = id.clone();
        let expected = Arc::new(std::sync::Mutex::new(String::new()));
        let wanted_origin = expected.clone();
        let answering = tokio::spawn(async move {
            let empty =
                base64::engine::general_purpose::STANDARD.encode("<!doctype html><title></title>");
            while let Some(event) = paused.recv().await {
                let request = event.params["requestId"].clone();
                // Only the origin being visited gets the empty page. An
                // upgrade to https fails, so Chrome falls back to http.
                let same_origin = event.params["request"]["url"]
                    .as_str()
                    .and_then(web_origin)
                    .is_some_and(|origin| *wanted_origin.lock().expect("origin") == origin);
                let navigation = event.params["resourceType"] == "Document" && same_origin;
                let (method, params) = if navigation {
                    (
                        "Fetch.fulfillRequest",
                        json!({
                            "requestId": request,
                            "responseCode": 200,
                            "responseHeaders": [{"name": "Content-Type", "value": "text/html"}],
                            "body": empty,
                        }),
                    )
                } else {
                    (
                        "Fetch.failRequest",
                        json!({"requestId": request, "errorReason": "ConnectionRefused"}),
                    )
                };
                let _ = cdp.call(method, params, Some(&answer_id)).await;
            }
        });
        let page = Self {
            session,
            target,
            id,
            expected,
            answering,
        };
        for (method, params) in [
            ("Page.enable", json!({})),
            ("Network.enable", json!({})),
            ("Network.setBypassServiceWorker", json!({"bypass": true})),
            ("Fetch.enable", json!({"patterns": [{"urlPattern": "*"}]})),
        ] {
            if let Err(error) = page.call(method, params).await {
                page.close().await;
                return Err(error);
            }
        }
        Ok(page)
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value> {
        self.session
            .cdp
            .call(method, params, Some(&self.id))
            .await
            .map_err(BrowserError::cdp(method))
    }

    /// Loads an empty page of `origin`. Returns whether the page landed
    /// there; Chrome may first try `https` for an `http` origin, which the
    /// empty answer lands on instead.
    async fn visit(&self, origin: &str) -> bool {
        *self.expected.lock().expect("origin") = origin.to_owned();
        // Chrome on a slow machine, as under emulation on Windows on Arm,
        // may not land on the page within one try; a miss tries again.
        for attempt in 0..3 {
            let navigated = self
                .session
                .cdp
                .call_within(
                    "Page.navigate",
                    json!({"url": format!("{origin}/")}),
                    Some(&self.id),
                    Duration::from_secs(10),
                )
                .await;
            if navigated.is_ok_and(|result| result["errorText"].as_str().is_none_or(str::is_empty))
                && let Ok(location) = self
                    .call(
                        "Runtime.evaluate",
                        json!({"expression": "location.origin", "returnByValue": true}),
                    )
                    .await
                && location["result"]["value"].as_str() == Some(origin)
            {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(300 * (attempt + 1))).await;
        }
        false
    }

    /// Closes the tab and waits until Chrome has let it go, so a listing
    /// right after doesn't include it.
    async fn close(self) {
        self.answering.abort();
        let target = self.target.clone();
        let mut destroyed = self.session.cdp.subscribe(move |event: &Event| {
            event.method == "Target.targetDestroyed"
                && event.params["targetId"].as_str() == Some(target.as_str())
        });
        let closed = self
            .session
            .cdp
            .call("Target.closeTarget", json!({"targetId": self.target}), None)
            .await;
        if closed.is_ok() {
            let _ = tokio::time::timeout(Duration::from_secs(5), destroyed.recv()).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_only_cookies_stay_host_only() {
        let mut cookie = StoredCookie {
            name: "sid".into(),
            value: "secret".into(),
            domain: "shop.example".into(),
            path: "/".into(),
            expires: -1.0,
            http_only: true,
            secure: true,
            same_site: Some("Lax".into()),
            partition_key: None,
        };
        let param = cookie_param(&cookie);
        assert_eq!(param["url"], "https://shop.example/");
        assert!(param.get("domain").is_none());
        assert!(param.get("expires").is_none());
        assert_eq!(param["httpOnly"], true);
        cookie.domain = ".example".into();
        cookie.expires = 2_000_000_000.0;
        let param = cookie_param(&cookie);
        assert_eq!(param["domain"], ".example");
        assert_eq!(param["expires"], 2_000_000_000.0);
    }

    #[test]
    fn debug_hides_values() {
        let state = StorageState {
            version: STATE_VERSION,
            cookies: vec![StoredCookie {
                name: "sid".into(),
                value: "secret-value".into(),
                domain: "a.example".into(),
                path: "/".into(),
                expires: -1.0,
                http_only: true,
                secure: false,
                same_site: None,
                partition_key: None,
            }],
            origins: vec![OriginStorage {
                origin: "https://a.example".into(),
                local_storage: vec![StorageItem {
                    name: "token".into(),
                    value: "secret-token".into(),
                }],
            }],
            tabs: vec!["https://a.example/account".into()],
        };
        let printed = format!("{state:?} {:?} {:?}", state.cookies, state.origins);
        assert!(!printed.contains("secret"), "{printed}");
        let json = serde_json::to_value(&state).unwrap();
        assert_eq!(json["cookies"][0]["httpOnly"], true);
        assert_eq!(json["origins"][0]["localStorage"][0]["name"], "token");
    }
}
