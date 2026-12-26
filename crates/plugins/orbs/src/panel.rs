//! The Orb's side panel: avatar and editable name, what the Orb should
//! do, Review or problem banner, Model, Effort, Runs on / Ask before changes / Full access,
//! Routines, Activity, and Suggested.

use std::collections::HashSet;

use plugin_sdk::{
    EditableStyle, Event, GroupedPickerOption, PickerSection, Value, View,
    ai::{self, Model, Orb, OrbChanges, OrbStart, OrbState, Provider},
    clock,
    locale::{self, Lang},
    objects,
};

use crate::{State, look, page, reason, triggers};

const PANEL: &str = "orb-panel";
const NAME: &str = "orb-name";
const INSTRUCTIONS: &str = "orb-instructions:";
const MODEL: &str = "orb-model";
const EFFORT: &str = "orb-effort";
const TRIGGERS: &str = "orb-triggers";
const ADD_TRIGGER: &str = "add-trigger";
const CREATE_ROUTINE: &str = "create-routine";
const ROUTINE_PRESET: &str = "routine-preset:";
const ROUTINE_CUSTOM: &str = "routine-custom";
const SHOW_ALL: &str = "orb-suggestions-more";
const START_SUGGESTION: &str = "suggestion-start:";
const HIDE_SUGGESTION: &str = "suggestion-hide:";
const REVIEW: &str = "orb-review";
const REMOVE_TRIGGER: &str = "remove-trigger:";

const WIDTH: u32 = 320;
const RUNS_SHOWN: u32 = 8;
const RECENT_MODELS: usize = 5;

fn routine_presets(lang: Lang) -> [(&'static str, &'static str); 3] {
    [
        (
            lang.pick(
                "Every day at 9:00",
                "Tous les jours à 9:00",
                "Todos los días a las 9:00",
            ),
            "every day at 9:00",
        ),
        (
            lang.pick(
                "Weekdays at 9:00",
                "En semaine à 9:00",
                "Entre semana a las 9:00",
            ),
            "every weekday at 9:00",
        ),
        (
            lang.pick(
                "Mondays at 9:00",
                "Les lundis à 9:00",
                "Los lunes a las 9:00",
            ),
            "every Monday at 9:00",
        ),
    ]
}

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
        NAME,
        lang.pick("Name", "Nom", "Nombre"),
        &orb.title,
        EditableStyle::Title,
        false,
    );
    draw_instructions(view, state, panel, orb);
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
            let options: Vec<(&str, &str)> = known
                .levels
                .iter()
                .map(|level| (look::level_id(*level), look::level_label(*level)))
                .collect();
            let level = look::level_shown(known, ai::orb_level(&orb.id).ok().flatten());
            view.choice_input(
                panel,
                EFFORT,
                lang.pick("Effort", "Effort", "Esfuerzo"),
                &options,
                level.map(look::level_id),
            );
        }
    }
    view.orb_capabilities(panel, "orb-capabilities", &orb.id);
    if let Some(notice) = &state.panel_notice {
        view.text(panel, "panel-notice", notice);
    }
    draw_routines_for_orb(view, state, panel, orb);
    draw_activity(view, panel, orb);
    draw_suggestions(view, state, panel);
}

/// What the Orb should do, its file's body, to edit in place.
fn draw_instructions(view: &mut View, state: &mut State, panel: u32, orb: &Orb) {
    state.shown = None;
    let file = match objects::get(&orb.id) {
        Ok(file) => file,
        Err(error) => {
            view.text(panel, "instructions-problem", &reason(&error));
            return;
        }
    };
    view.editable(
        panel,
        &format!("{INSTRUCTIONS}{}", orb.id),
        locale::lang().pick(
            "What should this Orb do?",
            "Que doit faire cet Orb ?",
            "¿Qué debe hacer este Orb?",
        ),
        file.body.trim(),
        EditableStyle::Body,
        false,
    );
    state.shown = Some((file.id, file.revision));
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

fn draw_routines_for_orb(view: &mut View, state: &State, panel: u32, orb: &Orb) {
    let lang = locale::lang();
    view.section_heading(
        panel,
        "routines",
        lang.pick("Routines", "Routines", "Rutinas"),
        None,
    );
    if !orb.triggers.is_empty() {
        let list = view.list(
            panel,
            TRIGGERS,
            lang.pick("Triggers", "Déclencheurs", "Disparadores"),
        );
        for (index, trigger) in orb.triggers.iter().enumerate() {
            let item = view.item(
                list,
                &format!("trigger-{index}"),
                &triggers::words(trigger),
                None,
            );
            let menu = view.menu(
                item,
                &format!("trigger-menu-{index}"),
                lang.pick(
                    "Trigger options",
                    "Options du déclencheur",
                    "Opciones del disparador",
                ),
            );
            view.menu_item(
                menu,
                &format!("{REMOVE_TRIGGER}{index}"),
                lang.pick("Remove", "Retirer", "Quitar"),
                true,
            );
        }
    }
    let create_label = lang.pick("Create a routine", "Créer une routine", "Crear una rutina");
    let create = view.button(panel, CREATE_ROUTINE, create_label);
    let menu = view.menu(create, "routine-menu", create_label);
    for (label, schedule) in routine_presets(lang) {
        view.menu_item(menu, &format!("{ROUTINE_PRESET}{schedule}"), label, true);
    }
    view.menu_item(
        menu,
        &format!("{ROUTINE_PRESET}event transcription.finished"),
        lang.pick(
            "When a meeting ends",
            "À la fin d'une réunion",
            "Al terminar una reunión",
        ),
        true,
    );
    view.separator(menu, "routine-separator");
    view.menu_item(
        menu,
        ROUTINE_CUSTOM,
        lang.pick(
            "Custom\u{2026}",
            "Personnalisé\u{2026}",
            "Personalizado\u{2026}",
        ),
        true,
    );
    if state.routine_custom {
        view.editable(
            panel,
            ADD_TRIGGER,
            lang.pick("Schedule", "Horaire", "Horario"),
            "",
            EditableStyle::Add,
            true,
        );
    }
}

fn draw_activity(view: &mut View, panel: u32, orb: &Orb) {
    let lang = locale::lang();
    let runs = ai::orb_runs(&orb.id, RUNS_SHOWN).unwrap_or_default();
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
                && let Some(level) = look::level_named(&id)
            {
                change_with(state, |orb| {
                    ai::set_orb_level(&orb.id, Some(level), &orb.revision)
                });
            }
        }
        Event::Changed(field) if field.node == NAME => {
            if let Value::Text(title) = field.value
                && !title.trim().is_empty()
            {
                change(state, |_| OrbChanges {
                    title: Some(title.trim().to_owned()),
                    ..no_changes()
                });
            }
        }
        Event::Changed(field) if field.node.starts_with(INSTRUCTIONS) => {
            if let Value::Multiline(text) = field.value {
                write_instructions(state, &field.node[INSTRUCTIONS.len()..], text);
            }
        }
        Event::Chosen(node) if node.starts_with(ROUTINE_PRESET) => {
            let trigger = node[ROUTINE_PRESET.len()..].to_owned();
            change(state, |orb| {
                let mut triggers = orb.triggers.clone();
                triggers.push(trigger);
                OrbChanges {
                    triggers: Some(triggers),
                    ..no_changes()
                }
            });
            state.routine_custom = false;
        }
        Event::Chosen(node) if node == ROUTINE_CUSTOM => {
            state.routine_custom = true;
            state.panel_notice = None;
        }
        Event::Changed(field) if field.node == ADD_TRIGGER => {
            if let Value::Text(trigger) = field.value {
                change(state, |orb| {
                    let mut triggers = orb.triggers.clone();
                    triggers.push(trigger.trim().to_owned());
                    OrbChanges {
                        triggers: Some(triggers),
                        ..no_changes()
                    }
                });
                if state.panel_notice.is_none() {
                    state.routine_custom = false;
                }
            }
        }
        Event::Chosen(node) if node.starts_with(REMOVE_TRIGGER) => {
            let index = node[REMOVE_TRIGGER.len()..].parse::<usize>().ok();
            change(state, |orb| {
                let mut triggers = orb.triggers.clone();
                if let Some(index) = index.filter(|index| *index < triggers.len()) {
                    triggers.remove(index);
                }
                OrbChanges {
                    triggers: Some(triggers),
                    ..no_changes()
                }
            });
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

/// Save what you wrote for the Orb `id`, against the revision the panel
/// showed you, so a change made elsewhere meanwhile stays.
fn write_instructions(state: &mut State, id: &str, mut text: String) {
    let Some((_, revision)) = state.shown.as_ref().filter(|(shown, _)| shown == id) else {
        return;
    };
    if !text.trim().is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    let changes = OrbChanges {
        instructions: Some(text),
        ..no_changes()
    };
    state.panel_notice = ai::update_orb(id, &changes, revision)
        .err()
        .map(|error| reason(&error));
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
    let was_running = orb.state != OrbState::Review;
    state.panel_notice = match write(&orb) {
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
