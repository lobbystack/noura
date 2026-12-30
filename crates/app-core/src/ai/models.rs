//! The models an Orb can ask, and how hard each reasons: the efforts a
//! model takes, the one it uses when none is chosen, and what a request
//! sends the provider for an effort. Also how many tokens each model
//! reads at most, its context window, which decides when a run's chat
//! needs a summary.
//!
//! The [`ModelList`] says which levels a model takes, its window, whether it
//! takes images and how much it writes, so a model that came out after this
//! Noura works in full. What it doesn't say, such as the level a model
//! reasons at by default, or what an unlisted model takes, comes from the
//! tables here, which follow each provider's documentation as of December
//! 2026. Anthropic: Claude 4.6 and later take `output_config.effort` with
//! adaptive thinking, Claude 5 and Fable think by default and some reject
//! `thinking: disabled`, older Claude 4 models take a thinking budget.
//! OpenAI: GPT-5.1 and later take `none` to `high`, GPT-5 `minimal` to
//! `high`, and the o-series `low` to `high`. Gemini 2.5 takes a thinking
//! budget and Gemini 3 and later a thinking level, and Grok 3 Mini takes
//! `low` or `high`. The provider client writes each provider's own
//! parameter from the [`AiReasoning`] a request carries.

use std::{
    cmp::Reverse,
    collections::{BTreeSet, HashMap},
};

use jiff::{Timestamp, civil::Date};
use local_core::{AiModelFacts, AiProviderConfig, AiReasoning};
use plugin_host::{AiEffort, AiEffortLevel, AiModel, AiModelLevels};
use workspace_format::orb::Effort;

use super::{
    catalog::{AiCatalogEffort, AiCatalogModel},
    model_list::ModelList,
};

/// The context window Noura counts on for a model it doesn't know and
/// whose provider reports none, in tokens.
pub(crate) const FALLBACK_WINDOW: u32 = 8_192;

/// The context window of each model Noura suggests by name, by provider
/// kind, in tokens, as each provider's model pages said on 2026-12-12, for
/// when the list has none. OpenAI's other kinds read OpenAI's entries.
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
/// `endpoint`: the one you `set` for the provider, then the `list`'s, then
/// the one Noura knows by name, then the one the provider `reported`, then
/// [`FALLBACK_WINDOW`].
pub(crate) fn context_window(
    list: &ModelList,
    kind: &str,
    endpoint: Option<&str>,
    model: &str,
    set: Option<u32>,
    reported: Option<u32>,
) -> u32 {
    let listed = || list.find(kind, endpoint, model)?.context_window;
    set.filter(|window| *window > 0)
        .or_else(|| listed().filter(|window| *window > 0))
        .or_else(|| known_window(kind, model))
        .or(reported.filter(|window| *window > 0))
        .unwrap_or(FALLBACK_WINDOW)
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

const OFF_TO_HIGH: &[Effort] = &[Effort::Off, Effort::Low, Effort::Medium, Effort::High];
const LOW_TO_HIGH: &[Effort] = &[Effort::Low, Effort::Medium, Effort::High];
const LOW_OR_HIGH: &[Effort] = &[Effort::Low, Effort::High];

/// The efforts a model takes, from least to most, and the one it reasons
/// with when none is chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Efforts {
    pub(crate) efforts: Vec<Effort>,
    pub(crate) default: Option<Effort>,
    /// How Off reaches the provider: no reasoning, or the least it allows.
    off: AiReasoning,
    /// The model reasons only when a request asks it to. A request that
    /// answers its tool calls then asks for no reasoning: Noura keeps an
    /// answer's reasoning blocks only in memory, so a run resumed after a
    /// quit would send its tool results without them.
    asked: bool,
    /// The model takes each level by its name, not as a budget of tokens.
    named: bool,
}

fn efforts(efforts: &[Effort], default: Option<Effort>) -> Efforts {
    Efforts {
        efforts: efforts.to_vec(),
        default,
        off: AiReasoning::Zero,
        asked: false,
        named: false,
    }
}

impl Efforts {
    /// The effort a request asks for when you chose `chosen`: that one, or
    /// the nearest lower one the model has, or its lowest.
    fn nearest(&self, chosen: Effort) -> Option<Effort> {
        let lower = self.efforts.iter().rev().find(|effort| **effort <= chosen);
        lower.or(self.efforts.first()).copied()
    }
}

/// A model a provider offers, with whether the plugins' pickers show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offered {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) context_window: Option<u32>,
    pub(crate) shown: bool,
}

/// The models `provider` offers at `now`: its own model first, then the
/// others the `list` has for the catalog entry it matches by kind and
/// address, by name. A provider that matches none, such as an Ollama server,
/// offers its own model, and an Anthropic one at another address also
/// Anthropic's current models.
///
/// The pickers show the provider's own model, and any other you chose to
/// show and didn't hide. [`shown_at_first`] decides for the models you
/// didn't choose for.
pub(crate) fn offered(
    list: &ModelList,
    provider: &AiProviderConfig,
    now: Timestamp,
) -> Vec<Offered> {
    offered_with_discovered(list, provider, &[], now)
}

/// As [`offered`], also including models discovered dynamically from a local
/// server such as LM Studio.
pub(crate) fn offered_with_discovered(
    list: &ModelList,
    provider: &AiProviderConfig,
    discovered: &[String],
    now: Timestamp,
) -> Vec<Offered> {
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
    let matching = list.entry(kind, provider.endpoint.as_deref());
    let Some(entry) = matching.or_else(|| {
        (kind == "anthropic")
            .then(|| list.entry(kind, None))
            .flatten()
    }) else {
        let mut offered = vec![named(&provider.model, None, None, true)];
        for id in discovered {
            if !offered.iter().any(|existing| existing.id == *id) {
                offered.push(named(id, None, None, true));
            }
        }
        return offered;
    };
    let at_first = shown_at_first(list, entry.models, now);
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
            // An address Noura doesn't know may lack Anthropic's older ones.
            .filter(|(model, at_first)| {
                model.id != provider.model && (matching.is_some() || *at_first)
            })
            .map(|(model, at_first)| {
                named(&model.id, Some(&model.name), model.context_window, at_first)
            }),
    );
    offered
}

/// A provider with this many models or fewer shows each that calls tools:
/// there's nothing to search through.
const FEW: usize = 10;

/// The most models a provider shows at first. The list still reads in a few
/// seconds, and what every large provider has from the known makers fits.
const MOST: usize = 28;

/// The fewest it shows, if it has as many. A maker's own list is short, and
/// the best known of its older models belong there.
const LEAST: usize = 8;

/// How many days before a provider's newest model one may have come out and
/// still be current: half a year.
const CURRENT_DAYS: i32 = 183;

/// How many days weigh as much as a model's age when models compete for a
/// place. More favors what many providers have, and less what is new.
const HEAD_START: u64 = 60;

/// Whether each of a provider's catalog `models` shows until you choose,
/// at `now`. One made for images, audio or video waits in Settings, and so
/// does one that [`researches`], unless the provider has no others. A small
/// provider shows every other model that calls tools, which chats and Orbs
/// need. For the rest, a model is hidden when:
///
/// - it can't call tools, unless none of the provider's can;
/// - a newer version of it is there. Models are versions of one another when
///   their names differ only in numbers and their families are the same;
/// - it's a variant of a model more providers have, such as one for a single
///   trade: same family, and one name is the other's with words added;
/// - it came out more than half a year before the provider's newest. Age
///   counts from there, so the list doesn't shrink as the catalog ages. If
///   that leaves fewer than [`LEAST`], older ones fill the list, but never
///   one that waits in Settings;
/// - [`MOST`] others come first. The catalog doesn't say what people use, so
///   how many of its providers offer some version of a model stands in for
///   it, divided by its age, as a new model had less time to spread.
pub(crate) fn shown_at_first(
    list: &ModelList,
    models: &[AiCatalogModel],
    now: Timestamp,
) -> Vec<bool> {
    let offered_by = list.offers();
    let chats = |model: &AiCatalogModel| !model.media && !researches(model);
    let none_chat = !models.iter().any(chats);
    let fits = |model: &AiCatalogModel| none_chat || chats(model);
    let any_tools = models.iter().any(|model| fits(model) && model.tool_call);
    let usable = |model: &AiCatalogModel| fits(model) && (model.tool_call || !any_tools);
    if models.len() <= FEW {
        return models.iter().map(usable).collect();
    }
    let today = now.to_zoned(jiff::tz::TimeZone::UTC).date();

    // The newest version in each line.
    let mut lines: HashMap<Line, (usize, Option<Date>)> = HashMap::new();
    for (index, model) in models.iter().enumerate() {
        if !usable(model) {
            continue;
        }
        let released = released(model, today);
        // One that only says it's the latest gives way to the version.
        let rank = |model: &AiCatalogModel, released: Option<Date>| {
            let numbered = model.name.contains(|letter: char| letter.is_ascii_digit());
            let short = Reverse((model.id.len(), model.id.clone()));
            (numbered, released, short)
        };
        let newest = lines.entry(line(model)).or_insert((index, released));
        if rank(model, released) > rank(&models[newest.0], newest.1) {
            *newest = (index, released);
        }
    }

    let mut ranked: Vec<Ranked> = Vec::new();
    let newest = lines.values().filter_map(|(_, released)| *released).max();
    for (line, (index, released)) in &lines {
        let offers = offered_by.get(line).copied().unwrap_or(1);
        let variant = lines.keys().any(|other| {
            other.varies(line) && offered_by.get(other).copied().unwrap_or(1) > offers
        });
        if variant {
            continue;
        }
        let age = newest.zip(*released).map(|(newest, released)| {
            let days = newest
                .since(released)
                .map_or(i32::MAX, |span| span.get_days());
            days.max(0)
        });
        ranked.push(Ranked {
            index: *index,
            // With no dates at all, nothing says that one is old.
            current: newest.is_none() || age.is_some_and(|days| days <= CURRENT_DAYS),
            offers: offers as u64,
            age: age.map_or(UNKNOWN_AGE, |days| days as u64) + HEAD_START,
        });
    }
    ranked.sort_by(|one, other| {
        (other.current.cmp(&one.current))
            .then_with(|| (other.offers * one.age).cmp(&(one.offers * other.age)))
            .then_with(|| one.age.cmp(&other.age))
            .then_with(|| models[one.index].id.cmp(&models[other.index].id))
    });
    let current = ranked.iter().filter(|model| model.current).count();
    let mut shown = vec![false; models.len()];
    for model in ranked.iter().take(current.clamp(LEAST, MOST)) {
        shown[model.index] = true;
    }
    shown
}

/// Whether `model` is made for deep research: it works on a report for
/// minutes instead of answering a chat. Google's takes no chat request at
/// all. The catalog has no field that says so, and gives some of these the
/// family of a chat model, so the words `deep research` in the ID, the name
/// or the family decide. `research` alone says nothing: makers and previews
/// of chat models have it in their names.
fn researches(model: &AiCatalogModel) -> bool {
    let family = model.family.as_deref().unwrap_or_default();
    [model.id.as_str(), &model.name, family].iter().any(|text| {
        let text = text.to_lowercase();
        let words: Vec<&str> = text
            .split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        words.windows(2).any(|pair| pair == ["deep", "research"])
    })
}

/// How old a model counts as, in days, when only others have a date.
const UNKNOWN_AGE: u64 = 10_000;

/// A model that may show, and what its place depends on.
struct Ranked {
    index: usize,
    current: bool,
    /// How many of the catalog's providers offer some version of it.
    offers: u64,
    /// Days, with [`HEAD_START`].
    age: u64,
}

/// The versions of one model: its family, and the words of its name without
/// its version, its size or what's in parentheses. `Claude Opus 5.5` and
/// `Anthropic: Claude Opus 5 (new)` share one.
#[derive(PartialEq, Eq, Hash)]
pub(super) struct Line {
    family: Option<String>,
    words: BTreeSet<String>,
}

impl Line {
    /// Whether this one and `other` are variants of one model.
    fn varies(&self, other: &Self) -> bool {
        self.family.is_some()
            && self.family == other.family
            && self.words != other.words
            && (self.words.is_subset(&other.words) || other.words.is_subset(&self.words))
    }
}

pub(super) fn line(model: &AiCatalogModel) -> Line {
    // Some names start with the maker, as `OpenAI: ` or `openai/`.
    let name = model.name.rsplit('/').next().unwrap_or(&model.name);
    let name = name.rsplit(": ").next().unwrap_or(name);
    let mut depth = 0;
    let bare: String = name
        .chars()
        .filter_map(|letter| match letter {
            '(' => {
                depth += 1;
                Some(' ')
            }
            ')' => {
                depth = (depth - 1).max(0);
                None
            }
            letter => (depth == 0).then_some(letter),
        })
        .collect();
    let bare = bare.split(':').next().unwrap_or_default().to_lowercase();
    let mut words: BTreeSet<String> = bare
        .split(|letter: char| !(letter.is_alphanumeric() || letter == '.'))
        // `k3.1` and `m4` are versions of `k` and `m`.
        .filter_map(|word| word.split(|letter: char| letter.is_ascii_digit()).next())
        .filter(|word| !matches!(*word, "" | "v" | "." | "latest" | "preview"))
        .map(str::to_owned)
        .collect();
    if words.is_empty() {
        // A name of only numbers is its own.
        words.insert(model.name.to_lowercase());
    }
    Line {
        family: model.family.clone(),
        words,
    }
}

/// The day `model` came out, or the first of the month it did. A day after
/// `today` counts as today: the provider lists the model already.
fn released(model: &AiCatalogModel, today: Date) -> Option<Date> {
    let date = model.release_date.as_deref()?;
    let day: Option<Date> = match date.len() {
        7 => format!("{date}-01").parse().ok(),
        _ => date.parse().ok(),
    };
    day.map(|day| day.min(today))
}

/// A model a chat or an Orb uses: its provider's ID, or none for the first
/// provider, and its own.
pub(crate) type Used = (Option<String>, String);

/// The models of `providers` the pickers show at `now`, provider by
/// provider, each one's own model first. One that a chat or an Orb uses, in
/// `used`, is there even while its provider hides it or the `list` doesn't
/// have it anymore, so a picker can name it and set its effort.
#[cfg(test)]
pub(crate) fn models(
    list: &ModelList,
    providers: &[AiProviderConfig],
    used: &[Used],
    now: Timestamp,
) -> Vec<Listed> {
    models_with_discovered(list, providers, &HashMap::new(), used, now)
}

/// As [`models`], also including models discovered dynamically from local
/// servers (such as LM Studio), keyed by provider ID.
pub(crate) fn models_with_discovered(
    list: &ModelList,
    providers: &[AiProviderConfig],
    discovered: &HashMap<String, Vec<String>>,
    used: &[Used],
    now: Timestamp,
) -> Vec<Listed> {
    let mut models: Vec<Listed> = Vec::new();
    for provider in providers {
        let used: Vec<&str> = used
            .iter()
            .filter(|(chosen, _)| {
                let chosen = chosen
                    .as_deref()
                    .and_then(|chosen| providers.iter().find(|provider| provider.id == chosen))
                    .or(providers.first());
                chosen.is_some_and(|chosen| chosen.id == provider.id)
            })
            .map(|(_, model)| model.as_str())
            .collect();
        let extra = discovered
            .get(&provider.id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut offered = offered_with_discovered(list, provider, extra, now);
        offered.retain(|model| model.shown || used.contains(&model.id.as_str()));
        for id in used {
            if !offered.iter().any(|model| model.id == id) {
                offered.push(Offered {
                    id: id.to_owned(),
                    name: name(&provider.kind, id),
                    context_window: None,
                    shown: true,
                });
            }
        }
        models.extend(offered.into_iter().map(|model| Listed {
            provider: provider.id.clone(),
            efforts: efforts_of(
                list,
                &provider.kind,
                provider.endpoint.as_deref(),
                &model.id,
            ),
            id: model.id,
            name: model.name,
        }));
    }
    models
}

/// A model the plugins' pickers list, with the efforts it takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    pub(crate) provider: String,
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) efforts: Option<Efforts>,
}

impl Listed {
    /// The model as `models` gives it, with the efforts up to High.
    pub(crate) fn model(self) -> AiModel {
        let known = self.efforts.as_ref();
        AiModel {
            provider: self.provider,
            id: self.id,
            name: self.name,
            efforts: known
                .map(|known| {
                    let old = known
                        .efforts
                        .iter()
                        .filter(|effort| **effort <= Effort::High);
                    old.map(|effort| public_effort(*effort)).collect()
                })
                .unwrap_or_default(),
            default_effort: known.and_then(|known| known.default).map(public_effort),
        }
    }

    /// All its levels, or none when Noura can't set how hard it reasons.
    pub(crate) fn levels(self) -> Option<AiModelLevels> {
        let known = self.efforts?;
        Some(AiModelLevels {
            provider: self.provider,
            model: self.id,
            levels: known.efforts.iter().copied().map(public_level).collect(),
            default_level: known.default.map(public_level),
        })
    }
}

/// An effort as `effort` in the `ai` interface names it. Its first version
/// ends at High, so a higher one reads as High.
pub(super) fn public_effort(effort: Effort) -> AiEffort {
    match effort {
        Effort::Off => AiEffort::Off,
        Effort::Low => AiEffort::Low,
        Effort::Medium => AiEffort::Medium,
        Effort::High | Effort::XHigh | Effort::Max => AiEffort::High,
    }
}

/// An effort as `effort-level` in the `ai` interface names it.
pub(super) fn public_level(effort: Effort) -> AiEffortLevel {
    match effort {
        Effort::Off => AiEffortLevel::Off,
        Effort::Low => AiEffortLevel::Low,
        Effort::Medium => AiEffortLevel::Medium,
        Effort::High => AiEffortLevel::High,
        Effort::XHigh => AiEffortLevel::ExtraHigh,
        Effort::Max => AiEffortLevel::Max,
    }
}

/// A level of the `ai` interface as an Orb's file names it.
pub(super) fn file_level(level: AiEffortLevel) -> Effort {
    match level {
        AiEffortLevel::Off => Effort::Off,
        AiEffortLevel::Low => Effort::Low,
        AiEffortLevel::Medium => Effort::Medium,
        AiEffortLevel::High => Effort::High,
        AiEffortLevel::ExtraHigh => Effort::XHigh,
        AiEffortLevel::Max => Effort::Max,
    }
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

/// What a request to `provider`'s model says of its reasoning when you chose
/// `effort`, and what the `list` says of the model. The reasoning is none
/// when you chose no effort or the model takes no such setting.
/// `answers_tools` says the request answers the model's tool calls.
pub(crate) fn asks(
    list: &ModelList,
    provider: &AiProviderConfig,
    effort: Option<Effort>,
    answers_tools: bool,
) -> (Option<AiReasoning>, AiModelFacts) {
    let (kind, endpoint) = (provider.kind.as_str(), provider.endpoint.as_deref());
    let known = efforts_of(list, kind, endpoint, &provider.model);
    // An answer takes no more than half the window, so the chat fits.
    let window = context_window(
        list,
        kind,
        endpoint,
        &provider.model,
        provider.context_window,
        None,
    );
    let max_output = list
        .find(kind, endpoint, &provider.model)
        .and_then(|model| model.max_output)
        .map(|most| most.min(MOST_OUTPUT))
        .filter(|most| *most <= window / 2);
    let facts = AiModelFacts {
        named_levels: known.as_ref().is_some_and(|known| known.named),
        max_output,
    };
    let reasoning = effort.zip(known).and_then(|(effort, known)| {
        if known.asked && answers_tools {
            return None;
        }
        Some(match known.nearest(effort)? {
            Effort::Off => known.off,
            Effort::Low => AiReasoning::Low,
            Effort::Medium => AiReasoning::Medium,
            Effort::High => AiReasoning::High,
            Effort::XHigh => AiReasoning::XHigh,
            Effort::Max => AiReasoning::Max,
        })
    });
    (reasoning, facts)
}

/// The most tokens Noura lets a model write in one answer, its thinking
/// included: what Anthropic's models write at most without a beta.
const MOST_OUTPUT: u32 = 128_000;

/// Whether the model `model` of a provider of `kind` at `endpoint` takes
/// images in a request; one that doesn't gets a note in place of an image.
/// The `list` says, then what Noura knows by name. Noura's client for Cohere
/// leaves images out of a request, so its models never do.
pub(crate) fn takes_images(
    list: &ModelList,
    kind: &str,
    endpoint: Option<&str>,
    model: &str,
) -> bool {
    if kind == "cohere" {
        return false;
    }
    if let Some(known) = list.find(kind, endpoint, model) {
        return known.images;
    }
    let maker = match kind {
        "chatgpt" | "openai_resp" => "openai",
        kind => kind,
    };
    known_to_take_images(maker, model.rsplit('/').next().unwrap_or(model))
}

/// Whether the name `model` is one of a maker's models that take images:
/// every Claude and Gemini model, OpenAI's GPT-4o, GPT-4.1, GPT-5 and
/// o-series models but o1-mini and o3-mini, and Grok 4.
fn known_to_take_images(kind: &str, model: &str) -> bool {
    match kind {
        "anthropic" => model.starts_with("claude-"),
        "gemini" => model.starts_with("gemini-"),
        "openai" => {
            ["gpt-4o", "gpt-4.1", "gpt-5", "o1", "o3", "o4"]
                .iter()
                .any(|prefix| model.starts_with(prefix))
                && !["o1-mini", "o3-mini"]
                    .iter()
                    .any(|prefix| model.starts_with(prefix))
        }
        "xai" => model.starts_with("grok-4"),
        _ => false,
    }
}

/// The efforts the model `model` of a provider of `kind` at `endpoint`
/// takes, or none when Noura can't set how hard it reasons: the levels the
/// `list` gives it, or what Noura knows by name.
pub(crate) fn efforts_of(
    list: &ModelList,
    kind: &str,
    endpoint: Option<&str>,
    model: &str,
) -> Option<Efforts> {
    // The client for Cohere sends no effort.
    if kind == "cohere" {
        return None;
    }
    let known = by_name(kind, model);
    let Some(listed) = list
        .find(kind, endpoint, model)
        .filter(|listed| !listed.efforts.is_empty())
    else {
        return known;
    };
    let has = |level| listed.efforts.contains(&level);
    let off = if has(AiCatalogEffort::None) || (kind == "anthropic" && listed.turns_off) {
        Some(AiReasoning::Zero)
    } else {
        // The least a model that always reasons does.
        has(AiCatalogEffort::Minimal).then_some(AiReasoning::Minimal)
    };
    let mut levels: Vec<Effort> = off.iter().map(|_| Effort::Off).collect();
    levels.extend(listed.efforts.iter().filter_map(|level| match level {
        AiCatalogEffort::None | AiCatalogEffort::Minimal => None,
        AiCatalogEffort::Low => Some(Effort::Low),
        AiCatalogEffort::Medium => Some(Effort::Medium),
        AiCatalogEffort::High => Some(Effort::High),
        AiCatalogEffort::XHigh => Some(Effort::XHigh),
        AiCatalogEffort::Max => Some(Effort::Max),
    }));
    Some(Efforts {
        default: default_effort(kind, model)
            .or(known.as_ref().and_then(|known| known.default))
            .filter(|default| levels.contains(default)),
        off: off.unwrap_or(AiReasoning::Zero),
        asked: known.is_some_and(|known| known.asked),
        // Claude Opus 4.5 takes a level only beside a budget. Only models
        // with adaptive thinking go past High.
        named: !listed.budget || has(AiCatalogEffort::XHigh) || has(AiCatalogEffort::Max),
        efforts: levels,
    })
}

/// The effort OpenAI's and Google's models reason with when a request names
/// none, as their documentation says, where the tables below don't.
fn default_effort(kind: &str, model: &str) -> Option<Effort> {
    match kind {
        "openai" | "openai_resp" | "chatgpt" => {
            let version = model.strip_prefix("gpt-")?.split('-').next()?;
            let (major, minor) = version.split_once('.').unwrap_or((version, "0"));
            let version: (u32, u32) = (major.parse().ok()?, minor.parse().ok()?);
            let answers_first = ((5, 1)..(5, 5)).contains(&version);
            Some(
                if answers_first && !model.contains("-pro") && !model.contains("codex") {
                    Effort::Off
                } else {
                    Effort::Medium
                },
            )
        }
        "gemini" => {
            let has = |part: &str| model.contains(part);
            if has("flash-lite") {
                Some(Effort::Off)
            } else if has("gemini-3-flash") {
                Some(Effort::High)
            } else if has("flash") || has("carbon") {
                Some(Effort::Medium)
            } else {
                ["pro", "neon", "helium", "hydrogen"]
                    .iter()
                    .any(|name| has(name))
                    .then_some(Effort::High)
            }
        }
        _ => None,
    }
}

/// The efforts Noura knows a model takes by its name, for one the list
/// doesn't have or gives no levels.
fn by_name(kind: &str, model: &str) -> Option<Efforts> {
    match kind {
        "anthropic" => anthropic(model),
        "openai" | "openai_resp" | "chatgpt" => openai(model),
        "gemini" => gemini(model),
        "xai" if model.starts_with("grok-3-mini") => Some(efforts(LOW_OR_HIGH, Some(Effort::Low))),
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

/// Claude 5 and Fable reason by default and take an effort; Opus and Sonnet
/// from 5.5 on refuse `thinking: disabled`, so they offer no Off. Claude
/// 4.6 to 4.8 reason only when asked, with an effort and adaptive
/// thinking; Opus 4.5 takes an effort without thinking; older Claude 4
/// and Claude 3.7 Sonnet take a thinking budget.
fn anthropic(model: &str) -> Option<Efforts> {
    let claude = Claude::parse(model)?;
    let asked = |efforts: Efforts| Efforts {
        asked: true,
        ..efforts
    };
    let high = Some(Effort::High);
    let medium = Some(Effort::Medium);
    let off = Some(Effort::Off);
    Some(match (claude.family, claude.version) {
        (Family::Fable | Family::Mythos, _) => efforts(LOW_TO_HIGH, high),
        (Family::Opus, version) if version >= (5, 5) => efforts(LOW_TO_HIGH, medium),
        (Family::Opus, (5, _)) => efforts(LOW_TO_HIGH, high),
        (Family::Sonnet, version) if version >= (5, 6) => efforts(LOW_TO_HIGH, medium),
        (Family::Sonnet, (5, 5)) => efforts(LOW_TO_HIGH, high),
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

/// GPT-5.1 and later take `none`; GPT-5 turns down to `minimal` at least.
/// The o-series take `low` to `high`.
fn openai(model: &str) -> Option<Efforts> {
    if model.contains("-chat") {
        return None;
    }
    let default = default_effort("openai", model);
    if let Some(rest) = model.strip_prefix("gpt-5") {
        let versioned = rest.starts_with('.');
        return Some(if versioned && model.contains("codex") {
            efforts(LOW_TO_HIGH, default)
        } else if versioned {
            efforts(OFF_TO_HIGH, default)
        } else {
            Efforts {
                off: AiReasoning::Minimal,
                ..efforts(OFF_TO_HIGH, default)
            }
        });
    }
    if model.starts_with("gpt-6") {
        return Some(efforts(OFF_TO_HIGH, default));
    }
    let reasoning = ["o1", "o3", "o3-mini", "o3-pro", "o4-mini"]
        .iter()
        .any(|name| model == *name || model.strip_prefix(name).is_some_and(dated));
    reasoning.then(|| efforts(LOW_TO_HIGH, Some(Effort::Medium)))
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
        return Some(efforts(LOW_OR_HIGH, Some(Effort::High)));
    }
    version
        .starts_with("2.5")
        .then(|| efforts(LOW_TO_HIGH, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::HashSet;

    fn list() -> std::sync::Arc<ModelList> {
        ModelList::bundled()
    }

    /// The efforts Noura knows by name, when the list doesn't say.
    fn unlisted(kind: &str, model: &str) -> (Vec<Effort>, Option<Effort>) {
        by_name(kind, model).map_or((Vec::new(), None), |known| (known.efforts, known.default))
    }

    #[test]
    fn claude_models_take_the_efforts_their_generation_allows() {
        use Effort::{High, Low, Medium, Off};
        let claude = |model| unlisted("anthropic", model);
        assert_eq!(
            claude("claude-opus-5-5"),
            (vec![Low, Medium, High], Some(Medium))
        );
        assert_eq!(
            claude("claude-sonnet-5-5"),
            (vec![Low, Medium, High], Some(High))
        );
        assert_eq!(
            claude("claude-sonnet-5-6"),
            (vec![Low, Medium, High], Some(Medium))
        );
        assert_eq!(
            claude("claude-haiku-5-5"),
            (vec![Off, Low, Medium, High], Some(Medium))
        );
        assert_eq!(
            claude("claude-fable-5-2"),
            (vec![Low, Medium, High], Some(High))
        );
        assert_eq!(
            claude("claude-opus-4-8"),
            (vec![Off, Low, Medium, High], Some(Off))
        );
        assert_eq!(
            claude("claude-sonnet-4-5-20250929"),
            (vec![Off, Low, Medium, High], Some(Off))
        );
        assert_eq!(
            claude("claude-3-7-sonnet-20250219"),
            (vec![Off, Low, Medium, High], Some(Off))
        );
        assert_eq!(claude("claude-3-5-haiku-20241022").0, []);
        assert_eq!(claude("my-proxy-model").0, []);
    }

    #[test]
    fn openai_reasoning_models_take_reasoning_effort() {
        use Effort::{High, Low, Medium, Off};
        let openai = |model| unlisted("openai", model);
        assert_eq!(openai("gpt-5.1"), (vec![Off, Low, Medium, High], Some(Off)));
        assert_eq!(
            openai("gpt-5.5"),
            (vec![Off, Low, Medium, High], Some(Medium))
        );
        assert_eq!(
            openai("gpt-5-mini"),
            (vec![Off, Low, Medium, High], Some(Medium))
        );
        assert_eq!(openai("o4-mini"), (vec![Low, Medium, High], Some(Medium)));
        assert_eq!(
            openai("o3-2025-04-16"),
            (vec![Low, Medium, High], Some(Medium))
        );
        assert_eq!(openai("gpt-4.1-mini").0, []);
        assert_eq!(openai("gpt-5.1-chat-latest").0, []);
        assert_eq!(openai("o1-mini").0, []);
    }

    /// What the bundled list gives today's models, with the defaults the
    /// providers document.
    #[test]
    fn listed_models_take_every_level_they_have() {
        use Effort::{High, Low, Max, Medium, Off, XHigh};
        let listed = |kind: &str, model: &str| {
            let known = efforts_of(&list(), kind, None, model).expect(model);
            (known.efforts, known.default)
        };
        let five = vec![Low, Medium, High, XHigh, Max];
        for model in ["claude-opus-5-6", "claude-sonnet-5-6", "claude-opus-5-5"] {
            assert_eq!(
                listed("anthropic", model),
                (five.clone(), Some(Medium)),
                "{model}"
            );
        }
        assert_eq!(
            listed("anthropic", "claude-sonnet-5-5"),
            (five.clone(), Some(High))
        );
        assert_eq!(
            listed("anthropic", "claude-haiku-5-5"),
            (vec![Off, Low, Medium, High, XHigh, Max], Some(Medium))
        );
        assert_eq!(
            listed("anthropic", "claude-opus-4-6"),
            (vec![Off, Low, Medium, High, Max], Some(Off))
        );
        for kind in ["openai", "openai_resp", "chatgpt"] {
            assert_eq!(
                listed(kind, "gpt-6-luna"),
                (vec![Off, Low, Medium, High, XHigh, Max], Some(Medium)),
                "{kind}"
            );
        }
        assert_eq!(listed("openai", "gpt-6.3-astra"), (five, Some(Medium)));
        assert_eq!(
            listed("gemini", "gemini-4-hydrogen"),
            (vec![Low, Medium, High, XHigh], Some(High))
        );
        assert_eq!(listed("deepseek", "deepseek-flash").0, [Low, High, Max]);
        // The client for Cohere sends no effort.
        let cohere = catalog("cohere");
        for model in &cohere.models {
            assert_eq!(efforts_of(&list(), "cohere", None, &model.id), None);
        }
    }

    /// A request to `model` of a provider of `kind`, which you set to
    /// `effort`.
    fn asked(kind: &str, model: &str, effort: Effort, answers_tools: bool) -> Option<AiReasoning> {
        asks(
            &list(),
            &provider("a", kind, model, None),
            Some(effort),
            answers_tools,
        )
        .0
    }

    #[test]
    fn each_level_reaches_the_provider_or_the_nearest_lower_one_does() {
        for (kind, model, effort, sent) in [
            (
                "anthropic",
                "claude-sonnet-5-6",
                Effort::Max,
                AiReasoning::Max,
            ),
            (
                "anthropic",
                "claude-sonnet-5-6",
                Effort::XHigh,
                AiReasoning::XHigh,
            ),
            // Opus 4.6 has Max and no Extra high.
            (
                "anthropic",
                "claude-opus-4-6",
                Effort::XHigh,
                AiReasoning::High,
            ),
            (
                "gemini",
                "gemini-4-hydrogen",
                Effort::Max,
                AiReasoning::XHigh,
            ),
            (
                "deepseek",
                "deepseek-flash",
                Effort::Medium,
                AiReasoning::Low,
            ),
            ("openai", "gpt-6-luna", Effort::Off, AiReasoning::Zero),
            ("openai", "gpt-5", Effort::Off, AiReasoning::Minimal),
            ("openai", "gpt-5", Effort::Max, AiReasoning::High),
            (
                "anthropic",
                "claude-haiku-5-5",
                Effort::Off,
                AiReasoning::Zero,
            ),
            // Opus 5.5 can't turn reasoning off.
            (
                "anthropic",
                "claude-opus-5-5",
                Effort::Off,
                AiReasoning::Low,
            ),
            ("xai", "grok-3-mini", Effort::Medium, AiReasoning::Low),
        ] {
            assert_eq!(
                asked(kind, model, effort, false),
                Some(sent),
                "{model} {effort:?}"
            );
        }
        assert_eq!(asked("ollama", "llama3", Effort::High, false), None);
    }

    #[test]
    fn a_model_that_reasons_only_when_asked_answers_its_tool_calls_without() {
        assert_eq!(
            asked("anthropic", "claude-opus-4-8", Effort::High, false),
            Some(AiReasoning::High)
        );
        assert_eq!(
            asked("anthropic", "claude-opus-4-8", Effort::High, true),
            None
        );
        // Claude 5 reasons with each request anyway.
        assert_eq!(
            asked("anthropic", "claude-sonnet-5-5", Effort::Low, true),
            Some(AiReasoning::Low)
        );
    }

    #[test]
    fn gemini_takes_a_budget_before_3_and_a_level_after() {
        use Effort::{High, Low, Medium};
        assert_eq!(
            unlisted("gemini", "gemini-2.5-flash"),
            (vec![Low, Medium, High], None)
        );
        assert_eq!(
            unlisted("gemini", "gemini-3-pro"),
            (vec![Low, High], Some(High))
        );
        assert_eq!(unlisted("gemini", "gemini-2.0-flash").0, []);
    }

    /// A model has room to think and answer, and never more than half its
    /// window.
    #[test]
    fn a_request_leaves_room_for_the_answer() {
        let mut claude = provider("a", "anthropic", "claude-sonnet-5-6", None);
        let facts = |provider: &AiProviderConfig| asks(&list(), provider, None, false).1;
        assert_eq!(facts(&claude).max_output, Some(128_000));
        assert!(facts(&claude).named_levels);
        claude.context_window = Some(100_000);
        assert_eq!(facts(&claude).max_output, None);
        claude.context_window = None;
        claude.model = "claude-opus-4-5".into();
        assert!(!facts(&claude).named_levels, "it takes a budget");
        claude.model = "my-proxy-model".into();
        assert_eq!(facts(&claude), AiModelFacts::default());
    }

    #[test]
    fn every_catalog_model_has_a_window() {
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
            assert_eq!(known_window(kind, model), Some(window), "{model}");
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
            context_window(&list(), &entry.kind, endpoint, model, None, Some(4_096)),
            window
        );
        assert_eq!(
            context_window(&list(), &entry.kind, endpoint, model, Some(32_000), None),
            32_000
        );
        // The same model at another address matches no entry.
        assert_eq!(
            context_window(&list(), &entry.kind, LOCAL, model, None, Some(4_096)),
            4_096
        );
        // A model the entry doesn't list takes what the provider reports.
        assert_eq!(
            context_window(
                &list(),
                &entry.kind,
                endpoint,
                "not-listed",
                None,
                Some(4_096)
            ),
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
                        &list(),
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
            context_window(
                &list(),
                "anthropic",
                None,
                "claude-opus-5-5",
                Some(32_000),
                None
            ),
            32_000
        );
        // A model Noura doesn't know takes what its provider reports.
        assert_eq!(
            context_window(&list(), "ollama", LOCAL, "llama3", None, Some(131_072)),
            131_072
        );
        assert_eq!(
            context_window(&list(), "ollama", LOCAL, "llama3", None, None),
            FALLBACK_WINDOW
        );
        assert_eq!(
            context_window(&list(), "anthropic", None, "my-proxy-model", None, None),
            FALLBACK_WINDOW
        );
        // What the provider reports never overrides what Noura knows.
        assert_eq!(
            context_window(
                &list(),
                "anthropic",
                None,
                "claude-haiku-5-5",
                None,
                Some(4_096)
            ),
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
            key_state: None,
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

    #[test]
    fn each_provider_lists_its_own_model_first() {
        let proxy = Some("https://claude.example.com/v1/");
        let listed = models(
            &list(),
            &[
                provider("claude", "anthropic", "claude-sonnet-5-5", proxy),
                provider(
                    "local",
                    "ollama",
                    "llama3",
                    Some("http://localhost:11434/v1/"),
                ),
            ],
            &[],
            today(),
        );
        let ids: Vec<(&str, &str)> = listed
            .iter()
            .map(|model| (model.provider.as_str(), model.id.as_str()))
            .collect();
        // An address Noura doesn't know gets Anthropic's current models.
        assert_eq!(ids[0], ("claude", "claude-sonnet-5-5"));
        assert_eq!(ids.last(), Some(&("local", "llama3")));
        for family in ["fable", "opus", "sonnet", "haiku"] {
            let has = |(_, id): &&(&str, &str)| id.contains(family);
            assert_eq!(ids[1..].iter().filter(has).count(), 1, "{family}");
        }
        assert_eq!(listed.last().unwrap().efforts, None);
        let model = listed[0].clone().model();
        assert_eq!(model.default_effort, Some(AiEffort::High));
        // The first version of the interface ends at High.
        assert_eq!(
            model.efforts,
            [AiEffort::Low, AiEffort::Medium, AiEffort::High]
        );
        let levels = listed[0].clone().levels().unwrap().levels;
        assert_eq!(levels.last(), Some(&AiEffortLevel::Max));
    }

    /// A model you show or hide stays that way whatever shows at first,
    /// and the provider's own model always shows.
    #[test]
    fn a_catalog_providers_models_show_as_you_chose() {
        let entry = catalog("neuralwatt");
        let mut neuralwatt = provider(
            "neuralwatt",
            "openai",
            "kimi-k3.1-pro",
            entry.endpoint.as_deref(),
        );
        let listed_all = super::offered(&list(), &neuralwatt, today());
        assert_eq!(listed_all.len(), entry.models.len());
        assert_eq!(
            (listed_all[0].id.as_str(), listed_all[0].name.as_str()),
            ("kimi-k3.1-pro", "Kimi K3.1 Pro")
        );
        assert!(listed_all[0].shown);

        for model in &listed_all[1..] {
            neuralwatt.shown_models = vec![model.id.clone()];
            neuralwatt.hidden_models = vec!["kimi-k3.1-pro".into()];
            let listed = models(&list(), std::slice::from_ref(&neuralwatt), &[], today());
            assert!(listed.iter().any(|listed| listed.id == model.id));
            assert_eq!(listed[0].id, "kimi-k3.1-pro");

            neuralwatt.shown_models = Vec::new();
            neuralwatt.hidden_models = vec![model.id.clone()];
            let listed = models(&list(), std::slice::from_ref(&neuralwatt), &[], today());
            assert!(!listed.iter().any(|listed| listed.id == model.id));
        }
    }

    /// The catalog's Anthropic entry offers its own models, and a default
    /// models.dev doesn't name reads as Noura names it.
    #[test]
    fn the_anthropic_entry_names_models_the_catalog_leaves_unnamed() {
        let listed = super::offered(
            &list(),
            &provider("a", "anthropic", "claude-sonnet-4-5", None),
            today(),
        );
        assert_eq!(listed[0].name, "Claude Sonnet 4.5");
        assert!(listed[0].shown);
        assert!(listed.iter().any(|model| model.id == "claude-opus-5-5"));
    }

    /// A model that calls tools, named and dated, of `family`.
    fn model(name: &str, family: Option<&str>, date: Option<&str>) -> AiCatalogModel {
        AiCatalogModel {
            id: name.to_lowercase().replace(' ', "-"),
            name: name.to_owned(),
            context_window: None,
            tool_call: true,
            media: false,
            images: false,
            family: family.map(str::to_owned),
            release_date: date.map(str::to_owned),
            ..AiCatalogModel::default()
        }
    }

    /// The names of the `models` that show at first, today.
    fn first(models: &[AiCatalogModel]) -> Vec<&str> {
        let shown = shown_at_first(&list(), models, today());
        assert_eq!(
            shown,
            shown_at_first(&list(), models, today()),
            "it never varies"
        );
        assert_eq!(shown.len(), models.len());
        let shown = models.iter().zip(shown).filter(|(_, shown)| *shown);
        shown.map(|(model, _)| model.name.as_str()).collect()
    }

    /// `count` models with names of their own that all came out on `date`.
    fn others(count: u8, date: Option<&str>) -> Vec<AiCatalogModel> {
        (0..count)
            .map(|at| {
                let letters = [b'q', b'a' + at / 26, b'a' + at % 26].map(char::from);
                model(&String::from_iter(letters), None, date)
            })
            .collect()
    }

    #[test]
    fn a_provider_with_few_models_shows_those_that_call_tools() {
        assert_eq!(first(&[]), Vec::<&str>::new());
        for date in [None, Some("2019-01-01"), Some("2030-01"), Some("soon")] {
            assert_eq!(first(&[model("Only", None, date)]), ["Only"]);
        }
        let mut few = [model("Chat 1", None, None), model("Embed", None, None)];
        few[1].tool_call = false;
        assert_eq!(first(&few), ["Chat 1"]);
        few[0].tool_call = false;
        assert_eq!(first(&few), ["Chat 1", "Embed"]);
    }

    #[test]
    fn a_model_made_for_media_waits_until_you_choose_it() {
        let mut few = [model("Chat 1", None, None), model("Draw 1", None, None)];
        few[1].media = true;
        assert_eq!(first(&few), ["Chat 1"]);
        let mut many = others(20, Some("2026-10-01"));
        many.push(few[1].clone());
        assert!(!first(&many).contains(&"Draw 1"));
        // It still shows when the provider has nothing else, and a text
        // model that calls no tools goes before one that does.
        assert_eq!(first(&few[1..]), ["Draw 1"]);
        few[0].tool_call = false;
        assert_eq!(first(&few), ["Chat 1"]);

        for entry in super::super::ai_provider_catalog() {
            let shown = shown_at_first(&list(), &entry.models, today());
            for (model, shown) in entry.models.iter().zip(shown) {
                assert!(!(shown && model.media), "{}: {}", entry.id, model.name);
            }
        }
        // models.dev says these put out images too, but they're for text.
        for id in ["poe", "openrouter", "vercel", "kilo"] {
            let shown = first(&catalog(id).models);
            assert!(shown.iter().any(|name| name.contains("GPT")), "{id}");
        }
    }

    #[test]
    fn a_model_for_deep_research_waits_until_you_choose_it() {
        for name in [
            "Deep Research Max 1",
            "o3-deep-research",
            "Q: Deep_Research",
        ] {
            assert!(researches(&model(name, None, None)), "{name}");
        }
        assert!(researches(&model("Quill", Some("q-deep-research"), None)));
        for name in [
            "NousResearch/Hermes 4",
            "M3 Research Preview",
            "DeepSeek R1",
        ] {
            assert!(!researches(&model(name, None, None)), "{name}");
        }

        let research = model("Deep Research 1", None, Some("2026-11-30"));
        let chat = model("Chat 1", None, Some("2020-01-01"));
        assert_eq!(first(&[chat, research.clone()]), ["Chat 1"]);
        assert_eq!(first(std::slice::from_ref(&research)), ["Deep Research 1"]);

        // It fills no list, however few others there are.
        let mut many = others(3, Some("2026-10-01"));
        many.extend((0..12).map(|at| {
            let letter = char::from(b'a' + at);
            model(&format!("{letter} Deep Research"), None, Some("2026-10-01"))
        }));
        assert_eq!(first(&many).len(), 3);

        for entry in super::super::ai_provider_catalog() {
            if entry.models.iter().all(researches) {
                continue;
            }
            let shown = shown_at_first(&list(), &entry.models, today());
            for (model, shown) in entry.models.iter().zip(shown) {
                assert!(
                    !(shown && researches(model)),
                    "{}: {}",
                    entry.id,
                    model.name
                );
            }
        }
        let google = first(&catalog("google").models);
        assert!(google.iter().any(|name| name.starts_with("Gemini")));
    }

    #[test]
    fn dates_that_are_missing_or_wrong_hide_no_provider() {
        // With no dates, nothing is old.
        assert_eq!(first(&others(20, None)).len(), 20);
        assert_eq!(first(&others(60, None)).len(), MOST);
        assert_eq!(first(&others(20, Some("not a date"))).len(), 20);
        // Those that all are old are still what it has.
        assert_eq!(first(&others(20, Some("2021-05-01"))).len(), 20);
        // Dated ones come before those without a date.
        let mut mixed = others(20, None);
        mixed.extend((b'a'..=b'h').map(|letter| {
            let name = format!("Dated {}", char::from(letter));
            model(&name, None, Some("2026-11"))
        }));
        let shown = first(&mixed);
        assert_eq!(shown.len(), 8);
        assert!(shown.iter().all(|name| name.starts_with("Dated")));
        // One from the future doesn't make the others old.
        let mut models = others(20, Some("2026-11-20"));
        models.push(model("Early", None, Some("2031-01-01")));
        assert_eq!(first(&models).len(), 21);
    }

    #[test]
    fn the_newest_version_shows_without_its_variants() {
        let mut models = others(12, Some("2020-01-01"));
        models.extend([
            model("Fern Large 2", Some("fern"), Some("2026-10")),
            model("Fern Large 3", Some("fern"), Some("2026-11-02")),
            model(
                "Maker: Fern Large 3 (free)",
                Some("fern"),
                Some("2026-11-02"),
            ),
            model("Fern Large Latest", Some("fern"), Some("2026-11-02")),
            model("Fern Small 3", Some("fern"), Some("2026-11-02")),
            model("Moss K1", None, Some("2026-09-02")),
            model("Moss K1.5", None, Some("2026-10-02")),
        ]);
        let shown = first(&models);
        assert_eq!(shown.len(), LEAST, "old ones fill it: {shown:?}");
        let new: Vec<&&str> = shown.iter().filter(|name| !name.starts_with('q')).collect();
        assert_eq!(new, [&"Fern Large 3", &"Fern Small 3", &"Moss K1.5"]);
    }

    /// Every provider shows something, and the largest a list of [`MOST`]
    /// at most: about what fits a tall picker without scrolling far.
    #[test]
    fn every_catalog_provider_starts_with_a_short_list() {
        let start = std::time::Instant::now();
        for entry in super::super::ai_provider_catalog() {
            let shown = first(&entry.models);
            assert!(!shown.is_empty(), "{}", entry.id);
            assert!(shown.len() <= MOST, "{}: {}", entry.id, shown.len());
        }
        println!("all providers, twice each: {:?}", start.elapsed());
    }

    #[test]
    fn a_variant_gives_way_to_the_model_more_providers_have() {
        let list = list();
        let offers = list.offers();
        for entry in super::super::ai_provider_catalog() {
            if entry.models.len() <= FEW {
                continue;
            }
            let shown = shown_at_first(&list, &entry.models, today());
            let lines: Vec<Line> = (entry.models.iter().zip(shown))
                .filter(|(_, shown)| *shown)
                .map(|(model, _)| line(model))
                .collect();
            for (at, one) in lines.iter().enumerate() {
                for other in &lines[at + 1..] {
                    assert!(
                        !one.varies(other) || offers[one] == offers[other],
                        "{}: {:?} and {:?}",
                        entry.id,
                        one.words,
                        other.words
                    );
                }
            }
        }
    }

    /// The largest providers start with the newest of what most providers
    /// offer, so what people know is there.
    #[test]
    fn the_largest_providers_show_what_most_providers_offer() {
        let list = list();
        let offers = list.offers();
        let mut entries: Vec<_> = super::super::ai_provider_catalog().iter().collect();
        entries.sort_by_key(|entry| Reverse(entry.models.len()));
        let mut lines: Vec<(&Line, &usize)> = offers.iter().collect();
        lines.sort_by_key(|(_, offers)| Reverse(**offers));
        for entry in &entries[..4] {
            let shown = shown_at_first(&list, &entry.models, today());
            let has: HashSet<Line> = (entry.models.iter().zip(shown))
                .filter(|(_, shown)| *shown)
                .map(|(model, _)| line(model))
                .collect();
            // Some of the most offered have had no new version in a while.
            let known = lines[..40].iter().filter(|(line, _)| has.contains(line));
            let known = known.count();
            assert!(known >= 18, "{}: {known}", entry.id);
        }
    }

    /// The catalog says for each provider's default model, and names for
    /// what it doesn't list.
    #[test]
    fn a_model_takes_images_when_the_catalog_says_so() {
        let mut with = Vec::new();
        for entry in super::super::ai_provider_catalog() {
            let own = entry.models.iter().find(|model| model.id == entry.model);
            let takes = takes_images(
                &list(),
                &entry.kind,
                entry.endpoint.as_deref(),
                &entry.model,
            );
            assert_eq!(
                takes,
                own.unwrap().images && entry.kind != "cohere",
                "{}",
                entry.id
            );
            if entry.featured && takes {
                with.push(entry.id.as_str());
            }
        }
        with.sort_unstable();
        assert_eq!(
            with,
            [
                "anthropic",
                "deepseek",
                "fireworks-ai",
                "google",
                "mistral",
                "openai",
                "openrouter",
                "togetherai",
                "xai"
            ]
        );
        assert!(takes_images(&list(), "chatgpt", None, "gpt-6-luna"));
        assert!(!takes_images(&list(), "openai", None, "o3-mini"));
        assert!(!takes_images(
            &list(),
            "cohere",
            None,
            "command-a-vision-07-2025"
        ));
        // A server of your own.
        let own = Some("http://localhost:8080/v1/");
        assert!(takes_images(&list(), "openai", own, "gpt-6-luna"));
        assert!(!takes_images(&list(), "openai", own, "my-model"));
        assert!(takes_images(
            &list(),
            "anthropic",
            None,
            "claude-sonnet-5-5-20260901"
        ));
        assert!(!takes_images(&list(), "ollama", None, "llama3"));
    }

    #[test]
    fn a_newer_model_changes_nothing_you_chose() {
        let entry = catalog("openrouter");
        let mut provider = provider(
            "openrouter",
            &entry.kind,
            &entry.model,
            entry.endpoint.as_deref(),
        );
        let listed = |provider: &AiProviderConfig, now: &str| -> HashMap<String, bool> {
            let offered = super::offered(&list(), provider, now.parse().unwrap());
            let shown = offered.into_iter().map(|model| (model.id, model.shown));
            shown.collect()
        };
        // Before the newest models came out, others counted as current.
        let before = listed(&provider, "2026-08-01T00:00:00Z");
        for (id, shown) in &before {
            if *id == provider.model {
                continue;
            }
            // Turn each one around.
            let choices = if *shown {
                &mut provider.hidden_models
            } else {
                &mut provider.shown_models
            };
            choices.push(id.clone());
        }
        for now in ["2026-08-01T00:00:00Z", "2026-12-02T12:00:00Z"] {
            for (id, shown) in listed(&provider, now) {
                assert!(id == provider.model || shown != before[&id], "{id}");
            }
        }
        // The same goes for a list that gets a newer model.
        let mut models = others(12, Some("2026-10-01"));
        models.push(model("Fern 1", None, Some("2026-10-01")));
        assert!(first(&models).contains(&"Fern 1"));
        models.push(model("Fern 2", None, Some("2026-11-01")));
        assert!(!first(&models).contains(&"Fern 1"));
    }

    /// Print what each provider shows:
    /// `cargo test -p app-core --lib what_shows -- --ignored --nocapture`.
    #[test]
    #[ignore = "a report"]
    fn what_shows_at_first() {
        for entry in super::super::ai_provider_catalog() {
            let id = &entry.id;
            let shown = first(&entry.models);
            println!(
                "{id}: {} of {}\n  {shown:?}",
                shown.len(),
                entry.models.len()
            );
        }
    }
}
