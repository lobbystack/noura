//! Deterministic semantic hashing of calendar event fields so formatting
//! differences or `updated` timestamp changes never trigger spurious pushes.

use jiff::civil::Date;

/// Normalized semantic snapshot of a calendar event used for conflict detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventSnapshot<'a> {
    pub title: &'a str,
    pub start: &'a str,
    pub end: Option<&'a str>,
    pub notes: &'a str,
    pub time_zone: Option<&'a str>,
    pub repeat: Option<&'a str>,
    pub repeat_except: &'a [Date],
    pub repeat_changes_json: &'a str,
    pub reminder: Option<&'a str>,
}

/// Compute a stable BLAKE3 hex hash over all synced semantic fields of an event.
pub fn event_semantic_hash(event: &EventSnapshot<'_>) -> String {
    let mut hasher = blake3::Hasher::new();
    let feed = |hasher: &mut blake3::Hasher, value: &str| {
        hasher.update(&(value.len() as u64).to_le_bytes());
        hasher.update(value.as_bytes());
    };
    feed(&mut hasher, event.title);
    feed(&mut hasher, event.start);
    feed(&mut hasher, event.end.unwrap_or(""));
    feed(&mut hasher, event.notes.trim_end());
    feed(&mut hasher, event.time_zone.unwrap_or(""));
    feed(&mut hasher, event.repeat.unwrap_or(""));
    let mut dates: Vec<String> = event.repeat_except.iter().map(Date::to_string).collect();
    dates.sort();
    dates.dedup();
    hasher.update(&(dates.len() as u64).to_le_bytes());
    for date in dates {
        feed(&mut hasher, &date);
    }
    feed(&mut hasher, event.repeat_changes_json);
    feed(&mut hasher, event.reminder.unwrap_or(""));
    hasher.finalize().to_hex().to_string()
}

/// Normalized semantic snapshot of a Noura task (`VTODO`) used for conflict
/// detection. Local-only properties (`project`, `assignee`, `source`,
/// `kanban_order`, `repeat_from`, `repeat_log`) are intentionally excluded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSnapshot<'a> {
    pub title: &'a str,
    pub notes: &'a str,
    pub status: &'a str,
    pub priority: &'a str,
    pub due: Option<&'a str>,
    pub time_zone: Option<&'a str>,
    pub repeat: Option<&'a str>,
    pub repeat_except: &'a [Date],
    pub reminder: Option<&'a str>,
}

/// Compute a stable BLAKE3 hex hash over all synced semantic fields of a task.
pub fn task_semantic_hash(task: &TaskSnapshot<'_>) -> String {
    let mut hasher = blake3::Hasher::new();
    let feed = |hasher: &mut blake3::Hasher, value: &str| {
        hasher.update(&(value.len() as u64).to_le_bytes());
        hasher.update(value.as_bytes());
    };
    feed(&mut hasher, task.title);
    feed(&mut hasher, task.notes.trim_end());
    feed(&mut hasher, task.status);
    feed(&mut hasher, task.priority);
    feed(&mut hasher, task.due.unwrap_or(""));
    feed(&mut hasher, task.time_zone.unwrap_or(""));
    feed(&mut hasher, task.repeat.unwrap_or(""));
    let mut dates: Vec<String> = task.repeat_except.iter().map(Date::to_string).collect();
    dates.sort();
    dates.dedup();
    hasher.update(&(dates.len() as u64).to_le_bytes());
    for date in dates {
        feed(&mut hasher, &date);
    }
    feed(&mut hasher, task.reminder.unwrap_or(""));
    hasher.finalize().to_hex().to_string()
}
