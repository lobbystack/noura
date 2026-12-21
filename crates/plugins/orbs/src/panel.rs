//! The Orb's side panel: avatar and editable name, Review or problem
//! banner, Model, Effort, Runs on / Ask before changes / Full access,
//! Routines, Activity, and Suggested.

use std::collections::HashSet;

use plugin_sdk::{
    EditableStyle, Event, GroupedPickerOption, PickerSection, Value, View,
    ai::{self, Effort, Model, Orb, OrbChanges, OrbStart, OrbState, Provider},
    clock,
};

use crate::{State, look, page, reason, triggers};

const PANEL: &str = "orb-panel";
const NAME: &str = "orb-name";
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

const ROUTINE_PRESETS: [(&str, &str); 3] = [
    ("Every day at 9:00", "every day at 9:00"),
    ("Weekdays at 9:00", "every weekday at 9:00"),
    ("Mondays at 9:00", "every Monday at 9:00"),
];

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
            heading: "Recent".to_owned(),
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

pub(crate) fn draw(view: &mut View, state: &State, orb: &Orb) {
    let panel = view.side_panel(PANEL, &orb.title, WIDTH);
    view.large_avatar(panel, "orb-avatar", look::avatar(orb));
    view.editable(panel, NAME, "Name", &orb.title, EditableStyle::Title, false);
    if orb.state == OrbState::Review {
        if let Some(reason) = &orb.problem {
            view.text(panel, "orb-review-reason", reason);
        }
        view.button(panel, REVIEW, "Review");
    } else if let Some(problem) = &orb.problem {
        view.text(
            panel,
            "orb-problem",
            &format!("Noura can't run it: {problem}."),
        );
    }
    let providers = ai::providers().unwrap_or_default();
    let mut models = ai::models().unwrap_or_default();
    if let Some(chosen) = chosen_model(orb, &providers, &mut models) {
        let sections = model_sections(&models, &providers);
        let chosen_id = look::model_id(&chosen.provider, &chosen.id);
        let listed = sections
            .iter()
            .flat_map(|section| &section.options)
            .any(|option| option.id == chosen_id);
        if !sections.is_empty() {
            view.grouped_picker(
                panel,
                MODEL,
                "Model",
                "Search models",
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
            let effort = orb
                .effort
                .filter(|effort| chosen.efforts.contains(effort))
                .or(chosen.default_effort);
            view.choice_input(
                panel,
                EFFORT,
                "Effort",
                &efforts,
                effort.map(look::effort_id),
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

fn draw_suggestions(view: &mut View, state: &State, panel: u32) {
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
    let section = view.section(panel, "orb-suggested", "Suggested", count, None);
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
            "Start",
        );
        view.button(
            section,
            &format!("{HIDE_SUGGESTION}{}", suggestion.id),
            "Hide",
        );
    }
    if home.suggested_more && !state.suggestion_open {
        view.button(section, SHOW_ALL, "Show all");
    }
}

fn draw_routines_for_orb(view: &mut View, state: &State, panel: u32, orb: &Orb) {
    view.section_heading(panel, "routines", "Routines", None);
    if !orb.triggers.is_empty() {
        let list = view.list(panel, TRIGGERS, "Triggers");
        for (index, trigger) in orb.triggers.iter().enumerate() {
            let item = view.item(
                list,
                &format!("trigger-{index}"),
                &triggers::words(trigger),
                None,
            );
            let menu = view.menu(item, &format!("trigger-menu-{index}"), "Trigger options");
            view.menu_item(menu, &format!("{REMOVE_TRIGGER}{index}"), "Remove", true);
        }
    }
    let create = view.button(panel, CREATE_ROUTINE, "Create a routine");
    let menu = view.menu(create, "routine-menu", "Create a routine");
    for (label, schedule) in ROUTINE_PRESETS {
        view.menu_item(menu, &format!("{ROUTINE_PRESET}{schedule}"), label, true);
    }
    view.menu_item(
        menu,
        &format!("{ROUTINE_PRESET}event transcription.finished"),
        "When a meeting ends",
        true,
    );
    view.separator(menu, "routine-separator");
    view.menu_item(menu, ROUTINE_CUSTOM, "Custom\u{2026}", true);
    if state.routine_custom {
        view.editable(panel, ADD_TRIGGER, "Schedule", "", EditableStyle::Add, true);
    }
}

fn draw_activity(view: &mut View, panel: u32, orb: &Orb) {
    let runs = ai::orb_runs(&orb.id, RUNS_SHOWN).unwrap_or_default();
    if !runs.is_empty() {
        view.section_heading(panel, "activity", "Activity", None);
        let now = clock::now().instant;
        let list = view.list(panel, "orb-runs", "Runs");
        view.open_on_click(list);
        for run in &runs {
            let started = match run.started_by {
                OrbStart::You => "You",
                OrbStart::Schedule => "Schedule",
                OrbStart::Event => "Event",
            };
            let status = look::run_status(run.status, run.quiet);
            let detail = match look::ago(&run.started, &now) {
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
                && let Some(effort) = look::effort_named(&id)
            {
                change(state, |_| OrbChanges {
                    effort: Some(Some(effort)),
                    ..no_changes()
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

fn choose_model(state: &mut State, provider: &str, model: &str) {
    let models = ai::models().unwrap_or_default();
    let efforts: Vec<Effort> = models
        .iter()
        .find(|known| known.provider == provider && known.id == model)
        .map(|known| known.efforts.clone())
        .unwrap_or_default();
    change(state, |orb| OrbChanges {
        provider: Some(provider.to_owned()),
        model: Some(model.to_owned()),
        effort: orb
            .effort
            .filter(|effort| !efforts.contains(effort))
            .map(|_| None),
        ..no_changes()
    });
}

fn change(state: &mut State, changes: impl FnOnce(&Orb) -> OrbChanges) {
    let Ok(orbs) = look::custom_orbs() else {
        return;
    };
    let Some(orb) = page::open_orb(state, &orbs) else {
        return;
    };
    let was_running = orb.state != OrbState::Review;
    state.panel_notice = match ai::update_orb(&orb.id, &changes(&orb), &orb.revision) {
        Ok(changed) if was_running && changed.state == OrbState::Review => {
            ai::review_orb(&changed.id)
                .err()
                .map(|error| reason(&error))
        }
        Ok(_) => None,
        Err(plugin_sdk::Error::RevisionConflict(_)) => {
            Some("The Orb changed elsewhere. Showing the latest version.".to_owned())
        }
        Err(error) => Some(reason(&error)),
    };
}

pub(crate) fn start_suggestion(state: &mut State, id: &str) {
    state.panel_notice = None;
    match ai::start_suggestion(id) {
        Ok(run) => {
            state.home = false;
            state.orb = None;
            state.panel = false;
            state.runs.insert(run.chat.clone(), run.id.clone());
            state.run = Some(run.id);
        }
        Err(error) => state.panel_notice = Some(reason(&error)),
    }
}
