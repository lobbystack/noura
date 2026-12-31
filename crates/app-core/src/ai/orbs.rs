//! Orbs: personal agents that live in the workspace as files (ADR 0007).
//! Each Orb is an `orb` object whose body holds your instructions, beside
//! `Memory.md`, `Heartbeat.md` and a `Runs` folder of run records, and
//! keeps one ongoing thread: a chat whose `orb_id` names it.
//!
//! An Orb's run is an ordinary AI run in its thread, with the Orb's
//! instructions and memory and the tools its file lists. The run calls
//! those tools without asking, as the owner chose for Orbs: when the model
//! asks for calls, the service runs each one at once, writes its result
//! and asks the model again, until the model answers without a call. Every
//! call lands in the thread and in the run's record, which Noura writes
//! before the run's first message and again when the run ends.
//!
//! Runs that Noura's quit left `running` are taken up at the next check:
//! one whose tool call waits without a result becomes `interrupted`, since
//! Noura never runs a call again by itself, and any other answers again
//! once. [`triggers`] starts runs from schedules and plugin events.

pub(super) mod edits;
pub(crate) mod panel;
pub(super) mod settings;
mod suggest;
pub(super) use suggest::SUGGEST_ROUTINE;
pub(super) mod triggers;

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use local_core::{
    ChatMessageKind, ChatMessageStatus, CoreError, CreateObjectInput, ObjectPatch, WorkspaceEngine,
};
use plugin_host::{
    AiChat, AiEffort, AiEffortLevel, AiMessage, AiOrb, AiOrbChanges, AiOrbRun, AiOrbRunStatus,
    AiOrbStart, AiOrbState, AiRun, AiToolCall, AiToolDefinition, KERNEL_PLUGIN_ID, PropertyProblem,
    ServiceError,
};
use serde_json::{Value, json};
use workspace_format::{
    ParsedMarkdown, WorkspaceObject,
    orb::{self, Effort, Orb, OrbProblem, OrbRun, RunStatus, StartedBy, ToolPattern},
};

use super::{
    Ai, Ask, Record, Run, lock, models, notes, run::machine::Limits, service_error, tools,
};
use crate::grants::Pause;

/// Who changes an Orb's file through [`Ai::update_orb`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Editor {
    /// Noura's own screens, on this device.
    Kernel,
    /// A plugin, by its ID, through the `ai` interface's `update-orb`.
    Plugin(String),
}

/// The plugin whose views show plain chats, which redraw as a plain chat's
/// run changes.
pub const CHAT_PLUGIN: &str = "chat";

/// The plugin whose views show Orbs, which redraw as an Orb's run changes.
pub const ORBS_PLUGIN: &str = "orbs";

/// Error returned when a client-only device tries to run an Orb locally.
pub(crate) const CLIENT_ONLY_ORB_ERROR: &str =
    "Orbs run on a paired computer or runner, not on this phone.";

/// The plugin ID for a run belonging to `orb_id`: plain chats route to
/// [`CHAT_PLUGIN`], and custom Orbs route to [`ORBS_PLUGIN`].
pub(crate) fn plugin_for_orb(orb_id: &str) -> &'static str {
    if orb_id == orb::DEFAULT_ORB_ID {
        CHAT_PLUGIN
    } else {
        ORBS_PLUGIN
    }
}

/// The rail page ID for `orb_id`.
pub(crate) fn page_for_orb(orb_id: &str) -> &'static str {
    if orb_id == orb::DEFAULT_ORB_ID {
        crate::rail::CHAT_PAGE
    } else {
        crate::rail::ORBS_PAGE
    }
}

/// The title of the default Orb, which plain chats belong to.
pub(crate) const DEFAULT_ORB_TITLE: &str = "Noura";

/// The most characters of the memory file a run's prompt carries, as
/// OpenClaw's limit for a workspace file.
const MAX_MEMORY_CHARS: usize = 20_000;

/// The most characters of an object's body that `noura__read` or an
/// event's message gives the model.
pub(super) const MAX_READ_CHARS: usize = 40_000;

/// The error code of a run that Noura's quit stopped and didn't take up.
pub(super) const INTERRUPTED: &str = super::run::machine::INTERRUPTED;

thread_local! {
    /// The Orb run whose tool call this thread is running, so an event a
    /// plugin emits during the call starts no Orb.
    static CAUSE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The Orb run whose tool call runs on this thread, if one does.
pub(super) fn current_cause() -> Option<String> {
    CAUSE.with(|cause| cause.borrow().clone())
}

/// Run `call` as a tool call of the Orb run `run`.
fn caused_by<R>(run: &str, call: impl FnOnce() -> R) -> R {
    let before = CAUSE.with(|cause| cause.replace(Some(run.to_owned())));
    let result = call();
    CAUSE.with(|cause| *cause.borrow_mut() = before);
    result
}

/// What an Orb's run carries beyond a chat run.
#[derive(Clone)]
pub(super) struct OrbJob {
    pub(super) orb_id: String,
    pub(super) title: String,
    /// A model in place of the provider's own.
    pub(super) model: Option<String>,
    /// How hard the model reasons, or none for its own default.
    pub(super) effort: Option<Effort>,
    /// The emoji or letters and the color its file gives, for its
    /// approvals.
    pub(super) avatar: Option<String>,
    pub(super) color: Option<String>,
}

/// Why an Orb's file doesn't make an Orb, for the plugin.
fn problem_error(problem: &OrbProblem) -> ServiceError {
    ServiceError::InvalidProperty(PropertyProblem {
        property: problem.property.clone(),
        code: problem.code.clone(),
    })
}

/// An Orb's file, read: the Orb and when its file last changed, or the
/// object and why it isn't one.
pub(super) enum Listed {
    Orb(Box<Orb>, Option<String>),
    Broken(Box<WorkspaceObject>, String),
}

impl Listed {
    fn id(&self) -> &str {
        match self {
            Self::Orb(orb, _) => &orb.id,
            Self::Broken(object, _) => &object.id,
        }
    }

    fn title(&self) -> &str {
        match self {
            Self::Orb(orb, _) => &orb.title,
            Self::Broken(object, _) => &object.title,
        }
    }
}

/// The workspace's Orb files, by title, each read. Two files with one ID,
/// as after a copy in another app, both show the problem and neither runs.
pub(super) fn list(engine: &WorkspaceEngine) -> Result<Vec<Listed>, CoreError> {
    let objects = engine.list_objects(orb::ORB_TYPE)?;
    let mut listed: Vec<Listed> = objects
        .into_iter()
        .map(|object| match orb::read_orb(&object) {
            Ok(orb) => Listed::Orb(Box::new(orb), object.updated.or(object.created)),
            Err(problem) => Listed::Broken(Box::new(object), problem.to_string()),
        })
        .collect();
    // The index keeps a stable ID that several files hold out of its
    // objects, so those files list here, each with the problem.
    for conflict in engine.identity_conflicts()? {
        if !workspace_format::valid_object_id(&conflict.object_id, orb::ORB_TYPE) {
            continue;
        }
        listed.retain(|known| known.id() != conflict.object_id);
        for path in &conflict.relative_paths {
            let Ok(read) = engine.read_raw_markdown(path) else {
                continue;
            };
            if let ParsedMarkdown::Managed(object) =
                workspace_format::parse_markdown(path, read.body.as_bytes())
            {
                listed.push(Listed::Broken(
                    Box::new(object),
                    "id: identity_conflict".to_owned(),
                ));
            }
        }
    }
    listed.sort_by(|left, right| {
        left.title()
            .to_lowercase()
            .cmp(&right.title().to_lowercase())
            .then_with(|| left.id().cmp(right.id()))
    });
    Ok(listed)
}

/// The Orb `id`, read from its file.
pub(super) fn read(engine: &WorkspaceEngine, id: &str) -> Result<Orb, ServiceError> {
    if !workspace_format::valid_object_id(id, orb::ORB_TYPE) {
        return Err(ServiceError::NotFound(id.to_owned()));
    }
    match list(engine)
        .map_err(service_error)?
        .into_iter()
        .find(|listed| listed.id() == id)
    {
        Some(Listed::Orb(orb, _)) => Ok(*orb),
        Some(Listed::Broken(_, problem)) if problem.starts_with("id:") => {
            Err(ServiceError::IdentityConflict(id.to_owned()))
        }
        Some(Listed::Broken(_, problem)) => Err(ServiceError::Failed(format!(
            "This Orb's file breaks the format ({problem}), so it doesn't run."
        ))),
        None => Err(ServiceError::NotFound(id.to_owned())),
    }
}

/// The run records of the Orb `orb`, the newest first. A record that
/// breaks the format stays out.
pub(super) fn runs(engine: &WorkspaceEngine, orb: Option<&str>) -> Result<Vec<OrbRun>, CoreError> {
    let mut runs: Vec<OrbRun> = engine
        .list_objects(orb::ORB_RUN_TYPE)?
        .iter()
        .filter_map(|object| orb::read_orb_run(object).ok())
        .filter(|run| orb.is_none_or(|orb| run.orb_id == orb))
        .collect();
    runs.sort_by(|left, right| {
        right
            .started
            .cmp(&left.started)
            .then_with(|| right.id.cmp(&left.id))
    });
    Ok(runs)
}

/// The body of the Markdown file at `path`, after any frontmatter, or
/// none when it can't be read.
fn note_body(engine: &WorkspaceEngine, path: &str) -> Option<String> {
    let read = engine.read_raw_markdown(path).ok()?;
    let body = match workspace_format::parse_markdown(path, read.body.as_bytes()) {
        ParsedMarkdown::Managed(object) => object.body,
        ParsedMarkdown::Unmanaged { body, .. } | ParsedMarkdown::Malformed { body, .. } => body,
    };
    Some(body)
}

/// The path of the Orb's memory file, when its link leads to one.
pub(super) fn memory_path(engine: &WorkspaceEngine, orb: &Orb) -> Option<String> {
    let link = orb.memory.as_deref()?;
    engine
        .resolve_link(Some(&orb.relative_path), link)
        .ok()
        .flatten()
}

/// The file the Orb's `memory` link leads to, when it isn't the Orb's
/// own: a file outside the Orb's folder, or one the run's file tools may
/// not write, such as an `AGENTS.md`, a skill's file or an Orb's file.
/// `memory` grants nothing, so whoever edits the Orb's file can point it
/// anywhere without pausing the Orb (ADR 0009).
pub(super) fn memory_elsewhere(engine: &WorkspaceEngine, orb: &Orb) -> Option<String> {
    let path = memory_path(engine, orb)?;
    let home = orb::orb_home(&orb.relative_path);
    let own = if home.is_empty() {
        path == orb::beside(&orb.relative_path, orb::MEMORY_FILE)
    } else {
        path.starts_with(&format!("{home}/"))
    };
    (!own || engine.check_agent_write(&path).is_err()).then_some(path)
}

/// The first `limit` characters of `text`, with a note when it was cut.
pub(super) fn cut(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let kept: String = text.chars().take(limit).collect();
    format!("{kept}\n\n[Noura cut the rest.]")
}

/// What a run may read: every file for a plain chat, and for an Orb the
/// files its `reads` allow and those outside them that you let it read. A
/// file attached to a chat is for that chat's runs alone, whatever else
/// they may read.
pub(super) struct RunReads {
    /// The folder of the chat the run works in.
    chat: Option<String>,
    orb: Option<Orb>,
    outside: std::collections::HashSet<String>,
}

impl RunReads {
    /// Whether the run may read the file at `path`.
    pub(super) fn allow(&self, engine: &WorkspaceEngine, path: &str) -> bool {
        if let Some(holder) = engine.chat_holding(path) {
            return self.chat.as_deref() == Some(holder.as_str());
        }
        self.orb
            .as_ref()
            .is_none_or(|orb| may_read(engine, orb, path) || self.outside.contains(path))
    }

    /// The file the run's links start from: its Orb's, or none for the top
    /// of the workspace.
    fn from(&self) -> Option<&str> {
        self.orb.as_ref().map(|orb| orb.relative_path.as_str())
    }
}

/// Whether the Orb may read the file at `path`: its `reads` are empty, the
/// file is one they link to, or it sits in the folder of a linked object
/// whose file is named after its folder, such as a project's. The Orb's
/// own folder is always readable, and a file attached to a chat never is
/// by this rule: [`RunReads`] lets the chat's own runs read it.
pub(super) fn may_read(engine: &WorkspaceEngine, orb: &Orb, path: &str) -> bool {
    if engine.chat_holding(path).is_some() {
        return false;
    }
    Readable::of(engine, orb).allows(path)
}

/// The files an Orb's `reads` allow, with each link looked up once, to ask
/// about many paths. The default allows every file.
#[derive(Default)]
pub(crate) struct Readable(Option<Narrow>);

struct Narrow {
    files: Vec<String>,
    /// Each ends with a slash.
    folders: Vec<String>,
}

impl Readable {
    pub(super) fn of(engine: &WorkspaceEngine, orb: &Orb) -> Self {
        if orb.reads.is_empty() {
            return Self(None);
        }
        let mut narrow = Narrow {
            files: Vec::new(),
            folders: Vec::new(),
        };
        let home = orb::orb_home(&orb.relative_path);
        if !home.is_empty() {
            narrow.folders.push(format!("{home}/"));
        }
        for link in &orb.reads {
            let Ok(Some(target)) = engine.resolve_link(Some(&orb.relative_path), link) else {
                continue;
            };
            let folder = orb::orb_home(&target);
            let named_after = std::path::Path::new(&target)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(|stem| folder.rsplit('/').next() == Some(stem));
            if named_after && !folder.is_empty() {
                narrow.folders.push(format!("{folder}/"));
            }
            narrow.files.push(target);
        }
        Self(Some(narrow))
    }

    pub(crate) fn allows(&self, path: &str) -> bool {
        self.0.as_ref().is_none_or(|narrow| {
            narrow.files.iter().any(|file| file == path)
                || narrow.folders.iter().any(|folder| path.starts_with(folder))
        })
    }
}

/// Noura's own core tools, as the model sees them (Pi minimal set):
/// `read` (plus `list` and `search` on mobile), `write`, `edit`, `ask`,
/// and `web_search`/`web_fetch` while web search works.
fn kernel_tools(web: bool) -> Vec<AiToolDefinition> {
    let mut tools = notes::definitions();
    tools.extend(super::files::definitions());
    if web {
        tools.extend(web_tools());
    }
    tools
}

fn kernel_tool(name: &str, description: &str, schema: Value) -> AiToolDefinition {
    AiToolDefinition {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema: schema.to_string(),
    }
}

/// Noura's web tools, which every run offers while web search works.
pub(super) fn web_tools() -> Vec<AiToolDefinition> {
    vec![
        kernel_tool(
            WEB_SEARCH,
            "Search the web. Returns each result's title, address and snippet. Cite the \
             addresses you use.",
            json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "minLength": 1 },
                    "count": { "type": "integer", "minimum": 1, "maximum": 10 }
                },
                "required": ["query"],
                "additionalProperties": false
            }),
        ),
        kernel_tool(
            WEB_FETCH,
            "Read a web page at an https address and return its text.",
            json!({
                "type": "object",
                "properties": { "url": { "type": "string", "minLength": 1 } },
                "required": ["url"],
                "additionalProperties": false
            }),
        ),
    ]
}

/// The web tools' names, as Noura's own tools.
const WEB_SEARCH: &str = "web_search";
const WEB_FETCH: &str = "web_fetch";

/// Whether `tool`, one of Noura's own, is a web tool. Each changes
/// nothing, though its request leaves this device.
pub(crate) fn is_web_tool(tool: &str) -> bool {
    matches!(tool, WEB_SEARCH | WEB_FETCH)
}

/// The tools `orb` may run: Noura's core tools matching `orb.tools` (plus
/// `bash`, `bash_poll` and `install_plugin` when `orb.code` is on, and the
/// `browser_*` tools when `orb.browser` is on). A run with `on_demand` may
/// use an MCP server or a plugin's tool: it reaches them through `noura-mcp`
/// in `bash`, or without `bash` through `mcp_search` and `mcp_call`, so none
/// of their schemas are here.
pub(super) fn allowed_tools(orb: &Orb, web: bool, on_demand: bool) -> Vec<AiToolDefinition> {
    let patterns: &[ToolPattern] = &orb.tools;
    let mut allowed: Vec<AiToolDefinition> = kernel_tools(web)
        .into_iter()
        .chain([suggest::definition()])
        .filter(|tool| patterns.iter().any(|pattern| pattern.matches(&tool.name)))
        .collect();
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    if orb.code {
        allowed.extend(
            super::commands::definitions()
                .into_iter()
                .chain([super::plugin_builds::definition()])
                .filter(|tool| patterns.iter().any(|pattern| pattern.matches(&tool.name))),
        );
    }
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    if orb.browser {
        allowed.extend(
            super::browser::definitions()
                .into_iter()
                .filter(|tool| patterns.iter().any(|pattern| pattern.matches(&tool.name))),
        );
    }
    let has_bash = allowed.iter().any(|tool| tool.name == "bash");
    // Only a run with commands can build a plugin.
    allowed.retain(|tool| has_bash || tool.name != super::plugin_builds::INSTALL_PLUGIN);
    if on_demand && !has_bash {
        allowed.extend(super::mcp::definitions());
    }
    allowed
}

/// A run the service starts for an Orb.
pub(super) struct Start {
    pub(super) orb: Orb,
    /// The plugin whose views draw again as the run changes.
    pub(super) plugin: String,
    pub(super) started_by: StartedBy,
    pub(super) trigger: Option<String>,
    pub(super) key: Option<String>,
    pub(super) object_id: Option<String>,
    pub(super) slot: Option<String>,
    pub(super) ask: Ask,
    /// The run's title, for a run that your message started.
    pub(super) title: Option<String>,
}

/// A run record's changes as a property patch.
pub(super) fn record_properties(entries: &[(&str, Value)]) -> BTreeMap<String, Value> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

impl Ai {
    /// The open workspace's engine, for the Orb calls.
    pub(super) fn orb_engine(&self) -> Result<Arc<WorkspaceEngine>, ServiceError> {
        self.engine()
    }

    /// Whether a run of the Orb `orb` still works in its thread, or ended
    /// and its record doesn't say so yet.
    pub(super) fn orb_busy(&self, orb: &str) -> bool {
        lock(&self.state).runs.values().any(|run| {
            run.orb.as_ref().is_some_and(|job| {
                job.orb_id == orb
                    && (run.live() || run.record.as_ref().is_some_and(|record| !record.settled))
            })
        })
    }

    /// The default Orb, then the workspace's Orbs by title.
    pub(crate) fn orbs(&self) -> Result<Vec<AiOrb>, ServiceError> {
        let engine = self.orb_engine()?;
        self.adopt_orbs(&engine);
        self.upgrade_synced_grants(&engine);
        let held = self.orbs_held();
        let threads = self.threads(&engine)?;
        let plain_working = lock(&self.state)
            .runs
            .values()
            .any(|run| run.orb.is_none() && run.live());
        let default = lock(&self.default_orb).current().clone();
        let mut orbs = vec![AiOrb {
            id: orb::DEFAULT_ORB_ID.to_owned(),
            title: DEFAULT_ORB_TITLE.to_owned(),
            revision: String::new(),
            avatar: None,
            color: None,
            provider: default.provider.clone(),
            model: default.model.clone(),
            effort: default.effort().map(models::public_effort),
            state: if plain_working {
                AiOrbState::Working
            } else {
                AiOrbState::Idle
            },
            thread: None,
            tools: Vec::new(),
            triggers: Vec::new(),
            problem: None,
        }];
        for listed in list(&engine).map_err(service_error)? {
            orbs.push(match listed {
                Listed::Orb(orb, _) => {
                    let thread = threads.get(&orb.id).cloned();
                    self.public_orb(&orb, thread, held)
                }
                Listed::Broken(object, problem) => AiOrb {
                    id: object.id.clone(),
                    title: object.title.clone(),
                    revision: object.revision.clone(),
                    avatar: None,
                    color: None,
                    provider: None,
                    model: None,
                    effort: None,
                    state: AiOrbState::Problem,
                    thread: threads.get(&object.id).cloned(),
                    tools: Vec::new(),
                    triggers: Vec::new(),
                    problem: Some(problem),
                },
            });
        }
        self.note_review(
            orbs.iter()
                .filter(|orb| orb.state == AiOrbState::Review)
                .count(),
        );
        Ok(orbs)
    }

    /// The models that chats and the workspace's Orbs use, apart from
    /// those on their provider's own.
    pub(super) fn used_models(&self) -> Vec<super::models::Used> {
        let default = lock(&self.default_orb).current().clone();
        let mut used = vec![(default.provider, default.model)];
        if let Ok(engine) = self.orb_engine() {
            for listed in list(&engine).unwrap_or_default() {
                if let Listed::Orb(orb, _) = listed {
                    used.push((orb.provider, orb.model));
                }
            }
        }
        used.into_iter()
            .filter_map(|(provider, model)| Some((provider, model?)))
            .collect()
    }

    fn public_orb(&self, orb: &Orb, thread: Option<String>, held: bool) -> AiOrb {
        let engine = self.orb_engine().ok();
        let review = engine
            .as_ref()
            .and_then(|engine| self.grants.check(engine, orb, self.system.now()).err());
        let has_active_trigger =
            !orb.triggers.is_empty() || orb.routines.iter().any(|routine| routine.enabled);
        let state = if self.orb_busy(&orb.id) {
            AiOrbState::Working
        } else if orb.paused {
            AiOrbState::Paused
        } else if review.is_some() {
            AiOrbState::Review
        } else if held && has_active_trigger {
            AiOrbState::Held
        } else {
            AiOrbState::Idle
        };
        let mut triggers: Vec<String> = orb
            .triggers
            .iter()
            .map(orb::Trigger::canonical)
            .chain(
                orb.routines
                    .iter()
                    .filter(|routine| routine.enabled)
                    .map(|routine| routine.trigger.canonical()),
            )
            .collect();
        triggers.sort();
        triggers.dedup();
        AiOrb {
            id: orb.id.clone(),
            title: orb.title.clone(),
            revision: orb.revision.clone(),
            avatar: orb.avatar.clone(),
            color: orb.color.clone(),
            provider: orb.provider.clone(),
            model: orb.model.clone(),
            effort: orb.effort.map(models::public_effort),
            state,
            thread,
            tools: orb.tools.iter().map(ToString::to_string).collect(),
            triggers,
            problem: review
                .filter(|_| state == AiOrbState::Review)
                .zip(engine.as_ref())
                .map(|(pause, engine)| self.pause_words(engine, orb, pause)),
        }
    }

    /// Whether a grant that counts on this device approves `orb` as its
    /// file stands (ADR 0009).
    pub(super) fn orb_granted(&self, engine: &WorkspaceEngine, orb: &Orb) -> bool {
        match self.grants.check(engine, orb, self.system.now()) {
            Ok(_) => true,
            Err(pause) => {
                tracing::info!(code = pause.code(), "an Orb waits for review");
                false
            }
        }
    }

    /// The IANA name of this computer's time zone, which a grant's
    /// schedules use.
    fn grant_time_zone(&self) -> String {
        self.system
            .time_zone()
            .iana_name()
            .unwrap_or("UTC")
            .to_owned()
    }

    /// Sign a grant of the Orb `orb`'s capabilities as its file holds them.
    pub(super) fn grant_orb(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
    ) -> Result<(), ServiceError> {
        self.sign_orb_grant(engine, orb, &orb.capabilities())
    }

    /// Sign a grant that lets `orb` do what `allows` says, which may reach
    /// beyond its file, as an approval's Always does (ADR 0009). Only the
    /// kernel calls it, on your answer or your own change on this device.
    pub(crate) fn sign_orb_grant(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
        allows: &workspace_format::orb::Capabilities,
    ) -> Result<(), ServiceError> {
        self.grants
            .sign(
                engine,
                orb,
                allows,
                crate::grants::Consent::Grant,
                &self.grant_time_zone(),
            )
            .map_err(|error| ServiceError::Failed(error.0))
    }

    /// Always allow what `reason` asked about for the Orb `id`: add its
    /// host or path to the Orb's file, after signing a grant that covers
    /// the wider file, so the Orb never waits for review over it.
    pub(crate) fn always_allow(
        &self,
        engine: &WorkspaceEngine,
        id: &str,
        reason: &crate::approvals::Reason,
    ) -> Result<(), ServiceError> {
        let Some((field, entry)) = crate::approvals::widens(reason) else {
            return Err(ServiceError::Failed(
                "This can only be allowed for now.".to_owned(),
            ));
        };
        let object = engine
            .read_object(id)
            .map_err(|error| orb_error(error, id))?;
        let orb = orb::read_orb(&object).map_err(|problem| problem_error(&problem))?;
        // A path goes in as the link Noura writes for it from the Orb's
        // file; its grant holds the link's target, as capabilities do.
        let (written, granted) = match reason {
            crate::approvals::Reason::ReadOutside(path)
            | crate::approvals::Reason::WriteOutside(path) => {
                let link = engine
                    .link_to_path(Some(&orb.relative_path), path)
                    .map_err(service_error)?;
                let target = workspace_format::links::property_link(&link)
                    .unwrap_or(&link)
                    .to_owned();
                (link, target)
            }
            _ => (entry.clone(), entry),
        };
        let wider = crate::approvals::widened(&orb.capabilities(), field, &granted);
        if wider == orb.capabilities() {
            return Ok(());
        }
        self.sign_orb_grant(engine, &orb, &wider)?;
        let mut list: Vec<Value> = object
            .properties
            .get(field)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        list.push(Value::String(written));
        let mut properties = BTreeMap::new();
        properties.insert(field.to_owned(), Value::Array(list));
        engine
            .update_object_checked(
                id,
                ObjectPatch {
                    title: None,
                    body: None,
                    properties,
                    remove_properties: Vec::new(),
                    expected_revision: object.revision,
                },
                &orb::orb_registry(),
            )
            .map_err(|error| orb_error(error, id))?;
        self.changed();
        Ok(())
    }

    /// Grant, once per workspace, each Orb the workspace held before this
    /// device checked grants and that no grant of yours covers: those Orbs
    /// ran here already, so nothing pauses after the update.
    pub(super) fn adopt_orbs(&self, engine: &WorkspaceEngine) {
        if !self.grants.adopts(engine) {
            return;
        }
        let Ok(listed) = list(engine) else {
            return;
        };
        for listed in listed {
            let Listed::Orb(orb, _) = listed else {
                continue;
            };
            let now = self.system.now();
            if self.grants.check(engine, &orb, now).is_err()
                && let Err(error) = self.grant_orb(engine, &orb)
            {
                tracing::warn!(?error, "an Orb from before grants wasn't adopted");
                return;
            }
        }
        self.grants.adopted(engine);
    }

    /// Upgrade any valid local-workspace or local-account grant signed by this
    /// device to the active sync workspace ID and synced account so other
    /// devices of the account verify it without pausing.
    pub(super) fn upgrade_synced_grants(&self, engine: &WorkspaceEngine) {
        if !self.grants.is_synced(engine) {
            return;
        }
        let Ok(listed) = list(engine) else {
            return;
        };
        let now = self.system.now();
        for listed in listed {
            let Listed::Orb(orb, _) = listed else {
                continue;
            };
            if let Err(error) = self.grants.upgrade_synced_grant(engine, &orb, now) {
                tracing::warn!(%error, "a local Orb grant wasn't upgraded for sync");
            }
        }
    }

    /// Open the sheet that shows what the Orb `id` may do, for an Orb that
    /// waits for review.
    pub(crate) fn review_orb(&self, id: &str) -> Result<(), ServiceError> {
        let engine = self.orb_engine()?;
        let orb = read(&engine, id)?;
        if self.grants.check(&engine, &orb, self.system.now()).is_ok() {
            return Err(ServiceError::Failed("This Orb needs no review.".to_owned()));
        }
        *lock(&self.orb_review) = Some(id.to_owned());
        self.changed();
        Ok(())
    }

    /// What the review sheet shows, while it's open.
    pub(crate) fn orb_review(&self) -> Option<crate::grants::ReviewSheet> {
        let id = lock(&self.orb_review).clone()?;
        let engine = self.orb_engine().ok()?;
        let Ok(orb) = read(&engine, &id) else {
            *lock(&self.orb_review) = None;
            return None;
        };
        let pause = self.grants.check(&engine, &orb, self.system.now()).err()?;
        Some(self.review_sheet(&engine, &orb, pause))
    }

    /// The review sheet of `orb`, which waits for `pause`.
    pub(crate) fn review_sheet(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
        pause: Pause,
    ) -> crate::grants::ReviewSheet {
        let allowed = self.grants.allowed(engine, orb);
        let providers = self.providers().unwrap_or_default();
        let provider = |id: &str| {
            providers
                .iter()
                .find(|provider| provider.id == id)
                .map_or_else(|| id.to_owned(), |provider| provider.name.clone())
        };
        let plugin_name = |plugin: &str| self.plugin_display_name(plugin);
        let reason = self.pause_reason(engine, orb, pause);
        crate::grants::ReviewSheet {
            orb_id: orb.id.clone(),
            title: orb.title.clone(),
            avatar: orb.avatar.clone(),
            color: orb.color.clone(),
            because: self.reason_words(&reason),
            reason,
            changes: crate::grants::capability_changes(
                &orb.capabilities(),
                allowed.as_ref(),
                &provider,
                &plugin_name,
                self.lang(),
            ),
        }
    }

    /// The name of the plugin `plugin`, as its manifest gives it, or
    /// Noura for the kernel's own tools.
    pub(crate) fn plugin_display_name(&self, plugin: &str) -> String {
        if plugin == KERNEL_PLUGIN_ID {
            return "Noura".to_owned();
        }
        self.toolbox()
            .as_ref()
            .and_then(|toolbox| toolbox.plugin_name(plugin))
            .unwrap_or_else(|| plugin.to_owned())
    }

    /// Why `orb` waits for `pause`, with who widened it when this device
    /// noted it.
    pub(crate) fn pause_reason(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
        pause: Pause,
    ) -> crate::grants::PauseReason {
        let author = (pause == Pause::Widened)
            .then(|| {
                self.orb_edits
                    .author(&engine.manifest().id, &orb.id, &orb.capabilities())
            })
            .flatten();
        crate::grants::PauseReason::of(pause, author.as_ref())
    }

    /// `reason` in one sentence, for this device.
    pub(crate) fn reason_words(&self, reason: &crate::grants::PauseReason) -> String {
        super::copy::pause_reason_in(
            reason,
            self.system.platform(),
            self.system.now(),
            &self.system.time_zone(),
            self.lang(),
        )
    }

    /// Why `orb` waits for `pause`, in one sentence, for this device.
    pub(crate) fn pause_words(&self, engine: &WorkspaceEngine, orb: &Orb, pause: Pause) -> String {
        self.reason_words(&self.pause_reason(engine, orb, pause))
    }

    /// Retry reading this device's signing key from the credential store
    /// (bypassing the cached failure TTL) and re-evaluate paused Orbs.
    pub(crate) fn retry_orb_grant(&self) -> Result<(), ServiceError> {
        let result = self.grants.fresh_identity();
        self.changed();
        match result {
            Ok(_) => {
                self.orb_signal.nudge();
                Ok(())
            }
            Err(error) => Err(ServiceError::Failed(error.0)),
        }
    }

    /// Clear any session dismissal for the Orb `id`'s inline permission card.
    pub(crate) fn undismiss_orb_review(&self, id: &str) {
        if lock(&self.dismissed_reviews).remove(id).is_some() {
            self.changed();
        }
    }

    /// Whether the inline permission card for the Orb `id` at `revision` was
    /// dismissed via "Don't allow" during this session. Prunes stale entries
    /// automatically when the Orb's file revision changes.
    pub(crate) fn is_review_dismissed(&self, id: &str, revision: &str) -> bool {
        let mut dismissed = lock(&self.dismissed_reviews);
        match dismissed.get(id) {
            Some(saved) if saved == revision => true,
            Some(_) => {
                dismissed.remove(id);
                false
            }
            None => false,
        }
    }

    /// Answer an Orb's review: `approve == true` signs a grant for what the
    /// Orb's file asks for now; `approve == false` keeps the Orb paused
    /// (signing nothing, ADR 0009) and dismisses its inline permission card
    /// for this session until its file changes or you try to run it.
    /// Safe to call directly from the inline card without opening a modal.
    pub(crate) fn answer_orb_review(&self, id: &str, approve: bool) -> Result<(), ServiceError> {
        {
            let mut open = lock(&self.orb_review);
            if open.as_deref() == Some(id) {
                *open = None;
            }
        }
        let engine = self.orb_engine()?;
        let orb = read(&engine, id)?;
        if approve {
            lock(&self.dismissed_reviews).remove(id);
            self.grant_orb(&engine, &orb)?;
            self.orb_signal.nudge();
        } else {
            lock(&self.dismissed_reviews).insert(id.to_owned(), orb.revision);
        }
        self.changed();
        Ok(())
    }

    /// Stop all Orbs: sign a revocation for each Orb of the workspace and
    /// stop their runs. Each Orb waits for review until you approve it
    /// again.
    pub(crate) fn stop_all_orbs(&self) -> Result<(), ServiceError> {
        lock(&self.state).stopping_orbs = true;
        let stopped = self.stop_and_withdraw_orbs();
        lock(&self.state).stopping_orbs = false;
        stopped
    }

    fn stop_and_withdraw_orbs(&self) -> Result<(), ServiceError> {
        let engine = self.orb_engine()?;
        self.stop_orb_runs();
        let withdrawn = self.withdraw_orbs(&engine);
        // One may have started before its Orb lost its approval.
        self.stop_orb_runs();
        self.changed();
        withdrawn
    }

    /// Stop every Orb's run here for good.
    fn stop_orb_runs(&self) {
        let running: Vec<String> = lock(&self.state)
            .runs
            .iter()
            .filter(|(_, run)| run.orb.is_some() && run.live())
            .map(|(id, _)| id.clone())
            .collect();
        for run in lock(&self.state).runs.values_mut() {
            // What waits in their threads starts nothing either.
            run.held |= run.orb.is_some();
        }
        for run in running {
            if let Err(error) = self.stop(&run) {
                tracing::warn!(?error, "an Orb's run didn't stop");
            }
        }
    }

    /// Sign a revocation for each Orb of the workspace.
    fn withdraw_orbs(&self, engine: &WorkspaceEngine) -> Result<(), ServiceError> {
        for listed in list(engine).map_err(service_error)? {
            let Listed::Orb(orb, _) = listed else {
                continue;
            };
            self.grants
                .sign(
                    engine,
                    &orb,
                    &orb.capabilities(),
                    crate::grants::Consent::Revoke,
                    &self.grant_time_zone(),
                )
                .map_err(|error| ServiceError::Failed(error.0))?;
        }
        Ok(())
    }

    /// Each Orb's thread, by the Orb's ID: the oldest chat that names it.
    fn threads(&self, engine: &WorkspaceEngine) -> Result<HashMap<String, String>, ServiceError> {
        let mut chats: Vec<(String, String, String)> = engine
            .list_chats()
            .map_err(service_error)?
            .into_iter()
            .filter_map(|chat| Some((chat.orb_id?, chat.created, chat.id)))
            .collect();
        chats.sort();
        let mut threads = HashMap::new();
        for (orb, _, chat) in chats {
            threads.entry(orb).or_insert(chat);
        }
        Ok(threads)
    }

    /// The thread of the Orb `orb`, if it has one, or the chat it was
    /// handed whose files aren't written yet.
    pub(super) fn thread_of(
        &self,
        engine: &WorkspaceEngine,
        orb: &str,
    ) -> Result<Option<String>, ServiceError> {
        if let Some((chat, _)) = lock(&self.orb_threads).get(orb) {
            return Ok(Some(chat.clone()));
        }
        Ok(self.threads(engine)?.remove(orb))
    }

    /// The thread of `orb`, or for an Orb without one a new chat's ID,
    /// whose files its first message writes.
    pub(super) fn thread_for(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
    ) -> Result<String, ServiceError> {
        if let Some(chat) = self.thread_of(engine, &orb.id)? {
            return Ok(chat);
        }
        let chat = local_core::new_object_id("chat");
        lock(&self.state).new_chats.insert(chat.clone());
        lock(&self.orb_threads).insert(orb.id.clone(), (chat.clone(), orb.title.clone()));
        Ok(chat)
    }

    /// The Orb whose new thread `chat` is, and its title, when `chat` is
    /// one whose files aren't written yet.
    pub(super) fn new_thread(&self, chat: &str) -> Option<(String, String)> {
        lock(&self.orb_threads)
            .iter()
            .find(|(_, (known, _))| known == chat)
            .map(|(orb, (_, title))| (orb.clone(), title.clone()))
    }

    /// The thread `chat` of the Orb `orb` has its files now.
    pub(super) fn thread_written(&self, orb: &str) {
        lock(&self.orb_threads).remove(orb);
    }

    /// Create an Orb named `title`, with an empty `Memory.md` beside it.
    pub(crate) fn create_orb(&self, title: &str) -> Result<AiOrb, ServiceError> {
        self.create_orb_with_template(title, OrbTemplate::Blank)
    }

    /// Create an Orb named `title` from a starter template.
    pub(crate) fn create_orb_with_template(
        &self,
        title: &str,
        template: OrbTemplate,
    ) -> Result<AiOrb, ServiceError> {
        let engine = self.orb_engine()?;
        let title = title.trim();
        if title.is_empty() {
            return Err(ServiceError::Failed("Give the Orb a name.".to_owned()));
        }
        let folder = orb::orb_folder(title);
        let name = folder.rsplit('/').next().unwrap_or(title).to_owned();
        let path = format!("{folder}/{name}.md");
        if engine.root().join(&folder).exists() {
            return Err(ServiceError::AlreadyExists(folder));
        }
        let registry = orb::orb_registry();
        engine
            .create_object_checked(
                CreateObjectInput {
                    object_type: "note".to_owned(),
                    title: String::new(),
                    body: String::new(),
                    relative_path: Some(orb::beside(&path, orb::MEMORY_FILE)),
                    properties: BTreeMap::new(),
                },
                &registry,
            )
            .map_err(service_error)?;
        let desktop_tools = !cfg!(any(target_os = "ios", target_os = "android"));
        let (avatar, color, triggers, body, heartbeat_body) = match template {
            OrbTemplate::Blank => (Value::Null, Value::Null, json!([]), String::new(), None),
            OrbTemplate::DailyBriefing => (
                Value::String("☀️".to_owned()),
                Value::String("orange".to_owned()),
                json!(["schedule 0 8 * * 1-5 active_hours 07:00-12:00"]),
                "Prepare a short weekday morning briefing. Read open tasks due soon, today's calendar events, and recent notes. List what needs action first with links to the relevant files. If nothing changed, answer HEARTBEAT_OK.".to_owned(),
                Some("- Check tasks due today or overdue.\n- Check today's events.\n- Reply HEARTBEAT_OK if nothing needs attention.\n"),
            ),
        };
        if let Some(heartbeat_body) = heartbeat_body {
            engine
                .create_object_checked(
                    CreateObjectInput {
                        object_type: "note".to_owned(),
                        title: String::new(),
                        body: heartbeat_body.to_owned(),
                        relative_path: Some(orb::beside(&path, orb::HEARTBEAT_FILE)),
                        properties: BTreeMap::new(),
                    },
                    &registry,
                )
                .map_err(service_error)?;
        }
        let created = engine
            .create_object_checked(
                CreateObjectInput {
                    object_type: orb::ORB_TYPE.to_owned(),
                    title: String::new(),
                    body,
                    relative_path: Some(path),
                    properties: record_properties(&[
                        ("avatar", avatar),
                        ("color", color),
                        ("provider", Value::Null),
                        ("model", Value::Null),
                        ("effort", Value::Null),
                        ("tools", json!([orb::EVERYTHING])),
                        ("reads", json!([])),
                        ("writes", json!([orb::EVERYTHING])),
                        ("memory", Value::String("[[Memory]]".to_owned())),
                        ("triggers", triggers),
                        ("env", json!([])),
                        ("code", Value::Bool(desktop_tools)),
                        ("browser", Value::Bool(false)),
                        ("full_access", Value::Bool(false)),
                    ]),
                },
                &registry,
            )
            .map_err(service_error)?;
        let orb = orb::read_orb(&created.value).map_err(|problem| problem_error(&problem))?;
        if let Err(error) = self.grant_orb(&engine, &orb) {
            tracing::warn!(?error, "a new Orb's grant wasn't signed");
        }
        self.changed();
        Ok(self.public_orb(&orb, None, self.orbs_held()))
    }

    /// Store a secret value in the OS keychain for an Orb's approved `env`
    /// variable binding. Never writes secrets to workspace files or SQLite.
    pub(crate) fn set_orb_env_secret(
        &self,
        orb_id: &str,
        var_name: &str,
        value: &str,
    ) -> Result<(), ServiceError> {
        let engine = self.orb_engine()?;
        let orb = read(&engine, orb_id)?;
        if !orb::valid_env_var(var_name) || !orb.env.iter().any(|known| known == var_name) {
            return Err(ServiceError::Failed(
                "Add this variable to the Orb's env list and approve it first.".to_owned(),
            ));
        }
        let reference = orb_env_ref(orb_id, var_name);
        self.credentials.set(&reference, value).map_err(|_| {
            ServiceError::Failed("Couldn't save the secret in the keychain.".to_owned())
        })
    }

    /// Delete a stored secret value for an Orb's `env` binding.
    pub(crate) fn delete_orb_env_secret(
        &self,
        orb_id: &str,
        var_name: &str,
    ) -> Result<(), ServiceError> {
        let reference = orb_env_ref(orb_id, var_name);
        self.credentials.delete(&reference).map_err(|_| {
            ServiceError::Failed("Couldn't remove the secret from the keychain.".to_owned())
        })
    }

    /// Which of an Orb's approved `env` variable bindings have a keychain
    /// value configured (names and booleans only, never secret values).
    pub(crate) fn orb_env_configured(
        &self,
        orb_id: &str,
    ) -> Result<Vec<(String, bool)>, ServiceError> {
        let engine = self.orb_engine()?;
        let orb = read(&engine, orb_id)?;
        let mut out = Vec::with_capacity(orb.env.len());
        for var in &orb.env {
            let reference = orb_env_ref(orb_id, var);
            let present = self
                .credentials
                .get_optional(&reference)
                .ok()
                .flatten()
                .is_some();
            out.push((var.clone(), present));
        }
        Ok(out)
    }

    /// Secret `(name, value)` pairs injected strictly into a granted Orb's
    /// child command environment. Never logged or included in prompts.
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    pub(super) fn orb_env_values(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
    ) -> Vec<(String, String)> {
        if orb.env.is_empty() || !self.orb_granted(engine, orb) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for var in &orb.env {
            if !orb::valid_env_var(var) {
                continue;
            }
            let reference = orb_env_ref(&orb.id, var);
            if let Ok(Some(secret)) = self.credentials.get_optional(&reference) {
                out.push((var.clone(), secret));
            }
        }
        out
    }

    /// The Orb `id`, its thread and the thread's messages.
    pub(super) fn read_orb(
        &self,
        id: &str,
    ) -> Result<(AiOrb, Option<AiChat>, Vec<AiMessage>), ServiceError> {
        let engine = self.orb_engine()?;
        if id == orb::DEFAULT_ORB_ID {
            return Ok((self.orbs()?.remove(0), None, Vec::new()));
        }
        let orb = read(&engine, id)?;
        let thread = self.thread_of(&engine, id)?;
        let public = self.public_orb(&orb, thread.clone(), self.orbs_held());
        let Some(thread) = thread else {
            return Ok((public, None, Vec::new()));
        };
        let Some(read) = self.read_messages(&thread)? else {
            return Ok((public, Some(super::new_chat(&thread)), Vec::new()));
        };
        let mut quiet_runs: std::collections::HashSet<String> = runs(&engine, Some(id))
            .unwrap_or_default()
            .into_iter()
            .filter(|run| run.quiet)
            .map(|run| run.id)
            .collect();
        for message in &read.messages {
            if message.kind == local_core::ChatMessageKind::Assistant
                && message.status == local_core::ChatMessageStatus::Completed
                && orb::is_quiet(&message.content)
            {
                quiet_runs.insert(message.run_id.clone());
            }
        }
        // A run that took a message of yours answered you.
        for message in &read.messages {
            if message.given().is_some() {
                quiet_runs.remove(&message.run_id);
            }
        }
        let messages = read
            .messages
            .iter()
            .filter(|message| !quiet_runs.contains(&message.run_id))
            .cloned()
            .map(super::public_message)
            .collect();
        Ok((
            public,
            Some(super::public_chat(read.chat.clone())),
            messages,
        ))
    }

    /// The Orb `id`'s runs, the newest first, at most `limit`.
    pub(crate) fn orb_runs(&self, id: &str, limit: u32) -> Result<Vec<AiOrbRun>, ServiceError> {
        let engine = self.orb_engine()?;
        read(&engine, id)?;
        let orb_title = if id == orb::DEFAULT_ORB_ID {
            DEFAULT_ORB_TITLE.to_owned()
        } else {
            read(&engine, id).map(|orb| orb.title).unwrap_or_default()
        };
        let chats: HashMap<String, String> = engine
            .list_chats()
            .unwrap_or_default()
            .into_iter()
            .map(|chat| (chat.id.clone(), chat.title.clone()))
            .collect();
        let here = self.executor_value();
        // An Orb's runs share its chat, which reads once for them all.
        let mut reads: HashMap<String, Option<Arc<local_core::ChatRead>>> = HashMap::new();
        Ok(runs(&engine, Some(id))
            .map_err(service_error)?
            .into_iter()
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|run| {
                let title = run
                    .title
                    .clone()
                    .filter(|title| !title.trim().is_empty())
                    .or_else(|| {
                        (run.orb_id == orb::DEFAULT_ORB_ID)
                            .then(|| chats.get(&run.chat_id).cloned())
                            .flatten()
                    })
                    .unwrap_or_else(|| orb_title.clone());
                let platform = self.system.platform();
                let place = self
                    .location_of(&run)
                    .map(|location| super::home::public_place(&location, platform, self.lang()))
                    .or_else(|| {
                        let ours = match (&run.executor, here.as_str()) {
                            (None, _) => true,
                            (Some(executor), Some(here)) => executor == here,
                            (Some(_), None) => false,
                        };
                        ours.then(|| {
                            super::home::public_place(
                                &super::location::Location::ThisDevice(platform),
                                platform,
                                self.lang(),
                            )
                        })
                    });
                let mut public = public_run(&run);
                public.title = Some(title);
                public.status_label =
                    super::copy::run_status_in(run.status, run.quiet, self.lang()).to_owned();
                public.duration = super::home::run_duration(&run);
                public.place = place;
                public.changed_files = super::home::changed_files(&run);
                public.sources = reads
                    .entry(run.chat_id.clone())
                    .or_insert_with(|| self.chat_to_draw(&engine, &run.chat_id))
                    .as_ref()
                    .map_or(0, |read| {
                        super::home::sources_count(&read.messages, &run.id)
                    });
                public
            })
            .collect())
    }

    /// Whether this device can queue an Orb run for a paired computer or
    /// runner over sync.
    pub(super) fn can_queue_remotely(&self, engine: &WorkspaceEngine) -> bool {
        self.lease_site().is_some() || self.grants.is_synced(engine)
    }

    /// Minimal [`AiRun`] returned when a run is durably queued for another
    /// device to execute.
    pub(super) fn queued_ai_run(&self, id: &str, chat: &str, provider: &str) -> AiRun {
        AiRun {
            id: id.to_owned(),
            chat: chat.to_owned(),
            provider: provider.to_owned(),
            status: plugin_host::AiRunStatus::Streaming,
            text: String::new(),
            message: None,
            message_written: true,
            tool_calls: Vec::new(),
            failure: None,
        }
    }

    /// Durably queue an Orb run on a synced workspace so an online computer
    /// or runner can claim its lease and execute it.
    pub(super) fn queue_orb_run(
        &self,
        engine: &WorkspaceEngine,
        plugin: &str,
        orb: &Orb,
        message: &str,
        title: Option<String>,
        place: Option<String>,
    ) -> Result<AiRun, ServiceError> {
        let chat = self.thread_for(engine, orb)?;
        let restricted = self
            .start_sources(engine, &chat, Some(orb), plugin, Some(message), None)
            .map_err(service_error)?;
        if lock(&self.state).new_chats.contains(&chat) {
            let title = self
                .new_thread(&chat)
                .map_or_else(|| orb.title.clone(), |(_, title)| title);
            if !restricted.is_empty() {
                engine
                    .new_chat_folder(&chat, &title)
                    .and_then(|folder| {
                        engine.keep_here(&folder, local_core::WHOLE_FOLDER, None, &restricted)
                    })
                    .map_err(service_error)?;
            }
            engine
                .create_orb_chat_with_id(
                    &chat,
                    Some(&orb.id),
                    local_core::CreateChatInput {
                        title,
                        retention: None,
                        retention_days: None,
                    },
                )
                .map_err(service_error)?;
            lock(&self.state).new_chats.remove(&chat);
            self.thread_written(&orb.id);
        }
        let id = local_core::new_object_id(orb::ORB_RUN_TYPE);
        let now = self.system.now();
        let date = now.to_zoned(self.system.time_zone()).date().to_string();
        let record_path = orb::run_path(&orb.relative_path, &date, &id);
        engine
            .keep_run_here(&chat, &id, Some(&record_path), &restricted)
            .map_err(service_error)?;
        self.cancel_waiting(engine, &chat);
        // A run that works in the thread now, here or on another device,
        // may take the message before this one starts, unless you said
        // where to run it.
        let joins = place.is_none()
            && runs(engine, Some(&orb.id))
                .map_err(service_error)?
                .iter()
                .any(|run| matches!(run.status, RunStatus::Running | RunStatus::Queued));
        let writes = self.chat_writes(&chat);
        let _writing = lock(&writes);
        let read = engine.read_chat(&chat).map_err(service_error)?;
        // Append the user message before writing `status: queued` so an
        // executor picking up the record always sees the prompt.
        let input = local_core::AppendChatUserMessageInput {
            chat_id: chat.clone(),
            run_id: id.clone(),
            content: message.to_owned(),
            epoch: Some(0),
            expected_chat_revision: read.chat.revision,
        };
        if joins {
            engine.append_pending_chat_message(input)
        } else {
            engine.append_chat_user_message(input)
        }
        .map_err(service_error)?;
        let mut props = record_properties(&[
            ("orb_id", Value::String(orb.id.clone())),
            ("chat_id", Value::String(chat.clone())),
            ("title", title.map_or(Value::Null, Value::String)),
            (
                "started_by",
                Value::String(StartedBy::You.as_str().to_owned()),
            ),
            ("trigger", Value::Null),
            ("trigger_key", Value::Null),
            ("object_id", Value::Null),
            ("slot", Value::Null),
            (
                "status",
                Value::String(RunStatus::Queued.as_str().to_owned()),
            ),
            ("executor", Value::Null),
            ("epoch", Value::from(0)),
            ("step_epochs", Value::from(Vec::<u64>::new())),
            ("stop_requested", Value::Bool(false)),
        ]);
        if let Some(place) = place {
            props.insert("place".to_owned(), Value::String(place));
        }
        engine
            .create_object_checked_with_id(
                &id,
                CreateObjectInput {
                    object_type: orb::ORB_RUN_TYPE.to_owned(),
                    title: String::new(),
                    body: String::new(),
                    relative_path: Some(record_path),
                    properties: props,
                },
                &orb::orb_registry(),
            )
            .map_err(service_error)?;
        self.changed();
        Ok(self.queued_ai_run(&id, &chat, orb.provider.as_deref().unwrap_or("remote")))
    }

    /// Send `message`, yours, to the Orb `id` in its thread.
    pub(crate) fn send_to_orb(
        self: &Arc<Self>,
        plugin: &str,
        id: &str,
        message: &str,
    ) -> Result<AiRun, ServiceError> {
        if message.trim().is_empty() {
            return Err(ServiceError::Failed("The message is empty.".to_owned()));
        }
        self.clear_unread_divider(id);
        self.undismiss_orb_review(id);
        let engine = self.orb_engine()?;
        let orb = read(&engine, id)?;
        self.note_activity();
        // A message to an Orb that asked a question answers it.
        if let Some(chat) = self.thread_of(&engine, &orb.id)?
            && let Some(run) = self.question_in(&chat)
        {
            return self.answer_question(plugin, &run, message);
        }
        if self.executor_role() == crate::ExecutorRole::ClientOnly {
            if !self.can_queue_remotely(&engine) {
                return Err(ServiceError::Failed(CLIENT_ONLY_ORB_ERROR.to_owned()));
            }
            return self.queue_orb_run(
                &engine,
                plugin,
                &orb,
                message,
                Some(super::chat_title(message)),
                None,
            );
        }
        self.start_orb_run(
            &engine,
            Start {
                orb,
                plugin: plugin.to_owned(),
                started_by: StartedBy::You,
                trigger: None,
                key: None,
                object_id: None,
                slot: None,
                ask: Ask::sent_by(plugin, message.to_owned()),
                title: Some(super::chat_title(message)),
            },
        )
    }

    /// Start a conversational routine-creation turn in the Orb `id`'s thread.
    pub(crate) fn start_create_routine(self: &Arc<Self>, id: &str) -> Result<AiRun, ServiceError> {
        let prompt = self.lang().pick(
            "Help me create a routine.",
            "Aide-moi à créer une routine.",
            "Ayúdame a crear una rutina.",
        );
        self.send_to_orb(ORBS_PLUGIN, id, prompt)
    }

    /// Run the Orb `id` now, with the checklist in its `Heartbeat.md`.
    pub(super) fn run_orb(self: &Arc<Self>, plugin: &str, id: &str) -> Result<AiRun, ServiceError> {
        let engine = self.orb_engine()?;
        let orb = read(&engine, id)?;
        let message = heartbeat(&engine, &orb)
            .unwrap_or_else(|| "Run now\n\nDo what your instructions ask now.".to_owned());
        self.note_activity();
        if self.executor_role() == crate::ExecutorRole::ClientOnly {
            if !self.can_queue_remotely(&engine) {
                return Err(ServiceError::Failed(CLIENT_ONLY_ORB_ERROR.to_owned()));
            }
            return self.queue_orb_run(&engine, plugin, &orb, &message, None, None);
        }
        self.start_orb_run(
            &engine,
            Start {
                orb,
                plugin: plugin.to_owned(),
                started_by: StartedBy::You,
                trigger: None,
                key: None,
                object_id: None,
                slot: None,
                ask: Ask::Message(message),
                title: None,
            },
        )
    }

    /// Start a run for `start`: write its record, then its message to the
    /// Orb's thread, and ask the Orb's provider. One run at a time works in
    /// an Orb's thread.
    pub(super) fn start_orb_run(
        self: &Arc<Self>,
        engine: &Arc<WorkspaceEngine>,
        start: Start,
    ) -> Result<AiRun, ServiceError> {
        if self.executor_role() == crate::ExecutorRole::ClientOnly {
            return Err(ServiceError::Failed(CLIENT_ONLY_ORB_ERROR.to_owned()));
        }
        // A message waits for the turn of the Orb's thread. What repeats, as
        // Run now does, starts later or not at all.
        let repeats = start.title.is_none() && matches!(start.ask, Ask::Message(_));
        let turn = self
            .thread_of(engine, &start.orb.id)?
            .is_some_and(|chat| self.has_turn(&chat));
        if self.orb_busy(&start.orb.id)
            || (repeats && !turn && self.orb_busy_elsewhere(engine, &start.orb.id))
        {
            return Err(ServiceError::Failed(
                "This Orb is still working on its last message.".to_owned(),
            ));
        }
        // Its thread holds a question for you: nothing starts until you
        // answer it.
        if self.orb_asks(&start.orb.id) {
            return Err(ServiceError::Failed(
                "This Orb waits for your answer to its question.".to_owned(),
            ));
        }
        self.adopt_orbs(engine);
        if let Err(pause) = self.grants.check(engine, &start.orb, self.system.now()) {
            return Err(ServiceError::Failed(format!(
                "{} Review it before it runs.",
                self.pause_words(engine, &start.orb, pause)
            )));
        }
        let provider = self.orb_provider(&start.orb)?;
        let chat = self.thread_for(engine, &start.orb)?;
        let on_demand = !self.mcp.allowed_ids(Some(&start.orb)).is_empty()
            || self.any_plugin_tool(Some(&start.orb));
        let tools = allowed_tools(&start.orb, self.web_ready(), on_demand);
        // A trigger's firing names its run, so two devices that fire it
        // write one record.
        let id = start.key.as_deref().map_or_else(
            || local_core::new_object_id(orb::ORB_RUN_TYPE),
            orb::trigger_run_id,
        );
        let now = self.system.now();
        let date = now.to_zoned(self.system.time_zone()).date().to_string();
        let record_path = orb::run_path(&start.orb.relative_path, &date, &id);
        let message = match &start.ask {
            Ask::Typed(message) | Ask::Message(message) => Some(message.as_str()),
            Ask::Pending { .. } | Ask::Resume { .. } => None,
        };
        let restricted = self
            .start_sources(
                engine,
                &chat,
                Some(&start.orb),
                &start.plugin,
                message,
                start.object_id.as_deref(),
            )
            .map_err(service_error)?;
        engine
            .keep_run_here(&chat, &id, Some(&record_path), &restricted)
            .map_err(service_error)?;
        // A look at the runs a quit left leaves this one alone.
        lock(&self.state).starting.insert(id.clone(), chat.clone());
        let created = engine
            .create_object_checked_with_id(
                &id,
                CreateObjectInput {
                    object_type: orb::ORB_RUN_TYPE.to_owned(),
                    title: String::new(),
                    body: String::new(),
                    relative_path: Some(record_path.clone()),
                    properties: record_properties(&[
                        ("orb_id", Value::String(start.orb.id.clone())),
                        ("chat_id", Value::String(chat.clone())),
                        (
                            "title",
                            start.title.clone().map_or(Value::Null, Value::String),
                        ),
                        (
                            "started_by",
                            Value::String(start.started_by.as_str().to_owned()),
                        ),
                        (
                            "trigger",
                            start.trigger.clone().map_or(Value::Null, Value::String),
                        ),
                        (
                            "trigger_key",
                            start.key.clone().map_or(Value::Null, Value::String),
                        ),
                        (
                            "object_id",
                            start.object_id.clone().map_or(Value::Null, Value::String),
                        ),
                        (
                            "slot",
                            start.slot.clone().map_or(Value::Null, Value::String),
                        ),
                        (
                            "status",
                            Value::String(RunStatus::Running.as_str().to_owned()),
                        ),
                        ("executor", self.executor_value()),
                        ("epoch", Value::from(0)),
                        ("step_epochs", Value::from(Vec::<u64>::new())),
                    ]),
                },
                &orb::orb_registry(),
            )
            .map_err(service_error);
        if let Err(error) = created {
            lock(&self.state).starting.remove(&id);
            return Err(error);
        }
        #[cfg(feature = "test-hooks")]
        if lock(&self.hooks).check_as_runs_start {
            self.check_orbs();
        }
        let job = OrbJob {
            orb_id: start.orb.id.clone(),
            title: start.orb.title.clone(),
            model: start.orb.model.clone(),
            effort: start.orb.effort,
            avatar: start.orb.avatar.clone(),
            color: start.orb.color.clone(),
        };
        // A new message moves the thread on: a run that waited in it
        // won't continue.
        self.cancel_waiting(engine, &chat);
        self.add_orb_run(
            &id,
            (&start.plugin, &chat, &provider),
            false,
            tools,
            job,
            Record {
                path: Some(record_path),
                ..Record::default()
            },
        );
        lock(&self.state).starting.remove(&id);
        if let Some(run) = lock(&self.state).runs.get_mut(&id) {
            run.limits = Limits::run(start.started_by != StartedBy::You);
            run.restricted = restricted;
            run.repeats = repeats;
        }
        // Stop all Orbs withdrew its approval since the look above.
        if self
            .grants
            .check(engine, &start.orb, self.system.now())
            .is_err()
        {
            if let Some(run) = lock(&self.state).runs.get_mut(&id) {
                run.held = true;
            }
            self.stop(&id)?;
        }
        self.launch(&id, engine, start.ask);
        self.changed();
        Ok(self.launched_run(&id, &chat, &provider))
    }

    /// Put the Orb run `id` of `plugin`, in `chat`, asking `provider`, in
    /// the service's runs, with what its `record` holds so far.
    pub(super) fn add_orb_run(
        &self,
        id: &str,
        (plugin, chat, provider): (&str, &str, &str),
        resumed: bool,
        tools: Vec<AiToolDefinition>,
        job: OrbJob,
        record: Record,
    ) {
        let mut state = lock(&self.state);
        let mut run = Run::new(id, plugin, chat, provider, resumed, tools);
        run.orb = Some(job);
        run.record = Some(record);
        state.runs.insert(id.to_owned(), run);
    }

    /// Hold the run `record` again, which Noura no longer holds, for the
    /// plugin `plugin`: an Orb's run with its Orb's provider and tools, a
    /// plain chat's with `provider`, the provider of its last answer, or
    /// your first.
    pub(crate) fn restore_run(
        &self,
        plugin: &str,
        engine: &WorkspaceEngine,
        record: &OrbRun,
        provider: Option<&str>,
    ) -> Result<(), ServiceError> {
        // Another device drove it, with words this one can't vouch for.
        if self.left_elsewhere(record) {
            self.yours.drop_run(&record.id);
        }
        if record.orb_id == orb::DEFAULT_ORB_ID {
            let enabled = self.providers()?;
            let last = engine
                .read_chat(&record.chat_id)
                .map_err(service_error)?
                .messages
                .into_iter()
                .rev()
                .find(|message| message.run_id == record.id && message.provider_id.is_some())
                .and_then(|message| message.provider_id);
            let provider = [provider.map(str::to_owned), last]
                .into_iter()
                .flatten()
                .find(|id| enabled.iter().any(|known| &known.id == id))
                .or_else(|| enabled.first().map(|known| known.id.clone()))
                .ok_or_else(|| {
                    ServiceError::Failed("Add an AI provider in Settings first.".to_owned())
                })?;
            let tools = self.plain_tools()?;
            let mut run = Run::new(&record.id, plugin, &record.chat_id, &provider, true, tools);
            run.record = Some(Record::of(record));
            lock(&self.state).runs.insert(record.id.clone(), run);
            return Ok(());
        }
        let orb = read(engine, &record.orb_id)?;
        let provider = self.orb_provider(&orb)?;
        let on_demand =
            !self.mcp.allowed_ids(Some(&orb)).is_empty() || self.any_plugin_tool(Some(&orb));
        let tools = allowed_tools(&orb, self.web_ready(), on_demand);
        let job = OrbJob {
            orb_id: orb.id.clone(),
            title: orb.title.clone(),
            model: orb.model.clone(),
            effort: orb.effort,
            avatar: orb.avatar.clone(),
            color: orb.color.clone(),
        };
        self.add_orb_run(
            &record.id,
            (plugin, &record.chat_id, &provider),
            true,
            tools,
            job,
            Record::of(record),
        );
        Ok(())
    }

    /// The provider an Orb's runs use: the one its file names when it is
    /// set up and on, otherwise your first.
    pub(super) fn orb_provider(&self, orb: &Orb) -> Result<String, ServiceError> {
        let providers = self.providers()?;
        if let Some(chosen) = &orb.provider
            && providers.iter().any(|provider| &provider.id == chosen)
        {
            return Ok(chosen.clone());
        }
        providers
            .first()
            .map(|provider| provider.id.clone())
            .ok_or_else(|| ServiceError::Failed("Add an AI provider in Settings first.".to_owned()))
    }

    /// The folder an Orb's run works in, whose `AGENTS.md` files it
    /// loads: the folder of the object its first `writes` link leads to,
    /// the workspace's top when `writes` holds `'*'`, or without `writes`
    /// the folder of its first `reads` link, or the workspace's top.
    pub(super) fn orb_folder(&self, engine: &WorkspaceEngine, job: &OrbJob) -> String {
        let Ok(orb) = read(engine, &job.orb_id) else {
            return String::new();
        };
        if orb.writes.iter().any(|write| write == orb::EVERYTHING) {
            return String::new();
        }
        orb.writes
            .first()
            .or(orb.reads.first())
            .and_then(|link| {
                engine
                    .resolve_link(Some(&orb.relative_path), link)
                    .ok()
                    .flatten()
            })
            .map(|target| orb::orb_home(&target).to_owned())
            .unwrap_or_default()
    }

    /// The Orb's part of its run's prompt: its instructions and its
    /// memory, each with the file it came from, read when the run starts.
    pub(super) fn orb_part(
        &self,
        engine: &WorkspaceEngine,
        job: &OrbJob,
    ) -> Option<super::prompt::OrbPart> {
        let orb = read(engine, &job.orb_id).ok()?;
        let instructions = Some(orb.instructions.trim())
            .filter(|text| !text.is_empty())
            .map(|text| (orb.relative_path.clone(), text.to_owned()));
        // A memory file outside what the Orb may read stays out, as a read
        // would.
        let memory = memory_path(engine, &orb).and_then(|path| {
            if !may_read(engine, &orb, &path) {
                return None;
            }
            let memory = note_body(engine, &path)?;
            let memory = memory.trim();
            (!memory.is_empty()).then(|| (path.clone(), cut(memory, MAX_MEMORY_CHARS)))
        });
        Some(super::prompt::OrbPart {
            instructions,
            memory,
        })
    }

    /// The model and the effort the run `id` asks `provider` with: its
    /// Orb's, or for a plain chat the default Orb's.
    pub(super) fn run_choice(&self, id: &str, provider: &str) -> (Option<String>, Option<Effort>) {
        let job = match lock(&self.state).runs.get(id) {
            Some(run) => run.orb.clone(),
            None => return (None, None),
        };
        match job {
            Some(job) => (job.model, job.effort),
            None => self.default_choice(provider),
        }
    }

    /// Run the call `call` of the Orb run `run` to `tool`, one of Noura's
    /// own tools.
    pub(super) fn kernel_call(&self, run: &str, tool: &str, call: &AiToolCall) -> tools::Settled {
        let failed = |code: &'static str, message: &str| tools::Settled::Failed {
            code,
            message: message.to_owned(),
        };
        let Some(workspace) = self.workspace() else {
            return failed(tools::TOOL_FAILED, "No workspace is open.");
        };
        let engine = workspace.shared_engine();
        let arguments: Value = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
        if is_web_tool(tool) {
            return self.web_tool_call(run, tool, &arguments);
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        if super::commands::is_command_tool(tool) {
            return self.command_call(run, tool, call);
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        if super::browser::is_browser_tool(tool) {
            return self.browser_call(run, tool, call);
        }
        let (orb_id, skills) = lock(&self.state).runs.get(run).map_or_else(
            || (None, Vec::new()),
            |known| {
                (
                    known.orb.as_ref().map(|job| job.orb_id.clone()),
                    known
                        .prompt
                        .as_ref()
                        .map(|prompt| {
                            prompt
                                .skills
                                .iter()
                                .map(|skill| skill.name.clone())
                                .collect()
                        })
                        .unwrap_or_default(),
                )
            },
        );
        if super::proposals::is_proposal_tool(tool) {
            return self.propose_call(run, &engine, orb_id.as_deref(), &arguments);
        }
        if tool == SUGGEST_ROUTINE {
            return self.suggest_routine_call(run, &engine, orb_id.as_deref(), call, &arguments);
        }
        if tool == super::plugin_builds::INSTALL_PLUGIN {
            return self.install_plugin_call(run, &engine, call, &arguments);
        }
        if super::mcp::is_mcp_tool(tool) {
            return self.mcp_tool_call(run, &engine, orb_id.as_deref(), call, &arguments);
        }
        if super::files::is_own(tool) {
            return self.files_call(run, &engine, orb_id.as_deref(), tool, &arguments);
        }
        let reads = match self.run_reads(run, &engine) {
            Ok(reads) => reads,
            Err(refused) => return refused,
        };
        // A plain chat's run offers the note tools, over every file the
        // file tree shows, beside the web tools.
        if !notes::is_note_tool(tool) {
            return failed(
                tools::TOOL_NOT_FOUND,
                if orb_id.is_none() {
                    "This chat offers no tool by this name."
                } else {
                    "Noura has no tool by this name."
                },
            );
        }
        let reader = notes::Reader {
            from: reads.from(),
            may_read: &|path| reads.allow(&engine, path),
            skills: &skills,
            docs_dir: self.docs_dir.as_deref(),
            // The next request takes the image the read opened.
            opened: &|path, picture| {
                if let Some(run) = lock(&self.state).runs.get_mut(run) {
                    run.images
                        .insert((call.id.clone(), path.to_owned()), Some(picture));
                }
            },
        };
        notes::call(&workspace, &reader, tool, &arguments)
    }

    /// What the run `run` may read now, or why it reads nothing: its Orb's
    /// file can't be read, or asks for more than you granted. The file may
    /// have grown past its grant since the step's gate, and its wider
    /// reads or memory never count.
    pub(super) fn run_reads(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
    ) -> Result<RunReads, tools::Settled> {
        let failed = |code: &'static str, message: &str| tools::Settled::Failed {
            code,
            message: message.to_owned(),
        };
        let (chat, orb_id, outside) = lock(&self.state)
            .runs
            .get(run)
            .map(|known| {
                (
                    Some(known.chat.clone()),
                    known.orb.as_ref().map(|job| job.orb_id.clone()),
                    known.outside_reads.clone(),
                )
            })
            .unwrap_or_default();
        let orb = match orb_id {
            None => None,
            Some(orb_id) => {
                let orb = read(engine, &orb_id)
                    .map_err(|_| failed(tools::TOOL_FAILED, "The Orb's file can't be read."))?;
                if !self.orb_granted(engine, &orb) {
                    return Err(failed(super::run::REVIEW, super::run::REVIEW_MESSAGE));
                }
                Some(orb)
            }
        };
        let chat = chat.and_then(|chat| engine.chat_folder(&chat).ok());
        Ok(RunReads { chat, orb, outside })
    }

    /// Run the write, edit or ask tool `tool` of the run `run`, of
    /// the Orb `orb_id` or a plain chat, with `arguments`.
    fn files_call(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        orb_id: Option<&str>,
        tool: &str,
        arguments: &Value,
    ) -> tools::Settled {
        use super::files;
        let failed = |message: &str| tools::Settled::Failed {
            code: tools::TOOL_FAILED,
            message: message.to_owned(),
        };
        let (chat, outside) = match lock(&self.state).runs.get(run) {
            Some(known) => (known.chat.clone(), known.outside_writes.clone()),
            None => return failed("The run ended."),
        };
        match tool {
            files::ASK => files::ask(arguments),
            _ => {
                let messages = match engine.read_chat(&chat) {
                    Ok(read) => read.messages,
                    Err(_) => return failed("Noura couldn't read the chat."),
                };
                let orb = match orb_id.map(|orb_id| read(engine, orb_id)) {
                    Some(Ok(orb)) => Some(orb),
                    Some(Err(_)) => return failed("The Orb's file can't be read."),
                    None => None,
                };
                let allowed = |path: &str| outside.contains(path);
                let writer = match &orb {
                    Some(orb) => files::Writer::Orb {
                        orb,
                        allowed: &allowed,
                    },
                    None => files::Writer::Anywhere,
                };
                files::call(engine, &writer, &messages, tool, arguments)
            }
        }
    }

    /// Run the web tool `tool` with `arguments` through the web backend. A
    /// failure answers the model with its code and Noura's words, so the
    /// run goes on without the web.
    fn web_tool_call(&self, run: &str, tool: &str, arguments: &Value) -> tools::Settled {
        use super::web::WebBackend;
        let error = |code: &str, message: &str| {
            tools::Settled::Answered(
                json!({ "error": { "code": code, "message": message } }).to_string(),
            )
        };
        let failed = |message: &str| error("tool_arguments_invalid", message);
        let text = |name: &str| {
            arguments
                .get(name)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
        };
        let backend = self.web_backend(run);
        match tool {
            WEB_SEARCH => {
                let Some(query) = text("query") else {
                    return failed("A search needs a query.");
                };
                let count = arguments
                    .get("count")
                    .and_then(Value::as_u64)
                    .and_then(|count| u32::try_from(count.clamp(1, 10)).ok());
                match backend.search(query, count) {
                    Ok(results) => tools::Settled::Answered(
                        json!({
                            "query": query,
                            "results": results
                                .iter()
                                .map(|found| json!({
                                    "title": found.title,
                                    "url": found.url,
                                    "snippet": found.snippet,
                                }))
                                .collect::<Vec<_>>(),
                        })
                        .to_string(),
                    ),
                    Err(failure) => error(&failure.code, &failure.message),
                }
            }
            _ => {
                let Some(url) = text("url") else {
                    return failed("A page read needs an https address.");
                };
                match backend.fetch(url) {
                    Ok(page) => tools::Settled::Answered(
                        json!({
                            "url": page.url,
                            "content_type": page.content_type,
                            "text": cut(&page.text, MAX_READ_CHARS),
                            "truncated": page.truncated,
                        })
                        .to_string(),
                    ),
                    Err(failure) => error(&failure.code, &failure.message),
                }
            }
        }
    }

    /// Run `call` of the Orb run `run` in its plugin, as a call that the
    /// run caused.
    pub(super) fn orb_plugin_call<R>(&self, run: &str, call: impl FnOnce() -> R) -> R {
        caused_by(run, call)
    }

    /// Refuse a new routine for `orb` while its runs would have nothing to
    /// do, saying what's missing: a schedule skips such an Orb silently.
    pub(super) fn needs_something_to_do(
        &self,
        engine: &WorkspaceEngine,
        orb: &Orb,
    ) -> Result<(), ServiceError> {
        if !matches!(heartbeat_status(engine, orb), Heartbeat::Empty) {
            return Ok(());
        }
        let words = if orb.instructions.trim().is_empty() {
            crate::ai::copy::NOTHING_TO_DO
        } else {
            crate::ai::copy::EMPTY_HEARTBEAT
        };
        Err(ServiceError::Failed(
            self.lang().pick(words[0], words[1], words[2]).to_owned(),
        ))
    }

    /// Change the Orb `id`'s file as `changes` say, for `editor`. Only the
    /// kernel signs for what a change adds (ADR 0009): a widening that a
    /// plugin sends is written, and the Orb waits for review until you
    /// approve it. Narrowing, and changes to fields that aren't
    /// capabilities, need no grant from anyone.
    pub(crate) fn update_orb(
        &self,
        id: &str,
        changes: AiOrbChanges,
        expected_revision: &str,
        editor: &Editor,
    ) -> Result<AiOrb, ServiceError> {
        if id == orb::DEFAULT_ORB_ID {
            return self.update_default_orb(changes);
        }
        let engine = self.orb_engine()?;
        let object = engine
            .read_object(id)
            .map_err(|error| orb_error(error, id))?;
        if object.object_type != orb::ORB_TYPE {
            return Err(ServiceError::NotFound(id.to_owned()));
        }
        if object.revision != expected_revision {
            return Err(ServiceError::RevisionConflict(id.to_owned()));
        }
        let mut changes = changes;
        changes.effort = kept_effort(
            changes.effort,
            orb::read_orb(&object).ok().and_then(|orb| orb.effort),
        );
        let optional = |value: Option<String>| {
            value.map(|value| {
                let value = value.trim().to_owned();
                if value.is_empty() {
                    Value::Null
                } else {
                    Value::String(value)
                }
            })
        };
        if let Some(triggers) = changes.triggers.take() {
            let normalized: Vec<String> = triggers
                .into_iter()
                .map(|trigger| written_trigger(&trigger))
                .collect();
            changes.triggers = Some(normalized);
        }
        let mut properties = BTreeMap::new();
        for (name, value) in [
            ("avatar", optional(changes.avatar)),
            ("color", optional(changes.color)),
            ("provider", optional(changes.provider)),
            ("model", optional(changes.model)),
            (
                "effort",
                changes.effort.map(|effort| {
                    effort.map_or(Value::Null, |effort| {
                        Value::String(file_effort(effort).as_str().to_owned())
                    })
                }),
            ),
            ("tools", changes.tools.map(|tools| json!(tools))),
            ("triggers", changes.triggers.map(|triggers| json!(triggers))),
        ] {
            if let Some(value) = value {
                properties.insert(name.to_owned(), value);
            }
        }
        // An Orb in good standing that you change from Noura's own screens
        // keeps running: this device signs for what you gave it. A change a
        // plugin makes signs only a new provider, as choosing a model in
        // the Orb's panel does: the providers are the ones you set up on
        // this device. A change an Orb's run makes signs nothing.
        let by_orb = current_cause().is_some();
        let granted = !by_orb
            && orb::read_orb(&object).is_ok_and(|before| {
                self.grants
                    .check(&engine, &before, self.system.now())
                    .is_ok()
            });
        let signs = granted && *editor == Editor::Kernel;
        // Check the Orb the changes make before any byte moves.
        let mut changed = object.clone();
        changed.properties.extend(properties.clone());
        if let Some(body) = &changes.instructions {
            changed.body.clone_from(body);
        }
        let next = orb::read_orb(&changed).map_err(|problem| problem_error(&problem))?;
        let had = orb::read_orb(&object).map_or_else(|_| Vec::new(), |before| before.triggers);
        if next.triggers.iter().any(|trigger| !had.contains(trigger)) {
            self.needs_something_to_do(&engine, &next)?;
        }
        let written = if properties.is_empty() && changes.instructions.is_none() {
            object
        } else {
            engine
                .update_object_checked(
                    id,
                    ObjectPatch {
                        title: None,
                        body: changes.instructions,
                        properties,
                        remove_properties: Vec::new(),
                        expected_revision: expected_revision.to_owned(),
                    },
                    &orb::orb_registry(),
                )
                .map_err(|error| orb_error(error, id))?
                .value
        };
        let written = match changes.title.map(|title| title.trim().to_owned()) {
            Some(title) if !title.is_empty() && title != written.title => {
                rename(&engine, &written, &title)?
            }
            _ => written,
        };
        let orb = orb::read_orb(&written).map_err(|problem| problem_error(&problem))?;
        let provider_only = || {
            self.grants.allowed(&engine, &orb).filter(|allowed| {
                let mut with_provider = allowed.clone();
                with_provider.provider.clone_from(&orb.provider);
                orb.capabilities().fits_within(&with_provider)
            })
        };
        if self.grants.check(&engine, &orb, self.system.now()) == Err(Pause::Widened) {
            if signs {
                if let Err(error) = self.grant_orb(&engine, &orb) {
                    tracing::warn!(?error, "a changed Orb's grant wasn't signed");
                }
            } else if let Some(mut allowed) = provider_only().filter(|_| granted) {
                allowed.provider.clone_from(&orb.provider);
                if let Err(error) = self.sign_orb_grant(&engine, &orb, &allowed) {
                    tracing::warn!(?error, "a changed Orb's grant wasn't signed");
                }
            } else {
                let author = match editor {
                    _ if by_orb => crate::grants::Author::Orb,
                    Editor::Plugin(plugin) => {
                        crate::grants::Author::Named(self.plugin_display_name(plugin))
                    }
                    Editor::Kernel => crate::grants::Author::Orb,
                };
                self.orb_edits
                    .note(&engine.manifest().id, &orb.id, &orb.capabilities(), author);
            }
        }
        self.changed();
        let thread = self.thread_of(&engine, id)?;
        Ok(self.public_orb(&orb, thread, self.orbs_held()))
    }

    /// Change what the default Orb asks with: its provider, its model and
    /// its effort, which this device keeps. It has no file, so it takes no
    /// other change.
    fn update_default_orb(&self, changes: AiOrbChanges) -> Result<AiOrb, ServiceError> {
        let AiOrbChanges {
            title,
            instructions,
            avatar,
            color,
            provider,
            model,
            effort,
            tools,
            triggers,
        } = changes;
        if title.is_some()
            || instructions.is_some()
            || avatar.is_some()
            || color.is_some()
            || tools.is_some()
            || triggers.is_some()
        {
            return Err(ServiceError::Failed(format!(
                "{DEFAULT_ORB_TITLE} has no file, so it takes only a provider, a model and an \
                 effort."
            )));
        }
        let cleared = |value: String| {
            let value = value.trim().to_owned();
            (!value.is_empty()).then_some(value)
        };
        self.change_default_orb(|next| {
            if let Some(provider) = provider {
                next.provider = cleared(provider);
            }
            if let Some(model) = model {
                let model = cleared(model);
                if model
                    .as_deref()
                    .is_some_and(|model| model.chars().any(char::is_control))
                {
                    return Err(ServiceError::InvalidProperty(PropertyProblem {
                        property: "model".to_owned(),
                        code: "invalid_model".to_owned(),
                    }));
                }
                next.model = model;
            }
            if let Some(effort) = kept_effort(effort, next.effort()) {
                next.set_effort(effort.map(file_effort));
            }
            Ok(())
        })
    }

    /// Let plain chats ask your first provider with its own model.
    pub(super) fn forget_default_choice(&self) {
        let mut settings = lock(&self.default_orb);
        let mut next = settings.current().clone();
        next.provider = None;
        next.model = None;
        if let Err(error) = settings.save(next) {
            tracing::warn!(%error, "the default Orb's settings weren't saved");
        }
    }

    /// Save the default Orb's settings as `change` leaves them.
    fn change_default_orb(
        &self,
        change: impl FnOnce(&mut settings::DefaultOrb) -> Result<(), ServiceError>,
    ) -> Result<AiOrb, ServiceError> {
        {
            let mut settings = lock(&self.default_orb);
            let mut next = settings.current().clone();
            change(&mut next)?;
            settings.save(next).map_err(|error| {
                tracing::warn!(%error, "the default Orb's settings weren't saved");
                ServiceError::Failed("Noura couldn't save that on this computer.".to_owned())
            })?;
        }
        self.changed();
        Ok(self.orbs()?.remove(0))
    }

    /// How hard the model of the Orb `id` reasons, as you chose it.
    pub(crate) fn orb_level(&self, id: &str) -> Result<Option<AiEffortLevel>, ServiceError> {
        if id == orb::DEFAULT_ORB_ID {
            let effort = lock(&self.default_orb).current().effort();
            return Ok(effort.map(models::public_level));
        }
        let object = self
            .orb_engine()?
            .read_object(id)
            .map_err(|error| orb_error(error, id))?;
        if object.object_type != orb::ORB_TYPE {
            return Err(ServiceError::NotFound(id.to_owned()));
        }
        let orb = orb::read_orb(&object).map_err(|problem| problem_error(&problem))?;
        Ok(orb.effort.map(models::public_level))
    }

    /// Set how hard the model of the Orb `id` reasons, or clear it. That
    /// asks for nothing its grant doesn't allow, so it needs no review.
    pub(crate) fn set_orb_level(
        &self,
        id: &str,
        level: Option<AiEffortLevel>,
        expected_revision: &str,
    ) -> Result<AiOrb, ServiceError> {
        let effort = level.map(models::file_level);
        if id == orb::DEFAULT_ORB_ID {
            return self.change_default_orb(|next| {
                next.set_effort(effort);
                Ok(())
            });
        }
        let effort = effort.map_or(Value::Null, |effort| {
            Value::String(effort.as_str().to_owned())
        });
        self.set_orb_property(id, "effort", effort, expected_revision)
    }

    /// The model and effort a plain chat's run asks `provider` with: the
    /// default Orb's, when that is the provider it names or, naming none,
    /// your first.
    pub(super) fn default_choice(&self, provider: &str) -> (Option<String>, Option<Effort>) {
        let default = lock(&self.default_orb).current().clone();
        let chosen = match &default.provider {
            Some(chosen) => chosen == provider,
            None => self
                .providers()
                .ok()
                .and_then(|providers| providers.first().map(|first| first.id == provider))
                .unwrap_or(false),
        };
        if chosen {
            (default.model.clone(), default.effort())
        } else {
            (None, None)
        }
    }

    /// Pause the Orb `id`, or let its triggers fire again.
    pub(crate) fn set_orb_paused(
        &self,
        id: &str,
        paused: bool,
        expected_revision: &str,
    ) -> Result<AiOrb, ServiceError> {
        self.set_orb_property(id, "paused", Value::Bool(paused), expected_revision)
    }

    /// Write one property that its grant doesn't cover to the Orb `id`'s
    /// file.
    fn set_orb_property(
        &self,
        id: &str,
        name: &str,
        value: Value,
        expected_revision: &str,
    ) -> Result<AiOrb, ServiceError> {
        let engine = self.orb_engine()?;
        let object = engine
            .read_object(id)
            .map_err(|error| orb_error(error, id))?;
        if object.object_type != orb::ORB_TYPE {
            return Err(ServiceError::NotFound(id.to_owned()));
        }
        let written = engine
            .update_object_checked(
                id,
                ObjectPatch {
                    title: None,
                    body: None,
                    properties: record_properties(&[(name, value)]),
                    remove_properties: Vec::new(),
                    expected_revision: expected_revision.to_owned(),
                },
                &orb::orb_registry(),
            )
            .map_err(|error| orb_error(error, id))?;
        let orb = orb::read_orb(&written.value).map_err(|problem| problem_error(&problem))?;
        self.changed();
        let thread = self.thread_of(&engine, id)?;
        Ok(self.public_orb(&orb, thread, self.orbs_held()))
    }

    /// Move the Orb `id`'s folder to the trash, or only its file when its
    /// folder isn't its own.
    pub(super) fn delete_orb(&self, id: &str, expected_revision: &str) -> Result<(), ServiceError> {
        let engine = self.orb_engine()?;
        let object = engine
            .read_object(id)
            .map_err(|error| orb_error(error, id))?;
        if object.object_type != orb::ORB_TYPE {
            return Err(ServiceError::NotFound(id.to_owned()));
        }
        if object.revision != expected_revision {
            return Err(ServiceError::RevisionConflict(id.to_owned()));
        }
        if self.orb_busy(id) {
            return Err(ServiceError::Failed(
                "Stop the Orb's run before you delete it.".to_owned(),
            ));
        }
        let home = orb::orb_home(&object.relative_path);
        let own_folder = !home.is_empty() && home.rsplit('/').next() == Some(object.title.as_str());
        let path = if own_folder {
            home
        } else {
            object.relative_path.as_str()
        };
        engine.trash_path(path).map_err(service_error)?;
        self.changed();
        Ok(())
    }
}

/// The change `effort` that `update-orb` makes to an Orb set to `now`. An
/// interface without the levels above High shows them as High, so a plugin
/// that sends High back means the level as it is.
fn kept_effort(effort: Option<Option<AiEffort>>, now: Option<Effort>) -> Option<Option<AiEffort>> {
    let high = effort == Some(Some(AiEffort::High));
    effort.filter(|_| !(high && now.is_some_and(|now| now > Effort::High)))
}

/// An effort as an Orb's file names it.
pub(super) fn file_effort(effort: AiEffort) -> Effort {
    match effort {
        AiEffort::Off => Effort::Off,
        AiEffort::Low => Effort::Low,
        AiEffort::Medium => Effort::Medium,
        AiEffort::High => Effort::High,
    }
}

/// Starter template used when creating an Orb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrbTemplate {
    Blank,
    DailyBriefing,
}

fn orb_env_ref(orb_id: &str, var_name: &str) -> String {
    format!("orb-env/{orb_id}/{var_name}")
}

/// `text`, a trigger or a schedule in words such as `every day at 8:00`,
/// as an Orb's file writes it, or as it is when Noura can't read it.
fn written_trigger(text: &str) -> String {
    let text = text.trim();
    if let Ok(parsed) = orb::Trigger::parse(text) {
        parsed.canonical()
    } else if let Ok(schedule) = orb::parse_schedule_words(text) {
        format!("schedule {}", schedule.pattern())
    } else {
        text.to_owned()
    }
}

/// Status of an Orb's `Heartbeat.md` for a scheduled run.
pub(super) enum Heartbeat {
    /// `Heartbeat.md` has actionable items to send.
    Checklist(String),
    /// `Heartbeat.md` exists with no actionable items (or is missing on an
    /// Orb with empty instructions): skip the LLM call completely (0 tokens).
    Empty,
    /// `Heartbeat.md` is missing, and the Orb has its own instructions.
    Missing,
}

/// Inspect the Orb's `Heartbeat.md` so empty/headings-only checklists skip
/// scheduled runs with zero tokens.
pub(super) fn heartbeat_status(engine: &WorkspaceEngine, orb: &Orb) -> Heartbeat {
    let path = orb::beside(&orb.relative_path, orb::HEARTBEAT_FILE);
    match note_body(engine, &path) {
        Some(body) => {
            if orb::heartbeat_has_items(&body) {
                Heartbeat::Checklist(cut(body.trim(), MAX_MEMORY_CHARS))
            } else {
                Heartbeat::Empty
            }
        }
        None => {
            if orb.instructions.trim().is_empty() {
                Heartbeat::Empty
            } else {
                Heartbeat::Missing
            }
        }
    }
}

/// The checklist in the Orb's `Heartbeat.md`, as a scheduled run's
/// message, when the file has one.
#[allow(dead_code)]
pub(super) fn heartbeat(engine: &WorkspaceEngine, orb: &Orb) -> Option<String> {
    match heartbeat_status(engine, orb) {
        Heartbeat::Checklist(body) => Some(body),
        Heartbeat::Empty | Heartbeat::Missing => None,
    }
}

/// The message a trigger's event gives the Orb: what happened and, when
/// the Orb may read it, the object's title, link and body.
pub(super) fn event_message(
    engine: &WorkspaceEngine,
    orb: &Orb,
    title: &str,
    object: Option<&str>,
) -> String {
    let mut message = title.to_owned();
    let Some(object) = object.and_then(|id| engine.read_object(id).ok()) else {
        return message;
    };
    if !may_read(engine, orb, &object.relative_path) {
        message.push_str(" · an object your reads don't include");
        return message;
    }
    message.push_str(&format!(" · [[{}]]", object.title));
    if !object.body.trim().is_empty() {
        message.push_str("\n\n");
        message.push_str(&cut(object.body.trim(), MAX_READ_CHARS));
    }
    message
}

/// Write `changes` to the run record `id`, last seen at `hint`. The write
/// reads the record's file, not the index, so it lands while the index
/// refuses writes, as chat writes do. Returns where the record is.
pub(super) fn update_record(
    engine: &WorkspaceEngine,
    id: &str,
    hint: Option<&str>,
    changes: &[(&str, Value)],
) -> Result<String, CoreError> {
    let written = engine.update_run_record(id, hint, |record| {
        record.properties.extend(record_properties(changes));
    })?;
    Ok(written.relative_path)
}

/// [`update_record`] with the changes that `decide` picks for the record
/// as its file holds it now, so a write decided on an older read can't
/// undo what another device wrote since. A file that no longer holds a
/// valid record stays as it is.
pub(super) fn decide_record(
    engine: &WorkspaceEngine,
    id: &str,
    hint: Option<&str>,
    decide: impl FnOnce(&OrbRun) -> Vec<(&'static str, Value)>,
) -> Result<(), CoreError> {
    engine.update_run_record(id, hint, |record| {
        if let Ok(run) = orb::read_orb_run(record) {
            let changes = decide(&run);
            record.properties.extend(record_properties(&changes));
        }
    })?;
    Ok(())
}

/// What a queued run's record holds once you stop it, at `finished`.
pub(super) fn stopped_while_queued(finished: String) -> Vec<(&'static str, Value)> {
    vec![
        (
            "status",
            Value::String(RunStatus::Cancelled.as_str().to_owned()),
        ),
        ("stop_requested", Value::Bool(false)),
        ("finished", Value::String(finished)),
    ]
}

/// Rename the Orb `object` to `title`: its folder, when the folder is its
/// own, and its file.
fn rename(
    engine: &WorkspaceEngine,
    object: &WorkspaceObject,
    title: &str,
) -> Result<WorkspaceObject, ServiceError> {
    let name = workspace_format::normalize_file_name(title);
    if name.is_empty() {
        return Err(ServiceError::Failed("Give the Orb a name.".to_owned()));
    }
    let home = orb::orb_home(&object.relative_path).to_owned();
    let own_folder = !home.is_empty() && home.rsplit('/').next() == Some(object.title.as_str());
    let (folder, file) = if own_folder {
        let parent = orb::orb_home(&home);
        let folder = if parent.is_empty() {
            name.clone()
        } else {
            format!("{parent}/{name}")
        };
        if engine.root().join(&folder).exists() {
            return Err(ServiceError::AlreadyExists(folder));
        }
        engine.move_folder(&home, &folder).map_err(service_error)?;
        let moved = format!("{folder}/{}.md", object.title);
        (folder, moved)
    } else {
        (home, object.relative_path.clone())
    };
    let destination = if folder.is_empty() {
        format!("{name}.md")
    } else {
        format!("{folder}/{name}.md")
    };
    if destination != file {
        engine
            .move_file(&file, &destination)
            .map_err(service_error)?;
    }
    engine.read_object(&object.id).map_err(service_error)
}

/// An error from a read or write of the Orb `id`'s file, for the plugin.
fn orb_error(error: CoreError, id: &str) -> ServiceError {
    match error.code.as_str() {
        "object_not_found" | "not_found" => ServiceError::NotFound(id.to_owned()),
        "revision_conflict" => ServiceError::RevisionConflict(id.to_owned()),
        "identity_conflict" => ServiceError::IdentityConflict(id.to_owned()),
        _ => service_error(error),
    }
}

/// A run record as a plugin sees it.
pub(super) fn public_run(run: &OrbRun) -> AiOrbRun {
    AiOrbRun {
        id: run.id.clone(),
        orb: run.orb_id.clone(),
        thread: run.chat_id.clone(),
        title: run.title.clone(),
        started_by: match run.started_by {
            StartedBy::You => AiOrbStart::You,
            StartedBy::Schedule => AiOrbStart::Schedule,
            StartedBy::Event => AiOrbStart::Event,
        },
        trigger: run.trigger.clone(),
        status: public_status(run.status),
        status_label: super::copy::run_status(run.status, run.quiet).to_owned(),
        started: run.started.clone().unwrap_or_default(),
        finished: run.finished.clone(),
        duration: super::home::run_duration(run),
        place: None,
        changed_files: 0,
        sources: 0,
        tool_calls: run.tool_calls,
        error_code: run.error_code.clone(),
        quiet: run.quiet,
    }
}

/// A run's status as a plugin sees it.
pub(super) fn public_status(status: RunStatus) -> AiOrbRunStatus {
    match status {
        RunStatus::Queued | RunStatus::Running => AiOrbRunStatus::Running,
        // The `ai` interface has no waiting run yet: one stopped at a
        // limit, which you may continue, reads as interrupted.
        RunStatus::Waiting => AiOrbRunStatus::Interrupted,
        RunStatus::Succeeded => AiOrbRunStatus::Succeeded,
        RunStatus::Failed => AiOrbRunStatus::Failed,
        RunStatus::Interrupted => AiOrbRunStatus::Interrupted,
        RunStatus::Cancelled => AiOrbRunStatus::Cancelled,
    }
}

/// The chats of the runs a quit left `running` in the workspace,
/// whose messages stay as the quit left them until Noura takes the runs up.
pub(super) fn left_running(engine: &WorkspaceEngine) -> std::collections::HashSet<String> {
    runs(engine, None)
        .unwrap_or_default()
        .into_iter()
        .filter(|run| run.status == RunStatus::Running)
        .map(|run| run.chat_id)
        .collect()
}

/// Whether the thread holds a message of yours from the run `run` to
/// answer again.
pub(super) fn asked(messages: &[local_core::ChatMessage], run: &str) -> bool {
    messages.iter().any(|message| {
        message.run_id == run
            && message.kind == ChatMessageKind::User
            && message.status == ChatMessageStatus::Completed
    })
}
