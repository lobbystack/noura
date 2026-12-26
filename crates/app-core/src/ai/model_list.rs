//! The models of the catalog's providers, kept current: about once a day
//! Noura downloads the models.dev catalog in the background and takes the
//! models from it, so a new one shows up without a new Noura.
//!
//! A download adds, changes and removes models only. Where each provider's
//! requests and key go comes from the compiled-in [`catalog`]; the file
//! Noura keeps has no field for an address, so nothing a download says can
//! change one. Whatever is too large, cut off or not the catalog changes
//! nothing, and no one hears about it: the list from before stays.
//!
//! Noura asks for the file only while a plugin that uses AI is on and you
//! connected a provider the catalog helps with. The request is a plain
//! `GET` of a public file. It names no app, person, provider or model.
//!
//! The rules for a model match `scripts/ai-providers.sh`, which writes the
//! compiled-in copy; a test holds both to one sample.
//!
//! [`catalog`]: super::catalog

use std::{
    collections::HashMap,
    io::Read as _,
    path::Path,
    sync::{
        Arc, LazyLock, Mutex, OnceLock, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use jiff::Timestamp;
use local_core::AiProviderConfig;
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};

use super::{
    Wake,
    catalog::{
        AiCatalogEffort, AiCatalogModel, AiCatalogProvider, CATALOG_DATE, ai_provider_catalog,
        catalog_entry,
    },
    lock,
    models::{Line, line},
};
use crate::store::JsonStore;

/// The public file Noura downloads.
pub const MODEL_LIST_URL: &str = "https://models.dev/api.json";

/// Where the last good download lives in the app data.
const FILE: &str = "ai/models.json";

/// How old a download gets before Noura asks for a new one.
const FRESH_FOR: jiff::SignedDuration = jiff::SignedDuration::from_hours(24);

/// How long Noura waits after a download that failed.
const RETRY_AFTER: Duration = Duration::from_secs(60 * 60);

/// How often Noura looks at whether a download is due.
const LOOK_EVERY: Duration = Duration::from_secs(60);

/// How long a download may take.
const PATIENCE: Duration = Duration::from_secs(120);

/// The most bytes a download has, as sent and unpacked. The file had 0.8 MB
/// and 7.4 MB in December 2026.
const MAX_SENT: usize = 16 << 20;
const MAX_UNPACKED: u64 = 48 << 20;

/// The most providers and models a download has, and models one provider
/// has. The file had 330, 9,000 and 590 in December 2026.
const MAX_PROVIDERS: usize = 4_000;
const MAX_MODELS: usize = 100_000;
const MAX_PROVIDER_MODELS: usize = 5_000;

/// The longest ID and name of a model, in characters.
const MAX_ID: usize = 200;
const MAX_NAME: usize = 120;

/// The most tokens a window or an answer can have.
const MAX_TOKENS: u64 = 1_000_000_000;

/// The models of each provider in the catalog.
#[derive(Default)]
pub(crate) struct ModelList {
    /// By the provider's catalog ID. One that isn't here has the
    /// compiled-in copy's models.
    fresh: HashMap<String, Vec<AiCatalogModel>>,
    offers: OnceLock<HashMap<Line, usize>>,
}

/// What a [`ModelList`] has for a catalog provider.
#[derive(Clone, Copy)]
pub(crate) struct Entry<'a> {
    pub(crate) models: &'a [AiCatalogModel],
}

impl ModelList {
    /// The compiled-in copy.
    pub(crate) fn bundled() -> Arc<Self> {
        static BUNDLED: LazyLock<Arc<ModelList>> = LazyLock::new(Arc::default);
        BUNDLED.clone()
    }

    fn of(fresh: HashMap<String, Vec<AiCatalogModel>>) -> Self {
        Self {
            fresh,
            offers: OnceLock::new(),
        }
    }

    /// The models of the catalog provider `provider`.
    fn models(&self, provider: &'static AiCatalogProvider) -> &[AiCatalogModel] {
        self.fresh.get(&provider.id).unwrap_or(&provider.models)
    }

    /// The catalog entry a provider of `kind` at `endpoint` matches.
    pub(crate) fn entry(&self, kind: &str, endpoint: Option<&str>) -> Option<Entry<'_>> {
        let provider = catalog_entry(kind, endpoint)?;
        Some(Entry {
            models: self.models(provider),
        })
    }

    /// What the list says about the model `model` of a provider of `kind`
    /// at `endpoint`: in the entry the provider matches or, when that
    /// doesn't list it, as for a proxy, a server of your own or a ChatGPT
    /// plan, in the entry of the kind's maker.
    pub(crate) fn find(
        &self,
        kind: &str,
        endpoint: Option<&str>,
        model: &str,
    ) -> Option<&AiCatalogModel> {
        let listed = |kind: &str, endpoint: Option<&str>, id: &str| {
            let models = self.entry(kind, endpoint)?.models;
            models.iter().find(|model| model.id == id)
        };
        let name = model.rsplit('/').next().unwrap_or(model);
        listed(kind, endpoint, model).or_else(|| listed(maker(kind), None, name))
    }

    /// How many providers offer some version of each model.
    pub(super) fn offers(&self) -> &HashMap<Line, usize> {
        self.offers.get_or_init(|| {
            let mut offers = HashMap::new();
            for provider in ai_provider_catalog() {
                let lines: std::collections::HashSet<Line> =
                    self.models(provider).iter().map(line).collect();
                for line in lines {
                    *offers.entry(line).or_default() += 1;
                }
            }
            offers
        })
    }

    /// Whether the list can say anything about the models of `provider`.
    fn helps(&self, provider: &AiProviderConfig) -> bool {
        // A server of your own that speaks OpenAI's language rarely has
        // OpenAI's models.
        self.entry(&provider.kind, provider.endpoint.as_deref())
            .is_some()
            || (provider.kind != "openai" && self.entry(maker(&provider.kind), None).is_some())
    }
}

/// The kind of the maker whose models a provider of `kind` has.
fn maker(kind: &str) -> &str {
    match kind {
        "chatgpt" | "openai_resp" => "openai",
        kind => kind,
    }
}

/// Reads a value of the wrong type as none, so one odd field costs a model
/// that field and not the whole download.
fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// The parts of a provider in `api.json` that Noura reads: its models, and
/// nothing about where it is.
#[derive(Deserialize)]
struct RawProvider {
    #[serde(default)]
    models: HashMap<String, RawModel>,
}

#[derive(Deserialize)]
struct RawModel {
    #[serde(default, deserialize_with = "lenient")]
    name: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    status: Option<String>,
    #[serde(default, deserialize_with = "lenient", rename = "type")]
    kind: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    tool_call: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    family: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    release_date: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    modalities: Option<RawModalities>,
    #[serde(default, deserialize_with = "lenient")]
    limit: Option<RawLimit>,
    #[serde(default, deserialize_with = "lenient")]
    reasoning_options: Option<Vec<serde_json::Value>>,
    #[serde(default, deserialize_with = "lenient")]
    cost: Option<RawCost>,
}

#[derive(Deserialize)]
struct RawCost {
    input: f64,
    output: f64,
}

#[derive(Default, Deserialize)]
struct RawModalities {
    #[serde(default)]
    input: Vec<String>,
    #[serde(default)]
    output: Vec<String>,
}

#[derive(Default, Deserialize)]
struct RawLimit {
    #[serde(default, deserialize_with = "lenient")]
    context: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    output: Option<u64>,
}

/// `text` on one line without control characters or the invisible ones
/// that can reorder or hide what's around them, at most `most` characters.
fn plain(text: &str, most: usize) -> String {
    let hidden = |letter: char| {
        (letter.is_control() && !letter.is_whitespace())
            || matches!(letter, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{feff}'
                | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
                | '\u{e0000}'..='\u{e007f}')
    };
    let shown: String = text.chars().filter(|letter| !hidden(*letter)).collect();
    let words: Vec<&str> = shown.split_whitespace().collect();
    words.join(" ").chars().take(most).collect()
}

/// Whether `id` can name a model in a request as it is.
fn sound_id(id: &str) -> bool {
    !id.is_empty() && plain(id, MAX_ID) == id
}

fn tokens(count: Option<u64>) -> Option<u32> {
    count
        .filter(|count| (1..=MAX_TOKENS).contains(count))
        .and_then(|count| u32::try_from(count).ok())
}

/// Whether `date` reads `YYYY-MM-DD` or `YYYY-MM`.
fn sound_date(date: &str) -> bool {
    let shape = date.bytes().enumerate().all(|(at, byte)| match at {
        4 | 7 => byte == b'-',
        _ => byte.is_ascii_digit(),
    });
    shape && matches!(date.len(), 7 | 10)
}

impl RawModel {
    fn writes_text(&self) -> bool {
        self.puts_out("text")
    }

    fn puts_out(&self, what: &str) -> bool {
        self.modalities
            .as_ref()
            .is_some_and(|known| known.output.iter().any(|out| out == what))
    }

    fn free(&self) -> bool {
        self.cost
            .as_ref()
            .is_some_and(|cost| cost.input == 0.0 && cost.output == 0.0)
    }

    fn deprecated(&self) -> bool {
        self.status.as_deref() == Some("deprecated")
    }

    fn reasons(&self, kind: &str) -> impl Iterator<Item = &serde_json::Value> {
        self.reasoning_options
            .iter()
            .flatten()
            .filter(move |option| option["type"] == kind)
    }

    /// The model as Noura keeps it. A default model may have no name.
    fn read(self, id: String) -> AiCatalogModel {
        let name = plain(self.name.as_deref().unwrap_or(&id), MAX_NAME);
        let name = match name.split_once("(latest)") {
            Some((before, after)) => format!("{}{after}", before.trim_end()),
            None => name,
        };
        let mut efforts: Vec<AiCatalogEffort> = self
            .reasons("effort")
            .filter_map(|option| option["values"].as_array())
            .flatten()
            .filter_map(|level| serde_json::from_value(level.clone()).ok())
            .collect();
        efforts.sort_unstable();
        efforts.dedup();
        let limit = self.limit.as_ref();
        AiCatalogModel {
            name: if name.trim().is_empty() {
                id.clone()
            } else {
                name
            },
            context_window: tokens(limit.and_then(|limit| limit.context)),
            tool_call: self.tool_call == Some(true),
            media: self.puts_out("audio")
                || self.puts_out("video")
                || (self.puts_out("image") && self.kind.as_deref() == Some("image")),
            images: self
                .modalities
                .as_ref()
                .is_some_and(|known| known.input.iter().any(|takes| takes == "image")),
            family: self
                .family
                .as_deref()
                .map(|family| plain(family, MAX_NAME))
                .filter(|family| !family.is_empty()),
            release_date: self.release_date.clone().filter(|date| sound_date(date)),
            turns_off: self.reasons("toggle").next().is_some(),
            budget: self.reasons("budget_tokens").next().is_some(),
            max_output: tokens(limit.and_then(|limit| limit.output)),
            efforts,
            id,
        }
    }
}

/// The catalog provider that answers its free models only for its own app,
/// as https://opencode.ai/docs/zen/ says. OpenCode Go serves its own to any
/// client.
const FREE_FOR_ITSELF: &str = "opencode";

/// The models `bytes`, a download of `api.json`, gives the catalog's
/// providers, or why it isn't the whole catalog.
fn read(bytes: &[u8]) -> Result<HashMap<String, Vec<AiCatalogModel>>, &'static str> {
    let fresh = gather(bytes)?;
    // Half of what Noura knows gone at once is a broken file, not news.
    if fresh.len() * 2 < ai_provider_catalog().len() {
        return Err("most providers are missing");
    }
    Ok(fresh)
}

/// The models `bytes` gives each of the catalog's providers. One it leaves
/// out, or gives no model that writes text, is left out here too.
fn gather(bytes: &[u8]) -> Result<HashMap<String, Vec<AiCatalogModel>>, &'static str> {
    let mut raw: HashMap<String, RawProvider> =
        serde_json::from_slice(bytes).map_err(|_| "it isn't the catalog")?;
    let count: usize = raw.values().map(|provider| provider.models.len()).sum();
    if raw.len() > MAX_PROVIDERS || count > MAX_MODELS {
        return Err("it lists too much");
    }
    let mut fresh = HashMap::new();
    for provider in ai_provider_catalog() {
        let Some(found) = raw.remove(&provider.id) else {
            continue;
        };
        if found.models.len() > MAX_PROVIDER_MODELS {
            return Err("a provider lists too much");
        }
        // The model a new connection starts on stays, whatever the
        // download says of it.
        let mut models: Vec<AiCatalogModel> = found
            .models
            .into_iter()
            .filter(|(id, model)| {
                *id == provider.model
                    || (sound_id(id)
                        && model.writes_text()
                        && !model.deprecated()
                        && !(provider.id == FREE_FOR_ITSELF && model.free()))
            })
            .map(|(id, model)| model.read(id))
            .collect();
        if models.is_empty() {
            continue;
        }
        if !models.iter().any(|model| model.id == provider.model) {
            let own = |model: &&AiCatalogModel| model.id == provider.model;
            models.extend(provider.models.iter().find(own).cloned());
        }
        models.sort_by_cached_key(|model| (model.name.to_ascii_lowercase(), model.id.clone()));
        fresh.insert(provider.id.clone(), models);
    }
    Ok(fresh)
}

/// The last good download, as the app data keeps it.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    /// When Noura downloaded it.
    fetched: Option<Timestamp>,
    #[serde(default)]
    models: HashMap<String, Vec<AiCatalogModel>>,
}

impl Kept {
    /// Its models, held to the bounds a download is, in case something
    /// else wrote the file.
    fn sound(mut self) -> Self {
        let model = |model: &AiCatalogModel| {
            sound_id(&model.id)
                && !model.name.is_empty()
                && plain(&model.name, MAX_NAME) == model.name
        };
        let sound = self.models.values().all(|models| {
            (1..=MAX_PROVIDER_MODELS).contains(&models.len()) && models.iter().all(model)
        });
        if !sound {
            self = Self::default();
        }
        self
    }
}

#[derive(Default)]
struct Refresh {
    /// When the last good download came, or none before one did.
    fetched: Option<Timestamp>,
    /// When to look again at whether one is due.
    look: Option<Instant>,
}

/// The list in use, and the downloads that keep it current.
pub(crate) struct ModelLists {
    store: Arc<JsonStore<Kept>>,
    /// Where the file is, or none to never download it.
    url: Option<String>,
    current: RwLock<Option<Arc<ModelList>>>,
    refresh: Mutex<Refresh>,
    busy: AtomicBool,
    /// A download changed the list and no one has looked since.
    arrived: AtomicBool,
}

impl ModelLists {
    pub(crate) fn new(app_data: &Path, url: Option<String>) -> Arc<Self> {
        Arc::new(Self {
            store: Arc::new(JsonStore::new(app_data.join(FILE), "the list of AI models")),
            url,
            current: RwLock::new(None),
            refresh: Mutex::default(),
            busy: AtomicBool::new(false),
            arrived: AtomicBool::new(false),
        })
    }

    /// The list now: the last good download, or the compiled-in copy when
    /// that is newer or there is none.
    pub(crate) fn current(&self) -> Arc<ModelList> {
        let read = || {
            self.current
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
        };
        if let Some(list) = read() {
            return list;
        }
        let kept = self.store.load().sound();
        let day = |at: &Timestamp| at.to_zoned(jiff::tz::TimeZone::UTC).date().to_string();
        let newer = kept
            .fetched
            .as_ref()
            .is_some_and(|at| day(at).as_str() >= CATALOG_DATE.trim());
        let list = if newer {
            Arc::new(ModelList::of(kept.models))
        } else {
            ModelList::bundled()
        };
        let mut current = self
            .current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if current.is_none() {
            lock(&self.refresh).fetched = kept.fetched;
            *current = Some(list);
        }
        current.clone().unwrap_or_default()
    }

    /// Whether a download changed the list since the last call.
    pub(crate) fn take_arrived(&self) -> bool {
        self.arrived.swap(false, Ordering::SeqCst)
    }

    /// Download the file on `runtime` when a day passed since the last
    /// good download at `now`. `wanted` says whether anything would use
    /// it, and is asked at most once a minute. `wake` runs once the list
    /// changed.
    pub(crate) fn refresh_if_due(
        self: &Arc<Self>,
        runtime: &tokio::runtime::Runtime,
        now: Timestamp,
        wanted: impl FnOnce(&ModelList) -> bool,
        wake: Option<Wake>,
    ) {
        let Some(url) = self.url.clone() else {
            return;
        };
        {
            let mut refresh = lock(&self.refresh);
            if refresh.look.is_some_and(|look| Instant::now() < look) {
                return;
            }
            refresh.look = Some(Instant::now() + LOOK_EVERY);
        }
        let list = self.current();
        // A clock set back must not hold the next download for long.
        let fresh = lock(&self.refresh).fetched.is_some_and(|fetched| {
            let age = now.duration_since(fetched);
            !age.is_negative() && age < FRESH_FOR
        });
        if fresh || !wanted(&list) || self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let lists = self.clone();
        runtime.spawn(async move {
            let taken = match download(&url).await {
                Ok(bytes) => {
                    let keep = lists.clone();
                    tokio::task::spawn_blocking(move || keep.take(&bytes, now))
                        .await
                        .unwrap_or(Err("it couldn't be read"))
                }
                Err(why) => Err(why),
            };
            match taken {
                Ok(true) => {
                    lists.arrived.store(true, Ordering::SeqCst);
                    if let Some(wake) = wake {
                        wake();
                    }
                }
                Ok(false) => {}
                Err(why) => {
                    tracing::debug!(why, "the list of AI models stays as it was");
                    lock(&lists.refresh).look = Some(Instant::now() + RETRY_AFTER);
                }
            }
            lists.busy.store(false, Ordering::SeqCst);
        });
    }

    /// Use the models in `bytes`, a download from `now`, and keep them.
    /// Returns whether the list changed.
    fn take(&self, bytes: &[u8], now: Timestamp) -> Result<bool, &'static str> {
        let models = read(bytes)?;
        let changed = {
            let list = self.current();
            ai_provider_catalog().iter().any(|provider| {
                let after = models.get(&provider.id).unwrap_or(&provider.models);
                list.models(provider) != after.as_slice()
            })
        };
        let kept = Kept {
            fetched: Some(now),
            models,
        };
        if let Err(error) = self.store.save(&kept) {
            tracing::debug!(%error, "the list of AI models wasn't kept");
        }
        lock(&self.refresh).fetched = Some(now);
        if changed {
            *self
                .current
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some(Arc::new(ModelList::of(kept.models)));
        }
        Ok(changed)
    }
}

/// The bytes of the file at `url`, unpacked.
async fn download(url: &str) -> Result<Vec<u8>, &'static str> {
    const FAILED: &str = "the download failed";
    let client = reqwest::Client::builder()
        .timeout(PATIENCE)
        .connect_timeout(Duration::from_secs(30))
        // The file has one address, and no other place gets the request.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| FAILED)?;
    let mut response = client
        .get(url)
        .header(reqwest::header::ACCEPT_ENCODING, "gzip")
        .send()
        .await
        .map_err(|_| FAILED)?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(FAILED);
    }
    let packed = response
        .headers()
        .get(reqwest::header::CONTENT_ENCODING)
        .is_some_and(|encoding| encoding.as_bytes().eq_ignore_ascii_case(b"gzip"));
    let mut sent = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| FAILED)? {
        if sent.len() + chunk.len() > MAX_SENT {
            return Err("it's too large");
        }
        sent.extend_from_slice(&chunk);
    }
    if !packed {
        return Ok(sent);
    }
    tokio::task::spawn_blocking(move || unpack(&sent))
        .await
        .map_err(|_| FAILED)?
}

fn unpack(sent: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(sent)
        .take(MAX_UNPACKED + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "it's cut off")?;
    if bytes.len() as u64 > MAX_UNPACKED {
        return Err("it's too large");
    }
    Ok(bytes)
}

impl super::Ai {
    /// The models of the catalog's providers, as Noura knows them now.
    pub(crate) fn model_list(&self) -> Arc<ModelList> {
        self.model_lists.current()
    }

    /// Keep the list of models current while `ai_on`, a plugin that uses
    /// AI is on, and you connected a provider the list helps with.
    pub(crate) fn refresh_models_if_due(&self, ai_on: impl FnOnce() -> bool) {
        let wanted = |list: &ModelList| {
            let providers = self
                .store()
                .ok()
                .and_then(|store| store.list_providers().ok())
                .unwrap_or_default();
            // A saved reference to a key says enough, without a look in
            // the credential store.
            let connected = |provider: &AiProviderConfig| {
                provider.enabled && provider.credential_ref.is_some() && list.helps(provider)
            };
            providers.iter().any(connected) && ai_on()
        };
        let wake = lock(&self.wake).clone();
        self.model_lists
            .refresh_if_due(&self.runtime, self.system.now(), wanted, wake);
        if self.model_lists.take_arrived() {
            self.changed();
        }
    }
}

#[cfg(test)]
mod tests;
