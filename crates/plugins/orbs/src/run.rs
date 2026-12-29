//! The run view: run bar with the way back to the Orb, title, status, location chip
//! and Stop or Continue; the thread with one line per step and a composer
//! to reply; and the run panel with Browser, Plan, Files with Undo run,
//! and Sources.

use plugin_sdk::{
    ActivityState, Event, Icon, MessageAuthor, Node, View,
    ai::{self, RunAuthor, StepIcon, StepState, ThreadItem},
    buttons::Icon as ButtonIcon,
    locale::{self, Lang},
    navigation::{self, Placement},
};

use crate::{State, look, page, reason};

/// Goes back to the Orb.
const BACK: &str = "run-back";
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
    let run = &follow(state, run);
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
    if let Some(orb) = orb {
        state.orb = Some(orb.id.clone());
    }
    view.icon_button(View::ROOT, BACK, label, ButtonIcon::Previous);
    view.text(View::ROOT, "run-title", &shown.row.title);
    // Where it works, on the line under this, says that it does.
    if !page::away(&shown) || ai::read_run(run).is_err() {
        view.text(View::ROOT, "run-status", &shown.row.status_label);
    }
    view.run_location(View::ROOT, "run-location", run);
    let lang = locale::lang();
    if shown.can_stop {
        view.button(View::ROOT, STOP, lang.pick("Stop", "Arrêter", "Detener"));
    }
    let unconnected = ai::providers().is_ok_and(|providers| providers.is_empty());
    // Without a provider, the message box offers to connect one instead.
    if shown.can_continue && !unconnected {
        view.button(
            View::ROOT,
            CONTINUE,
            lang.pick("Continue", "Continuer", "Continuar"),
        );
    }
    if let Some(notice) = &state.notice {
        view.text(View::ROOT, "run-notice", notice);
    }
    let talk = view.conversation(View::ROOT, THREAD, label);
    let pending = ai::pending_messages(&shown.row.thread).unwrap_or_default();
    if shown.can_stop && !pending.is_empty() {
        state.follows = Some((run.clone(), shown.row.thread.clone()));
    }
    for (index, item) in shown.thread.iter().enumerate() {
        match item {
            ThreadItem::Message(message) => {
                let author = match message.author {
                    RunAuthor::You => MessageAuthor::You,
                    RunAuthor::Orb => MessageAuthor::Other,
                };
                let who = if matches!(message.author, RunAuthor::You) {
                    lang.pick("You", "Vous", "Tú")
                } else {
                    label
                };
                let node = view.message(talk, &message.id, author, who, &message.text);
                if let Some(detail) = &message.detail {
                    view.note(node, detail);
                } else if pending.contains(&message.id) {
                    view.note(node, page::pending_note(lang));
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
    let placeholder = match lang {
        Lang::En => format!("Message {label}"),
        Lang::Fr => format!("Écrire à {label}"),
        Lang::Es => format!("Escribir a {label}"),
    };
    let box_id = page::composer_id(COMPOSER, &shown.row.orb);
    if let Some(orb) = orb {
        page::attach(orb, &box_id);
    }
    let composer = view.composer(
        talk,
        &box_id,
        if unconnected {
            page::unconnected()
        } else {
            &placeholder
        },
        state.drafts.get(&shown.row.orb).map_or("", String::as_str),
        lang.pick("Send", "Envoyer", "Enviar"),
    );
    if unconnected {
        page::connect_button(&mut view, composer);
    }
    run_panel(&mut view, run, &shown);
    let _ = icon_for(StepIcon::Plugin);
    view.into_nodes()
}

/// The run to show in place of `run`: once it ends before it read what you
/// sent it, the one that answers that.
fn follow(state: &mut State, run: &str) -> String {
    let shown = run.to_owned();
    let Some((_, chat)) = state.follows.clone().filter(|(known, _)| known == run) else {
        return shown;
    };
    // What waits comes before how the run stands: one that still works once
    // nothing waits took it all itself.
    let waits = ai::pending_messages(&chat).is_ok_and(|waiting| !waiting.is_empty());
    let Ok(view) = ai::read_run_view(run) else {
        return shown;
    };
    if waits {
        return shown;
    }
    if view.can_stop {
        state.follows = None;
        return shown;
    }
    // The next run takes the message a moment before the chat lists it.
    let next = ai::chat_runs(&chat)
        .ok()
        .and_then(|runs| runs.into_iter().next_back())
        .filter(|next| next.id != run);
    let Some(next) = next else {
        return shown;
    };
    state.follows = None;
    state.run = Some(next.id.clone());
    next.id
}

fn run_panel(view: &mut View, run: &str, shown: &ai::RunView) {
    let show_files = !shown.files.is_empty() || shown.can_undo || shown.undone;
    if !shown.has_browser && shown.plan.is_empty() && !show_files && shown.sources.is_empty() {
        return;
    }
    let lang = locale::lang();
    let panel = view.side_panel(PANEL, lang.pick("Run", "Exécution", "Ejecución"), 400);
    if shown.has_browser {
        view.browser_pane(panel, "run-browser", run);
    }
    if !shown.plan.is_empty() {
        let plan_label = lang.pick("Plan", "Plan", "Plan");
        view.section_heading(panel, "run-plan-heading", plan_label, None);
        let done = shown
            .plan
            .iter()
            .filter(|item| matches!(item.state, ai::PlanState::Done))
            .count();
        let count_text = match lang {
            Lang::En => format!("{done} of {}", shown.plan.len()),
            Lang::Fr => format!("{done} sur {}", shown.plan.len()),
            Lang::Es => format!("{done} de {}", shown.plan.len()),
        };
        view.text(panel, "run-plan-count", &count_text);
        let list = view.list(panel, PLAN_LIST, plan_label);
        for (index, item) in shown.plan.iter().enumerate() {
            let checked = matches!(item.state, ai::PlanState::Done);
            view.checkbox_item(list, &format!("plan-{index}"), &item.text, None, checked);
        }
    }
    if show_files {
        let files_label = lang.pick("Files", "Fichiers", "Archivos");
        view.section_heading(panel, "run-files-heading", files_label, None);
        if shown.can_undo {
            view.button(
                panel,
                UNDO,
                lang.pick(
                    "Undo run",
                    "Défaire les modifications",
                    "Deshacer ejecución",
                ),
            );
        } else if shown.undone {
            view.text(
                panel,
                "run-undone",
                lang.pick("Undone", "Modifications défaites", "Deshecho"),
            );
        }
        if shown.undone && !shown.kept.is_empty() {
            let kept = match lang {
                Lang::En => {
                    let (files, pronoun) = match shown.kept.as_slice() {
                        [one] => (one.clone(), "it"),
                        [rest @ .., last] => (format!("{} and {last}", rest.join(", ")), "they"),
                        [] => return,
                    };
                    format!("Kept {files}: {pronoun} changed after the run.")
                }
                Lang::Fr => {
                    let (files, note) = match shown.kept.as_slice() {
                        [one] => (one.clone(), "il a été modifié après l'exécution"),
                        [rest @ .., last] => (
                            format!("{} et {last}", rest.join(", ")),
                            "ils ont été modifiés après l'exécution",
                        ),
                        [] => return,
                    };
                    format!("Conservé : {files} ({note}).")
                }
                Lang::Es => {
                    let (files, note) = match shown.kept.as_slice() {
                        [one] => (one.clone(), "cambió después de la ejecución"),
                        [rest @ .., last] => (
                            format!("{} y {last}", rest.join(", ")),
                            "cambiaron después de la ejecución",
                        ),
                        [] => return,
                    };
                    format!("Conservado: {files} ({note}).")
                }
            };
            view.text(panel, "run-kept", &kept);
        }
        let list = view.list(panel, FILES_LIST, files_label);
        view.open_on_click(list);
        for (index, file) in shown.files.iter().enumerate() {
            let kind = match file.kind {
                ai::ChangeKind::New => lang.pick("New", "Nouveau", "Nuevo"),
                ai::ChangeKind::Edited => lang.pick("Edited", "Modifié", "Editado"),
                ai::ChangeKind::Deleted => lang.pick("Deleted", "Supprimé", "Eliminado"),
            };
            view.item(list, &format!("file-{index}"), &file.path, Some(kind));
        }
    }
    if !shown.sources.is_empty() {
        let sources_label = lang.pick("Sources", "Sources", "Fuentes");
        view.section_heading(panel, "run-sources-heading", sources_label, None);
        let list = view.list(panel, SOURCES_LIST, sources_label);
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
        Event::Pressed(node) if node == BACK => {
            state.run = None;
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
        Event::Pressed(node) if node == page::OTHER_PROVIDERS => page::connect(state),
        Event::Submitted(submission) if page::is_composer(&submission.node, COMPOSER) => {
            let message = page::written(submission, COMPOSER);
            let orb = state.orb.as_deref().unwrap_or_default();
            if page::says_something(&message, orb) {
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
