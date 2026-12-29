//! Orbs: personal agents that live in the workspace as files. An Orb is a
//! managed Markdown object of type `orb` whose body holds its instructions
//! and whose frontmatter holds its look, its provider, the tools it runs,
//! what it reads, its memory and its triggers. Each run of an Orb leaves an
//! `orb-run` record beside it.
//!
//! This module holds the parts of the format that need no filesystem: the
//! two schemas, the rules an Orb's properties follow beyond them, the
//! trigger grammar, schedule times, trigger keys and the layout of an Orb's
//! folder. The folder borrows OpenClaw's agent workspace conventions: the
//! instructions file, `Memory.md` for what the Orb keeps, and
//! `Heartbeat.md` for the checklist its scheduled runs follow. See
//! `docs/workspace-format/v1.md` § Orbs.

use std::{collections::BTreeSet, str::FromStr};

use croner::{Cron, parser::CronParser, parser::Seconds};
use jiff::{Timestamp, Zoned, tz::TimeZone};
use serde_json::Value;

use crate::{
    ObjectTypeRegistry, PropertyError, PropertySchema, WorkspaceObject, normalize_file_name,
    valid_object_id, valid_plugin_id,
};

/// The type of an Orb's own file.
pub const ORB_TYPE: &str = "orb";

/// The type of a record of one run of an Orb.
pub const ORB_RUN_TYPE: &str = "orb-run";

/// The folder Noura creates Orbs in. Each Orb gets a folder of its own
/// inside it, named after the Orb.
pub const ORBS_FOLDER: &str = "Orbs";

/// The file beside an Orb that holds what it remembers, as OpenClaw's
/// `MEMORY.md` does.
pub const MEMORY_FILE: &str = "Memory.md";

/// The file beside an Orb that holds the checklist its scheduled runs
/// follow, as OpenClaw's `HEARTBEAT.md` does.
pub const HEARTBEAT_FILE: &str = "Heartbeat.md";

/// The folder beside an Orb that holds its run records, one folder per
/// day.
pub const RUNS_FOLDER: &str = "Runs";

/// What an Orb answers when a scheduled run finds nothing to report, as
/// OpenClaw's heartbeat did. A run whose last answer is only this, or
/// [`NO_REPLY`], is quiet.
pub const HEARTBEAT_OK: &str = "HEARTBEAT_OK";

/// The token OpenClaw uses for a quiet answer today.
pub const NO_REPLY: &str = "NO_REPLY";

/// Maximum characters of accompanying note allowed on a quiet
/// `HEARTBEAT_OK` / `NO_REPLY` reply (matching OpenClaw's `ackMaxChars`).
pub const ACK_MAX_CHARS: usize = 300;

/// The Orb that a chat without `orb_id` belongs to: plain chats from
/// before Orbs, and every chat you start outside one. It has no file.
pub const DEFAULT_ORB_ID: &str = "orb_00000000000000000000000000";

/// The fewest minutes between two times of a schedule trigger.
pub const MIN_SCHEDULE_MINUTES: i64 = 5;

/// The longest tool name providers take.
const MAX_TOOL_NAME: usize = 64;

/// Between a plugin's ID and its tool's name in a tool name.
const TOOL_SEPARATOR: &str = "__";

/// The longest avatar, in characters: an emoji or a few letters.
const MAX_AVATAR_CHARS: usize = 16;

/// The longest routine title, in characters.
pub const MAX_ROUTINE_TITLE_CHARS: usize = 100;

/// The longest routine task, in characters.
pub const MAX_ROUTINE_TASK_CHARS: usize = 2_000;

/// The schema of an Orb, in canonical order.
pub const ORB_SCHEMA: &str = r#"{"properties":[
  {"name":"avatar","kind":"string","nullable":true},
  {"name":"color","kind":{"enum":["red","orange","yellow","green","blue","purple","brown","gray"]},"nullable":true},
  {"name":"provider","kind":"string","nullable":true},
  {"name":"model","kind":"string","nullable":true},
  {"name":"effort","kind":{"enum":["off","low","medium","high","xhigh","max"]},"nullable":true},
  {"name":"tools","kind":{"list":"string"},"default":[]},
  {"name":"reads","kind":{"list":{"reference":"*"}},"default":[]},
  {"name":"writes","kind":{"list":"string"},"default":[]},
  {"name":"memory","kind":{"reference":"*"},"nullable":true},
  {"name":"triggers","kind":{"list":"string"},"default":[]},
  {"name":"routines","kind":{"list":{"object":[
    {"name":"id","kind":"string"},
    {"name":"title","kind":"string"},
    {"name":"trigger","kind":"string"},
    {"name":"task","kind":"string","nullable":true},
    {"name":"enabled","kind":"boolean"}
  ]}},"default":[]},
  {"name":"network","kind":{"list":"string"},"default":[]},
  {"name":"connectors","kind":{"list":"string"},"default":[]},
  {"name":"env","kind":{"list":"string"},"default":[]},
  {"name":"code","kind":"boolean","default":false},
  {"name":"browser","kind":"boolean","default":false},
  {"name":"full_access","kind":"boolean","default":false},
  {"name":"approval","kind":{"enum":["auto","ask"]},"default":"auto"},
  {"name":"paused","kind":"boolean","default":false}
]}"#;

/// The schema of a run record, in canonical order.
pub const ORB_RUN_SCHEMA: &str = r#"{"properties":[
  {"name":"orb_id","kind":{"id":"orb"}},
  {"name":"chat_id","kind":{"id":"chat"}},
  {"name":"title","kind":"string","nullable":true},
  {"name":"started_by","kind":{"enum":["you","schedule","event"]}},
  {"name":"trigger","kind":"string","nullable":true},
  {"name":"trigger_key","kind":"string","nullable":true},
  {"name":"object_id","kind":"string","nullable":true},
  {"name":"slot","kind":"date","nullable":true},
  {"name":"status","kind":{"enum":["queued","running","waiting","succeeded","failed","interrupted","cancelled"]}},
  {"name":"error_code","kind":"string","nullable":true},
  {"name":"tool_calls","kind":"number","default":0},
  {"name":"quiet","kind":"boolean","default":false},
  {"name":"resumed","kind":"number","default":0},
  {"name":"step","kind":"number","default":0},
  {"name":"executor","kind":"string","nullable":true},
  {"name":"epoch","kind":"number","default":0},
  {"name":"step_epochs","kind":{"list":"number"},"default":[]},
  {"name":"turn","kind":"number","nullable":true},
  {"name":"manifest_version","kind":"number","nullable":true},
  {"name":"toolchains","kind":{"list":"string"},"default":[]},
  {"name":"programs","kind":{"list":"string"},"default":[]},
  {"name":"rebuildable","kind":{"list":{"object":[
    {"name":"path","kind":"string"},
    {"name":"lockfile","kind":"string"},
    {"name":"command","kind":"string"}
  ]}},"default":[]},
  {"name":"base_archive","kind":"string","nullable":true},
  {"name":"delta_archive","kind":"string","nullable":true},
  {"name":"browser_state","kind":"string","nullable":true},
  {"name":"budgets","kind":"number","default":1},
  {"name":"limit","kind":{"enum":["rounds","time","tokens","money","denials","question"]},"nullable":true},
  {"name":"input_tokens","kind":"number","default":0},
  {"name":"output_tokens","kind":"number","default":0},
  {"name":"seconds","kind":"number","default":0},
  {"name":"denials","kind":"number","default":0},
  {"name":"finished","kind":"date","nullable":true},
  {"name":"undo","kind":{"enum":["undoing","undone","expired"]},"nullable":true},
  {"name":"services","kind":{"list":"string"},"default":[]},
  {"name":"place","kind":"string","nullable":true},
  {"name":"moved_line","kind":"string","nullable":true},
  {"name":"continued_line","kind":"string","nullable":true},
  {"name":"untrusted","kind":{"list":{"object":[
    {"name":"step","kind":"number"},
    {"name":"label","kind":{"enum":["web","member","plugin","mcp","command","download","browser"]}},
    {"name":"source","kind":"string"}
  ]}},"default":[]},
  {"name":"stop_requested","kind":"boolean","default":false}
]}"#;

/// The schema of an Orb.
pub fn orb_schema() -> PropertySchema {
    serde_json::from_str(ORB_SCHEMA).expect("the Orb schema is a schema declaration")
}

/// The schema of a run record.
pub fn orb_run_schema() -> PropertySchema {
    serde_json::from_str(ORB_RUN_SCHEMA).expect("the run schema is a schema declaration")
}

/// A registry that holds the Orb and run record schemas, for the service
/// that writes them whether or not the plugin that registers them runs.
pub fn orb_registry() -> ObjectTypeRegistry {
    let mut registry = ObjectTypeRegistry::new();
    registry
        .register(ORB_TYPE, orb_schema())
        .expect("the Orb schema registers");
    registry
        .register(ORB_RUN_TYPE, orb_run_schema())
        .expect("the run schema registers");
    registry
}

/// An Orb as its file holds it, checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Orb {
    pub id: String,
    /// Its name: the file's name without `.md`.
    pub title: String,
    pub relative_path: String,
    pub revision: String,
    /// The file's body: what the Orb does, in your words.
    pub instructions: String,
    pub avatar: Option<String>,
    pub color: Option<String>,
    /// A provider ID on this device, or none for your first provider.
    pub provider: Option<String>,
    /// A model in place of the provider's own, or none.
    pub model: Option<String>,
    /// How hard its model reasons, or none for the model's own default.
    pub effort: Option<Effort>,
    /// The tools it runs without asking.
    pub tools: Vec<ToolPattern>,
    /// The links its read tool and its trigger messages may follow. Empty
    /// means the whole workspace.
    pub reads: Vec<String>,
    /// The links to the folders and objects it may change, each between
    /// `[[` and `]]`, or [`EVERYTHING`] for the whole workspace. Empty
    /// means none.
    pub writes: Vec<String>,
    /// The link to its memory file, between `[[` and `]]`.
    pub memory: Option<String>,
    pub triggers: Vec<Trigger>,
    /// Named, per-task, toggleable routines.
    pub routines: Vec<Routine>,
    /// The hosts its web, code and connector calls may reach, beyond web
    /// search and page reads.
    pub network: Vec<String>,
    /// The connectors it may call, by connector ID.
    pub connectors: Vec<String>,
    /// Approved OS-keychain credential env var names injected into child commands.
    pub env: Vec<String>,
    /// Whether it may run code in Noura's sandbox (ADR 0011).
    pub code: bool,
    /// Whether it may use a browser.
    pub browser: bool,
    /// Whether its code and browser run without the sandbox.
    pub full_access: bool,
    /// Whether it asks before changes you can undo.
    pub approval: ApprovalMode,
    /// You paused it: none of its triggers fire.
    pub paused: bool,
}

/// A named, toggleable routine of an Orb.
#[derive(Debug, Clone, PartialEq)]
pub struct Routine {
    /// Stable identifier unique within the Orb (1..=64 ASCII letters, digits,
    /// `_` or `-`).
    pub id: String,
    /// Short human-facing title (single line, 1..=100 chars).
    pub title: String,
    /// Schedule, event or watch trigger.
    pub trigger: Trigger,
    /// Optional task instructions for this routine (up to 2,000 chars).
    pub task: Option<String>,
    /// Whether this routine is active.
    pub enabled: bool,
}

impl Routine {
    /// The routine as an Orb's frontmatter holds it.
    pub fn value(&self) -> Value {
        serde_json::json!({
            "id": self.id,
            "title": self.title,
            "trigger": self.trigger.canonical(),
            "task": self.task,
            "enabled": self.enabled,
        })
    }
}

/// Whether `id` is a valid routine identifier: 1 to 64 ASCII letters, digits,
/// `_` or `-`.
pub fn valid_routine_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// Why an Orb's file doesn't make an Orb, naming the first property that
/// fails, in declared order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrbProblem {
    pub property: String,
    /// A schema code (`wrong_type`, `not_allowed`, `invalid_date`,
    /// `invalid_reference`) or an Orb rule's code: `invalid_avatar`,
    /// `invalid_provider`, `invalid_model`, `invalid_tool`,
    /// `duplicate_tool`, `invalid_trigger`, `schedule_too_frequent`,
    /// `duplicate_trigger`, `invalid_write`, `duplicate_write`,
    /// `invalid_host`, `duplicate_host`, `invalid_connector` or
    /// `duplicate_connector`.
    pub code: String,
}

impl OrbProblem {
    fn new(property: &str, code: &str) -> Self {
        Self {
            property: property.to_owned(),
            code: code.to_owned(),
        }
    }
}

impl std::fmt::Display for OrbProblem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.property, self.code)
    }
}

impl From<PropertyError> for OrbProblem {
    fn from(error: PropertyError) -> Self {
        let (property, code) = match error {
            PropertyError::WrongType { property } => (property, "wrong_type"),
            PropertyError::NotAllowed { property } => (property, "not_allowed"),
            PropertyError::InvalidDate { property } => (property, "invalid_date"),
            PropertyError::InvalidReference { property } => (property, "invalid_reference"),
        };
        Self {
            property,
            code: code.to_owned(),
        }
    }
}

/// Read the Orb `object` holds: its properties pass the Orb schema, which
/// adds the defaults they lack, then the Orb rules. Unknown properties are
/// left alone.
pub fn read_orb(object: &WorkspaceObject) -> Result<Orb, OrbProblem> {
    if object.object_type != ORB_TYPE || !valid_object_id(&object.id, ORB_TYPE) {
        return Err(OrbProblem::new("type", "wrong_type"));
    }
    let mut checked = object.clone();
    orb_registry().normalize(&mut checked)?;
    let properties = &checked.properties;
    let avatar = optional_string(properties.get("avatar"));
    if let Some(avatar) = &avatar
        && (avatar.trim().is_empty()
            || avatar.chars().count() > MAX_AVATAR_CHARS
            || avatar.chars().any(char::is_control))
    {
        return Err(OrbProblem::new("avatar", "invalid_avatar"));
    }
    let color = optional_string(properties.get("color"));
    let provider = optional_string(properties.get("provider"));
    if provider.as_deref().is_some_and(|value| !single_line(value)) {
        return Err(OrbProblem::new("provider", "invalid_provider"));
    }
    let model = optional_string(properties.get("model"));
    if model.as_deref().is_some_and(|value| !single_line(value)) {
        return Err(OrbProblem::new("model", "invalid_model"));
    }
    // The schema allows only the four words.
    let effort = properties
        .get("effort")
        .and_then(Value::as_str)
        .and_then(Effort::parse);
    let mut tools = Vec::new();
    for name in strings(properties.get("tools")) {
        let pattern =
            ToolPattern::parse(&name).ok_or_else(|| OrbProblem::new("tools", "invalid_tool"))?;
        if tools.contains(&pattern) {
            return Err(OrbProblem::new("tools", "duplicate_tool"));
        }
        tools.push(pattern);
    }
    let links = |name: &str| -> Vec<String> {
        strings(properties.get(name))
            .iter()
            .filter_map(|value| crate::links::property_link(value).map(str::to_owned))
            .collect()
    };
    let reads = links("reads");
    let mut writes = Vec::new();
    for text in strings(properties.get("writes")) {
        let write = if text == EVERYTHING {
            text
        } else {
            crate::links::property_link(&text)
                .filter(|link| *link != EVERYTHING)
                .map(str::to_owned)
                .ok_or_else(|| OrbProblem::new("writes", "invalid_write"))?
        };
        if writes.contains(&write) {
            return Err(OrbProblem::new("writes", "duplicate_write"));
        }
        writes.push(write);
    }
    let memory = properties
        .get("memory")
        .and_then(Value::as_str)
        .and_then(crate::links::property_link)
        .map(str::to_owned);
    let mut triggers = Vec::new();
    let mut seen = BTreeSet::new();
    for text in strings(properties.get("triggers")) {
        let trigger = Trigger::parse(&text).map_err(|code| OrbProblem::new("triggers", code))?;
        if !seen.insert(trigger.canonical()) {
            return Err(OrbProblem::new("triggers", "duplicate_trigger"));
        }
        triggers.push(trigger);
    }
    let mut routines = Vec::new();
    let mut seen_routines = BTreeSet::new();
    if let Some(entries) = properties.get("routines").and_then(Value::as_array) {
        for entry in entries {
            let Some(id) = entry.get("id").and_then(Value::as_str) else {
                return Err(OrbProblem::new("routines", "wrong_type"));
            };
            if !valid_routine_id(id) {
                return Err(OrbProblem::new("routines", "invalid_routine"));
            }
            if !seen_routines.insert(id.to_owned()) {
                return Err(OrbProblem::new("routines", "duplicate_routine"));
            }
            let Some(title) = entry.get("title").and_then(Value::as_str) else {
                return Err(OrbProblem::new("routines", "wrong_type"));
            };
            if !single_line(title) || title.chars().count() > MAX_ROUTINE_TITLE_CHARS {
                return Err(OrbProblem::new("routines", "invalid_routine"));
            }
            let Some(trigger_text) = entry.get("trigger").and_then(Value::as_str) else {
                return Err(OrbProblem::new("routines", "wrong_type"));
            };
            let trigger =
                Trigger::parse(trigger_text).map_err(|code| OrbProblem::new("routines", code))?;
            let task = match entry.get("task") {
                None | Some(Value::Null) => None,
                Some(Value::String(text)) => {
                    let trimmed = text.trim();
                    if trimmed.is_empty() {
                        None
                    } else if trimmed.chars().count() > MAX_ROUTINE_TASK_CHARS {
                        return Err(OrbProblem::new("routines", "invalid_routine"));
                    } else {
                        Some(trimmed.to_owned())
                    }
                }
                Some(_) => return Err(OrbProblem::new("routines", "wrong_type")),
            };
            let Some(enabled) = entry.get("enabled").and_then(Value::as_bool) else {
                return Err(OrbProblem::new("routines", "wrong_type"));
            };
            routines.push(Routine {
                id: id.to_owned(),
                title: title.trim().to_owned(),
                trigger,
                task,
                enabled,
            });
        }
    }
    let network = distinct(properties.get("network"), "network", "host", valid_host)?;
    let connectors = distinct(
        properties.get("connectors"),
        "connectors",
        "connector",
        valid_plugin_id,
    )?;
    let env = distinct(properties.get("env"), "env", "env", valid_env_var)?;
    let flag = |name: &str| {
        properties
            .get(name)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    let (code, browser, full_access) = (flag("code"), flag("browser"), flag("full_access"));
    // The schema allows only the two words.
    let approval = properties
        .get("approval")
        .and_then(Value::as_str)
        .and_then(ApprovalMode::parse)
        .unwrap_or_default();
    let paused = properties
        .get("paused")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Ok(Orb {
        id: object.id.clone(),
        title: object.title.clone(),
        relative_path: object.relative_path.clone(),
        revision: object.revision.clone(),
        instructions: object.body.clone(),
        avatar,
        color,
        provider,
        model,
        effort,
        tools,
        reads,
        writes,
        memory,
        triggers,
        routines,
        network,
        connectors,
        env,
        code,
        browser,
        full_access,
        approval,
        paused,
    })
}

/// The values of the list `value`, each passing `valid`, none twice.
/// Fails with `invalid_<what>` or `duplicate_<what>` on `property`.
fn distinct(
    value: Option<&Value>,
    property: &str,
    what: &str,
    valid: fn(&str) -> bool,
) -> Result<Vec<String>, OrbProblem> {
    let mut values = Vec::new();
    for text in strings(value) {
        if !valid(&text) {
            return Err(OrbProblem::new(property, &format!("invalid_{what}")));
        }
        if values.contains(&text) {
            return Err(OrbProblem::new(property, &format!("duplicate_{what}")));
        }
        values.push(text);
    }
    Ok(values)
}

/// Whether `name` is an allowed OS-keychain credential env var binding:
/// uppercase ASCII letters, digits and underscores, starting with a letter or
/// underscore, at most 64 bytes, and not a reserved system/proxy/loader/Noura var.
pub fn valid_env_var(name: &str) -> bool {
    let ok_chars = !name.is_empty()
        && name.len() <= 64
        && name
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_uppercase() || *b == b'_')
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
    if !ok_chars {
        return false;
    }
    if name.starts_with("NOURA_") || name.starts_with("LD_") || name.starts_with("DYLD_") {
        return false;
    }
    !matches!(
        name,
        "PATH"
            | "HOME"
            | "USER"
            | "SHELL"
            | "TMPDIR"
            | "TEMP"
            | "TMP"
            | "PWD"
            | "HTTP_PROXY"
            | "HTTPS_PROXY"
            | "ALL_PROXY"
            | "NO_PROXY"
            | "SSL_CERT_FILE"
            | "CURL_CA_BUNDLE"
            | "REQUESTS_CA_BUNDLE"
            | "NODE_EXTRA_CA_CERTS"
            | "NODE_USE_ENV_PROXY"
            | "NODE_OPTIONS"
            | "PYTHONPATH"
            | "PYTHONHOME"
            | "GIT_CONFIG_COUNT"
            | "GIT_CONFIG_KEY_0"
            | "GIT_CONFIG_VALUE_0"
    )
}

/// Whether `host` is a host name as `network` lists it: lowercase ASCII
/// labels of letters, digits and inner hyphens, one dot apart, at most
/// 253 bytes, optionally after `*.` for every name under it.
pub fn valid_host(host: &str) -> bool {
    let name = host.strip_prefix("*.").unwrap_or(host);
    !name.is_empty()
        && host.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
}

/// The `writes` entry that means the whole workspace.
pub const EVERYTHING: &str = "*";

/// Whether an Orb asks before changes you can undo (`ask`) or only before
/// consequential ones (`auto`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ApprovalMode {
    #[default]
    Auto,
    Ask,
}

impl ApprovalMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Ask => "ask",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Auto, Self::Ask]
            .into_iter()
            .find(|mode| mode.as_str() == text)
    }
}

/// The tag the capability hash starts with.
pub const CAPABILITIES_TAG: &str = "noura.orb.capabilities.v1";

/// What an Orb may do: its capability fields, which a grant approves.
/// Each list holds its values in canonical form, sorted, so the order the
/// file lists them in doesn't count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    pub tools: Vec<String>,
    /// Empty means the whole workspace.
    pub reads: Vec<String>,
    /// [`EVERYTHING`] means the whole workspace; empty means none.
    pub writes: Vec<String>,
    pub triggers: Vec<String>,
    pub network: Vec<String>,
    pub connectors: Vec<String>,
    pub env: Vec<String>,
    pub code: bool,
    pub browser: bool,
    pub full_access: bool,
    pub approval: ApprovalMode,
    pub provider: Option<String>,
}

fn sorted(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values.dedup();
    values
}

impl Orb {
    /// The Orb's capability fields.
    pub fn capabilities(&self) -> Capabilities {
        let writes = if self.writes.iter().any(|write| write == EVERYTHING) {
            vec![EVERYTHING.to_owned()]
        } else {
            sorted(self.writes.clone())
        };
        let triggers = sorted(
            self.triggers
                .iter()
                .map(Trigger::canonical)
                .chain(
                    self.routines
                        .iter()
                        .filter(|routine| routine.enabled)
                        .map(|routine| routine.trigger.canonical()),
                )
                .collect(),
        );
        Capabilities {
            tools: sorted(self.tools.iter().map(ToString::to_string).collect()),
            reads: sorted(self.reads.clone()),
            writes,
            triggers,
            network: sorted(self.network.clone()),
            connectors: sorted(self.connectors.clone()),
            env: sorted(self.env.clone()),
            code: self.code,
            browser: self.browser,
            full_access: self.full_access,
            approval: self.approval,
            provider: self.provider.clone(),
        }
    }
}

/// The capability fields' names, in the order the hash and the JSON form
/// take them.
const CAPABILITY_FIELDS: [&str; 12] = [
    "tools",
    "reads",
    "writes",
    "triggers",
    "network",
    "connectors",
    "env",
    "code",
    "browser",
    "full_access",
    "approval",
    "provider",
];

impl Capabilities {
    /// The capability fields' names, in the order the hash and the JSON
    /// form take them.
    pub fn field_names() -> &'static [&'static str; 12] {
        &CAPABILITY_FIELDS
    }

    /// Each field's values as text, in [`CAPABILITY_FIELDS`] order: a list
    /// field's values, a flag's `true` or `false`, `approval`'s word, and
    /// none or one provider.
    fn fields(&self) -> [Vec<&str>; 12] {
        fn list(values: &[String]) -> Vec<&str> {
            values.iter().map(String::as_str).collect()
        }
        let flag = |on: bool| vec![if on { "true" } else { "false" }];
        [
            list(&self.tools),
            list(&self.reads),
            list(&self.writes),
            list(&self.triggers),
            list(&self.network),
            list(&self.connectors),
            list(&self.env),
            flag(self.code),
            flag(self.browser),
            flag(self.full_access),
            vec![self.approval.as_str()],
            self.provider.as_deref().into_iter().collect(),
        ]
    }

    /// The capability hash: BLAKE3 over the tag, as one length byte and its
    /// ASCII, then each field in [`CAPABILITY_FIELDS`] order, as a
    /// big-endian `u32` count of values and each value as a big-endian
    /// `u32` byte length and its UTF-8. A flag holds `true` or `false`,
    /// `approval` its word, and `provider` none or one value.
    pub fn hash(&self) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(&tag_frame(CAPABILITIES_TAG));
        for values in self.fields() {
            hasher.update(&(values.len() as u32).to_be_bytes());
            for value in values {
                hasher.update(&(value.len() as u32).to_be_bytes());
                hasher.update(value.as_bytes());
            }
        }
        *hasher.finalize().as_bytes()
    }

    /// The capabilities as one line of JSON, the form a grant records:
    /// every field in [`CAPABILITY_FIELDS`] order, no spaces, lists sorted,
    /// flags as booleans and `provider` as a string or `null`.
    pub fn to_json(&self) -> String {
        let text = |value: &str| serde_json::Value::String(value.to_owned()).to_string();
        let list = |values: &[String]| {
            let items: Vec<String> = values.iter().map(|value| text(value)).collect();
            format!("[{}]", items.join(","))
        };
        let parts = [
            list(&self.tools),
            list(&self.reads),
            list(&self.writes),
            list(&self.triggers),
            list(&self.network),
            list(&self.connectors),
            list(&self.env),
            self.code.to_string(),
            self.browser.to_string(),
            self.full_access.to_string(),
            text(self.approval.as_str()),
            self.provider
                .as_deref()
                .map_or_else(|| "null".to_owned(), text),
        ];
        let fields: Vec<String> = CAPABILITY_FIELDS
            .iter()
            .zip(parts)
            .map(|(name, value)| format!("\"{name}\":{value}"))
            .collect();
        format!("{{{}}}", fields.join(","))
    }

    /// The capabilities `text` holds in the form [`Capabilities::to_json`]
    /// writes, and only that form: every value passes the Orb rules.
    pub fn from_json(text: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(text).ok()?;
        let object = value.as_object()?;
        let list = |name: &str| -> Option<Vec<String>> {
            object
                .get(name)?
                .as_array()?
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect()
        };
        let flag = |name: &str| object.get(name)?.as_bool();
        let tools = list("tools")?;
        if !tools.iter().all(|tool| {
            ToolPattern::parse(tool).is_some_and(|pattern| pattern.to_string() == *tool)
        }) {
            return None;
        }
        let triggers = list("triggers")?;
        if !triggers.iter().all(|trigger| {
            Trigger::parse(trigger).is_ok_and(|parsed| parsed.canonical() == *trigger)
        }) {
            return None;
        }
        let reads = list("reads")?;
        let writes = list("writes")?;
        let network = list("network")?;
        let connectors = list("connectors")?;
        let env = list("env")?;
        let named = |value: &String| single_line(value) && value.trim() == value;
        let provider = match object.get("provider")? {
            Value::Null => None,
            Value::String(provider) if single_line(provider) => Some(provider.clone()),
            _ => return None,
        };
        let valid = reads.iter().all(named)
            && writes.iter().all(named)
            && (writes.len() == 1 || !writes.iter().any(|write| write == EVERYTHING))
            && network.iter().all(|host| valid_host(host))
            && connectors
                .iter()
                .all(|connector| valid_plugin_id(connector))
            && env.iter().all(|name| valid_env_var(name));
        let capabilities = Self {
            tools,
            reads,
            writes,
            triggers,
            network,
            connectors,
            env,
            code: flag("code")?,
            browser: flag("browser")?,
            full_access: flag("full_access")?,
            approval: ApprovalMode::parse(object.get("approval")?.as_str()?)?,
            provider,
        };
        (valid && object.len() == CAPABILITY_FIELDS.len() && capabilities.to_json() == text)
            .then_some(capabilities)
    }

    /// The fields in which `self` reaches beyond `granted`, by name, in
    /// [`CAPABILITY_FIELDS`] order. None means `self` fits within the
    /// grant: every tool and host is covered by a granted pattern, the
    /// links, triggers and connectors are among the granted ones, the
    /// reads and writes reach no further, each flag is on only where the
    /// grant's is, `ask` stands where the grant says `auto` or `ask`, and
    /// the provider is the same.
    pub fn beyond(&self, granted: &Capabilities) -> Vec<&'static str> {
        let subset =
            |mine: &[String], theirs: &[String]| mine.iter().all(|value| theirs.contains(value));
        let tools = self.tools.iter().all(|tool| {
            let Some(tool) = ToolPattern::parse(tool) else {
                return false;
            };
            granted
                .tools
                .iter()
                .filter_map(|known| ToolPattern::parse(known))
                .any(|known| known.covers(&tool))
        });
        let reads = granted.reads.is_empty()
            || (!self.reads.is_empty() && subset(&self.reads, &granted.reads));
        let writes = granted.writes.iter().any(|write| write == EVERYTHING)
            || subset(&self.writes, &granted.writes);
        let network = self
            .network
            .iter()
            .all(|host| granted.network.iter().any(|known| host_covers(known, host)));
        let flag = |mine: bool, theirs: bool| !mine || theirs;
        let approval = self.approval == ApprovalMode::Ask || granted.approval == ApprovalMode::Auto;
        let fits = [
            tools,
            reads,
            writes,
            subset(&self.triggers, &granted.triggers),
            network,
            subset(&self.connectors, &granted.connectors),
            subset(&self.env, &granted.env),
            flag(self.code, granted.code),
            flag(self.browser, granted.browser),
            flag(self.full_access, granted.full_access),
            approval,
            self.provider == granted.provider,
        ];
        CAPABILITY_FIELDS
            .iter()
            .zip(fits)
            .filter(|(_, fits)| !fits)
            .map(|(name, _)| *name)
            .collect()
    }

    /// Whether `self` fits within `granted`, as [`Capabilities::beyond`]
    /// judges.
    pub fn fits_within(&self, granted: &Capabilities) -> bool {
        self.beyond(granted).is_empty()
    }
}

/// Whether the `network` entry `granted` covers the host `host`: the same
/// entry, or a name under a granted `*.` pattern's domain.
pub fn host_covers(granted: &str, host: &str) -> bool {
    if granted == host {
        return true;
    }
    let Some(domain) = granted.strip_prefix("*.") else {
        return false;
    };
    host.strip_prefix("*.")
        .unwrap_or(host)
        .strip_suffix(domain)
        .is_some_and(|rest| rest.ends_with('.'))
}

/// A tag as the hashes and signatures of Orbs frame it: one byte holding
/// its length, then its ASCII.
pub fn tag_frame(tag: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(tag.len() + 1);
    out.push(u8::try_from(tag.len()).expect("a tag is shorter than 256 bytes"));
    out.extend_from_slice(tag.as_bytes());
    out
}

/// How hard an Orb's model reasons before it answers, as its file names
/// it. Each provider takes it in its own words, and a model that can't
/// reason takes none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Effort {
    /// No reasoning, for a model that can answer without it.
    Off,
    Low,
    Medium,
    High,
    /// Extra high, for the models that have a level between high and max.
    XHigh,
    Max,
}

impl Effort {
    /// Every effort, from least to most.
    pub const ALL: [Self; 6] = [
        Self::Off,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::XHigh,
        Self::Max,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::XHigh => "xhigh",
            Self::Max => "max",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|effort| effort.as_str() == text)
    }
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn optional_string(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn single_line(value: &str) -> bool {
    !value.trim().is_empty() && !value.chars().any(char::is_control)
}

/// A tool an Orb runs: `*` for every core tool, a bare core tool name
/// such as `read` or `bash`, one plugin tool `<plugin>__<tool>`, or every
/// tool of a plugin `<plugin>__*`. The `noura` plugin prefix is rejected.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToolPattern {
    All,
    Bare(String),
    Tool { plugin: String, tool: String },
    Plugin(String),
}

impl ToolPattern {
    /// The pattern `text` names, or none when it isn't one.
    pub fn parse(text: &str) -> Option<Self> {
        if text == EVERYTHING {
            return Some(Self::All);
        }
        if let Some((plugin, tool)) = text.split_once(TOOL_SEPARATOR) {
            if !valid_plugin_id(plugin) || plugin == "noura" {
                return None;
            }
            if tool == "*" {
                return Some(Self::Plugin(plugin.to_owned()));
            }
            let valid_tool = text.len() <= MAX_TOOL_NAME
                && tool.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                && tool.bytes().all(|byte| {
                    byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || matches!(byte, b'-' | b'_')
                });
            return valid_tool.then(|| Self::Tool {
                plugin: plugin.to_owned(),
                tool: tool.to_owned(),
            });
        }
        let valid_tool = text.len() <= MAX_TOOL_NAME
            && text.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            && text.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
            });
        valid_tool.then(|| Self::Bare(text.to_owned()))
    }

    /// Whether the tool the model sees as `name` falls under the pattern.
    pub fn matches(&self, name: &str) -> bool {
        match self {
            Self::All => !name.is_empty() && !name.contains(TOOL_SEPARATOR),
            Self::Bare(known) => known == name,
            Self::Tool {
                plugin: known,
                tool: named,
            } => name
                .split_once(TOOL_SEPARATOR)
                .is_some_and(|(plugin, tool)| known == plugin && named == tool),
            Self::Plugin(known) => name
                .split_once(TOOL_SEPARATOR)
                .is_some_and(|(plugin, tool)| known == plugin && !tool.is_empty()),
        }
    }
}

impl ToolPattern {
    /// Whether every tool `other` names falls under `self`.
    pub fn covers(&self, other: &ToolPattern) -> bool {
        match (self, other) {
            (Self::All, Self::All | Self::Bare(_)) => true,
            (Self::Bare(mine), Self::Bare(theirs)) => mine == theirs,
            (Self::Plugin(mine), Self::Plugin(theirs)) => mine == theirs,
            (Self::Plugin(mine), Self::Tool { plugin, .. }) => mine == plugin,
            (mine @ Self::Tool { .. }, theirs @ Self::Tool { .. }) => mine == theirs,
            _ => false,
        }
    }
}

impl std::fmt::Display for ToolPattern {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::All => write!(formatter, "{EVERYTHING}"),
            Self::Bare(tool) => write!(formatter, "{tool}"),
            Self::Tool { plugin, tool } => write!(formatter, "{plugin}{TOOL_SEPARATOR}{tool}"),
            Self::Plugin(plugin) => write!(formatter, "{plugin}{TOOL_SEPARATOR}*"),
        }
    }
}

/// What starts an Orb's run without you.
#[derive(Debug, Clone)]
pub enum Trigger {
    /// The times a 5-field cron pattern names, in this device's time zone,
    /// written `schedule 30 8 * * 1-5` or
    /// `schedule 30 8 * * 1-5 active_hours 08:00-18:00`.
    Schedule(Box<Schedule>),
    /// A plugin told Noura about an event, written `event
    /// transcription.finished`.
    Event(EventName),
    /// A workspace file matching a glob changed, written `watch Inbox/**`.
    Watch(String),
}

impl PartialEq for Trigger {
    fn eq(&self, other: &Self) -> bool {
        self.canonical() == other.canonical()
    }
}

impl Trigger {
    /// The trigger `text` names. Fails with `invalid_trigger`, or with
    /// `schedule_too_frequent` for a schedule whose times come less than
    /// [`MIN_SCHEDULE_MINUTES`] apart.
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let text = text.trim();
        let (keyword, rest) = text
            .split_once(char::is_whitespace)
            .ok_or("invalid_trigger")?;
        match keyword {
            "schedule" => Schedule::parse(rest).map(|schedule| Self::Schedule(Box::new(schedule))),
            "event" => EventName::parse(rest.trim())
                .map(Self::Event)
                .ok_or("invalid_trigger"),
            "watch" => {
                let glob = rest.trim();
                if !valid_watch_glob(glob) {
                    return Err("invalid_trigger");
                }
                Ok(Self::Watch(glob.to_owned()))
            }
            _ => Err("invalid_trigger"),
        }
    }

    /// The trigger as Noura writes and compares it.
    pub fn canonical(&self) -> String {
        match self {
            Self::Schedule(schedule) => match schedule.active_hours {
                Some(hours) => format!("schedule {} active_hours {hours}", schedule.pattern()),
                None => format!("schedule {}", schedule.pattern()),
            },
            Self::Event(event) => format!("event {event}"),
            Self::Watch(glob) => format!("watch {glob}"),
        }
    }

    /// Whether `relative_path` matches a `watch <glob>` trigger.
    pub fn matches_watch(&self, relative_path: &str) -> bool {
        match self {
            Self::Watch(glob) => matches_glob(glob, relative_path),
            _ => false,
        }
    }
}

/// Validate a `watch <glob>` pattern: relative, normalized separators, no
/// traversal, no control characters, and not inside hidden/reserved folders.
pub fn valid_watch_glob(glob: &str) -> bool {
    if glob.is_empty()
        || glob.len() > 256
        || glob.starts_with('/')
        || glob.contains('\\')
        || glob.chars().any(char::is_control)
    {
        return false;
    }
    let parts: Vec<&str> = glob.split('/').collect();
    if parts.iter().any(|part| matches!(*part, "" | "." | "..")) {
        return false;
    }
    if parts[0].starts_with('.') || parts[0].eq_ignore_ascii_case("Chats") {
        return false;
    }
    true
}

/// Match a relative workspace path against a glob supporting `*` (single
/// segment), `**` (any depth), and `?` (single non-slash char).
pub fn matches_glob(glob: &str, path: &str) -> bool {
    let pattern: Vec<&str> = glob.split('/').collect();
    let target: Vec<&str> = path.split('/').collect();
    fn seg_match(pattern: &str, text: &str) -> bool {
        let p: Vec<char> = pattern.chars().collect();
        let t: Vec<char> = text.chars().collect();
        let (mut pi, mut ti) = (0usize, 0usize);
        let mut star: Option<(usize, usize)> = None;
        while ti < t.len() {
            if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
                pi += 1;
                ti += 1;
            } else if pi < p.len() && p[pi] == '*' {
                star = Some((pi, ti));
                pi += 1;
            } else if let Some((sp, st)) = star {
                pi = sp + 1;
                let next_st = st + 1;
                star = Some((sp, next_st));
                ti = next_st;
            } else {
                return false;
            }
        }
        while pi < p.len() && p[pi] == '*' {
            pi += 1;
        }
        pi == p.len()
    }
    fn match_parts(pattern: &[&str], target: &[&str]) -> bool {
        match (pattern.first(), target.first()) {
            (None, None) => true,
            (Some(&"**"), _) => {
                match_parts(&pattern[1..], target)
                    || (!target.is_empty() && match_parts(pattern, &target[1..]))
            }
            (Some(p), Some(t)) => seg_match(p, t) && match_parts(&pattern[1..], &target[1..]),
            _ => false,
        }
    }
    match_parts(&pattern, &target)
}

/// Optional local-time active window (`HH:MM-HH:MM`) for a schedule trigger.
/// Supports overnight ranges such as `22:00-06:00`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveHours {
    pub start_minute: u16,
    pub end_minute: u16,
}

impl ActiveHours {
    pub fn parse(text: &str) -> Option<Self> {
        let (start, end) = text.trim().split_once('-')?;
        let parse_hm = |hm: &str| -> Option<u16> {
            let (h, m) = hm.split_once(':')?;
            if h.len() != 2 || m.len() != 2 {
                return None;
            }
            let h: u16 = h.parse().ok()?;
            let m: u16 = m.parse().ok()?;
            (h < 24 && m < 60).then_some(h * 60 + m)
        };
        Some(Self {
            start_minute: parse_hm(start)?,
            end_minute: parse_hm(end)?,
        })
    }

    pub fn contains_minute(self, minute_of_day: u16) -> bool {
        if self.start_minute <= self.end_minute {
            minute_of_day >= self.start_minute && minute_of_day <= self.end_minute
        } else {
            minute_of_day >= self.start_minute || minute_of_day <= self.end_minute
        }
    }

    pub fn contains(self, instant: Timestamp, zone: &TimeZone) -> bool {
        let zoned = instant.to_zoned(zone.clone());
        let minute =
            u16::from(zoned.hour().unsigned_abs()) * 60 + u16::from(zoned.minute().unsigned_abs());
        self.contains_minute(minute)
    }
}

impl std::fmt::Display for ActiveHours {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{:02}:{:02}-{:02}:{:02}",
            self.start_minute / 60,
            self.start_minute % 60,
            self.end_minute / 60,
            self.end_minute % 60,
        )
    }
}

/// An event a plugin declares, named `<plugin>.<event>`, such as
/// `transcription.finished`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EventName {
    pub plugin: String,
    pub event: String,
}

impl EventName {
    /// The event `text` names, or none when it isn't one. Both parts use
    /// a plugin ID's characters: lowercase letters, digits and hyphens,
    /// starting with a letter.
    pub fn parse(text: &str) -> Option<Self> {
        let (plugin, event) = text.split_once('.')?;
        (valid_plugin_id(plugin) && valid_plugin_id(event)).then(|| Self {
            plugin: plugin.to_owned(),
            event: event.to_owned(),
        })
    }
}

impl std::fmt::Display for EventName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}", self.plugin, self.event)
    }
}

/// A 5-field cron pattern: minute, hour, day of the month, month and day
/// of the week, with croner's syntax, such as `30 8 * * 1-5` or
/// `@daily`. Its times fall in this device's time zone.
#[derive(Clone)]
pub struct Schedule {
    pattern: String,
    cron: Cron,
    active_hours: Option<ActiveHours>,
}

impl std::fmt::Debug for Schedule {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Schedule")
            .field("pattern", &self.pattern)
            .field("active_hours", &self.active_hours)
            .finish()
    }
}

impl Schedule {
    /// The schedule `text` names, optionally ending with `active_hours HH:MM-HH:MM`.
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        if tokens.is_empty() {
            return Err("invalid_trigger");
        }
        let (pattern_tokens, active_hours) = if tokens.len() >= 3
            && tokens[tokens.len() - 2] == "active_hours"
        {
            let hours = ActiveHours::parse(tokens[tokens.len() - 1]).ok_or("invalid_trigger")?;
            (&tokens[..tokens.len() - 2], Some(hours))
        } else {
            (tokens.as_slice(), None)
        };
        let pattern = pattern_tokens.join(" ");
        if pattern.is_empty() || pattern.len() > 128 {
            return Err("invalid_trigger");
        }
        let cron = CronParser::builder()
            .seconds(Seconds::Disallowed)
            .build()
            .parse(&pattern)
            .map_err(|_| "invalid_trigger")?;
        let schedule = Self {
            pattern,
            cron,
            active_hours,
        };
        if !schedule.spaced() {
            return Err("schedule_too_frequent");
        }
        Ok(schedule)
    }

    /// Optional local-time window during which this schedule fires.
    pub fn active_hours(&self) -> Option<ActiveHours> {
        self.active_hours
    }

    /// Whether `instant` in `zone` falls inside this schedule's active hours
    /// (always `true` when no window is configured).
    pub fn in_active_hours(&self, instant: Timestamp, zone: &TimeZone) -> bool {
        self.active_hours
            .is_none_or(|hours| hours.contains(instant, zone))
    }

    /// The pattern, its fields one space apart.
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// Whether its times come at least [`MIN_SCHEDULE_MINUTES`] apart, as
    /// a year of them from 2026 in UTC shows. A pattern with no time at
    /// all in that year counts as spaced, and simply never fires.
    fn spaced(&self) -> bool {
        let Ok(start) = "2026-01-01T00:00:00Z"
            .parse::<Timestamp>()
            .map(|instant| instant.to_zoned(TimeZone::UTC))
        else {
            return false;
        };
        let mut times = self.cron.iter_after(start);
        let Some(mut previous) = times.next() else {
            return true;
        };
        // A pattern that fires at least every five minutes shows it within
        // its first few hundred times.
        for next in times.take(512) {
            if next.timestamp().as_second() - previous.timestamp().as_second()
                < MIN_SCHEDULE_MINUTES * 60
            {
                return false;
            }
            previous = next;
        }
        true
    }

    /// The first time after `after`, in `zone`.
    pub fn next_after(&self, after: Timestamp, zone: &TimeZone) -> Option<Timestamp> {
        self.cron
            .find_next_occurrence(&after.to_zoned(zone.clone()), false)
            .ok()
            .map(|time: Zoned| time.timestamp())
    }

    /// The last time at or before `now`, in `zone`, when it comes after
    /// `since`: the run a launch catches up on. Several missed times make
    /// one run.
    pub fn missed(&self, since: Timestamp, now: Timestamp, zone: &TimeZone) -> Option<Timestamp> {
        let latest = self
            .cron
            .find_previous_occurrence(&now.to_zoned(zone.clone()), true)
            .ok()?
            .timestamp();
        (latest > since).then_some(latest)
    }
}

impl FromStr for Schedule {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

/// A schedule from words a person types, such as `every weekday at 8`,
/// `every day at 9:00` or `every Monday at 9`, in English, French or
/// Spanish, or a `schedule` trigger as an Orb's file writes it. Fails with the same codes as
/// [`Schedule::parse`].
pub fn parse_schedule_words(text: &str) -> Result<Schedule, &'static str> {
    let trimmed = text.trim();
    if let Some(pattern) = trimmed.strip_prefix("schedule ") {
        return Schedule::parse(pattern);
    }
    let lowered = trimmed.to_lowercase();
    let rest = [
        "every ",
        "each ",
        "tous les ",
        "toutes les ",
        "chaque ",
        "todos los ",
        "cada ",
        "los ",
    ]
    .iter()
    .find_map(|word| lowered.strip_prefix(word))
    .unwrap_or(&lowered);
    let (days, time) = [" at ", " à ", " a las ", " a la "]
        .iter()
        .find_map(|word| rest.split_once(word))
        .ok_or("invalid_trigger")?;
    // Optional 12-hour meridiem (`am`/`pm`, `a.m.`/`p.m.`).
    let time = time.trim();
    let (time, meridiem) = if let Some(rest) = time
        .strip_suffix("a.m.")
        .or_else(|| time.strip_suffix("am"))
    {
        (rest.trim(), Some(false))
    } else if let Some(rest) = time
        .strip_suffix("p.m.")
        .or_else(|| time.strip_suffix("pm"))
    {
        (rest.trim(), Some(true))
    } else {
        (time, None)
    };
    // French writes 8:30 as `8h30` or `8 h 30`.
    let time = time.replace('h', ":");
    let time = time.strip_suffix([':', ' ']).unwrap_or(&time).trim();
    let (hour, minute) = match time.split_once(':') {
        Some((hour, minute)) => (hour.trim(), minute.trim()),
        None => (time, "0"),
    };
    let raw_hour: u8 = hour.parse().map_err(|_| "invalid_trigger")?;
    let minute: u8 = minute.parse().map_err(|_| "invalid_trigger")?;
    let hour = match meridiem {
        Some(false) if (1..=12).contains(&raw_hour) => raw_hour % 12,
        Some(true) if (1..=12).contains(&raw_hour) => (raw_hour % 12) + 12,
        Some(_) => return Err("invalid_trigger"),
        None => raw_hour,
    };
    if hour > 23 || minute > 59 {
        return Err("invalid_trigger");
    }
    let weekday = |name: &str| -> Option<u8> {
        let name = name.trim();
        let singular = match name {
            "tues" | "thurs" => name,
            other => other.strip_suffix('s').unwrap_or(other),
        };
        Some(match singular {
            "sunday" | "sun" | "dimanche" | "domingo" => 0,
            "monday" | "mon" | "lundi" | "lune" => 1,
            "tuesday" | "tue" | "tues" | "mardi" | "marte" => 2,
            "wednesday" | "wed" | "mercredi" | "miércole" | "miercole" => 3,
            "thursday" | "thu" | "thur" | "thurs" | "jeudi" | "jueve" => 4,
            "friday" | "fri" | "vendredi" | "vierne" => 5,
            "saturday" | "sat" | "samedi" | "sábado" | "sabado" => 6,
            _ => return None,
        })
    };
    let days = days.trim();
    let weekday_field = match days {
        "day" | "days" | "daily" | "jour" | "jours" | "día" | "días" | "dia" | "dias" => {
            "*".to_owned()
        }
        "weekday" | "weekdays" | "en semaine" | "entre semana" => "1-5".to_owned(),
        "weekend" | "weekends" | "week-end" | "week-ends" | "la fin de semaine"
        | "fines de semana" => "0,6".to_owned(),
        other => {
            let mut list = Vec::new();
            for part in other
                .split([',', '&'])
                .flat_map(|part| part.split(" and "))
                .flat_map(|part| part.split(" et "))
                .flat_map(|part| part.split(" y "))
            {
                let part = part.trim();
                let Some(day) = weekday(part) else {
                    return Err("invalid_trigger");
                };
                list.push(day.to_string());
            }
            if list.is_empty() {
                return Err("invalid_trigger");
            }
            list.join(",")
        }
    };
    Schedule::parse(&format!("{minute} {hour} * * {weekday_field}"))
}

/// The key that names one firing of `trigger` of the Orb `orb`, so Noura
/// starts each firing once: a scheduled time, in UTC as RFC 3339, or an
/// event's object and its revision. Run records hold it.
pub fn trigger_key(orb: &str, trigger: &Trigger, occurrence: &str) -> String {
    format!("{orb}|{}|{occurrence}", trigger.canonical())
}

/// The key that names one firing of the named routine `routine_id` of the
/// Orb `orb`, keeping distinct routines on the same trigger independent.
pub fn routine_trigger_key(
    orb: &str,
    routine_id: &str,
    trigger: &Trigger,
    occurrence: &str,
) -> String {
    format!("{orb}|{routine_id}|{}|{occurrence}", trigger.canonical())
}

/// The ID of the run a trigger key starts: the first 128 bits of a BLAKE3
/// key derivation over the key, as a ULID. Two devices that fire the same
/// trigger write the same run record.
pub fn trigger_run_id(key: &str) -> String {
    let mut hasher = blake3::Hasher::new_derive_key("noura orb-run id from a trigger key v1");
    hasher.update(key.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&hasher.finalize().as_bytes()[..16]);
    let ulid = ulid::Ulid::from(u128::from_be_bytes(bytes));
    format!("{ORB_RUN_TYPE}_{}", ulid.to_string().to_ascii_lowercase())
}

/// The idempotency key of the tool call `call` that the model asked for in
/// step `step` of the run `run`: BLAKE3 over the three, each
/// length-prefixed, as 64 hex digits. A run record names the key of each
/// call that changed something, so a run taken up after a quit never
/// makes that change twice.
pub fn call_key(run: &str, step: u32, call: &str) -> String {
    let mut hasher = blake3::Hasher::new_derive_key("noura orb-run tool call key v1");
    for part in [run.as_bytes(), &step.to_be_bytes(), call.as_bytes()] {
        hasher.update(&(part.len() as u64).to_be_bytes());
        hasher.update(part);
    }
    hasher.finalize().to_hex().to_string()
}

/// What started a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartedBy {
    /// You wrote to the Orb, or chose Run now.
    You,
    /// A schedule trigger's time came.
    Schedule,
    /// An event trigger's event happened.
    Event,
}

impl StartedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::You => "you",
            Self::Schedule => "schedule",
            Self::Event => "event",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "you" => Self::You,
            "schedule" => Self::Schedule,
            "event" => Self::Event,
            _ => return None,
        })
    }
}

/// The budget a `waiting` run reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Limit {
    /// The model's answers.
    Rounds,
    /// The time the run worked.
    Time,
    /// The tokens the model read or wrote.
    Tokens,
    /// What the model's tokens cost.
    Money,
    /// The calls you denied in a row.
    Denials,
    /// Not a budget: the run asked you a question with `ask` and
    /// waits for your answer, which continues it without a new budget.
    Question,
}

impl Limit {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rounds => "rounds",
            Self::Time => "time",
            Self::Tokens => "tokens",
            Self::Money => "money",
            Self::Denials => "denials",
            Self::Question => "question",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "rounds" => Self::Rounds,
            "time" => Self::Time,
            "tokens" => Self::Tokens,
            "money" => Self::Money,
            "denials" => Self::Denials,
            "question" => Self::Question,
            _ => return None,
        })
    }
}

/// How a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStatus {
    /// Queued on a client device for a paired computer or runner to claim.
    Queued,
    /// It runs now, or Noura quit while it ran and hasn't looked since.
    Running,
    /// It stopped at one of its limits with nothing failed, and you can
    /// let it continue.
    Waiting,
    /// It finished with an answer.
    Succeeded,
    /// The provider or a write failed. `error_code` says why.
    Failed,
    /// Noura quit while it ran a tool, or a plugin it relied on went, so
    /// Noura didn't finish it. It never runs a tool call again by itself.
    Interrupted,
    /// You stopped it.
    Cancelled,
}

impl RunStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "queued" => Self::Queued,
            "running" => Self::Running,
            "waiting" => Self::Waiting,
            "succeeded" => Self::Succeeded,
            "failed" => Self::Failed,
            "interrupted" => Self::Interrupted,
            "cancelled" => Self::Cancelled,
            _ => return None,
        })
    }
}

/// A run record, checked.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbRun {
    pub id: String,
    pub relative_path: String,
    pub revision: String,
    pub orb_id: String,
    /// The Orb's thread, where the run's messages are.
    pub chat_id: String,
    /// The first line of the message that started it, for a run you
    /// started.
    pub title: Option<String>,
    pub started_by: StartedBy,
    /// The trigger, as [`Trigger::canonical`] writes it, for a run a
    /// trigger started.
    pub trigger: Option<String>,
    pub trigger_key: Option<String>,
    /// The object an event named.
    pub object_id: Option<String>,
    /// The scheduled time a schedule trigger fired for.
    pub slot: Option<String>,
    pub status: RunStatus,
    pub error_code: Option<String>,
    pub tool_calls: u32,
    pub quiet: bool,
    /// How many times Noura took the run up again after a quit.
    pub resumed: u32,
    /// How many answers of the model the run's thread holds, each with
    /// its tool calls.
    pub step: u32,
    /// The ID of the device that runs it, or none for a workspace that
    /// doesn't sync.
    pub executor: Option<String>,
    /// The lease epoch this record was written under, or 0 without a lease.
    pub epoch: u64,
    /// The epoch that wrote each step, oldest first.
    pub step_epochs: Vec<u64>,
    /// The number of its chat's turn that it took, or none without one.
    pub turn: Option<u32>,
    /// The toolchain manifest version the run used, when it used one.
    pub manifest_version: Option<u64>,
    /// The toolchains the run used, as `<tool> · <version> · <id>`.
    pub toolchains: Vec<Toolchain>,
    /// The programs the run started, each once in start order.
    pub programs: Vec<String>,
    /// The folders in its scratch folder it can rebuild from a lockfile
    /// and how another device rebuilds them.
    pub rebuildable: Vec<RunRebuildable>,
    /// The hash of its current base archive, when it has one.
    pub base_archive: Option<String>,
    /// The hash of its current delta archive, when it has one.
    pub delta_archive: Option<String>,
    /// The hash of its current browser state, when it has one.
    pub browser_state: Option<String>,
    /// How many budgets the run has: one, and one more each time you let
    /// it continue.
    pub budgets: u32,
    /// The budget a `waiting` run reached.
    pub limit: Option<Limit>,
    /// The tokens the model read and wrote for the run, its summaries
    /// included.
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// How long the run worked, in seconds, without the time it waited
    /// for you.
    pub seconds: u64,
    /// How many of its calls you denied in a row.
    pub denials: u32,
    pub started: Option<String>,
    pub finished: Option<String>,
    /// Where Undo run stands for it.
    pub undo: Option<UndoState>,
    /// The commands it keeps running in the background, each with the
    /// command that starts it again on another device.
    pub services: Vec<Service>,
    /// Where the run took in untrusted content: its step, the label of the
    /// source and the file or tool it came from.
    pub untrusted: Vec<UntrustedEntry>,
    /// Its activity log: one line per tool call it made and per file a
    /// call changed, as [`crate::run_log`] reads it.
    pub log: String,
    /// The stable ID of the place it runs or last ran, such as
    /// `this-device`, `noura-cloud`, or a device or runner ID.
    pub place: Option<String>,
    /// The line a move added to its Thread, such as `Moved to Noura Cloud.`
    /// or `Moved to Noura Cloud while this Mac slept.`
    pub moved_line: Option<String>,
    /// The line a takeover added to its Thread: `Continued on Noura Cloud.`
    pub continued_line: Option<String>,
    /// Whether a remote client asked the executor to stop this run.
    pub stop_requested: bool,
}

/// A toolchain a run used, as its record's `toolchains` list holds it:
/// `<tool> · <version> · <id>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toolchain {
    /// The tool's name, such as `python`, `node` or `chrome`.
    pub tool: String,
    /// The exact version the toolchain reported.
    pub version: String,
    /// The toolchain's BLAKE3 identity, as 64 lowercase hex digits.
    pub id: String,
}

/// Between a toolchain entry's three parts.
const TOOLCHAIN_SEPARATOR: &str = " · ";

impl Toolchain {
    pub fn entry(&self) -> String {
        format!(
            "{}{TOOLCHAIN_SEPARATOR}{}{TOOLCHAIN_SEPARATOR}{}",
            self.tool, self.version, self.id
        )
    }

    pub fn parse(entry: &str) -> Option<Self> {
        let mut parts = entry.split(TOOLCHAIN_SEPARATOR);
        let tool = parts.next()?;
        let version = parts.next()?;
        let id = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        let valid_tool = !tool.is_empty()
            && tool.len() <= 32
            && tool
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
        let valid_version = !version.trim().is_empty()
            && version.trim() == version
            && !version.chars().any(char::is_control);
        (valid_tool && valid_version && is_hex64(id)).then(|| Self {
            tool: tool.to_owned(),
            version: version.to_owned(),
            id: id.to_owned(),
        })
    }
}

/// One untrusted source a run took in.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UntrustedEntry {
    /// The step that took the content in: 0 for the prompt's sources.
    pub step: u32,
    /// The label: `web`, `member`, `plugin`, `mcp`, `command`, `download`
    /// or `browser`.
    pub label: String,
    /// A workspace path or a tool's name.
    pub source: String,
}

impl UntrustedEntry {
    /// The entry as the run record holds it in its `untrusted` list.
    pub fn value(&self) -> Value {
        serde_json::json!({
            "step": self.step,
            "label": self.label,
            "source": self.source,
        })
    }
}

/// A command a run keeps running in the background, such as a web server,
/// as its record's `services` lists it: `<name> · <restart command>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// Up to 64 letters, digits, spaces, `-`, `_` and `.`.
    pub name: String,
    /// The command that starts it again.
    pub restart: String,
}

/// Between a service's name and its restart command.
const SERVICE_SEPARATOR: &str = " · ";

impl Service {
    /// Whether `name` names a service: 1 to 64 letters, digits, spaces,
    /// `-`, `_` and `.`, not starting or ending with a space.
    pub fn valid_name(name: &str) -> bool {
        (1..=64).contains(&name.len())
            && name.trim() == name
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
    }

    /// The service as the record's `services` holds it.
    pub fn entry(&self) -> String {
        format!("{}{SERVICE_SEPARATOR}{}", self.name, self.restart)
    }

    /// The service an entry of `services` names, or none when it's
    /// malformed.
    pub fn parse(entry: &str) -> Option<Self> {
        let (name, restart) = entry.split_once(SERVICE_SEPARATOR)?;
        (Self::valid_name(name) && !restart.trim().is_empty() && !restart.contains('\n')).then(
            || Self {
                name: name.to_owned(),
                restart: restart.to_owned(),
            },
        )
    }
}

/// One rebuildable folder a run's record lists: its path inside the
/// scratch folder, its lockfile and the command that rebuilds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRebuildable {
    pub path: String,
    pub lockfile: String,
    pub command: String,
}

impl RunRebuildable {
    /// The entry as the run record holds it.
    pub fn value(&self) -> Value {
        serde_json::json!({
            "path": self.path,
            "lockfile": self.lockfile,
            "command": self.command,
        })
    }
}

/// Where Undo run stands for a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoState {
    /// An undo started and hasn't finished: Noura finishes it.
    Undoing,
    /// Undo run reversed the changes it could.
    Undone,
    /// The run's undo copies are gone, so it can't be undone.
    Expired,
}

impl UndoState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Undoing => "undoing",
            Self::Undone => "undone",
            Self::Expired => "expired",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "undoing" => Self::Undoing,
            "undone" => Self::Undone,
            "expired" => Self::Expired,
            _ => return None,
        })
    }
}

/// Read the run record `object` holds, or why it isn't one.
pub fn read_orb_run(object: &WorkspaceObject) -> Result<OrbRun, OrbProblem> {
    if object.object_type != ORB_RUN_TYPE || !valid_object_id(&object.id, ORB_RUN_TYPE) {
        return Err(OrbProblem::new("type", "wrong_type"));
    }
    let mut checked = object.clone();
    orb_registry().normalize(&mut checked)?;
    let properties = &checked.properties;
    let required_id = |name: &str, object_type: &str| {
        properties
            .get(name)
            .and_then(Value::as_str)
            .filter(|id| valid_object_id(id, object_type))
            .map(str::to_owned)
            .ok_or_else(|| OrbProblem::new(name, "invalid_reference"))
    };
    let orb_id = required_id("orb_id", ORB_TYPE)?;
    let chat_id = required_id("chat_id", "chat")?;
    let started_by = properties
        .get("started_by")
        .and_then(Value::as_str)
        .and_then(StartedBy::parse)
        .ok_or_else(|| OrbProblem::new("started_by", "wrong_type"))?;
    let status = properties
        .get("status")
        .and_then(Value::as_str)
        .and_then(RunStatus::parse)
        .ok_or_else(|| OrbProblem::new("status", "wrong_type"))?;
    let count = |name: &str| {
        properties
            .get(name)
            .and_then(Value::as_u64)
            .and_then(|count| u32::try_from(count).ok())
            .ok_or_else(|| OrbProblem::new(name, "wrong_type"))
    };
    let total = |name: &str| {
        properties
            .get(name)
            .and_then(Value::as_u64)
            .ok_or_else(|| OrbProblem::new(name, "wrong_type"))
    };
    let limit = match properties.get("limit") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_str()
                .and_then(Limit::parse)
                .ok_or_else(|| OrbProblem::new("limit", "wrong_type"))?,
        ),
    };
    // A record that says none counts as one: every run has its first.
    let budgets = count("budgets")?.max(1);
    let services = match properties.get("services") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(entries)) => entries
            .iter()
            .map(|entry| entry.as_str().and_then(Service::parse))
            .collect::<Option<Vec<Service>>>()
            .ok_or_else(|| OrbProblem::new("services", "invalid_service"))?,
        Some(_) => return Err(OrbProblem::new("services", "wrong_type")),
    };
    let untrusted = match properties.get("untrusted") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(entries)) => entries
            .iter()
            .map(|entry| {
                let step = entry
                    .get("step")?
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())?;
                let label = entry.get("label")?.as_str()?.to_owned();
                let source = entry.get("source")?.as_str()?.to_owned();
                Some(UntrustedEntry {
                    step,
                    label,
                    source,
                })
            })
            .collect::<Option<Vec<UntrustedEntry>>>()
            .ok_or_else(|| OrbProblem::new("untrusted", "wrong_type"))?,
        Some(_) => return Err(OrbProblem::new("untrusted", "wrong_type")),
    };
    let epoch = total("epoch")?;
    let step_epochs = match properties.get("step_epochs") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(entries)) => entries
            .iter()
            .map(|entry| entry.as_u64())
            .collect::<Option<Vec<u64>>>()
            .ok_or_else(|| OrbProblem::new("step_epochs", "wrong_type"))?,
        Some(_) => return Err(OrbProblem::new("step_epochs", "wrong_type")),
    };
    let turn = match properties.get("turn") {
        None | Some(Value::Null) => None,
        Some(_) => Some(count("turn")?),
    };
    let manifest_version = match properties.get("manifest_version") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_u64()
                .ok_or_else(|| OrbProblem::new("manifest_version", "wrong_type"))?,
        ),
    };
    let toolchains = match properties.get("toolchains") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(entries)) => entries
            .iter()
            .map(|entry| entry.as_str().and_then(Toolchain::parse))
            .collect::<Option<Vec<Toolchain>>>()
            .ok_or_else(|| OrbProblem::new("toolchains", "invalid_toolchain"))?,
        Some(_) => return Err(OrbProblem::new("toolchains", "wrong_type")),
    };
    let programs = match properties.get("programs") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(entries)) => entries
            .iter()
            .map(|entry| {
                entry
                    .as_str()
                    .filter(|text| single_line(text))
                    .map(str::to_owned)
            })
            .collect::<Option<Vec<String>>>()
            .ok_or_else(|| OrbProblem::new("programs", "invalid_program"))?,
        Some(_) => return Err(OrbProblem::new("programs", "wrong_type")),
    };
    let rebuildable = match properties.get("rebuildable") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(entries)) => {
            let mut folders = Vec::new();
            for entry in entries {
                let Some(path) = entry.get("path").and_then(Value::as_str) else {
                    return Err(OrbProblem::new("rebuildable", "wrong_type"));
                };
                if !crate::run_log::valid_change_path(path) {
                    return Err(OrbProblem::new("rebuildable", "invalid_rebuildable"));
                }
                let lockfile = entry
                    .get("lockfile")
                    .and_then(Value::as_str)
                    .ok_or_else(|| OrbProblem::new("rebuildable", "wrong_type"))?
                    .to_owned();
                let command = entry
                    .get("command")
                    .and_then(Value::as_str)
                    .ok_or_else(|| OrbProblem::new("rebuildable", "wrong_type"))?
                    .to_owned();
                folders.push(RunRebuildable {
                    path: path.to_owned(),
                    lockfile,
                    command,
                });
            }
            folders
        }
        Some(_) => return Err(OrbProblem::new("rebuildable", "wrong_type")),
    };
    let hash = |name: &str| -> Result<Option<String>, OrbProblem> {
        match properties.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(value)) if is_hex64(value) => Ok(Some(value.clone())),
            Some(_) => Err(OrbProblem::new(name, "invalid_hash")),
        }
    };
    let base_archive = hash("base_archive")?;
    let delta_archive = hash("delta_archive")?;
    let browser_state = hash("browser_state")?;
    Ok(OrbRun {
        id: object.id.clone(),
        relative_path: object.relative_path.clone(),
        revision: object.revision.clone(),
        orb_id,
        chat_id,
        title: optional_string(properties.get("title")),
        started_by,
        trigger: optional_string(properties.get("trigger")),
        trigger_key: optional_string(properties.get("trigger_key")),
        object_id: optional_string(properties.get("object_id")),
        slot: optional_string(properties.get("slot")),
        status,
        error_code: optional_string(properties.get("error_code")),
        tool_calls: count("tool_calls")?,
        quiet: properties
            .get("quiet")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        resumed: count("resumed")?,
        step: count("step")?,
        executor: optional_string(properties.get("executor")),
        epoch,
        step_epochs,
        turn,
        manifest_version,
        toolchains,
        programs,
        rebuildable,
        base_archive,
        delta_archive,
        browser_state,
        budgets,
        limit,
        input_tokens: total("input_tokens")?,
        output_tokens: total("output_tokens")?,
        seconds: total("seconds")?,
        denials: count("denials")?,
        started: object.created.clone(),
        finished: optional_string(properties.get("finished")),
        undo: optional_string(properties.get("undo"))
            .as_deref()
            .and_then(UndoState::parse),
        services,
        untrusted,
        log: object.body.clone(),
        place: optional_string(properties.get("place")),
        moved_line: optional_string(properties.get("moved_line")),
        continued_line: optional_string(properties.get("continued_line")),
        stop_requested: properties
            .get("stop_requested")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

/// Which of several versions of one run record every device keeps, without
/// asking you, and whether the kept one takes over a stop another asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettledRun {
    /// The index of the version to keep.
    pub keep: usize,
    /// The kept run is live, and another version asks for a stop or was
    /// cancelled.
    pub stop: bool,
}

/// Settles `versions` of one run record (sync-v2.md §16): the highest
/// epoch wins. Several at that epoch are one holder's when they name the
/// same executor, and the latest of them wins. `None` when they don't, as
/// two holders of one epoch are a conflict you settle. The answer depends
/// only on the versions, never on their order.
pub fn settle_runs(versions: &[OrbRun]) -> Option<SettledRun> {
    if versions.len() < 2 {
        return None;
    }
    let epoch = versions.iter().map(|run| run.epoch).max()?;
    let mut highest = versions.iter().filter(|run| run.epoch == epoch);
    let first = highest.next()?;
    let one_holder = |run: &OrbRun| run.executor.is_some() && run.executor == first.executor;
    if !highest.all(one_holder) {
        return None;
    }
    let (keep, kept) = versions
        .iter()
        .enumerate()
        .filter(|(_, run)| run.epoch == epoch)
        .max_by(|(_, one), (_, other)| one.lateness().cmp(&other.lateness()))?;
    let live = matches!(kept.status, RunStatus::Queued | RunStatus::Running);
    let stop = live
        && versions
            .iter()
            .any(|run| run.stop_requested || run.status == RunStatus::Cancelled);
    Some(SettledRun { keep, stop })
}

impl OrbRun {
    /// What orders two versions of the record by one holder, the later one
    /// higher: an ended run, then more steps, budgets, resumptions and
    /// calls, then how far its status, its undo and its log got. The
    /// revision and the path only break ties, so every device agrees.
    fn lateness(&self) -> impl Ord + '_ {
        let status = match self.status {
            RunStatus::Queued => 0,
            RunStatus::Running => 1,
            RunStatus::Waiting => 2,
            RunStatus::Succeeded
            | RunStatus::Failed
            | RunStatus::Interrupted
            | RunStatus::Cancelled => 3,
        };
        let undo = match self.undo {
            None => 0,
            Some(UndoState::Undoing) => 1,
            Some(UndoState::Undone) => 2,
            Some(UndoState::Expired) => 3,
        };
        (
            status == 3,
            self.step,
            self.budgets,
            self.resumed,
            self.tool_calls,
            status,
            undo,
            self.log.len(),
            (&self.revision, &self.relative_path),
        )
    }
}

/// Whether `answer`, a run's last answer, counts as quiet: starts or ends
/// with `HEARTBEAT_OK` or `NO_REPLY` on a token boundary and leaves at most
/// [`ACK_MAX_CHARS`] characters of accompanying text.
pub fn is_quiet(answer: &str) -> bool {
    fn strip_token<'a>(text: &'a str, token: &str) -> Option<&'a str> {
        let is_boundary = |ch: char| !ch.is_ascii_alphanumeric() && ch != '_';
        if let Some(rest) = text.strip_prefix(token)
            && rest.chars().next().is_none_or(is_boundary)
        {
            return Some(rest);
        }
        if let Some(rest) = text.strip_suffix(token)
            && rest.chars().next_back().is_none_or(is_boundary)
        {
            return Some(rest);
        }
        None
    }
    let cleaned = answer.trim().trim_matches('*').trim();
    for token in [HEARTBEAT_OK, NO_REPLY] {
        if let Some(rest) = strip_token(cleaned, token) {
            let remaining = rest
                .trim_matches(|ch: char| {
                    ch.is_whitespace()
                        || matches!(ch, '.' | ',' | ':' | ';' | '—' | '-' | '*' | '!')
                })
                .trim();
            return remaining.chars().count() <= ACK_MAX_CHARS;
        }
    }
    false
}

/// Whether a `Heartbeat.md` body contains actionable items beyond
/// whitespace, Markdown ATX headings, and HTML comments.
pub fn heartbeat_has_items(body: &str) -> bool {
    let mut in_comment = false;
    for raw_line in body.lines() {
        let mut line = raw_line;
        let mut visible = String::new();
        while !line.is_empty() {
            if in_comment {
                if let Some(end) = line.find("-->") {
                    line = &line[end + 3..];
                    in_comment = false;
                } else {
                    line = "";
                }
            } else if let Some(start) = line.find("<!--") {
                visible.push_str(&line[..start]);
                line = &line[start + 4..];
                in_comment = true;
            } else {
                visible.push_str(line);
                line = "";
            }
        }
        let trimmed = visible.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#')
            && trimmed
                .trim_start_matches('#')
                .chars()
                .next()
                .is_none_or(char::is_whitespace)
        {
            continue;
        }
        return true;
    }
    false
}

/// The folder a new Orb named `title` gets: `Orbs/<title>`, with the
/// title made safe for a file name.
pub fn orb_folder(title: &str) -> String {
    let name = normalize_file_name(title);
    let name = if name.is_empty() { "Orb" } else { &name };
    format!("{ORBS_FOLDER}/{name}")
}

/// The folder that holds `orb_path`, the Orb's own file: where its memory,
/// its heartbeat checklist and its runs go.
pub fn orb_home(orb_path: &str) -> &str {
    orb_path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The path of the run record `id` of the Orb whose file is `orb_path`,
/// for a run that started on the civil date `date` (`YYYY-MM-DD`).
pub fn run_path(orb_path: &str, date: &str, id: &str) -> String {
    let home = orb_home(orb_path);
    if home.is_empty() {
        format!("{RUNS_FOLDER}/{date}/{id}.md")
    } else {
        format!("{home}/{RUNS_FOLDER}/{date}/{id}.md")
    }
}

/// The path beside the Orb's file of `name`, such as [`MEMORY_FILE`].
pub fn beside(orb_path: &str, name: &str) -> String {
    let home = orb_home(orb_path);
    if home.is_empty() {
        name.to_owned()
    } else {
        format!("{home}/{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orb(properties: Value) -> WorkspaceObject {
        WorkspaceObject {
            id: "orb_01jd8x3k9q2m7v4c6b1n0p5r8t".into(),
            object_type: ORB_TYPE.into(),
            title: "Meetings".into(),
            body: "You turn meetings into tasks.\n".into(),
            relative_path: "Orbs/Meetings/Meetings.md".into(),
            revision: "r".into(),
            created: None,
            updated: None,
            properties: serde_json::from_value(properties).unwrap(),
        }
    }

    #[test]
    fn schedules_read_in_english_french_and_spanish() {
        for (words, pattern) in [
            ("every day at 8:00", "0 8 * * *"),
            ("Weekdays at 9", "0 9 * * 1-5"),
            ("every Sunday at 6:00 pm", "0 18 * * 0"),
            ("every day at 12am", "0 0 * * *"),
            ("every day at 12:30 PM", "30 12 * * *"),
            ("Tous les jours à 8:00", "0 8 * * *"),
            ("chaque jour à 8h", "0 8 * * *"),
            ("en semaine à 8 h 30", "30 8 * * 1-5"),
            ("tous les lundis et jeudis à 17h15", "15 17 * * 1,4"),
            ("Todos los días a las 8:00", "0 8 * * *"),
            ("los martes a la 1", "0 1 * * 2"),
            ("entre semana a las 9:30", "30 9 * * 1-5"),
        ] {
            let read = parse_schedule_words(words).map(|schedule| schedule.pattern().to_owned());
            assert_eq!(read.as_deref(), Ok(pattern), "{words}");
        }
        for words in [
            "tous les jours",
            "à 8h",
            "every day at 8h75",
            "every day at 13pm",
            "now and then",
        ] {
            assert!(parse_schedule_words(words).is_err(), "{words}");
        }
    }

    #[test]
    fn enabled_routines_contribute_to_capabilities_and_disabled_do_not() {
        let with_enabled = read_orb(&orb(serde_json::json!({
            "routines": [
                {
                    "id": "routine_1",
                    "title": "Weekly reminder to text Mom",
                    "trigger": "schedule 0 18 * * 0",
                    "task": "Remind me to text Mom.",
                    "enabled": true,
                },
                {
                    "id": "routine_2",
                    "title": "Paused check",
                    "trigger": "schedule 0 9 * * 1",
                    "task": null,
                    "enabled": false,
                }
            ]
        })))
        .unwrap();
        assert_eq!(
            with_enabled.capabilities().triggers,
            vec!["schedule 0 18 * * 0"]
        );

        let legacy_equiv = read_orb(&orb(serde_json::json!({
            "triggers": ["schedule 0 18 * * 0"]
        })))
        .unwrap();
        assert_eq!(
            with_enabled.capabilities().hash(),
            legacy_equiv.capabilities().hash()
        );
    }

    #[test]
    fn an_orb_reads_with_its_defaults() {
        let read = read_orb(&orb(serde_json::json!({}))).unwrap();
        assert!(read.tools.is_empty());
        assert!(read.triggers.is_empty());
        assert!(!read.paused);
        assert_eq!(read.instructions, "You turn meetings into tasks.\n");
    }

    #[test]
    fn tools_and_triggers_follow_their_grammar() {
        let read = read_orb(&orb(serde_json::json!({
            "tools": ["tasks__create", "*", "read"],
            "triggers": ["event transcription.finished", "schedule  30 8 * * 1-5"],
            "memory": "[[Memory]]",
        })))
        .unwrap();
        assert!(read.tools[0].matches("tasks__create"));
        assert!(!read.tools[0].matches("tasks__list"));
        assert!(read.tools[1].matches("read"));
        assert!(read.tools[1].matches("bash"));
        assert!(!read.tools[1].matches("tasks__create"));
        assert!(read.tools[2].matches("read"));
        assert!(!read.tools[2].matches("write"));
        assert!(read.tools[1].covers(&read.tools[2]));
        assert!(!read.tools[1].covers(&read.tools[0]));
        assert_eq!(read.triggers[1].canonical(), "schedule 30 8 * * 1-5");
        assert_eq!(read.memory.as_deref(), Some("Memory"));
        for (properties, code) in [
            (serde_json::json!({"tools": ["noura__*"]}), "invalid_tool"),
            (
                serde_json::json!({"tools": ["noura__read"]}),
                "invalid_tool",
            ),
            (serde_json::json!({"tools": ["Read"]}), "invalid_tool"),
            (
                serde_json::json!({"tools": ["tasks__create", "tasks__create"]}),
                "duplicate_tool",
            ),
            (
                serde_json::json!({"triggers": ["schedule * * * * *"]}),
                "schedule_too_frequent",
            ),
            (
                serde_json::json!({"triggers": ["schedule 61 * * * *"]}),
                "invalid_trigger",
            ),
            (
                serde_json::json!({"triggers": ["event Transcription.finished"]}),
                "invalid_trigger",
            ),
            (
                serde_json::json!({"triggers": ["every day"]}),
                "invalid_trigger",
            ),
            (
                serde_json::json!({"triggers": ["schedule @daily", "schedule  @daily"]}),
                "duplicate_trigger",
            ),
            (serde_json::json!({"paused": "no"}), "wrong_type"),
            (serde_json::json!({"color": "teal"}), "not_allowed"),
        ] {
            assert_eq!(
                read_orb(&orb(properties.clone())).unwrap_err().code,
                code,
                "{properties}"
            );
        }
    }

    #[test]
    fn a_schedule_finds_its_next_and_missed_times_in_the_device_zone() {
        let schedule = Schedule::parse("30 8 * * 1-5").unwrap();
        let zone = TimeZone::get("America/Toronto").unwrap();
        // Saturday 21 November 2026, 13:00 in Toronto.
        let now: Timestamp = "2026-11-21T18:00:00Z".parse().unwrap();
        assert_eq!(
            schedule.next_after(now, &zone).unwrap().to_string(),
            "2026-11-23T13:30:00Z"
        );
        let since: Timestamp = "2026-11-18T00:00:00Z".parse().unwrap();
        assert_eq!(
            schedule.missed(since, now, &zone).unwrap().to_string(),
            "2026-11-20T13:30:00Z"
        );
        let later: Timestamp = "2026-11-20T13:30:00Z".parse().unwrap();
        assert_eq!(schedule.missed(later, now, &zone), None);
    }

    #[test]
    fn a_quiet_answer_is_only_the_token() {
        assert!(is_quiet(" HEARTBEAT_OK\n"));
        assert!(is_quiet("**HEARTBEAT_OK**"));
        assert!(is_quiet("HEARTBEAT_OK, and nothing else needed."));
        assert!(is_quiet("All clear. HEARTBEAT_OK"));
        assert!(!is_quiet(&format!(
            "HEARTBEAT_OK {}",
            "x".repeat(ACK_MAX_CHARS + 1)
        )));
    }

    #[test]
    fn heartbeat_items_skip_headings_comments_and_whitespace() {
        assert!(!heartbeat_has_items(""));
        assert!(!heartbeat_has_items(
            "  \n# Morning\n## Checks\n<!-- todo -->\n"
        ));
        assert!(heartbeat_has_items("# Morning\n- Check inbox\n"));
    }

    #[test]
    fn active_hours_and_watch_globs_work() {
        let day = Schedule::parse("0 * * * * active_hours 08:00-18:00").unwrap();
        assert_eq!(day.active_hours().unwrap().to_string(), "08:00-18:00");
        assert!(day.active_hours().unwrap().contains_minute(9 * 60));
        assert!(!day.active_hours().unwrap().contains_minute(20 * 60));
        let night = ActiveHours::parse("22:00-06:00").unwrap();
        assert!(night.contains_minute(23 * 60));
        assert!(night.contains_minute(2 * 60));
        assert!(!night.contains_minute(12 * 60));

        let watch = Trigger::parse("watch Inbox/**").unwrap();
        assert_eq!(watch.canonical(), "watch Inbox/**");
        assert!(watch.matches_watch("Inbox/Note.md"));
        assert!(watch.matches_watch("Inbox/Sub/Item.md"));
        assert!(!watch.matches_watch("Notes/Note.md"));
        assert!(Trigger::parse("watch .noura/**").is_err());
        assert!(Trigger::parse("watch ../Outside/*").is_err());
    }

    #[test]
    fn an_orb_folder_holds_its_runs() {
        assert_eq!(orb_folder("Meetings"), "Orbs/Meetings");
        assert_eq!(orb_folder("a/b"), "Orbs/ab");
        assert_eq!(
            run_path("Orbs/Meetings/Meetings.md", "2026-11-21", "orb-run_1"),
            "Orbs/Meetings/Runs/2026-11-21/orb-run_1.md"
        );
        assert_eq!(beside("Meetings.md", MEMORY_FILE), "Memory.md");
    }
}

/// The shared fixture `docs/workspace-format/fixtures/orb-v1.json`, which
/// every reader of Orb files must pass.
#[cfg(test)]
mod conformance {
    use super::*;
    use crate::{ParsedMarkdown, parse_markdown};

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/orb-v1.json"
        ))
        .unwrap()
    }

    fn cases<'a>(fixture: &'a Value, section: &str) -> &'a [Value] {
        fixture[section].as_array().unwrap()
    }

    fn managed(case: &Value) -> WorkspaceObject {
        let path = case["path"].as_str().unwrap();
        match parse_markdown(path, case["markdown"].as_str().unwrap().as_bytes()) {
            ParsedMarkdown::Managed(object) => object,
            other => panic!("{}: {other:?}", case["name"]),
        }
    }

    fn instant(value: &Value) -> Timestamp {
        value.as_str().unwrap().parse().unwrap()
    }

    #[test]
    fn the_schemas_match_the_fixture() {
        let fixture = fixture();
        let orb: PropertySchema =
            serde_json::from_value(fixture["schemas"]["orb"].clone()).unwrap();
        let run: PropertySchema =
            serde_json::from_value(fixture["schemas"]["orb-run"].clone()).unwrap();
        assert_eq!(orb, orb_schema());
        assert_eq!(run, orb_run_schema());
    }

    #[test]
    fn each_orb_reads_or_names_its_problem() {
        for case in cases(&fixture(), "orbs") {
            let name = &case["name"];
            let read = read_orb(&managed(case));
            if case["valid"] == true {
                let orb = read.unwrap_or_else(|problem| panic!("{name}: {problem}"));
                let expected = &case["orb"];
                let tools: Vec<String> = orb.tools.iter().map(ToString::to_string).collect();
                let triggers: Vec<String> = orb.triggers.iter().map(Trigger::canonical).collect();
                let routines: Vec<Value> = orb.routines.iter().map(Routine::value).collect();
                let actual = serde_json::json!({
                    "title": orb.title,
                    "instructions": orb.instructions,
                    "avatar": orb.avatar,
                    "color": orb.color,
                    "model": orb.model,
                    "effort": orb.effort.map(Effort::as_str),
                    "tools": tools,
                    "reads": orb.reads,
                    "writes": orb.writes,
                    "memory": orb.memory,
                    "triggers": triggers,
                    "routines": routines,
                    "network": orb.network,
                    "connectors": orb.connectors,
                    "env": orb.env,
                    "code": orb.code,
                    "browser": orb.browser,
                    "full_access": orb.full_access,
                    "approval": orb.approval.as_str(),
                    "paused": orb.paused,
                });
                assert_eq!(&actual, expected, "{name}");
            } else {
                let problem = read.expect_err(&name.to_string());
                assert_eq!(problem.property, case["problem"]["property"], "{name}");
                assert_eq!(problem.code, case["problem"]["code"], "{name}");
            }
        }
    }

    #[test]
    fn each_capability_hash_matches_its_vector() {
        for case in cases(&fixture(), "capabilities") {
            let capabilities = read_orb(&managed(case)).unwrap().capabilities();
            let hash = crate::grants::to_hex(&capabilities.hash());
            assert_eq!(hash, case["hash"].as_str().unwrap(), "{}", case["name"]);
            let json = capabilities.to_json();
            assert_eq!(json, case["json"].as_str().unwrap(), "{}", case["name"]);
            assert_eq!(Capabilities::from_json(&json), Some(capabilities));
        }
    }

    #[test]
    fn each_orb_fits_within_its_grant_or_names_what_goes_beyond() {
        let fixture = fixture();
        let named = |name: &Value| {
            let case = cases(&fixture, "capabilities")
                .iter()
                .find(|case| case["name"] == *name)
                .unwrap();
            read_orb(&managed(case)).unwrap().capabilities()
        };
        for case in cases(&fixture, "fits") {
            let beyond = named(&case["current"]).beyond(&named(&case["granted"]));
            let expected: Vec<&str> = case["beyond"]
                .as_array()
                .unwrap()
                .iter()
                .map(|field| field.as_str().unwrap())
                .collect();
            assert_eq!(beyond, expected, "{}", case["name"]);
        }
        for case in cases(&fixture, "hosts") {
            let granted = case["granted"].as_str().unwrap();
            let host = case["host"].as_str().unwrap();
            assert_eq!(host_covers(granted, host), case["covers"] == true, "{host}");
        }
    }

    #[test]
    fn each_trigger_reads_as_its_canonical_text_or_fails() {
        for case in cases(&fixture(), "triggers") {
            let text = case["text"].as_str().unwrap();
            match (Trigger::parse(text), case.get("canonical")) {
                (Ok(trigger), Some(canonical)) => {
                    assert_eq!(trigger.canonical(), *canonical, "{text}")
                }
                (Err(code), None) => assert_eq!(code, case["error"], "{text}"),
                (read, _) => panic!("{text}: {read:?}"),
            }
        }
    }

    #[test]
    fn each_schedule_finds_its_times() {
        for case in cases(&fixture(), "schedules") {
            let name = &case["name"];
            let schedule = Schedule::parse(case["pattern"].as_str().unwrap()).unwrap();
            let zone = TimeZone::get(case["zone"].as_str().unwrap()).unwrap();
            if let Some(next) = case.get("next") {
                let found = schedule.next_after(instant(&case["after"]), &zone);
                assert_eq!(
                    found.map(|time| time.to_string()).as_deref(),
                    next.as_str(),
                    "{name}"
                );
            } else {
                let found = schedule.missed(instant(&case["since"]), instant(&case["now"]), &zone);
                assert_eq!(
                    found.map(|time| time.to_string()).as_deref(),
                    case["missed"].as_str(),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn each_trigger_key_names_one_firing() {
        for case in cases(&fixture(), "trigger_keys") {
            let trigger = Trigger::parse(case["trigger"].as_str().unwrap()).unwrap();
            let key = trigger_key(
                case["orb"].as_str().unwrap(),
                &trigger,
                case["occurrence"].as_str().unwrap(),
            );
            assert_eq!(key, case["key"].as_str().unwrap());
            if let Some(run) = case.get("run_id") {
                assert_eq!(trigger_run_id(&key), run.as_str().unwrap());
                assert!(valid_object_id(&trigger_run_id(&key), ORB_RUN_TYPE));
            }
        }
    }

    #[test]
    fn each_call_key_names_one_call_of_one_step() {
        for case in cases(&fixture(), "call_keys") {
            let key = call_key(
                case["run"].as_str().unwrap(),
                u32::try_from(case["step"].as_u64().unwrap()).unwrap(),
                case["call"].as_str().unwrap(),
            );
            assert_eq!(key, case["key"].as_str().unwrap(), "{case}");
        }
    }

    #[test]
    fn each_run_record_reads_or_names_its_problem() {
        for case in cases(&fixture(), "runs") {
            let name = &case["name"];
            let read = read_orb_run(&managed(case));
            if case["valid"] == true {
                let run = read.unwrap_or_else(|problem| panic!("{name}: {problem}"));
                let actual = serde_json::json!({
                    "orb_id": run.orb_id,
                    "chat_id": run.chat_id,
                    "title": run.title,
                    "started_by": run.started_by.as_str(),
                    "status": run.status.as_str(),
                    "tool_calls": run.tool_calls,
                    "quiet": run.quiet,
                    "resumed": run.resumed,
                    "step": run.step,
                    "executor": run.executor,
                    "epoch": run.epoch,
                    "step_epochs": run.step_epochs,
                    "turn": run.turn,
                    "manifest_version": run.manifest_version,
                    "toolchains": run.toolchains.iter().map(Toolchain::entry).collect::<Vec<_>>(),
                    "programs": run.programs,
                    "rebuildable": run
                        .rebuildable
                        .iter()
                        .map(RunRebuildable::value)
                        .collect::<Vec<_>>(),
                    "base_archive": run.base_archive,
                    "delta_archive": run.delta_archive,
                    "browser_state": run.browser_state,
                    "undo": run.undo.map(UndoState::as_str),
                    "budgets": run.budgets,
                    "limit": run.limit.map(Limit::as_str),
                    "input_tokens": run.input_tokens,
                    "output_tokens": run.output_tokens,
                    "seconds": run.seconds,
                    "denials": run.denials,
                    "services": run.services.iter().map(Service::entry).collect::<Vec<_>>(),
                    "untrusted": run.untrusted.iter().map(UntrustedEntry::value).collect::<Vec<_>>(),
                    "stop_requested": run.stop_requested,
                });
                assert_eq!(&actual, &case["run"], "{name}");
            } else {
                let problem = read.expect_err(&name.to_string());
                assert_eq!(problem.property, case["problem"]["property"], "{name}");
                assert_eq!(problem.code, case["problem"]["code"], "{name}");
            }
        }
    }

    #[test]
    fn versions_of_one_run_settle_the_same_in_any_order() {
        for case in cases(&fixture(), "settled_runs") {
            let name = &case["name"];
            let versions: Vec<OrbRun> = case["versions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|markdown| {
                    let object = managed(&serde_json::json!({
                        "name": name, "path": case["path"], "markdown": markdown,
                    }));
                    read_orb_run(&object).unwrap_or_else(|problem| panic!("{name}: {problem}"))
                })
                .collect();
            let expected = case["keep"].as_u64().map(|keep| {
                let kept = versions[usize::try_from(keep).unwrap()].revision.clone();
                (kept, case["stop"].as_bool().unwrap())
            });
            for turn in 0..versions.len() {
                let mut turned = versions.clone();
                turned.rotate_left(turn);
                for versions in [turned.clone(), turned.into_iter().rev().collect()] {
                    let settled = settle_runs(&versions)
                        .map(|settled| (versions[settled.keep].revision.clone(), settled.stop));
                    assert_eq!(settled, expected, "{name}");
                }
            }
        }
    }

    #[test]
    fn each_activity_log_reads_and_writes_canonically() {
        use crate::run_log::{ChangeState, LogLine, RunLog};
        for case in cases(&fixture(), "activity_logs") {
            let name = &case["name"];
            let log = RunLog::parse(case["body"].as_str().unwrap());
            assert_eq!(log.is_malformed(), case["malformed"] == true, "{name}");
            assert_eq!(log.serialize(), case["serialized"], "{name}");
            if case["malformed"] == true {
                continue;
            }
            let calls: Vec<Value> = log
                .lines
                .iter()
                .filter_map(|line| match line {
                    LogLine::Call(call) => Some(serde_json::json!({
                        "tool": call.tool, "ended": call.ended, "key": call.key,
                    })),
                    _ => None,
                })
                .collect();
            assert_eq!(Value::from(calls), case["calls"], "{name}");
            let changes: Vec<Value> = log
                .changes()
                .map(|change| {
                    serde_json::json!({
                        "kind": change.kind.as_str(),
                        "path": change.path,
                        "object": change.object,
                        "before": change.before,
                        "after": change.after,
                        "key": change.key,
                        "state": match change.state {
                            ChangeState::Done => "done",
                            ChangeState::Undone => "undone",
                            ChangeState::Kept => "kept",
                        },
                    })
                })
                .collect();
            assert_eq!(Value::from(changes), case["changes"], "{name}");
        }
    }

    #[test]
    fn quiet_answers_and_paths_follow_the_fixture() {
        let fixture = fixture();
        for case in cases(&fixture, "quiet") {
            assert_eq!(
                is_quiet(case["answer"].as_str().unwrap()),
                case["quiet"] == true,
                "{}",
                case["answer"]
            );
        }
        for case in cases(&fixture, "paths") {
            if let Some(title) = case.get("title") {
                assert_eq!(orb_folder(title.as_str().unwrap()), case["folder"]);
                continue;
            }
            let orb_path = case["orb_path"].as_str().unwrap();
            assert_eq!(
                run_path(
                    orb_path,
                    case["date"].as_str().unwrap(),
                    case["id"].as_str().unwrap()
                ),
                case["run"]
            );
            assert_eq!(beside(orb_path, MEMORY_FILE), case["memory"]);
            assert_eq!(beside(orb_path, HEARTBEAT_FILE), case["heartbeat"]);
        }
    }

    #[test]
    fn a_new_orb_serializes_in_canonical_order() {
        for case in cases(&fixture(), "serialization") {
            let object = &case["object"];
            let orb = WorkspaceObject {
                id: object["id"].as_str().unwrap().to_owned(),
                object_type: object["type"].as_str().unwrap().to_owned(),
                title: String::new(),
                body: object["body"].as_str().unwrap().to_owned(),
                relative_path: "Orbs/Meetings/Meetings.md".to_owned(),
                revision: String::new(),
                created: object["created"].as_str().map(str::to_owned),
                updated: object["updated"].as_str().map(str::to_owned),
                properties: serde_json::from_value(object["properties"].clone()).unwrap(),
            };
            let bytes = orb_registry().serialize(&orb).unwrap();
            assert_eq!(
                String::from_utf8(bytes).unwrap(),
                case["markdown"],
                "{}",
                case["name"]
            );
            assert!(
                read_orb(&managed(&serde_json::json!({
                    "name": case["name"],
                    "path": "Orbs/Meetings/Meetings.md",
                    "markdown": case["markdown"],
                })))
                .is_ok()
            );
        }
    }
}
