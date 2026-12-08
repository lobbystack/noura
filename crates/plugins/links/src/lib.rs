//! The Links plugin. Its page follows the note you're looking at and
//! shows the notes that link to it, the notes that name it without a
//! link, and the links it holds, as [`page`] lays them out. A row opens
//! its note with the link selected, and Link turns a mention into a link.
//! The page sits in the side panel as well as in a tab, and the command
//! Show backlinks opens it there.
//!
//! The plugin keeps nothing in files: what the page shows comes from the
//! workspace each time Noura draws it. Which sections are open lasts
//! while you look at one file.
//!
//! Build it with `crates/plugin-sdk/build-plugins.sh`, then install the
//! folder holding `plugin.toml` and the built `links_plugin.wasm`.

mod host;
mod page;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, MutexGuard},
};

use plugin_sdk::{Command, Error, Event, Node, Page, Plugin, TextRange, navigation};

use host::{Host, Noura};
use page::{Action, Links, PAGE, Problem, Section, Shown};

/// The palette command that shows the page in the side panel.
const SHOW_BACKLINKS: &str = "show-backlinks";

/// What the page shows, between calls.
struct State {
    /// The file the page showed last.
    file: Option<String>,
    /// Unlinked mentions is open, for `file`. Reading them searches every
    /// note, so they close again when you look at another file.
    unlinked_open: bool,
    /// The sections that show every row, for `file`.
    all: BTreeSet<Section>,
    /// Why the last Link failed, for `file`.
    problem: Option<Problem>,
    /// What the rows and buttons drawn last ask for, by node ID.
    actions: BTreeMap<String, Action>,
}

impl State {
    const fn new() -> Self {
        Self {
            file: None,
            unlinked_open: false,
            all: BTreeSet::new(),
            problem: None,
            actions: BTreeMap::new(),
        }
    }
}

static STATE: Mutex<State> = Mutex::new(State::new());

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|error| error.into_inner())
}

struct LinksPlugin;

impl Plugin for LinksPlugin {
    fn pages() -> Vec<Page> {
        vec![Page {
            id: PAGE.into(),
            title: "Links".into(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        draw(&Noura, &mut state())
    }

    fn handle_event(_page: String, event: Event) {
        handle(&Noura, &mut state(), &event);
    }

    fn commands() -> Vec<Command> {
        vec![Command {
            id: SHOW_BACKLINKS.into(),
            title: "Show backlinks".into(),
            palette: true,
            plugins: false,
        }]
    }

    fn run_command(id: String, _input: String) -> Result<String, String> {
        if id != SHOW_BACKLINKS {
            return Err(format!("Links has no command {id}."));
        }
        navigation::open_page_in_side_panel(PAGE)
            .map(|()| String::new())
            .map_err(|_| "Couldn't show the backlinks.".to_owned())
    }
}

/// The page's nodes for the file you're looking at, remembering what its
/// rows and buttons ask for.
fn draw(host: &impl Host, state: &mut State) -> Vec<Node> {
    let path = match host.active_file() {
        Ok(Some(path)) => path,
        other => {
            let drawn = if other.is_ok() {
                page::nothing_open()
            } else {
                page::failed()
            };
            state.file = None;
            state.actions = drawn.actions;
            return drawn.nodes;
        }
    };
    if state.file.as_deref() != Some(path.as_str()) {
        state.file = Some(path.clone());
        state.unlinked_open = false;
        state.all.clear();
        state.problem = None;
    }
    let links = Links {
        backlinks: host.backlinks(&path),
        outgoing: host.outgoing_links(&path),
        unlinked: state.unlinked_open.then(|| host.unlinked_mentions(&path)),
        path,
    };
    let shown = Shown {
        all: state.all.clone(),
        problem: state.problem.as_ref(),
    };
    let drawn = page::page(&links, &shown);
    state.actions = drawn.actions;
    drawn.nodes
}

/// Do what `event` asks for on the page drawn last.
fn handle(host: &impl Host, state: &mut State, event: &Event) {
    let Some(action) = page::action_for(&state.actions, event) else {
        return;
    };
    let range = |(start, end)| TextRange { start, end };
    match action {
        Action::Open { path, range: at } => {
            // A file that's gone shows a notice in the window.
            let _ = host.open_file(&path, at.map(range));
        }
        Action::Link {
            source,
            range: at,
            revision,
            target,
        } => {
            state.problem = match host.link_mention(&source, range(at), &revision, &target) {
                Ok(_) => None,
                Err(error) => Some(Problem {
                    path: source,
                    message: link_problem(&error).to_owned(),
                }),
            };
        }
        Action::ToggleUnlinked => {
            state.unlinked_open = !state.unlinked_open;
            state.all.remove(&Section::Unlinked);
            state.problem = None;
        }
        Action::ShowAll(section) => {
            state.all.insert(section);
        }
    }
}

/// Why Link failed, in one sentence.
fn link_problem(error: &Error) -> &'static str {
    match error {
        Error::RevisionConflict(_) => "The note changed. Try again.",
        Error::NotFound(_) => "The note isn't there anymore.",
        Error::CapabilityNotDeclared(_) => "Allow Links to change notes in Settings.",
        _ => "Couldn't link this mention.",
    }
}

plugin_sdk::export!(LinksPlugin);

#[cfg(test)]
mod tests;
