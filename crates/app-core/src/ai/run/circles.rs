//! Notices a run that goes in circles: one that makes the same call, or
//! nearly, and gets the same result again and again.
//!
//! A run that only repeats itself learns nothing, and small models can do
//! so until the budget ends, long after they had the answer. The first
//! repeats get a line that says so. If they go on, the next request asks
//! for the answer and no call of it runs.
//!
//! What counts is the end of the run: one call with something new in it,
//! such as a change, another file or an output that moved, starts the
//! count again. A call that waits, as for a command that still runs, never
//! counts.

use std::collections::BTreeSet;

use local_core::{ChatMessage, ChatMessageKind, ChatMessageStatus};
use serde_json::Value;

/// How many calls back a repeat may be, so a run that alternates between a
/// few calls counts too.
const BACK: usize = 4;
/// The repeats in a row before the model hears of it.
const TOLD: usize = 2;
/// The repeats in a row before the model must answer.
const MOST: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Circles {
    None,
    /// It repeated itself a few times.
    Some,
    /// It keeps repeating itself, though it was told.
    TooMany,
}

impl Circles {
    /// What the model hears after everything else, in the request only.
    pub(crate) fn notice(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Some => Some(
                "<notice>\nYou made the same call several times and got the same result. Making it again won't tell you more. If you have what the person asked for, answer now. If not, try something else.\n</notice>",
            ),
            Self::TooMany => Some(
                "<notice>\nYou keep making the same call with the same result, so no more calls run. Answer the person now with what you found, and say what you couldn't find or do.\n</notice>",
            ),
        }
    }
}

/// How the run `run` goes, by the calls and results `messages` holds.
pub(crate) fn of(run: &str, messages: &[ChatMessage]) -> Circles {
    let mut calls: Vec<Call> = Vec::new();
    for message in messages {
        match message.kind {
            // What you sent meanwhile may ask for the same again.
            ChatMessageKind::User => calls.clear(),
            ChatMessageKind::ToolResult if message.run_id == run => {
                let asked = messages.iter().find(|asked| {
                    asked.kind == ChatMessageKind::ToolCall
                        && asked.run_id == run
                        && asked.tool_call_id == message.tool_call_id
                });
                if let (Some(asked), Some(tool)) = (asked, &message.tool_name) {
                    let worked = message.status == ChatMessageStatus::Completed;
                    calls.push(Call::new(tool, &asked.content, &message.content, worked));
                }
            }
            _ => {}
        }
    }
    let repeats = (0..calls.len())
        .rev()
        .take_while(|at| {
            let earlier = &calls[at.saturating_sub(BACK)..*at];
            earlier.iter().any(|earlier| calls[*at].repeats(earlier))
        })
        .count();
    match repeats {
        MOST.. => Circles::TooMany,
        TOLD.. => Circles::Some,
        _ => Circles::None,
    }
}

struct Call {
    tool: String,
    arguments: Value,
    words: BTreeSet<String>,
    result: Value,
    /// It waits for something, so the same result is expected.
    waits: bool,
    /// It only looked, and found something. Looking for one thing after
    /// another that isn't there is a search, not a circle.
    looked: bool,
}

impl Call {
    fn new(tool: &str, arguments: &str, result: &str, worked: bool) -> Self {
        let mut said = parsed(result);
        // Each command has a log of its own.
        if let Some(said) = said.as_object_mut() {
            said.remove("log");
        }
        let words: BTreeSet<String> = arguments
            .split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect();
        let nothing = |value: &Value| match value {
            Value::String(text) => text.trim().is_empty(),
            Value::Array(items) => items.is_empty(),
            _ => false,
        };
        let found = worked
            && !nothing(&said)
            && !said
                .as_object()
                .is_some_and(|said| said.values().any(nothing))
            && said.get("exit_code").is_none_or(|code| *code == 0);
        Self {
            tool: tool.to_owned(),
            waits: said["running"] == true || words.contains("sleep"),
            looked: LOOKS.contains(&tool) && found && said.get("changes").is_none(),
            arguments: parsed(arguments),
            words,
            result: said,
        }
    }

    fn repeats(&self, earlier: &Self) -> bool {
        self.tool == earlier.tool
            && !self.waits
            && self.result == earlier.result
            && (self.arguments == earlier.arguments
                || (self.looked && earlier.looked && self.close_to(earlier)))
    }

    /// Whether most words of the two calls' arguments are the same.
    fn close_to(&self, other: &Self) -> bool {
        let shared = self.words.intersection(&other.words).count();
        let all = self.words.union(&other.words).count();
        shared * 4 >= all * 3
    }
}

/// The tools whose calls may differ a little and still be the same look.
/// Others may do something new each time with nearly the same words.
const LOOKS: [&str; 6] = ["bash", "list", "read", "search", "web_fetch", "web_search"];

/// `text` as JSON, or its words with single spaces between them.
fn parsed(text: &str) -> Value {
    serde_json::from_str(text)
        .unwrap_or_else(|_| Value::String(text.split_whitespace().collect::<Vec<_>>().join(" ")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn message(kind: ChatMessageKind, call: usize, tool: &str, content: String) -> ChatMessage {
        ChatMessage {
            id: format!("{kind:?}-{call}"),
            chat_id: "chat".into(),
            run_id: "run".into(),
            kind,
            status: ChatMessageStatus::Completed,
            content_type: "text/markdown".into(),
            content,
            relative_path: String::new(),
            revision: String::new(),
            created: String::new(),
            updated: String::new(),
            provider_id: None,
            model_id: None,
            tool_call_id: Some(call.to_string()),
            tool_name: Some(tool.into()),
            error_code: None,
            summarizes_through_message_id: None,
            epoch: None,
            properties: Default::default(),
        }
    }

    fn after(calls: impl IntoIterator<Item = (&'static str, Value, Value)>) -> Circles {
        let messages: Vec<ChatMessage> = calls
            .into_iter()
            .enumerate()
            .flat_map(|(at, (tool, arguments, result))| {
                [
                    message(ChatMessageKind::ToolCall, at, tool, arguments.to_string()),
                    message(ChatMessageKind::ToolResult, at, tool, result.to_string()),
                ]
            })
            .collect();
        of("run", &messages)
    }

    fn bash(command: String, output: &str) -> (&'static str, Value, Value) {
        let result = json!({ "output": output, "exit_code": 0, "log": command.len() });
        ("bash", json!({ "command": command }), result)
    }

    #[test]
    fn the_same_look_again_and_again_ends_in_an_answer() {
        let look = |lines: usize| {
            let command = format!("sed -n '1,{lines}p' \"$NOURA_WORKSPACE/Notes/Kitchen.md\"");
            bash(command, "Work starts March 3.")
        };
        assert_eq!(after((0..2).map(look)), Circles::None);
        assert_eq!(after((0..3).map(look)), Circles::Some);
        assert_eq!(after((0..5).map(look)), Circles::Some);
        assert_eq!(after((0..6).map(look)), Circles::TooMany);
        // Two calls that take turns are no better.
        let turns = (0..8).map(|at| match at % 2 {
            0 => look(20),
            _ => ("list", json!({ "path": "Notes" }), json!(["Kitchen.md"])),
        });
        assert_eq!(after(turns), Circles::TooMany);
    }

    #[test]
    fn long_work_that_moves_goes_on() {
        // Each file is new, though each result is the same.
        let folders = (0..30).map(|at| bash(format!("mkdir -p Trip/Day/{at}"), ""));
        assert_eq!(after(folders), Circles::None);
        let edits = (0..30).map(|at| {
            let new = format!("- [x] Step {at}");
            let arguments =
                json!({ "path": "Plan.md", "old": format!("- [ ] Step {at}"), "new": new });
            ("edit", arguments, json!({ "edited": "Plan.md" }))
        });
        assert_eq!(after(edits), Circles::None);
        // One search after another that finds nothing.
        let looks = (0..30).map(|at| {
            let query = format!("invoices of the garden and kitchen in week {at}");
            (
                "search",
                json!({ "query": query, "limit": 20 }),
                json!({ "results": [] }),
            )
        });
        assert_eq!(after(looks), Circles::None);
        // The same command, with an output that moves.
        let builds = (0..30).map(|at| bash("cargo build".into(), &format!("{at} of 30")));
        assert_eq!(after(builds), Circles::None);
        // The same failing test, with a change before each.
        let fixes = (0..30).map(|at| match at % 2 {
            0 => bash("cargo test".into(), "1 failed"),
            _ => (
                "write",
                json!({ "path": "a.rs", "text": at }),
                json!({ "written": "a.rs" }),
            ),
        });
        assert_eq!(after(fixes), Circles::None);
    }

    #[test]
    fn waiting_never_counts() {
        let polls = (0..30).map(|_| {
            let result = json!({ "output": "", "session": "s", "running": true });
            ("bash_poll", json!({ "session": "s" }), result)
        });
        assert_eq!(after(polls), Circles::None);
        let sleeps = (0..30).map(|_| bash("sleep 30; ./status".into(), "queued"));
        assert_eq!(after(sleeps), Circles::None);
    }
}
