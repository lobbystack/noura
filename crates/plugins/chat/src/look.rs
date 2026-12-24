//! Shared identifiers and formatting helpers for plain chats: the internal
//! default Orb handle, effort levels, and provider/model choice keys.

use plugin_sdk::{
    ai::{self, EffortLevel, ModelLevels, Orb, OrbState},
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

/// A level's choice ID.
pub(crate) fn level_id(level: EffortLevel) -> &'static str {
    match level {
        EffortLevel::Off => "off",
        EffortLevel::Low => "low",
        EffortLevel::Medium => "medium",
        EffortLevel::High => "high",
        EffortLevel::ExtraHigh => "xhigh",
        EffortLevel::Max => "max",
    }
}

pub(crate) fn level_label(level: EffortLevel) -> &'static str {
    let lang = locale::lang();
    match level {
        EffortLevel::Off => lang.pick("Off", "Désactivé", "Desactivado"),
        EffortLevel::Low => lang.pick("Low", "Faible", "Bajo"),
        EffortLevel::Medium => lang.pick("Medium", "Moyen", "Medio"),
        EffortLevel::High => lang.pick("High", "Élevé", "Alto"),
        EffortLevel::ExtraHigh => lang.pick("Extra high", "Très élevé", "Muy alto"),
        EffortLevel::Max => lang.pick("Max", "Max", "Máx."),
    }
}

pub(crate) fn level_named(id: &str) -> Option<EffortLevel> {
    [
        EffortLevel::Off,
        EffortLevel::Low,
        EffortLevel::Medium,
        EffortLevel::High,
        EffortLevel::ExtraHigh,
        EffortLevel::Max,
    ]
    .into_iter()
    .find(|level| level_id(*level) == id)
}

/// The level of `model` a request asks for when you chose `chosen`: that
/// one, the nearest lower one the model has, or its lowest. With none
/// chosen, the model's own default.
pub(crate) fn level_shown(model: &ModelLevels, chosen: Option<EffortLevel>) -> Option<EffortLevel> {
    let Some(chosen) = chosen else {
        return model.default_level;
    };
    let lower = model.levels.iter().rev().find(|level| **level <= chosen);
    lower.or(model.levels.first()).copied()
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

/// The provider a chat asks: the default handle's own, or your first when
/// it names none. None when the one it names is gone, so you choose again.
pub(crate) fn provider_of(orb: &Orb, providers: &[ai::Provider]) -> Option<ai::Provider> {
    match orb.provider.as_deref() {
        Some(chosen) => providers.iter().find(|provider| provider.id == chosen),
        None => providers.first(),
    }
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

#[cfg(test)]
mod level_tests {
    use super::*;

    #[test]
    fn a_level_the_model_lacks_shows_as_the_nearest_lower_one() {
        use EffortLevel::{High, Low, Max, Medium, Off};
        let model = ModelLevels {
            provider: "p".into(),
            model: "m".into(),
            levels: vec![Low, High, Max],
            default_level: Some(High),
        };
        assert_eq!(level_shown(&model, Some(Max)), Some(Max));
        assert_eq!(
            level_shown(&model, Some(EffortLevel::ExtraHigh)),
            Some(High)
        );
        assert_eq!(level_shown(&model, Some(Medium)), Some(Low));
        assert_eq!(level_shown(&model, Some(Off)), Some(Low));
        assert_eq!(level_shown(&model, None), Some(High));
    }
}
