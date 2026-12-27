//! Who waits for the answer of a call that a command makes through its
//! bridge. Such a call can ask you first, and you can take hours. It starts
//! only while the program that made it still waits: once the command ended,
//! or the program let go of its connection, nothing starts the call. What
//! the command left behind, its result tells the model: the calls that
//! never ran, and those that ran but whose answer nobody received.

use std::collections::{BTreeMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use parking_lot::Mutex;
use plugin_host::AiToolCall;
use serde_json::{Value, json};

use super::Target;

/// The most characters of a call's arguments that a result shows.
const ARGUMENTS_SHOWN: usize = 200;

/// The most calls that one list of a result names.
const CALLS_SHOWN: usize = 20;

/// The calls that one command makes.
#[derive(Default)]
pub(crate) struct CommandCalls {
    /// The command's own call and what it runs, which the approvals of the
    /// calls it makes show. The run forgets both once the model answers
    /// again, while the command goes on.
    command: Option<(AiToolCall, Target)>,
    calls: Mutex<Calls>,
}

#[derive(Default)]
struct Calls {
    /// The command ended, so none of its calls starts anymore.
    ended: bool,
    next: u64,
    /// The calls that haven't started.
    unstarted: BTreeMap<u64, Named>,
    /// The calls that started and whose answer hasn't reached the program.
    unanswered: BTreeMap<u64, Named>,
    /// Every call that started, by [`Named::same`].
    ran: HashSet<u64>,
}

/// A call, as a result names it.
#[derive(Clone)]
struct Named {
    /// Its server and tool.
    name: String,
    /// Its arguments, shortened.
    arguments: String,
    /// The same number for each call to one tool with the same arguments.
    same: u64,
}

impl Named {
    fn new(name: String, arguments: &Value) -> Self {
        let whole = arguments.to_string();
        let mut hasher = DefaultHasher::new();
        (&name, &whole).hash(&mut hasher);
        let mut arguments: String = whole.chars().take(ARGUMENTS_SHOWN).collect();
        if arguments.len() < whole.len() {
            arguments.push('…');
        }
        Self {
            name,
            arguments,
            same: hasher.finish(),
        }
    }
}

/// The calls that a command left behind as it ended.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct LeftBehind {
    /// The calls that never ran, as their caller went first.
    pub(crate) never_ran: Vec<Value>,
    /// The calls that started, and whose answer nobody received.
    pub(crate) unanswered: Vec<Value>,
}

impl CommandCalls {
    /// The calls of the command that `call` runs in `target`.
    pub(super) fn of(call: AiToolCall, target: Option<Target>) -> Self {
        Self {
            command: target.map(|target| (call, target)),
            calls: Mutex::default(),
        }
    }

    /// The caller of `name` with `arguments`, whose connection sets `gone`
    /// as it closes.
    pub(crate) fn caller(
        self: &Arc<Self>,
        name: String,
        arguments: &Value,
        gone: Arc<AtomicBool>,
    ) -> Arc<Caller> {
        let named = Named::new(name, arguments);
        let mut calls = self.calls.lock();
        let id = calls.next;
        calls.next += 1;
        calls.unstarted.insert(id, named.clone());
        Arc::new(Caller {
            calls: self.clone(),
            id,
            named,
            gone,
            allowed: AtomicBool::new(false),
            started: AtomicBool::new(false),
        })
    }

    /// Note that the command ended, and give the calls it left behind.
    /// None of its calls can start after this.
    pub(crate) fn end(&self) -> LeftBehind {
        let mut calls = self.calls.lock();
        calls.ended = true;
        let ran = std::mem::take(&mut calls.ran);
        let shown = |left: BTreeMap<u64, Named>, never_ran: bool| {
            let more = left.len().saturating_sub(CALLS_SHOWN);
            let mut shown: Vec<Value> = left
                .into_values()
                .take(CALLS_SHOWN)
                .map(|named| {
                    let mut call = json!({ "call": named.name, "arguments": named.arguments });
                    if never_ran && ran.contains(&named.same) {
                        call["same_call_ran"] = json!(true);
                    }
                    call
                })
                .collect();
            if more > 0 {
                shown.push(json!({ "more": more }));
            }
            shown
        };
        LeftBehind {
            never_ran: shown(std::mem::take(&mut calls.unstarted), true),
            unanswered: shown(std::mem::take(&mut calls.unanswered), false),
        }
    }
}

/// The program that waits for one call's answer.
pub(crate) struct Caller {
    calls: Arc<CommandCalls>,
    id: u64,
    named: Named,
    gone: Arc<AtomicBool>,
    /// You allowed the call.
    allowed: AtomicBool,
    started: AtomicBool,
}

impl Caller {
    /// Whether the program still waits.
    pub(crate) fn waits(&self) -> bool {
        !self.gone.load(Ordering::SeqCst) && !self.calls.calls.lock().ended
    }

    /// Whether the call may start, asked right before it does. The command
    /// can't end between the look and the start: [`CommandCalls::end`] then
    /// counts the call as started.
    pub(crate) fn start(&self) -> bool {
        let mut calls = self.calls.calls.lock();
        if calls.ended || self.gone.load(Ordering::SeqCst) {
            return false;
        }
        calls.unstarted.remove(&self.id);
        calls.unanswered.insert(self.id, self.named.clone());
        calls.ran.insert(self.named.same);
        self.started.store(true, Ordering::SeqCst);
        true
    }

    /// Note that the program gets its answer now, whether the call ran or
    /// not. A program that is gone gets none, so its call stays among those
    /// the command left behind.
    pub(crate) fn answered(&self) {
        let mut calls = self.calls.calls.lock();
        if !self.gone.load(Ordering::SeqCst) {
            calls.unstarted.remove(&self.id);
            calls.unanswered.remove(&self.id);
        }
    }

    /// Note that the answer didn't reach the program after all.
    pub(crate) fn unheard(&self) {
        if self.started.load(Ordering::SeqCst) {
            let mut calls = self.calls.calls.lock();
            calls.unanswered.insert(self.id, self.named.clone());
        }
    }

    /// Note that you allowed the call.
    pub(crate) fn allow(&self) {
        self.allowed.store(true, Ordering::SeqCst);
    }

    /// Whether you allowed the call and it didn't start.
    pub(crate) fn allowed_in_vain(&self) -> bool {
        self.allowed.load(Ordering::SeqCst) && !self.started.load(Ordering::SeqCst)
    }

    /// The command that makes the call, and what it runs.
    pub(super) fn command(&self) -> Option<&(AiToolCall, Target)> {
        self.calls.command.as_ref()
    }

    /// Whether a command with `calls` makes the call.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn is_of(&self, calls: &Arc<CommandCalls>) -> bool {
        Arc::ptr_eq(&self.calls, calls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caller(calls: &Arc<CommandCalls>, name: &str) -> (Arc<Caller>, Arc<AtomicBool>) {
        let gone = Arc::new(AtomicBool::new(false));
        (
            calls.caller(name.to_owned(), &json!({ "n": 1 }), gone.clone()),
            gone,
        )
    }

    fn named(name: &str) -> Value {
        json!({ "call": name, "arguments": "{\"n\":1}" })
    }

    #[test]
    fn nothing_starts_once_its_caller_went() {
        let calls = Arc::new(CommandCalls::default());
        let (left, gone) = caller(&calls, "left");
        let (stays, _stays) = caller(&calls, "stays");
        left.allow();
        gone.store(true, Ordering::SeqCst);
        assert!(!left.waits() && !left.start());
        assert!(left.allowed_in_vain());
        assert!(stays.waits() && stays.start());
        assert!(!stays.allowed_in_vain());
        left.answered();
        stays.answered();
        let behind = calls.end();
        assert_eq!(behind.never_ran, [named("left")]);
        assert!(behind.unanswered.is_empty());
    }

    #[test]
    fn nothing_starts_once_its_command_ended() {
        let calls = Arc::new(CommandCalls::default());
        let (started, _started) = caller(&calls, "started");
        let (denied, _denied) = caller(&calls, "denied");
        let (waits, _waits) = caller(&calls, "waits");
        assert!(started.start());
        denied.answered();
        let behind = calls.end();
        assert_eq!(behind.never_ran, [named("waits")]);
        assert_eq!(behind.unanswered, [named("started")]);
        assert!(!waits.start());
        let (late, _late) = caller(&calls, "late");
        assert!(!late.start());
    }

    #[test]
    fn a_call_that_ran_without_its_caller_is_left_behind() {
        let calls = Arc::new(CommandCalls::default());
        let (killed, gone) = caller(&calls, "killed");
        assert!(killed.start());
        gone.store(true, Ordering::SeqCst);
        killed.answered();
        let (unheard, _unheard) = caller(&calls, "unheard");
        assert!(unheard.start());
        unheard.answered();
        unheard.unheard();
        let behind = calls.end();
        assert_eq!(behind.unanswered, [named("killed"), named("unheard")]);
        assert!(behind.never_ran.is_empty());
    }

    #[test]
    fn a_call_made_again_says_that_it_ran() {
        let calls = Arc::new(CommandCalls::default());
        let (first, gone) = caller(&calls, "make");
        let (other, other_gone) = caller(&calls, "other");
        gone.store(true, Ordering::SeqCst);
        other_gone.store(true, Ordering::SeqCst);
        let (again, _again) = caller(&calls, "make");
        assert!(again.start());
        again.answered();
        drop((first, other));
        let mut ran = named("make");
        ran["same_call_ran"] = json!(true);
        assert_eq!(calls.end().never_ran, [ran, named("other")]);
    }

    #[test]
    fn long_arguments_and_lists_are_cut() {
        let calls = Arc::new(CommandCalls::default());
        for _ in 0..CALLS_SHOWN + 3 {
            let gone = Arc::new(AtomicBool::new(true));
            calls.caller("make".to_owned(), &json!("é".repeat(1000)), gone);
        }
        let behind = calls.end().never_ran;
        assert_eq!(behind.len(), CALLS_SHOWN + 1);
        let arguments = behind[0]["arguments"].as_str().unwrap();
        assert_eq!(arguments.chars().count(), ARGUMENTS_SHOWN + 1);
        assert_eq!(behind[CALLS_SHOWN], json!({ "more": 3 }));
    }
}
