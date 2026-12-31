//! Kernel reminder scheduler (`docs/workspace-format/v1.md` + `reminders`
//! capability): collects upcoming reminders from enabled plugins, hands up to
//! 60 earliest reminders to OS-level scheduled delivery on macOS/Windows,
//! fires due reminders in-process on Linux, collapses missed reminders after
//! sleep or quit into a single summary notification, tracks local-only
//! 10-minute snoozes in app data, and withdraws stale notifications when items
//! change locally or via sync.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{Arc, Weak},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use jiff::Timestamp;
use parking_lot::Mutex;
use plugin_host::Reminder;
use serde::{Deserialize, Serialize};

use crate::{
    i18n::Lang,
    speech_kernel::{NotificationChosen, Notifier, SystemNotification},
};

/// How far ahead the kernel asks plugins for reminders.
pub(crate) const WINDOW: Duration = Duration::from_secs(7 * 86_400);

/// How far back the query reaches so reminders missed right before startup or
/// sleep are caught.
pub(crate) const LOOKBACK: Duration = Duration::from_secs(24 * 3_600);

/// How often the scheduling window refreshes even when no files changed.
const REFRESH_EVERY: Duration = Duration::from_secs(3_600);

/// Default local-only snooze duration (10 minutes).
const SNOOZE_DURATION: Duration = Duration::from_secs(10 * 60);

/// Maximum number of reminders handed over to OS-level scheduled delivery at
/// once (stays below macOS's 64 pending notification limit).
const OS_SCHEDULE_CAP: usize = 60;

/// Retention window for delivered reminder keys (30 days) so old entries don't
/// grow forever.
const DELIVERED_KEEP_SECS: i64 = 30 * 86_400;

/// A gap larger than this between ticks indicates sleep or a quit/reopen.
const AWAY_GAP_SECS: i64 = 90;

/// Notification action ID for local snooze.
const SNOOZE_ACTION: &str = "snooze";

/// An action the user took on a reminder notification, queued for the owning
/// plugin's worker thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReminderActed {
    pub(crate) plugin: String,
    pub(crate) id: String,
    pub(crate) object: String,
    pub(crate) action: Option<String>,
}

/// Persisted device-local reminder state (never synced into workspace files).
#[derive(Debug, Default, Serialize, Deserialize)]
struct Persisted {
    last_seen: Option<i64>,
    #[serde(default)]
    delivered: BTreeMap<String, i64>,
    #[serde(default)]
    snoozed: BTreeMap<String, Snoozed>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Snoozed {
    plugin: String,
    id: String,
    object: String,
    title: String,
    body: String,
    actions: Vec<(String, String)>,
    until: i64,
}

#[derive(Debug, Clone)]
struct Entry {
    key: String,
    plugin: String,
    id: String,
    object: String,
    title: String,
    body: String,
    actions: Vec<(String, String)>,
    at: SystemTime,
}

struct State {
    persisted: Persisted,
    /// Latest reminders per plugin, keyed by full notification key.
    by_plugin: BTreeMap<String, BTreeMap<String, Entry>>,
    /// Keys currently registered with the OS scheduler or shown live.
    os_scheduled: BTreeSet<String>,
    /// Actions waiting to be delivered to plugin workers.
    actions: Vec<ReminderActed>,
    /// Last time a window refresh ran.
    last_refresh: Option<SystemTime>,
    /// Whether we already asked for OS permission after seeing a reminder.
    permission_requested: bool,
}

/// Coordinates scheduled and missed reminders across all enabled plugins.
pub(crate) struct ReminderScheduler {
    this: Weak<Self>,
    path: PathBuf,
    notifier: Arc<dyn Notifier>,
    wake: Arc<dyn Fn() + Send + Sync>,
    state: Mutex<State>,
}

impl ReminderScheduler {
    pub(crate) fn new(
        dir: PathBuf,
        notifier: Arc<dyn Notifier>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Arc<Self> {
        let path = dir.join("state.json");
        let persisted = load_state(&path);
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            path,
            notifier,
            wake,
            state: Mutex::new(State {
                persisted,
                by_plugin: BTreeMap::new(),
                os_scheduled: BTreeSet::new(),
                actions: Vec::new(),
                last_refresh: None,
                permission_requested: false,
            }),
        })
    }

    /// The `[from, to)` RFC 3339 query window around `now`.
    pub(crate) fn query_window(now: SystemTime) -> (String, String) {
        let from = now.checked_sub(LOOKBACK).unwrap_or(UNIX_EPOCH);
        let to = now + WINDOW;
        (to_rfc3339(from), to_rfc3339(to))
    }

    /// Whether the hourly window has advanced enough to ask plugins again.
    pub(crate) fn needs_window_refresh(&self, now: SystemTime) -> bool {
        let mut state = self.state.lock();
        let due = state.last_refresh.is_none_or(|last| {
            now.duration_since(last)
                .map_or(true, |elapsed| elapsed >= REFRESH_EVERY)
        });
        if due {
            state.last_refresh = Some(now);
        }
        due
    }

    /// Replace the upcoming reminders for `plugin`, withdrawing any reminders
    /// that disappeared or moved and refreshing OS-scheduled notifications.
    pub(crate) fn sync_plugin(&self, plugin: &str, reminders: Vec<Reminder>, now: SystemTime) {
        let mut state = self.state.lock();
        let mut next = BTreeMap::new();
        for item in reminders {
            let Ok(ts) = item.at.parse::<Timestamp>() else {
                continue;
            };
            let at = system_time(ts);
            let key = reminder_key(plugin, &item.id);
            if state.persisted.delivered.contains_key(&key) {
                continue;
            }
            let effective_at = state
                .persisted
                .snoozed
                .get(&key)
                .map(|s| UNIX_EPOCH + Duration::from_secs(s.until.max(0) as u64))
                .unwrap_or(at);
            next.insert(
                key.clone(),
                Entry {
                    key,
                    plugin: plugin.to_owned(),
                    id: item.id,
                    object: item.object,
                    title: item.title,
                    body: item.body,
                    actions: item
                        .actions
                        .into_iter()
                        .map(|a| (a.id, a.label))
                        .collect(),
                    at: effective_at,
                },
            );
        }

        // Request OS permission only the first time there is a reminder to
        // schedule, never at first launch.
        if !next.is_empty() && !state.permission_requested {
            state.permission_requested = true;
            self.notifier.request_permission();
        }

        // Withdraw any previously tracked reminders for this plugin that were
        // completed, deleted, or rescheduled (including via sync).
        let previous = state.by_plugin.insert(plugin.to_owned(), next);
        if let Some(previous) = previous {
            let current = state.by_plugin.get(plugin);
            for (old_key, old_entry) in previous {
                let changed = current
                    .and_then(|map| map.get(&old_key))
                    .is_none_or(|entry| entry.at != old_entry.at || entry.title != old_entry.title);
                if changed {
                    state.os_scheduled.remove(&old_key);
                    self.notifier.withdraw(&old_key);
                }
            }
        }

        self.reconcile_os_schedule(&mut state, now);
    }

    /// Withdraw every reminder owned by `plugin` when it stops or is disabled.
    pub(crate) fn forget_plugin(&self, plugin: &str) {
        let mut state = self.state.lock();
        if let Some(removed) = state.by_plugin.remove(plugin) {
            for key in removed.keys() {
                state.os_scheduled.remove(key);
                self.notifier.withdraw(key);
            }
        }
        let snoozed_keys: Vec<String> = state
            .persisted
            .snoozed
            .iter()
            .filter(|(_, s)| s.plugin == plugin)
            .map(|(k, _)| k.clone())
            .collect();
        for key in snoozed_keys {
            state.persisted.snoozed.remove(&key);
            state.os_scheduled.remove(&key);
            self.notifier.withdraw(&key);
        }
        save_state(&self.path, &state.persisted);
    }

    /// Check for due or missed reminders at `now`.
    pub(crate) fn tick(&self, now: SystemTime, lang: Lang) {
        let now_secs = unix_secs(now);
        let mut state = self.state.lock();

        // Detect sleep / quit-and-reopen gap.
        let away = state
            .persisted
            .last_seen
            .is_some_and(|last| now_secs.saturating_sub(last) > AWAY_GAP_SECS);

        // Collect all due entries (both plugin reminders and local snoozes).
        let mut due: Vec<Entry> = Vec::new();
        for entries in state.by_plugin.values() {
            for entry in entries.values() {
                if entry.at <= now && !state.persisted.delivered.contains_key(&entry.key) {
                    due.push(entry.clone());
                }
            }
        }
        for (key, snoozed) in &state.persisted.snoozed {
            let until = UNIX_EPOCH + Duration::from_secs(snoozed.until.max(0) as u64);
            if until <= now && !due.iter().any(|e| e.key == *key) {
                due.push(Entry {
                    key: key.clone(),
                    plugin: snoozed.plugin.clone(),
                    id: snoozed.id.clone(),
                    object: snoozed.object.clone(),
                    title: snoozed.title.clone(),
                    body: snoozed.body.clone(),
                    actions: snoozed.actions.clone(),
                    at: until,
                });
            }
        }

        let mut dirty = false;
        if !due.is_empty() {
            // If the OS already scheduled and delivered these while away, mark
            // them delivered without double-firing.
            let supports_os = self.notifier.supports_scheduled();
            let mut to_show = Vec::new();
            for entry in due {
                state.persisted.snoozed.remove(&entry.key);
                if supports_os && state.os_scheduled.remove(&entry.key) {
                    state.persisted.delivered.insert(entry.key, now_secs);
                    dirty = true;
                } else {
                    to_show.push(entry);
                }
            }

            if away && to_show.len() > 1 {
                let count = to_show.len();
                for entry in &to_show {
                    state
                        .persisted
                        .delivered
                        .insert(entry.key.clone(), now_secs);
                }
                dirty = true;
                let title = missed_summary(count, lang);
                let _ = self.notifier.show(
                    SystemNotification {
                        key: format!("reminder/missed/{now_secs}"),
                        title,
                        body: String::new(),
                        actions: Vec::new(),
                    },
                    Arc::new(|_| {}),
                );
            } else {
                for entry in to_show {
                    state
                        .persisted
                        .delivered
                        .insert(entry.key.clone(), now_secs);
                    dirty = true;
                    let chosen = self.callback(&entry);
                    let _ = self.notifier.show(
                        SystemNotification {
                            key: entry.key,
                            title: entry.title,
                            body: entry.body,
                            actions: entry.actions,
                        },
                        chosen,
                    );
                }
            }
        }

        // Persist `last_seen` periodically and prune stale delivered keys.
        let update_seen = state
            .persisted
            .last_seen
            .is_none_or(|last| now_secs.saturating_sub(last) >= 30);
        if update_seen || dirty {
            state.persisted.last_seen = Some(now_secs);
            let cutoff = now_secs.saturating_sub(DELIVERED_KEEP_SECS);
            state
                .persisted
                .delivered
                .retain(|_, delivered_at| *delivered_at >= cutoff);
            save_state(&self.path, &state.persisted);
        }
    }

    /// Take queued notification clicks / Done actions for plugin workers.
    pub(crate) fn take_actions(&self) -> Vec<ReminderActed> {
        std::mem::take(&mut self.state.lock().actions)
    }

    /// Snooze a reminder for 10 minutes on this device only.
    fn snooze_entry(&self, entry: &Entry, now: SystemTime) {
        let until = now + SNOOZE_DURATION;
        let until_secs = unix_secs(until);
        let mut state = self.state.lock();
        state.persisted.delivered.remove(&entry.key);
        state.persisted.snoozed.insert(
            entry.key.clone(),
            Snoozed {
                plugin: entry.plugin.clone(),
                id: entry.id.clone(),
                object: entry.object.clone(),
                title: entry.title.clone(),
                body: entry.body.clone(),
                actions: entry.actions.clone(),
                until: until_secs,
            },
        );
        if let Some(map) = state.by_plugin.get_mut(&entry.plugin)
            && let Some(held) = map.get_mut(&entry.key)
        {
            held.at = until;
        }
        state.os_scheduled.remove(&entry.key);
        self.notifier.withdraw(&entry.key);
        self.reconcile_os_schedule(&mut state, now);
        save_state(&self.path, &state.persisted);
    }

    /// Hand over the earliest `OS_SCHEDULE_CAP` future reminders to the OS
    /// scheduler when supported (macOS / Windows).
    fn reconcile_os_schedule(&self, state: &mut State, now: SystemTime) {
        if !self.notifier.supports_scheduled() {
            return;
        }
        let mut upcoming: Vec<Entry> = state
            .by_plugin
            .values()
            .flat_map(|map| map.values())
            .filter(|entry| entry.at > now && !state.persisted.delivered.contains_key(&entry.key))
            .cloned()
            .collect();
        for (key, snoozed) in &state.persisted.snoozed {
            let until = UNIX_EPOCH + Duration::from_secs(snoozed.until.max(0) as u64);
            if until > now && !upcoming.iter().any(|e| e.key == *key) {
                upcoming.push(Entry {
                    key: key.clone(),
                    plugin: snoozed.plugin.clone(),
                    id: snoozed.id.clone(),
                    object: snoozed.object.clone(),
                    title: snoozed.title.clone(),
                    body: snoozed.body.clone(),
                    actions: snoozed.actions.clone(),
                    at: until,
                });
            }
        }
        upcoming.sort_by_key(|entry| (entry.at, entry.key.clone()));
        upcoming.truncate(OS_SCHEDULE_CAP);

        let wanted: BTreeSet<String> = upcoming.iter().map(|e| e.key.clone()).collect();
        let drop_keys: Vec<String> = state
            .os_scheduled
            .difference(&wanted)
            .cloned()
            .collect();
        for key in drop_keys {
            state.os_scheduled.remove(&key);
            self.notifier.withdraw(&key);
        }

        for entry in upcoming {
            if state.os_scheduled.contains(&entry.key) {
                continue;
            }
            let chosen = self.callback(&entry);
            let scheduled = self.notifier.schedule(
                SystemNotification {
                    key: entry.key.clone(),
                    title: entry.title,
                    body: entry.body,
                    actions: entry.actions,
                },
                entry.at,
                chosen,
            );
            if scheduled.is_ok() {
                state.os_scheduled.insert(entry.key);
            }
        }
    }

    fn callback(&self, entry: &Entry) -> NotificationChosen {
        let weak = self.this.clone();
        let entry = entry.clone();
        Arc::new(move |action| {
            let Some(scheduler) = weak.upgrade() else {
                return;
            };
            if action.as_deref() == Some(SNOOZE_ACTION) {
                scheduler.snooze_entry(&entry, SystemTime::now());
                return;
            }
            scheduler.state.lock().actions.push(ReminderActed {
                plugin: entry.plugin.clone(),
                id: entry.id.clone(),
                object: entry.object.clone(),
                action,
            });
            (scheduler.wake)();
        })
    }
}

fn reminder_key(plugin: &str, id: &str) -> String {
    format!("reminder/{plugin}/{id}")
}

fn unix_secs(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn system_time(ts: Timestamp) -> SystemTime {
    let secs = ts.as_second();
    if secs >= 0 {
        UNIX_EPOCH + Duration::from_secs(secs as u64)
    } else {
        UNIX_EPOCH
    }
}

fn to_rfc3339(time: SystemTime) -> String {
    let secs = unix_secs(time);
    Timestamp::from_second(secs)
        .map(|ts| ts.to_string())
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

fn missed_summary(count: usize, lang: Lang) -> String {
    match lang {
        Lang::En => format!("{count} reminders while you were away."),
        Lang::Fr => format!("{count} rappels pendant votre absence."),
        Lang::Es => format!("{count} recordatorios mientras no estabas."),
    }
}

fn load_state(path: &Path) -> Persisted {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save_state(path: &Path, persisted: &Persisted) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec(persisted) {
        let _ = std::fs::write(path, bytes);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use plugin_host::ReminderAction;

    use super::*;

    #[derive(Default)]
    struct FakeNotifier {
        supports_os: bool,
        permission_asks: AtomicUsize,
        shown: Mutex<Vec<SystemNotification>>,
        scheduled: Mutex<Vec<(SystemNotification, SystemTime)>>,
        withdrawn: Mutex<Vec<String>>,
        callbacks: Mutex<BTreeMap<String, NotificationChosen>>,
    }

    impl Notifier for FakeNotifier {
        fn show(
            &self,
            notification: SystemNotification,
            chosen: NotificationChosen,
        ) -> Result<(), String> {
            self.callbacks
                .lock()
                .insert(notification.key.clone(), chosen);
            self.shown.lock().push(notification);
            Ok(())
        }

        fn withdraw(&self, key: &str) {
            self.withdrawn.lock().push(key.to_owned());
        }

        fn request_permission(&self) {
            self.permission_asks.fetch_add(1, Ordering::SeqCst);
        }

        fn schedule(
            &self,
            notification: SystemNotification,
            at: SystemTime,
            chosen: NotificationChosen,
        ) -> Result<(), String> {
            self.callbacks
                .lock()
                .insert(notification.key.clone(), chosen);
            self.scheduled.lock().push((notification, at));
            Ok(())
        }

        fn supports_scheduled(&self) -> bool {
            self.supports_os
        }
    }

    fn reminder(id: &str, at: SystemTime, title: &str) -> Reminder {
        Reminder {
            id: id.to_owned(),
            at: to_rfc3339(at),
            title: title.to_owned(),
            body: String::new(),
            object: format!("task_{id}"),
            actions: vec![
                ReminderAction {
                    id: "done".to_owned(),
                    label: "Done".to_owned(),
                },
                ReminderAction {
                    id: "snooze".to_owned(),
                    label: "Snooze".to_owned(),
                },
            ],
        }
    }

    #[test]
    fn asks_permission_only_when_first_reminder_arrives_and_withdraws_on_sync() {
        let dir = tempfile::tempdir().unwrap();
        let notifier = Arc::new(FakeNotifier {
            supports_os: true,
            ..Default::default()
        });
        let scheduler =
            ReminderScheduler::new(dir.path().to_owned(), notifier.clone(), Arc::new(|| {}));
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);

        scheduler.sync_plugin("tasks", Vec::new(), now);
        assert_eq!(notifier.permission_asks.load(Ordering::SeqCst), 0);

        scheduler.sync_plugin(
            "tasks",
            vec![reminder("a", now + Duration::from_secs(300), "Pay rent")],
            now,
        );
        assert_eq!(notifier.permission_asks.load(Ordering::SeqCst), 1);
        assert_eq!(notifier.scheduled.lock().len(), 1);

        // Task completed on another device -> sync returns empty -> withdraws!
        scheduler.sync_plugin("tasks", Vec::new(), now);
        assert_eq!(
            *notifier.withdrawn.lock(),
            vec!["reminder/tasks/a".to_owned()]
        );
    }

    #[test]
    fn caps_os_scheduled_notifications_at_60() {
        let dir = tempfile::tempdir().unwrap();
        let notifier = Arc::new(FakeNotifier {
            supports_os: true,
            ..Default::default()
        });
        let scheduler =
            ReminderScheduler::new(dir.path().to_owned(), notifier.clone(), Arc::new(|| {}));
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let many: Vec<Reminder> = (1..=80)
            .map(|i| reminder(&format!("r{i}"), now + Duration::from_secs(i * 60), "Ping"))
            .collect();
        scheduler.sync_plugin("tasks", many, now);
        assert_eq!(notifier.scheduled.lock().len(), OS_SCHEDULE_CAP);
    }

    #[test]
    fn collapses_multiple_missed_reminders_after_sleep_into_one_summary() {
        let dir = tempfile::tempdir().unwrap();
        let notifier = Arc::new(FakeNotifier::default());
        let scheduler =
            ReminderScheduler::new(dir.path().to_owned(), notifier.clone(), Arc::new(|| {}));
        let t0 = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        scheduler.tick(t0, Lang::En);

        let items = vec![
            reminder("1", t0 + Duration::from_secs(60), "One"),
            reminder("2", t0 + Duration::from_secs(120), "Two"),
            reminder("3", t0 + Duration::from_secs(180), "Three"),
        ];
        scheduler.sync_plugin("tasks", items, t0);
        // Simulate wake after 10 minutes of sleep.
        scheduler.tick(t0 + Duration::from_secs(600), Lang::En);
        let shown = notifier.shown.lock();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].title, "3 reminders while you were away.");
    }

    #[test]
    fn snooze_reschedules_locally_and_done_queues_plugin_action() {
        let dir = tempfile::tempdir().unwrap();
        let notifier = Arc::new(FakeNotifier::default());
        let scheduler =
            ReminderScheduler::new(dir.path().to_owned(), notifier.clone(), Arc::new(|| {}));
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        scheduler.sync_plugin(
            "tasks",
            vec![reminder("x", now, "Stand up")],
            now,
        );
        scheduler.tick(now, Lang::En);
        assert_eq!(notifier.shown.lock().len(), 1);

        // Press Snooze -> stays local, no plugin action queued.
        let cb = notifier
            .callbacks
            .lock()
            .get("reminder/tasks/x")
            .cloned()
            .unwrap();
        cb(Some("snooze".to_owned()));
        assert!(scheduler.take_actions().is_empty());

        // Press Done -> queues plugin action.
        cb(Some("done".to_owned()));
        let actions = scheduler.take_actions();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].plugin, "tasks");
        assert_eq!(actions[0].action.as_deref(), Some("done"));
    }
}
