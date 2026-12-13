//! The desktop driver of the step machine: one thread per run carries out
//! each effect [`super::machine::advance`] returns, and feeds back the
//! event it led to. Requests stream on the run's thread; tool calls run on
//! threads of their own, so calls that only read run side by side; your
//! answers, Stop and a plugin that goes arrive on the run's channel.
//!
//! Every effect ends with its bytes on disk before the next one starts:
//! a request writes the answer, each of its calls and the run record's
//! step, a tool call its result, and the end the record's status. In an
//! Orb's run, which Noura takes up after a quit, a call that may change
//! something writes a line with its idempotency key to the run record
//! before it starts, `started`, and again once it returns, `completed` or
//! `failed`, before its result. A run taken up later runs a call with no
//! line, writes the result of one whose line says it ended, and ends
//! interrupted at one that only started, so no call ever runs twice.

use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
};

use local_core::{
    BeginChatAssistantInput, BeginChatToolCallInput, ChatMessage, ChatMessageKind,
    ChatMessageStatus, CoreError, FinishChatAssistantInput, WorkspaceEngine,
};
use plugin_host::{AiRunStatus, AiToolCall, AiToolDefinition, KERNEL_PLUGIN_ID, ServiceError};
use serde_json::Value;
use workspace_format::orb::{self, RunStatus};

use super::machine::{
    self, CallSpec, Effect, Ending, Event, Found, Gate, Limits, PLUGIN_DISABLED, Reach, RunState,
    Unrun,
};
use crate::ai::{
    Ai, Answer, CANCELLED, Ended, Record, Run, Target, error_code, failure_of, finish_answer,
    history, incomplete, lock, models, notes, orbs, plugin_disabled, provider_missing, tools,
    write_result,
};

/// The limits every run stops at until ticket 03's budgets arrive: as many
/// answers that ask for tools as an Orb took before.
pub(crate) const LIMITS: Limits = Limits { rounds: 16 };

/// What the run's thread knows of one of the last answer's calls.
#[derive(Clone)]
struct CallInfo {
    call: AiToolCall,
    /// Its tool-call message.
    message: Option<String>,
    target: Option<Target>,
    reach: Reach,
    /// It waits for your answer before it runs.
    asks: bool,
}

/// What the run's thread keeps beside the machine.
struct Local {
    chat: String,
    calls: HashMap<String, CallInfo>,
    /// Held while a result or the record is written, so calls that finish
    /// together write one at a time.
    writes: Arc<Mutex<()>>,
    sender: Sender<Event>,
    /// How many answers the run's chat holds.
    answers: u32,
    /// The run stopped as a quit would stop it, in a test.
    stopped: Arc<AtomicBool>,
    /// The call that waits for your answer, which an approval from another
    /// device can answer too.
    asking: Option<String>,
    /// How many effects it carried out, for a test that stops it after
    /// one of them.
    effects: usize,
}

/// Where a test stops a run as a quit would.
#[cfg(feature = "test-hooks")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStop {
    /// Once this many effects are carried out, a tool call counting once
    /// its result is written.
    AfterEffects(usize),
    /// Once a tool call that may change something returns, before Noura
    /// notes that it ended.
    AfterTool,
    /// Once Noura noted that such a call ended, before its result.
    BeforeResult,
}

/// Holds a tool call, by its tool's name, before it runs, in a test.
#[cfg(feature = "test-hooks")]
pub type ToolGate = Arc<dyn Fn(&str) + Send + Sync>;

/// What tests hook into the runs.
#[cfg(feature = "test-hooks")]
#[derive(Default)]
pub(crate) struct RunHooks {
    pub(crate) stop: Option<RunStop>,
    /// Called on each tool call's thread before it runs, with the call's
    /// tool name.
    pub(crate) gate: Option<ToolGate>,
    /// The `ai` calls each plugin made that start work, by plugin.
    pub(crate) starts: HashMap<String, Vec<String>>,
    /// The runs a test stopped as a quit would.
    pub(crate) stopped: Vec<String>,
}

impl Ai {
    /// The tools a plain chat's run offers: those of the plugins on in the
    /// workspace, Noura's note tools, and the web tools while web search
    /// works.
    pub(crate) fn plain_tools(&self) -> Result<Vec<AiToolDefinition>, ServiceError> {
        let mut tools = self.workspace_tools()?;
        if self.web_ready() {
            tools.extend(orbs::web_tools());
        }
        Ok(tools)
    }

    /// Write the record of the plain chat run `id` beside `chat`.
    pub(crate) fn write_plain_record(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        chat: &str,
    ) -> Result<(), CoreError> {
        let path = engine.read_chat(chat)?.chat.relative_path;
        let date = self
            .system
            .now()
            .to_zoned(self.system.time_zone())
            .date()
            .to_string();
        engine.create_object_checked_with_id(
            id,
            local_core::CreateObjectInput {
                object_type: orb::ORB_RUN_TYPE.to_owned(),
                title: String::new(),
                body: String::new(),
                relative_path: Some(orb::run_path(&path, &date, id)),
                properties: orbs::record_properties(&[
                    ("orb_id", Value::String(orb::DEFAULT_ORB_ID.to_owned())),
                    ("chat_id", Value::String(chat.to_owned())),
                    ("started_by", Value::String("you".to_owned())),
                    (
                        "status",
                        Value::String(RunStatus::Running.as_str().to_owned()),
                    ),
                    ("executor", self.executor_value()),
                ]),
            },
            &orb::orb_registry(),
        )?;
        if let Some(run) = lock(&self.state).runs.get_mut(id) {
            run.record = Some(Record::default());
        }
        Ok(())
    }

    /// This device's ID for a run record's `executor`.
    pub(crate) fn executor_value(&self) -> Value {
        let executor = lock(&self.executor).clone();
        executor
            .and_then(|executor| executor())
            .map_or(Value::Null, Value::String)
    }

    /// Drive the run `id` on a thread of its own: from its start, or from
    /// `resumed`, a run taken up after a quit, with the calls its thread
    /// holds.
    pub(crate) fn drive(
        self: &Arc<Self>,
        id: &str,
        engine: Arc<WorkspaceEngine>,
        resumed: Option<(RunState, Vec<CallInfoSeed>)>,
    ) {
        let (sender, receiver) = mpsc::channel();
        let chat = {
            let mut state = lock(&self.state);
            let Some(run) = state.runs.get_mut(id) else {
                return;
            };
            run.events = Some(sender.clone());
            run.chat.clone()
        };
        let (machine, seeds) = resumed.unwrap_or_else(|| (RunState::new(id, LIMITS), Vec::new()));
        let mut local = Local {
            chat,
            calls: HashMap::new(),
            writes: Arc::new(Mutex::new(())),
            sender,
            answers: machine.step(),
            stopped: Arc::new(AtomicBool::new(false)),
            asking: None,
            effects: 0,
        };
        for seed in seeds {
            local.calls.insert(seed.0.call.id.clone(), seed.0);
        }
        let ai = self.clone();
        let run = id.to_owned();
        let started = std::thread::Builder::new()
            .name("ai-run".to_owned())
            .spawn(move || ai.run_loop(&run, &engine, machine, local, &receiver));
        if let Err(error) = started {
            tracing::warn!(%error, "an AI run's thread didn't start");
            self.fail(id, &incomplete());
        }
    }

    fn run_loop(
        self: &Arc<Self>,
        id: &str,
        engine: &Arc<WorkspaceEngine>,
        mut machine: RunState,
        mut local: Local,
        receiver: &Receiver<Event>,
    ) {
        let mut events = VecDeque::from([Event::Start]);
        loop {
            let event = match events.pop_front() {
                Some(event) => event,
                None => match self.next_event(id, engine, &local, receiver) {
                    Some(event) => event,
                    None => return,
                },
            };
            if let Event::Approved(call) | Event::Denied(call) = &event
                && local.asking.as_ref() == Some(call)
            {
                local.asking = None;
            }
            if matches!(event, Event::ToolDone(_)) && self.stops_here(id, &mut local) {
                return;
            }
            let (next, effects) = machine::advance(machine, event);
            machine = next;
            for effect in effects {
                let counts = !matches!(effect, Effect::RunTool { .. });
                if let Some(event) = self.carry_out(id, engine, &mut local, effect) {
                    events.push_back(event);
                }
                if counts && self.stops_here(id, &mut local) {
                    return;
                }
            }
            if machine.ended() {
                return;
            }
        }
    }

    /// The run's next event, or none once nothing can send one, or once a
    /// test stopped the run as a quit would. While a call waits for your
    /// answer, an approval that sync brings from another device answers
    /// it too.
    fn next_event(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        local: &Local,
        receiver: &Receiver<Event>,
    ) -> Option<Event> {
        let mut waited = std::time::Duration::ZERO;
        loop {
            #[cfg(feature = "test-hooks")]
            if local.stopped.load(Ordering::SeqCst) {
                return None;
            }
            let tick = if local.asking.is_some() || cfg!(feature = "test-hooks") {
                TICK
            } else {
                // Nothing to look for: wait for the next event.
                match receiver.recv() {
                    Ok(event) => return Some(event),
                    Err(_) => return None,
                }
            };
            match receiver.recv_timeout(tick) {
                Ok(event) => return Some(event),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return None,
            }
            waited += tick;
            if let Some(call) = &local.asking
                && waited >= APPROVAL_LOOK
            {
                waited = std::time::Duration::ZERO;
                if self.approved_meanwhile(id, engine, call) {
                    self.answered(id, call);
                    return Some(Event::Approved(call.clone()));
                }
            }
        }
    }

    /// Whether an approval of yours now covers the call `call` of the run
    /// `id`, which asks.
    fn approved_meanwhile(&self, id: &str, engine: &WorkspaceEngine, call: &str) -> bool {
        let ask = lock(&self.state)
            .runs
            .get(id)
            .and_then(|run| run.asks.get(call).cloned());
        let Some(ask) = ask else {
            return false;
        };
        let approved = self.approved_elsewhere(engine, &ask);
        if approved {
            self.note_approved(id, &ask.reason);
        }
        approved
    }

    /// Count one more effect carried out, and whether a test stops the run
    /// here.
    fn stops_here(&self, id: &str, local: &mut Local) -> bool {
        local.effects += 1;
        #[cfg(feature = "test-hooks")]
        {
            let mut hooks = lock(&self.hooks);
            if hooks.stop == Some(RunStop::AfterEffects(local.effects)) {
                local.stopped.store(true, Ordering::SeqCst);
            }
            if local.stopped.load(Ordering::SeqCst) {
                hooks.stopped.push(id.to_owned());
            }
        }
        #[cfg(not(feature = "test-hooks"))]
        let _ = id;
        local.stopped.load(Ordering::SeqCst)
    }

    /// Whether a test stops the run's tool call at `point`, as a quit
    /// would. The run then writes nothing more.
    #[cfg_attr(
        not(feature = "test-hooks"),
        expect(unused_variables, reason = "only tests stop runs")
    )]
    fn stops_in_tool(&self, stopped: &AtomicBool, point: RunStopPoint) -> bool {
        #[cfg(feature = "test-hooks")]
        {
            let stop = lock(&self.hooks).stop;
            let here = match point {
                RunStopPoint::AfterTool => stop == Some(RunStop::AfterTool),
                RunStopPoint::BeforeResult => stop == Some(RunStop::BeforeResult),
            };
            if here {
                stopped.store(true, Ordering::SeqCst);
                lock(&self.hooks).stopped.push(String::new());
            }
        }
        stopped.load(Ordering::SeqCst)
    }

    fn carry_out(
        self: &Arc<Self>,
        id: &str,
        engine: &Arc<WorkspaceEngine>,
        local: &mut Local,
        effect: Effect,
    ) -> Option<Event> {
        match effect {
            Effect::Request { .. } => Some(self.request_step(id, engine, local)),
            Effect::AskApproval { call } => self.ask_approval(id, engine, local, &call),
            Effect::RunTool { call, key } => {
                self.start_tool(id, engine, local, &call, &key);
                None
            }
            Effect::Settle { call, key, why } => {
                let info = local.calls.get(&call)?.clone();
                let settled = unrun(why);
                let _writing = lock(&local.writes);
                // A call a quit left gets its line, by its key, settled.
                let keyed = matches!(why, Unrun::Finished | Unrun::Interrupted)
                    && info.reach == Reach::Changes;
                self.settle_call(
                    id,
                    engine,
                    &local.chat,
                    &info,
                    &settled,
                    keyed.then_some(key.as_str()),
                    &local.stopped,
                )
                .err()
                .map(|error| self.write_failed(id, &error))
            }
            Effect::Cancel => {
                self.cancel(id);
                None
            }
            Effect::End(ending) => {
                self.end_run(id, &ending);
                None
            }
            Effect::Release { step } => {
                // The record stays running, at its step, for the device
                // that takes the run up; this one lets it go.
                let _writing = lock(&local.writes);
                if let Err(error) = self.checkpoint(id, engine, step) {
                    tracing::warn!(code = %error.code, "a released run kept its old step");
                }
                lock(&self.state).runs.remove(id);
                self.changed();
                None
            }
        }
    }

    /// A write the run needed failed: the run fails with its code.
    fn write_failed(&self, id: &str, error: &CoreError) -> Event {
        tracing::warn!(code = %error.code, "an AI run's write failed");
        if let Some(run) = lock(&self.state).runs.get_mut(id) {
            run.failure = Some(failure_of(error));
        }
        Event::Failed(error_code(error))
    }

    /// Write `step` to the run's record.
    fn checkpoint(&self, id: &str, engine: &WorkspaceEngine, step: u32) -> Result<(), CoreError> {
        let has_record = lock(&self.state)
            .runs
            .get(id)
            .is_some_and(|run| run.record.is_some());
        if !has_record {
            return Ok(());
        }
        orbs::update_record(engine, id, &[("step", Value::from(step))], None)
    }

    /// Ask whether the call `call` may run, unless an approval of yours
    /// came meanwhile, as from another device.
    fn ask_approval(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        local: &mut Local,
        call: &str,
    ) -> Option<Event> {
        if self.approved_meanwhile(id, engine, call) {
            return Some(Event::Approved(call.to_owned()));
        }
        local.asking = Some(call.to_owned());
        {
            let mut state = lock(&self.state);
            let Some(run) = state.runs.get_mut(id) else {
                return Some(Event::Denied(call.to_owned()));
            };
            run.asking = Some(call.to_owned());
            run.status = AiRunStatus::WaitingForApproval;
            state.approvals.push_back(id.to_owned());
        }
        self.changed();
        self.redraw_run(id);
        None
    }

    /// Withdraw the question the run waits on, and stop its stream.
    fn cancel(&self, id: &str) {
        let operation = {
            let mut state = lock(&self.state);
            state.approvals.retain(|waiting| waiting != id);
            let Some(run) = state.runs.get_mut(id) else {
                return;
            };
            run.asking = None;
            if run.status == AiRunStatus::WaitingForApproval {
                run.status = AiRunStatus::Streaming;
            }
            run.operation.clone()
        };
        if let (Some(operation), Ok(store)) = (operation, self.store()) {
            let _ = store.cancel_stream(&operation);
        }
        self.changed();
    }

    /// Ask the provider for the run's next answer, summarizing the chat
    /// first when it no longer fits the provider's context window, then
    /// write the answer, how it ended and the calls it asked for.
    fn request_step(
        self: &Arc<Self>,
        id: &str,
        engine: &Arc<WorkspaceEngine>,
        local: &mut Local,
    ) -> Event {
        local.calls.clear();
        // A plain chat offers what the workspace offers now, such as the
        // web tools only while web search works.
        let plain = lock(&self.state)
            .runs
            .get(id)
            .is_some_and(|run| run.orb.is_none());
        let fresh = plain.then(|| self.plain_tools().ok()).flatten();
        let (chat, provider_id, tools) = {
            let mut state = lock(&self.state);
            let Some(run) = state.runs.get_mut(id) else {
                return Event::AnswerEnded(Ending::Cancelled);
            };
            if let Some(tools) = fresh {
                run.relies_on = tools::plugins_of(&tools);
                run.tools = tools;
            }
            run.status = AiRunStatus::Streaming;
            (run.chat.clone(), run.provider.clone(), run.tools.clone())
        };
        let (model, effort) = self.run_choice(id, &provider_id);
        let begun = (|| {
            let mut provider = self
                .provider(&provider_id)
                .map_err(|_| provider_missing())?;
            if let Some(model) = model {
                provider.model = model;
            }
            let read = engine.read_chat(&chat)?;
            let begun = engine.begin_chat_assistant(BeginChatAssistantInput {
                chat_id: chat.clone(),
                run_id: id.to_owned(),
                provider_id: provider.id.clone(),
                model_id: provider.model.clone(),
                expected_chat_revision: read.chat.revision,
            })?;
            Ok::<_, CoreError>((provider, begun.value.id, begun.revision))
        })();
        let (provider, message, revision) = match begun {
            Ok(begun) => begun,
            Err(error) => {
                tracing::warn!(code = %error.code, "an AI run failed");
                if let Some(run) = lock(&self.state).runs.get_mut(id) {
                    run.failure = Some(failure_of(&error));
                }
                return Event::AnswerEnded(Ending::Failed(error_code(&error)));
            }
        };
        if let Some(run) = lock(&self.state).runs.get_mut(id) {
            run.message = Some(message.clone());
            run.text.clear();
            run.tool_calls.clear();
            run.tool_messages.clear();
            run.targets.clear();
            run.asking = None;
        }
        self.redraw_run(id);
        let mut answer = Answer {
            chat,
            message,
            begun: revision,
            provider: provider.id.clone(),
            model: provider.model.clone(),
            effort,
            text: String::new(),
            calls: Vec::new(),
        };
        let ended = self
            .answer_steps(id, engine, &provider, &mut answer, &tools)
            .unwrap_or_else(|error| {
                if error.code == CANCELLED {
                    Ended::Cancelled
                } else {
                    Ended::Failed(Box::new(error))
                }
            });
        self.write_answer(id, engine, local, answer, ended)
    }

    /// Ask the provider for the answer the run `id` began, summarizing the
    /// chat first when it no longer fits.
    fn answer_steps(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        provider: &local_core::AiProviderConfig,
        answer: &mut Answer,
        tools: &[AiToolDefinition],
    ) -> Result<Ended, CoreError> {
        let (prompt, cache_after) = self.run_prompt(id, engine, &provider.model).messages(tools);
        let mut request = self.request(id, engine, &prompt, &answer.message)?;
        if self.too_long(&answer.chat, provider, &request) {
            if let Some(ended) = self.summarize(id, engine, provider, &prompt, &answer.chat)? {
                return Ok(ended);
            }
            request = self.request(id, engine, &prompt, &answer.message)?;
        }
        let request = history::attach_images(
            request,
            |call, name, content| self.run_image(id, engine, call, name, content),
            models::takes_images(&provider.kind, &provider.model),
        );
        let characters = history::characters(&request);
        let answers_tools = request.last().is_some_and(|message| message.role == "tool");
        let reasoning = answer.effort.and_then(|effort| {
            models::reasoning(
                &provider.kind,
                &provider.model,
                orbs::public_effort(effort),
                answers_tools,
            )
        });
        let Some(frames) = self.open_stream(
            id,
            provider,
            (request, reasoning, Some(cache_after)),
            Some(history::tools(tools)),
        )?
        else {
            return Ok(Ended::Cancelled);
        };
        let chat = answer.chat.clone();
        let mut text = String::new();
        let mut calls = Vec::new();
        let ended = self.take(
            id,
            &chat,
            frames,
            Some(characters),
            |delta| {
                text.push_str(delta);
                if let Some(run) = lock(&self.state).runs.get_mut(id) {
                    run.text.push_str(delta);
                }
                self.redraw_run(id);
            },
            |call| calls.push(call),
        );
        answer.text = text;
        answer.calls = calls;
        Ok(ended)
    }

    /// Write the answer with how it ended and, when it completed, each call
    /// it asked for, in progress. The answer reaches its file even when the
    /// run is gone, as after a switch to another workspace. A run a plugin
    /// it relied on left ends as interrupted.
    fn write_answer(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        local: &mut Local,
        answer: Answer,
        ended: Ended,
    ) -> Event {
        let interrupted = lock(&self.state)
            .runs
            .get(id)
            .is_some_and(|run| run.interrupted);
        let ended = match ended {
            Ended::Completed | Ended::Cancelled if interrupted => Ended::Interrupted,
            ended => ended,
        };
        let (status, error) = match &ended {
            Ended::Completed => (ChatMessageStatus::Completed, None),
            Ended::Cancelled => (ChatMessageStatus::Cancelled, None),
            Ended::Interrupted => (
                ChatMessageStatus::Interrupted,
                Some(PLUGIN_DISABLED.to_owned()),
            ),
            Ended::Failed(error) => (ChatMessageStatus::Failed, Some(error_code(error))),
        };
        let chat = answer.chat.clone();
        let calls = answer.calls.clone();
        let mut holder = None;
        let written =
            finish_answer(engine, id, &answer, status, error.as_deref()).and_then(|message| {
                holder = Some(message);
                if !matches!(ended, Ended::Completed) {
                    return Ok(HashMap::new());
                }
                let mut messages = HashMap::new();
                for call in &calls {
                    let read = engine.read_chat(&chat)?;
                    let begun = engine.begin_chat_tool_call(BeginChatToolCallInput {
                        chat_id: chat.clone(),
                        run_id: id.to_owned(),
                        tool_call_id: call.id.clone(),
                        tool_name: call.name.clone(),
                        content: call.arguments.clone(),
                        expected_chat_revision: read.chat.revision,
                    })?;
                    messages.insert(call.id.clone(), begun.value.id);
                }
                Ok(messages)
            });
        let (offered, names) = self.offered();
        // Each call's gate, from what the run's Orb may do and what its
        // chat holds now, before the run's state locks.
        let mut gates = HashMap::new();
        if matches!((&written, &ended), (Ok(_), Ended::Completed)) {
            let targets: Vec<(AiToolCall, Option<Target>)> = {
                let state = lock(&self.state);
                match state.runs.get(id) {
                    Some(run) => calls
                        .iter()
                        .map(|call| (call.clone(), target_of(run, call, &offered, &names)))
                        .collect(),
                    None => Vec::new(),
                }
            };
            let mut policy = self.policy(id, engine);
            for (call, target) in targets {
                if let Some(target) = target {
                    let ask = self.gate_call(engine, &mut policy, id, &target, &call);
                    gates.insert(call.id.clone(), ask);
                }
            }
        }
        let mut state = lock(&self.state);
        let run = state.runs.get_mut(id);
        let messages = match (written, &ended) {
            (Err(error), _) => {
                if let Some(run) = run {
                    run.failure = Some(failure_of(&error));
                    run.operation = None;
                }
                return Event::AnswerEnded(Ending::Failed(error_code(&error)));
            }
            (Ok(messages), Ended::Completed) => messages,
            (Ok(_), Ended::Cancelled) => return Event::AnswerEnded(Ending::Cancelled),
            (Ok(_), Ended::Interrupted) => {
                return Event::AnswerEnded(Ending::Interrupted(PLUGIN_DISABLED.to_owned()));
            }
            (Ok(_), Ended::Failed(error)) => {
                if let Some(run) = run {
                    run.failure = Some(failure_of(error));
                }
                return Event::AnswerEnded(Ending::Failed(error_code(error)));
            }
        };
        let Some(run) = run else {
            // The run went, as after a switch to another workspace: its
            // calls don't run.
            return Event::AnswerEnded(Ending::Cancelled);
        };
        if holder.is_some() {
            run.message = holder;
        }
        run.operation = None;
        run.asks.clear();
        let mut specs = Vec::new();
        for call in &calls {
            let target = target_of(run, call, &offered, &names);
            let ask = gates.remove(&call.id).flatten();
            if let Some(ask) = &ask {
                run.asks.insert(call.id.clone(), ask.clone());
            }
            let info = CallInfo {
                call: call.clone(),
                message: messages.get(&call.id).cloned(),
                reach: reach_of(target.as_ref()),
                target: target.clone(),
                asks: ask.is_some(),
            };
            specs.push(spec_of(&info));
            local.calls.insert(call.id.clone(), info);
            if let Some(target) = target {
                run.targets.insert(call.id.clone(), target);
            }
        }
        run.tool_calls = calls;
        run.tool_messages = messages;
        let durable = run.orb.is_some() && run.record.is_some();
        drop(state);
        local.answers += 1;
        if let Some(record) = lock(&self.state)
            .runs
            .get_mut(id)
            .and_then(|run| run.record.as_mut())
        {
            record.steps = local.answers;
        }
        // An Orb's run is taken up after a quit from its record's step: it
        // tells a call that never started from one that may have.
        if durable && let Err(error) = self.checkpoint(id, engine, local.answers) {
            tracing::warn!(code = %error.code, "a run record kept its old step");
        }
        Event::Answered(specs)
    }

    /// The tools of the plugins running in the open workspace, and each
    /// plugin's name.
    fn offered(&self) -> (Vec<crate::PluginTool>, HashMap<String, String>) {
        let toolbox = self.toolbox();
        let offered = toolbox
            .as_ref()
            .map(|toolbox| toolbox.tools())
            .unwrap_or_default();
        let names = offered
            .iter()
            .map(|tool| {
                let name = toolbox
                    .as_ref()
                    .and_then(|toolbox| toolbox.plugin_name(&tool.plugin_id))
                    .unwrap_or_else(|| tool.plugin_id.clone());
                (tool.plugin_id.clone(), name)
            })
            .collect();
        (offered, names)
    }

    /// Run the call `call` on a thread of its own: record its key once it
    /// returns when it may have changed something, write its result, and
    /// tell the run.
    fn start_tool(
        self: &Arc<Self>,
        id: &str,
        engine: &Arc<WorkspaceEngine>,
        local: &Local,
        call: &str,
        key: &str,
    ) {
        let Some(info) = local.calls.get(call).cloned() else {
            let _ = local.sender.send(Event::ToolDone(call.to_owned()));
            return;
        };
        let ai = self.clone();
        let run = id.to_owned();
        let engine = engine.clone();
        let chat = local.chat.clone();
        let writes = local.writes.clone();
        let sender = local.sender.clone();
        let stopped = local.stopped.clone();
        let key = key.to_owned();
        let started = std::thread::Builder::new()
            .name("ai-tool".to_owned())
            .spawn(move || {
                let changes = info.reach == Reach::Changes;
                if changes {
                    let _writing = lock(&writes);
                    if let Err(error) = ai.log_call(&run, &engine, &info.call, STARTED, &key) {
                        // Without the line, a run taken up later would run
                        // the call again: it doesn't run now.
                        let _ = sender.send(ai.write_failed(&run, &error));
                        let _ = sender.send(Event::ToolDone(info.call.id.clone()));
                        return;
                    }
                }
                ai.gate(&info.call.name);
                let settled = match &info.target {
                    Some(target) => ai.run_call(&run, target, &info.call),
                    None => tools::Settled::Failed {
                        code: tools::TOOL_NOT_FOUND,
                        message: "This chat offers no tool by this name.".to_owned(),
                    },
                };
                if changes && ai.stops_in_tool(&stopped, RunStopPoint::AfterTool) {
                    return;
                }
                let written = {
                    let _writing = lock(&writes);
                    ai.settle_call(
                        &run,
                        &engine,
                        &chat,
                        &info,
                        &settled,
                        changes.then_some(key.as_str()),
                        &stopped,
                    )
                };
                if stopped.load(Ordering::SeqCst) {
                    return;
                }
                if let Err(error) = written {
                    let _ = sender.send(ai.write_failed(&run, &error));
                }
                let _ = sender.send(Event::ToolDone(info.call.id.clone()));
            });
        if let Err(error) = started {
            tracing::warn!(%error, "an AI run's tool thread didn't start");
            let _ = local
                .sender
                .send(Event::Failed("provider_stream_incomplete".to_owned()));
            let _ = local.sender.send(Event::ToolDone(call.to_owned()));
        }
    }

    /// Let a test hold the tool call to `tool` before it runs.
    fn gate(&self, tool: &str) {
        #[cfg(feature = "test-hooks")]
        {
            let gate = lock(&self.hooks).gate.clone();
            if let Some(gate) = gate {
                gate(tool);
            }
        }
        #[cfg(not(feature = "test-hooks"))]
        let _ = tool;
    }

    /// Run `call` of the run `run` in the plugin `target` names. A plugin
    /// that stopped offering the tool meanwhile runs nothing. Noura's own
    /// tools run in the service.
    fn run_call(&self, run: &str, target: &Target, call: &AiToolCall) -> tools::Settled {
        if target.plugin == KERNEL_PLUGIN_ID {
            return self.kernel_call(run, &target.tool, call);
        }
        let Some(toolbox) = self.toolbox() else {
            return tools::Settled::Disabled;
        };
        let offered = toolbox.tools();
        if tools::find(&call.name, &offered).is_none() {
            return tools::Settled::Disabled;
        }
        let orb = lock(&self.state)
            .runs
            .get(run)
            .is_some_and(|known| known.orb.is_some());
        let answer = if orb {
            self.orb_plugin_call(run, || {
                toolbox.call(&target.plugin, &target.tool, &call.arguments)
            })
        } else {
            toolbox.call(&target.plugin, &target.tool, &call.arguments)
        };
        tools::Settled::of(answer)
    }

    /// Note how the call `info` ended in the run's record, by its `key`
    /// when it may have changed something, then write its result to the
    /// chat.
    #[expect(
        clippy::too_many_arguments,
        reason = "a call's settling names its run, its chat, the call, how it ended, its key and the test's stop"
    )]
    fn settle_call(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        chat: &str,
        info: &CallInfo,
        settled: &tools::Settled,
        key: Option<&str>,
        stopped: &AtomicBool,
    ) -> Result<(), CoreError> {
        let (status, error_code) = settled.status();
        let ended = match status {
            ChatMessageStatus::Completed => "completed",
            ChatMessageStatus::Failed => "failed",
            ChatMessageStatus::Interrupted => "interrupted",
            ChatMessageStatus::Cancelled => "cancelled",
            ChatMessageStatus::InProgress => "in progress",
        };
        match key {
            // The call's result in the chat still tells a run taken up
            // later that it ran, so a line that didn't reach the record
            // only warns.
            Some(key) => {
                if let Err(error) = self.log_call(id, engine, &info.call, ended, key) {
                    tracing::warn!(code = %error.code, "a run record missed a call's key");
                }
            }
            None => self.note_call(id, &info.call, ended),
        }
        if self.stops_in_tool(stopped, RunStopPoint::BeforeResult) {
            return Ok(());
        }
        write_result(
            engine,
            id,
            chat,
            &info.call,
            info.message.as_deref(),
            &settled.content(),
            status,
            error_code,
        )
    }

    /// Add a line for `call`, which ended as `ended`, to the run's record.
    fn note_call(&self, id: &str, call: &AiToolCall, ended: &str) {
        if let Some(record) = lock(&self.state)
            .runs
            .get_mut(id)
            .and_then(|run| run.record.as_mut())
        {
            record.tool_calls += 1;
            record.log.push(format!("- `{}` · {ended}", call.name));
        }
    }

    /// Set the line of the call `call` whose key is `key` in the run's
    /// record to `ended`: [`STARTED`] as it starts, then how it ended. An
    /// Orb's run writes the record now, so the line is on disk before the
    /// call runs or its result is written; a plain chat's run, which Noura
    /// never takes up after a quit, keeps it for the record's last write.
    fn log_call(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        ended: &str,
        key: &str,
    ) -> Result<(), CoreError> {
        let written = {
            let mut state = lock(&self.state);
            let Some(run) = state.runs.get_mut(id) else {
                return Ok(());
            };
            let durable = run.orb.is_some();
            let Some(record) = run.record.as_mut() else {
                return Ok(());
            };
            let line = format!("- `{}` · {ended} · key {key}", call.name);
            match record.log.iter_mut().find(|known| known.ends_with(key)) {
                Some(known) => *known = line,
                None => {
                    record.tool_calls += 1;
                    record.log.push(line);
                }
            }
            durable.then(|| (record.tool_calls, log_body(&record.log)))
        };
        let Some((count, body)) = written else {
            return Ok(());
        };
        orbs::update_record(
            engine,
            id,
            &[("tool_calls", Value::from(count))],
            Some(body),
        )
    }

    /// Show the run as ended with `ending`, and write how it ended to its
    /// record.
    fn end_run(&self, id: &str, ending: &Ending) {
        {
            let mut state = lock(&self.state);
            state.approvals.retain(|waiting| waiting != id);
            let Some(run) = state.runs.get_mut(id) else {
                return;
            };
            run.operation = None;
            run.asking = None;
            run.stop_requested = false;
            match ending {
                Ending::Completed => run.status = AiRunStatus::Completed,
                Ending::Cancelled => run.status = AiRunStatus::Cancelled,
                Ending::Failed(code) => {
                    run.status = AiRunStatus::Failed;
                    if run
                        .failure
                        .as_ref()
                        .is_none_or(|failure| &failure.code != code)
                    {
                        run.failure = Some(failure_of(&CoreError::validation(
                            code,
                            "The AI run stopped",
                            "ai_run",
                        )));
                    }
                }
                Ending::Waiting(code) => {
                    run.status = AiRunStatus::Interrupted;
                    run.failure = Some(failure_of(&CoreError::validation(
                        code,
                        "You denied 3 times",
                        "ai_run",
                    )));
                }
                Ending::Interrupted(code) => {
                    run.status = AiRunStatus::Interrupted;
                    run.failure = Some(if code == PLUGIN_DISABLED {
                        failure_of(&plugin_disabled())
                    } else {
                        failure_of(&CoreError::validation(
                            code,
                            "Noura stopped before the AI run finished",
                            "ai_run",
                        ))
                    });
                }
            }
        }
        self.settle_record(id);
        // Once and This run approvals end with the run.
        if let Ok(engine) = self.engine() {
            self.grants
                .tidy_call_approvals(&engine, id, self.system.now());
        }
        self.changed();
        self.redraw_run(id);
    }

    /// Write how the run `id` ended to its record, once it ended.
    pub(crate) fn settle_record(&self, id: &str) {
        let settled = {
            let mut state = lock(&self.state);
            let Some(run) = state.runs.get_mut(id) else {
                return;
            };
            let waits = run
                .failure
                .as_ref()
                .is_some_and(|failure| failure.code == machine::DENIED);
            let ended = match run.status {
                AiRunStatus::Completed => RunStatus::Succeeded,
                AiRunStatus::Failed => RunStatus::Failed,
                AiRunStatus::Cancelled => RunStatus::Cancelled,
                AiRunStatus::Interrupted if waits => RunStatus::Waiting,
                AiRunStatus::Interrupted => RunStatus::Interrupted,
                AiRunStatus::Streaming | AiRunStatus::WaitingForApproval => return,
            };
            let text = run.text.clone();
            let orb = run.orb.is_some();
            let failure = run.failure.as_ref().map(|failure| failure.code.clone());
            let Some(record) = run.record.as_mut() else {
                return;
            };
            if record.settling {
                return;
            }
            record.settling = true;
            (ended, text, orb, failure, record.clone())
        };
        let (ended, text, orb, failure, record) = settled;
        let quiet = orb && ended == RunStatus::Succeeded && orb::is_quiet(&text);
        let Ok(engine) = self.engine() else {
            return;
        };
        let finished = self.system.now().to_string();
        let error_code = match ended {
            RunStatus::Failed | RunStatus::Interrupted | RunStatus::Waiting => {
                Some(failure.unwrap_or_else(|| "ai_request_failed".to_owned()))
            }
            _ => None,
        };
        let changes = vec![
            ("status", Value::String(ended.as_str().to_owned())),
            ("error_code", error_code.map_or(Value::Null, Value::String)),
            ("tool_calls", Value::from(record.tool_calls)),
            ("quiet", Value::Bool(quiet)),
            ("step", Value::from(record.steps)),
            ("finished", Value::String(finished)),
        ];
        if let Err(error) = orbs::update_record(&engine, id, &changes, Some(log_body(&record.log)))
        {
            tracing::warn!(code = %error.code, "a run record kept its old status");
        }
        if let Some(record) = lock(&self.state)
            .runs
            .get_mut(id)
            .and_then(|run| run.record.as_mut())
        {
            record.settled = true;
        }
        self.changed();
    }

    /// Take up the Orb run `record` after a quit, from what its thread
    /// holds: answer again when the quit came between steps, settle the
    /// last answer's calls when it came during them, or end interrupted
    /// when a call that may have changed something left no key.
    pub(crate) fn take_up(
        self: &Arc<Self>,
        engine: &Arc<WorkspaceEngine>,
        record: &orb::OrbRun,
        messages: &[ChatMessage],
    ) -> Result<(), CoreError> {
        // An answer the quit cut off stays as it was, interrupted.
        for message in messages.iter().filter(|message| {
            message.run_id == record.id
                && message.kind == ChatMessageKind::Assistant
                && message.status == ChatMessageStatus::InProgress
        }) {
            let read = engine.read_chat(&record.chat_id)?;
            engine.finish_chat_assistant(FinishChatAssistantInput {
                chat_id: record.chat_id.clone(),
                message_id: message.id.clone(),
                content: message.content.clone(),
                status: ChatMessageStatus::Interrupted,
                error_code: None,
                expected_chat_revision: read.chat.revision,
                expected_message_revision: message.revision.clone(),
            })?;
        }
        let answers: Vec<usize> = messages
            .iter()
            .enumerate()
            .filter(|(_, message)| {
                message.run_id == record.id
                    && message.kind == ChatMessageKind::Assistant
                    && message.status == ChatMessageStatus::Completed
            })
            .map(|(index, _)| index)
            .collect();
        let step = record
            .step
            .max(u32::try_from(answers.len()).unwrap_or(u32::MAX));
        let (offered, names) = self.offered();
        let mut listed = Vec::new();
        {
            let state = lock(&self.state);
            let Some(run) = state.runs.get(&record.id) else {
                return Ok(());
            };
            let after = answers.last().map_or(messages.len(), |last| last + 1);
            for message in &messages[after.min(messages.len())..] {
                if message.run_id != record.id || message.kind != ChatMessageKind::ToolCall {
                    continue;
                }
                let Some(call_id) = message.tool_call_id.clone() else {
                    continue;
                };
                let call = AiToolCall {
                    id: call_id,
                    name: message.tool_name.clone().unwrap_or_default(),
                    arguments: message.content.clone(),
                };
                let target = target_of(run, &call, &offered, &names);
                listed.push((call, message.id.clone(), target));
            }
        }
        // A call that never ran goes through its gate again: it asks
        // unless an approval of yours, from any device, covers it.
        let mut policy = self.policy(&record.id, engine);
        let mut seeds = Vec::new();
        let mut found = Vec::new();
        let mut asks = HashMap::new();
        for (call, message, target) in listed {
            let ask = target
                .as_ref()
                .and_then(|target| self.gate_call(engine, &mut policy, &record.id, target, &call));
            let call_id = call.id.clone();
            let info = CallInfo {
                call,
                message: Some(message),
                reach: reach_of(target.as_ref()),
                target,
                asks: ask.is_some(),
            };
            if let Some(ask) = ask {
                asks.insert(call_id.clone(), ask);
            }
            let settled = messages.iter().any(|result| {
                result.kind == ChatMessageKind::ToolResult
                    && result.run_id == record.id
                    && result.tool_call_id.as_deref() == Some(call_id.as_str())
                    && result.status == ChatMessageStatus::Completed
            });
            let key = orb::call_key(&record.id, step, &call_id);
            let line = record.log.lines().find(|line| line.ends_with(&key));
            let state = match line {
                _ if settled => Found::Settled,
                Some(line) if line.contains(&format!(" · {STARTED} · ")) => Found::Unsettled,
                Some(_) => Found::Recorded,
                // The record took this step before any of its calls
                // started, and a call that may change something notes
                // its start: none did. A record behind the chat, as
                // one from before Noura kept steps, can't tell.
                None if record.step >= step => Found::NotStarted,
                None => Found::Unsettled,
            };
            found.push((spec_of(&info), state));
            seeds.push(CallInfoSeed(info));
        }
        if let Some(run) = lock(&self.state).runs.get_mut(&record.id) {
            run.asks = asks;
        }
        let denials = denials_in_a_row(&record.id, messages);
        let machine = RunState::resumed(&record.id, step, LIMITS, found).with_denials(denials);
        self.drive(&record.id, engine.clone(), Some((machine, seeds)));
        Ok(())
    }
}

/// How many of the run `run`'s last calls in a row you denied, as its
/// chat holds their results.
fn denials_in_a_row(run: &str, messages: &[ChatMessage]) -> u32 {
    let denied = tools::Settled::Denied.content();
    let mut count = 0;
    for message in messages.iter().rev() {
        if message.run_id != run || message.kind != ChatMessageKind::ToolResult {
            continue;
        }
        if message.content != denied {
            break;
        }
        count += 1;
    }
    count
}

/// How long a run waits for its next event before it looks again.
const TICK: std::time::Duration = std::time::Duration::from_millis(50);

/// How often a run that waits for your answer looks for an approval from
/// another device.
const APPROVAL_LOOK: std::time::Duration = std::time::Duration::from_millis(500);

/// The line of a call that may change something, from its start until it
/// ends.
const STARTED: &str = "started";

/// The points of a tool call where a test may stop its run.
#[derive(Clone, Copy)]
enum RunStopPoint {
    AfterTool,
    BeforeResult,
}

/// One call a resumed run's thread holds, for its driver.
pub(crate) struct CallInfoSeed(CallInfo);

/// The result a call gets without running, for `why`.
fn unrun(why: Unrun) -> tools::Settled {
    match why {
        Unrun::Denied => tools::Settled::Denied,
        Unrun::Missing => tools::Settled::Failed {
            code: tools::TOOL_NOT_FOUND,
            message: "This chat offers no tool by this name.".to_owned(),
        },
        Unrun::Disabled => tools::Settled::Disabled,
        Unrun::Interrupted => tools::Settled::Interrupted,
        Unrun::Finished => tools::Settled::Finished,
    }
}

/// The registered tool `call` names, when `run` offers it: one of Noura's
/// own, or a tool of a plugin on in the workspace among `offered`, named
/// as `names` says. A call names no tool unless the run offered it to the
/// model, whatever else the workspace's plugins register.
fn target_of(
    run: &Run,
    call: &AiToolCall,
    offered: &[crate::PluginTool],
    names: &HashMap<String, String>,
) -> Option<Target> {
    let offered_tool = run.tools.iter().find(|tool| tool.name == call.name)?;
    if let Some((plugin, name)) = tools::split(&offered_tool.name)
        && plugin == KERNEL_PLUGIN_ID
    {
        return Some(Target {
            plugin: plugin.to_owned(),
            plugin_name: "Noura".to_owned(),
            tool: name.to_owned(),
            read_only: notes::is_note_tool(name) || orbs::is_web_tool(name),
            effect: None,
        });
    }
    tools::find(&call.name, offered).map(|tool| Target {
        plugin: tool.plugin_id.clone(),
        plugin_name: names
            .get(&tool.plugin_id)
            .cloned()
            .unwrap_or_else(|| tool.plugin_id.clone()),
        tool: tool.name.clone(),
        read_only: tool.read_only,
        effect: tool.effect,
    })
}

/// What a call to `target` may touch: only Noura's note tools surely stay
/// on this device and change nothing.
fn reach_of(target: Option<&Target>) -> Reach {
    match target {
        Some(target) if target.plugin == KERNEL_PLUGIN_ID && notes::is_note_tool(&target.tool) => {
            Reach::Reads
        }
        // A call to no tool runs nothing.
        None => Reach::Reads,
        Some(_) => Reach::Changes,
    }
}

/// The machine's view of the call `info`.
fn spec_of(info: &CallInfo) -> CallSpec {
    let read_only = info.target.as_ref().is_some_and(|target| target.read_only);
    CallSpec {
        id: info.call.id.clone(),
        read_only,
        reach: info.reach,
        gate: match &info.target {
            None => Gate::Missing,
            Some(_) if info.asks => Gate::Asks,
            Some(_) => Gate::Runs,
        },
    }
}

/// A run record's body: one line per tool call.
fn log_body(log: &[String]) -> String {
    let mut body = log.join("\n");
    if !body.is_empty() {
        body.push('\n');
    }
    body
}
