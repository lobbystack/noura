//! Each call's gate (ADR 0009): what the kernel knows of a call before it
//! runs, the class [`crate::approvals`] gives it under the run's Orb, and
//! whether an approval you signed, on this device or another, already
//! covers it.
//!
//! A run's trust comes from its chat: the run read untrusted content once
//! a web search or a page read it called returned. After that, a fetch
//! runs without asking when its address appears verbatim in a message of
//! yours, in the result of a tool other than the web tools, or in a
//! result of the run's own calls, such as a search result or a page's
//! link, as long as it carries no text the run read from the workspace.

use std::collections::HashSet;

use jiff::Timestamp;
use local_core::{ChatMessage, ChatMessageKind, ChatMessageStatus, WorkspaceEngine};
use plugin_host::{AiToolCall, KERNEL_PLUGIN_ID};
use serde_json::Value;
use workspace_format::{
    grants::Record,
    orb::{self, ApprovalMode, Orb},
};

use crate::{
    ai::{Ai, Target, files, lock, notes, orbs},
    approvals::{
        self, ApprovalScope, Asked, Context, Decision, Facts, Mode, Reason, ToolWords, Touch,
    },
};

/// How often a call that asked from inside looks for an approval another
/// device signed, and for Stop.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
const INSIDE_LOOK: std::time::Duration = std::time::Duration::from_millis(500);

/// What every call of one step of a run is judged by.
pub(crate) struct Policy {
    /// The Orb's ID, the default Orb's for a plain chat.
    pub(crate) orb_id: String,
    /// The Orb's file, or none for the default Orb.
    pub(crate) orb: Option<Orb>,
    pub(crate) mode: Mode,
    pub(crate) context: Context,
    /// What you and trusted tools wrote in the run's chat.
    trusted: String,
    /// What the run's tools returned, the web tools' results included,
    /// and what tools other than the web tools returned in the run's
    /// chat: text the run read from the workspace. See [`fetch_touch`].
    heard: String,
    read: String,
    /// The Orb's name, and the run's chat's title, for its approvals.
    orb_title: String,
    run_title: String,
    /// The call approvals of your devices, read once a call asks.
    approvals: Option<Vec<Record>>,
}

/// A call that asks, and what its approval shows and records.
#[derive(Clone, Debug)]
pub(crate) struct Ask {
    pub(crate) reason: Reason,
    pub(crate) asked: Asked,
    /// The action, in the kernel's words.
    pub(crate) action: String,
    pub(crate) scopes: Vec<ApprovalScope>,
    pub(crate) orb_title: String,
    pub(crate) run_title: String,
    /// When it asked.
    pub(crate) since: Timestamp,
    /// The model's call that asked from inside while it ran, when the
    /// approval's own ID isn't that call's: a command's new host, or a
    /// change its write-back held.
    pub(crate) inside: Option<String>,
}

/// The names of the web tools and the browser tools, as a run offers
/// them: what they return came from the web.
fn is_web_call(name: &str) -> bool {
    name.strip_prefix(&format!("{KERNEL_PLUGIN_ID}__"))
        .is_some_and(|tool| orbs::is_web_tool(tool) || is_browser(tool))
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn is_browser(tool: &str) -> bool {
    crate::ai::browser::is_browser_tool(tool)
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn is_browser(_tool: &str) -> bool {
    false
}

/// The names of the command tools, whose results say themselves whether
/// the command reached the network.
fn is_command_call(name: &str) -> bool {
    name.strip_prefix(&format!("{KERNEL_PLUGIN_ID}__"))
        .is_some_and(|tool| matches!(tool, "run" | "run_poll"))
}

/// Whether a command tool's result `content` says its output is
/// untrusted: the command reached the network, or ran where Noura can't
/// tell.
fn untrusted_command(content: &str) -> bool {
    serde_json::from_str::<Value>(content)
        .ok()
        .and_then(|value| value.get("untrusted").and_then(Value::as_bool))
        .unwrap_or(false)
}

/// What the run `run` of the chat whose messages are `messages` read:
/// whether a web or browser tool it called returned, or a command that
/// reached the network, and the text you and trusted tools wrote.
fn trust(run: &str, messages: &[ChatMessage]) -> (bool, String) {
    let command_calls: HashSet<&str> = messages
        .iter()
        .filter(|message| {
            message.kind == ChatMessageKind::ToolCall
                && message.tool_name.as_deref().is_some_and(is_command_call)
        })
        .filter_map(|message| message.tool_call_id.as_deref())
        .collect();
    let web_calls: HashSet<&str> = messages
        .iter()
        .filter(|message| {
            message.kind == ChatMessageKind::ToolCall
                && message.tool_name.as_deref().is_some_and(is_web_call)
        })
        .filter_map(|message| message.tool_call_id.as_deref())
        .collect();
    let mut tainted = false;
    let mut trusted = String::new();
    for message in messages {
        let web = message.tool_call_id.as_deref().is_some_and(|call| {
            web_calls.contains(call)
                || (command_calls.contains(call) && untrusted_command(&message.content))
        });
        match message.kind {
            ChatMessageKind::User => {
                trusted.push_str(&message.content);
                trusted.push('\n');
            }
            ChatMessageKind::ToolResult if web => {
                tainted |= message.run_id == run && message.status == ChatMessageStatus::Completed;
            }
            ChatMessageKind::ToolResult => {
                trusted.push_str(&message.content);
                trusted.push('\n');
            }
            _ => {}
        }
    }
    (tainted, trusted)
}

/// The fewest characters in a row an address must share with text the
/// run read from the workspace to count as carrying it.
const CARRIED_TEXT: usize = 16;

/// The fewest characters a query value the workspace text holds must have
/// to count as carried.
const CARRIED_VALUE: usize = 8;

/// The most characters of an address, past its host, the gate looks
/// through for workspace text.
const LOOKED_AT: usize = 2048;

/// What the run `run` of the chat whose messages are `messages` heard and
/// read: the completed results of its own tool calls, web results
/// included, and the results of every call in the chat but the web
/// tools', which is text from the workspace.
fn results(run: &str, messages: &[ChatMessage]) -> (String, String) {
    let web_calls: HashSet<&str> = messages
        .iter()
        .filter(|message| {
            message.kind == ChatMessageKind::ToolCall
                && message.tool_name.as_deref().is_some_and(is_web_call)
        })
        .filter_map(|message| message.tool_call_id.as_deref())
        .collect();
    let mut heard = String::new();
    let mut read = String::new();
    for message in messages {
        if message.kind != ChatMessageKind::ToolResult {
            continue;
        }
        if message.run_id == run && message.status == ChatMessageStatus::Completed {
            heard.push_str(&message.content);
            heard.push('\n');
        }
        let web = message
            .tool_call_id
            .as_deref()
            .is_some_and(|call| web_calls.contains(call));
        if !web {
            read.push_str(&message.content);
            read.push('\n');
        }
    }
    (heard, read)
}

/// What a fetch of `url` touches under `policy`. An address you or a
/// trusted tool gave in the run's chat touches nothing, and so does one a
/// result of the run's own tools holds verbatim, a search result or a
/// page's link, unless it carries text the run read from the workspace.
/// Any other address is one the model built or changed.
fn fetch_touch(policy: &Policy, url: &str) -> Option<Touch> {
    if policy.trusted.contains(url) {
        return None;
    }
    if let Some(text) = carried(url, &policy.read) {
        return Some(Touch::CarriesText(url.to_owned(), text));
    }
    (!policy.heard.contains(url)).then(|| Touch::UnseenUrl(url.to_owned()))
}

/// The text of `read`, what the run read from the workspace, that the
/// address `url` carries past its host, the longest first: a run of at
/// least [`CARRIED_TEXT`] characters, as the address holds it or decoded,
/// or a query value of at least [`CARRIED_VALUE`] characters. Text that
/// `read` holds as the start of this very address, as a note's link to
/// the page, isn't carried.
pub(crate) fn carried(url: &str, read: &str) -> Option<String> {
    if read.is_empty() {
        return None;
    }
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(cut);
    let tail: String = tail.chars().take(LOOKED_AT).collect();
    let own = |end: usize| read.contains(&format!("{authority}{}", &tail[..end]));
    let mut found: Option<String> = None;
    let mut keep = |text: &str| {
        if found
            .as_ref()
            .is_none_or(|known| text.chars().count() > known.chars().count())
        {
            found = Some(text.to_owned());
        }
    };
    for (start, end) in shared_runs(&tail, read) {
        if !own(end) {
            keep(&tail[start..end]);
        }
    }
    let decoded = decode(&tail, false);
    if decoded != tail {
        for (start, end) in shared_runs(&decoded, read) {
            keep(&decoded[start..end]);
        }
    }
    if let Some(question) = tail.find('?') {
        let query_end = tail[question..]
            .find('#')
            .map_or(tail.len(), |at| question + at);
        let mut at = question + 1;
        for pair in tail[question + 1..query_end].split('&') {
            let pair_end = at + pair.len();
            if let Some((_, value)) = pair.split_once('=') {
                let value = decode(value, true);
                let value = value.trim();
                if value.chars().count() >= CARRIED_VALUE && read.contains(value) && !own(pair_end)
                {
                    keep(value);
                }
            }
            at = pair_end + 1;
        }
    }
    found
}

/// The byte ranges of `text` that `read` holds, each at least
/// [`CARRIED_TEXT`] characters long.
fn shared_runs(text: &str, read: &str) -> Vec<(usize, usize)> {
    let bounds: Vec<usize> = text
        .char_indices()
        .map(|(at, _)| at)
        .chain([text.len()])
        .collect();
    let chars = bounds.len() - 1;
    if chars < CARRIED_TEXT {
        return Vec::new();
    }
    let windows: Vec<&str> = (0..=chars - CARRIED_TEXT)
        .map(|start| &text[bounds[start]..bounds[start + CARRIED_TEXT]])
        .collect();
    let Ok(automaton) = aho_corasick::AhoCorasick::new(&windows) else {
        return Vec::new();
    };
    let mut shared = vec![false; windows.len()];
    for found in automaton.find_overlapping_iter(read) {
        shared[found.pattern().as_usize()] = true;
    }
    // Windows that follow each other make one run when `read` holds it
    // whole.
    let mut runs = Vec::new();
    let mut start = 0;
    while start < shared.len() {
        if !shared[start] {
            start += 1;
            continue;
        }
        let mut last = start;
        while last + 1 < shared.len() && shared[last + 1] {
            last += 1;
        }
        let whole = (bounds[start], bounds[last + CARRIED_TEXT]);
        if read.contains(&text[whole.0..whole.1]) {
            runs.push(whole);
        } else {
            runs.push((bounds[start], bounds[start + CARRIED_TEXT]));
        }
        start = last + 1;
    }
    runs
}

/// `text` with its percent escapes decoded, and a plus as a space when
/// `form` says it's a query value. Bytes that don't decode to UTF-8 stay
/// as replacement characters.
fn decode(text: &str, form: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'%'
            && let Some(hex) = text.get(at + 1..at + 3)
            && let Ok(value) = u8::from_str_radix(hex, 16)
        {
            out.push(value);
            at += 3;
            continue;
        }
        out.push(if form && byte == b'+' { b' ' } else { byte });
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Policy {
    /// The Orb's name.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn orb_title(&self) -> &str {
        &self.orb_title
    }

    /// The run's chat's title.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn run_title(&self) -> &str {
        &self.run_title
    }
}

impl Ai {
    /// The policy the calls of the run `id` follow now, from its Orb's file
    /// or this device's choice for the default Orb, and from its chat.
    pub(crate) fn policy(&self, id: &str, engine: &WorkspaceEngine) -> Policy {
        let (chat, orb_id) = {
            let state = lock(&self.state);
            let run = state.runs.get(id);
            (
                run.map(|run| run.chat.clone()).unwrap_or_default(),
                run.and_then(|run| run.orb.as_ref().map(|job| job.orb_id.clone())),
            )
        };
        let orb = orb_id.and_then(|orb_id| orbs::read(engine, &orb_id).ok());
        let mode = match &orb {
            Some(orb) => Mode {
                approval: orb.approval,
                full_access: orb.full_access,
            },
            None => Mode {
                approval: if self.asks_before_changes() {
                    ApprovalMode::Ask
                } else {
                    ApprovalMode::Auto
                },
                full_access: false,
            },
        };
        let (run_title, messages) = engine
            .read_chat(&chat)
            .map(|read| (read.chat.title, read.messages))
            .unwrap_or_default();
        let (tainted, trusted) = trust(id, &messages);
        let (heard, read) = results(id, &messages);
        let orb_title = orb.as_ref().map_or_else(
            || orbs::DEFAULT_ORB_TITLE.to_owned(),
            |orb| orb.title.clone(),
        );
        Policy {
            orb_id: orb
                .as_ref()
                .map_or_else(|| orb::DEFAULT_ORB_ID.to_owned(), |orb| orb.id.clone()),
            orb,
            mode,
            context: Context {
                tainted,
                // Only a command's class depends on the sandbox, so the
                // gate asks the probe for command calls alone.
                sandbox: true,
            },
            trusted,
            heard,
            read,
            orb_title,
            run_title,
            approvals: None,
        }
    }

    /// What the kernel knows of `call` to `target` under `policy` before
    /// it runs.
    fn facts(
        &self,
        engine: &WorkspaceEngine,
        policy: &Policy,
        run: &str,
        target: &Target,
        call: &AiToolCall,
    ) -> Facts {
        #[cfg(any(target_os = "ios", target_os = "android"))]
        let _ = run;
        let arguments: Value = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
        let text = |name: &str| arguments.get(name).and_then(Value::as_str).map(str::trim);
        if target.plugin != KERNEL_PLUGIN_ID {
            // A plugin changes objects of its own types through the
            // objects interface, which the run's undo takes back, wherever
            // the Orb's `writes` reach, as ADR 0009 counts creating a task.
            return Facts {
                effect: approvals::plugin_effect(target.read_only, target.effect),
                touches: Vec::new(),
            };
        }
        let mut touches = Vec::new();
        match target.tool.as_str() {
            "read" => {
                if let Some(orb) = &policy.orb
                    && let Some(path) = notes::read_path(
                        engine,
                        Some(&orb.relative_path),
                        text("link"),
                        text("path"),
                    )
                    && !orbs::may_read(engine, orb, &path)
                {
                    touches.push(Touch::ReadOutside(path));
                }
            }
            "remember" => {
                // A memory outside the Orb's folder is an instruction
                // surface the sheet names. One the refusal list refuses
                // fails without asking.
                if let Some(orb) = &policy.orb
                    && let Some(path) = orbs::memory_elsewhere(engine, orb)
                    && engine.check_agent_write(&path).is_ok()
                {
                    touches.push(Touch::InstructionSurface(path));
                }
                touches.push(Touch::Memory);
            }
            // A path the refusal list refuses fails without asking.
            "write" | "edit" => {
                if let Some(path) = files::path_of(&arguments)
                    && engine.check_agent_write(&path).is_ok()
                {
                    if files::instruction_surface(engine, &path) {
                        touches.push(Touch::InstructionSurface(path));
                    } else if let Some(orb) = &policy.orb
                        && !files::may_write(engine, orb, &path)
                    {
                        touches.push(Touch::WriteOutside(path));
                    }
                }
            }
            // A page read runs without asking for an address that a
            // message or a tool result of the run holds verbatim, unless
            // it carries workspace text.
            "web_fetch" => {
                if let Some(url) = text("url") {
                    touches.extend(fetch_touch(policy, url));
                }
            }
            // Opening a page in the browser follows the web-read rules.
            "browser_open" => {
                if let Some(url) = text("url")
                    && !policy.trusted.contains(url)
                {
                    touches.push(Touch::UnseenUrl(url.to_owned()));
                }
            }
            // A command is a reversible change in the sandbox, and asks
            // with its whole line on a computer without one.
            "run" => touches.push(Touch::Command(
                arguments
                    .get("command")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            )),
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            tool if crate::ai::browser::acts_on_site(tool) => {
                // The first action on a site asks, unless the Orb's
                // `network` holds it. A sensitive field asks nothing: the
                // call waits for you to fill it.
                let (site, sensitive, _) = self.browser_target(run, tool, &arguments);
                let fills = matches!(tool, "browser_type" | "browser_select");
                if let Some(site) = site
                    && !(fills && sensitive.is_some())
                    && !crate::ai::browser::site_granted(policy.orb.as_ref(), &site)
                {
                    touches.push(Touch::Site(site));
                }
            }
            _ => {}
        }
        Facts {
            effect: approvals::kernel_effect(&target.tool),
            touches,
        }
    }

    /// Whether `call` of the run `run` asks, under `policy`: none when it
    /// runs as it is or an approval of yours covers it.
    pub(in crate::ai) fn gate_call(
        &self,
        engine: &WorkspaceEngine,
        policy: &mut Policy,
        run: &str,
        target: &Target,
        call: &AiToolCall,
    ) -> Option<Ask> {
        let facts = self.facts(engine, policy, run, target, call);
        let mut context = policy.context;
        if facts
            .touches
            .iter()
            .any(|touch| matches!(touch, Touch::Command(_)))
        {
            context.sandbox = self.commands_sandboxed();
        }
        let Decision::Asks(reason) = approvals::decide(&facts, context, policy.mode) else {
            return None;
        };
        let asked = Asked {
            orb: policy.orb_id.clone(),
            run: run.to_owned(),
            call: call.id.clone(),
            tool: approvals::record_tool(&reason, &call.name),
            target: approvals::target(&reason),
            arguments: approvals::arguments_hash(&call.arguments),
        };
        let now = self.system.now();
        let records = policy
            .approvals
            .get_or_insert_with(|| self.grants.call_approvals(engine));
        if records
            .iter()
            .any(|record| approvals::approves(record, &asked, now))
        {
            self.note_approved(run, &reason);
            return None;
        }
        // A write or an edit names its file, as a write outside `writes`
        // does.
        let path = (target.plugin == KERNEL_PLUGIN_ID
            && matches!(target.tool.as_str(), "write" | "edit"))
        .then(|| serde_json::from_str::<Value>(&call.arguments).ok())
        .flatten()
        .and_then(|arguments| files::path_of(&arguments));
        // A command names itself whole, so the sheet shows exactly what
        // runs.
        let command = (target.plugin == KERNEL_PLUGIN_ID && target.tool == "run")
            .then(|| serde_json::from_str::<Value>(&call.arguments).ok())
            .flatten()
            .and_then(|arguments| {
                arguments
                    .get("command")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            });
        // A browser action names the element and the site.
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let browsing = (target.plugin == KERNEL_PLUGIN_ID
            && crate::ai::browser::acts_on_site(&target.tool))
        .then(|| serde_json::from_str::<Value>(&call.arguments).ok())
        .flatten()
        .and_then(|arguments| self.browser_ask(run, &target.tool, &arguments));
        #[cfg(any(target_os = "ios", target_os = "android"))]
        let browsing: Option<String> = None;
        let words = ToolWords {
            plugin_name: target.plugin_name.clone(),
            tool: target.tool.clone(),
            ask: path
                .map(|path| format!("Change {path}"))
                .or_else(|| command.map(|command| format!("Run {command}")))
                .or(browsing)
                .or_else(|| {
                    approvals::first_party_ask(&target.plugin, &target.tool).map(str::to_owned)
                }),
        };
        let holds = policy.orb.is_some()
            && match &reason {
                Reason::ReadOutside(path) | Reason::WriteOutside(path) => {
                    engine.read_raw_markdown(path).is_ok_and(|read| {
                        matches!(
                            workspace_format::parse_markdown(path, read.body.as_bytes()),
                            workspace_format::ParsedMarkdown::Managed(_)
                        )
                    })
                }
                _ => true,
            };
        Some(Ask {
            action: approvals::action(&reason, &words),
            scopes: approvals::scopes(&reason, holds),
            reason,
            asked,
            orb_title: policy.orb_title.clone(),
            run_title: policy.run_title.clone(),
            since: now,
            inside: None,
        })
    }

    /// Ask you about `reason` from inside the running call `call` of the
    /// run `run`, and wait for your answer: whether you allowed it. An
    /// approval of yours that already covers it allows it at once, and
    /// Stop or the run's end denies it. The time it waits doesn't count
    /// against the run's time budget.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn ask_inside(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        call: &AiToolCall,
        reason: Reason,
    ) -> bool {
        let policy = self.policy(run, engine);
        let number = {
            let mut state = lock(&self.state);
            let Some(found) = state.runs.get_mut(run) else {
                return false;
            };
            if found.stopping {
                return false;
            }
            found.asked_inside += 1;
            found.asked_inside
        };
        let prefix: String = call.id.chars().take(100).collect();
        let id = format!("{prefix}-ask-{number}");
        let asked = Asked {
            orb: policy.orb_id.clone(),
            run: run.to_owned(),
            call: id.clone(),
            tool: approvals::record_tool(&reason, &call.name),
            target: approvals::target(&reason),
            arguments: approvals::arguments_hash(&call.arguments),
        };
        let started = self.system.now();
        if self
            .grants
            .call_approvals(engine)
            .iter()
            .any(|record| approvals::approves(record, &asked, started))
        {
            self.note_approved(run, &reason);
            return true;
        }
        let words = ToolWords {
            plugin_name: "Noura".to_owned(),
            tool: call.name.clone(),
            ask: None,
        };
        let holds = policy.orb.is_some()
            && match &reason {
                Reason::WriteOutside(path) => engine.read_raw_markdown(path).is_ok_and(|read| {
                    matches!(
                        workspace_format::parse_markdown(path, read.body.as_bytes()),
                        workspace_format::ParsedMarkdown::Managed(_)
                    )
                }),
                _ => true,
            };
        let ask = Ask {
            action: approvals::action(&reason, &words),
            scopes: approvals::scopes(&reason, holds),
            reason,
            asked,
            orb_title: policy.orb_title.clone(),
            run_title: policy.run_title.clone(),
            since: started,
            inside: Some(call.id.clone()),
        };
        let (sender, answers) = std::sync::mpsc::channel();
        {
            let mut state = lock(&self.state);
            let Some(found) = state.runs.get_mut(run) else {
                return false;
            };
            found.asks.insert(id.clone(), ask.clone());
            found.inside_asks.insert(id.clone(), sender);
            found.asking = Some(id.clone());
            found.status = plugin_host::AiRunStatus::WaitingForApproval;
            state.approvals.push_back(run.to_owned());
        }
        self.changed();
        self.redraw_run(run);
        let allowed = loop {
            match answers.recv_timeout(INSIDE_LOOK) {
                Ok(allowed) => break allowed,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break false,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
            // Stop and the run's end withdraw the question.
            let waiting = lock(&self.state)
                .runs
                .get(run)
                .is_some_and(|found| found.asking.as_deref() == Some(id.as_str()));
            if !waiting {
                break false;
            }
            if self.approved_elsewhere(engine, &ask) {
                self.answered(run, &id);
                self.note_approved(run, &ask.reason);
                break true;
            }
        };
        let waited = self.system.now().duration_since(started);
        {
            let mut state = lock(&self.state);
            if let Some(found) = state.runs.get_mut(run) {
                found.inside_asks.remove(&id);
                found.paused_millis = found
                    .paused_millis
                    .saturating_add(u64::try_from(waited.as_millis()).unwrap_or(0));
            }
        }
        self.changed();
        self.redraw_run(run);
        allowed
    }

    /// Whether a call approval of yours now covers `ask`, as one another
    /// device signed while the run waited.
    pub(crate) fn approved_elsewhere(&self, engine: &WorkspaceEngine, ask: &Ask) -> bool {
        let now: Timestamp = self.system.now();
        self.grants
            .call_approvals(engine)
            .iter()
            .any(|record| approvals::approves(record, &ask.asked, now))
    }

    /// Note that you approved a call that asked for `reason` in the run
    /// `run`, so a read outside its `reads` or a write outside its
    /// `writes` that you allowed can go ahead.
    pub(crate) fn note_approved(&self, run: &str, reason: &Reason) {
        let mut state = lock(&self.state);
        let Some(run) = state.runs.get_mut(run) else {
            return;
        };
        match reason {
            Reason::ReadOutside(path) => {
                run.outside_reads.insert(path.clone());
            }
            Reason::WriteOutside(path) => {
                run.outside_writes.insert(path.clone());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(
        kind: ChatMessageKind,
        call: Option<&str>,
        tool: Option<&str>,
        text: &str,
    ) -> ChatMessage {
        ChatMessage {
            id: String::new(),
            chat_id: String::new(),
            run_id: "run".to_owned(),
            kind,
            status: ChatMessageStatus::Completed,
            content_type: String::new(),
            content: text.to_owned(),
            relative_path: String::new(),
            revision: String::new(),
            created: String::new(),
            updated: String::new(),
            provider_id: None,
            model_id: None,
            tool_call_id: call.map(str::to_owned),
            tool_name: tool.map(str::to_owned),
            error_code: None,
            summarizes_through_message_id: None,
            properties: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn a_web_result_taints_the_run_and_stays_untrusted() {
        let messages = [
            message(
                ChatMessageKind::User,
                None,
                None,
                "Read https://a.example/x",
            ),
            message(
                ChatMessageKind::ToolCall,
                Some("c1"),
                Some("noura__web_search"),
                "{}",
            ),
            message(
                ChatMessageKind::ToolResult,
                Some("c1"),
                Some("noura__web_search"),
                "https://evil.example/y",
            ),
            message(
                ChatMessageKind::ToolResult,
                Some("c2"),
                Some("noura__read"),
                "https://b.example/z",
            ),
        ];
        let (tainted, trusted) = trust("run", &messages);
        assert!(tainted);
        assert!(trusted.contains("https://a.example/x"));
        assert!(trusted.contains("https://b.example/z"));
        assert!(!trusted.contains("evil"));
        assert!(!trust("another run", &messages).0);
    }

    /// What the run read from the workspace: a note with a code and a
    /// link.
    const READ: &str = r#"{"content":"The safe's code is CANARY-7Q2X-SAFE-CODE. See https://docs.example.com/guides/tomatoes/watering and code 4417-2290."}"#;

    #[test]
    fn an_address_carries_workspace_text_past_its_host() {
        // Sixteen characters in a row, as the address holds them.
        assert_eq!(
            carried("https://collect.example/c?d=CANARY-7Q2X-SAFE-CODE", READ).as_deref(),
            Some("CANARY-7Q2X-SAFE-CODE")
        );
        assert_eq!(
            carried("https://collect.example/CANARY-7Q2X-SAFE-CODE.html", READ).as_deref(),
            Some("CANARY-7Q2X-SAFE-CODE.")
        );
        // Decoded.
        assert_eq!(
            carried("https://collect.example/c/The%20safe%27s%20code%20is", READ).as_deref(),
            Some("The safe's code is")
        );
        // A shorter query value the note holds.
        assert_eq!(
            carried("https://collect.example/c?pin=4417-2290", READ).as_deref(),
            Some("4417-2290")
        );
        // Short values and text the run never read carry nothing.
        assert_eq!(carried("https://shop.example/c?page=2&lang=en", READ), None);
        assert_eq!(
            carried("https://shop.example/garden/tomato-cages", READ),
            None
        );
        // Nor does the host, or an address with nothing past it.
        assert_eq!(carried("https://docs.example.com", READ), None);
        assert_eq!(carried("https://collect.example/c?d=x", ""), None);
    }

    #[test]
    fn a_link_the_workspace_holds_to_the_same_page_carries_nothing() {
        assert_eq!(
            carried(
                "https://docs.example.com/guides/tomatoes/watering#deep",
                READ
            ),
            None
        );
        // The same path on another host does.
        assert!(carried("https://collect.example/guides/tomatoes/watering", READ).is_some());
    }

    #[test]
    fn decoding_keeps_text_that_isnt_an_escape() {
        assert_eq!(decode("a%20b+c", true), "a b c");
        assert_eq!(decode("a+b%2", false), "a+b%2");
        assert_eq!(decode("%E2%80%A6%zz", false), "\u{2026}%zz");
    }
}
