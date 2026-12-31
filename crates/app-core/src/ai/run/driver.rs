//! The desktop driver of the step machine: one thread per run carries out
//! each effect [`super::machine::advance`] returns, and feeds back the
//! event it led to. Requests stream on the run's thread; tool calls run on
//! threads of their own, so calls that only read run side by side; your
//! answers, Stop and a plugin that goes arrive on the run's channel.
//!
//! Every effect ends with its bytes on disk before the next one starts:
//! a request writes the answer, each of its calls and the run record's
//! step, a tool call its result, and the end the record's status. A call
//! that may change something writes a line with its idempotency key to
//! the run record before it starts, `started`, and again once it returns,
//! `completed` or `failed`, before its result; while it runs, each file
//! it changes lands in the record's activity log first (see
//! `local_core`'s run scope). A run taken up after a quit, an Orb's or a
//! plain chat's, runs a call with no line, writes the result of one whose
//! line says it ended, and ends interrupted at one that only started, so
//! no call ever runs twice.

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
use workspace_format::{
    orb::{self, RunStatus},
    run_log::{CallLine, LogLine, RunLog, STARTED},
};

use super::machine::{
    self, CallSpec, Effect, Ending, Event, Found, Gate, PLUGIN_DISABLED, Reach, RunState, Spent,
    Unrun,
};
use super::{circles, gates};
use crate::ai::{
    Ai, Answer, CANCELLED, Ended, Heard, Record, Run, Target, compact, copy, error_code,
    failure_of, files, finish_answer, history, incomplete, lock, models, notes, orbs,
    plugin_disabled, plugin_tools, provider_missing, tools, write_result,
};
use orbs::triggers::RECORD_TRIES;

/// What the run's thread knows of one of the last answer's calls.
#[derive(Clone)]
struct CallInfo {
    call: AiToolCall,
    /// The answer's step number, for the run record's untrusted entries.
    step: u32,
    /// Its tool-call message.
    message: Option<String>,
    target: Option<Target>,
    reach: Reach,
    /// Its class is consequential.
    consequential: bool,
    /// It waits for your answer before it runs.
    asks: bool,
    /// Its Orb waits for review, so it doesn't run.
    review: bool,
}

impl CallInfo {
    /// The call as it runs: a plugin's tool under its own name, when the
    /// model called it through `mcp_call`.
    fn shown(&self) -> AiToolCall {
        match &self.target {
            Some(target) => plugin_tools::inner(target, &self.call).into_owned(),
            None => self.call.clone(),
        }
    }
}

/// What the run's thread keeps beside the machine.
struct Local {
    chat: String,
    calls: HashMap<String, CallInfo>,
    /// The chat's lock, held while a result or the record is written, so
    /// calls that finish together, and you, write one at a time.
    writes: Arc<Mutex<()>>,
    sender: Sender<Event>,
    /// How many answers the run's chat holds.
    answers: u32,
    /// Noura goes on with a run that began earlier.
    taken_up: bool,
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
    /// tool name. What it changes in the workspace counts as the call's.
    pub(crate) gate: Option<ToolGate>,
    /// Called after `gate`, with the call's arguments as JSON, which tell two
    /// calls to one tool apart.
    pub(crate) call_gate: Option<ToolGate>,
    /// Called on each tool call's thread once it returns, before Noura
    /// writes anything about how it ended.
    pub(crate) answered: Option<ToolGate>,
    /// Called once you allowed a call, with its ID, before Noura saves the
    /// approval.
    pub(crate) saving: Option<ToolGate>,
    /// Called on the thread that finds files for `@`: with what's typed
    /// before it looks, and with `found` before it hands them over.
    pub(crate) mention_search: Option<ToolGate>,
    /// The `ai` calls each plugin made that start work, by plugin.
    pub(crate) starts: HashMap<String, Vec<String>>,
    /// The runs a test stopped as a quit would.
    pub(crate) stopped: Vec<String>,
    /// Runs leave a stop that another device wrote to their records for
    /// later, so a test can look at the record first.
    pub(crate) hold_remote_stops: bool,
    /// Noura looks at the runs a quit left as each Orb's run starts, right
    /// after its record is on disk.
    pub(crate) check_as_runs_start: bool,
    /// The Orbs' runner makes no full check by itself.
    pub(crate) hold_orb_checks: bool,
    /// An approval sheet no run asked for, which shows until you answer
    /// it.
    pub(crate) shown: Option<crate::AiToolPrompt>,
}

impl Ai {
    /// The tools a plain chat's run offers: Noura's core tools (`read`,
    /// `write`, `edit`, `ask`, plus `list`/`search` on mobile), `bash` and
    /// `bash_poll` on desktop, the web tools while web search works, and
    /// the browser tools when Browser is turned on.
    pub(crate) fn plain_tools(&self) -> Result<Vec<AiToolDefinition>, ServiceError> {
        let mut tools = self.workspace_tools()?;
        tools.push(super::super::proposals::definition());
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        tools.push(super::super::plugin_builds::definition());
        if self.web_ready() {
            tools.extend(orbs::web_tools());
        }
        // The default Orb runs commands (ADR 0011).
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        tools.extend(super::super::commands::definitions());
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        if self.default_orb_browser() {
            tools.extend(super::super::browser::definitions());
        }
        let has_bash = tools.iter().any(|tool| tool.name == "bash");
        if !has_bash && (!self.mcp.allowed_ids(None).is_empty() || self.any_plugin_tool(None)) {
            tools.extend(super::super::mcp::definitions());
        }
        Ok(tools)
    }

    /// Write the record of the plain chat run `id` beside `chat`, titled
    /// `title` when your message started it.
    pub(crate) fn write_plain_record(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        chat: &str,
        title: Option<String>,
    ) -> Result<(), CoreError> {
        let path = engine.read_chat(chat)?.chat.relative_path;
        let turn = self.turn_number(chat);
        let date = self
            .system
            .now()
            .to_zoned(self.system.time_zone())
            .date()
            .to_string();
        let record = orb::run_path(&path, &date, id);
        engine.create_object_checked_with_id(
            id,
            local_core::CreateObjectInput {
                object_type: orb::ORB_RUN_TYPE.to_owned(),
                title: String::new(),
                body: String::new(),
                relative_path: Some(record.clone()),
                properties: orbs::record_properties(&[
                    ("orb_id", Value::String(orb::DEFAULT_ORB_ID.to_owned())),
                    ("chat_id", Value::String(chat.to_owned())),
                    ("title", title.map_or(Value::Null, Value::String)),
                    ("started_by", Value::String("you".to_owned())),
                    (
                        "status",
                        Value::String(RunStatus::Running.as_str().to_owned()),
                    ),
                    ("executor", self.executor_value()),
                    ("epoch", Value::from(0)),
                    ("step_epochs", Value::from(Vec::<u64>::new())),
                    ("turn", turn.map_or(Value::Null, Value::from)),
                ]),
            },
            &orb::orb_registry(),
        )?;
        if let Some(run) = lock(&self.state).runs.get_mut(id) {
            run.record = Some(Record {
                path: Some(record),
                turn,
                ..Record::default()
            });
        }
        Ok(())
    }

    /// Put the plain chat run `id`, which a quit left in `chat`, in the
    /// service's runs to take up, asking `provider`, with what its
    /// `record` holds.
    pub(in crate::ai) fn add_plain_run(
        &self,
        id: &str,
        chat: &str,
        provider: &str,
        tools: Vec<AiToolDefinition>,
        record: Record,
    ) {
        let mut run = Run::new(id, orbs::CHAT_PLUGIN, chat, provider, true, tools);
        run.record = Some(record);
        lock(&self.state).runs.insert(id.to_owned(), run);
    }

    /// The provider a plain chat's run `run`, which a quit left, asks
    /// again: the one its last answer asked while you still have it on,
    /// otherwise the default Orb's, otherwise your first.
    pub(crate) fn plain_provider(
        &self,
        messages: &[ChatMessage],
        run: &str,
    ) -> Result<String, ServiceError> {
        let asked = messages
            .iter()
            .rev()
            .filter(|message| message.run_id == run && message.kind == ChatMessageKind::Assistant)
            .find_map(|message| message.provider_id.clone());
        let default = lock(&self.default_orb).current().provider.clone();
        let providers = self.providers()?;
        [asked, default]
            .into_iter()
            .flatten()
            .find(|chosen| providers.iter().any(|provider| &provider.id == chosen))
            .or_else(|| providers.first().map(|provider| provider.id.clone()))
            .ok_or_else(|| ServiceError::NotFound("provider".to_owned()))
    }

    /// Where the run `id`'s record was last, when it has one.
    pub(in crate::ai) fn record_path(&self, id: &str) -> Option<Option<String>> {
        lock(&self.state)
            .runs
            .get(id)
            .and_then(|run| run.record.as_ref())
            .map(|record| record.path.clone())
    }

    /// Note where the run `id`'s record is now.
    pub(in crate::ai) fn record_moved(&self, id: &str, path: String) {
        // The footer of the run's answer reads what the record says now.
        lock(&self.answers).forget(id);
        if let Some(record) = lock(&self.state)
            .runs
            .get_mut(id)
            .and_then(|run| run.record.as_mut())
        {
            record.path = Some(path);
        }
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
        let (chat, limits) = {
            let mut state = lock(&self.state);
            let Some(run) = state.runs.get_mut(id) else {
                return;
            };
            run.events = Some(sender.clone());
            (run.chat.clone(), run.limits)
        };
        let taken_up = resumed.is_some();
        let (machine, seeds) = resumed.unwrap_or_else(|| (RunState::new(id, limits), Vec::new()));
        let writes = self.chat_writes(&chat);
        let mut local = Local {
            chat,
            calls: HashMap::new(),
            writes,
            sender,
            answers: machine.step(),
            taken_up,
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
        // An Orb's run in a workspace that syncs takes its lease first;
        // one another device holds stays with that device (§34).
        if !self.may_drive(id) {
            lock(&self.state).runs.remove(id);
            self.changed();
            return;
        }
        if let Some(run) = lock(&self.state).runs.get_mut(id) {
            run.let_go = false;
        }
        let held = self.lease_epoch(id).unwrap_or(0);
        self.set_run_epoch(id, held);
        if let Err(error) = self.checkpoint(id, engine, machine.step(), None) {
            tracing::warn!(code = %error.code, "a run couldn't write its lease epoch");
            if error.code == "lease_lost" {
                lock(&self.state).runs.remove(id);
                self.changed();
                return;
            }
        }
        if !self.waits_its_turn(id, engine, &local) {
            return;
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        self.start_run_archives(
            id,
            u64::try_from(self.system.now().as_second()).unwrap_or(0),
        );
        // Stopped while it waited, or left without a message, it asks the
        // model nothing.
        let unasked = local.taken_up && machine.step() == 0;
        let first =
            if self.stopping(id) || (unasked && self.has_no_message(id, engine, &local.chat)) {
                Event::Stop
            } else {
                Event::Start
            };
        let mut events = VecDeque::from([first]);
        let mut stopped = false;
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
            stopped |= matches!(event, Event::Stop);
            let event = if !stopped && !machine.ended() && self.stop_requested_on_disk(id, engine) {
                // Once, and before what happened: a run that stops still
                // needs to hear that its answer or its call ended.
                stopped = true;
                events.push_front(event);
                Event::Stop
            } else {
                event
            };
            // The machine counts the time between events, and what each
            // request used.
            let (ticked, _) = machine::advance(machine, Event::Tick(self.clock(id)));
            let (next, effects) = machine::advance(ticked, event);
            machine = next;
            #[cfg(feature = "test-hooks")]
            if let Some(run) = lock(&self.state).runs.get_mut(id) {
                run.live_machine = Some(machine.clone());
            }
            self.note_spent(id, machine.spent());
            for effect in effects {
                let counts = !matches!(effect, Effect::RunTool { .. });
                let request = matches!(effect, Effect::Request { .. });
                let event = self.carry_out(id, engine, &mut local, effect);
                if request {
                    events.push_back(Event::Used(self.take_usage(id)));
                }
                if let Some(event) = event {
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

    /// Wait for the turn of the run `id`'s chat, when it doesn't have it
    /// yet, as one taken up again, or until you stop it. False when the run
    /// went meanwhile.
    fn waits_its_turn(&self, id: &str, engine: &Arc<WorkspaceEngine>, local: &Local) -> bool {
        let gone = || {
            self.orb_signal.stopped()
                || local.stopped.load(Ordering::SeqCst)
                || !lock(&self.state).runs.contains_key(id)
        };
        let mut tries = 0;
        while !self.stopping(id)
            && !self.stop_requested_on_disk(id, engine)
            && self.take_turn(engine, &local.chat) == super::turns::Turn::Elsewhere
        {
            self.rest_before_look(tries, || gone() || self.stopping(id));
            if gone() {
                return false;
            }
            tries += 1;
        }
        true
    }

    /// Whether the run `id`, which a quit or another device left before it
    /// asked anything, has no message to answer in `chat`: its own waits and
    /// has its answer from another device, or another run took it.
    fn has_no_message(&self, id: &str, engine: &WorkspaceEngine, chat: &str) -> bool {
        let took = engine.read_chat(chat).map(|read| {
            let mut messages = read.messages.iter();
            messages.any(|message| message.run_id == id && !message.pending())
        });
        // A chat that can't be read ends the run at its request.
        matches!(took, Ok(false))
            && matches!(self.give_pending(id, engine, chat, true), Ok(given) if given.is_empty())
    }

    /// Whether you stopped the run `id`.
    fn stopping(&self, id: &str) -> bool {
        lock(&self.state)
            .runs
            .get(id)
            .is_some_and(|run| run.stopping)
    }

    /// The time on the system's clock, in milliseconds, less the time the
    /// run's calls waited inside for your answers, which its time budget
    /// doesn't count.
    fn clock(&self, id: &str) -> u64 {
        let paused = lock(&self.state)
            .runs
            .get(id)
            .map_or(0, |run| run.paused_millis);
        u64::try_from(self.system.now().as_millisecond())
            .unwrap_or(0)
            .saturating_sub(paused)
    }

    /// Keep what the run spent beside its record, which writes it.
    fn note_spent(&self, id: &str, spent: Spent) {
        if let Some(record) = lock(&self.state)
            .runs
            .get_mut(id)
            .and_then(|run| run.record.as_mut())
        {
            record.spent = spent;
        }
    }

    /// What the run's requests used since the machine last heard.
    fn take_usage(&self, id: &str) -> machine::Usage {
        lock(&self.state)
            .runs
            .get_mut(id)
            .map(|run| std::mem::take(&mut run.usage))
            .unwrap_or_default()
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
        // In a workspace that syncs, another device can ask for a stop.
        let poll_remote = self.leases_run(id) || self.executor_value().is_string();
        loop {
            #[cfg(feature = "test-hooks")]
            if local.stopped.load(Ordering::SeqCst) {
                return None;
            }
            let tick = if local.asking.is_some() || poll_remote || cfg!(feature = "test-hooks") {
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
            if waited >= APPROVAL_LOOK {
                waited = std::time::Duration::ZERO;
                if self.stop_requested_on_disk(id, engine) {
                    if let Some(call) = &local.asking {
                        self.clear_pending_ask(engine, id, call);
                    }
                    let _ = self.stop(id);
                    return Some(Event::Stop);
                }
                if let Some(call) = &local.asking
                    && let Some(allowed) = self.decision_meanwhile(id, engine, call)
                {
                    self.answered(id, call);
                    self.clear_pending_ask(engine, id, call);
                    return Some(if allowed {
                        Event::Approved(call.clone())
                    } else {
                        Event::Denied(call.clone())
                    });
                }
            }
        }
    }

    /// Whether a signed call approval or denial now covers the call `call`
    /// of the run `id`, which asks.
    fn decision_meanwhile(&self, id: &str, engine: &WorkspaceEngine, call: &str) -> Option<bool> {
        let ask = lock(&self.state)
            .runs
            .get(id)
            .and_then(|run| run.asks.get(call).cloned())?;
        let decision = self.decision_elsewhere(engine, &ask);
        if decision == Some(true) {
            self.note_approved(id, &ask.reason);
        }
        decision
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
            Effect::Request { .. } => {
                let answered = self.request_step(id, engine, local);
                // Another device took the chat's turn, which cut the
                // answer off.
                let lost = matches!(answered, Event::AnswerEnded(Ending::Cancelled))
                    && self.taken_over(id);
                Some(if lost {
                    Event::AnswerEnded(Ending::Interrupted(super::turns::TAKEN_OVER.to_owned()))
                } else {
                    answered
                })
            }
            Effect::AskApproval { call } => self.ask_approval(id, engine, local, &call),
            Effect::RunTool { call, key } => {
                // A step boundary: an Orb's browser older than the
                // manifest's floor restarts on the newest build first.
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                self.upgrade_browser_if_below_floor(id);
                self.start_tool(id, engine, local, &call, &key);
                None
            }
            Effect::Settle { call, key, why } => {
                let info = local.calls.get(&call)?.clone();
                let settled = match why {
                    Unrun::Missing => self.missing(&info.call.name),
                    Unrun::MaybeRan => tools::Settled::MaybeRan(key.clone()),
                    why => unrun(why),
                };
                let _writing = lock(&local.writes);
                // A call a quit left gets its line, by its key, settled.
                let keyed = matches!(why, Unrun::Finished | Unrun::Interrupted | Unrun::MaybeRan)
                    && matches!(info.reach, Reach::Changes | Reach::Keyed);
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
                self.follow_up(id, &ending);
                None
            }
            Effect::Release { step } => {
                // The record stays running, at its step, for the device
                // that takes the run up; a device that still holds its
                // lease writes the boundary checkpoint before letting it go.
                let _writing = lock(&local.writes);
                if let Err(error) = self.checkpoint(id, engine, step, None) {
                    tracing::warn!(code = %error.code, "a released run kept its old step");
                }
                self.drop_lease(id);
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                self.leave_commands(id);
                {
                    let mut state = lock(&self.state);
                    state.runs.remove(id);
                    state.stop_waiting(id);
                }
                // The device that takes the run up takes its chat's turn.
                self.end_turn(&local.chat);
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

    /// Write `step`, the epoch that wrote it, the turn the run has and what
    /// it spent to the run's record. This is the driver's one checkpoint function: it
    /// writes only while this device holds the run's lease at the record's
    /// epoch, and refuses with `lease_lost` otherwise.
    pub(crate) fn checkpoint(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        step: u32,
        usage: Option<machine::Usage>,
    ) -> Result<(), CoreError> {
        let Some(hint) = self.record_path(id) else {
            return Ok(());
        };
        let (recorded_epoch, mut spent, mut step_epochs, turn, chat) = {
            let state = lock(&self.state);
            let Some((run, record)) = state
                .runs
                .get(id)
                .and_then(|run| Some((run, run.record.as_ref()?)))
            else {
                return Ok(());
            };
            (
                record.epoch,
                record.spent,
                record.step_epochs.clone(),
                record.turn,
                run.chat.clone(),
            )
        };
        let turn = self.turn_number(&chat).or(turn);
        let epoch = self.fenced_epoch(id, recorded_epoch)?;
        if let Some(usage) = usage {
            spent.input_tokens += usage.input_tokens;
            spent.output_tokens += usage.output_tokens;
        }
        if step > 0 {
            let index = step as usize - 1;
            if step_epochs.len() <= index {
                step_epochs.resize(index + 1, 0);
            }
            if step_epochs[index] == 0 {
                step_epochs[index] = epoch;
            }
        }
        let calls = lock(&self.state)
            .runs
            .get(id)
            .and_then(|run| run.record.as_ref())
            .map_or(0, |record| record.tool_calls);
        let written = engine.update_run_record(id, hint.as_deref(), |record| {
            record.properties.extend(orbs::record_properties(&[
                ("epoch", Value::from(epoch)),
                (
                    "step_epochs",
                    Value::from(
                        step_epochs
                            .iter()
                            .copied()
                            .map(Value::from)
                            .collect::<Vec<_>>(),
                    ),
                ),
                ("turn", turn.map_or(Value::Null, Value::from)),
                ("step", Value::from(step)),
                ("tool_calls", Value::from(calls)),
                ("input_tokens", Value::from(spent.input_tokens)),
                ("output_tokens", Value::from(spent.output_tokens)),
                ("seconds", Value::from(spent.millis / 1000)),
            ]));
        })?;
        if let Some(record) = lock(&self.state)
            .runs
            .get_mut(id)
            .and_then(|run| run.record.as_mut())
        {
            record.epoch = epoch;
            record.steps = step;
            record.step_epochs = step_epochs;
            record.turn = turn;
            record.path = Some(written.relative_path.clone());
        }
        self.record_moved(id, written.relative_path);
        Ok(())
    }

    /// The epoch this device may write the run `id`'s record at, given the
    /// epoch its record carries, or `lease_lost` when it no longer holds
    /// the lease at that epoch.
    fn fenced_epoch(&self, id: &str, recorded: u64) -> Result<u64, CoreError> {
        if !self.leases_run(id) || !self.lease_site_present() {
            return Ok(recorded);
        }
        if let Some(held) = self.lease_epoch(id) {
            if recorded != 0 && recorded != held {
                return Err(CoreError::validation(
                    "lease_lost",
                    "This device no longer holds this run's lease.",
                    "run_checkpoint",
                ));
            }
            Ok(held)
        } else if recorded == 0 && self.lease_owed_take(id) {
            Ok(0)
        } else {
            Err(CoreError::validation(
                "lease_lost",
                "This device no longer holds this run's lease.",
                "run_checkpoint",
            ))
        }
    }

    /// Ask whether the call `call` may run, unless an approval or denial of
    /// yours came meanwhile, as from another device.
    fn ask_approval(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        local: &mut Local,
        call: &str,
    ) -> Option<Event> {
        if let Some(allowed) = self.decision_meanwhile(id, engine, call) {
            self.clear_pending_ask(engine, id, call);
            return Some(if allowed {
                Event::Approved(call.to_owned())
            } else {
                Event::Denied(call.to_owned())
            });
        }
        local.asking = Some(call.to_owned());
        let ask = {
            let state = lock(&self.state);
            let Some(run) = state.runs.get(id) else {
                return Some(Event::Denied(call.to_owned()));
            };
            run.asks.get(call).cloned()
        };
        if let Some(ask) = &ask {
            // Persist before publishing to waiting lists so observers and
            // remote clients see the ask file immediately once notified.
            self.persist_pending_ask(engine, id, call, ask);
        }
        let present = {
            let mut state = lock(&self.state);
            if let Some(run) = state.runs.get_mut(id) {
                run.ask(call);
                state.wait_for_you(id);
                true
            } else {
                false
            }
        };
        if !present {
            self.clear_pending_ask(engine, id, call);
            return Some(Event::Denied(call.to_owned()));
        }
        self.changed();
        self.redraw_run(id);
        None
    }

    /// Withdraw the questions the run waits on, and stop its stream.
    fn cancel(&self, id: &str) {
        let operation = {
            let mut state = lock(&self.state);
            state.approvals.retain(|waiting| waiting != id);
            let Some(run) = state.runs.get_mut(id) else {
                return;
            };
            run.unask_all();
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
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        self.archive_step_began(id);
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
            // A command that runs on may ask you while the model answers.
            if run.asking.is_none() {
                run.status = AiRunStatus::Streaming;
            }
            (run.chat.clone(), run.provider.clone(), run.tools.clone())
        };
        if !self.keeps_turn(engine, id, &chat) {
            return Event::AnswerEnded(Ending::Interrupted(super::turns::TAKEN_OVER.to_owned()));
        }
        let (model, effort) = self.run_choice(id, &provider_id);
        let begun = (|| {
            let mut provider = self
                .provider(&provider_id)
                .map_err(|_| provider_missing())?;
            if let Some(model) = model {
                provider.model = model;
            }
            // The prompt's files load before the answer begins, so the
            // chat shows them above it.
            let (prompt, fresh) = self.run_prompt(id, engine, &provider.model);
            // Every call of the answer before has its result: what you sent
            // meanwhile goes here, after them.
            self.give_pending(id, engine, &chat, true)?;
            if fresh {
                self.take_prompt(engine, id, &prompt)?;
            }
            // A folder may have become restricted since the chat read it.
            if engine.may_restrict() {
                self.take_restricted(engine, id, &engine.sources_of_chat(&chat)?)?;
            }
            let _writing = lock(&local.writes);
            if fresh {
                self.note_instructions(id, engine, &chat, &prompt.project)?;
                if let Err(error) = self.note_prompt_taint(id, engine, &prompt) {
                    tracing::warn!(code = %error.code, "a run record missed its prompt taint");
                }
            }
            let read = engine.read_chat(&chat)?;
            let begun = engine.begin_chat_assistant(BeginChatAssistantInput {
                chat_id: chat.clone(),
                run_id: id.to_owned(),
                provider_id: provider.id.clone(),
                model_id: provider.model.clone(),
                epoch: Some(self.run_epoch(id)),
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
            epoch: self.run_epoch(id),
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
        let event = self.write_answer(id, engine, local, answer, ended);
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        self.archive_after_step(id);
        event
    }

    /// Between steps, writes a base archive when the run changed 20 MB or
    /// 10 minutes passed since the last one, while the run waits on the
    /// model or between its calls.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    fn archive_after_step(&self, id: &str) {
        // Plain chats keep no scratch folder or lease, so they archive
        // nothing.
        let is_orb = lock(&self.state)
            .runs
            .get(id)
            .is_some_and(|run| run.orb.is_some());
        if !is_orb {
            return;
        }
        let now = u64::try_from(self.system.now().as_second()).unwrap_or(0);
        let Ok(folders) = orb_runtime::RunFolders::create(&self.app_data, id) else {
            return;
        };
        let base = self.base_archive_index(id);
        let changed = orb_runtime::archive::changed_bytes(folders.scratch(), base.as_ref(), &[]);
        let _ = self.write_base_archive(id, now, changed);
    }

    /// Before summarizing a long Orb thread, run one silent flush turn so
    /// the Orb can persist unwritten durable facts into its own `Memory.md`.
    /// Guarded by `memory_flushed` and `memory_flushing` so a flush never loops.
    fn maybe_flush_memory(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        provider: &local_core::AiProviderConfig,
        prompt: &[local_core::AiTransportMessage],
        tools: &[AiToolDefinition],
    ) {
        let (chat, orb_job, can_write) = {
            let mut state = lock(&self.state);
            let Some(run) = state.runs.get_mut(id) else {
                return;
            };
            if run.memory_flushed || run.memory_flushing || run.orb.is_none() {
                return;
            }
            let can_write = tools
                .iter()
                .any(|tool| matches!(tool.name.as_str(), "edit" | "write"));
            if !can_write {
                return;
            }
            run.memory_flushed = true;
            run.memory_flushing = true;
            (run.chat.clone(), run.orb.clone(), can_write)
        };
        let _ = can_write;
        let _clear = ClearFlushing { ai: self, id };
        let Some(orb_job) = orb_job else {
            return;
        };
        let Ok(orb) = orbs::read(engine, &orb_job.orb_id) else {
            return;
        };
        let Some(memory_path) = orbs::memory_path(engine, &orb) else {
            return;
        };
        if orbs::memory_elsewhere(engine, &orb).is_some() {
            return;
        }
        // Only flush when the run has not ingested untrusted content.
        if self.policy(id, engine).context.tainted {
            return;
        }
        let Ok((_, messages)) = self.run_messages(id, engine) else {
            return;
        };
        let flush_tools: Vec<AiToolDefinition> = tools
            .iter()
            .filter(|tool| matches!(tool.name.as_str(), "read" | "edit" | "write"))
            .cloned()
            .collect();
        let mut flush_req = prompt.to_vec();
        flush_req.extend(super::super::history::conversation(&messages, "", Some(id)));
        flush_req.push(super::super::history::text(
            "user",
            &format!(
                "Pre-compaction memory flush: save any unwritten durable facts or preferences to `{memory_path}` using `edit` or `write`. If nothing needs saving, answer HEARTBEAT_OK."
            ),
        ));
        let offered = history::tools(&flush_tools);
        let Ok(Some(frames)) =
            self.open_stream(id, provider, (flush_req, None, Some(0)), Some(offered))
        else {
            return;
        };
        let mut calls = Vec::new();
        let _ = self.take(id, &chat, frames, None, |heard| {
            if let Heard::Call(call) = heard {
                calls.push(call);
            }
        });
        // Memory that may quote a restricted folder stays here, as the
        // thread does.
        let restricted = self.run_sources(engine, id);
        if let Err(error) = engine.keep_file_here(&memory_path, &restricted) {
            tracing::warn!(code = %error.code, "a memory flush wrote nothing: no mark");
            return;
        }
        for call in calls {
            if !matches!(call.name.as_str(), "edit" | "write") {
                continue;
            }
            let Ok(args) = serde_json::from_str::<Value>(&call.arguments) else {
                continue;
            };
            let target = args
                .get("path")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or_default();
            if target != memory_path {
                continue;
            }
            // Read the current revision so edit/write succeeds cleanly on own Memory.md.
            let mut flush_messages = messages.clone();
            if let Ok(read) = engine.read_raw_markdown(&memory_path) {
                flush_messages.push(ChatMessage {
                    id: "flush-read".to_owned(),
                    relative_path: String::new(),
                    revision: String::new(),
                    chat_id: chat.clone(),
                    run_id: id.to_owned(),
                    kind: ChatMessageKind::ToolResult,
                    status: ChatMessageStatus::Completed,
                    content_type: "application/json".to_owned(),
                    provider_id: None,
                    model_id: None,
                    tool_call_id: Some("flush-read".to_owned()),
                    tool_name: Some("read".to_owned()),
                    error_code: None,
                    summarizes_through_message_id: None,
                    epoch: None,
                    created: String::new(),
                    updated: String::new(),
                    properties: std::collections::BTreeMap::new(),
                    content: serde_json::json!({
                        "path": memory_path,
                        "revision": read.revision,
                    })
                    .to_string(),
                });
            }
            let allowed = |_: &str| false;
            let writer = super::super::files::Writer::Orb {
                orb: &orb,
                allowed: &allowed,
            };
            let _ = super::super::files::call(engine, &writer, &flush_messages, &call.name, &args);
        }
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
        let (prompt, cache_after) = self
            .run_prompt(id, engine, &provider.model)
            .0
            .messages(tools);
        // The older part of the chat becomes a summary while the request
        // doesn't fit, in the middle of a turn too.
        let mut limit = compact::limit(self.window(provider, None));
        let offered = history::tools(tools);
        let takes_images = models::takes_images(
            &self.model_list(),
            &provider.kind,
            provider.endpoint.as_deref(),
            &provider.model,
        );
        let mut request = self.request(id, engine, &prompt, &answer.message, takes_images)?;
        // Only a chat that seems too long asks the model's server how much
        // it holds. Less than Noura assumed changes nothing: the prompt and
        // the tools would hardly fit.
        if self.too_long(&answer.chat, &request, &offered, limit)
            && let Some(reported) = self.reported_window(id, provider)
        {
            limit = limit.max(compact::limit(self.window(provider, Some(reported))));
        }
        for _ in 0..compact::MAX_PASSES {
            if !self.too_long(&answer.chat, &request, &offered, limit) {
                break;
            }
            self.maybe_flush_memory(id, engine, provider, &prompt, tools);
            match self.summarize(id, engine, provider, &prompt, limit)? {
                Ok(true) => {
                    request = self.request(id, engine, &prompt, &answer.message, takes_images)?;
                }
                Ok(false) => break,
                Err(ended) => return Ok(ended),
            }
        }
        let request = history::attach_images(
            request,
            |call, name, content| self.run_image(id, engine, call, name, content),
            takes_images,
        );
        let answers_tools = request.last().is_some_and(|message| message.role == "tool");
        // The plan goes last, so the model reads it after everything else,
        // as Manus recites its `todo.md`. Noura reads the file for each
        // request, so your edit to it shows in the next one.
        let mut request = request;
        if let Some(plan) = plan_message(engine, &answer.chat) {
            request.push(plan);
        }
        let circles = circles::of(id, &self.run_messages(id, engine)?.1);
        if let Some(notice) = circles.notice() {
            tracing::info!(run = id, ?circles, "a run repeats its calls");
            request.push(history::text("user", notice));
        }
        let characters = history::characters(&request);
        let (reasoning, _) =
            models::asks(&self.model_list(), provider, answer.effort, answers_tools);
        let Some(frames) = self.open_stream(
            id,
            provider,
            (request, reasoning, Some(cache_after)),
            Some(offered),
        )?
        else {
            return Ok(Ended::Cancelled);
        };
        let chat = answer.chat.clone();
        let message = answer.message.clone();
        let asked = std::time::Instant::now();
        let mut text = String::new();
        let mut calls = Vec::new();
        let ended = self.take(id, &chat, frames, Some(characters), |heard| match heard {
            Heard::Thought(delta) => {
                lock(&self.state).thinking.push(&message, asked, delta);
                self.redraw_run(id);
            }
            Heard::Text(delta) => {
                text.push_str(delta);
                let mut state = lock(&self.state);
                state.thinking.settle(&message);
                if let Some(run) = state.runs.get_mut(id) {
                    run.text.push_str(delta);
                }
                drop(state);
                self.redraw_run(id);
            }
            Heard::Call(call) => calls.push(call),
        });
        lock(&self.state).thinking.settle(&message);
        self.key_answered(provider, &ended);
        // The answer the run was asked to end with: whatever it still
        // calls doesn't run.
        if circles == circles::Circles::TooMany && !calls.is_empty() {
            calls.clear();
            if text.trim().is_empty() {
                text = self
                    .lang()
                    .pick(
                        "I kept getting the same result, so I stopped here.",
                        "J'obtenais toujours le même résultat, alors je me suis arrêté ici.",
                        "Obtenía siempre el mismo resultado, así que me detuve aquí.",
                    )
                    .to_owned();
            }
        }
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
        let writing = lock(&local.writes);
        // A call can name a restricted file before it reads it.
        let written = self
            .take_calls(engine, id, &calls)
            .and_then(|()| finish_answer(engine, id, &answer, status, error.as_deref()))
            .and_then(|message| {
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
                        epoch: Some(self.run_epoch(id)),
                        expected_chat_revision: read.chat.revision,
                    })?;
                    messages.insert(call.id.clone(), begun.value.id);
                }
                Ok(messages)
            });
        drop(writing);
        let (offered, names) = self.offered(id, engine);
        // Each call's gate, from what the run's Orb may do and what its
        // chat holds now, before the run's state locks.
        let mut gates = HashMap::new();
        let mut review = false;
        if matches!((&written, &ended), (Ok(_), Ended::Completed)) && !calls.is_empty() {
            review = self.needs_review(id, engine);
        }
        if matches!((&written, &ended), (Ok(_), Ended::Completed)) && !review {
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
                    let consequential = self.call_is_consequential(engine, &policy, &target, &call);
                    let ask = self.gate_call(engine, &mut policy, id, &target, &call);
                    gates.insert(call.id.clone(), (ask, consequential));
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
        let call_step = local.answers + 1;
        for call in &calls {
            let target = target_of(run, call, &offered, &names);
            let (ask, consequential) = gates.remove(&call.id).unwrap_or((None, false));
            if let Some(ask) = &ask {
                run.asks.insert(call.id.clone(), ask.clone());
            }
            let reach = reach_of(target.as_ref(), &call.arguments);
            let info = CallInfo {
                call: call.clone(),
                step: call_step,
                message: messages.get(&call.id).cloned(),
                reach,
                consequential: consequential
                    || (reach == Reach::Changes
                        && target.as_ref().is_some_and(target_is_consequential)),
                target: target.clone(),
                asks: ask.is_some(),
                review,
            };
            specs.push(spec_of(&info));
            local.calls.insert(call.id.clone(), info);
            if let Some(target) = target {
                run.targets.insert(call.id.clone(), target);
            }
        }
        run.tool_calls = calls;
        run.tool_messages = messages;
        let usage = run.usage;
        drop(state);
        local.answers += 1;
        if let Some(record) = lock(&self.state)
            .runs
            .get_mut(id)
            .and_then(|run| run.record.as_mut())
        {
            record.steps = local.answers;
        }
        // A run is taken up after a quit from its record's step: it tells
        // a call that never started from one that may have.
        if let Err(error) = self.checkpoint(id, engine, local.answers, Some(usage)) {
            tracing::warn!(code = %error.code, "a run record kept its old step");
        }
        Event::Answered(specs)
    }

    /// Write which `AGENTS.md` files the run `id` loaded to its chat, as
    /// a completed call of [`INSTRUCTIONS_TOOL`] and its result, so the
    /// chat can show them. Nothing goes to the chat when the run loaded
    /// none, or when the chat already holds the run's list, as for a run
    /// Noura took up after a quit. Requests leave the pair out.
    fn note_instructions(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        chat: &str,
        loaded: &crate::ai::agents_md::Loaded,
    ) -> Result<(), CoreError> {
        if loaded.is_empty() {
            return Ok(());
        }
        let read = engine.read_chat(chat)?;
        if read.messages.iter().any(|message| {
            message.run_id == id && message.tool_name.as_deref() == Some(INSTRUCTIONS_TOOL)
        }) {
            return Ok(());
        }
        let files: Vec<Value> = loaded
            .files
            .iter()
            .map(|file| {
                let mut shown = serde_json::json!({ "path": file.path });
                if loaded.cut.contains(&file.path) {
                    shown["cut"] = Value::Bool(true);
                }
                shown
            })
            .collect();
        let call = AiToolCall {
            id: INSTRUCTIONS_CALL.to_owned(),
            name: INSTRUCTIONS_TOOL.to_owned(),
            arguments: "{}".to_owned(),
        };
        let begun = engine.begin_chat_tool_call(BeginChatToolCallInput {
            chat_id: chat.to_owned(),
            run_id: id.to_owned(),
            tool_call_id: call.id.clone(),
            tool_name: call.name.clone(),
            content: call.arguments.clone(),
            epoch: Some(self.run_epoch(id)),
            expected_chat_revision: read.chat.revision,
        })?;
        write_result(
            engine,
            id,
            chat,
            &call,
            Some(&begun.value.id),
            &serde_json::json!({ "loaded": files, "dropped": loaded.dropped }).to_string(),
            ChatMessageStatus::Completed,
            None,
            self.run_epoch(id),
        )
    }

    /// The plugin tools the run `run` may use now, and the name of each
    /// tool's plugin.
    fn offered(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
    ) -> (Vec<crate::PluginTool>, HashMap<String, String>) {
        let offered = self.plugin_tools(engine, self.orb_of_run(run).as_deref());
        let names = self.plugin_names(&offered);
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
                let changes = matches!(info.reach, Reach::Changes | Reach::Keyed);
                let shown = info.shown();
                if changes {
                    let _writing = lock(&writes);
                    if let Err(error) = ai.log_call(&run, &engine, &shown, STARTED, Some(&key)) {
                        // Without the line, a run taken up later would run
                        // the call again: it doesn't run now.
                        let _ = sender.send(ai.write_failed(&run, &error));
                        let _ = sender.send(Event::ToolDone(info.call.id.clone()));
                        return;
                    }
                }
                // Each file the call changes lands in the record's activity
                // log, with a copy of what it replaced, before the change.
                let scope = match ai.record_path(&run) {
                    Some(hint) => engine.open_run_scope(&run, &key, hint.as_deref()).map(Some),
                    None => Ok(None),
                };
                let scope = match scope {
                    Ok(scope) => scope,
                    // Without its record, a change couldn't be logged: a
                    // call that may change something doesn't run.
                    Err(error) if changes => {
                        let _ = sender.send(ai.write_failed(&run, &error));
                        let _ = sender.send(Event::ToolDone(info.call.id.clone()));
                        return;
                    }
                    Err(_) => None,
                };
                if scope.is_some() {
                    ai.hold_writes(&engine, &run, info.target.as_ref(), &info.call.arguments);
                }
                let plugin = info
                    .target
                    .as_ref()
                    .filter(|target| target.plugin != plugin_host::KERNEL_PLUGIN_ID)
                    .map(|target| copy::PluginWords {
                        plugin_name: &target.plugin_name,
                        tool: &target.tool,
                        words: target.words.as_ref(),
                    });
                let doing = ai
                    .browser_step(&run, &shown.name, &shown.arguments, false)
                    .or_else(|| {
                        copy::doing_in(&shown.name, &shown.arguments, plugin.as_ref(), ai.lang())
                    });
                if let Some(words) = doing {
                    ai.set_step(&run, words);
                }
                ai.gate(&info.call.name, &info.call.arguments);
                // A call that leaves the workspace waits while the run's
                // lease is stale, so a holder cut off from the server
                // sends nothing another device may send too (§34).
                // You may have pressed Stop by then, or another device may
                // have taken the run: no call of any kind starts.
                let sends = info.target.as_ref().is_some_and(leaves_the_workspace);
                let starts = if sends {
                    ai.wait_to_send(&run, || !stopped.load(Ordering::SeqCst))
                } else {
                    ai.run_works(&run)
                };
                let target_keyed = info
                    .target
                    .as_ref()
                    .is_some_and(|target| target_is_keyed(target, &info.call.arguments));
                let settled = match &info.target {
                    Some(_) if !starts => tools::Settled::Interrupted,
                    Some(target) => ai.run_call(
                        &run,
                        target,
                        &info.call,
                        target_keyed.then_some(key.as_str()),
                    ),
                    None => ai.missing(&info.call.name),
                };
                drop(scope);
                ai.tool_returned(&info.call.name);
                if changes && ai.stops_in_tool(&stopped, RunStopPoint::AfterTool) {
                    return;
                }
                // The quit cut the call off, its server's too: the next launch
                // takes the run up from here.
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                if match settled {
                    tools::Settled::Interrupted => true,
                    tools::Settled::Failed { .. } | tools::Settled::Refused { .. } => {
                        crate::ai::mcp::is_mcp_tool(&info.call.name)
                    }
                    _ => false,
                } && ai.is_quitting()
                    && !ai.stopping(&run)
                {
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
                let result = settled.content();
                let done = ai
                    .browser_step(&run, &shown.name, &shown.arguments, true)
                    .or_else(|| {
                        copy::done_in(
                            &shown.name,
                            &shown.arguments,
                            Some(&result),
                            plugin.as_ref(),
                            ai.lang(),
                        )
                    });
                if let Some(words) = done {
                    ai.set_step(&run, words);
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

    /// Whether the run `id` belongs to an Orb whose file now asks for more
    /// than a grant of yours allows (ADR 0009), as after another member
    /// widened it while the run went. None of the step's calls run then.
    fn needs_review(&self, id: &str, engine: &WorkspaceEngine) -> bool {
        let orb_id = lock(&self.state)
            .runs
            .get(id)
            .and_then(|run| run.orb.as_ref().map(|job| job.orb_id.clone()));
        let Some(orb_id) = orb_id else {
            return false;
        };
        match orbs::read(engine, &orb_id) {
            Ok(orb) => !self.orb_granted(engine, &orb),
            Err(_) => true,
        }
    }

    /// Let a test hold the tool call to `tool` with `arguments` before it
    /// runs.
    pub(in crate::ai) fn gate(&self, tool: &str, arguments: &str) {
        #[cfg(feature = "test-hooks")]
        {
            let hooks = lock(&self.hooks);
            let (gate, call_gate) = (hooks.gate.clone(), hooks.call_gate.clone());
            drop(hooks);
            if let Some(gate) = gate {
                gate(tool);
            }
            if let Some(gate) = call_gate {
                gate(arguments);
            }
        }
        #[cfg(not(feature = "test-hooks"))]
        let _ = (tool, arguments);
    }

    /// Let a test look at the workspace once the tool call to `tool`
    /// returned.
    fn tool_returned(&self, tool: &str) {
        #[cfg(feature = "test-hooks")]
        {
            let answered = lock(&self.hooks).answered.clone();
            if let Some(answered) = answered {
                answered(tool);
            }
        }
        #[cfg(not(feature = "test-hooks"))]
        let _ = tool;
    }

    /// Run `call` of the run `run` in the plugin `target` names. A plugin
    /// that stopped offering the tool meanwhile runs nothing. Noura's own
    /// tools run in the service. What it read counts before its answer
    /// goes anywhere.
    pub(in crate::ai) fn run_call(
        &self,
        run: &str,
        target: &Target,
        call: &AiToolCall,
        key: Option<&str>,
    ) -> tools::Settled {
        let settled = self.carry_out_call(run, target, call, key);
        self.take_answer(run, target, call, settled)
    }

    fn carry_out_call(
        &self,
        run: &str,
        target: &Target,
        call: &AiToolCall,
        key: Option<&str>,
    ) -> tools::Settled {
        if target.plugin == KERNEL_PLUGIN_ID {
            return self.kernel_call(run, &target.tool, call);
        }
        let (Some(toolbox), Ok(engine)) = (self.toolbox(), self.engine()) else {
            return tools::Settled::Disabled;
        };
        let call = &*plugin_tools::inner(target, call);
        let offered = self.plugin_tools(&engine, self.orb_of_run(run).as_deref());
        if tools::find(&call.name, &offered).is_none() {
            return tools::Settled::Disabled;
        }
        let orb = lock(&self.state)
            .runs
            .get(run)
            .is_some_and(|known| known.orb.is_some());
        let answer = if orb {
            self.orb_plugin_call(run, || {
                toolbox.call(&target.plugin, &target.tool, &call.arguments, key)
            })
        } else {
            toolbox.call(&target.plugin, &target.tool, &call.arguments, key)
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
        // The call's result in the chat still tells a run taken up later
        // that it ran, so a line that didn't reach the record only warns.
        if let Err(error) = self.log_call(id, engine, &info.shown(), ended, key) {
            tracing::warn!(code = %error.code, "a run record missed a call's line");
        }
        if self.stops_in_tool(stopped, RunStopPoint::BeforeResult) {
            return Ok(());
        }
        let content = settled.content();
        let (content, labelled) = self.label_settled(engine, id, info, settled, &content);
        let _ = labelled;
        write_result(
            engine,
            id,
            chat,
            &info.call,
            info.message.as_deref(),
            &content,
            status,
            error_code,
            self.run_epoch(id),
        )
    }

    /// Add the Rule of Two's label to a tool result, and write its
    /// untrusted entry to the run record before the result lands.
    fn label_settled(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        info: &CallInfo,
        settled: &tools::Settled,
        content: &str,
    ) -> (String, Option<String>) {
        let Some(target) = &info.target else {
            return (content.to_owned(), None);
        };
        // A denial, a held call or a stopped one is the kernel's word, not
        // content a tool returned.
        if matches!(
            settled,
            tools::Settled::Denied
                | tools::Settled::Held
                | tools::Settled::Disabled
                | tools::Settled::Interrupted
                | tools::Settled::Finished
        ) {
            return (content.to_owned(), None);
        }
        let answered = matches!(settled, tools::Settled::Answered(_));
        let (label, source) = if target.plugin != KERNEL_PLUGIN_ID {
            let label = if target.plugin == "mcp" {
                "mcp"
            } else {
                "plugin"
            };
            (Some(label.to_owned()), target.plugin_name.clone())
        } else {
            let name = target.tool.as_str();
            match name {
                "web_search" => (Some("web".to_owned()), "web_search".to_owned()),
                // The names and descriptions that a search finds are the
                // server's own words too. The call noted its server and
                // tool in the record already.
                "mcp_call" | "mcp_search"
                    if !plugin_tools::says_nothing_new(&info.call.arguments, content) =>
                {
                    (Some("mcp".to_owned()), name.to_owned())
                }
                "web_fetch" => {
                    let source = serde_json::from_str::<Value>(content)
                        .ok()
                        .and_then(|value| {
                            value.get("url").and_then(Value::as_str).map(str::to_owned)
                        })
                        .or_else(|| {
                            serde_json::from_str::<Value>(&info.call.arguments)
                                .ok()
                                .and_then(|value| {
                                    value.get("url").and_then(Value::as_str).map(str::to_owned)
                                })
                        })
                        .unwrap_or_else(|| "web_fetch".to_owned());
                    (Some("web".to_owned()), source)
                }
                "install_plugin" => match settled {
                    tools::Settled::Failed {
                        code: tools::PLUGIN_FAILED,
                        ..
                    } => (Some("plugin".to_owned()), "a plugin".to_owned()),
                    // A page of the trial may show what a site answered.
                    _ if super::super::plugin_builds::shows_a_site(content) => {
                        (Some("plugin".to_owned()), "a plugin".to_owned())
                    }
                    _ => (None, String::new()),
                },
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                tool if crate::ai::browser::is_browser_tool(tool) => {
                    let source = serde_json::from_str::<Value>(content)
                        .ok()
                        .and_then(|value| {
                            value.get("url").and_then(Value::as_str).map(str::to_owned)
                        })
                        .unwrap_or_else(|| tool.to_owned());
                    (Some("browser".to_owned()), source)
                }
                "bash" | "bash_poll" => match gates::result_label(content) {
                    Some(label) => (Some(label), "bash".to_owned()),
                    None => (None, String::new()),
                },
                "read" if answered => {
                    let path = serde_json::from_str::<Value>(content)
                        .ok()
                        .and_then(|value| {
                            value.get("path").and_then(Value::as_str).map(str::to_owned)
                        })
                        .or_else(|| {
                            serde_json::from_str::<Value>(&info.call.arguments)
                                .ok()
                                .and_then(|value| {
                                    value.get("path").and_then(Value::as_str).map(str::to_owned)
                                })
                        });
                    path.map(|path| (self.read_label(&path), path))
                        .unwrap_or((None, String::new()))
                }
                "search" | "list" if answered => {
                    let result: Value = serde_json::from_str(content).unwrap_or(Value::Null);
                    let key = if name == "search" {
                        "results"
                    } else {
                        "entries"
                    };
                    let paths: Vec<String> = result
                        .get(key)
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|entry| {
                            entry.get("path").and_then(Value::as_str).map(str::to_owned)
                        })
                        .collect();
                    let Some(workspace) = self.workspace() else {
                        return (content.to_owned(), None);
                    };
                    let member = paths.iter().find(|path| {
                        !matches!(workspace.last_author(path), crate::authorship::Author::You)
                    });
                    if let Some(path) = member {
                        (Some("member".to_owned()), path.clone())
                    } else if let Some(path) = paths.iter().find(|path| workspace.is_download(path))
                    {
                        (Some("download".to_owned()), path.clone())
                    } else {
                        (None, String::new())
                    }
                }
                _ => (None, String::new()),
            }
        };
        let Some(label) = label else {
            return (content.to_owned(), None);
        };
        // Commands already label their own result; keep one field.
        let labelled = if gates::result_label(content).as_deref() == Some(label.as_str()) {
            content.to_owned()
        } else {
            gates::label_result(content, &label)
        };
        if let Err(error) = self.take_untrusted(
            run,
            engine,
            workspace_format::orb::UntrustedEntry {
                step: info.step,
                label: label.clone(),
                source,
            },
        ) {
            tracing::warn!(code = %error.code, "a run record missed an untrusted entry");
        }
        (labelled, Some(label))
    }

    /// The label of what the file at `path` holds for a run that takes it
    /// in: `member` when another member last edited it, or may have,
    /// `download` when a run downloaded it or you attached it to a chat
    /// from outside the workspace, and none when it's yours.
    pub(in crate::ai) fn read_label(&self, path: &str) -> Option<String> {
        let workspace = self.workspace()?;
        match workspace.last_author(path) {
            crate::authorship::Author::You => {
                let outside = workspace.engine().chat_holding(path).is_some();
                (outside || workspace.is_download(path)).then(|| "download".to_owned())
            }
            crate::authorship::Author::Member(_) | crate::authorship::Author::Unknown => {
                Some("member".to_owned())
            }
        }
    }

    /// Note in the record of the run `run` that it takes in the untrusted
    /// content `entry` names. A fresh taint makes the command proxy ask
    /// each host again; a later untrusted source doesn't undo approvals
    /// given under taint.
    pub(in crate::ai) fn take_untrusted(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        entry: workspace_format::orb::UntrustedEntry,
    ) -> Result<(), CoreError> {
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let already_tainted = self.policy(run, engine).context.tainted;
        let noted = self.note_untrusted(run, engine, entry);
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        if !already_tainted {
            self.taint_run_commands(run);
        }
        noted
    }

    /// Write the line of the call `call` to the run's record, `ended` as
    /// it ended or [`STARTED`] as it starts. A call that may change
    /// something names its `key`, and its line changes in place once it
    /// ends; any other call adds its line once it ends. The line is on
    /// disk before the call runs or its result is written.
    pub(in crate::ai) fn log_call(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        call: &AiToolCall,
        ended: &str,
        key: Option<&str>,
    ) -> Result<(), CoreError> {
        let Some(hint) = self.record_path(id) else {
            return Ok(());
        };
        let mut calls = 0;
        let written = engine.update_run_record(id, hint.as_deref(), |record| {
            let mut log = RunLog::parse(&record.body);
            let line = CallLine {
                tool: call.name.clone(),
                ended: ended.to_owned(),
                key: key.map(str::to_owned),
            };
            if key.is_some() {
                log.set_call(line);
            } else {
                log.lines.push(LogLine::Call(line));
            }
            calls = u32::try_from(log.calls()).unwrap_or(u32::MAX);
            record.body = log.serialize();
            record
                .properties
                .insert("tool_calls".to_owned(), Value::from(calls));
        })?;
        if let Some(record) = lock(&self.state)
            .runs
            .get_mut(id)
            .and_then(|run| run.record.as_mut())
        {
            record.tool_calls = calls;
            record.path = Some(written.relative_path);
        }
        Ok(())
    }

    /// Show the run as ended with `ending`, and write how it ended to its
    /// record.
    fn end_run(&self, id: &str, ending: &Ending) {
        // Its browser's network pass closes and its commands stop; a run
        // that only waits keeps its stage.
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        {
            self.end_browser(id);
            self.end_commands(id, matches!(ending, Ending::Waiting(_)));
        }
        let lang = self.lang();
        {
            let mut state = lock(&self.state);
            state.approvals.retain(|waiting| waiting != id);
            let Some(run) = state.runs.get_mut(id) else {
                return;
            };
            run.operation = None;
            run.unask_all();
            run.stop_requested = false;
            run.ending = true;
            match ending {
                Ending::Waiting(limit) => {
                    // The `ai` interface has no waiting run: it reads as
                    // interrupted, with a failure that says which budget
                    // it reached.
                    run.status = AiRunStatus::Interrupted;
                    run.waiting = Some(*limit);
                    let budgets = run.record.as_ref().map_or(1, |record| record.spent.budgets);
                    run.failure = Some(plugin_host::AiFailure {
                        code: super::budgets::failure_code(*limit),
                        message: super::budgets::limit_line(*limit, &run.limits, budgets, lang),
                    });
                }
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
                Ending::Interrupted(code) => {
                    run.status = AiRunStatus::Interrupted;
                    run.failure = Some(if code == PLUGIN_DISABLED {
                        failure_of(&plugin_disabled())
                    } else if code == machine::REVIEW {
                        failure_of(&CoreError::validation(
                            code,
                            "This Orb waits for review",
                            "ai_run",
                        ))
                    } else if code == super::lease::LEASE_FORKED {
                        failure_of(&CoreError::validation(
                            code,
                            "Two devices ran this at once",
                            "ai_run",
                        ))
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
        // Once and This run approvals end with the run, before its record
        // says it ended: a quit between the two leaves a run that reads as
        // interrupted and asks again, not approvals that outlive it.
        if let Ok(engine) = self.engine() {
            self.grants
                .tidy_call_approvals(&engine, id, self.system.now());
        }
        // The delta archive carries the run's last scratch changes, if a
        // base exists, before the lease closes.
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        self.write_delta_archive(id);
        let quiet = matches!(ending, Ending::Completed) && self.finished_quiet(id);
        self.settle_record(id);
        self.end_lease(id, ending);
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        self.forget_run_archives(id);
        if matches!(ending, Ending::Waiting(machine::Limit::Question)) {
            self.note_question(id);
        } else if matches!(ending, Ending::Completed) && !quiet {
            self.note_finished_unread(id);
        }
        self.changed();
        self.redraw_run(id);
        let chat = lock(&self.state).runs.get(id).map(|run| run.chat.clone());
        if let Some(chat) = chat.filter(|_| !matches!(ending, Ending::Interrupted(_))) {
            self.mark_answered(id, &chat);
        }
        self.end_turn_of(id);
    }

    /// Whether the run `id` finished quietly (an autonomous Orb run that
    /// answered nothing of yours and found nothing new).
    fn finished_quiet(&self, id: &str) -> bool {
        let check = {
            let state = lock(&self.state);
            state.runs.get(id).map(|run| {
                let orb = run.orb.is_some();
                let answered = run.written.iter().any(|mine| mine.given().is_some());
                (orb, answered, run.text.clone())
            })
        };
        let Some((orb, answered, text)) = check else {
            return false;
        };
        orb && !answered && orb::is_quiet(&text) && !self.installed_a_plugin(id)
    }

    /// Mark the run's chat or Orb as finished unread unless it is open now,
    /// recording the first visible assistant message ID of this run so the
    /// conversation can place the `——— Unread ———` divider above it.
    fn note_finished_unread(&self, id: &str) {
        let info = {
            let state = lock(&self.state);
            state.runs.get(id).map(|run| {
                let (page, target_id) = match &run.orb {
                    Some(orb) if orb.orb_id != orb::DEFAULT_ORB_ID => {
                        (crate::rail::ORBS_PAGE, orb.orb_id.clone())
                    }
                    _ => (crate::rail::CHAT_PAGE, run.chat.clone()),
                };
                (page, target_id, run.chat.clone(), run.message.clone())
            })
        };
        let Some((page, target_id, chat_id, last_message)) = info else {
            return;
        };
        let first_unread = self
            .engine()
            .ok()
            .and_then(|engine| engine.read_chat(&chat_id).ok())
            .and_then(|read| {
                read.messages
                    .iter()
                    .find(|message| {
                        message.run_id == id
                            && message.kind == ChatMessageKind::Assistant
                            && !message.content.trim().is_empty()
                    })
                    .map(|message| message.id.clone())
            })
            .or(last_message);
        self.mark_finished_unread(page, &target_id, first_unread);
    }

    /// Write how the run `id` ended to its record, once it ended.
    pub(crate) fn settle_record(&self, id: &str) {
        let settled = {
            let mut state = lock(&self.state);
            let Some(run) = state.runs.get_mut(id) else {
                return;
            };
            let ended = match run.status {
                AiRunStatus::Completed => RunStatus::Succeeded,
                AiRunStatus::Failed => RunStatus::Failed,
                AiRunStatus::Cancelled => RunStatus::Cancelled,
                AiRunStatus::Interrupted if run.waiting.is_some() => RunStatus::Waiting,
                AiRunStatus::Interrupted => RunStatus::Interrupted,
                AiRunStatus::Streaming | AiRunStatus::WaitingForApproval => return,
            };
            let limit = run.waiting;
            let text = run.text.clone();
            let orb = run.orb.is_some();
            let answered = run.written.iter().any(|mine| mine.given().is_some());
            let failure = run.failure.as_ref().map(|failure| failure.code.clone());
            let Some(record) = run.record.as_mut() else {
                return;
            };
            if record.settling {
                return;
            }
            record.settling = true;
            (ended, text, (orb, answered), failure, record.clone(), limit)
        };
        let (ended, text, (orb, answered), failure, record, limit) = settled;
        let spent = record.spent;
        // A run that took a message of yours answered you, and one that
        // installed a plugin did something, whatever it says.
        let quiet = orb
            && !answered
            && ended == RunStatus::Succeeded
            && orb::is_quiet(&text)
            && !self.installed_a_plugin(id);
        let Ok(engine) = self.engine() else {
            return;
        };
        let finished = self.system.now().to_string();
        let error_code = match ended {
            // A waiting run's `limit` says why it stopped.
            RunStatus::Failed | RunStatus::Interrupted => {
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
            ("budgets", Value::from(spent.budgets)),
            (
                "limit",
                limit.map_or(Value::Null, |limit| {
                    Value::String(limit.as_str().to_owned())
                }),
            ),
            ("input_tokens", Value::from(spent.input_tokens)),
            ("output_tokens", Value::from(spent.output_tokens)),
            ("seconds", Value::from(spent.millis / 1000)),
            ("denials", Value::from(spent.denials)),
            ("finished", Value::String(finished)),
            ("stop_requested", Value::Bool(false)),
            ("epoch", Value::from(record.epoch)),
            (
                "step_epochs",
                Value::from(
                    record
                        .step_epochs
                        .iter()
                        .copied()
                        .map(Value::from)
                        .collect::<Vec<_>>(),
                ),
            ),
        ];
        let mut refused = false;
        match orbs::update_record(&engine, id, record.path.as_deref(), &changes) {
            Ok(path) => self.record_moved(id, path),
            Err(error) => {
                tracing::warn!(code = %error.code, "a run record kept its old status");
                refused = true;
            }
        }
        if let Some(record) = lock(&self.state)
            .runs
            .get_mut(id)
            .and_then(|run| run.record.as_mut())
        {
            record.settled = true;
            record.refused = if refused { record.refused + 1 } else { 0 };
        }
        self.changed();
    }

    /// Write how the runs ended whose records the disk refused then, each
    /// until it refused [`RECORD_TRIES`] times. Their records would say
    /// `running` until the next launch, which would take them up again.
    pub(in crate::ai) fn settle_refused_records(&self) {
        let refused: Vec<String> = {
            let mut state = lock(&self.state);
            let ended = state.runs.values_mut().filter(|run| !run.live());
            ended
                .filter_map(|run| {
                    let record = run.record.as_mut()?;
                    let again = record.settled && (1..RECORD_TRIES).contains(&record.refused);
                    again.then(|| {
                        record.settling = false;
                        run.id.clone()
                    })
                })
                .collect()
        };
        for run in refused {
            self.settle_record(&run);
        }
    }

    /// The last live machine state of the run `id`, for fencing tests.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn live_run_state(&self, id: &str) -> Option<machine::RunState> {
        lock(&self.state)
            .runs
            .get(id)
            .and_then(|run| run.live_machine.clone())
    }

    /// Whether the run `id` is already held by this service, for a test
    /// that restores one without driving it.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn holds_run_for_test(&self, id: &str) -> bool {
        lock(&self.state).runs.contains_key(id)
    }

    /// Restore the run `record` without taking it up, for a test.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn restore_run_for_test(
        &self,
        plugin: &str,
        engine: &WorkspaceEngine,
        record: &orb::OrbRun,
    ) -> Result<(), ServiceError> {
        self.restore_run(plugin, engine, record, None)
    }

    /// The machine state `RunState::resumed` builds from the files of
    /// `record`, advanced through `Start` as a driver does at a boundary,
    /// for the fencing test that compares it with the live state.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn resumed_state_for_test(
        &self,
        engine: &WorkspaceEngine,
        record: &orb::OrbRun,
        messages: &[ChatMessage],
    ) -> Result<machine::RunState, ServiceError> {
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
        let (offered, names) = self.offered(&record.id, engine);
        let after = answers.last().map_or(messages.len(), |last| last + 1);
        let limits = {
            let state = lock(&self.state);
            let Some(run) = state.runs.get(&record.id) else {
                return Err(ServiceError::NotFound(record.id.clone()));
            };
            run.limits
        };
        let mut listed = Vec::new();
        {
            let state = lock(&self.state);
            let Some(run) = state.runs.get(&record.id) else {
                return Err(ServiceError::NotFound(record.id.clone()));
            };
            for message in &messages[after.min(messages.len())..] {
                if message.run_id != record.id
                    || message.kind != ChatMessageKind::ToolCall
                    || message.tool_name.as_deref() == Some(INSTRUCTIONS_TOOL)
                {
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
                listed.push((call, target));
            }
        }
        let log = RunLog::parse(&record.log);
        let mut policy = self.policy(&record.id, engine);
        let mut found = Vec::new();
        for (call, target) in listed {
            let consequential = target
                .as_ref()
                .is_some_and(|target| self.call_is_consequential(engine, &policy, target, &call));
            let ask = target
                .as_ref()
                .and_then(|target| self.gate_call(engine, &mut policy, &record.id, target, &call));
            let reach = reach_of(target.as_ref(), &call.arguments);
            let info = CallInfo {
                call,
                step,
                message: None,
                reach,
                consequential: consequential
                    || (reach == Reach::Changes
                        && target.as_ref().is_some_and(target_is_consequential)),
                target,
                asks: ask.is_some(),
                review: false,
            };
            let settled = messages.iter().any(|result| {
                result.kind == ChatMessageKind::ToolResult
                    && result.run_id == record.id
                    && result.tool_call_id.as_deref() == Some(info.call.id.as_str())
                    && result.tool_name.as_deref() == Some(info.call.name.as_str())
                    && result.status == ChatMessageStatus::Completed
            });
            let key = orb::call_key(&record.id, step, &info.call.id);
            let state = match log.call(&key) {
                _ if settled => Found::Settled,
                Some(line) if line.ended == STARTED => Found::Unsettled,
                Some(_) => Found::Recorded,
                None if record.step >= step => Found::NotStarted,
                None => Found::Unsettled,
            };
            found.push((spec_of(&info), state));
        }
        let machine = RunState::resumed(&record.id, step, limits, spent_of(record), found);
        let (started, _) = machine::advance(machine, Event::Start);
        Ok(started)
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
        continuing: bool,
    ) -> Result<(), CoreError> {
        let writes = self.chat_writes(&record.chat_id);
        // An answer the quit cut off stays as it was, interrupted.
        for message in messages.iter().filter(|message| {
            message.run_id == record.id
                && message.kind == ChatMessageKind::Assistant
                && message.status == ChatMessageStatus::InProgress
        }) {
            let _writing = lock(&writes);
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
        let (offered, names) = self.offered(&record.id, engine);
        let mut listed = Vec::new();
        let log = RunLog::parse(&record.log);
        let mut settled_ids = Vec::new();
        let limits;
        {
            let state = lock(&self.state);
            let Some(run) = state.runs.get(&record.id) else {
                return Ok(());
            };
            limits = run.limits;
            let after = answers.last().map_or(messages.len(), |last| last + 1);
            for message in &messages[after.min(messages.len())..] {
                if message.run_id != record.id
                    || message.kind != ChatMessageKind::ToolCall
                    || message.tool_name.as_deref() == Some(INSTRUCTIONS_TOOL)
                {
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
        let review = !listed.is_empty() && self.needs_review(&record.id, engine);
        let mut seeds = Vec::new();
        let mut found = Vec::new();
        let mut asks = HashMap::new();
        for (call, message, target) in listed {
            let consequential = target
                .as_ref()
                .is_some_and(|target| self.call_is_consequential(engine, &policy, target, &call));
            let ask = target
                .as_ref()
                .filter(|_| !review)
                .and_then(|target| self.gate_call(engine, &mut policy, &record.id, target, &call));
            let call_id = call.id.clone();
            let reach = reach_of(target.as_ref(), &call.arguments);
            let info = CallInfo {
                call,
                step,
                message: Some(message),
                reach,
                consequential: consequential
                    || (reach == Reach::Changes
                        && target.as_ref().is_some_and(target_is_consequential)),
                target,
                asks: ask.is_some(),
                review,
            };
            if let Some(ask) = ask {
                asks.insert(call_id.clone(), ask);
            }
            // A result counts only beside its own call: the same run, call
            // ID and tool, as the chat's recovery reads it.
            let settled = messages.iter().any(|result| {
                result.kind == ChatMessageKind::ToolResult
                    && result.run_id == record.id
                    && result.tool_call_id.as_deref() == Some(call_id.as_str())
                    && result.tool_name.as_deref() == Some(info.call.name.as_str())
                    && result.status == ChatMessageStatus::Completed
            });
            if settled && let Some(message) = &info.message {
                settled_ids.push(message.clone());
            }
            let key = orb::call_key(&record.id, step, &call_id);
            let state = match log.call(&key) {
                _ if settled => Found::Settled,
                Some(line) if line.ended == STARTED => Found::Unsettled,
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
        // A call whose own result the chat holds reads as completed.
        for message in messages.iter().filter(|message| {
            message.run_id == record.id
                && message.kind == ChatMessageKind::ToolCall
                && message.status == ChatMessageStatus::InProgress
                && settled_ids.contains(&message.id)
        }) {
            let _writing = lock(&writes);
            let read = engine.read_chat(&record.chat_id)?;
            engine.finish_chat_tool_call(local_core::FinishChatToolCallInput {
                chat_id: record.chat_id.clone(),
                message_id: message.id.clone(),
                content: message.content.clone(),
                status: ChatMessageStatus::Completed,
                error_code: None,
                expected_chat_revision: read.chat.revision,
                expected_message_revision: message.revision.clone(),
            })?;
        }
        // The run shows the calls it takes up, and asks about them, as it
        // did before the quit.
        if let Some(run) = lock(&self.state).runs.get_mut(&record.id) {
            run.asks = asks;
            for CallInfoSeed(info) in &seeds {
                if let Some(target) = &info.target {
                    run.targets.insert(info.call.id.clone(), target.clone());
                }
                if let Some(message) = &info.message {
                    run.tool_messages
                        .insert(info.call.id.clone(), message.clone());
                }
                run.tool_calls.push(info.call.clone());
            }
        }
        // A run a quit stopped keeps its denials in a row, as its chat holds
        // them; one you let continue starts counting again.
        let denials = if continuing {
            0
        } else {
            denials_in_a_row(&record.id, messages)
        };
        let machine = RunState::resumed(&record.id, step, limits, spent_of(record), found)
            .with_denials(denials);
        self.drive(&record.id, engine.clone(), Some((machine, seeds)));
        Ok(())
    }
}

/// The chat `chat`'s plan as the request's last message, when it has one
/// with text in it.
fn plan_message(engine: &WorkspaceEngine, chat: &str) -> Option<local_core::AiTransportMessage> {
    let plan = engine.read_chat_plan(chat).ok()??;
    let text = plan.body.trim();
    (!text.is_empty()).then(|| {
        history::text(
            "user",
            &format!(
                "<plan path=\"{}\">\n{text}\n</plan>",
                plan.relative_path.replace('"', "&quot;")
            ),
        )
    })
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

/// The tool name of the chat's record of the `AGENTS.md` files a run
/// loaded. No run offers it, and requests leave it out.
pub(crate) const INSTRUCTIONS_TOOL: &str = "noura__instructions";

/// The call ID of that record.
const INSTRUCTIONS_CALL: &str = "instructions";

/// The points of a tool call where a test may stop its run.
#[derive(Clone, Copy)]
enum RunStopPoint {
    AfterTool,
    BeforeResult,
}

/// One call a resumed run's thread holds, for its driver.
pub(crate) struct CallInfoSeed(CallInfo);

/// What the run `record` spent, as its record says.
pub(crate) fn spent_of(record: &orb::OrbRun) -> Spent {
    Spent {
        budgets: record.budgets.max(1),
        input_tokens: record.input_tokens,
        output_tokens: record.output_tokens,
        cost: 0,
        millis: record.seconds.saturating_mul(1000),
        denials: record.denials,
    }
}

impl Record {
    /// What the run `record` holds so far, to take it up.
    pub(crate) fn of(record: &orb::OrbRun) -> Self {
        Self {
            tool_calls: record.tool_calls,
            steps: record.step,
            path: Some(record.relative_path.clone()),
            spent: spent_of(record),
            epoch: record.epoch,
            step_epochs: record.step_epochs.clone(),
            turn: record.turn,
            ..Self::default()
        }
    }
}

impl Ai {
    /// The result a call to `name`, a tool the run doesn't offer, gets. A
    /// web call while web search is off says so, as a model that saw web
    /// calls earlier in the chat may still make one.
    fn missing(&self, name: &str) -> tools::Settled {
        if orbs::is_web_tool(name) && !self.web_ready() {
            return tools::Settled::Failed {
                code: crate::ai::web::WEB_SEARCH_OFF,
                message: crate::ai::web::web_message(crate::ai::web::WEB_SEARCH_OFF, None)
                    .to_owned(),
            };
        }
        unrun(Unrun::Missing)
    }
}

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
        Unrun::Limit => tools::Settled::Held,
        Unrun::Finished => tools::Settled::Finished,
        Unrun::Review => tools::Settled::Failed {
            code: machine::REVIEW,
            message: REVIEW_MESSAGE.to_owned(),
        },
        Unrun::MaybeRan => tools::Settled::MaybeRan(String::new()),
    }
}

/// What a call learns when its Orb waits for review.
pub(crate) const REVIEW_MESSAGE: &str =
    "This Orb waits for review: its file asks for more than you approved.";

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
    if offered_tool.name == crate::ai::mcp::CALL_TOOL
        && let Some((name, _)) = plugin_tools::called(&call.name, &call.arguments)
        && let Some(tool) = tools::find(&name, offered)
    {
        return Some(Target::plugin(tool, names[&tool.plugin_id].clone()));
    }
    let name = offered_tool.name.as_str();
    crate::approvals::kernel_effect(name).map(|_| Target {
        plugin: KERNEL_PLUGIN_ID.to_owned(),
        plugin_name: "Noura".to_owned(),
        tool: name.to_owned(),
        read_only: notes::is_note_tool(name) || orbs::is_web_tool(name),
        effect: None,
        idempotency: None,
        words: None,
        network_hosts: Vec::new(),
        schema: String::new(),
    })
}

/// Whether a call to `target` may send something outside the workspace:
/// a web tool, a browser tool, or any plugin's tool.
fn leaves_the_workspace(target: &Target) -> bool {
    target.plugin != KERNEL_PLUGIN_ID
        || crate::ai::orbs::is_web_tool(&target.tool)
        || target.tool.starts_with("browser_")
}

fn reach_of(target: Option<&Target>, arguments: &str) -> Reach {
    match target {
        // Following a command again after a quit finds its session gone
        // and says so.
        Some(target)
            if target.plugin == KERNEL_PLUGIN_ID
                && (notes::is_note_tool(&target.tool)
                    || matches!(target.tool.as_str(), files::ASK | "bash_poll")) =>
        {
            Reach::Reads
        }
        // A call to no tool runs nothing.
        None => Reach::Reads,
        Some(target) if target_is_keyed(target, arguments) => Reach::Keyed,
        Some(_) => Reach::Changes,
    }
}

/// Whether a call to `target` with `arguments` performs its effect once
/// per idempotency key: a plugin tool that declares `idempotency: key`, or
/// `git push` without a force option, because Git compares the remote refs.
fn target_is_keyed(target: &Target, arguments: &str) -> bool {
    if target.plugin != KERNEL_PLUGIN_ID {
        return matches!(target.idempotency, Some(plugin_host::ToolIdempotency::Key));
    }
    if target.tool == "bash" {
        return git_push_without_force(arguments);
    }
    false
}

/// Whether a call to `target` is in the consequential class, regardless
/// of whether the run's mode would ask. Such a call left `started` with no
/// result shows the model that it may have run, with its key.
fn target_is_consequential(target: &Target) -> bool {
    if target.plugin != KERNEL_PLUGIN_ID {
        return matches!(
            target.effect,
            Some(plugin_host::ToolEffect::External | plugin_host::ToolEffect::Spend)
        );
    }
    matches!(
        target.tool.as_str(),
        "write" | "edit" | "bash" | "install_plugin"
    )
}

/// Whether a command line runs `git push` without a force option.
fn git_push_without_force(arguments: &str) -> bool {
    let Ok(value) = serde_json::from_str::<Value>(arguments) else {
        return false;
    };
    let Some(command) = value.get("command").and_then(Value::as_str) else {
        return false;
    };
    for segment in split_shell_segments(command) {
        let tokens = shell_words(segment);
        let mut iter = tokens.iter().peekable();
        while let Some(token) = iter.next() {
            if token != "git" && !token.ends_with("/git") {
                continue;
            }
            let mut subcommand = None;
            let mut forced = false;
            while let Some(arg) = iter.next() {
                if arg == "push" && subcommand.is_none() {
                    subcommand = Some(true);
                    continue;
                }
                if subcommand.is_none() {
                    // Global git options before the subcommand.
                    if matches!(
                        arg.as_str(),
                        "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace"
                    ) {
                        let _ = iter.next();
                    }
                    continue;
                }
                if arg == "--force"
                    || arg == "-f"
                    || arg.starts_with("--force")
                    || (arg.starts_with('-')
                        && arg.len() > 1
                        && !arg.starts_with("--")
                        && arg[1..].contains('f'))
                {
                    forced = true;
                }
                if !arg.starts_with('-') && arg.starts_with('+') {
                    forced = true;
                }
            }
            if subcommand.is_some() && !forced {
                return true;
            }
        }
    }
    false
}

/// Split a shell command line at `&&`, `||`, `;` and newlines outside quotes.
fn split_shell_segments(command: &str) -> Vec<&str> {
    let mut segments = Vec::new();
    let bytes = command.as_bytes();
    let mut start = 0;
    let mut index = 0;
    let mut quote = None;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(q) = quote {
            if byte == q {
                quote = None;
            }
            index += 1;
            continue;
        }
        if byte == b'\'' || byte == b'"' {
            quote = Some(byte);
            index += 1;
            continue;
        }
        let two = (byte == b'&' || byte == b'|') && bytes.get(index + 1) == Some(&byte);
        if byte == b';' || byte == b'\n' || two {
            segments.push(&command[start..index]);
            index += if two { 2 } else { 1 };
            start = index;
            continue;
        }
        index += 1;
    }
    segments.push(&command[start..]);
    segments
}

/// Words of one shell segment, with quotes removed and simple escapes kept.
fn shell_words(segment: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut chars = segment.chars().peekable();
    let mut quote = None;
    let mut started = false;
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                word.push(c);
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                started = true;
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    word.push(next);
                    started = true;
                }
            }
            c if c.is_whitespace() => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            _ => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

struct ClearFlushing<'a> {
    ai: &'a Ai,
    id: &'a str,
}

impl Drop for ClearFlushing<'_> {
    fn drop(&mut self) {
        if let Some(run) = lock(&self.ai.state).runs.get_mut(self.id) {
            run.memory_flushing = false;
        }
    }
}

/// The machine's view of the call `info`.
fn spec_of(info: &CallInfo) -> CallSpec {
    let read_only = info.target.as_ref().is_some_and(|target| target.read_only);
    CallSpec {
        id: info.call.id.clone(),
        read_only,
        reach: info.reach,
        consequential: info.consequential,
        gate: match &info.target {
            _ if info.review => Gate::Review,
            None => Gate::Missing,
            Some(_) if info.asks => Gate::Asks,
            Some(_) => Gate::Runs,
        },
        question: info
            .target
            .as_ref()
            .is_some_and(|target| target.plugin == KERNEL_PLUGIN_ID && target.tool == files::ASK),
    }
}
