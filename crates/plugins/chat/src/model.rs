//! The model control in Chat's composer: the model picker with the
//! effort choice inside it. The choice is one for every plain chat on this
//! device, kept in the default Orb.

use std::collections::HashSet;

use plugin_sdk::{
    Event, GroupedPickerOption, PickerSection, Value, View,
    ai::{self, EffortLevel, Model, Orb, OrbChanges, Provider},
    locale,
};

use crate::{State, look, page, reason};

const MODEL: &str = "chat-model";
const EFFORT: &str = "chat-effort";
const RECENT_MODELS: usize = 5;

fn no_changes() -> OrbChanges {
    OrbChanges {
        title: None,
        instructions: None,
        avatar: None,
        color: None,
        provider: None,
        model: None,
        effort: None,
        tools: None,
        triggers: None,
    }
}

fn chosen_model(orb: &Orb, providers: &[Provider], models: &mut Vec<Model>) -> Option<Model> {
    let provider = look::provider_of(orb, providers)?;
    let id = orb.model.clone().unwrap_or_else(|| provider.model.clone());
    if let Some(known) = models
        .iter()
        .find(|model| model.provider == provider.id && model.id == id)
    {
        return Some(known.clone());
    }
    let named = Model {
        provider: provider.id,
        name: id.clone(),
        id,
        efforts: Vec::new(),
        default_effort: None,
    };
    models.push(named.clone());
    Some(named)
}

fn recent_models<'a>(models: &'a [Model], providers: &[Provider], handle: &Orb) -> Vec<&'a Model> {
    let mut recent: Vec<&Model> = Vec::new();
    if let Some(provider) = look::provider_of(handle, providers) {
        let model = handle.model.as_deref().unwrap_or(&provider.model);
        if let Some(model) = models
            .iter()
            .find(|known| known.provider == provider.id && known.id == model)
        {
            recent.push(model);
            if recent.len() == RECENT_MODELS {
                return recent;
            }
        }
    }
    recent
}

fn model_sections(models: &[Model], providers: &[Provider], handle: &Orb) -> Vec<PickerSection> {
    let provider_name = |id: &str| {
        providers
            .iter()
            .find(|provider| provider.id == id)
            .map(|provider| provider.name.trim())
            .filter(|name| !name.is_empty())
            .unwrap_or(id)
            .to_owned()
    };
    let option = |model: &Model, detail: Option<String>| {
        let label = Some(model.name.trim())
            .filter(|name| !name.is_empty())
            .unwrap_or(model.id.trim());
        (!label.is_empty()).then(|| GroupedPickerOption {
            id: look::model_id(&model.provider, &model.id),
            label: label.to_owned(),
            detail,
        })
    };
    let mut sections = Vec::new();
    let recent: Vec<GroupedPickerOption> = recent_models(models, providers, handle)
        .into_iter()
        .filter_map(|model| option(model, Some(provider_name(&model.provider))))
        .collect();
    if !recent.is_empty() {
        sections.push(PickerSection {
            heading: locale::lang()
                .pick("Recent", "Récents", "Recientes")
                .to_owned(),
            options: recent,
        });
    }
    for provider in providers {
        let mut ids = HashSet::new();
        let options: Vec<GroupedPickerOption> = models
            .iter()
            .filter(|model| model.provider == provider.id)
            .filter_map(|model| option(model, None))
            .filter(|option| ids.insert(option.id.clone()))
            .collect();
        if !options.is_empty() {
            sections.push(PickerSection {
                heading: provider_name(&provider.id),
                options,
            });
        }
    }
    sections
}

/// Add the model picker, with the chosen model's levels inside it, to
/// the composer at `composer`.
pub(crate) fn draw(view: &mut View, composer: u32, handle: &Orb) {
    let lang = locale::lang();
    let providers = ai::providers().unwrap_or_default();
    let mut models = ai::models().unwrap_or_default();
    let chosen = chosen_model(handle, &providers, &mut models);
    let sections = model_sections(&models, &providers, handle);
    if sections.is_empty() {
        return;
    }
    let chosen_id = chosen
        .as_ref()
        .map(|chosen| look::model_id(&chosen.provider, &chosen.id))
        .filter(|id| {
            sections
                .iter()
                .flat_map(|section| &section.options)
                .any(|option| &option.id == id)
        });
    let picker = view.grouped_picker(
        composer,
        MODEL,
        match chosen {
            Some(_) => lang.pick("Model", "Modèle", "Modelo"),
            None => lang.pick("Choose a model", "Choisir un modèle", "Elegir un modelo"),
        },
        lang.pick("Search models", "Rechercher un modèle", "Buscar modelos"),
        sections,
        chosen_id.as_deref(),
    );
    let Some(chosen) = chosen else {
        return;
    };
    let levels = ai::levels().unwrap_or_default();
    if let Some(known) = levels
        .iter()
        .find(|known| known.provider == chosen.provider && known.model == chosen.id)
    {
        let options: Vec<(&str, &str)> = known
            .levels
            .iter()
            .map(|level| (look::level_id(*level), look::level_label(*level)))
            .collect();
        let level = look::level_shown(known, ai::orb_level(look::DEFAULT_ORB).ok().flatten());
        view.choice_input(
            picker,
            EFFORT,
            lang.pick("Effort", "Effort", "Esfuerzo"),
            &options,
            level.map(look::level_id),
        );
    }
}

/// Apply a change of model or effort. Returns false for any other event.
pub(crate) fn handle(state: &mut State, event: &Event) -> bool {
    match event {
        Event::Changed(field) if field.node == MODEL => {
            if let Value::Choice(Some(id)) = &field.value
                && let Some((provider, model)) = look::model_named(id)
            {
                choose_model(state, &provider, &model);
            }
            true
        }
        Event::Changed(field) if field.node == EFFORT => {
            if let Value::Choice(Some(id)) = &field.value
                && let Some(level) = look::level_named(id)
            {
                choose_level(state, level);
            }
            true
        }
        _ => false,
    }
}

/// The level you chose stays: a model without it answers at the nearest
/// lower one it has.
fn choose_model(state: &mut State, provider: &str, model: &str) {
    let handle = page::chat_handle();
    let changes = OrbChanges {
        provider: Some(provider.to_owned()),
        model: Some(model.to_owned()),
        ..no_changes()
    };
    let changed = ai::update_orb(look::DEFAULT_ORB, &changes, &handle.revision);
    state.notice = changed.err().map(|error| reason(&error));
}

fn choose_level(state: &mut State, level: EffortLevel) {
    let handle = page::chat_handle();
    let changed = ai::set_orb_level(look::DEFAULT_ORB, Some(level), &handle.revision);
    state.notice = changed.err().map(|error| reason(&error));
}
