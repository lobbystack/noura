//! Discovering models from local OpenAI-compatible servers such as LM Studio,
//! off the UI thread, both while setting up a provider and for saved ones.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use local_core::{AiProviderConfig, CoreError, LM_STUDIO_KIND, validate_lm_studio_endpoint};
use zeroize::Zeroizing;

use super::{Ai, lock};

/// How long a saved LM Studio provider's discovered model list stays fresh
/// before Noura checks again.
const REFRESH_INTERVAL: Duration = Duration::from_secs(60);

/// The models read from an LM Studio server while setting it up in Settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LmStudioModelsState {
    /// The normalized address these models were requested from (`.../v1/`),
    /// or the trimmed input when validation failed.
    pub endpoint: String,
    pub status: LmStudioModelsStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LmStudioModelsStatus {
    Loading,
    Loaded(Vec<String>),
    Failed(String),
}

struct DiscoveredModels {
    endpoint: String,
    models: Vec<String>,
    fetched: Option<Instant>,
    busy: bool,
}

/// Live model-listing state for LM Studio: both the one-off setup probe and
/// per-provider discovered models for saved LM Studio providers.
#[derive(Default)]
pub(crate) struct LocalModels {
    probe_count: u64,
    probe: Option<LmStudioModelsState>,
    discovered: HashMap<String, DiscoveredModels>,
}

impl Ai {
    /// The last LM Studio setup-form model probe, if any.
    pub(crate) fn lm_studio_models(&self) -> Option<LmStudioModelsState> {
        lock(&self.local_models).probe.clone()
    }

    /// Clear the setup-form LM Studio model probe so in-flight responses no
    /// longer apply.
    pub(crate) fn clear_lm_studio_models(&self) {
        let mut local = lock(&self.local_models);
        local.probe_count += 1;
        if local.probe.take().is_some() {
            drop(local);
            self.changed();
        }
    }

    /// Query `endpoint` for LM Studio's `/v1/models` off the UI thread.
    /// `key` is optional and sent only when non-empty.
    pub(crate) fn fetch_lm_studio_models(self: &Arc<Self>, endpoint: &str, key: Option<&str>) {
        let normalized = match validate_lm_studio_endpoint(Some(endpoint), "ai_list_models") {
            Ok(url) => url,
            Err(error) => {
                let mut local = lock(&self.local_models);
                local.probe_count += 1;
                local.probe = Some(LmStudioModelsState {
                    endpoint: endpoint.trim().to_owned(),
                    status: LmStudioModelsStatus::Failed(local_model_error(&error)),
                });
                drop(local);
                self.changed();
                return;
            }
        };
        let count = {
            let mut local = lock(&self.local_models);
            local.probe_count += 1;
            local.probe = Some(LmStudioModelsState {
                endpoint: normalized.clone(),
                status: LmStudioModelsStatus::Loading,
            });
            local.probe_count
        };
        self.changed();
        let probe_provider = AiProviderConfig {
            id: "lm_studio_probe".to_owned(),
            kind: LM_STUDIO_KIND.to_owned(),
            display_name: "LM Studio".to_owned(),
            model: "probe".to_owned(),
            endpoint: Some(normalized.clone()),
            credential_ref: None,
            enabled: true,
            context_window: None,
            shown_models: Vec::new(),
            hidden_models: Vec::new(),
            key_state: None,
        };
        let key = key
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| Zeroizing::new(value.to_owned()));
        let ai = self.clone();
        let probe_endpoint = normalized.clone();
        let started = std::thread::Builder::new()
            .name("ai-lm-studio-models".to_owned())
            .spawn(move || {
                let client = lock(&ai.client).clone();
                let outcome = ai.runtime.block_on(
                    client.list_models(&probe_provider, key.as_deref().map(String::as_str)),
                );
                let status = match outcome {
                    Ok(models) => LmStudioModelsStatus::Loaded(models),
                    Err(error) => LmStudioModelsStatus::Failed(local_model_error(&error)),
                };
                let mut local = lock(&ai.local_models);
                if local.probe_count == count {
                    local.probe = Some(LmStudioModelsState {
                        endpoint: probe_endpoint,
                        status,
                    });
                    drop(local);
                    ai.changed();
                }
            });
        if let Err(error) = started {
            tracing::warn!(%error, "the LM Studio model probe thread didn't start");
            let mut local = lock(&self.local_models);
            if local.probe_count == count {
                local.probe = Some(LmStudioModelsState {
                    endpoint: normalized,
                    status: LmStudioModelsStatus::Failed(
                        "Couldn't load models from LM Studio.".to_owned(),
                    ),
                });
                drop(local);
                self.changed();
            }
        }
    }

    /// The discovered model IDs cached for the saved provider `id`.
    pub(crate) fn discovered_models_for(&self, id: &str) -> Vec<String> {
        lock(&self.local_models)
            .discovered
            .get(id)
            .map(|entry| entry.models.clone())
            .unwrap_or_default()
    }

    /// Discovered model IDs for every saved provider that has them.
    pub(crate) fn all_discovered_models(&self) -> HashMap<String, Vec<String>> {
        lock(&self.local_models)
            .discovered
            .iter()
            .map(|(id, entry)| (id.clone(), entry.models.clone()))
            .collect()
    }

    /// Seed the saved provider `id`'s discovered models from a matching setup
    /// probe so Settings > Models and pickers show them immediately on save.
    pub(super) fn seed_discovered_from_probe(&self, id: &str, endpoint: Option<&str>) {
        let Some(endpoint) = endpoint else {
            return;
        };
        let mut local = lock(&self.local_models);
        let seeded = match &local.probe {
            Some(LmStudioModelsState {
                endpoint: probed,
                status: LmStudioModelsStatus::Loaded(models),
            }) if probed == endpoint => Some(models.clone()),
            _ => None,
        };
        if let Some(models) = seeded {
            local.discovered.insert(
                id.to_owned(),
                DiscoveredModels {
                    endpoint: endpoint.to_owned(),
                    models,
                    fetched: Some(Instant::now()),
                    busy: false,
                },
            );
            local.probe_count += 1;
            local.probe = None;
        }
    }

    /// Forget cached discovered models when a provider is removed.
    pub(super) fn forget_discovered(&self, id: &str) {
        lock(&self.local_models).discovered.remove(id);
    }

    /// Allow saved local providers to refresh again immediately (used when
    /// tests swap in a fake client).
    #[cfg(feature = "test-hooks")]
    pub(super) fn reset_discovered_refresh(&self) {
        for entry in lock(&self.local_models).discovered.values_mut() {
            entry.fetched = None;
        }
    }

    /// Refresh the saved LM Studio provider `id`'s model list now.
    pub(crate) fn refresh_provider_models(self: &Arc<Self>, id: &str) {
        let Ok(store) = self.store() else {
            return;
        };
        let Ok(providers) = store.list_providers() else {
            return;
        };
        let Some(provider) = providers
            .into_iter()
            .find(|provider| provider.id == id && provider.kind == LM_STUDIO_KIND)
        else {
            return;
        };
        self.spawn_discovered_refresh(provider, true);
    }

    /// Refresh saved enabled LM Studio providers whose model list hasn't been
    /// fetched yet or is older than [`REFRESH_INTERVAL`].
    pub(crate) fn refresh_local_models_if_due(self: &Arc<Self>) {
        let Ok(store) = self.store() else {
            return;
        };
        let Ok(providers) = store.list_providers() else {
            return;
        };
        for provider in providers
            .into_iter()
            .filter(|provider| provider.enabled && provider.kind == LM_STUDIO_KIND)
        {
            self.spawn_discovered_refresh(provider, false);
        }
    }

    fn spawn_discovered_refresh(self: &Arc<Self>, provider: AiProviderConfig, force: bool) {
        let endpoint = provider
            .endpoint
            .clone()
            .unwrap_or_else(|| local_core::LM_STUDIO_DEFAULT_ENDPOINT.to_owned());
        {
            let mut local = lock(&self.local_models);
            let entry = local
                .discovered
                .entry(provider.id.clone())
                .or_insert_with(|| DiscoveredModels {
                    endpoint: endpoint.clone(),
                    models: Vec::new(),
                    fetched: None,
                    busy: false,
                });
            if entry.busy {
                return;
            }
            let same_endpoint = entry.endpoint == endpoint;
            let fresh = same_endpoint
                && entry
                    .fetched
                    .is_some_and(|at| at.elapsed() < REFRESH_INTERVAL);
            if !force && fresh {
                return;
            }
            entry.endpoint = endpoint.clone();
            entry.busy = true;
        }
        let key = self
            .store()
            .ok()
            .and_then(|store| store.provider_and_key(&provider.id).ok().flatten())
            .map(|(_, key)| Zeroizing::new(key));
        let ai = self.clone();
        let id = provider.id.clone();
        let refresh_id = id.clone();
        let started = std::thread::Builder::new()
            .name("ai-lm-studio-refresh".to_owned())
            .spawn(move || {
                let client = lock(&ai.client).clone();
                let outcome = ai
                    .runtime
                    .block_on(client.list_models(&provider, key.as_deref().map(String::as_str)));
                let mut changed = false;
                {
                    let mut local = lock(&ai.local_models);
                    if let Some(entry) = local.discovered.get_mut(&refresh_id) {
                        entry.busy = false;
                        entry.fetched = Some(Instant::now());
                        if entry.endpoint == endpoint
                            && let Ok(models) = outcome
                            && entry.models != models
                        {
                            entry.models = models;
                            changed = true;
                        }
                    }
                }
                if changed {
                    ai.changed();
                }
            });
        if let Err(error) = started {
            tracing::warn!(%error, "the LM Studio model refresh thread didn't start");
            if let Some(entry) = lock(&self.local_models).discovered.get_mut(&id) {
                entry.busy = false;
            }
        }
    }
}

fn local_model_error(error: &CoreError) -> String {
    match error.code.as_str() {
        "provider_not_running" => "LM Studio isn't running at this address.".to_owned(),
        "provider_auth_failed" => "LM Studio refused the API key.".to_owned(),
        "endpoint_insecure" => "Use HTTPS, or HTTP only for a server on this computer.".to_owned(),
        "endpoint_invalid" => "Enter a valid http:// or https:// address.".to_owned(),
        _ => "Couldn't load models from LM Studio.".to_owned(),
    }
}
