//! Orbs Home: the page's title, a box to start a run of any Orb, then the
//! runs under way and those that ended this week. Before the workspace's
//! first run it shows the default Orb's avatar over the box instead, and
//! without a provider a card to choose a model takes the box's place.
//! Noura says how each run stands and what it does; the page only lays
//! the rows out.

use plugin_sdk::{
    ActivityState, Event, LinkRow, Node, View,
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
const PLACE_CHIP: &str = "home-place";
const REPEAT: &str = "home-repeat";
const CHATGPT: &str = "home-chatgpt";
const OTHER_PROVIDERS: &str = "home-other-providers";
const DONE: &str = "home-done";
/// A run's row: this, then the run's ID.
const RUN_ROW: &str = "home-run-";

/// What Repeat offers. Its schedules arrive with Scheduled.
const REPEATS: [&str; 4] = [
    "Every day at 9:00",
    "Weekdays at 9:00",
    "Mondays at 9:00",
    "Custom\u{2026}",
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

pub(crate) fn render(state: &State) -> Vec<Node> {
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
    }
    if let Some(notice) = &state.home_notice {
        view.text(column, "home-notice", notice);
    }
    // Noura draws Waiting for you and answers its buttons itself. It draws
    // nothing while nothing waits, as before the first run.
    view.waiting(column, "home-waiting");
    // Scheduled and Suggested join below Running once Noura lists them.
    // Before the first run, Home shows Suggested alone.
    if home.first_run {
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
    let places: Vec<(&str, &str)> = home
        .places
        .iter()
        .map(|place| (place.id.as_str(), place.name.as_str()))
        .collect();
    if let Some((here, _)) = places.first() {
        view.choice_input(composer, PLACE_CHIP, "Where it runs", &places, Some(here));
    }
    let repeat = view.button(composer, REPEAT, "Repeat");
    let menu = view.menu(repeat, "home-repeat-menu", "Repeat");
    for (index, words) in REPEATS.iter().enumerate() {
        view.menu_item(menu, &format!("home-repeat-{index}"), words, false);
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
            let mut place = None;
            for field in &submission.fields {
                match (&field.value, field.node.as_str()) {
                    (plugin_sdk::Value::Multiline(text), COMPOSER) => message.clone_from(text),
                    (plugin_sdk::Value::Choice(Some(chosen)), ORB_CHIP) => {
                        orb = Some(chosen.clone());
                    }
                    (plugin_sdk::Value::Choice(Some(chosen)), PLACE_CHIP) => {
                        place = Some(chosen.clone());
                    }
                    _ => {}
                }
            }
            start(state, orb, place, message);
        }
        Event::Changed(field) if field.node == ORB_CHIP => {
            if let plugin_sdk::Value::Choice(Some(chosen)) = &field.value {
                state.home_orb = Some(chosen.clone());
            }
        }
        // Only this device takes runs yet.
        Event::Changed(field) if field.node == PLACE_CHIP => {}
        Event::Pressed(node) if node == DONE => state.done_open = !state.done_open,
        Event::Pressed(node) if node == CHATGPT => {
            state.home_notice = ai::sign_in_with_chatgpt().err().map(|error| reason(&error));
        }
        Event::Pressed(node) if node == OTHER_PROVIDERS => {
            state.home_notice = navigation::open_settings(SettingsSection::Ai)
                .err()
                .map(|error| reason(&error));
        }
        Event::Pressed(node) if node.starts_with(RUN_ROW) => {
            open_run(state, &node[RUN_ROW.len()..]);
        }
        _ => return false,
    }
    true
}

/// Start a run of `orb`, or the default Orb, at `place`, or this device,
/// with `message`, and open its thread. A message that doesn't go out
/// stays in the box.
fn start(state: &mut State, orb: Option<String>, place: Option<String>, message: String) {
    if message.trim().is_empty() {
        return;
    }
    state.home_notice = None;
    let home = ai::home().ok();
    let place = place
        .or_else(|| {
            home.as_ref()
                .and_then(|home| home.places.first())
                .map(|place| place.id.clone())
        })
        .unwrap_or_default();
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
                state.runs.insert(run.chat.clone(), run.id);
            } else {
                state.orb = Some(orb.clone());
                state.runs.insert(orb, run.id);
            }
        }
        Err(error) => {
            state.home_notice = Some(reason(&error));
            state.home_draft = message;
        }
    }
}

/// Open the thread that holds the run `id`.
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
    if row.orb == look::DEFAULT_ORB {
        state.orb = None;
        state.chat = Some(row.thread.clone());
        state.new_chat = false;
    } else {
        state.orb = Some(row.orb.clone());
    }
}
