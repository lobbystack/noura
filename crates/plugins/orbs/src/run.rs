//! The run view: run bar with the Orb's pill, title, status, location chip
//! and Stop or Continue; the thread with one line per step and a composer
//! to reply; and the run panel with Browser, Plan, Files with Undo run,
//! and Sources.

use plugin_sdk::{
    ActivityState, Event, Icon, MessageAuthor, Node, Value, View,
    ai::{self, RunAuthor, StepIcon, StepState, ThreadItem},
    navigation::{self, Placement},
};

use crate::{State, look, page, reason};

const THREAD: &str = "run-thread";
const COMPOSER: &str = "run-composer";
const STOP: &str = "run-stop";
const CONTINUE: &str = "run-continue";
const UNDO: &str = "run-undo";
const PLAN_LIST: &str = "run-plan-list";
const FILES_LIST: &str = "run-files-list";
const SOURCES_LIST: &str = "run-sources-list";
const PANEL: &str = "run-panel";

pub(crate) fn render(state: &mut State, run: &str) -> Vec<Node> {
    let mut view = View::panel("orbs", Some("Orbs"));
    let shown = match ai::read_run_view(run) {
        Ok(shown) => shown,
        Err(error) => {
            view.text(View::ROOT, "run-problem", &reason(&error));
            return view.into_nodes();
        }
    };
    let orbs = look::custom_orbs().unwrap_or_default();
    let orb = orbs.iter().find(|orb| orb.id == shown.row.orb);
    let label = orb.map_or("Orbs", |orb| orb.title.as_str());
    let avatar = orb.map(look::avatar);
    if let Some(orb) = orb {
        state.home = false;
        state.orb = Some(orb.id.clone());
    }
    view.pill(View::ROOT, page::PILL, label, avatar, true);
    view.text(View::ROOT, "run-title", &shown.row.title);
    view.text(View::ROOT, "run-status", &shown.row.status_label);
    view.run_location(View::ROOT, "run-location", run);
    if shown.can_stop {
        view.button(View::ROOT, STOP, "Stop");
    }
    if shown.can_continue {
        view.button(View::ROOT, CONTINUE, "Continue");
    }
    if let Some(notice) = &state.notice {
        view.text(View::ROOT, "run-notice", notice);
    }
    let talk = view.conversation(View::ROOT, THREAD, label);
    for (index, item) in shown.thread.iter().enumerate() {
        match item {
            ThreadItem::Message(message) => {
                let author = match message.author {
                    RunAuthor::You => MessageAuthor::You,
                    RunAuthor::Orb => MessageAuthor::Other,
                };
                let who = if matches!(message.author, RunAuthor::You) {
                    "You"
                } else {
                    label
                };
                let node = view.message(talk, &message.id, author, who, &message.text);
                if let Some(detail) = &message.detail {
                    view.note(node, detail);
                }
                if let Some(warning) = &message.warning {
                    view.warn(node, warning);
                }
            }
            ThreadItem::Step(step) => {
                let state_word = match step.state {
                    StepState::Waiting => ActivityState::Waiting,
                    StepState::Running => ActivityState::Running,
                    StepState::Done => ActivityState::Done,
                    StepState::Failed => ActivityState::Failed,
                    StepState::Denied => ActivityState::Denied,
                    StepState::Stopped => ActivityState::Stopped,
                };
                let row = view.activity(talk, &step.id, &step.words, state_word);
                if let Some(note) = &step.note {
                    view.text(row, &format!("{}-note", step.id), note);
                }
                if !step.input.is_empty() {
                    view.markdown(row, &format!("{}-input", step.id), &code(&step.input));
                }
                if let Some(output) = &step.output {
                    view.markdown(row, &format!("{}-output", step.id), &code(output));
                }
            }
            ThreadItem::Line(line) => {
                view.text(talk, &format!("run-line-{index}"), line);
            }
            ThreadItem::RunCard(_) => {}
        }
    }
    view.composer(
        talk,
        COMPOSER,
        &format!("Message {label}"),
        &state.draft,
        "Send",
    );
    run_panel(&mut view, run, &shown);
    let _ = icon_for(StepIcon::Plugin);
    view.into_nodes()
}

fn run_panel(view: &mut View, run: &str, shown: &ai::RunView) {
    let panel = view.side_panel(PANEL, "Run", 400);
    if shown.has_browser {
        view.browser_pane(panel, "run-browser", run);
    }
    if !shown.plan.is_empty() {
        view.section_heading(panel, "run-plan-heading", "Plan", None);
        let done = shown
            .plan
            .iter()
            .filter(|item| matches!(item.state, ai::PlanState::Done))
            .count();
        view.text(
            panel,
            "run-plan-count",
            &format!("{done} of {}", shown.plan.len()),
        );
        let list = view.list(panel, PLAN_LIST, "Plan");
        for (index, item) in shown.plan.iter().enumerate() {
            let checked = matches!(item.state, ai::PlanState::Done);
            view.checkbox_item(list, &format!("plan-{index}"), &item.text, None, checked);
        }
    }
    let show_files = !shown.files.is_empty() || shown.can_undo || shown.undone;
    if show_files {
        view.section_heading(panel, "run-files-heading", "Files", None);
        if shown.can_undo {
            view.button(panel, UNDO, "Undo run");
        } else if shown.undone {
            view.text(panel, "run-undone", "Undone");
        }
        if shown.undone && !shown.kept.is_empty() {
            let (files, pronoun) = match shown.kept.as_slice() {
                [one] => (one.clone(), "it"),
                [rest @ .., last] => (format!("{} and {last}", rest.join(", ")), "they"),
                [] => return,
            };
            view.text(
                panel,
                "run-kept",
                &format!("Kept {files}: {pronoun} changed after the run."),
            );
        }
        let list = view.list(panel, FILES_LIST, "Files");
        view.open_on_click(list);
        for (index, file) in shown.files.iter().enumerate() {
            let kind = match file.kind {
                ai::ChangeKind::New => "New",
                ai::ChangeKind::Edited => "Edited",
                ai::ChangeKind::Deleted => "Deleted",
            };
            view.item(list, &format!("file-{index}"), &file.path, Some(kind));
        }
    }
    if !shown.sources.is_empty() {
        view.section_heading(panel, "run-sources-heading", "Sources", None);
        let list = view.list(panel, SOURCES_LIST, "Sources");
        view.open_on_click(list);
        for (index, source) in shown.sources.iter().enumerate() {
            view.item(
                list,
                &format!("source-{index}"),
                &source.title,
                Some(&source.host),
            );
        }
    }
}

fn code(text: &str) -> String {
    format!("```json\n{text}\n```")
}

fn icon_for(icon: StepIcon) -> Icon {
    match icon {
        StepIcon::Web | StepIcon::Browser => Icon::Folder,
        _ => Icon::Note,
    }
}

pub(crate) fn handle(state: &mut State, event: Event) {
    match event {
        Event::Pressed(node) if node == page::PILL => {
            state.run = None;
            state.panel = true;
            state.notice = None;
            state.panel_notice = None;
        }
        Event::Pressed(node) if node == STOP => {
            if let Some(run) = state.run.clone()
                && let Err(error) = ai::stop(&run)
            {
                state.notice = Some(reason(&error));
            }
        }
        Event::Pressed(node) if node == CONTINUE => {
            state.notice = None;
            page::go_on(state);
        }
        Event::Pressed(node) if node == UNDO => {
            if let Some(run) = state.run.clone() {
                state.notice = ai::undo_run(&run).err().map(|error| reason(&error));
            }
        }
        Event::Checked(check) if check.node == PLAN_LIST => {
            if let Some(run) = state.run.clone()
                && let Ok(shown) = ai::read_run_view(&run)
                && let Some(path) = shown.plan_path
                && let Err(error) = navigation::open_path(&path, Placement::Preview)
            {
                state.notice = Some(reason(&error));
            }
        }
        Event::Activated(target) if target.node == FILES_LIST => {
            if let Some(run) = state.run.clone()
                && let Ok(shown) = ai::read_run_view(&run)
                && let Some(index) = target
                    .item
                    .strip_prefix("file-")
                    .and_then(|index| index.parse::<usize>().ok())
                && let Some(file) = shown.files.get(index)
                && let Err(error) = navigation::open_path(&file.path, Placement::Preview)
            {
                state.notice = Some(reason(&error));
            }
        }
        Event::Activated(target) if target.node == SOURCES_LIST => {
            if let Some(run) = state.run.clone()
                && let Ok(shown) = ai::read_run_view(&run)
                && let Some(index) = target
                    .item
                    .strip_prefix("source-")
                    .and_then(|index| index.parse::<usize>().ok())
                && let Some(source) = shown.sources.get(index)
                && let Err(error) = navigation::open_url(&source.url)
            {
                state.notice = Some(reason(&error));
            }
        }
        Event::Submitted(submission) if submission.node == COMPOSER => {
            let message = submission
                .fields
                .into_iter()
                .find(|field| field.node == COMPOSER)
                .and_then(|field| match field.value {
                    Value::Multiline(text) => Some(text),
                    _ => None,
                })
                .unwrap_or_default();
            if !message.trim().is_empty() {
                page::send(state, message);
                if let Some(orb) = &state.orb
                    && let Some(run) = state.runs.get(orb).cloned()
                {
                    state.run = Some(run);
                }
            }
        }
        other => {
            crate::sidebar::handle(state, &other);
        }
    }
}
