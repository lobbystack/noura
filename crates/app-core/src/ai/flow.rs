//! A chat as Noura shows it: the messages, and between them one line for
//! the thoughts and tool calls that came together, such as `Ran 2
//! commands · Read 3 files`. While a run works, the last line says what it
//! does now. Every client draws this list, so Chat, Orbs and a phone group
//! and word the steps alike.
//!
//! Each turn no run works on anymore ends in its answer, the last message
//! of the turn with text, which clients draw with Copy and its details.
//!
//! The rules follow OpenCode's desktop client: `docs/provenance/opencode.md`.

pub(super) mod answer;

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use local_core::{ChatMessage, ChatMessageKind, ChatMessageStatus};
use plugin_host::{
    AiFlowAnswer, AiFlowItem, AiFlowStep, AiFlowSteps, AiRunStatus, AiStepState, ServiceError,
};
use serde_json::Value;

use super::{
    Ai, copy, files, lock, run,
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
    asking: Option<String>,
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
            .filter_map(|message| message.tool_name.clone())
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
                    asking: run
                        .asking
                        .clone()
                        .filter(|_| run.status == AiRunStatus::WaitingForApproval),
                    asking_inside: !run.inside_asks.is_empty(),
                });
            let ids = messages.iter().map(|message| message.id.as_str());
            (live, state.thinking.before(ids))
        };
        let mut ended = lock(&self.drawn).take_ended(id);
        ended.worded_with(lang, &owned);
        let mut items = flow(
            messages,
            &thinking,
            live.as_ref(),
            &plugin,
            lang,
            &mut ended,
        );
        lock(&self.drawn).keep_ended(id, ended);
        for item in &mut items {
            if let AiFlowItem::Answer(answer) = item
                && let Some(message) = messages.iter().find(|known| known.id == answer.message)
            {
                answer.details = self.answer_details(&engine, message, lang);
            }
        }
        Ok(items)
    }
}

fn flow<'a>(
    messages: &[ChatMessage],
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
                ends(&mut items, answer.take());
                items.push(AiFlowItem::Message(message.id.clone()));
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
                    let words = plugin(tool);
                    Some(call_step(message, result, state, words.as_ref(), lang))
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
                if ends {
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
        _ if failed => AiStepState::Failed,
        ChatMessageStatus::InProgress if result.is_none() => match live {
            None => AiStepState::Stopped,
            Some(live)
                if live.asking_inside
                    || (live.asking.is_some() && live.asking == message.tool_call_id) =>
            {
                AiStepState::Waiting
            }
            Some(_) => AiStepState::Running,
        },
        _ => AiStepState::Done,
    }
}

fn call_step(
    message: &ChatMessage,
    result: Option<&ChatMessage>,
    state: AiStepState,
    plugin: Option<&copy::PluginWords>,
    lang: Lang,
) -> Step {
    let tool = message.tool_name.as_deref().unwrap_or("a tool");
    // A result whose call the chat doesn't hold has no arguments.
    let arguments = match message.kind {
        ChatMessageKind::ToolResult => "{}",
        _ => message.content.as_str(),
    };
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
        // A command can be any length, so the live line never quotes it.
        AiStepState::Running if command => copy::doing_in(COMMAND, "{}", plugin, lang),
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
            words: match thinking::heading(&thought.text) {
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
                Some((tool, _)) if tool == COMMAND && only.shown.state == AiStepState::Done => {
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

/// What several calls did, the ones that changed something first:
/// `Edited Budget.md · Ran 2 commands · Read 3 files`.
fn summary<'a>(
    steps: &[Step],
    plugin: &dyn Fn(&str) -> Option<copy::PluginWords<'a>>,
    lang: Lang,
) -> String {
    let mut edited: Vec<String> = Vec::new();
    let mut read: Vec<String> = Vec::new();
    let mut used: Vec<String> = Vec::new();
    let (mut commands, mut webs, mut pages, mut notes) = (0, 0, 0, 0);
    let once = |list: &mut Vec<String>, name: String| {
        if !list.contains(&name) {
            list.push(name);
        }
    };
    let ended = |state| {
        steps
            .iter()
            .filter(|step| step.call.is_some() && step.shown.state == state)
            .count()
    };
    for step in steps {
        let Some((tool, arguments)) = &step.call else {
            continue;
        };
        if step.shown.state != AiStepState::Done {
            continue;
        }
        let path = || arguments["path"].as_str().unwrap_or(&step.shown.id);
        match tool.as_str() {
            "write" | "edit" | "propose_change" => once(&mut edited, path().to_owned()),
            "read" => once(&mut read, path().to_owned()),
            COMMAND => commands += 1,
            "web_search" => webs += 1,
            "web_fetch" => pages += 1,
            "search" | "list" => notes += 1,
            other => once(
                &mut used,
                plugin(other).map_or_else(
                    || other.replace('_', " "),
                    |plugin| plugin.plugin_name.to_owned(),
                ),
            ),
        }
    }
    let mut parts: Vec<String> = Vec::new();
    // Up to two names say more than their count.
    let named = |names: &[String], one: [&'static str; 3], many: [&'static str; 3]| match names {
        [_] | [_, _] => names.join(", "),
        names => count(names.len(), one, many, lang),
    };
    if !edited.is_empty() {
        let names: Vec<String> = edited
            .iter()
            .map(|path| path.rsplit('/').next().unwrap_or(path).to_owned())
            .collect();
        parts.push(did(
            ["Edited", "Modifié :", "Editado:"],
            &named(&names, FILE, FILES),
            lang,
        ));
    }
    if commands > 0 {
        let commands = count(
            commands,
            ["1 command", "1 commande", "1 comando"],
            ["{n} commands", "{n} commandes", "{n} comandos"],
            lang,
        );
        parts.push(did(["Ran", "Exécuté :", "Ejecutado:"], &commands, lang));
    }
    if !used.is_empty() {
        let names = named(
            &used,
            ["1 tool", "1 outil", "1 herramienta"],
            ["{n} tools", "{n} outils", "{n} herramientas"],
        );
        parts.push(did(["Used", "Utilisé :", "Usado:"], &names, lang));
    }
    let times = |times: usize, once: [&'static str; 3], more: [&'static str; 3]| match (times, lang)
    {
        (1, _) => parted(lang.pick(once[0], once[1], once[2]), lang),
        (times, Lang::En) => parted(&format!("{} {times} times", more[0]), lang),
        (times, _) => parted(
            &format!("{} {times}", lang.pick("", more[1], more[2])),
            lang,
        ),
    };
    if webs > 0 {
        parts.push(times(
            webs,
            ["Searched the web", "Recherche web", "Búsqueda web"],
            ["Searched the web", "Recherches web :", "Búsquedas web:"],
        ));
    }
    let mut reads = Vec::new();
    if !read.is_empty() {
        reads.push(count(read.len(), FILE, FILES, lang));
    }
    if pages > 0 {
        reads.push(count(
            pages,
            ["1 page", "1 page", "1 página"],
            ["{n} pages", "{n} pages", "{n} páginas"],
            lang,
        ));
    }
    if !reads.is_empty() {
        parts.push(did(READ, &reads.join(", "), lang));
    }
    if notes > 0 {
        parts.push(times(
            notes,
            [
                "Searched notes",
                "Recherche dans les notes",
                "Búsqueda en las notas",
            ],
            [
                "Searched notes",
                "Recherches dans les notes :",
                "Búsquedas en las notas:",
            ],
        ));
    }
    for (state, one, many) in [
        (
            AiStepState::Failed,
            ["1 failed", "1 échec", "1 falló"],
            ["{n} failed", "{n} échecs", "{n} fallaron"],
        ),
        (
            AiStepState::Denied,
            ["1 denied", "1 refus", "1 rechazo"],
            ["{n} denied", "{n} refus", "{n} rechazos"],
        ),
        (
            AiStepState::Stopped,
            ["1 stopped", "1 arrêt", "1 sin terminar"],
            ["{n} stopped", "{n} arrêts", "{n} sin terminar"],
        ),
    ] {
        let ended = ended(state);
        if ended > 0 {
            parts.push(count(ended, one, many, lang));
        }
    }
    parts.join(" · ")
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
            asking: None,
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
    fn calls_between_two_answers_share_a_line() {
        let mut messages = vec![you("u"), answer("a1", "Looking.")];
        messages.extend(returned(vec![
            call("c1", "bash", r#"{"command":"ls"}"#),
            call("c2", "read", r#"{"path":"Garden/Beds.md"}"#),
            call("c3", "read", r#"{"path":"Garden/Beds.md"}"#),
        ]));
        messages.push(answer("a2", ""));
        messages.extend(returned(vec![
            call("c4", "bash", r#"{"command":"pwd"}"#),
            call("c5", "edit", r#"{"path":"Garden/Plan.md"}"#),
            call("c6", "tasks__create", "{}"),
        ]));
        messages.push(answer("a3", "Done."));
        assert_eq!(
            lines(&messages, &Thinking::default(), None, Lang::En),
            [
                "u",
                "a1",
                "steps-c1: Edited|Plan.md · Ran|2 commands · Used|Tasks · Read|1 file \
                 [\"Ran|ls\", \"Read|Garden/Beds.md\", \"Read|Garden/Beds.md\", \"Ran|pwd\", \
                 \"Edited|Garden/Plan.md\", \"Used|Tasks: create\"]",
                "a3 [answer]",
            ]
        );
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
    fn counts_read_in_every_language() {
        let mut messages = returned(vec![
            call("c1", "web_search", r#"{"query":"a"}"#),
            call("c2", "web_search", r#"{"query":"b"}"#),
            call("c3", "web_fetch", r#"{"url":"https://a.example"}"#),
        ]);
        let failed = call("c4", "web_fetch", r#"{"url":"https://b.example"}"#);
        messages.push(failed.clone());
        messages.push(result(&failed, r#"{"error":"blocked"}"#));
        let words = |lang| {
            let line = lines(&messages, &Thinking::default(), None, lang).remove(0);
            line.split(" [").next().unwrap().to_owned()
        };
        assert_eq!(
            words(Lang::En),
            "steps-c1: Searched|the web 2 times · Read|1 page · 1 failed"
        );
        assert_eq!(
            words(Lang::Fr),
            "steps-c1: Recherches web :|2 · Lu :|1 page · 1 échec"
        );
        assert_eq!(
            words(Lang::Es),
            "steps-c1: Búsquedas web:|2 · Leído:|1 página · 1 falló"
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
        run.asking = Some("call-c3".to_owned());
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
            let items = flow(messages, &thinking, None, &|_| None, Lang::En, &mut ended);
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
            ["steps-c1: Read|1 page · 1 failed [\"Opened|a.example\", \"Reading|b.example\"]"]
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
}
