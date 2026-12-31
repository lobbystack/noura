//! RFC 5545 `VTODO` importer and exporter mapping cleanly to Noura's
//! `type: task` schema (`docs/workspace-format/v1.md#task-and-project-types`).

use std::collections::HashMap;

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::{Offset, TimeZone};

use crate::export::{
    escape_text, format_utc, push_dated_occurrence, push_event_time, push_line, sanitize_header,
};
use crate::raw::{CustomTz, RawProp, parse_offset, scan_calendar_vtodos, scan_wr_timezone};
use crate::{
    EventTime, ImportError, ImportOptions, MAX_EVENTS, MAX_ICS_BYTES, MAX_TITLE_CHARS,
    MAX_UID_CHARS, ResolvedTz, extract_reminder, normalize_notes, parse_raw_date, truncate_chars,
};

/// Task status values matching Noura's `task` schema enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Todo,
    InProgress,
    Done,
    Cancelled,
}

impl TaskStatus {
    /// Canonical Noura frontmatter enum value.
    pub fn as_noura_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in-progress",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
        }
    }

    /// Parse a Noura frontmatter status string, defaulting unknown values to `Todo`.
    pub fn from_noura_str(raw: &str) -> Self {
        match raw.trim() {
            "completed" | "done" => Self::Done,
            "in-progress" | "in_progress" => Self::InProgress,
            "cancelled" | "canceled" => Self::Cancelled,
            _ => Self::Todo,
        }
    }

    fn from_ics(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("COMPLETED") => Self::Done,
            Some("IN-PROCESS") => Self::InProgress,
            Some("CANCELLED") => Self::Cancelled,
            _ => Self::Todo,
        }
    }

    fn as_ics(self) -> &'static str {
        match self {
            Self::Todo => "NEEDS-ACTION",
            Self::InProgress => "IN-PROCESS",
            Self::Done => "COMPLETED",
            Self::Cancelled => "CANCELLED",
        }
    }
}

/// Task priority values matching Noura's `task` schema enum (plus RFC 5545 mapping).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskPriority {
    Low,
    Medium,
    High,
}

impl TaskPriority {
    /// Canonical Noura frontmatter enum value.
    pub fn as_noura_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    fn from_ics(raw: Option<u8>) -> Self {
        match raw {
            Some(1..=4) => Self::High,
            Some(6..=9) => Self::Low,
            _ => Self::Medium,
        }
    }

    fn ics_value_from_noura(raw: &str) -> u8 {
        match raw.trim() {
            "high" | "urgent" => 1,
            "low" => 9,
            _ => 5,
        }
    }
}

/// A single imported `VTODO` ready to be written as a Noura `task` Markdown file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedTask {
    /// Task title (`SUMMARY`), empty when absent so the app supplies a localized fallback.
    pub title: String,
    /// Task body notes (`DESCRIPTION`), LF-normalized.
    pub notes: String,
    /// Mapped Noura task status (`todo`, `in-progress`, `done`, `cancelled`).
    pub status: TaskStatus,
    /// Mapped Noura task priority (`low`, `medium`, `high`).
    pub priority: TaskPriority,
    /// Due date or instant (`DUE`).
    pub due: Option<EventTime>,
    /// IANA time zone name for timed tasks.
    pub time_zone: Option<String>,
    /// Validated RFC 5545 recurrence rule without `RRULE:` prefix.
    pub repeat: Option<String>,
    /// Excluded occurrence dates (`EXDATE`).
    pub repeat_except: Vec<Date>,
    /// Relative RFC 5545 `VALARM` duration, or `"none"` for timed tasks without one.
    pub reminder: Option<String>,
    /// Source `UID`, if present.
    pub uid: Option<String>,
}

/// A Noura `task` snapshot serialized into a `VCALENDAR` containing one `VTODO`.
#[derive(Debug, Clone)]
pub struct ExportTask<'a> {
    pub uid: &'a str,
    pub title: &'a str,
    pub notes: &'a str,
    pub status: TaskStatus,
    /// Noura priority string (`"low"`, `"medium"`, `"high"`, or `"urgent"`).
    pub priority: &'a str,
    pub due: Option<EventTime>,
    pub time_zone: Option<&'a str>,
    pub repeat: Option<&'a str>,
    pub repeat_except: &'a [Date],
    pub reminder: Option<&'a str>,
    /// Completion timestamp emitted as `COMPLETED:` when `status == TaskStatus::Done`.
    pub completed_at: Option<Timestamp>,
    pub dtstamp: Timestamp,
}

/// Parse all `VTODO` entries from an iCalendar string.
pub fn import_vtodos_ics(
    input: &str,
    options: &ImportOptions,
) -> Result<Vec<ImportedTask>, ImportError> {
    if input.len() > MAX_ICS_BYTES {
        return Err(ImportError::TooLarge);
    }
    let text = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut blocks = Vec::<Vec<&str>>::new();
    let mut depth = 0usize;
    let mut current = Vec::<&str>::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VCALENDAR") {
            if depth == 0 {
                current.clear();
            }
            depth += 1;
            current.push(line);
        } else if trimmed.eq_ignore_ascii_case("END:VCALENDAR") {
            if depth > 0 {
                current.push(line);
                depth -= 1;
                if depth == 0 {
                    blocks.push(std::mem::take(&mut current));
                }
            }
        } else if depth > 0 {
            current.push(line);
        }
    }
    if blocks.is_empty() {
        return Err(ImportError::InvalidCalendar);
    }

    let mut tasks = Vec::new();
    for block in blocks {
        let (custom_tzs, raw_todos) = scan_calendar_vtodos(&block);
        if tasks.len().saturating_add(raw_todos.len()) > MAX_EVENTS {
            return Err(ImportError::TooManyEvents);
        }
        let calendar =
            calcard::icalendar::ICalendar::parse(format!("{}\r\n", block.join("\r\n"))).ok();
        let resolver = calendar.as_ref().map(|cal| cal.build_tz_resolver());
        let fallback_tz = scan_wr_timezone(&block)
            .and_then(|tzid| resolve_todo_tz(&tzid, resolver.as_ref(), &custom_tzs))
            .unwrap_or_else(|| ResolvedTz::Named(options.default_time_zone.clone()));

        for todo in raw_todos {
            let (due, due_tz) = match &todo.due {
                Some(prop) => {
                    match parse_todo_due(prop, resolver.as_ref(), &custom_tzs, &fallback_tz) {
                        Some((d, tz)) => (Some(d), tz),
                        None => continue,
                    }
                }
                None => (None, None),
            };
            let repeat = if todo.rrules.len() > 1 {
                None
            } else {
                todo.rrules
                    .first()
                    .and_then(|rule| repeats::Rule::parse(rule).map(|r| r.text()))
            };
            let time_zone = match (&due, &due_tz) {
                (Some(EventTime::Timed { .. }), Some(tz)) => {
                    if repeat.is_some() {
                        tz.iana_name()
                    } else {
                        match tz {
                            ResolvedTz::Named(zone) => zone.iana_name().map(str::to_owned),
                            ResolvedTz::Fixed(_) => None,
                        }
                    }
                }
                _ => None,
            };
            let mut repeat_except = Vec::new();
            if let Some(resolver_ref) = resolver.as_ref() {
                let ex_tz = due_tz.as_ref().unwrap_or(&fallback_tz);
                for ex_prop in &todo.exdates {
                    for item in ex_prop.value.split(',') {
                        let item = item.trim();
                        if item.is_empty() {
                            continue;
                        }
                        if let Some(date) =
                            parse_raw_date(item, ex_prop, resolver_ref, &custom_tzs, ex_tz)
                            && !repeat_except.contains(&date)
                        {
                            repeat_except.push(date);
                        }
                    }
                }
                repeat_except.sort();
            }
            let reminder = match due {
                Some(d) => extract_reminder(&todo.alarms, d.is_all_day()),
                None => None,
            };
            tasks.push(ImportedTask {
                title: todo
                    .summary
                    .map(|s| truncate_chars(&s, MAX_TITLE_CHARS))
                    .unwrap_or_default(),
                notes: todo
                    .description
                    .map(|d| normalize_notes(&d))
                    .unwrap_or_default(),
                status: TaskStatus::from_ics(todo.status.as_deref()),
                priority: TaskPriority::from_ics(todo.priority),
                due,
                time_zone,
                repeat,
                repeat_except,
                reminder,
                uid: todo.uid.map(|u| truncate_chars(&u, MAX_UID_CHARS)),
            });
        }
    }

    Ok(tasks)
}

/// Serialize one Noura task as an RFC 5545 `VCALENDAR` containing a `VTODO`.
pub fn export_task_ics(task: &ExportTask<'_>) -> String {
    let mut out = String::new();
    push_line(&mut out, "BEGIN:VCALENDAR");
    push_line(&mut out, "VERSION:2.0");
    push_line(&mut out, "PRODID:-//Noura//Tasks//EN");
    push_line(&mut out, "CALSCALE:GREGORIAN");

    let named_zone = task
        .time_zone
        .map(sanitize_header)
        .filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case("UTC"))
        .and_then(|name| TimeZone::get(&name).ok().map(|tz| (name, tz)));

    let uid = sanitize_header(task.uid);
    let title = escape_text(task.title);

    push_line(&mut out, "BEGIN:VTODO");
    push_line(&mut out, &format!("UID:{uid}"));
    push_line(&mut out, &format!("DTSTAMP:{}", format_utc(task.dtstamp)));
    if !title.is_empty() {
        push_line(&mut out, &format!("SUMMARY:{title}"));
    }
    push_line(&mut out, &format!("STATUS:{}", task.status.as_ics()));
    if task.status == TaskStatus::Done {
        let completed = task.completed_at.unwrap_or(task.dtstamp);
        push_line(&mut out, &format!("COMPLETED:{}", format_utc(completed)));
    }
    push_line(
        &mut out,
        &format!(
            "PRIORITY:{}",
            TaskPriority::ics_value_from_noura(task.priority)
        ),
    );
    if let Some(due) = task.due {
        push_event_time(&mut out, "DUE", due, named_zone.as_ref());
        if let Some(rule) = task.repeat {
            let rule = sanitize_header(rule);
            let rule = rule
                .strip_prefix("RRULE:")
                .or_else(|| rule.strip_prefix("rrule:"))
                .unwrap_or(&rule);
            if !rule.is_empty() {
                push_line(&mut out, &format!("RRULE:{rule}"));
            }
        }
        for &date in task.repeat_except {
            push_dated_occurrence(&mut out, "EXDATE", date, due, named_zone.as_ref());
        }
    }
    if !task.notes.trim_end().is_empty() {
        push_line(
            &mut out,
            &format!("DESCRIPTION:{}", escape_text(task.notes.trim_end())),
        );
    }
    if let Some(raw_reminder) = task.reminder {
        let trimmed = raw_reminder.trim();
        if !trimmed.is_empty()
            && !trimmed.eq_ignore_ascii_case("none")
            && let Some(duration) = repeats::reminder::parse_duration(trimmed)
        {
            let trigger = repeats::reminder::format_duration(duration);
            push_line(&mut out, "BEGIN:VALARM");
            push_line(&mut out, "ACTION:DISPLAY");
            push_line(&mut out, &format!("TRIGGER:{trigger}"));
            push_line(&mut out, &format!("DESCRIPTION:{title}"));
            push_line(&mut out, "END:VALARM");
        }
    }
    push_line(&mut out, "END:VTODO");
    push_line(&mut out, "END:VCALENDAR");
    out
}

fn resolve_todo_tz(
    tzid: &str,
    resolver: Option<&calcard::icalendar::timezone::TzResolver<&str>>,
    custom_tzs: &HashMap<String, CustomTz>,
) -> Option<ResolvedTz> {
    if let Some(res) = resolver {
        return crate::resolve_tz(tzid, res, custom_tzs).ok();
    }
    if let Ok(zone) = TimeZone::get(tzid) {
        return Some(ResolvedTz::Named(zone));
    }
    match custom_tzs.get(tzid) {
        Some(CustomTz::Fixed(offset)) => Some(ResolvedTz::Fixed(*offset)),
        _ => None,
    }
}

fn parse_todo_due(
    prop: &RawProp,
    resolver: Option<&calcard::icalendar::timezone::TzResolver<&str>>,
    custom_tzs: &HashMap<String, CustomTz>,
    fallback_tz: &ResolvedTz,
) -> Option<(EventTime, Option<ResolvedTz>)> {
    let raw = prop.value.trim();
    if prop.is_value_date() || raw.len() == 8 {
        if raw.len() != 8 || !raw.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let date = Date::new(
            raw[0..4].parse().ok()?,
            raw[4..6].parse().ok()?,
            raw[6..8].parse().ok()?,
        )
        .ok()?;
        return Some((EventTime::AllDay(date), None));
    }
    let (date_part, time_part) = raw.split_once('T')?;
    if date_part.len() != 8 || !date_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year = date_part[0..4].parse().ok()?;
    let month = date_part[4..6].parse().ok()?;
    let day = date_part[6..8].parse().ok()?;

    let (digits, offset_opt) = if let Some(d) = time_part.strip_suffix(['Z', 'z']) {
        (d, Some(Offset::UTC))
    } else if time_part.len() >= 11 && matches!(time_part.as_bytes()[6], b'+' | b'-') {
        (&time_part[..6], parse_offset(&time_part[6..]))
    } else {
        (time_part, None)
    };
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hour = digits[0..2].parse().ok()?;
    let minute = digits[2..4].parse().ok()?;
    let second = digits[4..6].parse().ok()?;
    let dt = DateTime::new(year, month, day, hour, minute, second, 0).ok()?;

    if let Some(offset) = offset_opt {
        let resolved = ResolvedTz::Fixed(offset);
        return Some((resolved.to_event_time(dt).ok()?, Some(resolved)));
    }
    if let Some(tzid) = prop.param("TZID") {
        let resolved = resolve_todo_tz(tzid, resolver, custom_tzs)?;
        return Some((resolved.to_event_time(dt).ok()?, Some(resolved)));
    }
    Some((
        fallback_tz.to_event_time(dt).ok()?,
        Some(fallback_tz.clone()),
    ))
}
