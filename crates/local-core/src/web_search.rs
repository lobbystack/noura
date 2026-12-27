//! Web search and page reads for the AI, and the switch that turns them on
//! or off on this device. Web search is on until you turn it off, and
//! needs no key: a search goes to the provider you chat with when it
//! searches itself, or else to the keyless search services. While it is
//! off, a search or a page read fails with nothing sent.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};

use crate::{
    CoreError, CredentialStore, ErrorCategory, KeylessPool, LiveWeb, NativeSearch, ProfileKeys,
    Result, SystemVault, WebAccessLimits, WebAccessProvider, WebAccessProviderConfig,
    WebAccessService, WebFetchInput, WebFetchResponse, WebSearchInput, WebSearchResponse,
};

/// The ID of the web access provider.
pub const WEB_SEARCH_PROVIDER: &str = "web-search";

const SETTINGS_VERSION: u32 = 2;

/// Makes the provider that searches and reads pages for one call: the
/// live web, or a stand-in in tests.
pub trait WebClient: Send + Sync {
    /// The provider that searches with `native` first, when there is one.
    fn provider(&self, native: Option<NativeSearch>) -> Arc<dyn WebAccessProvider>;

    /// The service a search with `native` goes to, as its display name and
    /// host, before the search starts.
    fn search_destination(&self, _native: Option<NativeSearch>) -> (String, String) {
        ("Exa".to_owned(), "mcp.exa.ai".to_owned())
    }
}

/// The live web over HTTPS on this device's network. Its keyless services
/// remember which one answers and which rest for as long as it lives.
#[derive(Default)]
pub struct LiveWebClient {
    pool: Arc<KeylessPool>,
}

impl LiveWebClient {
    pub fn new() -> Self {
        Self::default()
    }
}

impl WebClient for LiveWebClient {
    fn provider(&self, native: Option<NativeSearch>) -> Arc<dyn WebAccessProvider> {
        Arc::new(LiveWeb::https(self.pool.clone(), native))
    }

    fn search_destination(&self, native: Option<NativeSearch>) -> (String, String) {
        if let Some(native) = native {
            let host = native
                .base
                .as_deref()
                .and_then(|base| url::Url::parse(base).ok())
                .and_then(|url| url.host_str().map(str::to_owned))
                .unwrap_or_else(|| native.api.host().to_owned());
            return (native.api.name().to_owned(), host);
        }
        match self.pool.pin() {
            Some(service) => (service.name().to_owned(), service.host().to_owned()),
            None => ("Exa".to_owned(), "mcp.exa.ai".to_owned()),
        }
    }
}

/// A web that fails every call without leaving the computer, for tests
/// that must never reach the network.
#[cfg(any(test, feature = "test-hooks"))]
pub struct OfflineWebClient;

#[cfg(any(test, feature = "test-hooks"))]
impl WebClient for OfflineWebClient {
    fn provider(&self, _native: Option<NativeSearch>) -> Arc<dyn WebAccessProvider> {
        Arc::new(Offline)
    }
}

#[cfg(any(test, feature = "test-hooks"))]
struct Offline;

#[cfg(any(test, feature = "test-hooks"))]
impl WebAccessProvider for Offline {
    fn search(
        &self,
        _request: crate::WebSearchRequest,
    ) -> crate::WebAccessFuture<'_, WebSearchResponse> {
        Box::pin(async { Err(offline()) })
    }

    fn fetch(
        &self,
        _request: crate::WebFetchRequest,
    ) -> crate::WebAccessFuture<'_, WebFetchResponse> {
        Box::pin(async { Err(offline()) })
    }
}

#[cfg(any(test, feature = "test-hooks"))]
fn offline() -> CoreError {
    let mut error = CoreError::new(
        "web_request_failed",
        ErrorCategory::Transient,
        "The web request failed",
        "web_request",
    );
    error.retryable = true;
    error
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsFile {
    version: u32,
    #[serde(default = "on")]
    enabled: bool,
    /// The credential store's reference to the Brave Search key an older
    /// version kept, which leaves the store when Noura reads the file.
    #[serde(default, skip_serializing)]
    brave_search_key: Option<String>,
}

fn on() -> bool {
    true
}

impl Default for SettingsFile {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            enabled: true,
            brave_search_key: None,
        }
    }
}

/// Whether web search is on, on this device.
pub struct WebFoundation {
    settings_path: PathBuf,
    enabled: Mutex<bool>,
    limits: WebAccessLimits,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl WebFoundation {
    /// Open the web settings at `settings_path`.
    pub fn open(settings_path: impl AsRef<Path>) -> Result<Self> {
        let settings_path = settings_path.as_ref();
        let app_data = crate::profile::app_data_of_config(settings_path, "ai/web.json");
        let keys = ProfileKeys::open(app_data, Arc::new(SystemVault))?;
        let _ = keys.ensure_migrated();
        Self::open_with(settings_path, keys.credentials())
    }

    /// [`WebFoundation::open`], with the Brave Search key an older version
    /// kept in `credentials`, which leaves it.
    ///
    /// A file Noura can't read moves aside, to the same name with
    /// `.unreadable` added, and Noura starts again without it, with web
    /// search on. A file a newer version of Noura wrote stays where it is,
    /// and opening fails.
    pub fn open_with(
        settings_path: impl AsRef<Path>,
        credentials: Arc<dyn CredentialStore>,
    ) -> Result<Self> {
        let settings_path = settings_path.as_ref().to_owned();
        let settings = match read::<SettingsFile>(&settings_path)? {
            Read::Missing => SettingsFile::default(),
            Read::Value(file) if file.version > SETTINGS_VERSION => return Err(invalid()),
            Read::Value(file) => file,
            Read::Unreadable => {
                set_aside(&settings_path)?;
                SettingsFile::default()
            }
        };
        let foundation = Self {
            settings_path,
            enabled: Mutex::new(settings.enabled),
            limits: WebAccessLimits::default(),
        };
        if let Some(reference) = settings.brave_search_key {
            // Web search needs no key now: the old one leaves the store
            // once the settings no longer name it.
            foundation.write_settings(settings.enabled)?;
            if valid_reference(&reference) && credentials.delete(&reference).is_err() {
                tracing::warn!("an old Brave Search key couldn't leave the credential store");
            }
        }
        Ok(foundation)
    }

    /// Whether web search is on.
    pub fn enabled(&self) -> bool {
        *lock(&self.enabled)
    }

    /// Turn web search on or off.
    pub fn set_enabled(&self, enabled: bool) -> Result<()> {
        let mut current = lock(&self.enabled);
        self.write_settings(enabled)?;
        *current = enabled;
        Ok(())
    }

    /// Search the web through `client`, with `native` first when there is
    /// one.
    pub async fn search(
        &self,
        client: &dyn WebClient,
        native: Option<NativeSearch>,
        input: WebSearchInput,
    ) -> Result<WebSearchResponse> {
        self.access(client, native, "web_search")?
            .search(input)
            .await
    }

    /// Read a page through `client`.
    pub async fn fetch(
        &self,
        client: &dyn WebClient,
        input: WebFetchInput,
    ) -> Result<WebFetchResponse> {
        self.access(client, None, "web_fetch")?.fetch(input).await
    }

    /// Fail as a web call would while web search is off.
    pub fn check_ready(&self) -> Result<()> {
        if self.enabled() {
            Ok(())
        } else {
            Err(off("web_access"))
        }
    }

    /// The web access boundary with `client`'s provider, while web search
    /// is on. While it is off, nothing reaches `client`.
    fn access(
        &self,
        client: &dyn WebClient,
        native: Option<NativeSearch>,
        operation: &str,
    ) -> Result<WebAccessService> {
        if !self.enabled() {
            return Err(off(operation));
        }
        let mut service = WebAccessService::new(self.limits)?;
        service.configure(
            WebAccessProviderConfig {
                id: WEB_SEARCH_PROVIDER.to_owned(),
                user_consent_granted: true,
            },
            client.provider(native),
        )?;
        Ok(service)
    }

    fn write_settings(&self, enabled: bool) -> Result<()> {
        write(
            &self.settings_path,
            &SettingsFile {
                version: SETTINGS_VERSION,
                enabled,
                brave_search_key: None,
            },
        )
    }
}

fn off(operation: &str) -> CoreError {
    CoreError::new(
        "web_search_off",
        ErrorCategory::Permission,
        "Web search is off",
        operation,
    )
}

/// What reading a settings file found.
enum Read<T> {
    /// There is no file.
    Missing,
    Value(T),
    /// The file holds something that isn't the value.
    Unreadable,
}

/// What the file at `path` holds.
fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Read<T>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Read::Missing),
        Err(_) => return Err(storage_error("web_settings_load")),
    };
    Ok(serde_json::from_slice(&bytes).map_or(Read::Unreadable, Read::Value))
}

/// Move the unreadable file at `path` aside, to the same name with
/// `.unreadable` added, in place of an earlier one.
fn set_aside(path: &Path) -> Result<()> {
    let mut aside = path.as_os_str().to_owned();
    aside.push(".unreadable");
    std::fs::rename(path, &aside).map_err(|_| storage_error("web_settings_load"))?;
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    tracing::warn!(%file, "Noura set aside web search settings it couldn't read");
    Ok(())
}

fn write(path: &Path, value: &impl Serialize) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|_| storage_error("web_settings_save"))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| storage_error("web_settings_save"))?;
    }
    crate::durable_settings::write(path, &bytes).map_err(|_| storage_error("web_settings_save"))
}

fn valid_reference(reference: &str) -> bool {
    reference
        .strip_prefix("credential_")
        .is_some_and(|rest| uuid::Uuid::parse_str(rest).is_ok())
}

fn invalid() -> CoreError {
    CoreError::new(
        "web_settings_invalid",
        ErrorCategory::Parse,
        "Device-local web search settings are invalid",
        "web_settings_load",
    )
}

fn storage_error(operation: &str) -> CoreError {
    CoreError::new(
        "web_settings_error",
        ErrorCategory::Filesystem,
        "Device-local web search settings are unavailable",
        operation,
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use tempfile::tempdir;

    use super::*;
    use crate::{
        MemoryCredentials, NativeSearchApi, WebAccessFuture, WebFetchRequest, WebSearchRequest,
        WebSearchResult,
    };

    /// A web provider that records each search and the provider search it
    /// was made with, and finds one result.
    #[derive(Default)]
    struct FakeWeb {
        natives: Mutex<Vec<Option<NativeSearchApi>>>,
        searches: Mutex<Vec<String>>,
    }

    struct Provider(Arc<FakeWeb>);

    impl WebClient for Arc<FakeWeb> {
        fn provider(&self, native: Option<NativeSearch>) -> Arc<dyn WebAccessProvider> {
            self.natives
                .lock()
                .unwrap()
                .push(native.map(|native| native.api));
            Arc::new(Provider(self.clone()))
        }
    }

    impl WebAccessProvider for Provider {
        fn search(&self, request: WebSearchRequest) -> WebAccessFuture<'_, WebSearchResponse> {
            self.0.searches.lock().unwrap().push(request.query);
            Box::pin(async {
                Ok(WebSearchResponse {
                    results: vec![WebSearchResult {
                        title: "Tomatoes".into(),
                        url: "https://garden.example.com/".into(),
                        snippet: "Grow them.".into(),
                    }],
                    response_bytes: 64,
                })
            })
        }

        fn fetch(&self, _request: WebFetchRequest) -> WebAccessFuture<'_, WebFetchResponse> {
            self.0.searches.lock().unwrap().push("fetch".into());
            Box::pin(async { unreachable!("no test reads a page") })
        }
    }

    fn open(root: &Path, credentials: &Arc<MemoryCredentials>) -> WebFoundation {
        WebFoundation::open_with(root.join("ai/web.json"), credentials.clone()).unwrap()
    }

    fn query() -> WebSearchInput {
        WebSearchInput {
            query: "tomatoes".into(),
            max_results: None,
        }
    }

    #[tokio::test]
    async fn web_search_is_on_by_default_and_needs_no_key() {
        let root = tempdir().unwrap();
        let credentials = Arc::new(MemoryCredentials::new());
        let web = open(root.path(), &credentials);
        let fake = Arc::new(FakeWeb::default());

        assert!(web.enabled());
        web.check_ready().unwrap();
        let found = web.search(&fake, None, query()).await.unwrap();

        assert_eq!(found.results[0].title, "Tomatoes");
        assert_eq!(*fake.searches.lock().unwrap(), ["tomatoes".to_owned()]);
        assert!(credentials.secrets().is_empty());
        assert!(!root.path().join("ai/web.json").exists());
    }

    #[tokio::test]
    async fn the_providers_own_search_reaches_the_client() {
        let root = tempdir().unwrap();
        let web = open(root.path(), &Arc::new(MemoryCredentials::new()));
        let fake = Arc::new(FakeWeb::default());
        let native = NativeSearch {
            api: NativeSearchApi::DeepSeek,
            model: "deepseek-flash".into(),
            credential: zeroize::Zeroizing::new("sk".into()),
            base: None,
            only: false,
        };

        web.search(&fake, Some(native), query()).await.unwrap();

        assert_eq!(
            *fake.natives.lock().unwrap(),
            [Some(NativeSearchApi::DeepSeek)]
        );
    }

    #[tokio::test]
    async fn while_web_search_is_off_nothing_reaches_the_web_and_a_relaunch_keeps_it_off() {
        let root = tempdir().unwrap();
        let credentials = Arc::new(MemoryCredentials::new());
        let web = open(root.path(), &credentials);
        let fake = Arc::new(FakeWeb::default());

        web.set_enabled(false).unwrap();
        let error = web.search(&fake, None, query()).await.unwrap_err();
        assert_eq!(error.code, "web_search_off");
        assert_eq!(web.check_ready().unwrap_err().code, "web_search_off");
        let error = web
            .fetch(
                &fake,
                WebFetchInput {
                    url: "https://garden.example.com/".into(),
                },
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, "web_search_off");
        assert!(fake.natives.lock().unwrap().is_empty());
        assert!(fake.searches.lock().unwrap().is_empty());

        drop(web);
        let web = open(root.path(), &credentials);
        assert!(!web.enabled());
        web.set_enabled(true).unwrap();
        assert!(open(root.path(), &credentials).enabled());
    }

    /// An older version kept a Brave Search key: it leaves the credential
    /// store and the settings, and web search stays on.
    #[test]
    fn an_old_brave_search_key_leaves_the_credential_store() {
        let root = tempdir().unwrap();
        let credentials = Arc::new(MemoryCredentials::new());
        let reference = format!("credential_{}", uuid::Uuid::new_v4());
        credentials.set(&reference, "BSA-old-secret").unwrap();
        std::fs::create_dir_all(root.path().join("ai")).unwrap();
        std::fs::write(
            root.path().join("ai/web.json"),
            format!(r#"{{"version":1,"braveSearchKey":"{reference}"}}"#),
        )
        .unwrap();

        let web = open(root.path(), &credentials);

        assert!(web.enabled());
        assert!(credentials.secrets().is_empty());
        let settings = std::fs::read_to_string(root.path().join("ai/web.json")).unwrap();
        assert!(!settings.contains("credential_"), "{settings}");
        assert!(settings.contains("\"enabled\": true"), "{settings}");
    }

    /// A file Noura can't read moves aside and Noura starts again with web
    /// search on. A file from a newer version stays, and opening fails
    /// without its contents.
    #[test]
    fn unreadable_settings_move_aside_and_newer_ones_stay() {
        for (text, opens) in [
            ("not json BSA-secret", true),
            (r#"{"enabled":"yes"}"#, true),
            (r#"{"version":9}"#, false),
        ] {
            let root = tempdir().unwrap();
            std::fs::create_dir_all(root.path().join("ai")).unwrap();
            let path = root.path().join("ai/web.json");
            std::fs::write(&path, text).unwrap();
            let aside = root.path().join("ai/web.json.unreadable");

            let opened = WebFoundation::open_with(&path, Arc::new(MemoryCredentials::new()));

            match opened {
                Ok(foundation) => {
                    assert!(opens, "{text} should stay where it is");
                    assert!(!path.exists(), "{text}");
                    assert_eq!(std::fs::read_to_string(&aside).unwrap(), text);
                    assert!(foundation.enabled(), "{text}");
                    foundation.set_enabled(false).unwrap();
                    let reopened =
                        WebFoundation::open_with(&path, Arc::new(MemoryCredentials::new()))
                            .unwrap();
                    assert!(!reopened.enabled());
                }
                Err(error) => {
                    assert!(!opens, "{text} should move aside: {}", error.code);
                    assert_eq!(error.code, "web_settings_invalid");
                    assert!(!error.message.contains("BSA-secret"));
                    assert!(error.details.is_none());
                    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
                    assert!(!aside.exists());
                }
            }
        }
    }
}
