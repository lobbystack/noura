//! The Orb's side panel: avatar and editable name, what the Orb should
//! do, Review or problem banner, Model, Effort, Runs on / Ask before changes / Full access
//! and Routines, which Noura draws, Activity, and Suggested.

use std::{
    collections::HashSet,
    hash::{DefaultHasher, Hash, Hasher},
};

use plugin_sdk::{
    EditableStyle, Event, GroupedPickerOption, PickerSection, Value, View,
    ai::{self, Model, Orb, OrbChanges, OrbStart, OrbState, Provider},
    clock,
    locale::{self, Lang},
    objects,
};

use crate::{State, look, page, reason};

const PANEL: &str = "orb-panel";
/// What the ID of an Orb's name field starts with, before the Orb's own.
const NAME: &str = "orb-name:";
const INSTRUCTIONS: &str = "orb-instructions:";
const MODEL: &str = "orb-model";
const EFFORT: &str = "orb-effort";
/// The choice that leaves the effort to the provider.
const ANY_EFFORT: &str = "default";
const SHOW_ALL: &str = "orb-suggestions-more";
const ALL_RUNS: &str = "orb-runs-all";
const START_SUGGESTION: &str = "suggestion-start:";
const HIDE_SUGGESTION: &str = "suggestion-hide:";
const REVIEW: &str = "orb-review";

const WIDTH: u32 = 320;
const RUNS_SHOWN: u32 = 8;
/// The most runs Activity lists, well under the nodes a page can hold.
const MOST_RUNS: u32 = 5_000;
const RECENT_MODELS: usize = 5;

pub(crate) fn no_changes() -> OrbChanges {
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

fn recent_models<'a>(models: &'a [Model], providers: &[Provider]) -> Vec<&'a Model> {
    let orbs = look::custom_orbs().unwrap_or_default();
    let mut recent: Vec<&Model> = Vec::new();
    for chat in ai::chats().unwrap_or_default() {
        let Some(id) = chat.orb.as_deref() else {
            continue;
        };
        let Some(orb) = orbs.iter().find(|orb| orb.id == id) else {
            continue;
        };
        let Some(provider) = look::provider_of(orb, providers) else {
            continue;
        };
        let model = orb.model.as_deref().unwrap_or(&provider.model);
        let Some(model) = models
            .iter()
            .find(|known| known.provider == provider.id && known.id == model)
        else {
            continue;
        };
        if !recent.iter().any(|known| std::ptr::eq(*known, model)) {
            recent.push(model);
            if recent.len() == RECENT_MODELS {
                break;
            }
        }
    }
    recent
}

fn model_sections(models: &[Model], providers: &[Provider]) -> Vec<PickerSection> {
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
    let recent: Vec<GroupedPickerOption> = recent_models(models, providers)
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

pub(crate) fn draw(view: &mut View, state: &mut State, orb: &Orb) {
    let lang = locale::lang();
    let panel = view.side_panel(PANEL, &orb.title, WIDTH);
    view.large_avatar(panel, "orb-avatar", look::avatar(orb));
    view.editable(
        panel,
        &format!("{NAME}{}", orb.id),
        lang.pick("Name", "Nom", "Nombre"),
        &orb.title,
        EditableStyle::Title,
        false,
    );
    draw_instructions(view, panel, orb);
    if orb.state == OrbState::Review {
        if let Some(reason) = &orb.problem {
            view.text(panel, "orb-review-reason", reason);
        }
        view.button(panel, REVIEW, lang.pick("Review", "Vérifier", "Revisar"));
    } else if let Some(problem) = &orb.problem {
        let text = match lang {
            Lang::En => format!("Noura can't run it: {problem}."),
            Lang::Fr => format!("Noura ne peut pas l'exécuter : {problem}."),
            Lang::Es => format!("Noura no puede ejecutarlo: {problem}."),
        };
        view.text(panel, "orb-problem", &text);
    }
    let providers = ai::providers().unwrap_or_default();
    let mut models = ai::models().unwrap_or_default();
    let chosen = chosen_model(orb, &providers, &mut models);
    let sections = model_sections(&models, &providers);
    if !sections.is_empty() {
        let chosen_id = chosen
            .as_ref()
            .map(|chosen| look::model_id(&chosen.provider, &chosen.id))
            .filter(|id| {
                sections
                    .iter()
                    .flat_map(|section| &section.options)
                    .any(|option| &option.id == id)
            });
        view.grouped_picker(
            panel,
            MODEL,
            lang.pick("Model", "Modèle", "Modelo"),
            lang.pick("Search models", "Rechercher un modèle", "Buscar modelos"),
            sections,
            chosen_id.as_deref(),
        );
    }
    if let Some(chosen) = chosen {
        let levels = ai::levels().unwrap_or_default();
        if let Some(known) = levels
            .iter()
            .find(|known| known.provider == chosen.provider && known.model == chosen.id)
        {
            let mut options: Vec<(&str, &str)> = known
                .levels
                .iter()
                .map(|level| (look::level_id(*level), look::level_label(*level)))
                .collect();
            // Nobody knows the level a provider picks for this model.
            if known.default_level.is_none() {
                let default = lang.pick("Default", "Par défaut", "Predeterminado");
                options.insert(0, (ANY_EFFORT, default));
            }
            let level = look::level_shown(known, ai::orb_level(&orb.id).ok().flatten());
            view.choice_input(
                panel,
                EFFORT,
                lang.pick("Effort", "Effort", "Esfuerzo"),
                &options,
                Some(level.map_or(ANY_EFFORT, look::level_id)),
            );
        }
    }
    view.orb_capabilities(panel, "orb-capabilities", &orb.id);
    if let Some(notice) = &state.panel_notice {
        view.text(panel, "panel-notice", notice);
    }
    draw_activity(view, state, panel, orb);
    draw_suggestions(view, state, panel);
}

/// What the Orb should do, its file's body, to edit in place.
fn draw_instructions(view: &mut View, panel: u32, orb: &Orb) {
    let file = match objects::get(&orb.id) {
        Ok(file) => file,
        Err(error) => {
            view.text(panel, "instructions-problem", &reason(&error));
            return;
        }
    };
    view.editable(
        panel,
        &instructions_node(&orb.id, &file.body),
        locale::lang().pick(
            "What should this Orb do?",
            "Que doit faire cet Orb ?",
            "¿Qué debe hacer este Orb?",
        ),
        file.body.trim(),
        EditableStyle::Body,
        false,
    );
}

/// The ID of the field for what the Orb `id` should do, holding `body`. It
/// names the text you type over, so what you wrote never replaces text you
/// haven't seen.
fn instructions_node(id: &str, body: &str) -> String {
    let mut text = DefaultHasher::new();
    body.trim().hash(&mut text);
    format!("{INSTRUCTIONS}{id}:{:016x}", text.finish())
}

fn draw_suggestions(view: &mut View, state: &State, panel: u32) {
    let lang = locale::lang();
    let Ok(home) = ai::home() else {
        return;
    };
    let all = if state.suggestion_open {
        ai::suggestions().unwrap_or_default()
    } else {
        home.suggested
    };
    if all.is_empty() {
        return;
    }
    let count = u32::try_from(all.len()).ok();
    let section = view.section(
        panel,
        "orb-suggested",
        lang.pick("Suggested", "Suggestions", "Sugerencias"),
        count,
        None,
    );
    for suggestion in &all {
        view.text(
            section,
            &format!("suggestion-title-{}", suggestion.id),
            &suggestion.title,
        );
        view.text(
            section,
            &format!("suggestion-reason-{}", suggestion.id),
            &suggestion.reason,
        );
        view.button(
            section,
            &format!("{START_SUGGESTION}{}", suggestion.id),
            lang.pick("Start", "Démarrer", "Iniciar"),
        );
        view.button(
            section,
            &format!("{HIDE_SUGGESTION}{}", suggestion.id),
            lang.pick("Hide", "Masquer", "Ocultar"),
        );
    }
    if home.suggested_more && !state.suggestion_open {
        view.button(
            section,
            SHOW_ALL,
            lang.pick("Show all", "Tout afficher", "Ver todo"),
        );
    }
}

fn draw_activity(view: &mut View, state: &State, panel: u32, orb: &Orb) {
    let lang = locale::lang();
    let shown = if state.all_runs.as_ref() == Some(&orb.id) {
        MOST_RUNS
    } else {
        RUNS_SHOWN
    };
    // One more says whether there are others to show.
    let mut runs = ai::orb_runs(&orb.id, shown + 1).unwrap_or_default();
    let more = runs.len() > shown as usize && shown == RUNS_SHOWN;
    runs.truncate(shown as usize);
    if !runs.is_empty() {
        view.section_heading(
            panel,
            "activity",
            lang.pick("Activity", "Activité", "Actividad"),
            None,
        );
        let now = clock::now().instant;
        let list = view.list(
            panel,
            "orb-runs",
            lang.pick("Runs", "Exécutions", "Ejecuciones"),
        );
        view.open_on_click(list);
        for run in &runs {
            let started = match run.started_by {
                OrbStart::You => lang.pick("You", "Vous", "Tú"),
                OrbStart::Schedule => lang.pick("Schedule", "Horaire", "Horario"),
                OrbStart::Event => lang.pick("Event", "Événement", "Evento"),
            };
            let status = look::run_status(run.status, run.quiet);
            let detail = match look::ago_in(&run.started, &now, lang) {
                Some(ago) => format!("{status} · {ago}"),
                None => status.to_owned(),
            };
            view.item(list, &run.id, started, Some(&detail));
        }
        if more {
            view.button(
                panel,
                ALL_RUNS,
                lang.pick("Show all", "Tout afficher", "Ver todo"),
            );
        }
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
            if let Value::Choice(Some(id)) = field.value {
                let level = look::level_named(&id);
                if level.is_some() || id == ANY_EFFORT {
                    change_with(state, |orb| {
                        ai::set_orb_level(&orb.id, level, &orb.revision)
                    });
                }
            }
        }
        // The Orb needn't be the one the panel shows now: choosing another
        // one also leaves the field.
        Event::Changed(field) if field.node.starts_with(NAME) => {
            let orb = look::custom_orbs().ok().and_then(|orbs| {
                let id = &field.node[NAME.len()..];
                orbs.into_iter().find(|orb| orb.id == id)
            });
            if let Value::Text(title) = field.value
                && !title.trim().is_empty()
                && let Some(orb) = orb
            {
                let changes = OrbChanges {
                    title: Some(title.trim().to_owned()),
                    ..no_changes()
                };
                let written = ai::update_orb(&orb.id, &changes, &orb.revision);
                note_write(state, &orb, written);
            }
        }
        Event::Changed(field) if field.node.starts_with(INSTRUCTIONS) => {
            if let Value::Multiline(text) = field.value {
                state.panel_notice = write_instructions(&field.node, text)
                    .err()
                    .map(|error| reason(&error));
            }
        }
        Event::Pressed(node) if node == REVIEW => {
            if let Ok(orbs) = look::custom_orbs()
                && let Some(orb) = page::open_orb(state, &orbs)
            {
                state.panel_notice = ai::review_orb(&orb.id).err().map(|error| reason(&error));
            }
        }
        Event::Activated(target) if target.node == "orb-runs" => {
            state.run = Some(target.item);
            state.notice = None;
            state.panel_notice = None;
        }
        Event::Pressed(node) if node == ALL_RUNS => state.all_runs = state.orb.clone(),
        Event::Pressed(node) if node == SHOW_ALL => state.suggestion_open = true,
        Event::Pressed(node) if node.starts_with(START_SUGGESTION) => {
            start_suggestion(state, &node[START_SUGGESTION.len()..]);
        }
        Event::Pressed(node) if node.starts_with(HIDE_SUGGESTION) => {
            state.panel_notice = ai::hide_suggestion(&node[HIDE_SUGGESTION.len()..])
                .err()
                .map(|error| reason(&error));
        }
        _ => {}
    }
}

/// Save what you wrote in the field `node`, unless what the Orb should do
/// changed elsewhere since the field showed it. The Orb needn't be the one
/// the panel shows now: choosing another one also leaves the field.
fn write_instructions(node: &str, mut text: String) -> Result<(), plugin_sdk::Error> {
    let Some((id, _)) = node[INSTRUCTIONS.len()..].rsplit_once(':') else {
        return Ok(());
    };
    let file = objects::get(id)?;
    if instructions_node(id, &file.body) != node {
        return Err(plugin_sdk::Error::RevisionConflict(id.to_owned()));
    }
    if !text.trim().is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    let changes = OrbChanges {
        instructions: Some(text),
        ..no_changes()
    };
    ai::update_orb(id, &changes, &file.revision).map(|_| ())
}

/// The level you chose stays: a model without it answers at the nearest
/// lower one it has.
fn choose_model(state: &mut State, provider: &str, model: &str) {
    change(state, |_| OrbChanges {
        provider: Some(provider.to_owned()),
        model: Some(model.to_owned()),
        ..no_changes()
    });
}

fn change(state: &mut State, changes: impl FnOnce(&Orb) -> OrbChanges) {
    change_with(state, |orb| {
        ai::update_orb(&orb.id, &changes(orb), &orb.revision)
    });
}

fn change_with(state: &mut State, write: impl FnOnce(&Orb) -> Result<Orb, plugin_sdk::Error>) {
    let Ok(orbs) = look::custom_orbs() else {
        return;
    };
    let Some(orb) = page::open_orb(state, &orbs) else {
        return;
    };
    let written = write(&orb);
    note_write(state, &orb, written);
}

/// Say why a change to `orb` failed, and ask again for the review it needs.
fn note_write(state: &mut State, orb: &Orb, written: Result<Orb, plugin_sdk::Error>) {
    let was_running = orb.state != OrbState::Review;
    state.panel_notice = match written {
        Ok(changed) if was_running && changed.state == OrbState::Review => {
            ai::review_orb(&changed.id)
                .err()
                .map(|error| reason(&error))
        }
        Ok(_) => None,
        Err(plugin_sdk::Error::RevisionConflict(_)) => Some(
            locale::lang()
                .pick(
                    "The Orb changed elsewhere. Showing the latest version.",
                    "L'Orb a été modifié ailleurs. Affichage de la dernière version.",
                    "El Orb cambió en otro lugar. Mostrando la última versión.",
                )
                .to_owned(),
        ),
        Err(error) => Some(reason(&error)),
    };
}

pub(crate) fn start_suggestion(state: &mut State, id: &str) {
    state.panel_notice = None;
    match ai::start_suggestion(id) {
        Ok(run) => {
            state.orb = None;
            state.panel = false;
            state.runs.insert(run.chat.clone(), run.id.clone());
            state.run = Some(run.id);
        }
        Err(error) => state.panel_notice = Some(reason(&error)),
    }
}
