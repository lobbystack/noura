//! Orbs Home: the page's title, a box to start a run of any Orb, then the
//! runs under way, scheduled runs, suggestions and those that ended this
//! week. Before the workspace's first run it shows the default Orb's
//! avatar over the box instead, and without a provider a card to choose a
//! model takes the box's place. Noura says how each run stands, what it
//! does, where it runs and when a schedule next fires; the page only lays
//! the rows out.

use plugin_sdk::{
    ActivityState, Event, LinkRow, Node, Value, View,
    ai::{self, Orb, OrbRunStatus, OrbsHome, RunRow},
    clock,
    navigation::{self, SettingsSection},
};

use crate::{State, look, reason};

/// The widest Home's column runs, as the Inbox's.
const COLUMN_WIDTH: u32 = 640;

/// The node IDs events name.
const COMPOSER: &str = "home-composer";
const ORB_CHIP: &str = "home-orb";
const REPEAT: &str = "home-repeat";
const REPEAT_DAILY: &str = "home-repeat-daily";
const REPEAT_WEEKDAYS: &str = "home-repeat-weekdays";
const REPEAT_MONDAYS: &str = "home-repeat-mondays";
const REPEAT_CUSTOM: &str = "home-repeat-custom";
const REPEAT_FIELD: &str = "home-repeat-field";
const CHATGPT: &str = "home-chatgpt";
const OTHER_PROVIDERS: &str = "home-other-providers";
const DONE: &str = "home-done";
const SCHEDULED: &str = "home-scheduled";
const SCHEDULE_EDIT: &str = "home-schedule-edit";
const SUGGESTED: &str = "home-suggested";
const SHOW_ALL: &str = "home-suggestions-more";
const START_SUGGESTION: &str = "suggestion-start:";
const HIDE_SUGGESTION: &str = "suggestion-hide:";
const RUN_NOW: &str = "schedule-run-now:";
const PAUSE_ORB: &str = "schedule-pause:";
const EDIT_SCHEDULE: &str = "schedule-edit:";
/// A run's row: this, then the run's ID.
const RUN_ROW: &str = "home-run-";

/// What Repeat offers, with the schedule each picks: the first three are
/// fixed, and Custom takes typed words.
const REPEATS: [(&str, &str, &str); 3] = [
    ("Every day at 9:00", "every day at 9:00", REPEAT_DAILY),
    ("Weekdays at 9:00", "every weekday at 9:00", REPEAT_WEEKDAYS),
    ("Mondays at 9:00", "every Monday at 9:00", REPEAT_MONDAYS),
];

/// The Orb the box starts a run of: the one you picked while it's still
/// there, or the default Orb, which `orbs` lists first.
fn picked(state: &State, orbs: &[Orb]) -> Orb {
    state
        .home_orb
        .as_ref()
        .and_then(|id| orbs.iter().find(|orb| &orb.id == id))
        .or_else(|| orbs.first())
        .cloned()
        .unwrap_or_else(look::default_orb)
}

pub(crate) fn render(state: &mut State) -> Vec<Node> {
    let _ = ai::suggestions_due();
    let mut view = View::panel("ai", Some("Orbs"));
    let home = match ai::home() {
        Ok(home) => home,
        Err(error) => {
            view.text(View::ROOT, "home-problem", &reason(&error));
            return view.into_nodes();
        }
    };
    let orbs = ai::orbs().unwrap_or_else(|_| vec![look::default_orb()]);
    let column = view.column(View::ROOT, "home", COLUMN_WIDTH);
    if home.first_run {
        let default = orbs.first().cloned().unwrap_or_else(look::default_orb);
        view.large_avatar(column, "home-avatar", look::avatar(&default));
    } else {
        view.page_heading(column, "home-title", "Orbs", None, None);
    }
    if home.needs_provider {
        let card = view.empty_state(column, "home-choose-model", "Choose a model", None, None);
        view.button(card, CHATGPT, "Continue with ChatGPT");
        view.button(card, OTHER_PROVIDERS, "Other providers");
    } else {
        composer(&mut view, column, state, &home, &orbs);
        if state.repeat_custom {
            view.editable(
                column,
                REPEAT_FIELD,
                "Repeat",
                "",
                plugin_sdk::EditableStyle::Add,
                true,
            );
        }
    }
    if let Some(notice) = &state.home_notice {
        view.text(column, "home-notice", notice);
    }
    if let Some(problem) = &home.suggestion_problem {
        view.text(column, "home-suggestions-problem", problem);
    }
    // Noura draws Waiting for you and answers its buttons itself. It draws
    // nothing while nothing waits, as before the first run.
    view.waiting(column, "home-waiting");
    // Before the first run, Home shows Suggested alone.
    if home.first_run {
        suggested(&mut view, column, state, &home);
        return view.into_nodes();
    }
    let now = Some(clock::now().instant);
    if !home.running.is_empty() {
        let count = u32::try_from(home.running.len()).ok();
        let section = view.section(column, "home-running", "Running", count, None);
        for row in &home.running {
            let detail = now
                .as_deref()
                .and_then(|now| look::lasted(&row.started, now));
            run_row(&mut view, section, row, row.step.clone(), detail);
        }
    }
    if !home.scheduled.is_empty() {
        scheduled(&mut view, column, state, &home, &orbs);
    }
    suggested(&mut view, column, state, &home);
    if !home.done.is_empty() {
        let count = u32::try_from(home.done.len()).ok();
        let section = view.section(column, DONE, "Done", count, Some(state.done_open));
        if state.done_open {
            for row in &home.done {
                let ended = row.finished.as_deref().unwrap_or(&row.started);
                let detail = now.as_deref().and_then(|now| look::ago(ended, now));
                run_row(&mut view, section, row, Some(ending(row)), detail);
            }
        }
    }
    view.into_nodes()
}

/// The box that starts a run, with its Orb, where it runs and Repeat.
fn composer(view: &mut View, column: u32, state: &State, home: &OrbsHome, orbs: &[Orb]) {
    let orb = picked(state, orbs);
    let composer = view.composer(
        column,
        COMPOSER,
        &format!("What should {} do?", orb.title),
        &state.home_draft,
        "Start",
    );
    let choices: Vec<(&str, &str)> = orbs
        .iter()
        .map(|orb| (orb.id.as_str(), orb.title.as_str()))
        .collect();
    view.choice_input(composer, ORB_CHIP, "Orb", &choices, Some(&orb.id));
    // Noura draws the location chip and Move menu; the plugin only places
    // it.
    view.composer_location(composer, "home-location");
    let repeat = view.button(composer, REPEAT, "Repeat");
    let menu = view.menu(repeat, "home-repeat-menu", "Repeat");
    for (words, _, id) in REPEATS {
        view.menu_item(menu, id, words, true);
    }
    view.menu_item(menu, REPEAT_CUSTOM, "Custom\u{2026}", true);
    let _ = home;
}

/// Home's Scheduled section: each schedule trigger by next time, with a
/// menu for Run now, Pause and Edit schedule.
fn scheduled(view: &mut View, column: u32, state: &State, home: &OrbsHome, orbs: &[Orb]) {
    let count = u32::try_from(home.scheduled.len()).ok();
    let section = view.section(column, SCHEDULED, "Scheduled", count, None);
    let list = view.list(section, "home-scheduled-rows", "Scheduled");
    view.open_on_click(list);
    for (index, row) in home.scheduled.iter().enumerate() {
        let orb = orbs.iter().find(|orb| orb.id == row.orb);
        let name = orb.map_or(row.orb.as_str(), |orb| orb.title.as_str());
        let detail = format!("{} \u{b7} {}", row.words, row.next_day);
        let item = view.item(list, &format!("schedule-{index}"), name, Some(&detail));
        if let Some(orb) = orb {
            view.avatar(item, look::avatar(orb));
        }
        let menu = view.menu(item, &format!("schedule-menu-{index}"), "Schedule options");
        let encoded = format!("{}:{}", row.orb, row.trigger);
        view.menu_item(menu, &format!("{RUN_NOW}{encoded}"), "Run now", true);
        view.menu_item(menu, &format!("{PAUSE_ORB}{encoded}"), "Pause", !row.paused);
        view.menu_item(
            menu,
            &format!("{EDIT_SCHEDULE}{encoded}"),
            "Edit schedule",
            true,
        );
    }
    if let Some((orb_id, trigger)) = &state.schedule_edit {
        let orb = orbs.iter().find(|orb| &orb.id == orb_id);
        let value = orb
            .and_then(|orb| {
                orb.triggers
                    .iter()
                    .find(|known| known.starts_with("schedule "))
            })
            .map(|_| {
                home.scheduled
                    .iter()
                    .find(|row| &row.orb == orb_id && &row.trigger == trigger)
                    .map(|row| row.words.clone())
                    .unwrap_or_else(|| trigger.clone())
            })
            .unwrap_or_else(|| trigger.clone());
        view.editable(
            section,
            SCHEDULE_EDIT,
            "Schedule",
            &value,
            plugin_sdk::EditableStyle::Line,
            true,
        );
    }
}

/// Home's Suggested section: up to three suggestions, or all of them
/// after Show all, each with Start and Hide.
fn suggested(view: &mut View, column: u32, state: &State, home: &OrbsHome) {
    let all = if state.suggestion_open {
        ai::suggestions().unwrap_or_default()
    } else {
        home.suggested.clone()
    };
    if all.is_empty() {
        return;
    }
    let count = u32::try_from(all.len()).ok();
    let section = view.section(column, SUGGESTED, "Suggested", count, None);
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

/// How a finished run ended, and how many files it changed.
fn ending(row: &RunRow) -> String {
    match row.changed_files {
        0 => row.status_label.clone(),
        1 => format!("{} \u{b7} 1 file", row.status_label),
        files => format!("{} \u{b7} {files} files", row.status_label),
    }
}

/// The row of the run `row` in `section`, with `subtitle` under its title
/// and `detail` at its end.
fn run_row(
    view: &mut View,
    section: u32,
    row: &RunRow,
    subtitle: Option<String>,
    detail: Option<String>,
) {
    let state = match row.status {
        OrbRunStatus::Running => ActivityState::Running,
        OrbRunStatus::Succeeded => ActivityState::Done,
        OrbRunStatus::Failed => ActivityState::Failed,
        OrbRunStatus::Interrupted | OrbRunStatus::Cancelled => ActivityState::Stopped,
    };
    view.link_row(
        section,
        &format!("{RUN_ROW}{}", row.id),
        LinkRow {
            title: row.title.clone(),
            subtitle,
            state: Some(state),
            chip: row.place.as_ref().map(|place| place.name.clone()),
            detail,
        },
    );
}

/// Handle `event` when it's Home's, and say whether it was.
pub(crate) fn handle(state: &mut State, event: &Event) -> bool {
    match event {
        Event::Submitted(submission) if submission.node == COMPOSER => {
            let mut message = String::new();
            let mut orb = state.home_orb.clone();
            for field in &submission.fields {
                match (&field.value, field.node.as_str()) {
                    (Value::Multiline(text), COMPOSER) => message.clone_from(text),
                    (Value::Choice(Some(chosen)), ORB_CHIP) => orb = Some(chosen.clone()),
                    _ => {}
                }
            }
            if let Some(schedule) = state.repeat.clone() {
                repeat(state, orb, message, schedule);
            } else {
                start(state, orb, None, message);
            }
        }
        Event::Changed(field) if field.node == ORB_CHIP => {
            if let Value::Choice(Some(chosen)) = &field.value {
                state.home_orb = Some(chosen.clone());
            }
        }
        Event::Changed(field) if field.node == REPEAT_FIELD => {
            if let Value::Text(words) = &field.value {
                state.repeat = Some(words.trim().to_owned());
                state.repeat_custom = false;
            }
        }
        Event::Changed(field) if field.node == SCHEDULE_EDIT => {
            if let Value::Text(text) = &field.value {
                edit_schedule(state, text.trim());
            }
        }
        Event::Pressed(node) if node == DONE => state.done_open = !state.done_open,
        Event::Chosen(node) | Event::Pressed(node) if node == REPEAT_DAILY => {
            state.repeat = Some("every day at 9:00".to_owned());
            state.repeat_custom = false;
        }
        Event::Chosen(node) | Event::Pressed(node) if node == REPEAT_WEEKDAYS => {
            state.repeat = Some("every weekday at 9:00".to_owned());
            state.repeat_custom = false;
        }
        Event::Chosen(node) | Event::Pressed(node) if node == REPEAT_MONDAYS => {
            state.repeat = Some("every Monday at 9:00".to_owned());
            state.repeat_custom = false;
        }
        Event::Chosen(node) | Event::Pressed(node) if node == REPEAT_CUSTOM => {
            state.repeat_custom = true;
            state.repeat = None;
        }
        Event::Pressed(node) if node == CHATGPT => {
            state.home_notice = ai::sign_in_with_chatgpt().err().map(|error| reason(&error));
        }
        Event::Pressed(node) if node == OTHER_PROVIDERS => {
            state.home_notice = navigation::open_settings(SettingsSection::Ai)
                .err()
                .map(|error| reason(&error));
        }
        Event::Pressed(node) if node == SHOW_ALL => state.suggestion_open = true,
        Event::Pressed(node) if node.starts_with(START_SUGGESTION) => {
            start_suggestion(state, &node[START_SUGGESTION.len()..]);
        }
        Event::Pressed(node) if node.starts_with(HIDE_SUGGESTION) => {
            state.home_notice = ai::hide_suggestion(&node[HIDE_SUGGESTION.len()..])
                .err()
                .map(|error| reason(&error));
        }
        Event::Chosen(node) | Event::Pressed(node) if node.starts_with(RUN_NOW) => {
            if let Some((orb, _)) = split_schedule(&node[RUN_NOW.len()..]) {
                match ai::run_orb(&orb) {
                    Ok(run) => {
                        state.home = false;
                        state.notice = None;
                        state.orb = (orb != look::DEFAULT_ORB).then_some(orb.clone());
                        state.runs.insert(orb, run.id.clone());
                        state.run = Some(run.id);
                    }
                    Err(error) => state.home_notice = Some(reason(&error)),
                }
            }
        }
        Event::Chosen(node) | Event::Pressed(node) if node.starts_with(PAUSE_ORB) => {
            if let Some((orb, _)) = split_schedule(&node[PAUSE_ORB.len()..]) {
                let orbs = ai::orbs().unwrap_or_default();
                if let Some(known) = orbs.iter().find(|known| known.id == orb) {
                    let paused = !matches!(known.state, ai::OrbState::Paused);
                    state.home_notice = ai::set_orb_paused(&orb, paused, &known.revision)
                        .err()
                        .map(|error| reason(&error));
                }
            }
        }
        Event::Chosen(node) | Event::Pressed(node) if node.starts_with(EDIT_SCHEDULE) => {
            if let Some(parts) = split_schedule(&node[EDIT_SCHEDULE.len()..]) {
                state.schedule_edit = Some(parts);
            }
        }
        Event::Pressed(node) if node.starts_with(RUN_ROW) => {
            open_run(state, &node[RUN_ROW.len()..]);
        }
        Event::Selected(target) | Event::Activated(target)
            if target.node == "home-scheduled-rows" =>
        {
            let id = target.item.strip_prefix("schedule-");
            if let Some(row) = id.and_then(|index| {
                index
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| ai::home().ok()?.scheduled.get(index).cloned())
            }) {
                open_orb(state, &row.orb);
            }
        }
        _ => return false,
    }
    true
}

fn split_schedule(encoded: &str) -> Option<(String, String)> {
    let (orb, trigger) = encoded.split_once(':')?;
    (!orb.is_empty()).then(|| (orb.to_owned(), trigger.to_owned()))
}

/// Open the Orb `id`'s thread from a Scheduled row.
fn open_orb(state: &mut State, id: &str) {
    state.home = false;
    state.notice = None;
    state.run = None;
    if id == look::DEFAULT_ORB {
        state.orb = None;
        state.chat = ai::chats()
            .ok()
            .and_then(|chats| chats.into_iter().find(|chat| chat.orb.is_none()))
            .map(|chat| chat.id);
        state.new_chat = state.chat.is_none();
    } else {
        state.orb = Some(id.to_owned());
    }
}

fn edit_schedule(state: &mut State, words: &str) {
    let Some((orb_id, old_trigger)) = state.schedule_edit.clone() else {
        return;
    };
    if words.is_empty() {
        state.schedule_edit = None;
        return;
    }
    let orbs = ai::orbs().unwrap_or_default();
    let Some(orb) = orbs.iter().find(|orb| orb.id == orb_id) else {
        state.schedule_edit = None;
        return;
    };
    let triggers: Vec<String> = orb
        .triggers
        .iter()
        .map(|trigger| {
            if trigger == &old_trigger {
                words.to_owned()
            } else {
                trigger.clone()
            }
        })
        .collect();
    let changes = ai::OrbChanges {
        title: None,
        instructions: None,
        avatar: None,
        color: None,
        provider: None,
        model: None,
        effort: None,
        tools: None,
        triggers: Some(triggers),
    };
    state.home_notice = match ai::update_orb(&orb_id, &changes, &orb.revision) {
        Ok(_) => {
            state.schedule_edit = None;
            None
        }
        Err(error) => Some(reason(&error)),
    };
}

/// Start a run of `orb`, or the default Orb, with `message`, and open its
/// run view. A message that doesn't go out stays in the box.
fn start(state: &mut State, orb: Option<String>, place: Option<String>, message: String) {
    if message.trim().is_empty() {
        return;
    }
    state.home_notice = None;
    let place = place
        .or_else(|| ai::home().ok().map(|home| home.composer_place.id))
        .unwrap_or_else(|| "this-device".to_owned());
    let orb = orb.unwrap_or_else(|| look::DEFAULT_ORB.to_owned());
    match ai::start_run(&orb, &message, &place) {
        Ok(run) => {
            state.home_draft.clear();
            if !run.message_written {
                state.unsent.insert(run.id.clone(), message);
            }
            state.home = false;
            state.notice = None;
            state.panel_notice = None;
            if orb == look::DEFAULT_ORB {
                state.orb = None;
                state.chat = Some(run.chat.clone());
                state.new_chat = false;
                state.runs.insert(run.chat.clone(), run.id.clone());
            } else {
                state.orb = Some(orb.clone());
                state.runs.insert(orb, run.id.clone());
            }
            state.run = Some(run.id);
        }
        Err(error) => {
            state.home_notice = Some(reason(&error));
            state.home_draft = message;
        }
    }
}

/// Make an Orb from Home's request and schedule with Repeat. Nothing new
/// is selected and no run starts now.
fn repeat(state: &mut State, orb: Option<String>, message: String, schedule: String) {
    if message.trim().is_empty() {
        return;
    }
    state.home_notice = None;
    let request = message.trim().to_owned();
    match ai::create_orb_from_request(&request, &schedule) {
        Ok(_) => {
            state.home_draft.clear();
            state.repeat = None;
            state.repeat_custom = false;
            state.home_orb = orb;
            state.notice = None;
        }
        Err(error) => {
            state.home_notice = Some(reason(&error));
            state.home_draft = message;
        }
    }
}

/// Run the default Orb on suggestion `id` and open its run view.
fn start_suggestion(state: &mut State, id: &str) {
    state.home_notice = None;
    match ai::start_suggestion(id) {
        Ok(run) => {
            state.home = false;
            state.orb = None;
            state.chat = Some(run.chat.clone());
            state.new_chat = false;
            state.runs.insert(run.chat.clone(), run.id.clone());
            state.run = Some(run.id);
        }
        Err(error) => state.home_notice = Some(reason(&error)),
    }
}

/// Open the run `id` in the run view.
fn open_run(state: &mut State, id: &str) {
    let Ok(home) = ai::home() else {
        return;
    };
    let Some(row) = home
        .running
        .iter()
        .chain(&home.done)
        .find(|row| row.id == id)
    else {
        return;
    };
    state.home = false;
    state.notice = None;
    state.run = Some(row.id.clone());
    if row.orb == look::DEFAULT_ORB {
        state.orb = None;
        state.chat = Some(row.thread.clone());
        state.new_chat = false;
    } else {
        state.orb = Some(row.orb.clone());
    }
}
