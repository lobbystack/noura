//! Coalesces `app-core` change notifications on one worker thread and
//! wakes every registered foreign listener without holding the app lock.

use std::{
    collections::BTreeMap,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex, MutexGuard,
        mpsc::{Receiver, TryRecvError},
    },
};

use app_core::{App, Change};

use crate::types::{AppListener, ChangeKind};

#[derive(Default)]
pub(crate) struct ListenerRegistry {
    listeners: Mutex<BTreeMap<u64, Arc<dyn AppListener>>>,
}

impl ListenerRegistry {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<u64, Arc<dyn AppListener>>> {
        self.listeners
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    pub(crate) fn insert(&self, id: u64, listener: Arc<dyn AppListener>) {
        self.lock().insert(id, listener);
    }

    pub(crate) fn remove(&self, id: u64) {
        self.lock().remove(&id);
    }

    fn snapshot(&self) -> Vec<Arc<dyn AppListener>> {
        self.lock().values().cloned().collect()
    }
}

/// Subscribe one app-core listener and start the wakeup thread.
pub(crate) fn start(app: &App, registry: Arc<ListenerRegistry>) {
    let (sender, receiver) = std::sync::mpsc::channel::<Change>();
    app.subscribe(move |change| {
        let _ = sender.send(change);
    });
    let _ = std::thread::Builder::new()
        .name("mobile-ffi-wakeups".into())
        .spawn(move || run(receiver, registry));
}

fn run(receiver: Receiver<Change>, registry: Arc<ListenerRegistry>) {
    while let Ok(first) = receiver.recv() {
        let mut changes = Vec::new();
        push(&mut changes, first);
        let mut closed = false;
        loop {
            match receiver.try_recv() {
                Ok(change) => push(&mut changes, change),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
        }
        let listeners = registry.snapshot();
        for listener in listeners {
            let delivered = catch_unwind(AssertUnwindSafe(|| listener.on_change(changes.clone())));
            if delivered.is_err() {
                // A panicking callback must not take down the wakeup
                // thread; later changes still reach the other listeners.
                continue;
            }
        }
        if closed {
            break;
        }
    }
}

fn push(changes: &mut Vec<ChangeKind>, change: Change) {
    let kind = match change {
        Change::Screen => ChangeKind::Screen,
        Change::Recents => ChangeKind::Recents,
        Change::Tree => ChangeKind::Tree,
        Change::Tabs => ChangeKind::Tabs,
        Change::Rail => ChangeKind::Rail,
        Change::Layout => ChangeKind::Layout,
        Change::Document => ChangeKind::Document,
        Change::Notice => ChangeKind::Notice,
        Change::Update => ChangeKind::Update,
        Change::Account => ChangeKind::Account,
        Change::Settings => ChangeKind::Settings,
        Change::Preferences => ChangeKind::Preferences,
        Change::Commands => ChangeKind::Commands,
        Change::Plugins => ChangeKind::Plugins,
        Change::Palette => ChangeKind::Palette,
        Change::Window => ChangeKind::Window,
        Change::Note => ChangeKind::Note,
        Change::Viewer => ChangeKind::Viewer,
        Change::WorkFinished => ChangeKind::WorkFinished,
        Change::Files(_) => ChangeKind::Files,
        Change::Problems => ChangeKind::Problems,
        Change::Inbox => ChangeKind::Inbox,
        Change::Ai => ChangeKind::Ai,
    };
    if !changes.contains(&kind) {
        changes.push(kind);
    }
}
