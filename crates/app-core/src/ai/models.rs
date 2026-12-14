//! The models an Orb can ask, and how hard each reasons: the efforts a
//! model takes, the one it uses when none is chosen, and what a request
//! sends the provider for an effort. Also how many tokens each model
//! reads at most, its context window, which decides when a run's chat
//! needs a summary.
//!
//! The efforts follow each provider's documentation as of November 2026.
//! Anthropic: Claude 4.6 and later take `output_config.effort` with
//! adaptive thinking, Claude 5 and Fable think by default and some reject
//! `thinking: disabled`, older Claude 4 models take a thinking budget.
//! OpenAI: GPT-5.1 and later take `reasoning_effort` `none` to `high`,
//! GPT-5 `minimal` to `high`, and the o-series `low` to `high`. Gemini 2.5
//! takes a thinking budget and Gemini 3 and later a thinking level, and
//! Grok 3 Mini takes `low` or `high`. `genai` writes each provider's own
//! parameter from the [`AiReasoning`] a request carries.

use local_core::{AiProviderConfig, AiReasoning};
use plugin_host::{AiEffort, AiModel};

use jiff::Timestamp;

use super::catalog::{AiCatalogModel, catalog_entry};

/// Anthropic's current models, which Noura lists beside its own model for
/// an Anthropic provider that matches no catalog entry, such as one at a
/// proxy's address.
const ANTHROPIC_MODELS: [&str; 4] = [
    "claude-fable-5-2",
    "claude-opus-5-5",
    "claude-sonnet-5-5",
    "claude-haiku-5-5",
];

/// The context window Noura counts on for a model it doesn't know and
/// whose provider reports none, in tokens.
pub(crate) const FALLBACK_WINDOW: u32 = 8_192;

/// The context window of each model Noura offers or suggests by name, by
/// provider kind, in tokens, as each provider's model pages said on
/// 2026-12-12. OpenAI's other kinds read OpenAI's entries.
const WINDOWS: [(&str, &str, u32); 10] = [
    ("anthropic", "claude-fable-5-2", 1_000_000),
    ("anthropic", "claude-opus-5-5", 1_000_000),
    ("anthropic", "claude-sonnet-5-5", 1_000_000),
    ("anthropic", "claude-haiku-5-5", 1_000_000),
    ("openai", "gpt-6-luna", 1_050_000),
    ("gemini", "gemini-4-hydrogen", 1_000_000),
    ("groq", "openai/gpt-oss-120b", 131_072),
    ("together", "deepseek-ai/DeepSeek-V4.1-Flash", 1_000_000),
    ("deepseek", "deepseek-flash", 1_000_000),
    ("cohere", "command-a-03-2025", 256_000),
];

/// The context window of the model `model` of a provider of `kind` at
/// `endpoint`: the one you `set` for the provider, then the one Noura
/// checked for the model, then the models.dev catalog's, then the one
/// the provider `reported`, then [`FALLBACK_WINDOW`].
pub(crate) fn context_window(
    kind: &str,
    endpoint: Option<&str>,
    model: &str,
    set: Option<u32>,
    reported: Option<u32>,
) -> u32 {
    set.filter(|window| *window > 0)
        .or_else(|| known_window(kind, model))
        .or_else(|| catalog_window(kind, endpoint, model))
        .or(reported.filter(|window| *window > 0))
        .unwrap_or(FALLBACK_WINDOW)
}

/// The context window the models.dev catalog gives the model `model` of
/// the entry a provider of `kind` at `endpoint` matches. OpenAI's other
/// kinds at OpenAI's own address read OpenAI's entry.
fn catalog_window(kind: &str, endpoint: Option<&str>, model: &str) -> Option<u32> {
    let kind = match (kind, endpoint) {
        ("openai_resp" | "chatgpt", None) => "openai",
        (kind, _) => kind,
    };
    catalog_entry(kind, endpoint)?
        .models
        .iter()
        .find(|known| known.id == model)?
        .context_window
        .filter(|window| *window > 0)
}

/// The context window Noura knows for the model `model` of a provider of
/// `kind`: from [`WINDOWS`], or for another Claude model from its
/// generation.
fn known_window(kind: &str, model: &str) -> Option<u32> {
    let kind = match kind {
        "openai_resp" | "chatgpt" => "openai",
        kind => kind,
    };
    if let Some((_, _, window)) = WINDOWS
        .iter()
        .find(|(known_kind, known, _)| *known_kind == kind && *known == model)
    {
        return Some(*window);
    }
    if kind != "anthropic" {
        return None;
    }
    // Claude Opus and Sonnet 4.6 and later read 1M tokens; the other
    // Claude 4 models and Claude Sonnet 3.7 read 200K.
    let claude = Claude::parse(model)?;
    Some(match (claude.family, claude.version) {
        (_, (major, _)) if major >= 5 => 1_000_000,
        (Family::Opus | Family::Sonnet, version) if version >= (4, 6) => 1_000_000,
        (_, (4, _)) | (Family::Sonnet, (3, 7)) => 200_000,
        _ => return None,
    })
}

const OFF_TO_HIGH: &[AiEffort] = &[
    AiEffort::Off,
    AiEffort::Low,
    AiEffort::Medium,
    AiEffort::High,
];
const LOW_TO_HIGH: &[AiEffort] = &[AiEffort::Low, AiEffort::Medium, AiEffort::High];
const LOW_OR_HIGH: &[AiEffort] = &[AiEffort::Low, AiEffort::High];

/// The efforts a model takes, from least to most, and the one it reasons
/// with when none is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Efforts {
    pub(crate) efforts: &'static [AiEffort],
    pub(crate) default: Option<AiEffort>,
    /// How Off reaches the provider: no reasoning, or the least it allows.
    off: AiReasoning,
    /// The model reasons only when a request asks it to. A request that
    /// answers its tool calls then asks for no reasoning: Noura keeps an
    /// answer's reasoning blocks only in memory, so a run resumed after a
    /// quit would send its tool results without them.
    asked: bool,
}

const fn efforts(efforts: &'static [AiEffort], default: Option<AiEffort>) -> Efforts {
    Efforts {
        efforts,
        default,
        off: AiReasoning::Zero,
        asked: false,
    }
}

/// How far back a model's release counts as recent: six average months,
/// as OpenCode measures them.
const RECENT: std::time::Duration = std::time::Duration::from_millis(6 * 2_629_746_000);

/// A model a provider offers, with whether the plugins' pickers show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offered {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) context_window: Option<u32>,
    pub(crate) shown: bool,
}

/// The models `provider` offers at `now`: its own model first, then the
/// others of the catalog entry it matches by kind and address, by name. A
/// provider that matches none, such as an Ollama server, offers its own
/// model, and an Anthropic one also Anthropic's current models.
///
/// The pickers show the provider's own model, and any other you chose to
/// show and didn't hide. A model you didn't choose for shows when
/// [`shown_at_first`] says so, as OpenCode decides.
pub(crate) fn offered(provider: &AiProviderConfig, now: Timestamp) -> Vec<Offered> {
    let kind = provider.kind.as_str();
    let shown = |id: &str, at_first: bool| {
        id == provider.model
            || (!provider.hidden_models.iter().any(|hidden| hidden == id)
                && (at_first || provider.shown_models.iter().any(|shown| shown == id)))
    };
    let named = |id: &str, catalog_name: Option<&str>, context_window: Option<u32>, at_first| {
        Offered {
            id: id.to_owned(),
            // models.dev names a model it doesn't list by its ID; Noura's
            // own names read better then.
            name: catalog_name
                .filter(|catalog_name| *catalog_name != id)
                .map_or_else(|| name(kind, id), str::to_owned),
            context_window,
            shown: shown(id, at_first),
        }
    };
    let Some(entry) = catalog_entry(kind, provider.endpoint.as_deref()) else {
        let known: &[&str] = match kind {
            "anthropic" => &ANTHROPIC_MODELS,
            _ => &[],
        };
        let mut offered = vec![named(&provider.model, None, None, true)];
        offered.extend(
            known
                .iter()
                .filter(|id| **id != provider.model)
                .map(|id| named(id, None, None, true)),
        );
        return offered;
    };
    let at_first = shown_at_first(&entry.models, now);
    let own = entry.models.iter().find(|model| model.id == provider.model);
    let mut offered = vec![named(
        &provider.model,
        own.map(|model| model.name.as_str()),
        own.and_then(|model| model.context_window),
        true,
    )];
    offered.extend(
        entry
            .models
            .iter()
            .zip(at_first)
            .filter(|(model, _)| model.id != provider.model)
            .map(|(model, at_first)| {
                named(&model.id, Some(&model.name), model.context_window, at_first)
            }),
    );
    offered
}

/// Whether each of a provider's catalog `models` shows until you choose,
/// at `now`, by OpenCode's rule: the newest release of each family among
/// the models released within six months of `now`, a tie going to the
/// first listed, and every model without a release date.
pub(crate) fn shown_at_first(models: &[AiCatalogModel], now: Timestamp) -> Vec<bool> {
    let released: Vec<Option<Timestamp>> = models
        .iter()
        .map(|model| model.release_date.as_deref().and_then(release))
        .collect();
    let recent = |released: Timestamp| now.duration_since(released).unsigned_abs() < RECENT;
    // The newest recent model of each family, as an index into `models`.
    let mut newest: Vec<(Option<&str>, usize)> = Vec::new();
    for (index, model) in models.iter().enumerate() {
        if !released[index].is_some_and(recent) {
            continue;
        }
        let family = model.family.as_deref();
        match newest.iter_mut().find(|(known, _)| *known == family) {
            Some((_, best)) => {
                if model.release_date > models[*best].release_date {
                    *best = index;
                }
            }
            None => newest.push((family, index)),
        }
    }
    (0..models.len())
        .map(|index| released[index].is_none() || newest.iter().any(|(_, best)| *best == index))
        .collect()
}

/// The instant a `YYYY-MM-DD` or `YYYY-MM` release date starts, in UTC,
/// or none when it isn't one.
fn release(date: &str) -> Option<Timestamp> {
    let day = match date.len() {
        7 => format!("{date}-01"),
        10 => date.to_owned(),
        _ => return None,
    };
    let day: jiff::civil::Date = day.parse().ok()?;
    day.to_zoned(jiff::tz::TimeZone::UTC)
        .ok()
        .map(|zoned| zoned.timestamp())
}

/// The models of `providers` the pickers show at `now`, provider by
/// provider, each one's own model first.
pub(crate) fn models(providers: &[AiProviderConfig], now: Timestamp) -> Vec<AiModel> {
    let mut models: Vec<AiModel> = Vec::new();
    for provider in providers {
        for model in offered(provider, now) {
            if !model.shown {
                continue;
            }
            let efforts = efforts_of(&provider.kind, &model.id);
            models.push(AiModel {
                provider: provider.id.clone(),
                id: model.id,
                name: model.name,
                efforts: efforts
                    .map(|known| known.efforts.to_vec())
                    .unwrap_or_default(),
                default_effort: efforts.and_then(|known| known.default),
            });
        }
    }
    models
}

/// The name Noura shows for the model `id` of a provider of `kind`, such
/// as `Claude Opus 5.5`, or the ID itself.
pub(crate) fn name(kind: &str, id: &str) -> String {
    if kind != "anthropic" {
        return id.to_owned();
    }
    let Some(claude) = Claude::parse(id) else {
        return id.to_owned();
    };
    let family = match claude.family {
        Family::Opus => "Opus",
        Family::Sonnet => "Sonnet",
        Family::Haiku => "Haiku",
        Family::Fable => "Fable",
        Family::Mythos => "Mythos",
    };
    match claude.version {
        (major, 0) if !claude.minor => format!("Claude {family} {major}"),
        (major, minor) => format!("Claude {family} {major}.{minor}"),
    }
}

/// What the request asks the provider for when the model `model` of a
/// provider of `kind` reasons with `effort`, or none when the model takes
/// no such setting. `answers_tools` says the request answers the model's
/// tool calls.
pub(crate) fn reasoning(
    kind: &str,
    model: &str,
    effort: AiEffort,
    answers_tools: bool,
) -> Option<AiReasoning> {
    let known = efforts_of(kind, model)?;
    if !known.efforts.contains(&effort) || (known.asked && answers_tools) {
        return None;
    }
    Some(match effort {
        AiEffort::Off => known.off,
        AiEffort::Low => AiReasoning::Low,
        AiEffort::Medium => AiReasoning::Medium,
        AiEffort::High => AiReasoning::High,
    })
}

/// Whether the model `model` of a provider of `kind` takes images in a
/// request. Noura says yes only for the models it knows do: every Claude
/// and Gemini model, OpenAI's GPT-4o, GPT-4.1, GPT-5 and o-series models
/// past o1-mini, and Grok 4. Any other model gets a note in place of an
/// image.
pub(crate) fn takes_images(kind: &str, model: &str) -> bool {
    let model = model.rsplit('/').next().unwrap_or(model);
    match kind {
        "anthropic" => model.starts_with("claude-"),
        "gemini" => model.starts_with("gemini-"),
        "openai" | "openai_resp" | "chatgpt" => {
            ["gpt-4o", "gpt-4.1", "gpt-5", "o3", "o4"]
                .iter()
                .any(|prefix| model.starts_with(prefix))
                || (model.starts_with("o1") && !model.starts_with("o1-mini"))
        }
        "xai" => model.starts_with("grok-4"),
        _ => false,
    }
}

/// The efforts the model `model` of a provider of `kind` takes, or none
/// when Noura can't set how hard it reasons.
pub(crate) fn efforts_of(kind: &str, model: &str) -> Option<Efforts> {
    match kind {
        "anthropic" => anthropic(model),
        "openai" | "openai_resp" | "chatgpt" => openai(model, kind != "openai"),
        "gemini" => gemini(model),
        "xai" if model.starts_with("grok-3-mini") => {
            Some(efforts(LOW_OR_HIGH, Some(AiEffort::Low)))
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Opus,
    Sonnet,
    Haiku,
    Fable,
    Mythos,
}

/// A Claude model's family and version, as its ID names them.
struct Claude {
    family: Family,
    version: (u32, u32),
    /// The ID names a minor version, as `claude-opus-5-5` does and
    /// `claude-opus-5` doesn't.
    minor: bool,
}

impl Claude {
    /// `claude-<family>-<major>[-<minor>][-<date>]`, or the older
    /// `claude-<major>-<minor>-<family>[-<date>]`.
    fn parse(id: &str) -> Option<Self> {
        let parts: Vec<&str> = id.strip_prefix("claude-")?.split('-').collect();
        let family = |part: &str| match part {
            "opus" => Some(Family::Opus),
            "sonnet" => Some(Family::Sonnet),
            "haiku" => Some(Family::Haiku),
            "fable" => Some(Family::Fable),
            "mythos" => Some(Family::Mythos),
            _ => None,
        };
        // A version part has one or two digits; a date has eight.
        let number = |part: Option<&&str>| {
            part.filter(|part| (1..=2).contains(&part.len()))
                .and_then(|part| part.parse::<u32>().ok())
        };
        if let Some(family) = parts.first().and_then(|part| family(part)) {
            let major = number(parts.get(1))?;
            let minor = number(parts.get(2));
            return Some(Self {
                family,
                version: (major, minor.unwrap_or(0)),
                minor: minor.is_some(),
            });
        }
        let major = number(parts.first())?;
        let minor = number(parts.get(1));
        let at = if minor.is_some() { 2 } else { 1 };
        let family = parts.get(at).and_then(|part| family(part))?;
        Some(Self {
            family,
            version: (major, minor.unwrap_or(0)),
            minor: minor.is_some(),
        })
    }
}

/// Claude 5 and Fable reason by default and take an effort; Opus 5.5 and
/// Sonnet 5.5 refuse `thinking: disabled`, so they offer no Off. Claude
/// 4.6 to 4.8 reason only when asked, with an effort and adaptive
/// thinking; Opus 4.5 takes an effort without thinking; older Claude 4
/// and Claude 3.7 Sonnet take a thinking budget.
fn anthropic(model: &str) -> Option<Efforts> {
    let claude = Claude::parse(model)?;
    let asked = |efforts: Efforts| Efforts {
        asked: true,
        ..efforts
    };
    let high = Some(AiEffort::High);
    let medium = Some(AiEffort::Medium);
    let off = Some(AiEffort::Off);
    Some(match (claude.family, claude.version) {
        (Family::Fable | Family::Mythos, _) => efforts(LOW_TO_HIGH, high),
        (Family::Opus, version) if version >= (5, 5) => efforts(LOW_TO_HIGH, medium),
        (Family::Opus, (5, _)) => efforts(LOW_TO_HIGH, high),
        (Family::Sonnet, version) if version >= (5, 5) => efforts(LOW_TO_HIGH, high),
        (Family::Sonnet, (5, _)) => efforts(OFF_TO_HIGH, high),
        (Family::Haiku, (major, _)) if major >= 5 => efforts(OFF_TO_HIGH, medium),
        (Family::Opus, (4, 5)) => efforts(LOW_TO_HIGH, high),
        (Family::Opus | Family::Sonnet, (4, _)) | (Family::Haiku, (4, 5)) => {
            asked(efforts(OFF_TO_HIGH, off))
        }
        (Family::Sonnet, (3, 7)) => asked(efforts(OFF_TO_HIGH, off)),
        _ => return None,
    })
}

/// GPT-5.1 and later reason with `none` by default; GPT-5 turns down to
/// `minimal` at least. The Responses interface takes no `none` through
/// `genai`, so it offers no Off for them. The o-series take `low` to
/// `high`.
fn openai(model: &str, responses: bool) -> Option<Efforts> {
    if model.contains("-chat") {
        return None;
    }
    let medium = Some(AiEffort::Medium);
    if let Some(rest) = model.strip_prefix("gpt-5") {
        let versioned = rest.starts_with('.');
        return Some(if versioned && model.contains("codex") {
            efforts(LOW_TO_HIGH, medium)
        } else if versioned && responses {
            efforts(LOW_TO_HIGH, Some(AiEffort::Low))
        } else if versioned {
            efforts(OFF_TO_HIGH, Some(AiEffort::Off))
        } else {
            Efforts {
                off: AiReasoning::Minimal,
                ..efforts(OFF_TO_HIGH, medium)
            }
        });
    }
    if model.starts_with("gpt-6") {
        return Some(if responses {
            efforts(LOW_TO_HIGH, Some(AiEffort::Low))
        } else {
            efforts(OFF_TO_HIGH, Some(AiEffort::Off))
        });
    }
    let reasoning = ["o1", "o3", "o3-mini", "o3-pro", "o4-mini"]
        .iter()
        .any(|name| model == *name || model.strip_prefix(name).is_some_and(dated));
    reasoning.then(|| efforts(LOW_TO_HIGH, medium))
}

/// Whether `rest` is a date after a model's name, as in `o3-2025-04-16`.
fn dated(rest: &str) -> bool {
    rest.strip_prefix('-').is_some_and(|date| {
        !date.is_empty()
            && date
                .chars()
                .all(|letter| letter.is_ascii_digit() || letter == '-')
    })
}

/// Gemini 2.5 takes a thinking budget, which `genai` sets from low,
/// medium or high; Gemini 3 and later take a thinking level, of which
/// every model takes low and high.
fn gemini(model: &str) -> Option<Efforts> {
    let version = model.strip_prefix("gemini-")?;
    let major: u32 = version.split(['.', '-']).next()?.parse().ok()?;
    if major >= 3 {
        return Some(efforts(LOW_OR_HIGH, Some(AiEffort::High)));
    }
    version
        .starts_with("2.5")
        .then(|| efforts(LOW_TO_HIGH, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered(kind: &str, model: &str) -> (Vec<AiEffort>, Option<AiEffort>) {
        efforts_of(kind, model).map_or((Vec::new(), None), |known| {
            (known.efforts.to_vec(), known.default)
        })
    }

    #[test]
    fn claude_models_take_the_efforts_their_generation_allows() {
        use AiEffort::{High, Low, Medium, Off};
        assert_eq!(
            offered("anthropic", "claude-opus-5-5"),
            (vec![Low, Medium, High], Some(Medium))
        );
        assert_eq!(
            offered("anthropic", "claude-sonnet-5-5"),
            (vec![Low, Medium, High], Some(High))
        );
        assert_eq!(
            offered("anthropic", "claude-haiku-5-5"),
            (vec![Off, Low, Medium, High], Some(Medium))
        );
        assert_eq!(
            offered("anthropic", "claude-fable-5-2"),
            (vec![Low, Medium, High], Some(High))
        );
        assert_eq!(
            offered("anthropic", "claude-opus-4-8"),
            (vec![Off, Low, Medium, High], Some(Off))
        );
        assert_eq!(
            offered("anthropic", "claude-sonnet-4-5-20250929"),
            (vec![Off, Low, Medium, High], Some(Off))
        );
        assert_eq!(
            offered("anthropic", "claude-3-7-sonnet-20250219"),
            (vec![Off, Low, Medium, High], Some(Off))
        );
        assert_eq!(offered("anthropic", "claude-3-5-haiku-20241022").0, []);
        assert_eq!(offered("anthropic", "my-proxy-model").0, []);
    }

    #[test]
    fn openai_reasoning_models_take_reasoning_effort() {
        use AiEffort::{High, Low, Medium, Off};
        assert_eq!(
            offered("openai", "gpt-5.1"),
            (vec![Off, Low, Medium, High], Some(Off))
        );
        assert_eq!(
            offered("openai", "gpt-5-mini"),
            (vec![Off, Low, Medium, High], Some(Medium))
        );
        assert_eq!(
            offered("openai", "o4-mini"),
            (vec![Low, Medium, High], Some(Medium))
        );
        assert_eq!(
            offered("openai", "o3-2025-04-16"),
            (vec![Low, Medium, High], Some(Medium))
        );
        assert_eq!(offered("openai", "gpt-4.1-mini").0, []);
        assert_eq!(offered("openai", "gpt-5.1-chat-latest").0, []);
        assert_eq!(offered("openai", "o1-mini").0, []);
        assert_eq!(offered("openai_resp", "gpt-5.1").0, [Low, Medium, High]);
    }

    #[test]
    fn off_reaches_each_provider_in_its_own_terms() {
        assert_eq!(
            reasoning("openai", "gpt-5.1", AiEffort::Off, false),
            Some(AiReasoning::Zero)
        );
        assert_eq!(
            reasoning("openai", "gpt-5", AiEffort::Off, false),
            Some(AiReasoning::Minimal)
        );
        assert_eq!(
            reasoning("anthropic", "claude-haiku-5-5", AiEffort::Off, false),
            Some(AiReasoning::Zero)
        );
        // Opus 5.5 can't turn reasoning off.
        assert_eq!(
            reasoning("anthropic", "claude-opus-5-5", AiEffort::Off, false),
            None
        );
        assert_eq!(
            reasoning("xai", "grok-3-mini", AiEffort::Medium, false),
            None
        );
        assert_eq!(reasoning("ollama", "llama3", AiEffort::High, false), None);
    }

    #[test]
    fn a_model_that_reasons_only_when_asked_answers_its_tool_calls_without() {
        assert_eq!(
            reasoning("anthropic", "claude-opus-4-8", AiEffort::High, false),
            Some(AiReasoning::High)
        );
        assert_eq!(
            reasoning("anthropic", "claude-opus-4-8", AiEffort::High, true),
            None
        );
        // Claude 5 reasons with each request anyway.
        assert_eq!(
            reasoning("anthropic", "claude-sonnet-5-5", AiEffort::Low, true),
            Some(AiReasoning::Low)
        );
    }

    #[test]
    fn gemini_takes_a_budget_before_3_and_a_level_after() {
        use AiEffort::{High, Low, Medium};
        assert_eq!(
            offered("gemini", "gemini-2.5-flash"),
            (vec![Low, Medium, High], None)
        );
        assert_eq!(
            offered("gemini", "gemini-3-pro"),
            (vec![Low, High], Some(High))
        );
        assert_eq!(offered("gemini", "gemini-2.0-flash").0, []);
    }

    #[test]
    fn every_catalog_model_has_a_window() {
        for id in ANTHROPIC_MODELS {
            assert!(known_window("anthropic", id).is_some(), "{id}");
        }
        // Each native provider's suggested model, but OpenRouter's, which
        // picks a model per request, and those whose window no page
        // confirmed.
        for entry in crate::ai::ai_provider_catalog() {
            if !entry.featured
                || matches!(
                    entry.kind.as_str(),
                    "open_router" | "xai" | "fireworks" | "mistral"
                )
            {
                continue;
            }
            assert!(
                known_window(&entry.kind, &entry.model).is_some(),
                "{} {}",
                entry.kind,
                entry.model
            );
        }
        for (kind, model, window) in WINDOWS {
            assert_eq!(context_window(kind, None, model, None, None), window);
        }
        assert_eq!(known_window("chatgpt", "gpt-6-luna"), Some(1_050_000));
        assert_eq!(
            known_window("anthropic", "claude-opus-4-8"),
            Some(1_000_000)
        );
        assert_eq!(
            known_window("anthropic", "claude-sonnet-4-5-20250929"),
            Some(200_000)
        );
    }

    /// An Ollama server on this computer.
    const LOCAL: Option<&str> = Some("http://localhost:11434/v1/");

    /// A model Noura didn't check reads its window from the catalog entry
    /// its provider matches by kind and address, after your setting and
    /// before what the provider reports.
    #[test]
    fn a_catalog_model_reads_its_window_from_the_catalog() {
        let entry = catalog("neuralwatt");
        let endpoint = entry.endpoint.as_deref();
        let (model, window) = entry
            .models
            .iter()
            .find_map(|model| Some((model.id.as_str(), model.context_window?)))
            .expect("a Neuralwatt model with a window");
        assert_eq!(
            context_window(&entry.kind, endpoint, model, None, Some(4_096)),
            window
        );
        assert_eq!(
            context_window(&entry.kind, endpoint, model, Some(32_000), None),
            32_000
        );
        // The same model at another address matches no entry.
        assert_eq!(
            context_window(&entry.kind, LOCAL, model, None, Some(4_096)),
            4_096
        );
        // A model the entry doesn't list takes what the provider reports.
        assert_eq!(
            context_window(&entry.kind, endpoint, "not-listed", None, Some(4_096)),
            4_096
        );
        // Every catalog model with a window reads it, unless Noura checked
        // its own.
        for entry in super::super::ai_provider_catalog() {
            for model in &entry.models {
                let Some(window) = model.context_window else {
                    continue;
                };
                if known_window(&entry.kind, &model.id).is_some() {
                    continue;
                }
                assert_eq!(
                    context_window(
                        &entry.kind,
                        entry.endpoint.as_deref(),
                        &model.id,
                        None,
                        None
                    ),
                    window,
                    "{} {}",
                    entry.id,
                    model.id
                );
            }
        }
    }

    #[test]
    fn unknown_models_fall_back() {
        // Your setting for the provider comes first.
        assert_eq!(
            context_window("anthropic", None, "claude-opus-5-5", Some(32_000), None),
            32_000
        );
        // A model Noura doesn't know takes what its provider reports.
        assert_eq!(
            context_window("ollama", LOCAL, "llama3", None, Some(131_072)),
            131_072
        );
        assert_eq!(
            context_window("ollama", LOCAL, "llama3", None, None),
            FALLBACK_WINDOW
        );
        assert_eq!(
            context_window("anthropic", None, "my-proxy-model", None, None),
            FALLBACK_WINDOW
        );
        // What the provider reports never overrides what Noura knows.
        assert_eq!(
            context_window("anthropic", None, "claude-haiku-5-5", None, Some(4_096)),
            1_000_000
        );
    }

    #[test]
    fn claude_models_read_as_their_names() {
        assert_eq!(name("anthropic", "claude-opus-5-5"), "Claude Opus 5.5");
        assert_eq!(name("anthropic", "claude-opus-5"), "Claude Opus 5");
        assert_eq!(
            name("anthropic", "claude-sonnet-4-5-20250929"),
            "Claude Sonnet 4.5"
        );
        assert_eq!(
            name("anthropic", "claude-3-7-sonnet-latest"),
            "Claude Sonnet 3.7"
        );
        assert_eq!(name("openai", "gpt-5.1"), "gpt-5.1");
    }

    fn provider(id: &str, kind: &str, model: &str, endpoint: Option<&str>) -> AiProviderConfig {
        AiProviderConfig {
            id: id.to_owned(),
            kind: kind.to_owned(),
            display_name: id.to_owned(),
            model: model.to_owned(),
            endpoint: endpoint.map(str::to_owned),
            credential_ref: None,
            enabled: true,
            context_window: None,
            shown_models: Vec::new(),
            hidden_models: Vec::new(),
        }
    }

    /// The day this was written, which the tests count from so a later
    /// catalog doesn't change what they expect.
    fn today() -> Timestamp {
        "2026-12-02T12:00:00Z".parse().unwrap()
    }

    fn catalog(id: &str) -> &'static super::super::AiCatalogProvider {
        super::super::ai_provider_catalog()
            .iter()
            .find(|entry| entry.id == id)
            .unwrap()
    }

    fn model(id: &str, family: Option<&str>, released: Option<&str>) -> AiCatalogModel {
        AiCatalogModel {
            id: id.to_owned(),
            name: id.to_owned(),
            context_window: None,
            tool_call: true,
            family: family.map(str::to_owned),
            release_date: released.map(str::to_owned),
        }
    }

    #[test]
    fn each_provider_lists_its_own_model_first() {
        let proxy = Some("https://claude.example.com/v1/");
        let listed = models(
            &[
                provider("claude", "anthropic", "claude-sonnet-5-5", proxy),
                provider(
                    "local",
                    "ollama",
                    "llama3",
                    Some("http://localhost:11434/v1/"),
                ),
            ],
            today(),
        );
        let ids: Vec<(&str, &str)> = listed
            .iter()
            .map(|model| (model.provider.as_str(), model.id.as_str()))
            .collect();
        assert_eq!(
            ids,
            [
                ("claude", "claude-sonnet-5-5"),
                ("claude", "claude-fable-5-2"),
                ("claude", "claude-opus-5-5"),
                ("claude", "claude-haiku-5-5"),
                ("local", "llama3"),
            ]
        );
        assert!(listed[4].efforts.is_empty());
        assert_eq!(listed[0].default_effort, Some(AiEffort::High));
    }

    /// The newest release of each family within six months shows, a tie
    /// going to the first listed, and so does a model without a date.
    #[test]
    fn the_newest_recent_model_of_each_family_shows_at_first() {
        let models = [
            model("a-1", Some("a"), Some("2026-09-01")),
            model("a-2", Some("a"), Some("2026-11-01")),
            model("a-2-twin", Some("a"), Some("2026-11-01")),
            model("b-old", Some("b"), Some("2025-01-01")),
            model("c-month", Some("c"), Some("2026-10")),
            model("loose-1", None, Some("2026-08-01")),
            model("loose-2", None, Some("2026-10-01")),
            model("undated", Some("d"), None),
            model("bad-date", Some("e"), Some("soon")),
            // Six average months before the clock, less a day, still
            // counts, and a day more doesn't.
            model("edge-in", Some("f"), Some("2026-06-04")),
            model("edge-out", Some("g"), Some("2026-06-02")),
        ];
        let shown: Vec<&str> = models
            .iter()
            .zip(shown_at_first(&models, today()))
            .filter(|(_, shown)| *shown)
            .map(|(model, _)| model.id.as_str())
            .collect();
        assert_eq!(
            shown,
            [
                "a-2", "c-month", "loose-2", "undated", "bad-date", "edge-in"
            ]
        );
    }

    /// Neuralwatt shows only its newest family members of the last six
    /// months at first, plus its own model. One you show or hide stays
    /// that way, and its own model always shows.
    #[test]
    fn a_catalog_provider_shows_its_newest_models_until_you_choose() {
        let entry = catalog("neuralwatt");
        let mut neuralwatt = provider(
            "neuralwatt",
            "openai",
            "kimi-k3.1-pro",
            entry.endpoint.as_deref(),
        );
        let listed_all = super::offered(&neuralwatt, today());
        assert_eq!(listed_all.len(), entry.models.len());
        assert_eq!(
            (listed_all[0].id.as_str(), listed_all[0].name.as_str()),
            ("kimi-k3.1-pro", "Kimi K3.1 Pro")
        );
        let shown: Vec<&str> = listed_all
            .iter()
            .filter(|model| model.shown)
            .map(|model| model.id.as_str())
            .collect();
        assert!(shown.len() < entry.models.len(), "{shown:?}");
        // Each family shows one model, besides the provider's own.
        let rule = shown_at_first(&entry.models, today());
        for (model, at_first) in entry.models.iter().zip(&rule) {
            if *at_first && model.release_date.is_some() {
                assert!(
                    !entry.models.iter().zip(&rule).any(|(other, other_first)| {
                        *other_first
                            && other.id != model.id
                            && other.family == model.family
                            && other.release_date.is_some()
                    }),
                    "{}",
                    model.id
                );
            }
        }
        let listed = models(std::slice::from_ref(&neuralwatt), today());
        assert_eq!(
            listed
                .iter()
                .map(|model| model.id.as_str())
                .collect::<Vec<_>>(),
            shown
        );

        let hidden_at_first = listed_all
            .iter()
            .find(|model| !model.shown)
            .unwrap()
            .id
            .clone();
        let shown_at_first = shown[1].to_owned();
        neuralwatt.shown_models = vec![hidden_at_first.clone()];
        neuralwatt.hidden_models = vec![shown_at_first.clone(), "kimi-k3.1-pro".into()];
        let listed: Vec<String> = models(&[neuralwatt], today())
            .into_iter()
            .map(|model| model.id)
            .collect();
        assert!(listed.contains(&hidden_at_first));
        assert!(!listed.contains(&shown_at_first));
        assert_eq!(listed[0], "kimi-k3.1-pro");
    }

    /// The catalog's Anthropic entry offers its own models, and a default
    /// models.dev doesn't name reads as Noura names it.
    #[test]
    fn the_anthropic_entry_names_models_the_catalog_leaves_unnamed() {
        let listed = super::offered(
            &provider("a", "anthropic", "claude-sonnet-4-5", None),
            today(),
        );
        assert_eq!(listed[0].name, "Claude Sonnet 4.5");
        assert!(listed[0].shown);
        assert!(listed.iter().any(|model| model.id == "claude-opus-5-5"));
    }
}
