//! The providers Settings offers to connect with only a key, from the
//! models.dev catalog, compiled in, so the list works offline.
//! `scripts/ai-providers.sh` writes `catalog/ai-providers.json` from it,
//! keeping each provider Noura's provider client reaches with a key at a
//! fixed HTTPS address, and `docs/provenance/models-dev.md` records the
//! rules.
//!
//! A provider genai connects to natively has no address of its own. Any
//! other has the base address its requests go to, ending in `/` so the
//! client's request paths join onto it.
//!
//! The providers, their addresses and the client each one's requests go
//! through come only from this compiled-in copy. A newer download changes
//! nothing but the models: see [`super::model_list`].

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

/// The catalog file `scripts/ai-providers.sh` writes.
const CATALOG_JSON: &str = include_str!("../../catalog/ai-providers.json");

/// The day the script read models.dev, as `YYYY-MM-DD`.
pub(crate) const CATALOG_DATE: &str = include_str!("../../catalog/ai-providers.date");

/// One provider in the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AiCatalogProvider {
    /// The models.dev ID, such as `neuralwatt`.
    pub id: String,
    /// The name Settings shows, such as `Neuralwatt`.
    pub name: String,
    /// The provider client requests go through, one `local_core`
    /// accepts, such as `openai`.
    pub kind: String,
    /// The base address requests go to, or `None` for the client's own.
    pub endpoint: Option<String>,
    /// The model a new connection's chats use.
    pub model: String,
    /// That model's context window in tokens, when the catalog knows it.
    pub context_window: Option<u32>,
    /// Whether Settings lists it first: the providers genai connects to
    /// natively.
    pub featured: bool,
    /// The provider's models that output text and aren't deprecated,
    /// sorted by name. [`Self::model`] is always one of them.
    pub models: Vec<AiCatalogModel>,
}

/// A level of reasoning, as providers and models.dev name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiCatalogEffort {
    /// No reasoning.
    None,
    /// The least a model reasons, when it can't answer without any.
    Minimal,
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

/// One model of a catalog provider.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AiCatalogModel {
    /// The ID requests name it by, such as `kimi-k3.1-pro`.
    pub id: String,
    /// Its name, such as `Kimi K3.1 Pro`, or its ID when models.dev
    /// doesn't list it.
    pub name: String,
    /// Its context window in tokens, when the catalog knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u32>,
    /// Whether models.dev says it calls tools.
    #[serde(default, skip_serializing_if = "is_false")]
    pub tool_call: bool,
    /// Whether it's made for images, audio or video, by what models.dev
    /// says it puts out.
    #[serde(default, skip_serializing_if = "is_false")]
    pub media: bool,
    /// Whether models.dev says it takes images in a request.
    #[serde(default, skip_serializing_if = "is_false")]
    pub images: bool,
    /// The family models.dev groups it in, such as `kimi-pro`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    /// The day it came out as `YYYY-MM-DD`, or the month as `YYYY-MM`,
    /// when models.dev says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_date: Option<String>,
    /// The levels of reasoning it takes by name, from least to most.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub efforts: Vec<AiCatalogEffort>,
    /// Whether its reasoning turns off apart from its levels.
    #[serde(default, skip_serializing_if = "is_false")]
    pub turns_off: bool,
    /// Whether it takes a budget of tokens for its reasoning.
    #[serde(default, skip_serializing_if = "is_false")]
    pub budget: bool,
    /// The most tokens it writes in one answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output: Option<u32>,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde calls it with a reference"
)]
fn is_false(value: &bool) -> bool {
    !value
}

static CATALOG: LazyLock<Vec<AiCatalogProvider>> = LazyLock::new(|| {
    serde_json::from_str(CATALOG_JSON).expect("the bundled AI provider catalog parses")
});

/// Every provider in the catalog, sorted by name.
pub fn ai_provider_catalog() -> &'static [AiCatalogProvider] {
    &CATALOG
}

/// The catalog entry a saved provider of `kind` at `endpoint` matches, if
/// one does. No two entries share a kind and address.
pub(crate) fn catalog_entry(
    kind: &str,
    endpoint: Option<&str>,
) -> Option<&'static AiCatalogProvider> {
    ai_provider_catalog()
        .iter()
        .find(|entry| entry.kind == kind && entry.endpoint.as_deref() == endpoint)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn ids_are_unique() {
        let mut seen = HashSet::new();
        for provider in ai_provider_catalog() {
            assert!(seen.insert(&provider.id), "{}", provider.id);
        }
    }

    /// A saved provider matches its entry by kind and address, so no two
    /// entries share both.
    #[test]
    fn kind_and_endpoint_tell_entries_apart() {
        let mut seen = HashSet::new();
        for provider in ai_provider_catalog() {
            assert!(
                seen.insert((&provider.kind, &provider.endpoint)),
                "{}",
                provider.id
            );
        }
    }

    #[test]
    fn every_endpoint_uses_https_and_ends_with_a_slash() {
        for provider in ai_provider_catalog() {
            if let Some(endpoint) = &provider.endpoint {
                assert!(endpoint.starts_with("https://"), "{endpoint}");
                assert!(endpoint.ends_with('/'), "{endpoint}");
                assert!(url::Url::parse(endpoint).is_ok(), "{endpoint}");
            }
        }
    }

    #[test]
    fn every_kind_is_one_noura_sends_requests_through() {
        for provider in ai_provider_catalog() {
            assert!(
                local_core::is_provider_kind(&provider.kind),
                "{}: {}",
                provider.id,
                provider.kind
            );
            assert!(!provider.name.trim().is_empty(), "{}", provider.id);
            assert!(!provider.model.trim().is_empty(), "{}", provider.id);
            assert_ne!(provider.context_window, Some(0), "{}", provider.id);
        }
    }

    #[test]
    fn featured_providers_are_the_native_ones() {
        for provider in ai_provider_catalog() {
            assert_eq!(
                provider.featured,
                provider.endpoint.is_none(),
                "{}",
                provider.id
            );
        }
        let anthropic = ai_provider_catalog()
            .iter()
            .find(|provider| provider.id == "anthropic")
            .unwrap();
        assert_eq!(
            (anthropic.kind.as_str(), anthropic.model.as_str()),
            ("anthropic", "claude-sonnet-5-5")
        );
    }

    /// No provider starts on a model Noura knows its provider retired.
    #[test]
    fn no_default_model_is_retired() {
        for provider in ai_provider_catalog() {
            assert!(
                local_core::RETIRED_MODELS
                    .iter()
                    .all(|(kind, retired, _, _)| (*kind, *retired)
                        != (provider.kind.as_str(), provider.model.as_str())),
                "{}'s default {} is retired",
                provider.id,
                provider.model
            );
        }
    }

    #[test]
    fn every_default_model_is_one_of_its_providers_models() {
        for provider in ai_provider_catalog() {
            assert!(
                provider
                    .models
                    .iter()
                    .any(|model| model.id == provider.model),
                "{}: {}",
                provider.id,
                provider.model
            );
        }
    }

    #[test]
    fn model_ids_are_unique_within_a_provider() {
        for provider in ai_provider_catalog() {
            let mut seen = HashSet::new();
            for model in &provider.models {
                assert!(seen.insert(&model.id), "{}: {}", provider.id, model.id);
                assert!(!model.id.trim().is_empty(), "{}", provider.id);
                assert!(
                    !model.name.trim().is_empty(),
                    "{}: {}",
                    provider.id,
                    model.id
                );
                assert_ne!(
                    model.context_window,
                    Some(0),
                    "{}: {}",
                    provider.id,
                    model.id
                );
            }
        }
    }

    #[test]
    fn neuralwatt_is_offered() {
        let neuralwatt = ai_provider_catalog()
            .iter()
            .find(|provider| provider.id == "neuralwatt")
            .unwrap();
        assert_eq!(neuralwatt.name, "Neuralwatt");
        assert_eq!(neuralwatt.kind, "openai");
        assert_eq!(
            neuralwatt.endpoint.as_deref(),
            Some("https://api.neuralwatt.com/v1/")
        );
        let kimi = neuralwatt
            .models
            .iter()
            .find(|model| model.id == "kimi-k3.1-pro")
            .unwrap();
        assert_eq!(kimi.name, "Kimi K3.1 Pro");
        assert!(neuralwatt.models.len() > 1);
    }
}
