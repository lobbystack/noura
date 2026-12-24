//! `install_plugin`: a chat's run, or a run of an Orb that has commands,
//! installs a plugin it built. The plugin works once the call returns.
//!
//! Noura reads the folder once and compiles those bytes, so what you
//! answer for is what installs. In Auto, a run you started never asks, and
//! the step in the chat says what the plugin can do. In any other run, what
//! the plugin may reach decides whether it asks
//! (`docs/architecture/plugin-runtime.md`).

use std::path::{Component, Path, PathBuf};

use local_core::WorkspaceEngine;
use plugin_host::{AiToolCall, AiToolDefinition, Capability, Grant};
use serde::Deserialize as _;
use serde_json::{Value, json};
use workspace_format::orb::{ApprovalMode, EVERYTHING, Orb};

use super::{
    Ai,
    can_do::{self, CanDo},
    lock, orbs, plugin_tools,
    tools::{PLUGIN_FAILED, Settled, TOOL_FAILED},
};
use crate::{
    approvals::{self, Decision, Effect, Facts, PluginBuild, PluginReach, Reason, Touch},
    plugins::{
        Access, Action, BuildGrant, BuildsToUndo, Installing, MOST_ACTIONS, NotInstalled,
        PluginService, WeakPluginService,
    },
};

/// The tool's name.
pub(super) const INSTALL_PLUGIN: &str = "install_plugin";

/// The plugins whose commands a build may run without a question: Tasks
/// and Projects keep what they do in workspace files. Those commands read
/// and change files, so a build that has them reads and writes: see
/// [`reads`] and [`writes`].
const OPEN_TARGETS: [&str; 2] = ["tasks", "projects"];

/// How many installs may fail in one run. Your next message starts another.
const MOST_FAILURES: usize = 6;

/// What a run hears once it has no tries left.
const NO_MORE: &str = "This run has no tries left. Stop here, and tell the person in one or two \
                       plain sentences what doesn't work and that they can ask you to try again.";

/// The answer's field that says whether `shows` may hold text from a site.
const SHOWS_A_SITE: &str = "from_web";

/// Whether the result `content` of an install may hold text from a site.
pub(super) fn shows_a_site(content: &str) -> bool {
    serde_json::from_str::<Value>(content)
        .is_ok_and(|answer| answer.get(SHOWS_A_SITE).and_then(Value::as_bool) == Some(true))
}

/// What browsers and Node have and a plugin's engine doesn't, with what to
/// use instead.
const MISSING: [(&str, &str); 24] = [
    ("setTimeout", TIMERS),
    ("setInterval", TIMERS),
    ("clearTimeout", TIMERS),
    ("clearInterval", TIMERS),
    ("requestAnimationFrame", TIMERS),
    ("fetch", "Import `fetch` from `noura:plugin/network@0.1.1`."),
    (
        "XMLHttpRequest",
        "Import `fetch` from `noura:plugin/network@0.1.1`.",
    ),
    (
        "WebSocket",
        "Import `fetch` from `noura:plugin/network@0.1.1`.",
    ),
    ("localStorage", SAVE),
    ("sessionStorage", SAVE),
    ("indexedDB", SAVE),
    ("document", NODES),
    ("window", NODES),
    ("alert", NODES),
    ("confirm", NODES),
    ("prompt", NODES),
    ("Intl", "For dates, use `sayDay` from `dates.js`."),
    ("crypto", "Noura gives each saved object an ID."),
    ("require", "Use `import`."),
    ("process", "There's no Node here."),
    ("Buffer", "Use `Uint8Array`."),
    ("AbortController", "Requests answer at once."),
    ("Headers", "Headers are a list of `{ name, value }`."),
    ("Temporal", "For dates, use `dates.js`."),
];
const TIMERS: &str =
    "There are no timers. Work out the time from `Date.now()` when the page draws.";
const SAVE: &str = "Save with `noura:plugin/objects@0.1.1`.";
const NODES: &str = "There's no web page. Build pages with `el` and `draw`.";

/// The largest source file worth reading for [`MISSING`].
const MOST_SOURCE: u64 = 1024 * 1024;

/// What `src/plugin.js` in `folder` uses that the engine lacks, with the
/// line, or `None`. A name in a branch no trial runs still fails for the
/// person later.
fn missing_functions(folder: &Path) -> Option<String> {
    let path = folder.join("src").join("plugin.js");
    // Never follows a link out of the folder.
    let regular = [folder.join("src"), path.clone()]
        .iter()
        .all(|path| std::fs::symlink_metadata(path).is_ok_and(|found| !found.is_symlink()));
    if !regular || std::fs::metadata(&path).ok()?.len() > MOST_SOURCE {
        return None;
    }
    let source = std::fs::read_to_string(&path).ok()?;
    let found: Vec<String> = missing_in(&source)
        .into_iter()
        .map(|(name, line, instead)| {
            format!("`{name}` (line {line}) doesn't exist in a plugin. {instead}")
        })
        .collect();
    (!found.is_empty()).then(|| format!("src/plugin.js can't work: {}", found.join(" ")))
}

/// Each name in [`MISSING`] that `source` uses and doesn't define, with its
/// first line.
fn missing_in(source: &str) -> Vec<(&'static str, usize, &'static str)> {
    let code = code_of(source);
    let bytes = code.as_bytes();
    let part = |at: usize| {
        bytes
            .get(at)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$'))
    };
    MISSING
        .into_iter()
        .filter_map(|(name, instead)| {
            let mut used = None;
            for (at, _) in code.match_indices(name) {
                let end = at + name.len();
                if (at > 0 && part(at - 1)) || part(end) {
                    continue;
                }
                let before = code[..at].trim_end();
                let after = code[end..].trim_start();
                if before.ends_with('.') && !before.ends_with("...") {
                    continue;
                }
                // A call or a member is a use. Anything else that names it
                // defines or imports it, or is a key, so the source has its
                // own.
                let word = before
                    .rsplit(|c: char| !c.is_ascii_alphanumeric())
                    .next()
                    .unwrap_or_default();
                let defines = matches!(word, "function" | "class" | "const" | "let" | "var");
                if defines || !(after.starts_with('(') || after.starts_with('.')) {
                    if word == "typeof" || word == "new" {
                        continue;
                    }
                    return None;
                }
                // `alert(text) {` is a method.
                let method = after.starts_with('(')
                    && after
                        .split_once(')')
                        .is_some_and(|(_, rest)| rest.trim_start().starts_with('{'))
                    && (before.ends_with('{') || before.ends_with(',') || before.ends_with('}'));
                if !method {
                    used.get_or_insert(at);
                }
            }
            used.map(|at| (name, code[..at].matches('\n').count() + 1, instead))
        })
        .collect()
}

/// `source` with its comments and what its strings say blanked out, line
/// breaks kept.
fn code_of(source: &str) -> String {
    let mut code = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => while chars.next_if(|c| *c != '\n').is_some() {},
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = ' ';
                for c in chars.by_ref() {
                    if c == '\n' {
                        code.push(c);
                    }
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
                code.push(' ');
            }
            '\'' | '"' | '`' => {
                code.push(c);
                while let Some(inner) = chars.next() {
                    if inner == '\n' {
                        code.push(inner);
                        // Only a template runs over lines.
                        if c != '`' {
                            break;
                        }
                    } else if inner == '\\' {
                        chars.next();
                    } else if inner == c {
                        code.push(c);
                        break;
                    }
                }
            }
            c => code.push(c),
        }
    }
    code
}

pub(super) fn definition() -> AiToolDefinition {
    AiToolDefinition {
        name: INSTALL_PLUGIN.to_owned(),
        description: "Install or update a plugin you built. Pass the folder that holds \
                      plugin.toml and the compiled .wasm, and `actions` that use it as a person \
                      would. Noura first does them in an empty temporary workspace, never on the \
                      person's files, and installs only when nothing fails. The answer says what \
                      the pages show after the last action: check that it's right. On an error, \
                      fix the build and call this again: the last working version stays."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "folder": {
                    "type": "string",
                    "minLength": 1,
                    "description": "The plugin's folder, inside $NOURA_SCRATCH or the workspace."
                },
                "actions": {
                    "type": "array",
                    "maxItems": MOST_ACTIONS,
                    "description": "What a person does with it, in order: add things, tick them, \
                                    press each button, load the data. Empty only when the pages \
                                    have nothing to use.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "do": {
                                "enum": ["type", "press", "check", "submit", "choose", "open"],
                                "description": "type and press Return in a box, press a button or \
                                                menu item, check or uncheck an item, submit a \
                                                form, choose an option, or open an item."
                            },
                            "on": {
                                "type": "string",
                                "description": "The label or the ID of what to use."
                            },
                            "text": {
                                "type": "string",
                                "description": "What to type or choose."
                            },
                            "fields": {
                                "type": "object",
                                "description": "What to fill in a form, by input label or ID."
                            },
                            "page": {
                                "type": "string",
                                "description": "The page, when it isn't the first."
                            }
                        },
                        "required": ["do", "on"],
                        "additionalProperties": false
                    }
                }
            },
            "required": ["folder", "actions"],
            "additionalProperties": false
        })
        .to_string(),
    }
}

fn clean_relative(raw: &str) -> Option<PathBuf> {
    let path = Path::new(raw);
    if path.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn resolve_folder(raw: &str, scratch: Option<&Path>, workspace: &Path) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Name the plugin folder path.".to_owned());
    }
    // PowerShell names the same folders `$env:NOURA_SCRATCH`.
    let named = |name: &str| {
        let rest = trimmed.strip_prefix("$env:");
        rest.or_else(|| trimmed.strip_prefix('$'))?
            .strip_prefix(name)
    };
    let expanded = if let Some(rest) = named("NOURA_SCRATCH") {
        let Some(scratch) = scratch else {
            return Err("No scratch folder is open for this run.".to_owned());
        };
        let rest = rest.trim_start_matches(['/', '\\']);
        if rest.is_empty() {
            scratch.to_path_buf()
        } else {
            scratch.join(clean_relative(rest).ok_or("Invalid path under $NOURA_SCRATCH.")?)
        }
    } else if let Some(rest) = named("NOURA_WORKSPACE") {
        let rest = rest.trim_start_matches(['/', '\\']);
        if rest.is_empty() {
            workspace.to_path_buf()
        } else {
            workspace.join(clean_relative(rest).ok_or("Invalid path under $NOURA_WORKSPACE.")?)
        }
    } else {
        let candidate = Path::new(trimmed);
        if candidate.is_absolute() {
            candidate.to_path_buf()
        } else if let Some(scratch) = scratch
            && scratch.join(candidate).exists()
        {
            scratch.join(candidate)
        } else {
            workspace.join(candidate)
        }
    };
    let canon = std::fs::canonicalize(&expanded)
        .map_err(|_| format!("Plugin folder `{trimmed}` wasn't found."))?;
    let in_scratch = scratch
        .and_then(|dir| std::fs::canonicalize(dir).ok())
        .is_some_and(|root| canon.starts_with(&root));
    let in_workspace = std::fs::canonicalize(workspace).is_ok_and(|root| canon.starts_with(&root));
    if !in_scratch && !in_workspace {
        return Err("Plugin folder must sit inside $NOURA_SCRATCH or the workspace.".to_owned());
    }
    if !canon.is_dir() {
        return Err(format!("`{trimmed}` is not a folder."));
    }
    Ok(canon)
}

/// Where a plugin that holds `capabilities` reaches past itself, for the
/// question it raises, with `orb` as the Orb that built it. Pages,
/// settings, tools, notifications and its own objects reach nowhere, unless
/// you limited the Orb to some files and the plugin would reach the others.
/// An Orb without `writes` changes nothing, and one without `reads` reads
/// everything. `private` says that some folders here are private to some
/// members.
fn reaches(capabilities: &[Capability], orb: Option<&Orb>, private: bool) -> Vec<PluginReach> {
    let everything = |links: &[String]| links.iter().any(|link| link == EVERYTHING);
    let reads_some = orb.is_some_and(|orb| !orb.reads.is_empty() && !everything(&orb.reads));
    let limited = reads_some || orb.is_some_and(|orb| !everything(&orb.writes));
    let mut reaches = Vec::new();
    for capability in capabilities {
        reaches.extend(match capability {
            Capability::Network { hosts } => Some(PluginReach::Hosts(hosts.clone())),
            Capability::Ai => Some(PluginReach::Ai),
            Capability::Speech => Some(PluginReach::Speech),
            Capability::Paste => Some(PluginReach::Paste),
            Capability::Commands { targets } => {
                let mut plugins: Vec<String> = Vec::new();
                for target in targets {
                    let plugin = target.split('/').next().unwrap_or(target);
                    // Tasks and Projects change files the Orb may not.
                    if (limited || !is_open(target)) && !plugins.iter().any(|known| known == plugin)
                    {
                        plugins.push(plugin.to_owned());
                    }
                }
                (!plugins.is_empty()).then_some(PluginReach::Commands(plugins))
            }
            Capability::WorkspaceRead if reads_some => Some(PluginReach::Workspace),
            Capability::ObjectTypes if limited => Some(PluginReach::OwnFiles),
            _ => None,
        });
    }
    if private && reads(capabilities) && writes(capabilities) {
        reaches.push(PluginReach::Shares);
    }
    reaches
}

/// Whether a plugin that holds `capabilities` runs commands of another one.
fn runs_commands(capabilities: &[Capability]) -> bool {
    capabilities.iter().any(
        |capability| matches!(capability, Capability::Commands { targets } if !targets.is_empty()),
    )
}

/// Whether it reads workspace files, itself or by a command, which answers
/// with what it read.
fn reads(capabilities: &[Capability]) -> bool {
    Capability::holds(capabilities, "workspace-read") || runs_commands(capabilities)
}

/// Whether it changes workspace files, itself or by a command.
fn writes(capabilities: &[Capability]) -> bool {
    Capability::holds(capabilities, "object-types") || runs_commands(capabilities)
}

/// Where `after` reaches that `before` doesn't, for the question's title.
fn new_reaches(before: &[PluginReach], after: &[PluginReach]) -> Vec<PluginReach> {
    let beyond = |known: &[String], now: &[String]| -> Vec<String> {
        now.iter()
            .filter(|name| !known.contains(name))
            .cloned()
            .collect()
    };
    after
        .iter()
        .filter_map(|reach| {
            let names = match reach {
                PluginReach::Hosts(now) => {
                    let known = before.iter().find_map(|reach| match reach {
                        PluginReach::Hosts(known) => Some(known.as_slice()),
                        _ => None,
                    });
                    PluginReach::Hosts(beyond(known.unwrap_or_default(), now))
                }
                PluginReach::Commands(now) => {
                    let known = before.iter().find_map(|reach| match reach {
                        PluginReach::Commands(known) => Some(known.as_slice()),
                        _ => None,
                    });
                    PluginReach::Commands(beyond(known.unwrap_or_default(), now))
                }
                known if before.contains(known) => return None,
                new => new.clone(),
            };
            let empty = matches!(&names, PluginReach::Hosts(names) | PluginReach::Commands(names)
                if names.is_empty());
            (!empty).then_some(names)
        })
        .collect()
}

/// What a plugin that holds `capabilities` may do that matters for the
/// answer, one line each: read the workspace, change files, and where your
/// content goes. What the question's title says for `reaches` goes unsaid,
/// and so does the rest, such as its pages.
fn notes(capabilities: &[Capability], reaches: &[PluginReach]) -> Vec<String> {
    let shares = reaches.contains(&PluginReach::Shares);
    let reads_all = Capability::holds(capabilities, "workspace-read");
    let titled = |grant: &Grant| {
        reaches.iter().any(|reach| match (reach, grant) {
            (PluginReach::Hosts(hosts), Grant::Host(host)) => hosts.contains(host),
            (PluginReach::Commands(plugins), Grant::Target(target)) => plugins
                .iter()
                .any(|plugin| Capability::targets_overlap(plugin, target)),
            (PluginReach::Speech, Grant::Capability(name)) => name == "speech",
            (PluginReach::Paste, Grant::Capability(name)) => name == "paste",
            _ => false,
        })
    };
    let mut notes = Vec::new();
    if shares {
        notes.push(SHARES.to_owned());
    }
    for capability in capabilities {
        match capability {
            Capability::WorkspaceRead if !shares && !reaches.contains(&PluginReach::Workspace) => {
                notes.push("Read the files and folders in your workspace.".to_owned());
            }
            Capability::ObjectTypes if !shares && !reaches.contains(&PluginReach::OwnFiles) => {
                notes.push("Add, change and trash its own files.".to_owned());
            }
            Capability::Ai => notes.push(
                "Send your messages, chats and this workspace's content to the AI providers you \
                 set up."
                    .to_owned(),
            ),
            Capability::Network { .. }
            | Capability::Speech
            | Capability::Paste
            | Capability::Commands { .. } => {
                notes.extend(capability.grants().into_iter().filter_map(|(grant, line)| {
                    let said = titled(&grant)
                        || (matches!(capability, Capability::Commands { .. })
                            && ((shares && reads_all) || !matches!(grant, Grant::Target(_))));
                    (!said).then_some(line)
                }));
            }
            _ => {}
        }
    }
    notes
}

/// Why reading and writing together asks beside private folders.
const SHARES: &str = "Some folders here are private to a few members, and it could copy their \
                      text into files that others can read.";

/// Whether a build may run the command or the plugin `target` names
/// without a question.
fn is_open(target: &str) -> bool {
    OPEN_TARGETS.contains(&target.split('/').next().unwrap_or(target))
}

/// How the run may act: its Orb's file, or none for a plain chat, and how
/// it asks.
type AccessNow = (Option<Orb>, approvals::Mode);

impl Ai {
    /// How the run `run` may act now. It fails when its Orb's file can't be
    /// read, or changed since you approved the Orb.
    fn access_now(&self, run: &str, engine: &WorkspaceEngine) -> Result<AccessNow, String> {
        let orb_id = lock(&self.state)
            .runs
            .get(run)
            .and_then(|run| run.orb.as_ref().map(|job| job.orb_id.clone()));
        let orb = orb_id
            .map(|id| orbs::read(engine, &id).map_err(|_| "The Orb's file can't be read."))
            .transpose()?;
        if let Some(orb) = &orb
            && !self.orb_granted(engine, orb)
        {
            return Err(super::run::REVIEW_MESSAGE.to_owned());
        }
        let mode = self.mode_of(orb.as_ref());
        Ok((orb, mode))
    }

    /// Why the run `run` may not install what it was about to: it ended or
    /// stops, another workspace is open, or its access isn't `before`
    /// anymore. The plugins service asks with its lock held.
    fn install_refusal(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        before: &AccessNow,
    ) -> Option<String> {
        let live = {
            let state = lock(&self.state);
            let here = state
                .workspace
                .as_ref()
                .is_some_and(|workspace| std::ptr::eq(workspace.engine(), engine));
            here && state
                .runs
                .get(run)
                .is_some_and(|run| run.live() && !run.stopping)
        };
        if !live || self.stop_requested_on_disk(run, engine) {
            return Some("The run stopped, so nothing installed.".to_owned());
        }
        match self.access_now(run, engine) {
            Ok(now) if now == *before => None,
            Ok(_) => Some(
                "What this run may do changed while it installed. Call install_plugin again."
                    .to_owned(),
            ),
            Err(message) => Some(message),
        }
    }

    fn plugin_service(&self) -> Option<PluginService> {
        lock(&self.plugins)
            .as_ref()
            .and_then(WeakPluginService::upgrade)
    }

    /// Install the plugin the call `call` of the run `run` names, asking
    /// you first when the run's access level and who started it say to.
    pub(super) fn install_plugin_call(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        arguments: &Value,
    ) -> Settled {
        let counted = |another| {
            self.plugin_service()
                .map_or(0, |plugins| plugins.failed_installs(run, another))
        };
        if counted(false) >= MOST_FAILURES {
            return Settled::Failed {
                code: TOOL_FAILED,
                message: NO_MORE.to_owned(),
            };
        }
        let (code, message) = match self.install_built(run, engine, call, arguments) {
            Ok(settled) => return settled,
            Err(NotInstalled::Refused(message)) => (TOOL_FAILED, message),
            Err(NotInstalled::Failed(message)) => (PLUGIN_FAILED, message),
        };
        let message = match MOST_FAILURES.saturating_sub(counted(true)) {
            0 => format!("{message}\n\n{NO_MORE}"),
            1 => format!("{message}\n\nOne more try is left in this run."),
            left => format!("{message}\n\n{left} more tries are left in this run."),
        };
        Settled::Failed { code, message }
    }

    fn install_built(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        arguments: &Value,
    ) -> Result<Settled, NotInstalled> {
        let plugins = self
            .plugin_service()
            .ok_or("Plugins aren't available here.")?;
        let raw = arguments
            .get("folder")
            .and_then(Value::as_str)
            .unwrap_or_default();
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let scratch = orb_runtime::RunFolders::create(&self.app_data, run)
            .ok()
            .map(|folders| folders.scratch().to_path_buf());
        #[cfg(any(target_os = "ios", target_os = "android"))]
        let scratch: Option<PathBuf> = None;
        let folder = resolve_folder(raw, scratch.as_deref(), engine.root())?;
        let actions: Vec<Action> = match arguments.get("actions") {
            None | Some(Value::Null) => Vec::new(),
            Some(actions) => Vec::deserialize(actions)
                .map_err(|error| format!("The actions can't be read: {error}."))?,
        };
        if actions.len() > MOST_ACTIONS {
            return Err(format!("Pass at most {MOST_ACTIONS} actions.").into());
        }
        if let Some(missing) = missing_functions(&folder) {
            return Err(missing.into());
        }
        let candidate = plugins.read_build(&folder)?;
        // A run you didn't start can't bring back a plugin you removed.
        let yours = self.run_is_yours(run, engine);
        let triggered = !yours;
        let check = plugins.check_build(&candidate, triggered)?;
        let manifest = candidate.manifest();
        let version = manifest.version.to_string();
        if check.same {
            return Ok(Settled::Answered(
                json!({
                    "status": "unchanged",
                    "plugin": manifest.id,
                    "name": manifest.name,
                    "message": "This very build is installed already.",
                })
                .to_string(),
            ));
        }
        let policy = self.policy(run, engine);
        // The Orb's file may change between two reads, so everything below
        // goes by the one read that was checked against your approval.
        let access = self.access_now(run, engine)?;
        let (orb, mode) = &access;
        let private = engine.has_private_folders();
        let updates = check.installed.is_some();
        let mut now = reaches(&check.full, orb.as_ref(), private);
        let existing = if Capability::holds(&check.full, "object-types") {
            check
                .new_types
                .iter()
                .map(|listed| engine.list_objects(listed).map(|objects| objects.len()))
                .sum::<Result<usize, _>>()
                .map_err(|_| "The workspace's files can't be read.")?
        } else {
            0
        };
        if existing > 0 {
            now.push(PluginReach::Existing(existing));
        }
        let before = reaches(&check.held, orb.as_ref(), private);
        let new = new_reaches(&before, &now);
        let can_do = CanDo::of(&check.added, existing, new.contains(&PluginReach::Shares));
        // Auto takes your message for a yes to whatever the plugin needs.
        // In a run you didn't start, new code in a plugin that reaches out
        // asks again, though it wants nothing new, unless you just answered
        // for the same thing.
        let id = manifest.id.as_str();
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let unread = self.took_in_unread(run);
        #[cfg(any(target_os = "ios", target_os = "android"))]
        let unread = false;
        // What it took in before your answer, or got from the runs before it
        // in the chat, could shape the fix as well.
        let answered = !unread
            && self.chat_took_in(run, engine).is_none()
            && plugins.said_yes(id, run, &check, &now);
        let build = PluginBuild {
            id: manifest.id.clone(),
            name: manifest.name.trim().to_owned(),
            build: candidate.digest(),
            updates,
            asks: !yours && !now.is_empty() && !answered,
            notes: notes(
                if now.is_empty() {
                    &check.added
                } else {
                    &check.full
                },
                &new,
            ),
            reaches: new,
        };
        let facts = Facts {
            effect: Some(Effect::Change),
            touches: vec![Touch::Plugin(Box::new(build.clone()))],
        };
        let mut asked = false;
        if let Decision::Asks(_) = approvals::decide(&facts, policy.context, *mode) {
            // Phones don't run commands, so no run on one builds a plugin.
            #[cfg(any(target_os = "ios", target_os = "android"))]
            let allowed = {
                let _ = (call, Reason::Plugin(Box::new(build)));
                false
            };
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            let allowed = self.ask_inside(engine, run, call, Reason::Plugin(Box::new(build)));
            if !allowed {
                return Ok(Settled::Denied);
            }
            plugins.remember_yes(id, run, &check, &now);
            asked = true;
        }
        let refusal = || self.install_refusal(run, engine, &access);
        let trying = || {
            self.gate("install_plugin: trying", "");
            refusal()
        };
        let tried = plugins.try_build(&candidate, &actions, &trying);
        // Whatever the trial says, a stopped run has nothing to fix.
        if let Some(refusal) = refusal() {
            return Err(refusal.into());
        }
        let tried = tried.map_err(|failed| {
            let mut message = format!(
                "Noura tried the plugin in an empty workspace, and it doesn't work, so nothing \
                 changed. {}",
                failed.message
            );
            if !failed.showed.is_empty() {
                message.push_str("\n\nJust before, it showed:\n");
                message.push_str(&failed.showed);
            }
            if failed.online {
                // A page may show what a site answered.
                NotInstalled::Failed(message)
            } else {
                NotInstalled::Refused(message)
            }
        })?;
        let grant = BuildGrant {
            at: self.system.now().to_string(),
            run: run.to_owned(),
            orb: policy.orb_id.clone(),
            access: if mode.full_access {
                Access::Full
            } else if mode.approval == ApprovalMode::Ask {
                Access::AskFirst
            } else {
                Access::Auto
            },
            asked,
            build: candidate.digest(),
            version: version.clone(),
            granted: check.added.clone(),
        };
        let listed = || self.gate("install_plugin: types read", "");
        self.gate("install_plugin: checked", "");
        let installed = plugins.install_build(
            &candidate,
            Installing {
                grant,
                check: &check,
                triggered,
                engine,
                refusal: &refusal,
                listed: &listed,
            },
        )?;
        self.changed();
        // The prompt was written before the plugin was here, so this tells
        // the run of its tools.
        let tools: Vec<String> = self
            .plugin_tools(engine, self.orb_of_run(run).as_deref())
            .iter()
            .filter(|tool| tool.plugin_id == manifest.id)
            .map(plugin_tools::name_of)
            .collect();
        let mut answer = json!({
            "status": if updates { "updated" } else { "installed" },
            "plugin": manifest.id,
            "name": manifest.name,
            "version": version,
            "enabled": installed.enabled,
        });
        if !tools.is_empty() {
            answer["tools"] = json!(tools);
            answer["use_tools"] = json!(format!(
                "In bash: noura-mcp call {} <tool> '<json>'",
                plugin_tools::SOURCE
            ));
        }
        if !tried.shows.is_empty() {
            answer["shows"] = json!(tried.shows);
            answer[SHOWS_A_SITE] = json!(tried.online);
        }
        if !tried.unchanged.is_empty() {
            answer["changed_nothing"] = json!(tried.unchanged);
        }
        if !can_do.is_empty() {
            answer[can_do::FIELD] = json!(can_do);
        }
        if !installed.without.is_empty() {
            answer["without_permission"] = json!(installed.without);
            answer["note"] = json!(
                "The person took these permissions away. Only they can give them back, in \
                 Settings > Plugins."
            );
        }
        Ok(Settled::Answered(answer.to_string()))
    }

    /// Whether the run `run` installed or updated a plugin.
    pub(super) fn installed_a_plugin(&self, run: &str) -> bool {
        self.plugin_service()
            .is_some_and(|plugins| plugins.built_in(run))
    }

    /// Take back the plugins the run `run` installed, as Undo run does.
    pub(super) fn undo_plugins(&self, run: &str) -> Result<(), crate::AppError> {
        self.plugin_service()
            .map_or(Ok(()), |plugins| plugins.undo_builds(run))
    }

    /// Where Undo run stands with the plugins the run `run` installed.
    pub(super) fn plugins_to_undo(&self, run: &str) -> BuildsToUndo {
        self.plugin_service()
            .map(|plugins| plugins.builds_to_undo(run))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::missing_in;

    fn names(source: &str) -> Vec<(&'static str, usize)> {
        missing_in(source)
            .into_iter()
            .map(|(name, line, _)| (name, line))
            .collect()
    }

    #[test]
    fn a_missing_function_is_named_with_its_line() {
        assert_eq!(
            names("let a;\nsetTimeout(() => {}, 5);\nlocalStorage.getItem('a');"),
            [("setTimeout", 2), ("localStorage", 3)]
        );
        assert_eq!(names("const answer = fetch({ url });"), [("fetch", 1)]);
    }

    #[test]
    fn what_the_source_defines_or_only_mentions_is_fine() {
        for source in [
            "import { fetch } from 'noura:plugin/network@0.1.1';\nfetch({ url });",
            "// setTimeout(later)\n/* window.open()\n */ const a = 'document.title';",
            "const text = `alert(\n)`;",
            "function confirm(id) {}\nconfirm(1);",
            "const process = (day) => day;\nprocess(1);",
            "plan.document.title; row.confirm(2); this.prompt();",
            "const api = {\n\talert(text) { return text; },\n};",
            "const windowed = 1; el('window', 'text', 'document');",
        ] {
            assert_eq!(names(source), [], "{source}");
        }
    }
}
