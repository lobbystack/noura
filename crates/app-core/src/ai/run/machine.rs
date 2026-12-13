//! The step machine every run follows (ADR 0010): a pure function,
//! [`advance`], from the run's state and what just happened to its next
//! state and what to do next. It does no IO, reads no clock, starts no
//! thread and knows no provider: a driver carries out each [`Effect`] and
//! answers with the [`Event`] it led to. The desktop driver lives in
//! [`super::driver`]; a runner or a phone can drive the same machine from
//! its own loop, and tests drive it with scripted events.
//!
//! A run moves in steps. Each step asks the model once ([`Effect::Request`])
//! and settles every tool call the answer asked for: it runs the call
//! ([`Effect::RunTool`]), asks you first ([`Effect::AskApproval`]), or
//! writes a result without running it ([`Effect::Settle`]). Each effect
//! is a checkpoint: the driver writes the answer, its calls and the run
//! record's step as it carries out a request, and each result as it
//! settles a call, before the next effect starts, so a run taken up after
//! a quit continues at the step it left ([`RunState::resumed`]). Each call
//! carries its idempotency key, [`workspace_format::orb::call_key`], which
//! a call that may change something writes to the run record as it starts
//! and as it ends.
//!
//! Calls that only read run side by side, up to [`PARALLEL_READS`] at a
//! time. A call that may change something waits for every call before it
//! and holds back every call after it, so changes happen in the model's
//! order.
//!
//! Everything a run needs to go on lives in workspace files: the chat
//! holds each answer, call and result, and the run record the step and
//! the key of each call that changed something. A run can therefore move
//! to another device: [`Event::Release`] stops it at the next step
//! boundary, after the calls in flight finish, and the device that takes
//! it up builds [`RunState::resumed`] from those files. A lease (ticket
//! 4's phase) decides which one device drives it; environment that
//! travels on its own, such as a sandbox's scratch folder or a browser
//! profile, is named by the run's ID and isn't machine state.
//!
//! Provider-side tools, such as a provider's own web search, run inside
//! [`Effect::Request`]: their calls and citations arrive in the answer's
//! stream and the driver writes them with the answer, so the machine sees
//! only the calls Noura runs. A long command or a browser action stays one
//! [`Effect::RunTool`]: the tool answers once it has something to say,
//! with a handle the model passes back to a later call to wait for more.
//!
//! Budgets (ticket 03) join [`Limits`] and are checked in [`advance`]
//! before each effect; approval classes (ticket 08) arrive as each call's
//! [`Gate`]; the activity log (ticket 09) is where a driver records each
//! changing call's key.

use workspace_format::orb::call_key;

/// The most calls that only read that run at once.
pub(crate) const PARALLEL_READS: usize = 4;

/// The error code of a run that asked for tools more times than its limit.
pub(crate) const ROUND_LIMIT: &str = "orb_round_limit";

/// The error code of a run a quit stopped in a way Noura can't take up.
pub(crate) const INTERRUPTED: &str = "orb_interrupted";

/// The error code of a run whose plugin went.
pub(crate) const PLUGIN_DISABLED: &str = "plugin-disabled";

/// The code of a run that waits after you denied
/// [`crate::approvals::DENIALS`] calls in a row.
pub(crate) const DENIED: &str = "orb_denied";

/// The limits a run stops at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
    /// The most answers that ask for tools. The answer after them that
    /// asks again ends the run.
    pub(crate) rounds: u32,
}

/// What a tool call may touch beyond what it returns, which decides what
/// Noura does with it after a quit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    /// It only reads this device's workspace, so running it again is
    /// harmless.
    Reads,
    /// It may change the workspace or reach past this device. Only its
    /// key in the run record says that it ran.
    Changes,
}

/// Whether a call may run as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gate {
    /// It runs without asking.
    Runs,
    /// It waits for your answer first.
    Asks,
    /// It names no tool the run offers.
    Missing,
}

/// A tool call the model asked for, as the driver classified it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallSpec {
    /// The model's ID for the call.
    pub(crate) id: String,
    /// It changes nothing, so it may run beside other such calls.
    pub(crate) read_only: bool,
    pub(crate) reach: Reach,
    pub(crate) gate: Gate,
}

/// What a resumed run's thread says about one of the last step's calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Found {
    /// Its result is in the chat.
    Settled,
    /// The run record says it ended, but its result never reached the
    /// chat.
    Recorded,
    /// The run record says it never started.
    NotStarted,
    /// It may have started, and nothing says whether it ended.
    Unsettled,
}

/// Why a call's result is written without running it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unrun {
    /// You denied it, or the run stopped before it ran.
    Denied,
    /// It names no tool the run offers.
    Missing,
    /// The plugin it needs was turned off.
    Disabled,
    /// A quit stopped it and Noura can't tell whether it ran.
    Interrupted,
    /// It ran before a quit, as its key says, and only its result is
    /// missing.
    Finished,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ending {
    /// The model answered without asking for tools.
    Completed,
    /// You stopped it.
    Cancelled,
    /// It failed, with this code.
    Failed(String),
    /// It stopped to wait for you, with this code, as after you denied
    /// three calls in a row.
    Waiting(String),
    /// A plugin it relied on went, or a quit stopped it, with this code.
    Interrupted(String),
}

/// What happened, for the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// Begin, or take the run up after a quit.
    Start,
    /// The model's answer is in the chat, asking for these calls, in its
    /// order.
    Answered(Vec<CallSpec>),
    /// The answer didn't come: stopped, failed or interrupted.
    AnswerEnded(Ending),
    /// You allowed the call with this ID.
    Approved(String),
    /// You denied the call with this ID.
    Denied(String),
    /// The call with this ID ran and its result is in the chat.
    ToolDone(String),
    /// You pressed Stop.
    Stop,
    /// A plugin the run relied on went.
    Interrupt,
    /// A write the run needs failed, with this code.
    Failed(String),
    /// Stop at the next step boundary without ending, so another device
    /// can take the run up from its files.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the run lease of a later phase hands runs between devices with it"
        )
    )]
    Release,
}

/// What the driver does next, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Ask the model for answer number `step + 1`, then write it and its
    /// calls to the chat and `step + 1` to the run record, and answer with
    /// [`Event::Answered`] or [`Event::AnswerEnded`].
    Request { step: u32 },
    /// Ask whether the call may run, then answer with [`Event::Approved`]
    /// or [`Event::Denied`].
    AskApproval { call: String },
    /// Run the call and write its result, then answer with
    /// [`Event::ToolDone`]. A call that may change something records `key`
    /// in the run record as it starts and as it ends, so a run taken up
    /// after a quit knows whether it began.
    RunTool { call: String, key: String },
    /// Write the call's result without running it. No event follows.
    Settle {
        call: String,
        key: String,
        why: Unrun,
    },
    /// Stop the request in flight and withdraw any question.
    Cancel,
    /// Write how the run ended. Nothing follows.
    End(Ending),
    /// The run stopped at a step boundary, with `step` answers in its
    /// chat and its record still running, for another device to take up.
    /// Nothing follows.
    Release { step: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CallState {
    Waiting,
    Asking,
    Allowed,
    Running,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Call {
    spec: CallSpec,
    key: String,
    state: CallState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    /// Before [`Event::Start`].
    Idle,
    /// A request is in flight.
    Answering,
    /// The step's calls are settling.
    Calling,
    Ended,
}

/// A run, as far as the machine needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunState {
    run: String,
    /// How many answers the run has had.
    step: u32,
    limits: Limits,
    phase: Phase,
    /// The last answer's calls.
    calls: Vec<Call>,
    /// The ending a Stop, an interrupt or a failure asked for, once the
    /// calls in flight finish.
    stopping: Option<Ending>,
    /// It stops at the next step boundary without ending.
    releasing: bool,
    /// Calls a resumed run found, to sort at [`Event::Start`].
    found: Vec<(CallSpec, Found)>,
    /// How many calls in a row you denied.
    denials: u32,
}

impl RunState {
    /// A new run `run`, which first asks the model.
    pub(crate) fn new(run: &str, limits: Limits) -> Self {
        Self {
            run: run.to_owned(),
            step: 0,
            limits,
            phase: Phase::Idle,
            calls: Vec::new(),
            stopping: None,
            releasing: false,
            found: Vec::new(),
            denials: 0,
        }
    }

    /// The run, after you denied `denials` of its calls in a row.
    pub(crate) fn with_denials(self, denials: u32) -> Self {
        Self { denials, ..self }
    }

    /// The run `run` taken up after a quit: its thread holds `step`
    /// answers, and the last one asked for `calls`. At [`Event::Start`] a
    /// call whose key the record holds gets its result without running
    /// again, one that never started goes through its gate again, one
    /// that only reads runs again, and any other ends the run interrupted,
    /// since Noura can't tell whether it ran.
    pub(crate) fn resumed(
        run: &str,
        step: u32,
        limits: Limits,
        calls: Vec<(CallSpec, Found)>,
    ) -> Self {
        Self {
            step,
            found: calls,
            ..Self::new(run, limits)
        }
    }

    /// How many answers the run has had.
    pub(crate) fn step(&self) -> u32 {
        self.step
    }

    /// Whether the run ended.
    pub(crate) fn ended(&self) -> bool {
        self.phase == Phase::Ended
    }

    fn key(&self, call: &str) -> String {
        call_key(&self.run, self.step, call)
    }

    fn call_mut(&mut self, id: &str) -> Option<&mut Call> {
        self.calls.iter_mut().find(|call| call.spec.id == id)
    }
}

/// Take `state` one event further: the run's next state and what the
/// driver does next, in order.
pub(crate) fn advance(mut state: RunState, event: Event) -> (RunState, Vec<Effect>) {
    let mut effects = Vec::new();
    if state.phase == Phase::Ended {
        return (state, effects);
    }
    match event {
        Event::Start if state.phase == Phase::Idle => start(&mut state, &mut effects),
        Event::Start => {}
        Event::Answered(calls) if state.phase == Phase::Answering => {
            answered(&mut state, calls, &mut effects);
        }
        Event::AnswerEnded(ending) if state.phase == Phase::Answering => {
            let ending = state.stopping.take().map_or(ending.clone(), |stopping| {
                // A failure says more than the stop that came before it.
                if matches!(ending, Ending::Failed(_)) {
                    ending
                } else {
                    stopping
                }
            });
            end(&mut state, ending, &mut effects);
        }
        Event::Answered(_) | Event::AnswerEnded(_) => {}
        Event::Approved(call) => {
            if let Some(found) = state.call_mut(&call)
                && found.state == CallState::Asking
            {
                found.state = CallState::Allowed;
                state.denials = 0;
                pump(&mut state, &mut effects);
            }
        }
        Event::Denied(call) => {
            let key = state.key(&call);
            if let Some(found) = state.call_mut(&call)
                && found.state == CallState::Asking
            {
                found.state = CallState::Done;
                effects.push(Effect::Settle {
                    call,
                    key,
                    why: Unrun::Denied,
                });
                state.denials += 1;
                // Denials in a row end the run waiting for you, as a
                // model that keeps asking for what you refuse won't stop.
                if state.denials >= crate::approvals::DENIALS {
                    stop(&mut state, Ending::Waiting(DENIED.to_owned()), &mut effects);
                } else {
                    pump(&mut state, &mut effects);
                }
            }
        }
        Event::ToolDone(call) => {
            if let Some(found) = state.call_mut(&call)
                && found.state == CallState::Running
            {
                found.state = CallState::Done;
                state.denials = 0;
                pump(&mut state, &mut effects);
            }
        }
        Event::Stop => stop(&mut state, Ending::Cancelled, &mut effects),
        Event::Interrupt => stop(
            &mut state,
            Ending::Interrupted(PLUGIN_DISABLED.to_owned()),
            &mut effects,
        ),
        Event::Failed(code) => stop(&mut state, Ending::Failed(code), &mut effects),
        Event::Release => {
            state.releasing = true;
            if state.phase == Phase::Idle {
                release(&mut state, &mut effects);
            }
        }
    }
    (state, effects)
}

/// Begin, or sort the calls a resumed run found.
fn start(state: &mut RunState, effects: &mut Vec<Effect>) {
    let found = std::mem::take(&mut state.found);
    if found.is_empty() {
        request(state, effects);
        return;
    }
    // A call that may have changed something, and left no key, can't run
    // again: the run ends there.
    let stuck = found
        .iter()
        .any(|(spec, found)| *found == Found::Unsettled && spec.reach == Reach::Changes);
    state.phase = Phase::Calling;
    for (spec, found) in found {
        let key = state.key(&spec.id);
        let state_now = match found {
            Found::Settled => CallState::Done,
            Found::Recorded => {
                effects.push(Effect::Settle {
                    call: spec.id.clone(),
                    key: key.clone(),
                    why: Unrun::Finished,
                });
                CallState::Done
            }
            Found::Unsettled if stuck => {
                effects.push(Effect::Settle {
                    call: spec.id.clone(),
                    key: key.clone(),
                    why: Unrun::Interrupted,
                });
                CallState::Done
            }
            // It never started, or it only reads: it goes through its gate
            // again, as it would have.
            Found::NotStarted | Found::Unsettled if spec.gate == Gate::Missing => {
                effects.push(Effect::Settle {
                    call: spec.id.clone(),
                    key: key.clone(),
                    why: Unrun::Missing,
                });
                CallState::Done
            }
            Found::NotStarted | Found::Unsettled if spec.gate == Gate::Asks => CallState::Waiting,
            Found::NotStarted | Found::Unsettled => CallState::Allowed,
        };
        state.calls.push(Call {
            spec,
            key,
            state: state_now,
        });
    }
    if stuck {
        end(state, Ending::Interrupted(INTERRUPTED.to_owned()), effects);
        return;
    }
    pump(state, effects);
}

fn request(state: &mut RunState, effects: &mut Vec<Effect>) {
    if state.releasing && state.stopping.is_none() {
        release(state, effects);
        return;
    }
    state.phase = Phase::Answering;
    state.calls.clear();
    effects.push(Effect::Request { step: state.step });
}

fn answered(state: &mut RunState, calls: Vec<CallSpec>, effects: &mut Vec<Effect>) {
    state.step += 1;
    state.phase = Phase::Calling;
    state.calls = calls
        .into_iter()
        .map(|spec| Call {
            key: call_key(&state.run, state.step, &spec.id),
            spec,
            state: CallState::Waiting,
        })
        .collect();
    if state.calls.is_empty() {
        let ending = state.stopping.take().unwrap_or(Ending::Completed);
        end(state, ending, effects);
        return;
    }
    // A run stopped while the answer came in runs none of its calls.
    if let Some(ending) = state.stopping.take() {
        stop(state, ending, effects);
        return;
    }
    // Nothing started yet: the calls wait for the device that takes the
    // run up.
    if state.releasing {
        release(state, effects);
        return;
    }
    if state.step > state.limits.rounds {
        stop(state, Ending::Failed(ROUND_LIMIT.to_owned()), effects);
        return;
    }
    pump(state, effects);
}

/// Start what may start now, and go on to the next step once every call
/// settled.
fn pump(state: &mut RunState, effects: &mut Vec<Effect>) {
    if state.phase != Phase::Calling {
        return;
    }
    // A run that moves starts nothing new, and waits for what runs.
    if state.releasing && state.stopping.is_none() {
        if state
            .calls
            .iter()
            .all(|call| !matches!(call.state, CallState::Running))
        {
            release(state, effects);
        }
        return;
    }
    let mut running_reads = state
        .calls
        .iter()
        .filter(|call| call.state == CallState::Running && call.spec.read_only)
        .count();
    // Whether a call before this one is still open, and whether one of
    // those may change something.
    let mut open_before = false;
    let mut change_before = false;
    for index in 0..state.calls.len() {
        let call = &state.calls[index];
        if change_before {
            break;
        }
        let read_only = call.spec.read_only;
        match call.state {
            CallState::Done => continue,
            CallState::Running | CallState::Asking => {
                open_before = true;
                change_before |= !read_only;
                continue;
            }
            CallState::Waiting | CallState::Allowed => {}
        }
        // A change waits for every call before it.
        if !read_only && open_before {
            break;
        }
        if read_only && running_reads >= PARALLEL_READS {
            break;
        }
        let call = &mut state.calls[index];
        let id = call.spec.id.clone();
        let key = call.key.clone();
        match (call.spec.gate, call.state) {
            (Gate::Missing, _) => {
                call.state = CallState::Done;
                effects.push(Effect::Settle {
                    call: id,
                    key,
                    why: Unrun::Missing,
                });
                continue;
            }
            (Gate::Asks, CallState::Waiting) => {
                call.state = CallState::Asking;
                effects.push(Effect::AskApproval { call: id });
            }
            _ => {
                call.state = CallState::Running;
                effects.push(Effect::RunTool { call: id, key });
                if read_only {
                    running_reads += 1;
                }
            }
        }
        open_before = true;
        change_before |= !read_only;
    }
    if state.calls.iter().all(|call| call.state == CallState::Done) {
        match state.stopping.take() {
            Some(ending) => end(state, ending, effects),
            None => request(state, effects),
        }
    }
}

/// Stop the run with `ending`: the calls that haven't started settle
/// without running, and the run ends once the calls in flight finish.
fn stop(state: &mut RunState, ending: Ending, effects: &mut Vec<Effect>) {
    match state.phase {
        Phase::Idle => end(state, ending, effects),
        Phase::Answering => {
            if state.stopping.is_none() {
                state.stopping = Some(ending);
                effects.push(Effect::Cancel);
            }
        }
        Phase::Calling => {
            effects.push(Effect::Cancel);
            let why = match &ending {
                Ending::Interrupted(code) if code == PLUGIN_DISABLED => Unrun::Disabled,
                _ => Unrun::Denied,
            };
            for call in &mut state.calls {
                if matches!(
                    call.state,
                    CallState::Waiting | CallState::Asking | CallState::Allowed
                ) {
                    call.state = CallState::Done;
                    effects.push(Effect::Settle {
                        call: call.spec.id.clone(),
                        key: call.key.clone(),
                        why,
                    });
                }
            }
            state.stopping = Some(ending);
            pump(state, effects);
        }
        Phase::Ended => {}
    }
}

/// Stop without ending, at a step boundary.
fn release(state: &mut RunState, effects: &mut Vec<Effect>) {
    state.phase = Phase::Ended;
    effects.push(Effect::Release { step: state.step });
}

fn end(state: &mut RunState, ending: Ending, effects: &mut Vec<Effect>) {
    state.phase = Phase::Ended;
    state.stopping = None;
    effects.push(Effect::End(ending));
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits { rounds: 16 };

    fn read(id: &str) -> CallSpec {
        CallSpec {
            id: id.to_owned(),
            read_only: true,
            reach: Reach::Reads,
            gate: Gate::Runs,
        }
    }

    fn change(id: &str, gate: Gate) -> CallSpec {
        CallSpec {
            id: id.to_owned(),
            read_only: false,
            reach: Reach::Changes,
            gate,
        }
    }

    /// Feed `events` to `state` in turn, and return every effect.
    fn drive(state: RunState, events: Vec<Event>) -> (RunState, Vec<Effect>) {
        let mut state = state;
        let mut all = Vec::new();
        for event in events {
            let (next, effects) = advance(state, event);
            state = next;
            all.extend(effects);
        }
        (state, all)
    }

    fn run_tool(state: &RunState, call: &str) -> Effect {
        Effect::RunTool {
            call: call.to_owned(),
            key: state.key(call),
        }
    }

    #[test]
    fn an_answer_without_tools_ends_the_run() {
        let (state, effects) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![Event::Start, Event::Answered(Vec::new())],
        );
        assert_eq!(
            effects,
            [Effect::Request { step: 0 }, Effect::End(Ending::Completed)]
        );
        assert!(state.ended());
    }

    #[test]
    fn an_answer_with_three_calls_yields_three_run_tool_effects() {
        let (state, effects) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![
                Event::Start,
                Event::Answered(vec![read("call_1"), read("call_2"), read("call_3")]),
            ],
        );
        assert_eq!(
            effects[1..],
            [
                run_tool(&state, "call_1"),
                run_tool(&state, "call_2"),
                run_tool(&state, "call_3"),
            ]
        );
        // Each key names the run, the step and the call.
        assert_eq!(
            effects[1],
            Effect::RunTool {
                call: "call_1".to_owned(),
                key: call_key("orb-run_1", 1, "call_1"),
            }
        );
        let (state, effects) = drive(
            state,
            vec![
                Event::ToolDone("call_2".to_owned()),
                Event::ToolDone("call_1".to_owned()),
            ],
        );
        assert!(effects.is_empty(), "{effects:?}");
        let (_, effects) = drive(state, vec![Event::ToolDone("call_3".to_owned())]);
        assert_eq!(effects, [Effect::Request { step: 1 }]);
    }

    #[test]
    fn at_most_four_reads_run_at_once() {
        let calls: Vec<CallSpec> = (1..=6).map(|n| read(&format!("call_{n}"))).collect();
        let (state, effects) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![Event::Start, Event::Answered(calls)],
        );
        let running = |effects: &[Effect]| {
            effects
                .iter()
                .filter(|effect| matches!(effect, Effect::RunTool { .. }))
                .count()
        };
        assert_eq!(running(&effects), PARALLEL_READS);
        let (_, effects) = drive(state, vec![Event::ToolDone("call_3".to_owned())]);
        assert_eq!(
            effects,
            [Effect::RunTool {
                call: "call_5".to_owned(),
                key: call_key("orb-run_1", 1, "call_5"),
            }]
        );
    }

    #[test]
    fn a_change_waits_for_the_calls_before_it_and_holds_back_those_after() {
        let (state, effects) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![
                Event::Start,
                Event::Answered(vec![
                    read("call_1"),
                    change("call_2", Gate::Runs),
                    read("call_3"),
                ]),
            ],
        );
        assert_eq!(effects[1..], [run_tool(&state, "call_1")]);
        let (state, effects) = drive(state, vec![Event::ToolDone("call_1".to_owned())]);
        assert_eq!(effects, [run_tool(&state, "call_2")]);
        let (state, effects) = drive(state, vec![Event::ToolDone("call_2".to_owned())]);
        assert_eq!(effects, [run_tool(&state, "call_3")]);
        let (_, effects) = drive(state, vec![Event::ToolDone("call_3".to_owned())]);
        assert_eq!(effects, [Effect::Request { step: 1 }]);
    }

    #[test]
    fn a_call_that_asks_waits_for_your_answer() {
        let (state, effects) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![
                Event::Start,
                Event::Answered(vec![
                    change("call_1", Gate::Asks),
                    change("call_2", Gate::Asks),
                ]),
            ],
        );
        assert_eq!(
            effects.last(),
            Some(&Effect::AskApproval {
                call: "call_1".to_owned()
            })
        );
        let (state, effects) = drive(state, vec![Event::Approved("call_1".to_owned())]);
        assert_eq!(effects, [run_tool(&state, "call_1")]);
        let (state, effects) = drive(state, vec![Event::ToolDone("call_1".to_owned())]);
        assert_eq!(
            effects,
            [Effect::AskApproval {
                call: "call_2".to_owned()
            }]
        );
        let (_, effects) = drive(state.clone(), vec![Event::Denied("call_2".to_owned())]);
        assert_eq!(
            effects,
            [
                Effect::Settle {
                    call: "call_2".to_owned(),
                    key: state.key("call_2"),
                    why: Unrun::Denied,
                },
                Effect::Request { step: 1 },
            ]
        );
    }

    #[test]
    fn a_call_to_a_tool_the_run_doesnt_offer_settles_without_running() {
        let (state, effects) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![
                Event::Start,
                Event::Answered(vec![change("call_1", Gate::Missing)]),
            ],
        );
        assert_eq!(
            effects[1..],
            [
                Effect::Settle {
                    call: "call_1".to_owned(),
                    key: state.key("call_1"),
                    why: Unrun::Missing,
                },
                Effect::Request { step: 1 },
            ]
        );
    }

    #[test]
    fn stop_during_a_call_yields_cancel_and_ends_once_the_call_finishes() {
        let (state, _) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![
                Event::Start,
                Event::Answered(vec![change("call_1", Gate::Runs), read("call_2")]),
            ],
        );
        let (state, effects) = drive(state, vec![Event::Stop]);
        assert_eq!(
            effects,
            [
                Effect::Cancel,
                Effect::Settle {
                    call: "call_2".to_owned(),
                    key: state.key("call_2"),
                    why: Unrun::Denied,
                },
            ]
        );
        assert!(!state.ended(), "call_1 is still running");
        let (state, effects) = drive(state, vec![Event::ToolDone("call_1".to_owned())]);
        assert_eq!(effects, [Effect::End(Ending::Cancelled)]);
        assert!(state.ended());
    }

    #[test]
    fn stop_while_the_model_answers_cancels_the_request() {
        let (state, effects) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![Event::Start, Event::Stop],
        );
        assert_eq!(effects.last(), Some(&Effect::Cancel));
        // The answer finished before the cancel landed: its calls don't
        // run.
        let (_, effects) = drive(state, vec![Event::Answered(vec![read("call_1")])]);
        assert_eq!(effects.last(), Some(&Effect::End(Ending::Cancelled)));
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::RunTool { .. }))
        );
    }

    #[test]
    fn a_plugin_that_goes_interrupts_the_calls_left() {
        let (state, _) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![
                Event::Start,
                Event::Answered(vec![change("call_1", Gate::Asks)]),
            ],
        );
        let (state, effects) = drive(state, vec![Event::Interrupt]);
        assert_eq!(
            effects,
            [
                Effect::Cancel,
                Effect::Settle {
                    call: "call_1".to_owned(),
                    key: state.key("call_1"),
                    why: Unrun::Disabled,
                },
                Effect::End(Ending::Interrupted(PLUGIN_DISABLED.to_owned())),
            ]
        );
    }

    #[test]
    fn the_answer_past_the_round_limit_ends_the_run() {
        let limits = Limits { rounds: 2 };
        let mut events = vec![Event::Start];
        for _ in 0..3 {
            events.push(Event::Answered(vec![read("call_1")]));
            events.push(Event::ToolDone("call_1".to_owned()));
        }
        let (state, effects) = drive(RunState::new("orb-run_1", limits), events);
        let ran = effects
            .iter()
            .filter(|effect| matches!(effect, Effect::RunTool { .. }))
            .count();
        assert_eq!(ran, 2);
        assert_eq!(
            effects.last(),
            Some(&Effect::End(Ending::Failed(ROUND_LIMIT.to_owned())))
        );
        assert_eq!(state.step, 3);
    }

    #[test]
    fn a_resumed_state_continues_at_the_step_it_left() {
        // The thread holds two answers; the second asked for two reads,
        // and one of them has its result.
        let state = RunState::resumed(
            "orb-run_1",
            2,
            LIMITS,
            vec![
                (read("call_1"), Found::Settled),
                (read("call_2"), Found::Unsettled),
            ],
        );
        let (state, effects) = drive(state, vec![Event::Start]);
        assert_eq!(
            effects,
            [Effect::RunTool {
                call: "call_2".to_owned(),
                key: call_key("orb-run_1", 2, "call_2"),
            }]
        );
        let (_, effects) = drive(state, vec![Event::ToolDone("call_2".to_owned())]);
        assert_eq!(effects, [Effect::Request { step: 2 }]);

        // A run a quit stopped between answers asks again.
        let (_, effects) = drive(
            RunState::resumed("orb-run_1", 3, LIMITS, Vec::new()),
            vec![Event::Start],
        );
        assert_eq!(effects, [Effect::Request { step: 3 }]);
    }

    #[test]
    fn a_resumed_change_with_its_key_settles_and_one_without_ends_the_run() {
        let (_, effects) = drive(
            RunState::resumed(
                "orb-run_1",
                1,
                LIMITS,
                vec![(change("call_1", Gate::Runs), Found::Recorded)],
            ),
            vec![Event::Start],
        );
        assert_eq!(
            effects,
            [
                Effect::Settle {
                    call: "call_1".to_owned(),
                    key: call_key("orb-run_1", 1, "call_1"),
                    why: Unrun::Finished,
                },
                Effect::Request { step: 1 },
            ]
        );

        // A change the record says never started runs.
        let (_, effects) = drive(
            RunState::resumed(
                "orb-run_1",
                1,
                LIMITS,
                vec![(change("call_1", Gate::Runs), Found::NotStarted)],
            ),
            vec![Event::Start],
        );
        assert_eq!(
            effects,
            [Effect::RunTool {
                call: "call_1".to_owned(),
                key: call_key("orb-run_1", 1, "call_1"),
            }]
        );

        // One whose question the quit withdrew is asked again.
        let (_, effects) = drive(
            RunState::resumed(
                "orb-run_1",
                1,
                LIMITS,
                vec![(change("call_1", Gate::Asks), Found::NotStarted)],
            ),
            vec![Event::Start],
        );
        assert_eq!(
            effects,
            [Effect::AskApproval {
                call: "call_1".to_owned(),
            }]
        );

        let (state, effects) = drive(
            RunState::resumed(
                "orb-run_1",
                1,
                LIMITS,
                vec![
                    (read("call_1"), Found::Unsettled),
                    (change("call_2", Gate::Runs), Found::Unsettled),
                ],
            ),
            vec![Event::Start],
        );
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::RunTool { .. })),
            "nothing runs: {effects:?}"
        );
        assert_eq!(
            effects.last(),
            Some(&Effect::End(Ending::Interrupted(INTERRUPTED.to_owned())))
        );
        assert!(state.ended());
    }

    #[test]
    fn a_released_run_stops_at_the_next_step_boundary_once_its_calls_finish() {
        let (state, _) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![
                Event::Start,
                Event::Answered(vec![read("call_1"), change("call_2", Gate::Runs)]),
            ],
        );
        let (state, effects) = drive(state, vec![Event::Release]);
        assert!(effects.is_empty(), "call_1 still runs: {effects:?}");
        let (state, effects) = drive(state, vec![Event::ToolDone("call_1".to_owned())]);
        // call_2 never starts here: the device that takes the run up runs
        // it, from the files.
        assert_eq!(effects, [Effect::Release { step: 1 }]);
        assert!(state.ended());

        // Released while the model answers, it stops once the answer is in.
        let (state, _) = drive(
            RunState::new("orb-run_2", LIMITS),
            vec![Event::Start, Event::Release],
        );
        let (_, effects) = drive(state, vec![Event::Answered(vec![read("call_1")])]);
        assert_eq!(effects, [Effect::Release { step: 1 }]);
    }

    #[test]
    fn three_denials_in_a_row_end_the_run_waiting() {
        let calls: Vec<CallSpec> = (1..=4)
            .map(|index| change(&format!("call_{index}"), Gate::Asks))
            .collect();
        let (state, effects) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![Event::Start, Event::Answered(calls)],
        );
        assert_eq!(
            effects.last(),
            Some(&Effect::AskApproval {
                call: "call_1".to_owned()
            })
        );
        let (state, _) = drive(
            state,
            vec![
                Event::Denied("call_1".to_owned()),
                Event::Denied("call_2".to_owned()),
            ],
        );
        assert!(!state.ended());
        let (state, effects) = drive(state, vec![Event::Denied("call_3".to_owned())]);
        assert!(state.ended());
        assert!(effects.contains(&Effect::Settle {
            call: "call_4".to_owned(),
            key: call_key("orb-run_1", 1, "call_4"),
            why: Unrun::Denied,
        }));
        assert_eq!(
            effects.last(),
            Some(&Effect::End(Ending::Waiting(DENIED.to_owned())))
        );

        // A call that runs between them breaks the row.
        let (state, _) = drive(
            RunState::new("orb-run_2", LIMITS).with_denials(2),
            vec![
                Event::Start,
                Event::Answered(vec![change("call_1", Gate::Runs)]),
                Event::ToolDone("call_1".to_owned()),
                Event::Answered(vec![change("call_2", Gate::Asks)]),
                Event::Denied("call_2".to_owned()),
            ],
        );
        assert!(!state.ended());
    }

    #[test]
    fn a_resumed_call_that_never_ran_asks_again() {
        let (_, effects) = drive(
            RunState::resumed(
                "orb-run_1",
                1,
                LIMITS,
                vec![(change("call_1", Gate::Asks), Found::NotStarted)],
            ),
            vec![Event::Start],
        );
        assert_eq!(
            effects,
            [Effect::AskApproval {
                call: "call_1".to_owned()
            }]
        );
    }

    #[test]
    fn an_ended_run_ignores_what_comes_after() {
        let (state, _) = drive(
            RunState::new("orb-run_1", LIMITS),
            vec![Event::Start, Event::AnswerEnded(Ending::Cancelled)],
        );
        let (_, effects) = drive(
            state,
            vec![Event::Stop, Event::Answered(vec![read("call_1")])],
        );
        assert!(effects.is_empty());
    }
}
