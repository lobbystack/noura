//! The tools of the plugins on in the workspace, as a run reaches them: on
//! demand, through the same two doors as the tools of MCP servers, so no
//! plugin tool's schema goes into a request.
//!
//! They stand beside the servers as one built-in source, [`SOURCE`], under
//! the names an Orb's `tools` gives them, such as `tasks__create`. A
//! command calls one with `noura-mcp call plugins tasks__create '{...}'`,
//! and a run without `bash` with `mcp_call`. Behind either door the call is
//! the plugin's own tool again: its gate, its approval, its words, its
//! label and its place in the run's undo go by its [`Target`], not by the
//! door.

use std::{borrow::Cow, collections::HashMap};

use local_core::WorkspaceEngine;
use plugin_host::{AiToolCall, KERNEL_PLUGIN_ID};
use serde_json::{Value, json};
use workspace_format::{
    orb::{self, Orb, ToolPattern, UntrustedEntry},
    run_log::STARTED,
};

use super::{
    Ai, Target, copy, lock,
    mcp::{self, McpToolSummary},
    orbs, tools,
};
use crate::PluginTool;

/// The source's ID beside the MCP servers' own, which none of them takes.
pub(crate) const SOURCE: &str = "plugins";

/// The program that reaches the sources from a command.
const PROGRAM: &str = "noura-mcp";

/// The name the model calls `tool` by.
pub(super) fn name_of(tool: &PluginTool) -> String {
    format!("{}__{}", tool.plugin_id, tool.name)
}

/// The tools among `offered` that `orb` lists, or all of them for a plain
/// chat. `*` stands for Noura's own tools, so an Orb gets a plugin's tool
/// only when its file names the tool or the plugin.
pub(super) fn listed(orb: Option<&Orb>, offered: Vec<PluginTool>) -> Vec<PluginTool> {
    match orb {
        Some(orb) => within(&orb.tools, offered),
        None => offered,
    }
}

fn within(patterns: &[ToolPattern], offered: Vec<PluginTool>) -> Vec<PluginTool> {
    offered
        .into_iter()
        .filter(|tool| {
            let name = name_of(tool);
            patterns.iter().any(|pattern| pattern.matches(&name))
        })
        .collect()
}

/// Each tool of `tools` with how much of `query` it holds.
pub(super) fn search(tools: &[PluginTool], query: &str) -> Vec<McpToolSummary> {
    tools
        .iter()
        .map(|tool| {
            let name = name_of(tool);
            let description = tool.description.trim();
            McpToolSummary {
                server: SOURCE.to_owned(),
                found: mcp::found_words(query, &[SOURCE, &name, description]),
                signature: mcp::signature_of(&name, &tool.input_schema),
                description: mcp::first_line(description, 160),
                name,
            }
        })
        .collect()
}

/// What `describe` says about the tool `name` among `tools`.
pub(super) fn describe(tools: &[PluginTool], name: &str) -> Result<Value, (u16, String)> {
    let tool = tools::find(name, tools).ok_or_else(|| unknown(name))?;
    Ok(mcp::limited(json!({
        "server": SOURCE,
        "name": name,
        "description": tool.description,
        "input_schema": serde_json::from_str::<Value>(&tool.input_schema).unwrap_or_default(),
    })))
}

/// The source as a list of the servers shows it.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(super) fn source_json() -> Value {
    json!({ "id": SOURCE, "name": "Plugins", "transport": "built-in" })
}

/// Why a call to `name`, which this run doesn't get, can't run.
pub(super) fn unknown(name: &str) -> (u16, String) {
    (
        403,
        format!("No plugin tool `{name}` is offered to this run."),
    )
}

/// The call to a plugin's tool that a call of `tool` with `arguments` makes
/// through one of the doors, by the plugin tool's name and arguments. A
/// command counts only when making that call is all it does.
pub(super) fn called(tool: &str, arguments: &str) -> Option<(String, String)> {
    let through = |name: &str, arguments: Value| {
        tools::split(name)?;
        arguments
            .is_object()
            .then(|| (name.to_owned(), arguments.to_string()))
    };
    match tool {
        mcp::CALL_TOOL => {
            let call: Value = serde_json::from_str(arguments).ok()?;
            (call.get("server")?.as_str()? == SOURCE).then_some(())?;
            let inner = call.get("arguments").cloned().unwrap_or_else(|| json!({}));
            through(call.get("tool")?.as_str()?, inner)
        }
        "bash" if arguments.contains(PROGRAM) => {
            let call: Value = serde_json::from_str(arguments).ok()?;
            let words = plain_words(call.get("command")?.as_str()?)?;
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            match words.as_slice() {
                [PROGRAM, "call", SOURCE, name, json] => {
                    through(name, serde_json::from_str(json).ok()?)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// [`called`], for a call that ended with `result`, if it did. A command
/// whose call failed, or that still runs, reads as the command it is.
pub(super) fn called_with(
    tool: &str,
    arguments: &str,
    result: Option<&str>,
) -> Option<(String, String)> {
    let call = called(tool, arguments)?;
    let failed = tool == "bash"
        && result.is_some_and(|result| {
            let result: Value = serde_json::from_str(result).unwrap_or_default();
            result["exit_code"] != 0
        });
    (!failed).then_some(call)
}

/// The call `target` runs: the plugin's own when `call` makes it through
/// `mcp_call`, or else `call` itself.
pub(super) fn inner<'a>(target: &Target, call: &'a AiToolCall) -> Cow<'a, AiToolCall> {
    if target.plugin == KERNEL_PLUGIN_ID {
        return Cow::Borrowed(call);
    }
    match called(&call.name, &call.arguments) {
        Some((name, arguments)) => Cow::Owned(AiToolCall {
            id: call.id.clone(),
            name,
            arguments,
        }),
        None => Cow::Borrowed(call),
    }
}

/// Whether the command line `command` only looks at the sources or calls a
/// plugin's tool, which has an approval of its own. Asking about the
/// command too would ask twice, or ask about a tool that only reads.
pub(super) fn asks_for_itself(command: &str) -> bool {
    let Some(words) = plain_words(command) else {
        return false;
    };
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    matches!(
        words.as_slice(),
        [PROGRAM, "servers"]
            | [PROGRAM, "search", ..]
            | [PROGRAM, "describe", _, _]
            | [PROGRAM, "call", SOURCE, _, _]
    )
}

/// Whether a call of `mcp_search` or `mcp_call` with `arguments`, which gave
/// `content`, holds no word of an MCP server: it asked for the plugins'
/// tools, or found only those.
pub(super) fn says_nothing_new(arguments: &str, content: &str) -> bool {
    let read = |text: &str| serde_json::from_str::<Value>(text).unwrap_or_default();
    if read(arguments)["server"] == SOURCE {
        return true;
    }
    read(content)["tools"]
        .as_array()
        .is_some_and(|tools| tools.iter().all(|tool| tool["server"] == SOURCE))
}

/// The words of `command` when the shell `bash` runs here takes it as one
/// program with these very words: nothing it would expand, redirect, join or
/// run besides.
fn plain_words(command: &str) -> Option<Vec<String>> {
    if cfg!(windows) {
        powershell_words(command)
    } else {
        sh_words(command)
    }
}

/// [`plain_words`] for PowerShell. A quoted word is quoted whole, and a
/// quote in it is written twice.
fn powershell_words(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut letters = command.trim().chars().peekable();
    while let Some(letter) = letters.next() {
        let mut word = String::new();
        match letter {
            ' ' | '\t' => continue,
            '\'' | '"' => loop {
                match letters.next()? {
                    end if end == letter => {
                        if letters.next_if_eq(&letter).is_none() {
                            break;
                        }
                        word.push(letter);
                    }
                    '$' | '`' if letter == '"' => return None,
                    // PowerShell takes these for quotes too.
                    '\u{2018}'..='\u{201b}' if letter == '\'' => return None,
                    '\u{201c}'..='\u{201e}' if letter == '"' => return None,
                    inside => word.push(inside),
                }
            },
            plain => {
                word.push(plain);
                while let Some(more) = letters.next_if(|next| !matches!(next, ' ' | '\t')) {
                    word.push(more);
                }
                let is_plain = |letter: char| letter.is_alphanumeric() || "_-./:".contains(letter);
                if !word.chars().all(is_plain) {
                    return None;
                }
            }
        }
        if letters
            .peek()
            .is_some_and(|next| !matches!(next, ' ' | '\t'))
        {
            return None;
        }
        words.push(word);
    }
    Some(words)
}

/// [`plain_words`] for `sh`.
fn sh_words(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut letters = command.trim().chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\'' | '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match letters.next()? {
                        end if end == letter => break,
                        '$' | '`' | '\\' | '!' if letter == '"' => return None,
                        inside => word.push(inside),
                    }
                }
            }
            // How a quote stands in text between single quotes: 'it'\''s'.
            '\\' => match letters.next()? {
                quote @ ('\'' | '"') => word.get_or_insert_default().push(quote),
                _ => return None,
            },
            ' ' | '\t' => words.extend(word.take()),
            plain if plain.is_alphanumeric() || "_-./:@%+,".contains(plain) => {
                word.get_or_insert_default().push(plain);
            }
            _ => return None,
        }
    }
    words.extend(word);
    Some(words)
}

impl Target {
    /// The plugin tool `tool`, of the plugin named `plugin_name`.
    pub(super) fn plugin(tool: &PluginTool, plugin_name: String) -> Self {
        Self {
            plugin: tool.plugin_id.clone(),
            plugin_name,
            tool: tool.name.clone(),
            read_only: tool.read_only,
            effect: tool.effect,
            idempotency: tool.idempotency,
            words: tool.words.clone(),
            network_hosts: tool.network_hosts.clone(),
            schema: tool.input_schema.clone(),
        }
    }
}

impl Ai {
    /// The plugin tools a run of the Orb `orb_id`, or of a plain chat, may
    /// use now: a plugin the chat just installed counts at once, and so
    /// does turning one off or taking it from the Orb.
    pub(super) fn plugin_tools(
        &self,
        engine: &WorkspaceEngine,
        orb_id: Option<&str>,
    ) -> Vec<PluginTool> {
        let offered = self
            .toolbox()
            .map(|toolbox| toolbox.tools())
            .unwrap_or_default();
        match orb_id {
            None => offered,
            Some(id) => match orbs::read(engine, id) {
                Ok(orb) => listed(Some(&orb), offered),
                Err(_) => Vec::new(),
            },
        }
    }

    /// Whether a run of `orb`, or of a plain chat, may use a plugin's tool.
    pub(super) fn any_plugin_tool(&self, orb: Option<&Orb>) -> bool {
        self.toolbox()
            .is_some_and(|toolbox| !listed(orb, toolbox.tools()).is_empty())
    }

    /// [`Self::plugin_tools`], among those that the Orb's file listed as
    /// `patterns` when the command that asks started, so nothing it gained
    /// since counts before your review.
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    pub(super) fn plugin_tools_since(
        &self,
        engine: &WorkspaceEngine,
        orb_id: Option<&str>,
        patterns: Option<&[ToolPattern]>,
    ) -> Vec<PluginTool> {
        let now = self.plugin_tools(engine, orb_id);
        match patterns {
            Some(patterns) => within(patterns, now),
            None => now,
        }
    }

    /// The Orb of the run `run`, or none for a plain chat's.
    pub(super) fn orb_of_run(&self, run: &str) -> Option<String> {
        lock(&self.state)
            .runs
            .get(run)
            .and_then(|run| run.orb.as_ref().map(|job| job.orb_id.clone()))
    }

    /// The name each plugin of `tools` shows, by its ID.
    pub(super) fn plugin_names(&self, tools: &[PluginTool]) -> HashMap<String, String> {
        let toolbox = self.toolbox();
        tools
            .iter()
            .map(|tool| {
                let name = toolbox
                    .as_ref()
                    .and_then(|toolbox| toolbox.plugin_name(&tool.plugin_id))
                    .unwrap_or_else(|| tool.plugin_id.clone());
                (tool.plugin_id.clone(), name)
            })
            .collect()
    }

    /// Run the plugin tool `name` with `arguments` for the command `call`
    /// of the run `run`, as if the model had called it: through its own
    /// gate, with its changes in the run's log under a key of their own,
    /// and with the run marked before the command gets the answer.
    /// `tools` gives what the run may use, before and after it asks you.
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    pub(super) fn call_plugin_inside(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        call: &str,
        tools: &dyn Fn() -> Vec<PluginTool>,
        (name, arguments): (&str, &Value),
    ) -> Result<Value, (u16, String)> {
        let denied = || (403, "This call was denied.".to_owned());
        let failed = || (502, "Noura couldn't run this tool.".to_owned());
        let offered = tools();
        let tool = tools::find(name, &offered).ok_or_else(|| unknown(name))?;
        let names = self.plugin_names(&offered);
        let target = Target::plugin(tool, names[&tool.plugin_id].clone());
        let inside = AiToolCall {
            id: self.next_inside(run, call).ok_or_else(denied)?,
            name: name.to_owned(),
            arguments: arguments.to_string(),
        };
        let mut policy = self.policy(run, engine);
        if let Some(mut ask) = self.gate_call(engine, &mut policy, run, &target, &inside) {
            ask.inside = Some(call.to_owned());
            ask.server_call = Some((inside.arguments.clone(), target.schema.clone()));
            if !self.wait_inside(engine, run, &inside.id, &ask, Some(&target)) {
                return Err(denied());
            }
            // You may have turned the plugin off while it asked.
            if tools::find(name, &tools()).is_none() {
                return Err(unknown(name));
            }
        }
        let step = self.step_of(engine, run);
        let key = orb::call_key(run, step, &inside.id);
        // Without its line in the record, its changes couldn't be undone.
        let changes = (!target.read_only).then_some(key.as_str());
        let log = |ended: &str| self.log_call(run, engine, &inside, ended, changes);
        if changes.is_some() {
            log(STARTED).map_err(|error| {
                tracing::warn!(code = %error.code, "a plugin's tool didn't run: no record");
                failed()
            })?;
        }
        let settled = {
            let hint = self.record_path(run);
            let scope = hint.map(|hint| engine.open_run_scope(run, &key, hint.as_deref()));
            let _scope = match scope {
                Some(Err(_)) if changes.is_some() => return Err(failed()),
                Some(scope) => scope.ok(),
                None => None,
            };
            if _scope.is_some() {
                self.hold_writes(engine, run, Some(&target), &inside.arguments);
            }
            let words = copy::PluginWords {
                plugin_name: &target.plugin_name,
                tool: &target.tool,
                words: target.words.as_ref(),
            };
            if let Some(doing) = copy::doing_in(name, &inside.arguments, Some(&words), self.lang())
            {
                self.set_step(run, doing);
            }
            self.gate(name, &inside.arguments);
            if !self.wait_for_lease_of(run) {
                tools::Settled::Interrupted
            } else {
                let keyed = matches!(target.idempotency, Some(plugin_host::ToolIdempotency::Key));
                self.run_call(run, &target, &inside, keyed.then_some(key.as_str()))
            }
        };
        let (answer, ended) = match settled {
            tools::Settled::Answered(answer) => (
                Ok(serde_json::from_str(&answer).unwrap_or(Value::String(answer))),
                "completed",
            ),
            tools::Settled::Failed { message, .. } => (Err((502, message)), "failed"),
            _ => (Err(unknown(name)), "interrupted"),
        };
        if let Err(error) = log(ended) {
            tracing::warn!(code = %error.code, "a run record missed a call's line");
        }
        // What it says, or why it failed, is the plugin's own text.
        self.take_untrusted(
            run,
            engine,
            UntrustedEntry {
                step,
                label: "plugin".to_owned(),
                source: target.plugin_name.clone(),
            },
        )
        .map_err(|error| {
            tracing::warn!(code = %error.code, "a run didn't get a plugin's text");
            failed()
        })?;
        answer.map(mcp::limited)
    }

    /// Wait until the run `run` may send something outside the workspace,
    /// and say whether it still works by then.
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    fn wait_for_lease_of(&self, run: &str) -> bool {
        loop {
            let works = lock(&self.state)
                .runs
                .get(run)
                .is_some_and(|run| !run.stopping);
            if !works || self.lease_fresh(run) {
                return works;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// The step the run `run` is at, as its record says.
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    pub(super) fn step_of(&self, engine: &WorkspaceEngine, run: &str) -> u32 {
        engine
            .read_object(run)
            .ok()
            .and_then(|object| orb::read_orb_run(&object).ok())
            .map_or(0, |record| record.step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bash(command: &str) -> Option<(String, String)> {
        called("bash", &json!({ "command": command }).to_string())
    }

    #[test]
    fn a_command_that_only_calls_a_plugin_tool_counts_as_that_call() {
        let call = Some((
            "books__add".to_owned(),
            r#"{"title":"Ender's Game"}"#.to_owned(),
        ));
        let commands = if cfg!(windows) {
            [
                r#"noura-mcp call plugins books__add '{"title":"Ender''s Game"}'"#,
                "  noura-mcp call plugins books__add \"{\"\"title\"\": \"\"Ender's Game\"\"}\"\n",
            ]
        } else {
            [
                r#"noura-mcp call plugins books__add '{"title":"Ender'\''s Game"}'"#,
                "  noura-mcp call plugins books__add '{\"title\": \"Ender'\"'\"'s Game\"}'\n",
            ]
        };
        for command in commands {
            assert_eq!(bash(command), call, "{command}");
            assert!(asks_for_itself(command), "{command}");
        }
        assert_eq!(
            called(
                "mcp_call",
                r#"{"server":"plugins","tool":"books__add","arguments":{"title":"Ender's Game"}}"#
            ),
            call
        );
        // Another source's tool of the same name is not the plugin's.
        assert_eq!(
            called("mcp_call", r#"{"server":"books","tool":"books__add"}"#),
            None
        );
    }

    #[test]
    fn a_command_that_does_anything_else_asks_as_a_command() {
        for command in [
            "noura-mcp call plugins books__add '{}' && rm -rf Notes",
            "noura-mcp call plugins books__add '{}'; ls",
            "noura-mcp call plugins books__add '{}' > Notes/Out.md",
            "noura-mcp call plugins books__add '{}' | sh",
            "noura-mcp call plugins books__add '{}'\nls",
            "noura-mcp call plugins books__add '{}' &",
            "noura-mcp call plugins books__add \"$(cat Notes/Secret.md)\"",
            "noura-mcp call plugins books__add \"`id`\"",
            "noura-mcp search $(id)",
            "PATH=. noura-mcp servers",
            "./noura-mcp servers",
            "noura-mcp search \\\nls",
            "noura-mcp search 'open",
            "noura-mcp call books books__add '{}'",
            "",
        ] {
            assert_eq!(bash(command), None, "{command}");
            assert!(!asks_for_itself(command), "{command}");
        }
    }

    #[test]
    fn each_shell_has_its_own_quotes() {
        let json = r#"{"a":"it's","b":"c:\\d é"}"#;
        let line = |quoted: &str| format!("noura-mcp call plugins books__add {quoted}");
        let words = Some(["noura-mcp", "call", "plugins", "books__add", json].map(str::to_owned));
        let sh = line(&format!("'{}'", json.replace('\'', r"'\''")));
        let powershell = line(&format!("'{}'", json.replace('\'', "''")));
        assert_eq!(sh_words(&sh), words.clone().map(Vec::from));
        assert_eq!(powershell_words(&powershell), words.map(Vec::from));
        for other in [
            line("'{}'; ls"),
            line("'{}'\nls"),
            line("'{}' | iex"),
            line("'{}'more"),
            line("\"$(ls)\""),
            line("\"`$x\""),
            line("@args"),
            line("(ls)"),
            line("{}"),
            // A curly quote ends the word, so what follows runs.
            line("'\u{2019}; ls; '"),
            line("\"\u{201d}; ls; \""),
            line("'{}"),
        ] {
            assert_eq!(powershell_words(&other), None, "{other}");
        }
    }

    #[test]
    fn a_command_whose_call_failed_reads_as_a_command() {
        let command = json!({ "command": "noura-mcp call plugins books__add '{}'" }).to_string();
        let ended = |result: &str| called_with("bash", &command, Some(result)).is_some();
        assert!(called_with("bash", &command, None).is_some());
        assert!(ended(r#"{"output":"{}","exit_code":0}"#));
        assert!(!ended(r#"{"output":"denied","exit_code":1}"#));
        assert!(!ended(r#"{"output":"","running":true,"session":"s1"}"#));
    }
}
