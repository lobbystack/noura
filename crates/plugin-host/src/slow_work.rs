//! Keeps the slow work on plugins, which is compiling a component, loading
//! its compiled code and starting its store, away from code that windows
//! wait for.

use std::cell::Cell;
use std::marker::PhantomData;

thread_local! {
    static BARRED: Cell<u32> = const { Cell::new(0) };
    static DONE: Cell<u64> = const { Cell::new(0) };
}

/// While it lives, slow work on this thread is a bug: debug builds panic
/// on it. Take one with a lock that a window also takes.
pub struct NoSlowWork(PhantomData<*const ()>);

impl NoSlowWork {
    #[expect(clippy::new_without_default, reason = "it acts on the thread")]
    pub fn new() -> Self {
        BARRED.with(|barred| barred.set(barred.get() + 1));
        Self(PhantomData)
    }
}

impl Drop for NoSlowWork {
    fn drop(&mut self) {
        BARRED.with(|barred| barred.set(barred.get() - 1));
    }
}

/// How many times this thread compiled, loaded or started a plugin.
#[cfg(feature = "test-hooks")]
pub fn slow_work_on_this_thread() -> u64 {
    DONE.with(Cell::get)
}

/// Note slow work that starts on this thread.
pub(crate) fn note() {
    debug_assert_eq!(
        BARRED.with(Cell::get),
        0,
        "a plugin compiled, loaded or started under a lock that windows wait for"
    );
    DONE.with(|done| done.set(done.get() + 1));
}
