//! A chat as Noura shows it: the messages, and between them one line for
//! the thoughts and tool calls that came together, such as `Ran 2
//! commands · Read 3 files`. While a run works, the last line says what it
//! does now. Every client draws this list, so Chat, Orbs and a phone group
//! and word the steps alike.
//!
//! Each turn no run works on anymore ends in its answer, the last message
//! of the turn with text, which clients draw with Copy and its details.

pub(super) mod answer;

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use local_core::{ChatMessage, ChatMessageKind, ChatMessageStatus, ChatRead};
use plugin_host::{AiFlowAnswer, AiFlowItem, AiFlowStep, AiFlowSteps, AiStepState, ServiceError};
use serde_json::Value;
use workspace_format::orb::{self, StartedBy};

use super::{
    Ai,
    can_do::{self, CanDo},
    copy,
    drawn::Installed,
    files, lock, plugin_builds, plugin_tools, run,
    thinking::{self, Thinking, Thought},
};
use crate::i18n::Lang;

/// The tool whose call shows itself, as the chat's plan.
const PLAN: &str = "noura__plan";

/// The tool that runs a command, and the one that follows it. This module
/// also builds for phones, which run none.
const COMMAND: &str = "bash";
const COMMAND_POLL: &str = "bash_poll";

/// The en space between what a step did and what it did it to, as in
/// `Read` and `3 files`. Clients show what follows it in a stronger color.
const PART: char = '\u{2002}';

/// How long a thought takes before its line says so, in seconds.
const LONG_THOUGHT: u64 = 10;

/// The run that works in a chat now.
struct Live {
    id: String,
    /// The answer it writes, once Noura began it.
    message: Option<String>,
    /// The answer so far.
    text: String,
    /// The tool call that waits for you.
    asking: Vec<String>,
    /// A call that runs waits for you: a command wants a new host.
    asking_inside: bool,
}

/// A step, with what its group's line counts.
#[derive(Clone)]
struct Step {
    shown: AiFlowStep,
    /// The tool it called and the call's arguments, unless it's a thought.
    call: Option<(String, Arc<Value>)>,
}

/// A tool, and its plugin's name, its own name there and its words.
type Owned = (String, (String, String, Option<plugin_host::ToolWord>));

/// The steps of a chat's calls that ended, so a chat that draws again
/// parses and words each one only once.
#[derive(Default)]
pub(super) struct Ended {
    /// What they were worded with.
    lang: Option<Lang>,
    owned: Vec<Owned>,
    calls: HashMap<String, EndedCall>,
}

struct EndedCall {
    /// The revisions of the call and of its result.
    revisions: (String, Option<String>),
    /// None for a call that shows no step.
    step: Option<Step>,
}

impl Ended {
    /// Forget the steps unless they were worded for `lang` with the words
    /// of `owned`.
    fn worded_with(&mut self, lang: Lang, owned: &[Owned]) {
        if self.lang != Some(lang) || self.owned != owned {
            *self = Self {
                lang: Some(lang),
                owned: owned.to_vec(),
                calls: HashMap::new(),
            };
        }
    }

    /// The step of `call`, which ended with `result`, or else what `make`
    /// says it is.
    fn step(
        &mut self,
        call: &ChatMessage,
        result: Option<&ChatMessage>,
        make: impl FnOnce() -> Option<Step>,
    ) -> Option<Step> {
        let revisions = (
            call.revision.clone(),
            result.map(|result| result.revision.clone()),
        );
        if let Some(known) = self.calls.get(&call.id)
            && known.revisions == revisions
        {
            return known.step.clone();
        }
        let step = make();
        let known = EndedCall {
            revisions,
            step: step.clone(),
        };
        self.calls.insert(call.id.clone(), known);
        step
    }
}

impl Ai {
    /// The chat `id` as Noura shows it, worded for `locale`.
    pub(crate) fn chat_flow(
        &self,
        id: &str,
        locale: &str,
    ) -> Result<Vec<AiFlowItem>, ServiceError> {
        #[cfg(feature = "test-hooks")]
        {
            lock(&self.drawn).draws += 1;
        }
        let engine = self.engine()?;
        let read = match self.already_read(&engine, id) {
            Some(read) => read,
            None => match self.read_messages(id)? {
                Some(read) => read,
                None => return Ok(Vec::new()),
            },
        };
        let messages = &read.messages;
        let lang = Lang::from_tag(locale);
        let owned: Vec<Owned> = messages
            .iter()
            .filter(|message| message.kind == ChatMessageKind::ToolCall)
            .filter_map(|message| {
                let tool = message.tool_name.as_deref()?;
                let through = plugin_tools::called(tool, &message.content);
                Some(through.map_or_else(|| tool.to_owned(), |(name, _)| name))
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter_map(|tool| Some((tool.clone(), self.plugin_words(&tool)?)))
            .collect();
        let plugin = |tool: &str| {
            owned
                .iter()
                .find(|(known, _)| known == tool)
                .map(|(_, (plugin_name, tool, words))| copy::PluginWords {
                    plugin_name,
                    tool,
                    words: words.as_ref(),
                })
        };
        // Text that arrives waits for this lock, so only copy here.
        let (live, thinking) = {
            let state = lock(&self.state);
            let live = state
                .runs
                .values()
                .find(|run| run.chat == id && run.live())
                .map(|run| Live {
                    id: run.id.clone(),
                    message: run.message.clone(),
                    text: run.text.clone(),
                    asking: run.waiting_calls().cloned().collect(),
                    // A command that runs on can ask while a later call runs.
                    asking_inside: run.inside_asks.values().any(|inside| {
                        run.tool_calls
                            .iter()
                            .any(|call| inside.ask.inside.as_ref() == Some(&call.id))
                    }),
                });
            let ids = messages.iter().map(|message| message.id.as_str());
            (live, state.thinking.before(ids))
        };
        let live = live.or_else(|| self.live_elsewhere(&engine, id, messages));
        let mut ended = lock(&self.drawn).take_ended(id);
        ended.worded_with(lang, &owned);
        let unasked = unasked(&engine, &read);
        let mut items = flow(
            messages,
            &unasked,
            &thinking,
            live.as_ref(),
            &plugin,
            lang,
            &mut ended,
        );
        {
            let mut drawn = lock(&self.drawn);
            drawn.keep_ended(id, ended);
            drawn.keep_installs(installs(messages, &items, lang));
            drawn.keep_routine_milestones(routine_milestones(messages, &items));
        }
        for item in &mut items {
            if let AiFlowItem::Answer(answer) = item
                && let Some(message) = messages.iter().find(|known| known.id == answer.message)
            {
                answer.details = self.answer_details(&engine, message);
            }
        }
        // The latest answer says it, so the chat does once.
        let here = || {
            engine
                .chat_folder(id)
                .is_ok_and(|folder| engine.stays_here(&format!("{folder}/chat.md")))
        };
        let last = items.iter_mut().rev().find_map(|item| match item {
            AiFlowItem::Answer(answer) => Some(answer),
            _ => None,
        });
        if let Some(answer) = last
            && engine.may_restrict()
            && here()
        {
            if !answer.details.is_empty() {
                answer.details.push_str(" \u{b7} ");
            }
            answer.details.push_str(lang.pick(
                "Only on this computer",
                "Seulement sur cet ordinateur",
                "Solo en este equipo",
            ));
        }
        Ok(items)
    }

    /// The run that works in the chat `id` on another device, as far as
    /// the chat's `messages` say.
    fn live_elsewhere(
        &self,
        engine: &local_core::WorkspaceEngine,
        id: &str,
        messages: &[ChatMessage],
    ) -> Option<Live> {
        let run = self.works_elsewhere(engine, id)?;
        let answer = super::location::answer_under_way(messages, &run.id);
        Some(Live {
            message: answer.map(|answer| answer.id.clone()),
            text: answer.map_or_else(String::new, |answer| answer.content.clone()),
            id: run.id,
            asking: Vec::new(),
            asking_inside: false,
        })
    }
}

/// The steps in `items` that installed a plugin, by their IDs, each with
/// the plugin. The line over such a step is that step too, and has what the
/// plugin can do under it.
fn installs(
    messages: &[ChatMessage],
    items: &[AiFlowItem],
    lang: Lang,
) -> Vec<(String, Installed)> {
    let installed: HashMap<&str, Installed> = messages
        .iter()
        .filter(|message| {
            message.kind == ChatMessageKind::ToolResult
                && message.tool_name.as_deref() == Some(plugin_builds::INSTALL_PLUGIN)
        })
        .filter_map(|message| {
            let result: Value = serde_json::from_str(&message.content).ok()?;
            let named = |field: &str| Some(result[field].as_str()?.to_owned());
            let can_do: CanDo =
                serde_json::from_value(result[can_do::FIELD].clone()).unwrap_or_default();
            let installed = Installed {
                plugin: named("plugin")?,
                name: named("name")?,
                can_do: can_do.line(result["status"] == "updated", lang),
            };
            Some((message.id.as_str(), installed))
        })
        .collect();
    let mut steps = Vec::new();
    for item in items {
        let AiFlowItem::Steps(group) = item else {
            continue;
        };
        for step in &group.steps {
            if let Some(plugin) = step.result.as_deref().and_then(|id| installed.get(id)) {
                steps.push((group.id.clone(), plugin.clone()));
                let within = Installed {
                    can_do: None,
                    ..plugin.clone()
                };
                steps.push((step.id.clone(), within));
            }
        }
    }
    steps
}

/// Steps in `items` that created a routine via `suggest_routine`, mapped to
/// the routine's title so conversations render them as a quiet centered
/// milestone line.
fn routine_milestones(messages: &[ChatMessage], items: &[AiFlowItem]) -> Vec<(String, String)> {
    let created: HashMap<&str, String> = messages
        .iter()
        .filter(|message| {
            message.kind == ChatMessageKind::ToolResult
                && message.tool_name.as_deref() == Some(super::orbs::SUGGEST_ROUTINE)
        })
        .filter_map(|message| {
            let result: Value = serde_json::from_str(&message.content).ok()?;
            if result["status"].as_str() != Some("added") {
                return None;
            }
            let title = result["title"]
                .as_str()
                .or_else(|| result["routine"].as_str())?
                .trim();
            (!title.is_empty()).then(|| (message.id.as_str(), title.to_owned()))
        })
        .collect();
    let mut steps = Vec::new();
    for item in items {
        let AiFlowItem::Steps(group) = item else {
            continue;
        };
        if let [only] = group.steps.as_slice()
            && let Some(title) = only.result.as_deref().and_then(|id| created.get(id))
        {
            steps.push((group.id.clone(), title.clone()));
            steps.push((only.id.clone(), title.clone()));
        }
    }
    steps
}

/// The messages in an Orb's chat that started a run nobody typed, as when
/// a schedule's time came or you pressed Run now. The Orb was told them,
/// not you, so the chat leaves them out.
fn unasked(engine: &local_core::WorkspaceEngine, read: &ChatRead) -> HashSet<String> {
    let Some(orb) = (read.chat.orb_id.as_deref()).filter(|orb| *orb != orb::DEFAULT_ORB_ID) else {
        return HashSet::new();
    };
    // A run that answers what you typed has its first line as its title.
    let mut runs: HashSet<String> = super::orbs::runs(engine, Some(orb))
        .unwrap_or_default()
        .into_iter()
        .filter(|run| run.started_by != StartedBy::You || run.title.is_none())
        .map(|run| run.id)
        .collect();
    // What you added while the run worked is yours.
    read.messages
        .iter()
        .filter(|message| {
            message.kind == ChatMessageKind::User
                && !message.pending()
                && message.given().is_none()
                && runs.remove(&message.run_id)
        })
        .map(|message| message.id.clone())
        .collect()
}

/// The chat's items, without the messages in `unasked`.
fn flow<'a>(
    messages: &[ChatMessage],
    unasked: &HashSet<String>,
    thinking: &Thinking,
    live: Option<&Live>,
    plugin: &dyn Fn(&str) -> Option<copy::PluginWords<'a>>,
    lang: Lang,
    ended: &mut Ended,
) -> Vec<AiFlowItem> {
    let results = results(messages);
    let answered: HashSet<usize> = results.iter().flatten().copied().collect();
    let mut items = Vec::new();
    let mut settled: Vec<Step> = Vec::new();
    let mut under_way: Vec<Step> = Vec::new();
    let mut writing = false;
    // The thought before the answer the run writes shows in a group that
    // ended.
    let mut thought_ended = false;
    // The item of the last message with text in the turn so far.
    let mut answer: Option<usize> = None;
    for (index, message) in messages.iter().enumerate() {
        let tool = message.tool_name.as_deref().unwrap_or_default();
        match message.kind {
            ChatMessageKind::User | ChatMessageKind::ContextSummary => {
                close(&mut settled, &mut items, plugin, lang);
                if !goes_on(messages, index) {
                    ends(&mut items, answer.take());
                }
                if !unasked.contains(&message.id) {
                    items.push(AiFlowItem::Message(message.id.clone()));
                }
            }
            ChatMessageKind::Assistant => {
                let answering = live.filter(|live| {
                    live.message.as_deref() == Some(message.id.as_str())
                        && message.status == ChatMessageStatus::InProgress
                });
                let text = answering.map_or(message.content.as_str(), |live| live.text.as_str());
                if let Some(thought) = thinking.get(&message.id) {
                    let thinks = thought.live() && answering.is_some();
                    let step = thought_step(&message.id, thought, thinks, lang);
                    if thinks {
                        under_way.push(step);
                    } else {
                        settled.push(step);
                        thought_ended |=
                            live.is_some_and(|live| live.message.as_deref() == Some(&message.id));
                    }
                }
                let empty = text.trim().is_empty();
                writing = answering.is_some() && !empty;
                if empty && (answering.is_some() || message.status == ChatMessageStatus::Completed)
                {
                    continue;
                }
                close(&mut settled, &mut items, plugin, lang);
                if !empty && answering.is_none() {
                    answer = Some(items.len());
                }
                items.push(AiFlowItem::Message(message.id.clone()));
            }
            ChatMessageKind::ToolResult if answered.contains(&index) => {}
            ChatMessageKind::ToolCall | ChatMessageKind::ToolResult => {
                if tool == PLAN {
                    continue;
                }
                if tool == files::ASK {
                    close(&mut settled, &mut items, plugin, lang);
                    items.push(AiFlowItem::Message(message.id.clone()));
                    continue;
                }
                let result = results[index].map(|result| &messages[result]);
                let make = || {
                    if tool == run::driver::INSTRUCTIONS_TOOL {
                        return instructions(message, result?, lang);
                    }
                    let state = call_state(message, result, live);
                    let through = plugin_tools::called_with(
                        tool,
                        &message.content,
                        result.map(|result| result.content.as_str()),
                    );
                    let words = plugin(through.as_ref().map_or(tool, |(name, _)| name));
                    let through = through.as_ref();
                    Some(call_step(
                        (message, through),
                        result,
                        state,
                        words.as_ref(),
                        lang,
                    ))
                };
                // Nothing the run does changes a call that ended.
                let step = if result.is_some() || message.status != ChatMessageStatus::InProgress {
                    ended.step(message, result, make)
                } else {
                    make()
                };
                let Some(step) = step else {
                    continue;
                };
                let ends = !matches!(
                    step.shown.state,
                    AiStepState::Running | AiStepState::Waiting
                );
                // The command's own step says it all once a poll ends.
                if tool == COMMAND_POLL && ends {
                    continue;
                }
                // A plugin that went in, or a routine that was created, has a
                // line of its own so no group hides it.
                let routine_added = tool == super::orbs::SUGGEST_ROUTINE
                    && step.shown.state == AiStepState::Done
                    && result.is_some_and(|result| {
                        serde_json::from_str::<Value>(&result.content)
                            .ok()
                            .is_some_and(|v| v["status"].as_str() == Some("added"))
                    });
                if (tool == plugin_builds::INSTALL_PLUGIN && step.shown.state == AiStepState::Done)
                    || routine_added
                {
                    close(&mut settled, &mut items, plugin, lang);
                    settled.push(step);
                    close(&mut settled, &mut items, plugin, lang);
                } else if ends {
                    settled.push(step);
                } else {
                    under_way.push(step);
                }
            }
        }
    }
    close(&mut settled, &mut items, plugin, lang);
    match live {
        Some(live) => {
            let awaited = live
                .message
                .as_deref()
                .filter(|_| !writing && !thought_ended);
            let line = now(live, under_way, (writing, awaited), lang);
            items.push(AiFlowItem::Steps(line));
        }
        None => ends(&mut items, answer),
    }
    items
}

/// Whether the turn before your message at `index` goes on after it: you
/// sent it while a run worked, and it waits or that run took it.
fn goes_on(messages: &[ChatMessage], index: usize) -> bool {
    let mine = &messages[index];
    mine.pending()
        || (mine.given().is_some()
            && messages[..index]
                .iter()
                .rfind(|message| message.kind == ChatMessageKind::Assistant)
                .is_some_and(|before| before.run_id == mine.run_id))
}

/// The message at `answer` among `items`, if any, ends its turn: it holds
/// the answer, whose details come later.
fn ends(items: &mut [AiFlowItem], answer: Option<usize>) {
    let Some(item) = answer.and_then(|answer| items.get_mut(answer)) else {
        return;
    };
    if let AiFlowItem::Message(id) = item {
        *item = AiFlowItem::Answer(AiFlowAnswer {
            message: std::mem::take(id),
            details: String::new(),
        });
    }
}

/// The result of each tool call in `messages`, by index: the one with its
/// call ID in its run, or else the next one its tool gave.
fn results(messages: &[ChatMessage]) -> Vec<Option<usize>> {
    let mut results = vec![None; messages.len()];
    for (index, message) in messages.iter().enumerate() {
        if message.kind != ChatMessageKind::ToolResult {
            continue;
        }
        let open = |call: &usize| {
            messages[*call].kind == ChatMessageKind::ToolCall && results[*call].is_none()
        };
        let named = message.tool_call_id.is_some().then(|| {
            (0..index).rev().filter(open).find(|call| {
                messages[*call].run_id == message.run_id
                    && messages[*call].tool_call_id == message.tool_call_id
            })
        });
        let call = named.flatten().or_else(|| {
            (0..index)
                .rev()
                .filter(open)
                .find(|call| messages[*call].tool_name == message.tool_name)
        });
        if let Some(call) = call {
            results[call] = Some(index);
        }
    }
    results
}

/// Whether the result of a call says you denied it, and whether it says
/// the call failed.
fn refused(result: Option<&ChatMessage>) -> (bool, bool) {
    let value: Value = result
        .and_then(|result| serde_json::from_str(&result.content).ok())
        .unwrap_or_default();
    (value["denied"] == true, value.get("error").is_some())
}

/// Whether `result` is a command's that ended with an error of its own.
fn exited_with_error(result: Option<&ChatMessage>) -> bool {
    result
        .filter(|result| matches!(result.tool_name.as_deref(), Some(COMMAND | COMMAND_POLL)))
        .and_then(|result| serde_json::from_str::<Value>(&result.content).ok())
        .and_then(|value| value["exit_code"].as_i64())
        .is_some_and(|code| code != 0)
}

fn call_state(
    message: &ChatMessage,
    result: Option<&ChatMessage>,
    live: Option<&Live>,
) -> AiStepState {
    let (denied, failed) = refused(result);
    match message.status {
        _ if denied => AiStepState::Denied,
        ChatMessageStatus::Failed => AiStepState::Failed,
        ChatMessageStatus::Cancelled | ChatMessageStatus::Interrupted => AiStepState::Stopped,
        _ if failed || exited_with_error(result) => AiStepState::Failed,
        ChatMessageStatus::InProgress if result.is_none() => match live {
            None => AiStepState::Stopped,
            Some(live)
                if live.asking_inside
                    || (message.tool_call_id.as_ref())
                        .is_some_and(|call| live.asking.contains(call)) =>
            {
                AiStepState::Waiting
            }
            Some(_) => AiStepState::Running,
        },
        _ => AiStepState::Done,
    }
}

fn call_step(
    (message, through): (&ChatMessage, Option<&(String, String)>),
    result: Option<&ChatMessage>,
    state: AiStepState,
    plugin: Option<&copy::PluginWords>,
    lang: Lang,
) -> Step {
    let unnamed = lang.pick("a tool", "un outil", "una herramienta");
    let tool = message.tool_name.as_deref().unwrap_or(unnamed);
    // A result whose call the chat doesn't hold has no arguments.
    let arguments = match message.kind {
        ChatMessageKind::ToolResult => "{}",
        _ => message.content.as_str(),
    };
    // A call to a plugin's tool reads as that, whichever way it went.
    let (tool, arguments) = through.map_or((tool, arguments), |(tool, arguments)| {
        (tool.as_str(), arguments.as_str())
    });
    let done = || {
        copy::done_in(
            tool,
            arguments,
            result.map(|result| result.content.as_str()),
            plugin,
            lang,
        )
    };
    // Following a command reads as running it.
    let command = matches!(tool, COMMAND | COMMAND_POLL);
    let mcp_bash = tool == COMMAND
        && serde_json::from_str::<Value>(arguments)
            .ok()
            .and_then(|v| v["command"].as_str().and_then(copy::mcp_command))
            .is_some();
    let words = match state {
        AiStepState::Waiting | AiStepState::Denied if command => Some(
            lang.pick(
                "Run a command",
                "Exécuter une commande",
                "Ejecutar un comando",
            )
            .to_owned(),
        ),
        AiStepState::Waiting | AiStepState::Denied => {
            Some(copy::ask_in(tool, arguments, plugin, lang))
        }
        // It ran to its end, whatever it answered.
        AiStepState::Failed if exited_with_error(result) => done(),
        AiStepState::Running if command && !mcp_bash => copy::doing_in(COMMAND, "{}", plugin, lang),
        // What a call didn't finish never reads as done.
        AiStepState::Running | AiStepState::Failed | AiStepState::Stopped => {
            copy::doing_in(tool, arguments, plugin, lang)
        }
        AiStepState::Done => done(),
    };
    let words = words
        .filter(|words| !words.trim().is_empty())
        .unwrap_or_else(|| tool.to_owned());
    // The line shows a command as it is, without the marks around it.
    let words = match words.split_once('`') {
        Some((verb, command)) if tool == COMMAND => {
            format!("{verb}{}", command.strip_suffix('`').unwrap_or(command))
        }
        _ => words,
    };
    Step {
        shown: AiFlowStep {
            id: message.id.clone(),
            words: match state {
                AiStepState::Running => words,
                _ => parted(&words, lang),
            },
            state,
            thought: None,
            result: result.map(|result| result.id.clone()),
        },
        call: Some((
            tool.to_owned(),
            Arc::new(serde_json::from_str(arguments).unwrap_or_default()),
        )),
    }
}

const READ: [&str; 3] = ["Read", "Lu :", "Leído:"];

/// `verb`, in English, French and Spanish, and what it was done to.
fn did(verb: [&'static str; 3], what: &str, lang: Lang) -> String {
    let [en, fr, es] = verb;
    format!("{}{PART}{what}", lang.pick(en, fr, es))
}

/// `words` with [`PART`] after what was done: the first word in English,
/// and the words before a colon in French and Spanish.
fn parted(words: &str, lang: Lang) -> String {
    let at = match lang {
        Lang::En => words.find(' '),
        Lang::Fr | Lang::Es => words.find(": ").map(|colon| colon + 1),
    };
    match at {
        Some(at) => format!("{}{PART}{}", &words[..at], &words[at + 1..]),
        None => words.to_owned(),
    }
}

/// The `AGENTS.md` files a run loaded, as one step, or none when it
/// loaded none.
fn instructions(message: &ChatMessage, result: &ChatMessage, lang: Lang) -> Option<Step> {
    let record: Value = serde_json::from_str(&result.content).ok()?;
    let names: Vec<&str> = record["loaded"]
        .as_array()?
        .iter()
        .filter_map(|file| file["path"].as_str())
        .map(|path| {
            if path == super::agents_md::GLOBAL {
                lang.pick("Global AGENTS.md", "AGENTS.md global", "AGENTS.md global")
            } else {
                path
            }
        })
        .collect();
    if names.is_empty() {
        return None;
    }
    let names = names.join(", ");
    Some(Step {
        shown: AiFlowStep {
            id: message.id.clone(),
            words: did(READ, &names, lang),
            state: AiStepState::Done,
            thought: None,
            result: Some(result.id.clone()),
        },
        call: Some((
            super::notes::READ.to_owned(),
            Arc::new(serde_json::json!({ "path": names })),
        )),
    })
}

fn thought_step(message: &str, thought: &Thought, live: bool, lang: Lang) -> Step {
    let took = thought
        .took
        .map(|took| took.as_secs())
        .filter(|seconds| *seconds >= LONG_THOUGHT)
        .map(copy::duration);
    let verb = match (live, took) {
        (true, _) => thinking_now(lang).to_owned(),
        (false, None) => lang.pick("Thought", "Réflexion", "Reflexión").to_owned(),
        (false, Some(took)) => match lang {
            Lang::En => format!("Thought for {took}"),
            Lang::Fr => format!("Réflexion de {took}"),
            Lang::Es => format!("Reflexión de {took}"),
        },
    };
    Step {
        shown: AiFlowStep {
            id: thought_id(message),
            words: match thinking::heading(&thought.text, live) {
                Some(heading) => format!("{verb} · {heading}"),
                None => verb,
            },
            state: if live {
                AiStepState::Running
            } else {
                AiStepState::Done
            },
            thought: Some(thought.text.clone()),
            result: None,
        },
        call: None,
    }
}

fn thought_id(message: &str) -> String {
    format!("thought-{message}")
}

fn thinking_now(lang: Lang) -> &'static str {
    lang.pick("Thinking", "Réflexion", "Pensando")
}

/// The line that says what the run `live` does now. A call that waits for
/// you comes before one that runs. `writing` says the answer has text, and
/// `awaited` is the message whose thought the line waits for, if any.
fn now(
    live: &Live,
    steps: Vec<Step>,
    (writing, awaited): (bool, Option<&str>),
    lang: Lang,
) -> AiFlowSteps {
    let shown = steps
        .iter()
        .find(|step| step.shown.state == AiStepState::Waiting)
        .or(steps.first())
        .map(|step| (step.shown.words.clone(), step.shown.state));
    let (words, state) = shown.unwrap_or_else(|| {
        let words = if writing {
            lang.pick("Working", "En cours", "Trabajando")
        } else {
            thinking_now(lang)
        };
        (words.to_owned(), AiStepState::Running)
    });
    // The line keeps its ID when the thought it waits for arrives.
    let id = match (steps.first(), awaited) {
        (Some(step), _) => step.shown.id.clone(),
        (None, Some(message)) => thought_id(message),
        (None, None) => live.id.clone(),
    };
    AiFlowSteps {
        id: format!("steps-{id}"),
        words,
        state,
        steps: steps.into_iter().map(|step| step.shown).collect(),
    }
}

/// End the group of `steps`, as one item under one line.
fn close<'a>(
    steps: &mut Vec<Step>,
    items: &mut Vec<AiFlowItem>,
    plugin: &dyn Fn(&str) -> Option<copy::PluginWords<'a>>,
    lang: Lang,
) {
    let Some(first) = steps.first() else {
        return;
    };
    let id = format!("steps-{}", first.shown.id);
    let mut calls = steps.iter().filter(|step| step.call.is_some());
    let (words, state) = match (calls.next(), calls.next()) {
        // One call says more in its own words than as a count.
        (Some(only), None) => {
            let words = match &only.call {
                Some((tool, arguments))
                    if tool == COMMAND
                        && only.shown.state == AiStepState::Done
                        && arguments["command"]
                            .as_str()
                            .and_then(copy::mcp_command)
                            .is_none() =>
                {
                    copy::done_in(tool, "{}", None, None, lang).map(|words| parted(&words, lang))
                }
                _ => None,
            };
            (
                words.unwrap_or_else(|| only.shown.words.clone()),
                only.shown.state,
            )
        }
        (Some(_), Some(_)) => (summary(steps, plugin, lang), AiStepState::Done),
        // Thoughts alone read as the last one that has a heading.
        (None, _) => {
            let last = steps
                .iter()
                .rev()
                .find(|step| step.shown.words.contains(" · "))
                .unwrap_or(first);
            (last.shown.words.clone(), AiStepState::Done)
        }
    };
    items.push(AiFlowItem::Steps(AiFlowSteps {
        id,
        words,
        state,
        steps: steps.drain(..).map(|step| step.shown).collect(),
    }));
}

const FILE: [&str; 3] = ["1 file", "1 fichier", "1 archivo"];
const FILES: [&str; 3] = ["{n} files", "{n} fichiers", "{n} archivos"];

/// How many things a group's line names before it counts the rest, so it
/// reads at a glance.
const MOST_NAMED: usize = 3;

/// How long a name in a group's line runs, in characters.
const NAME_CHARS: usize = 28;

/// What the finished calls of one kind did.
#[derive(Default)]
struct Tally<'a> {
    calls: usize,
    /// The files or pages they worked on, each once.
    on: BTreeSet<&'a str>,
    /// The calls that didn't say what they worked on.
    unnamed: usize,
}

impl<'a> Tally<'a> {
    fn add(&mut self, on: Option<&'a str>) {
        self.calls += 1;
        match on.map(str::trim).filter(|on| !on.is_empty()) {
            Some(on) => _ = self.on.insert(on),
            None => self.unnamed += 1,
        }
    }

    /// How many files or pages they worked on.
    fn number(&self) -> usize {
        self.on.len() + self.unnamed
    }

    /// The one file they worked on by its name, or how many.
    fn files(&self, lang: Lang) -> String {
        match self.on.first() {
            Some(path) if self.number() == 1 => named(path.rsplit('/').next().unwrap_or(path)),
            _ => count(self.number(), FILE, FILES, lang),
        }
    }
}

/// The files a call to `read` names: one, or each `AGENTS.md` the run
/// loaded, which share one step.
fn files_read(path: Option<&str>) -> Vec<Option<&str>> {
    match path {
        Some(paths) if paths.split(", ").all(|path| path.contains("AGENTS.md")) => {
            paths.split(", ").map(Some).collect()
        }
        path => vec![path],
    }
}

/// What several calls did, on one line, such as `Edited Beds.md · Ran 2
/// commands · 1 failed`.
///
/// What changed your files comes first, because that's what you may want to
/// check: files written, then edited, then changes proposed. A file both
/// written and edited counts as written. Commands and plugins, which can act
/// outside your files, come next, and what only looked things up last. A
/// lone changed file goes by its name, and all else is a count, so long
/// arguments never fill the line. After [`MOST_NAMED`] things the line only
/// says how many more calls there were. It ends with the calls that failed,
/// that you denied and that stopped, which count nowhere else.
fn summary<'a>(
    steps: &[Step],
    plugin: &dyn Fn(&str) -> Option<copy::PluginWords<'a>>,
    lang: Lang,
) -> String {
    let [mut wrote, mut edited, mut read, mut opened] = [(); 4].map(|()| Tally::default());
    let [mut proposed, mut ran, mut web, mut searched, mut listed] = [0; 5];
    let [mut failed, mut denied, mut stopped] = [0; 3];
    // The plugins and other tools it used, in the order they came.
    let mut used: Vec<(String, usize)> = Vec::new();
    let mut known: HashMap<&str, usize> = HashMap::new();
    for step in steps {
        let Some((tool, arguments)) = &step.call else {
            continue;
        };
        match step.shown.state {
            AiStepState::Done => {}
            AiStepState::Failed => {
                failed += 1;
                continue;
            }
            AiStepState::Denied => {
                denied += 1;
                continue;
            }
            _ => {
                stopped += 1;
                continue;
            }
        }
        let path = arguments["path"].as_str();
        match tool.as_str() {
            "write" => wrote.add(path),
            "edit" => edited.add(path),
            "propose_change" => proposed += 1,
            COMMAND | COMMAND_POLL => {
                if let Some(cmd) = arguments["command"].as_str().and_then(copy::mcp_command) {
                    match cmd {
                        copy::McpCommand::Call { server, .. }
                        | copy::McpCommand::Describe { server, .. } => {
                            let name = named(&copy::server_display(&server));
                            if let Some((_, calls)) = used.iter_mut().find(|(n, _)| *n == name) {
                                *calls += 1;
                            } else {
                                used.push((name, 1));
                            }
                        }
                        copy::McpCommand::Servers | copy::McpCommand::Search => {
                            searched += 1;
                        }
                    }
                } else {
                    ran += 1;
                }
            }
            "web_search" => web += 1,
            "web_fetch" => opened.add(arguments["url"].as_str()),
            super::notes::READ => {
                read.calls += 1;
                for path in files_read(path) {
                    read.add(path);
                    read.calls -= 1;
                }
            }
            "search" => searched += 1,
            "list" => listed += 1,
            tool => {
                let at = *known.entry(tool).or_insert_with(|| {
                    let name = source(tool, plugin);
                    let at = used.iter().position(|(used, _)| *used == name);
                    at.unwrap_or_else(|| {
                        used.push((name, 0));
                        used.len() - 1
                    })
                });
                used[at].1 += 1;
            }
        }
    }
    // An edit of a file it wrote is part of that.
    edited.on.retain(|path| !wrote.on.contains(path));

    let verb = |number: usize, one, many| if number == 1 { one } else { many };
    let mut did_all: Vec<(usize, String)> = Vec::new();
    if wrote.calls > 0 {
        let words = verb(
            wrote.number(),
            ["Wrote", "Écrit :", "Escrito:"],
            ["Wrote", "Écrits :", "Escritos:"],
        );
        did_all.push((wrote.calls, did(words, &wrote.files(lang), lang)));
    }
    if edited.number() > 0 {
        let words = verb(
            edited.number(),
            ["Edited", "Modifié :", "Editado:"],
            ["Edited", "Modifiés :", "Editados:"],
        );
        did_all.push((edited.calls, did(words, &edited.files(lang), lang)));
    }
    let mut counted = |number: usize, words: [[&'static str; 3]; 2], [one, many]: [_; 2]| {
        if number > 0 {
            let [verb_one, verb_many] = words;
            let words = verb(number, verb_one, verb_many);
            did_all.push((number, did(words, &count(number, one, many, lang), lang)));
        }
    };
    counted(
        proposed,
        [
            ["Proposed", "Proposée :", "Propuesto:"],
            ["Proposed", "Proposées :", "Propuestos:"],
        ],
        [
            ["1 change", "1 modification", "1 cambio"],
            ["{n} changes", "{n} modifications", "{n} cambios"],
        ],
    );
    counted(
        ran,
        [
            ["Ran", "Exécutée :", "Ejecutado:"],
            ["Ran", "Exécutées :", "Ejecutados:"],
        ],
        [
            ["1 command", "1 commande", "1 comando"],
            ["{n} commands", "{n} commandes", "{n} comandos"],
        ],
    );
    let times = |words: String, number: usize| match number {
        1 => words,
        _ => {
            let space = if words.contains(PART) { ' ' } else { PART };
            let times = lang.pick("times", "fois", "veces");
            format!("{words}{space}{number} {times}")
        }
    };
    for (name, calls) in used {
        let words = did(["Used", "Utilisé :", "Usado:"], &name, lang);
        did_all.push((calls, times(words, calls)));
    }
    // A search says nothing more than its own step does without its words.
    let looked = |tool: &str| {
        let words = copy::done_in(tool, "{}", None, None, lang).unwrap_or_default();
        parted(&words, lang)
    };
    if web > 0 {
        did_all.push((web, times(looked("web_search"), web)));
    }
    if opened.calls > 0 {
        let words = verb(
            opened.number(),
            ["Opened", "Consultée :", "Abierta:"],
            ["Opened", "Consultées :", "Abiertas:"],
        );
        let pages = count(
            opened.number(),
            ["1 page", "1 page", "1 página"],
            ["{n} pages", "{n} pages", "{n} páginas"],
            lang,
        );
        did_all.push((opened.calls, did(words, &pages, lang)));
    }
    if read.number() > 0 {
        let words = verb(read.number(), READ, ["Read", "Lus :", "Leídos:"]);
        let files = count(read.number(), FILE, FILES, lang);
        did_all.push((read.calls, did(words, &files, lang)));
    }
    for (tool, calls) in [("search", searched), ("list", listed)] {
        if calls > 0 {
            did_all.push((calls, times(looked(tool), calls)));
        }
    }

    let more = did_all
        .iter()
        .skip(MOST_NAMED)
        .map(|(calls, _)| calls)
        .sum();
    let mut parts: Vec<String> = did_all
        .into_iter()
        .take(MOST_NAMED)
        .map(|(_, words)| words)
        .collect();
    for (number, one, many) in [
        (
            more,
            ["1 more", "1 de plus", "1 más"],
            ["{n} more", "{n} de plus", "{n} más"],
        ),
        (
            failed,
            ["1 failed", "1 échec", "1 error"],
            ["{n} failed", "{n} échecs", "{n} errores"],
        ),
        (
            denied,
            ["1 denied", "1 refusé", "1 denegado"],
            ["{n} denied", "{n} refusés", "{n} denegados"],
        ),
        (
            stopped,
            ["1 stopped", "1 arrêté", "1 detenido"],
            ["{n} stopped", "{n} arrêtés", "{n} detenidos"],
        ),
    ] {
        if number > 0 {
            parts.push(count(number, one, many, lang));
        }
    }
    parts.join(" · ")
}

/// What people know the tool `tool` by: its plugin or server, or else its
/// own name.
fn source<'a>(tool: &str, plugin: &dyn Fn(&str) -> Option<copy::PluginWords<'a>>) -> String {
    let name = match (plugin(tool), tool.split_once("__")) {
        (Some(words), _) => words.plugin_name.to_owned(),
        (None, Some((server, _))) if !server.is_empty() => crate::i18n::capitalize(server),
        _ => tool.to_owned(),
    };
    named(&name)
}

/// `name` as a group's line shows it: short, and with no separator that
/// would read as one between two things.
fn named(name: &str) -> String {
    copy::short_title(&name.replace([PART, '·'], " "), NAME_CHARS)
}

/// `one` for one, or `many` with its `{n}` as the number.
fn count(number: usize, one: [&'static str; 3], many: [&'static str; 3], lang: Lang) -> String {
    let [en, fr, es] = if number == 1 { one } else { many };
    lang.pick(en, fr, es).replace("{n}", &number.to_string())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    fn message(id: &str, kind: ChatMessageKind, content: &str) -> ChatMessage {
        ChatMessage {
            id: id.to_owned(),
            chat_id: "chat_1".to_owned(),
            run_id: "run_1".to_owned(),
            kind,
            status: ChatMessageStatus::Completed,
            content_type: "text/markdown".to_owned(),
            content: content.to_owned(),
            relative_path: String::new(),
            revision: String::new(),
            created: String::new(),
            updated: String::new(),
            provider_id: None,
            model_id: None,
            tool_call_id: None,
            tool_name: None,
            error_code: None,
            summarizes_through_message_id: None,
            epoch: None,
            properties: Default::default(),
        }
    }

    fn you(id: &str) -> ChatMessage {
        message(id, ChatMessageKind::User, "Plan the beds.")
    }

    fn answer(id: &str, text: &str) -> ChatMessage {
        message(id, ChatMessageKind::Assistant, text)
    }

    fn call(id: &str, tool: &str, arguments: &str) -> ChatMessage {
        ChatMessage {
            tool_call_id: Some(format!("call-{id}")),
            tool_name: Some(tool.to_owned()),
            ..message(id, ChatMessageKind::ToolCall, arguments)
        }
    }

    fn result(call: &ChatMessage, content: &str) -> ChatMessage {
        ChatMessage {
            tool_call_id: call.tool_call_id.clone(),
            tool_name: call.tool_name.clone(),
            ..message(
                &format!("{}-result", call.id),
                ChatMessageKind::ToolResult,
                content,
            )
        }
    }

    /// `calls`, each with a result.
    fn returned(calls: Vec<ChatMessage>) -> Vec<ChatMessage> {
        calls
            .into_iter()
            .flat_map(|call| {
                let result = result(&call, "{}");
                [call, result]
            })
            .collect()
    }

    fn running(mut message: ChatMessage) -> ChatMessage {
        message.status = ChatMessageStatus::InProgress;
        message
    }

    fn live(message: Option<&str>, text: &str) -> Live {
        Live {
            id: "run_1".to_owned(),
            message: message.map(str::to_owned),
            text: text.to_owned(),
            asking: Vec::new(),
            asking_inside: false,
        }
    }

    /// Each item on one line: a message by its ID, and a group as its ID,
    /// its words, a mark for a state other than done, and its steps. A `|`
    /// stands for the space before what a step was done to.
    fn lines(
        messages: &[ChatMessage],
        thinking: &Thinking,
        live: Option<&Live>,
        lang: Lang,
    ) -> Vec<String> {
        let plugin = |tool: &str| {
            tool.starts_with("tasks__").then_some(copy::PluginWords {
                plugin_name: "Tasks",
                tool: "create",
                words: None,
            })
        };
        let items = flow(
            messages,
            &HashSet::new(),
            thinking,
            live,
            &plugin,
            lang,
            &mut Ended::default(),
        );
        let mut ids = HashSet::new();
        for item in &items {
            let id = match item {
                AiFlowItem::Message(id) => id,
                AiFlowItem::Answer(answer) => &answer.message,
                AiFlowItem::Steps(steps) => &steps.id,
            };
            assert!(ids.insert(id), "two items are {id}: {items:?}");
        }
        items
            .into_iter()
            .map(|item| match item {
                AiFlowItem::Message(id) => id,
                AiFlowItem::Answer(answer) => format!("{} [answer]", answer.message),
                AiFlowItem::Steps(steps) => {
                    let state = match steps.state {
                        AiStepState::Done => "",
                        AiStepState::Running => " [Running]",
                        AiStepState::Waiting => " [Waiting]",
                        _ => " [Ended]",
                    };
                    let inside: Vec<String> =
                        steps.steps.into_iter().map(|step| step.words).collect();
                    format!("{}: {}{state} {inside:?}", steps.id, steps.words)
                        .replace("\\u{2002}", "|")
                        .replace(PART, "|")
                }
            })
            .collect()
    }

    #[test]
    fn one_call_keeps_its_own_words() {
        let mut messages = vec![you("u")];
        messages.extend(returned(vec![call(
            "c1",
            "web_search",
            r#"{"query":"frost dates"}"#,
        )]));
        messages.push(answer("a", "May 9."));
        messages.extend(returned(vec![call("c2", "bash", r#"{"command":"ls"}"#)]));
        assert_eq!(
            lines(&messages, &Thinking::default(), None, Lang::En),
            [
                "u",
                "steps-c1: Searched|the web for “frost dates” \
                 [\"Searched|the web for “frost dates”\"]",
                "a [answer]",
                "steps-c2: Ran|a command [\"Ran|ls\"]",
            ]
        );
    }

    #[test]
    fn a_question_and_the_plan_stay_out_of_the_line() {
        let messages = returned(vec![
            call("c1", "noura__plan", "{}"),
            call("c2", "read", r#"{"path":"A.md"}"#),
            call("c3", "bash_poll", "{}"),
            call("c4", "ask", r#"{"question":"Which bed?"}"#),
        ]);
        assert_eq!(
            lines(&messages, &Thinking::default(), None, Lang::En),
            ["steps-c2: Read|A.md [\"Read|A.md\"]", "c4"]
        );
    }

    #[test]
    fn a_thought_shows_live_then_settles_in_the_same_line() {
        let mut thinking = Thinking::default();
        let mut messages = vec![you("u"), running(answer("a1", ""))];
        let asked = Instant::now();
        // Before the first word, the line already has the thought's ID.
        assert_eq!(
            lines(&messages, &thinking, Some(&live(Some("a1"), "")), Lang::En),
            ["u", "steps-thought-a1: Thinking [Running] []"]
        );
        thinking.push("a1", asked, "**Checking the dates**\n\nFrost ends");
        assert_eq!(
            lines(&messages, &thinking, Some(&live(Some("a1"), "")), Lang::En),
            [
                "u",
                "steps-thought-a1: Thinking · Checking the dates [Running] \
                 [\"Thinking · Checking the dates\"]"
            ]
        );
        // The answer begins: the thought keeps its place and its ID.
        thinking.settle("a1");
        assert_eq!(
            lines(
                &messages,
                &thinking,
                Some(&live(Some("a1"), "May")),
                Lang::En
            ),
            [
                "u",
                "steps-thought-a1: Thought · Checking the dates \
                 [\"Thought · Checking the dates\"]",
                "a1",
                "steps-run_1: Working [Running] []",
            ]
        );
        messages[1] = answer("a1", "May 9.");
        assert_eq!(lines(&messages, &thinking, None, Lang::En).len(), 3);
    }

    /// What follows your message while a run works on the answer `a1`,
    /// whose thought ended, with `text` so far. That thought opens its
    /// group and keeps its ID there, so the live line needs another.
    fn after_a_thought(messages: Vec<ChatMessage>, text: &str) -> Vec<String> {
        let mut thinking = Thinking::default();
        thinking.push("a1", Instant::now(), "I need the plan.");
        thinking.settle("a1");
        lines(
            &messages,
            &thinking,
            Some(&live(Some("a1"), text)),
            Lang::En,
        )
    }

    #[test]
    fn an_answer_of_only_whitespace_leaves_the_thought_its_id() {
        assert_eq!(
            after_a_thought(vec![running(answer("a1", ""))], "\n\n"),
            [
                "steps-thought-a1: Thought [\"Thought\"]",
                "steps-run_1: Thinking [Running] []",
            ]
        );
    }

    #[test]
    fn calls_that_all_returned_leave_the_thought_its_id() {
        let mut messages = vec![answer("a1", "")];
        messages.extend(returned(vec![call("c1", "read", r#"{"path":"A.md"}"#)]));
        assert_eq!(
            after_a_thought(messages, ""),
            [
                "steps-thought-a1: Read|A.md [\"Thought\", \"Read|A.md\"]",
                "steps-run_1: Thinking [Running] []",
            ]
        );
    }

    #[test]
    fn a_call_that_shows_as_the_plan_leaves_the_thought_its_id() {
        let plan = running(call("c1", "noura__plan", "{}"));
        assert_eq!(
            after_a_thought(vec![answer("a1", ""), plan], ""),
            [
                "steps-thought-a1: Thought [\"Thought\"]",
                "steps-run_1: Thinking [Running] []",
            ]
        );
    }

    #[test]
    fn a_thought_joins_the_calls_beside_it() {
        let mut thinking = Thinking::default();
        thinking.push("a1", Instant::now(), "I need the plan.");
        thinking.settle("a1");
        let mut messages = vec![you("u"), answer("a1", "")];
        messages.extend(returned(vec![call("c1", "read", r#"{"path":"A.md"}"#)]));
        messages.push(running(answer("a2", "")));
        assert_eq!(
            lines(&messages, &thinking, Some(&live(Some("a2"), "")), Lang::En),
            [
                "u",
                "steps-thought-a1: Read|A.md [\"Thought\", \"Read|A.md\"]",
                "steps-thought-a2: Thinking [Running] []",
            ]
        );
    }

    #[test]
    fn the_last_line_says_what_runs_and_what_waits_for_you() {
        let first = call("c1", "web_search", r#"{"query":"a"}"#);
        let messages = vec![
            you("u"),
            answer("a1", ""),
            first.clone(),
            running(call("c2", "bash", r#"{"command":"make all"}"#)),
            running(call("c3", "tasks__create", "{}")),
            result(&first, "{}"),
        ];
        let mut run = live(Some("a1"), "");
        assert_eq!(
            lines(&messages, &Thinking::default(), Some(&run), Lang::En),
            [
                "u",
                "steps-c1: Searched|the web for “a” [\"Searched|the web for “a”\"]",
                "steps-c2: Running a command [Running] \
                 [\"Running a command\", \"Using Tasks: create\"]",
            ]
        );
        run.asking = vec!["call-c3".to_owned()];
        assert_eq!(
            lines(&messages, &Thinking::default(), Some(&run), Lang::En)[2],
            "steps-c2: Use|Tasks: create [Waiting] \
             [\"Running a command\", \"Use|Tasks: create\"]"
        );
        // With no run behind them, the same calls stopped.
        assert_eq!(
            lines(&messages, &Thinking::default(), None, Lang::En)[1],
            "steps-c1: Searched|the web · 2 stopped \
             [\"Searched|the web for “a”\", \"Running|make all\", \"Using|Tasks: create\"]"
        );
    }

    #[test]
    fn following_a_command_reads_as_running_it() {
        let started = call("c1", "bash", r#"{"command":"make all"}"#);
        let poll = call("c2", "bash_poll", r#"{"id":"1"}"#);
        let mut messages = vec![
            you("u"),
            answer("a1", ""),
            started.clone(),
            result(&started, "{}"),
            answer("a2", ""),
            running(poll.clone()),
        ];
        let ran = "steps-c1: Ran|a command [\"Ran|make all\"]";
        let mut run = live(Some("a2"), "");
        let shown = |messages: &[ChatMessage], run: &Live| {
            lines(messages, &Thinking::default(), Some(run), Lang::En).split_off(1)
        };
        assert_eq!(
            shown(&messages, &run),
            [
                ran,
                "steps-c2: Running a command [Running] [\"Running a command\"]",
            ]
        );
        // The command wants a host you haven't allowed.
        run.asking_inside = true;
        assert_eq!(
            shown(&messages, &run)[1],
            "steps-c2: Run|a command [Waiting] [\"Run|a command\"]"
        );
        run.asking_inside = false;
        // Once it returned, the step the command showed is enough.
        messages[5] = poll.clone();
        messages.push(result(&poll, "{}"));
        assert_eq!(
            shown(&messages, &run),
            [ran, "steps-thought-a2: Thinking [Running] []"]
        );
        messages.truncate(5);
        messages.push(running(poll));
        assert_eq!(
            lines(&messages, &Thinking::default(), None, Lang::En)[1..],
            [ran]
        );
    }

    #[test]
    fn a_call_that_ended_is_worded_again_only_once_it_changes() {
        let read = call("c1", "read", r#"{"path":"A.md"}"#);
        let mut messages = vec![read.clone(), result(&read, "{}")];
        messages[1].revision = "1".to_owned();
        let mut ended = Ended::default();
        let mut words = |messages: &[ChatMessage]| {
            let thinking = Thinking::default();
            let items = flow(
                messages,
                &HashSet::new(),
                &thinking,
                None,
                &|_| None,
                Lang::En,
                &mut ended,
            );
            let [AiFlowItem::Steps(steps)] = items.as_slice() else {
                panic!("{items:?}");
            };
            (steps.words.replace(PART, "|"), steps.state)
        };
        assert_eq!(
            words(&messages),
            ("Read|A.md".to_owned(), AiStepState::Done)
        );
        // Its result has the same revision, so nothing reads it again.
        messages[1].content = r#"{"error":"gone"}"#.to_owned();
        assert_eq!(words(&messages).1, AiStepState::Done);
        messages[1].revision = "2".to_owned();
        assert_eq!(words(&messages).1, AiStepState::Failed);
    }

    #[test]
    fn calls_of_one_tool_keep_their_own_results() {
        let calls = [
            call("c1", "web_fetch", r#"{"url":"https://a.example"}"#),
            call("c2", "web_fetch", r#"{"url":"https://b.example"}"#),
        ];
        // They ran side by side, and the second one failed first.
        let messages = vec![
            calls[0].clone(),
            calls[1].clone(),
            result(&calls[1], r#"{"error":"blocked"}"#),
            result(&calls[0], "{}"),
        ];
        assert_eq!(results(&messages), [Some(3), Some(2), None, None]);
        assert_eq!(
            lines(&messages, &Thinking::default(), None, Lang::En),
            ["steps-c1: Opened|1 page · 1 failed [\"Opened|a.example\", \"Reading|b.example\"]"]
        );
    }

    /// A command that ran and answered with an error counts as failed, and
    /// its own line still says that it ran.
    #[test]
    fn a_command_that_ends_with_an_error_counts_as_failed() {
        let calls = [
            call("c1", COMMAND, r#"{"command":"cargo build"}"#),
            call("c2", COMMAND, r#"{"command":"cargo test"}"#),
        ];
        let messages = vec![
            calls[0].clone(),
            result(&calls[0], r#"{"output":"","exit_code":0}"#),
            calls[1].clone(),
            result(&calls[1], r#"{"output":"no such test","exit_code":101}"#),
        ];
        assert_eq!(
            lines(&messages, &Thinking::default(), None, Lang::En),
            ["steps-c1: Ran|1 command · 1 failed [\"Ran|cargo build\", \"Ran|cargo test\"]"]
        );
    }

    #[test]
    fn a_long_thought_says_how_long_it_took() {
        let mut thinking = Thinking::default();
        let asked = Instant::now()
            .checked_sub(std::time::Duration::from_secs(12))
            .unwrap();
        thinking.push("a1", asked, "Hm.");
        thinking.settle("a1");
        let messages = [answer("a1", "May 9.")];
        for (lang, words) in [
            (Lang::En, "Thought for 12 s"),
            (Lang::Fr, "Réflexion de 12 s"),
            (Lang::Es, "Reflexión de 12 s"),
        ] {
            assert_eq!(
                lines(&messages, &thinking, None, lang)[0],
                format!("steps-thought-a1: {words} [\"{words}\"]")
            );
        }
    }

    fn ended(mut message: ChatMessage, status: ChatMessageStatus) -> ChatMessage {
        message.status = status;
        message
    }

    #[test]
    fn a_finished_turn_ends_in_its_last_answer_with_text() {
        let mut messages = vec![you("u1"), answer("a1", "Looking.")];
        messages.extend(returned(vec![call("c1", "read", r#"{"path":"A.md"}"#)]));
        messages.push(answer("a2", "Beds 1 and 2."));
        messages.extend(returned(vec![call("c2", "read", r#"{"path":"B.md"}"#)]));
        // The last message has no text, so the one before ends the turn.
        messages.push(answer("a3", ""));
        messages.push(you("u2"));
        messages.push(answer("a4", "Done."));
        let shown = lines(&messages, &Thinking::default(), None, Lang::En);
        let answers: Vec<&String> = shown
            .iter()
            .filter(|line| line.ends_with("[answer]"))
            .collect();
        assert_eq!(answers, ["a2 [answer]", "a4 [answer]"], "{shown:?}");
        assert_eq!(shown[3], "a2 [answer]", "{shown:?}");
    }

    #[test]
    fn a_turn_a_run_works_on_has_no_answer_yet() {
        let mut messages = vec![you("u1"), answer("a1", "Soon."), you("u2")];
        messages.push(answer("a2", "Looking."));
        messages.extend(returned(vec![call("c1", "read", r#"{"path":"A.md"}"#)]));
        messages.push(running(answer("a3", "")));
        let run = live(Some("a3"), "");
        let shown = lines(&messages, &Thinking::default(), Some(&run), Lang::En);
        assert_eq!(shown[1], "a1 [answer]", "the turn before ended: {shown:?}");
        assert!(
            !shown[2..].iter().any(|line| line.ends_with("[answer]")),
            "{shown:?}"
        );
        // Once the run ends, its turn ends in what it wrote last.
        messages.pop();
        messages.push(answer("a3", "Beds 1 and 2."));
        let shown = lines(&messages, &Thinking::default(), None, Lang::En);
        assert_eq!(shown.last().unwrap(), "a3 [answer]", "{shown:?}");
    }

    #[test]
    fn a_stopped_or_failed_turn_with_text_ends_in_it() {
        for status in [
            ChatMessageStatus::Cancelled,
            ChatMessageStatus::Failed,
            ChatMessageStatus::Interrupted,
        ] {
            let messages = vec![you("u"), ended(answer("a", "Beds 1"), status.clone())];
            assert_eq!(
                lines(&messages, &Thinking::default(), None, Lang::En),
                ["u", "a [answer]"],
                "{status:?}"
            );
            // With no text, there's nothing to copy.
            let messages = vec![you("u"), ended(answer("a", " "), status.clone())];
            assert_eq!(
                lines(&messages, &Thinking::default(), None, Lang::En),
                ["u", "a"],
                "{status:?}"
            );
        }
    }

    #[test]
    fn a_turn_resumed_after_a_stop_ends_in_the_answer_that_finished() {
        let mut stopped = ended(answer("a1", "Beds"), ChatMessageStatus::Cancelled);
        stopped.run_id = "run_1".to_owned();
        let mut resumed = answer("a2", "Beds 1 and 2.");
        resumed.run_id = "run_2".to_owned();
        let messages = vec![you("u"), stopped, resumed];
        assert_eq!(
            lines(&messages, &Thinking::default(), None, Lang::En),
            ["u", "a1", "a2 [answer]"]
        );
    }

    /// The line over `calls` in `lang`: each a tool, its arguments and how
    /// it ended.
    fn summed(calls: &[(&str, &str, AiStepState)], lang: Lang) -> String {
        let steps: Vec<Step> = calls
            .iter()
            .map(|(tool, arguments, state)| Step {
                shown: AiFlowStep {
                    id: String::new(),
                    words: String::new(),
                    state: *state,
                    thought: None,
                    result: None,
                },
                call: (*tool != "thought").then(|| {
                    let arguments = serde_json::from_str(arguments).unwrap_or_default();
                    ((*tool).to_owned(), Arc::new(arguments))
                }),
            })
            .collect();
        let plugin = |tool: &str| {
            tool.starts_with("p1__").then_some(copy::PluginWords {
                plugin_name: "Garden planner",
                tool: "create",
                words: None,
            })
        };
        let line = summary(&steps, &plugin, lang);
        assert_eq!(line, summary(&steps, &plugin, lang), "it never varies");
        assert!(!line.contains('\n'));
        line.replace(PART, "|")
    }

    /// [`summed`] over finished calls, in English.
    fn done(calls: &[(&str, &str)]) -> String {
        let calls: Vec<_> = calls
            .iter()
            .map(|(tool, arguments)| (*tool, *arguments, AiStepState::Done))
            .collect();
        summed(&calls, Lang::En)
    }

    #[test]
    fn a_file_counts_once() {
        let (a, b) = (r#"{"path":"Garden/A.md"}"#, r#"{"path":"B.md"}"#);
        assert_eq!(
            done(&[("read", a), ("read", b), ("read", a)]),
            "Read|2 files"
        );
        assert_eq!(done(&[("edit", a), ("edit", a)]), "Edited|A.md");
        assert_eq!(done(&[("write", a), ("edit", a)]), "Wrote|A.md");
        assert_eq!(
            done(&[("write", a), ("edit", a), ("edit", b)]),
            "Wrote|A.md · Edited|B.md"
        );
        // The instructions a run loaded share one step.
        let loaded = r#"{"path":"Global AGENTS.md, Work/AGENTS.md"}"#;
        assert_eq!(done(&[("read", loaded), ("read", a)]), "Read|3 files");
        let comma = r#"{"path":"Beds, 2026.md"}"#;
        assert_eq!(done(&[("read", comma), ("read", comma)]), "Read|1 file");
    }

    #[test]
    fn what_the_line_leaves_out_counts_every_call() {
        let a = r#"{"path":"A.md"}"#;
        let calls = [
            ("propose_change", a),
            ("bash", "{}"),
            ("read", a),
            ("read", a),
            ("search", "{}"),
            ("write", a),
            ("edit", a),
            ("edit", a),
        ];
        assert_eq!(
            done(&calls),
            "Wrote|A.md · Proposed|1 change · Ran|1 command · 3 more"
        );
    }

    #[test]
    fn a_line_says_what_failed_was_denied_or_stopped() {
        let a = r#"{"path":"A.md"}"#;
        let calls = [
            ("read", a, AiStepState::Done),
            ("edit", a, AiStepState::Failed),
            ("write", a, AiStepState::Denied),
            ("bash", "{}", AiStepState::Stopped),
        ];
        for (lang, line) in [
            (Lang::En, "Read|1 file · 1 failed · 1 denied · 1 stopped"),
            (Lang::Fr, "Lu :|1 fichier · 1 échec · 1 refusé · 1 arrêté"),
            (
                Lang::Es,
                "Leído:|1 archivo · 1 error · 1 denegado · 1 detenido",
            ),
        ] {
            assert_eq!(summed(&calls, lang), line);
        }
        let twice = [&calls[1..], &calls[1..]].concat();
        for (lang, line) in [
            (Lang::En, "2 failed · 2 denied · 2 stopped"),
            (Lang::Fr, "2 échecs · 2 refusés · 2 arrêtés"),
            (Lang::Es, "2 errores · 2 denegados · 2 detenidos"),
        ] {
            assert_eq!(summed(&twice, lang), line);
        }
    }

    #[test]
    fn each_kind_of_call_reads_well_once_and_several_times() {
        let file = |name: &str| format!(r#"{{"path":"{name}","url":"https://{name}"}}"#);
        let (one, two) = (file("a.md"), file("b.md"));
        for (tool, lines) in [
            (
                "write",
                [
                    "Wrote|a.md",
                    "Wrote|2 files",
                    "Écrit :|a.md",
                    "Écrits :|2 fichiers",
                    "Escrito:|a.md",
                    "Escritos:|2 archivos",
                ],
            ),
            (
                "edit",
                [
                    "Edited|a.md",
                    "Edited|2 files",
                    "Modifié :|a.md",
                    "Modifiés :|2 fichiers",
                    "Editado:|a.md",
                    "Editados:|2 archivos",
                ],
            ),
            (
                "propose_change",
                [
                    "Proposed|1 change",
                    "Proposed|2 changes",
                    "Proposée :|1 modification",
                    "Proposées :|2 modifications",
                    "Propuesto:|1 cambio",
                    "Propuestos:|2 cambios",
                ],
            ),
            (
                "bash",
                [
                    "Ran|1 command",
                    "Ran|2 commands",
                    "Exécutée :|1 commande",
                    "Exécutées :|2 commandes",
                    "Ejecutado:|1 comando",
                    "Ejecutados:|2 comandos",
                ],
            ),
            (
                "web_search",
                [
                    "Searched|the web",
                    "Searched|the web 2 times",
                    "Recherche web effectuée",
                    "Recherche web effectuée|2 fois",
                    "Búsqueda web realizada",
                    "Búsqueda web realizada|2 veces",
                ],
            ),
            (
                "web_fetch",
                [
                    "Opened|1 page",
                    "Opened|2 pages",
                    "Consultée :|1 page",
                    "Consultées :|2 pages",
                    "Abierta:|1 página",
                    "Abiertas:|2 páginas",
                ],
            ),
            (
                "read",
                [
                    "Read|1 file",
                    "Read|2 files",
                    "Lu :|1 fichier",
                    "Lus :|2 fichiers",
                    "Leído:|1 archivo",
                    "Leídos:|2 archivos",
                ],
            ),
            (
                "search",
                [
                    "Searched|notes",
                    "Searched|notes 2 times",
                    "Recherche effectuée dans les notes",
                    "Recherche effectuée dans les notes|2 fois",
                    "Búsqueda realizada en las notas",
                    "Búsqueda realizada en las notas|2 veces",
                ],
            ),
            (
                "list",
                [
                    "Listed|notes",
                    "Listed|notes 2 times",
                    "Notes parcourues",
                    "Notes parcourues|2 fois",
                    "Notas recorridas",
                    "Notas recorridas|2 veces",
                ],
            ),
            (
                "p1__create",
                [
                    "Used|Garden planner",
                    "Used|Garden planner 2 times",
                    "Utilisé :|Garden planner",
                    "Utilisé :|Garden planner 2 fois",
                    "Usado:|Garden planner",
                    "Usado:|Garden planner 2 veces",
                ],
            ),
        ] {
            let calls = [
                (tool, one.as_str(), AiStepState::Done),
                (tool, two.as_str(), AiStepState::Done),
            ];
            for (pair, lang) in lines.chunks(2).zip([Lang::En, Lang::Fr, Lang::Es]) {
                assert_eq!(summed(&calls[..1], lang), pair[0], "{tool}");
                assert_eq!(summed(&calls, lang), pair[1], "{tool}");
            }
        }
    }

    #[test]
    fn a_thought_between_two_calls_counts_for_nothing() {
        let read = ("read", r#"{"path":"A.md"}"#);
        assert_eq!(
            done(&[("bash", "{}"), ("thought", ""), read]),
            done(&[("bash", "{}"), read])
        );
    }

    #[test]
    fn a_call_with_strange_arguments_still_counts() {
        for arguments in [
            "",
            "null",
            "[1]",
            "\"a\"",
            "{}",
            r#"{"path":7,"url":[]}"#,
            r#"{"path":" "}"#,
        ] {
            assert_eq!(
                done(&[("read", arguments), ("read", arguments)]),
                "Read|2 files"
            );
            assert_eq!(done(&[("edit", arguments)]), "Edited|1 file");
            assert_eq!(done(&[("web_fetch", arguments)]), "Opened|1 page");
        }
        let line = done(&[("write", r#"{"path":"a/b\nc · d.md"}"#), ("bash", "[]")]);
        assert!(line.starts_with("Wrote|b c"), "{line}");
    }

    #[test]
    fn a_tool_goes_by_the_name_people_know() {
        assert_eq!(
            done(&[
                ("p1__create", "{}"),
                ("p1__move", "{}"),
                ("github__open", "{}")
            ]),
            "Used|Garden planner 2 times · Used|Github"
        );
        assert_eq!(done(&[("dig", "{}"), ("dig", "{}")]), "Used|dig 2 times");
    }

    #[test]
    fn a_proposed_change_is_no_edit() {
        let a = r#"{"path":"A.md"}"#;
        let line = done(&[("propose_change", a), ("edit", r#"{"path":"B.md"}"#)]);
        assert_eq!(line, "Edited|B.md · Proposed|1 change");
    }

    #[test]
    fn many_calls_still_give_a_short_line() {
        let long = format!(r#"{{"path":"{}.md"}}"#, "very long name ".repeat(20));
        let tools = [
            "read",
            "write",
            "edit",
            "bash",
            "web_search",
            "web_fetch",
            "search",
            "list",
            "p1__create",
            "a_tool_with_a_name_that_goes_on_and_on",
            "propose_change",
            "read",
        ];
        let states = [
            AiStepState::Done,
            AiStepState::Done,
            AiStepState::Done,
            AiStepState::Failed,
        ];
        let calls: Vec<_> = (0..50)
            .map(|at| (tools[at % 12], long.as_str(), states[at % 7 % 4]))
            .collect();
        for lang in Lang::ALL {
            let line = summed(&calls, lang);
            assert!(line.chars().count() <= 120, "{line}");
            // Each call that's done counts, named or in what's more.
            assert_eq!(line.split(" · ").count(), 5, "{line}");
        }
    }

    #[test]
    fn calls_around_a_message_with_no_text_share_a_group() {
        let mut messages = vec![you("u"), answer("a1", "Looking.")];
        messages.extend(returned(vec![call("c1", "read", r#"{"path":"A.md"}"#)]));
        messages.push(answer("a2", ""));
        messages.extend(returned(vec![call("c2", "bash", r#"{"command":"ls"}"#)]));
        messages.push(answer("a3", "Done."));
        assert_eq!(
            lines(&messages, &Thinking::default(), None, Lang::En),
            [
                "u",
                "a1",
                "steps-c1: Ran|1 command · Read|1 file [\"Read|A.md\", \"Ran|ls\"]",
                "a3 [answer]",
            ]
        );
    }
}
