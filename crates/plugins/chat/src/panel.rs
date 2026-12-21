//! The Chat side panel: Title, Model, Effort, and capabilities (Ask before
//! changes, Full access on desktop). No Orbs routines, activity, grants,
//! or suggestions live here.

use std::collections::HashSet;

use plugin_sdk::{
    Event, GroupedPickerOption, PickerSection, Value, View,
    ai::{self, Effort, Model, Orb, OrbChanges, Provider},
    locale,
};

use crate::{State, look, page, reason};

const PANEL: &str = "chat-panel";
const TITLE: &str = "chat-title";
const MODEL: &str = "chat-model";
const EFFORT: &str = "chat-effort";
const WIDTH: u32 = 320;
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

pub(crate) fn draw(view: &mut View, state: &State, handle: &Orb, chat_title: &str) {
    let lang = locale::lang();
    let panel = view.side_panel(PANEL, chat_title, WIDTH);
    view.section_heading(panel, TITLE, chat_title, None);
    let providers = ai::providers().unwrap_or_default();
    let mut models = ai::models().unwrap_or_default();
    if let Some(chosen) = chosen_model(handle, &providers, &mut models) {
        let sections = model_sections(&models, &providers, handle);
        let chosen_id = look::model_id(&chosen.provider, &chosen.id);
        let listed = sections
            .iter()
            .flat_map(|section| &section.options)
            .any(|option| option.id == chosen_id);
        if !sections.is_empty() {
            view.grouped_picker(
                panel,
                MODEL,
                lang.pick("Model", "Modèle", "Modelo"),
                lang.pick("Search models", "Rechercher un modèle", "Buscar modelos"),
                sections,
                listed.then_some(chosen_id.as_str()),
            );
        }
        if !chosen.efforts.is_empty() {
            let efforts: Vec<(&str, &str)> = chosen
                .efforts
                .iter()
                .map(|effort| (look::effort_id(*effort), look::effort_label(*effort)))
                .collect();
            let effort = handle
                .effort
                .filter(|effort| chosen.efforts.contains(effort))
                .or(chosen.default_effort);
            view.choice_input(
                panel,
                EFFORT,
                lang.pick("Effort", "Effort", "Esfuerzo"),
                &efforts,
                effort.map(look::effort_id),
            );
        }
    }
    view.orb_capabilities(panel, "orb-capabilities", look::DEFAULT_ORB);
    if let Some(notice) = &state.panel_notice {
        view.text(panel, "panel-notice", notice);
    }
}

pub(crate) fn handle(state: &mut State, event: Event) {
    match event {
        Event::Changed(field) if field.node == MODEL => {
            if let Value::Choice(Some(id)) = field.value
                && let Some((provider, model)) = look::model_named(&id)
            {
                choose_model(state, &provider, &model);
            }
        }
        Event::Changed(field) if field.node == EFFORT => {
            if let Value::Choice(Some(id)) = field.value
                && let Some(effort) = look::effort_named(&id)
            {
                change(state, |_| OrbChanges {
                    effort: Some(Some(effort)),
                    ..no_changes()
                });
            }
        }
        _ => {}
    }
}

fn choose_model(state: &mut State, provider: &str, model: &str) {
    let models = ai::models().unwrap_or_default();
    let efforts: Vec<Effort> = models
        .iter()
        .find(|known| known.provider == provider && known.id == model)
        .map(|known| known.efforts.clone())
        .unwrap_or_default();
    change(state, |handle| OrbChanges {
        provider: Some(provider.to_owned()),
        model: Some(model.to_owned()),
        effort: handle
            .effort
            .filter(|effort| !efforts.contains(effort))
            .map(|_| None),
        ..no_changes()
    });
}

fn change(state: &mut State, changes: impl FnOnce(&Orb) -> OrbChanges) {
    let handle = page::chat_handle();
    state.panel_notice =
        match ai::update_orb(look::DEFAULT_ORB, &changes(&handle), &handle.revision) {
            Ok(_) => None,
            Err(plugin_sdk::Error::RevisionConflict(_)) => Some(
                locale::lang()
                    .pick(
                        "The chat changed elsewhere. Showing the latest version.",
                        "Le chat a été modifié ailleurs. Affichage de la dernière version.",
                        "El chat cambió en otro lugar. Mostrando la última versión.",
                    )
                    .to_owned(),
            ),
            Err(error) => Some(reason(&error)),
        };
}
