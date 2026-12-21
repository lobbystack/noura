//! Shared identifiers and formatting helpers for plain chats: the internal
//! default Orb handle, effort labels, and provider/model choice keys.

use plugin_sdk::{
    ai::{self, Effort, Orb, OrbState},
    locale,
};

/// The default Orb's ID, used internally as the storage and settings handle
/// for plain chats.
pub(crate) const DEFAULT_ORB: &str = "orb_00000000000000000000000000";

/// The default Orb handle used when Noura can't read the list of Orbs.
pub(crate) fn default_orb() -> Orb {
    Orb {
        id: DEFAULT_ORB.to_owned(),
        title: "Chat".to_owned(),
        revision: String::new(),
        avatar: None,
        color: None,
        provider: None,
        model: None,
        effort: None,
        state: OrbState::Idle,
        thread: None,
        tools: Vec::new(),
        triggers: Vec::new(),
        problem: None,
    }
}

/// An effort's choice ID.
pub(crate) fn effort_id(effort: Effort) -> &'static str {
    match effort {
        Effort::Off => "off",
        Effort::Low => "low",
        Effort::Medium => "medium",
        Effort::High => "high",
    }
}

pub(crate) fn effort_label(effort: Effort) -> &'static str {
    let lang = locale::lang();
    match effort {
        Effort::Off => lang.pick("Off", "Désactivé", "Desactivado"),
        Effort::Low => lang.pick("Low", "Faible", "Bajo"),
        Effort::Medium => lang.pick("Medium", "Moyen", "Medio"),
        Effort::High => lang.pick("High", "Élevé", "Alto"),
    }
}

pub(crate) fn effort_named(id: &str) -> Option<Effort> {
    [Effort::Off, Effort::Low, Effort::Medium, Effort::High]
        .into_iter()
        .find(|effort| effort_id(*effort) == id)
}

/// The models' choice ID for `model` of `provider`: both, as JSON, so
/// neither needs a separator it can't hold.
pub(crate) fn model_id(provider: &str, model: &str) -> String {
    serde_json::json!([provider, model]).to_string()
}

/// The provider and model a models' choice ID names.
pub(crate) fn model_named(id: &str) -> Option<(String, String)> {
    let [provider, model]: [String; 2] = serde_json::from_str(id).ok()?;
    Some((provider, model))
}

/// The provider a chat asks: the default handle's own when still enabled,
/// or the first available provider.
pub(crate) fn provider_of(orb: &Orb, providers: &[ai::Provider]) -> Option<ai::Provider> {
    orb.provider
        .as_deref()
        .and_then(|chosen| providers.iter().find(|provider| provider.id == chosen))
        .or_else(|| providers.first())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_choice_names_its_provider_and_model() {
        let id = model_id("my \"claude\"", "claude-opus-5-5");
        assert_eq!(
            model_named(&id),
            Some(("my \"claude\"".to_owned(), "claude-opus-5-5".to_owned()))
        );
        assert_eq!(model_named("claude-opus-5-5"), None);
    }
}
