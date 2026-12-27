//! Who waits for the answer of a call that a command makes through its
//! bridge. Such a call can ask you first, and you can take hours. It starts
//! only while the program that made it still waits: once the command ended,
//! or the program let go of its connection, nothing starts the call.

use std::collections::BTreeMap;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use parking_lot::Mutex;

/// The calls that one command makes, until each starts.
#[derive(Default)]
pub(crate) struct CommandCalls(Mutex<Calls>);

#[derive(Default)]
struct Calls {
    /// The command ended, so none of its calls starts anymore.
    ended: bool,
    next: u64,
    /// The names of the calls that haven't started.
    unstarted: BTreeMap<u64, String>,
}

impl CommandCalls {
    /// The caller of `name`, whose connection sets `gone` as it closes.
    pub(crate) fn caller(self: &Arc<Self>, name: String, gone: Arc<AtomicBool>) -> Arc<Caller> {
        let mut calls = self.0.lock();
        let id = calls.next;
        calls.next += 1;
        calls.unstarted.insert(id, name);
        Arc::new(Caller {
            calls: self.clone(),
            id,
            gone,
            allowed: AtomicBool::new(false),
            started: AtomicBool::new(false),
        })
    }

    /// Note that the command ended, and give the calls that never ran
    /// because their caller went first. None of them can start after this.
    pub(crate) fn end(&self) -> Vec<String> {
        let mut calls = self.0.lock();
        calls.ended = true;
        std::mem::take(&mut calls.unstarted).into_values().collect()
    }
}

/// The program that waits for one call's answer.
pub(crate) struct Caller {
    calls: Arc<CommandCalls>,
    id: u64,
    gone: Arc<AtomicBool>,
    /// You allowed the call.
    allowed: AtomicBool,
    started: AtomicBool,
}

impl Caller {
    /// Whether the program still waits.
    pub(crate) fn waits(&self) -> bool {
        !self.gone.load(Ordering::SeqCst) && !self.calls.0.lock().ended
    }

    /// Whether the call may start, asked right before it does. The command
    /// can't end between the look and the start: [`CommandCalls::end`] then
    /// counts the call as started.
    pub(crate) fn start(&self) -> bool {
        let mut calls = self.calls.0.lock();
        if calls.ended || self.gone.load(Ordering::SeqCst) {
            return false;
        }
        calls.unstarted.remove(&self.id);
        self.started.store(true, Ordering::SeqCst);
        true
    }

    /// Note that you allowed the call.
    pub(crate) fn allow(&self) {
        self.allowed.store(true, Ordering::SeqCst);
    }

    /// Whether you allowed the call and it didn't start, because the
    /// program went in that moment.
    pub(crate) fn allowed_too_late(&self) -> bool {
        self.allowed.load(Ordering::SeqCst) && !self.started.load(Ordering::SeqCst) && !self.waits()
    }
}

impl Drop for Caller {
    /// A call that got its answer without starting, as when you denied it,
    /// isn't one that its caller left behind.
    fn drop(&mut self) {
        if self.waits() {
            self.calls.0.lock().unstarted.remove(&self.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caller(calls: &Arc<CommandCalls>, name: &str) -> (Arc<Caller>, Arc<AtomicBool>) {
        let gone = Arc::new(AtomicBool::new(false));
        (calls.caller(name.to_owned(), gone.clone()), gone)
    }

    #[test]
    fn nothing_starts_once_its_caller_went() {
        let calls = Arc::new(CommandCalls::default());
        let (left, gone) = caller(&calls, "left");
        let (stays, _stays) = caller(&calls, "stays");
        left.allow();
        gone.store(true, Ordering::SeqCst);
        assert!(!left.waits() && !left.start());
        assert!(left.allowed_too_late());
        assert!(stays.waits() && stays.start());
        assert!(!stays.allowed_too_late());
        drop((left, stays));
        assert_eq!(calls.end(), ["left"]);
    }

    #[test]
    fn nothing_starts_once_its_command_ended() {
        let calls = Arc::new(CommandCalls::default());
        let (started, _started) = caller(&calls, "started");
        let (denied, _denied) = caller(&calls, "denied");
        let (waits, _waits) = caller(&calls, "waits");
        assert!(started.start());
        drop(denied);
        assert_eq!(calls.end(), ["waits"]);
        assert!(!waits.start());
        let (late, _late) = caller(&calls, "late");
        assert!(!late.start());
    }
}
