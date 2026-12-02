//! The providers Settings offers to connect with only a key: the models.dev
//! catalog OpenCode uses, compiled in. `scripts/ai-providers.sh` writes
//! `catalog/ai-providers.json` from it, keeping each provider Noura's
//! provider client reaches with a key at a fixed HTTPS address, and
//! `docs/provenance/models-dev.md` records the rules.
//!
//! A provider genai connects to natively has no address of its own. Any
//! other has the base address its requests go to, ending in `/` so the
//! client's request paths join onto it.

use std::sync::LazyLock;

use serde::Deserialize;

/// The catalog file `scripts/ai-providers.sh` writes.
const CATALOG_JSON: &str = include_str!("../../catalog/ai-providers.json");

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
}

static CATALOG: LazyLock<Vec<AiCatalogProvider>> = LazyLock::new(|| {
    serde_json::from_str(CATALOG_JSON).expect("the bundled AI provider catalog parses")
});

/// Every provider in the catalog, sorted by name.
pub fn ai_provider_catalog() -> &'static [AiCatalogProvider] {
    &CATALOG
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
    }
}
