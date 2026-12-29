//! The Orbs plugin. It registers the `orb` and `orb-run` object types and
//! adds the Orbs page for autonomous agents that run on schedules or
//! workspace events. With no custom Orbs yet, the page opens on a Create
//! your first Orb empty state. Once Orbs exist, the sidebar lists every
//! custom Orb and New Orb, and opens the first Orb directly.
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
#[path = "../../chat/src/sources.rs"]
mod sources;
#[path = "../../chat/src/steps.rs"]
mod steps;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
};

use plugin_sdk::{
    Command, Error, Event, KernelEvent, Node, ObjectType, Page, Plugin,
    locale::{self, Lang},
    navigation,
};

use schemas::{ORB, ORB_RUN, ORB_RUN_SCHEMA, ORB_SCHEMA};

/// The Orbs page.
const PAGE: &str = "orbs";

/// Which sub-view the Orb's right side panel shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelView {
    Profile,
    Activity,
}

/// What the Orbs page remembers between calls.
struct State {
    /// The custom Orb the page shows, if one is picked.
    orb: Option<String>,
    /// Whether the Orb's side panel shows.
    panel: bool,
    /// Which sub-view the Orb's side panel shows.
    panel_view: PanelView,
    /// The run of the last message sent to each Orb, by Orb ID.
    runs: BTreeMap<String, String>,
    /// Text restored to an Orb's message box after a send didn't go out, by
    /// Orb ID.
    drafts: BTreeMap<String, String>,
    /// Messages Noura hasn't written yet, by run ID, restored if the run
    /// ends before writing them.
    unsent: BTreeMap<String, String>,
    /// Why the last action in the thread failed.
    notice: Option<String>,
    /// Why the last change in the side panel failed.
    panel_notice: Option<String>,
    /// The Orb being renamed in the sidebar, by stable ID.
    renaming_orb: Option<String>,
    /// A field to name a new Orb shows: in the sidebar, or on the page
    /// while there's no Orb.
    naming: bool,
    /// Why the last Orb creation or sidebar action failed.
    sidebar_notice: Option<String>,
    /// The run opened in the run view, if any.
    run: Option<String>,
    /// The run whose page is open and which has a message of yours waiting,
    /// with its chat.
    follows: Option<(String, String)>,
    /// The Orb whose Activity lists every run.
    all_runs: Option<String>,
    /// Orbs whose Suggested section you hid in this session.
    suggested_hidden: BTreeSet<String>,
}

static STATE: Mutex<State> = Mutex::new(State {
    orb: None,
    // An Orb's profile shows beside its chat until you close it.
    panel: true,
    panel_view: PanelView::Profile,
    runs: BTreeMap::new(),
    drafts: BTreeMap::new(),
    unsent: BTreeMap::new(),
    notice: None,
    panel_notice: None,
    renaming_orb: None,
    naming: false,
    sidebar_notice: None,
    run: None,
    follows: None,
    all_runs: None,
    suggested_hidden: BTreeSet::new(),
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
        let lang = locale::lang();
        vec![Command {
            id: "new-orb".into(),
            title: lang.pick("New Orb", "Nouvel Orb", "Nuevo Orb").into(),
            palette: true,
            plugins: false,
        }]
    }

    fn run_command(id: String, _input: String) -> Result<String, String> {
        let lang = locale::lang();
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
            _ => Err(match lang {
                Lang::En => format!("Orbs has no command {id}."),
                Lang::Fr => format!("Orbs n'a aucune commande {id}."),
                Lang::Es => format!("Orbs no tiene el comando {id}."),
            }),
        }
    }

    fn handle_kernel_event(event: KernelEvent) {
        if let KernelEvent::RunOpened(opening) = event
            && opening.orb != look::DEFAULT_ORB
        {
            let mut state = state();
            state.orb = Some(opening.orb);
            state.run = (!opening.run.is_empty()).then_some(opening.run);
            state.notice = None;
        }
    }
}

/// Why a call to the host failed, in words for the page.
fn reason(error: &Error) -> String {
    let lang = locale::lang();
    match error {
        Error::CapabilityNotDeclared(_) => lang
            .pick(
                "Orbs needs a permission that's off. Check Settings > Plugins > Orbs.",
                "Il manque une autorisation à Orbs. Vérifiez Réglages > Extensions > Orbs.",
                "A Orbs le falta un permiso. Revisa Ajustes > Complementos > Orbs.",
            )
            .to_owned(),
        Error::NotFound(_) => lang
            .pick(
                "Noura can't find it.",
                "Noura ne trouve pas cet élément.",
                "Noura no lo encuentra.",
            )
            .to_owned(),
        Error::RevisionConflict(_) => lang
            .pick(
                "The Orb changed elsewhere. Showing the latest version.",
                "L'Orb a été modifié ailleurs. Affichage de la dernière version.",
                "El Orb cambió en otro lugar. Mostrando la última versión.",
            )
            .to_owned(),
        Error::AlreadyExists(_) => lang
            .pick(
                "An Orb already has that name.",
                "Un Orb porte déjà ce nom.",
                "Ya existe un Orb con ese nombre.",
            )
            .to_owned(),
        Error::InvalidProperty(problem) => match problem.property.as_str() {
            "triggers" => lang
                .pick(
                    "Noura can't read that trigger.",
                    "Noura ne peut pas lire ce déclencheur.",
                    "Noura no puede leer ese disparador.",
                )
                .to_owned(),
            "model" => lang
                .pick(
                    "Noura can't use that model name.",
                    "Noura ne peut pas utiliser ce nom de modèle.",
                    "Noura no puede usar ese nombre de modelo.",
                )
                .to_owned(),
            property => match lang {
                Lang::En => format!("The Orb's {property} isn't valid."),
                Lang::Fr => format!("La propriété {property} de l'Orb n'est pas valide."),
                Lang::Es => format!("La propiedad {property} del Orb no es válida."),
            },
        },
        Error::IdentityConflict(_) => lang
            .pick(
                "This Orb is in more than one file, as after a copy in another app, so it takes no messages until you remove the copy.",
                "Cet Orb apparaît dans plusieurs fichiers, comme après une copie dans une autre application. Supprimez le doublon pour lui écrire.",
                "Este Orb está en más de un archivo, como tras una copia en otra aplicación. Elimina el duplicado para enviarle mensajes.",
            )
            .to_owned(),
        Error::Failed(message) => message.clone(),
        _ => lang
            .pick(
                "Noura couldn't do that.",
                "Noura n'a pas pu effectuer cette action.",
                "Noura no pudo hacer eso.",
            )
            .to_owned(),
    }
}

plugin_sdk::export!(OrbsPlugin);
