//! The Orbs plugin. It registers the `orb` and `orb-run` object types and
//! adds the Orbs page for autonomous agents that run on schedules or
//! workspace events. With no custom Orbs yet, the page opens on a Create
//! your first Orb empty state. Once Orbs exist, the sidebar lists Home
//! (Waiting for you, Running, Scheduled, Suggested, Activity), every
//! custom Orb, and New orb.
//!
//! Build it with `crates/plugin-sdk/build-plugins.sh`, then install the
//! folder holding `plugin.toml` and the built `orbs_plugin.wasm`.

mod failures;
mod look;
mod page;
mod panel;
mod run;
mod schemas;
mod sidebar;
mod sources;
mod triggers;

use std::{collections::BTreeMap, sync::Mutex};

use plugin_sdk::{Command, Error, Event, KernelEvent, Node, ObjectType, Page, Plugin, navigation};

use schemas::{ORB, ORB_RUN, ORB_RUN_SCHEMA, ORB_SCHEMA};

/// The Orbs page.
const PAGE: &str = "orbs";

/// What the Orbs page remembers between calls.
struct State {
    /// Whether Home is shown (when custom Orbs exist and no specific Orb is
    /// picked).
    home: bool,
    /// The custom Orb the page shows, if one is picked.
    orb: Option<String>,
    /// Whether the Orb's side panel shows.
    panel: bool,
    /// Whether the custom Orb's panel shows the custom routine schedule field.
    routine_custom: bool,
    /// The run of the last message sent to each Orb, by Orb ID.
    runs: BTreeMap<String, String>,
    /// Text restored to the message box after a send didn't go out.
    draft: String,
    /// Messages Noura hasn't written yet, by run ID, restored if the run
    /// ends before writing them.
    unsent: BTreeMap<String, String>,
    /// Why the last action in the thread failed.
    notice: Option<String>,
    /// Why the last change in the side panel failed.
    panel_notice: Option<String>,
    /// The Orb being renamed in the sidebar and its revision.
    renaming_orb: Option<(String, String)>,
    /// The sidebar shows a field to name a new Orb.
    naming: bool,
    /// Why the last Orb creation or sidebar action failed.
    sidebar_notice: Option<String>,
    /// Choices of the pending question, by button node ID.
    choices: BTreeMap<String, String>,
    /// The run opened in the run view, if any.
    run: Option<String>,
    /// Whether the Suggested section shows every suggestion.
    suggestion_open: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    home: true,
    orb: None,
    panel: false,
    routine_custom: false,
    runs: BTreeMap::new(),
    draft: String::new(),
    unsent: BTreeMap::new(),
    notice: None,
    panel_notice: None,
    renaming_orb: None,
    naming: false,
    sidebar_notice: None,
    choices: BTreeMap::new(),
    run: None,
    suggestion_open: false,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|error| error.into_inner())
}

struct OrbsPlugin;

impl Plugin for OrbsPlugin {
    fn object_types() -> Vec<ObjectType> {
        vec![
            ObjectType {
                name: ORB.into(),
                schema: ORB_SCHEMA.into(),
            },
            ObjectType {
                name: ORB_RUN.into(),
                schema: ORB_RUN_SCHEMA.into(),
            },
        ]
    }

    fn pages() -> Vec<Page> {
        vec![Page {
            id: PAGE.into(),
            title: "Orbs".into(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        let mut state = state();
        page::render(&mut state)
    }

    fn sidebar(_page: String) -> Vec<Node> {
        sidebar::sidebar(&state())
    }

    fn handle_event(_page: String, event: Event) {
        page::handle(&mut state(), event);
    }

    fn commands() -> Vec<Command> {
        vec![Command {
            id: "new-orb".into(),
            title: "New orb".into(),
            palette: true,
            plugins: false,
        }]
    }

    fn run_command(id: String, _input: String) -> Result<String, String> {
        match id.as_str() {
            "new-orb" => {
                {
                    let mut state = state();
                    state.run = None;
                    state.naming = true;
                    state.renaming_orb = None;
                    state.sidebar_notice = None;
                }
                navigation::open_page(PAGE).map_err(|error| reason(&error))?;
                Ok(String::new())
            }
            _ => Err(format!("Orbs has no command {id}.")),
        }
    }

    fn handle_kernel_event(event: KernelEvent) {
        if let KernelEvent::RunOpened(opening) = event
            && opening.orb != look::DEFAULT_ORB
        {
            let mut state = state();
            state.home = false;
            state.orb = Some(opening.orb);
            state.run = Some(opening.run);
            state.notice = None;
        }
    }
}

/// Why a call to the host failed, in words for the page.
fn reason(error: &Error) -> String {
    match error {
        Error::CapabilityNotDeclared(capability) => {
            format!("The Orbs plugin isn't allowed the {capability} capability.")
        }
        Error::NotFound(_) => "Noura can't find it.".to_owned(),
        Error::RevisionConflict(_) => {
            "The Orb changed elsewhere. Showing the latest version.".to_owned()
        }
        Error::AlreadyExists(_) => "An Orb already has that name.".to_owned(),
        Error::InvalidProperty(problem) => match problem.property.as_str() {
            "triggers" => "Noura can't read that trigger.".to_owned(),
            "model" => "Noura can't use that model name.".to_owned(),
            _ => format!("The Orb's {} isn't valid.", problem.property),
        },
        Error::IdentityConflict(_) => "This Orb is in more than one file, as after a copy in \
            another app, so it takes no messages until you remove the copy."
            .to_owned(),
        Error::Failed(message) => message.clone(),
        _ => "Noura couldn't do that.".to_owned(),
    }
}

plugin_sdk::export!(OrbsPlugin);
