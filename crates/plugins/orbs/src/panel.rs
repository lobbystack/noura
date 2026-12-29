//! The Orb's right side panel: Close button, centered avatar, editable
//! name, Activity pill, and Profile / Activity sub-views. Profile shows
//! About, Routines (kernel-drawn when non-empty), contextual Suggested
//! (Create a routine when empty), and Model, Effort, and kernel-drawn
//! Runs on / Access / Connected tools (ADR 0009).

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

use crate::{PanelView, State, look, page, reason};

const PANEL: &str = "orb-panel";
const CLOSE_BTN: &str = "orb-panel-close";
const ACTIVITY_PILL: &str = "orb-panel-activity";
const ROUTINES_HOST: &str = "orb-routines";
const CAPABILITIES_HOST: &str = "orb-capabilities";
const SUGGESTED_HEADING: &str = "orb-suggested-heading";
const SUGGESTED_HIDE: &str = "orb-suggested-hide";
const SUGGESTED_CREATE_ROUTINE: &str = "orb-suggest-create-routine";
/// What the ID of an Orb's name field starts with, before the Orb's own.
const NAME: &str = "orb-name:";
const INSTRUCTIONS: &str = "orb-instructions:";
const MODEL: &str = "orb-model";
const EFFORT: &str = "orb-effort";
/// The choice that leaves the effort to the provider.
const ANY_EFFORT: &str = "default";
const ALL_RUNS: &str = "orb-runs-all";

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
    view.button(panel, CLOSE_BTN, lang.pick("Close", "Fermer", "Cerrar"));
    view.large_avatar(panel, "orb-avatar", look::avatar(orb));
    view.editable(
        panel,
        &format!("{NAME}{}", orb.id),
        lang.pick("Name", "Nom", "Nombre"),
        &orb.title,
        EditableStyle::Title,
        false,
    );
    view.pill(
        panel,
        ACTIVITY_PILL,
        lang.pick("Activity", "Activité", "Actividad"),
        None,
        state.panel_view == PanelView::Activity,
    );
    // The inline card in the conversation says why an Orb waits for Review.
    if orb.state != OrbState::Review
        && let Some(problem) = &orb.problem
    {
        let text = match lang {
            Lang::En => format!("Noura can't run it: {problem}."),
            Lang::Fr => format!("Noura ne peut pas l'exécuter : {problem}."),
            Lang::Es => format!("Noura no puede ejecutarlo: {problem}."),
        };
        view.text(panel, "orb-problem", &text);
    }
    if let Some(notice) = &state.panel_notice {
        view.text(panel, "panel-notice", notice);
    }
    match state.panel_view {
        PanelView::Profile => draw_profile(view, state, panel, orb),
        PanelView::Activity => draw_activity(view, state, panel, orb),
    }
}

fn draw_profile(view: &mut View, state: &State, panel: u32, orb: &Orb) {
    let lang = locale::lang();
    let file = objects::get(&orb.id);
    view.section_heading(
        panel,
        "orb-about",
        lang.pick("About", "À propos", "Acerca de"),
        None,
    );
    match &file {
        Ok(file) => {
            view.editable(
                panel,
                &instructions_node(&orb.id, &file.body),
                lang.pick(
                    "Add a description",
                    "Ajouter une description",
                    "Añadir una descripción",
                ),
                file.body.trim(),
                EditableStyle::Body,
                false,
            );
        }
        Err(error) => {
            view.text(panel, "instructions-problem", &reason(error));
        }
    }
    // Kernel-drawn Routines section (hidden automatically when empty).
    view.orb_capabilities(panel, ROUTINES_HOST, &orb.id);
    // Contextual Suggested section: offers Create a routine until this Orb
    // has at least one routine (enabled or disabled) or legacy trigger.
    let has_routines = !orb.triggers.is_empty()
        || file.as_ref().is_ok_and(|object| {
            serde_json::from_str::<serde_json::Value>(&object.properties)
                .ok()
                .and_then(|props| props["routines"].as_array().map(|list| !list.is_empty()))
                .unwrap_or(false)
        });
    if !has_routines && !state.suggested_hidden.contains(&orb.id) {
        let heading = view.section_heading(
            panel,
            SUGGESTED_HEADING,
            lang.pick("Suggested", "Suggestions", "Sugerencias"),
            None,
        );
        view.button(
            heading,
            SUGGESTED_HIDE,
            lang.pick("Hide", "Masquer", "Ocultar"),
        );
        view.button(
            panel,
            SUGGESTED_CREATE_ROUTINE,
            lang.pick("Create a routine", "Créer une routine", "Crear una rutina"),
        );
    }
    draw_settings(view, panel, orb);
}

fn draw_settings(view: &mut View, panel: u32, orb: &Orb) {
    let lang = locale::lang();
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
    view.orb_capabilities(panel, CAPABILITIES_HOST, &orb.id);
}

/// The ID of the field for what the Orb `id` should do, holding `body`. It
/// names the text you type over, so what you wrote never replaces text you
/// haven't seen.
fn instructions_node(id: &str, body: &str) -> String {
    let mut text = DefaultHasher::new();
    body.trim().hash(&mut text);
    format!("{INSTRUCTIONS}{id}:{:016x}", text.finish())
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
    if runs.is_empty() {
        view.text(
            panel,
            "activity-empty",
            lang.pick("No activity yet.", "Aucune activité.", "Sin actividad."),
        );
        return;
    }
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

pub(crate) fn handle(state: &mut State, event: Event) {
    match event {
        Event::Pressed(node) if node == CLOSE_BTN => {
            state.panel = false;
            state.panel_view = PanelView::Profile;
            state.panel_notice = None;
        }
        Event::Pressed(node) if node == ACTIVITY_PILL => {
            state.panel_view = if state.panel_view == PanelView::Activity {
                PanelView::Profile
            } else {
                PanelView::Activity
            };
            state.panel_notice = None;
        }
        Event::Pressed(node) if node == SUGGESTED_HIDE => {
            if let Some(orb) = state.orb.clone() {
                state.suggested_hidden.insert(orb);
            }
        }
        Event::Pressed(node) if node == SUGGESTED_CREATE_ROUTINE => {
            let prompt = locale::lang().pick(
                "Help me create a routine.",
                "Aide-moi à créer une routine.",
                "Ayúdame a crear una rutina.",
            );
            page::send(state, prompt.to_owned());
        }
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
        Event::Activated(target) if target.node == "orb-runs" => {
            state.run = Some(target.item);
            state.notice = None;
            state.panel_notice = None;
        }
        Event::Pressed(node) if node == ALL_RUNS => state.all_runs = state.orb.clone(),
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
