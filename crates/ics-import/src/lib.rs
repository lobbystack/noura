//! In-memory importer and exporter for iCalendar (`.ics`, RFC 5545) files into
//! Noura's calendar event representation (`docs/workspace-format/v1.md#calendar-types`).
//!
//! This crate touches no filesystem and performs no writes; callers receive
//! parsed events and a list of skipped entries to save with Noura's own
//! workspace services.

mod export;
mod raw;
mod vtodo;

use std::collections::HashMap;

use calcard::common::PartialDateTime;
use calcard::common::timezone::Tz;
use calcard::icalendar::timezone::TzResolver;
use calcard::icalendar::{
    ICalendar, ICalendarComponent, ICalendarComponentType, ICalendarDuration, ICalendarEntry,
    ICalendarParameterName, ICalendarParameterValue, ICalendarProperty, ICalendarStatus,
    ICalendarValue, ICalendarValueType,
};
use jiff::civil::{Date, DateTime};
use jiff::tz::{Offset, TimeZone};
use jiff::{SignedDuration, Span, Timestamp};
use thiserror::Error;

use crate::raw::{CustomTz, RawAlarm, RawEvent, RawProp};

pub use crate::export::{ExportEvent, export_event_ics};
pub use crate::vtodo::{
    ExportTask, ImportedTask, TaskPriority, TaskStatus, export_task_ics, import_vtodos_ics,
};

/// Maximum accepted `.ics` input size (16 MiB).
pub const MAX_ICS_BYTES: usize = 16 * 1024 * 1024;

/// Maximum number of `VEVENT` components accepted in one import.
pub const MAX_EVENTS: usize = 10_000;

/// Maximum length of an imported event title, in Unicode scalar values.
pub const MAX_TITLE_CHARS: usize = 512;

/// Maximum length of an imported event description, in UTF-8 bytes.
pub const MAX_NOTES_BYTES: usize = 256 * 1024;

/// Maximum length of an imported event location, in Unicode scalar values.
pub const MAX_LOCATION_CHARS: usize = 1_024;

/// Maximum length of an imported `UID`, in Unicode scalar values.
pub const MAX_UID_CHARS: usize = 512;

/// Options controlling how ambiguous `.ics` entries are interpreted.
///
/// There is intentionally no `Default` implementation so callers always pass
/// an explicit fallback time zone (typically the device's system time zone)
/// rather than silently falling back to UTC.
#[derive(Debug, Clone)]
pub struct ImportOptions {
    /// Time zone used for floating local datetimes (no `Z` and no `TZID`)
    /// when a `VCALENDAR` block does not declare `X-WR-TIMEZONE`.
    pub default_time_zone: TimeZone,
}

impl ImportOptions {
    /// Build options using `time_zone` as the fallback for floating local datetimes.
    pub fn with_time_zone(time_zone: TimeZone) -> Self {
        Self {
            default_time_zone: time_zone,
        }
    }
}

/// The start or end of an imported event, matching Noura's `date` property rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventTime {
    /// An all-day date (`YYYY-MM-DD`). For an event's `end`, this is exclusive
    /// (the day after its last day), matching both RFC 5545 and Noura.
    AllDay(Date),
    /// A timed instant paired with its UTC offset for RFC 3339 serialization.
    Timed {
        timestamp: Timestamp,
        offset: Offset,
    },
}

impl EventTime {
    /// Whether this value represents an all-day date rather than a timed instant.
    pub fn is_all_day(&self) -> bool {
        matches!(self, Self::AllDay(_))
    }

    /// The civil date of this value in its own offset (or directly for all-day).
    pub fn local_date(&self) -> Date {
        match *self {
            Self::AllDay(date) => date,
            Self::Timed { timestamp, offset } => offset.to_datetime(timestamp).date(),
        }
    }

    /// Format this value as Noura stores it in frontmatter:
    /// - All-day: `YYYY-MM-DD`
    /// - UTC timed: `YYYY-MM-DDTHH:MM:SSZ`
    /// - Offset timed: `YYYY-MM-DDTHH:MM:SS±HH:MM`
    pub fn to_noura_string(&self) -> String {
        match *self {
            Self::AllDay(date) => {
                format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
            }
            Self::Timed { timestamp, offset } => {
                let dt = offset.to_datetime(timestamp);
                if offset == Offset::UTC {
                    format!(
                        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
                        dt.year(),
                        dt.month(),
                        dt.day(),
                        dt.hour(),
                        dt.minute(),
                        dt.second()
                    )
                } else {
                    let secs = offset.seconds();
                    let sign = if secs < 0 { '-' } else { '+' };
                    let abs = secs.unsigned_abs();
                    let hours = abs / 3600;
                    let minutes = (abs % 3600) / 60;
                    format!(
                        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{hours:02}:{minutes:02}",
                        dt.year(),
                        dt.month(),
                        dt.day(),
                        dt.hour(),
                        dt.minute(),
                        dt.second()
                    )
                }
            }
        }
    }
}

/// One changed occurrence (`RECURRENCE-ID` override) of a repeating event,
/// stored in Noura's `repeat_changes` list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventChange {
    /// Original occurrence date in the master series' time zone.
    pub date: Date,
    /// Replacement start date or instant.
    pub start: EventTime,
    /// Replacement end date or instant, if specified.
    pub end: Option<EventTime>,
    /// Override title when different from the master event's title.
    pub title: Option<String>,
}

/// A single imported event ready to be written as a Noura `event` Markdown file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedEvent {
    /// Event title (`SUMMARY`), left empty when absent or blank so the app can
    /// supply its localized fallback.
    pub title: String,
    /// Event start date or instant.
    pub start: EventTime,
    /// Event end date or instant, or `None` when omitted (Noura treats missing
    /// end as 1 day for all-day events and 30 minutes for timed events).
    pub end: Option<EventTime>,
    /// Event body notes (`DESCRIPTION`), with normalized LF line endings.
    pub notes: String,
    /// Event location (`LOCATION`), if present and non-empty.
    pub location: Option<String>,
    /// Source `UID`, if present.
    pub uid: Option<String>,
    /// IANA time zone name for timed events when known (`time_zone` property).
    pub time_zone: Option<String>,
    /// RFC 5545 recurrence rule without the `RRULE:` prefix (`repeat` property).
    pub repeat: Option<String>,
    /// Excluded occurrence dates (`EXDATE` and cancelled `RECURRENCE-ID` overrides).
    pub repeat_except: Vec<Date>,
    /// Changed occurrences (`RECURRENCE-ID` overrides).
    pub repeat_changes: Vec<EventChange>,
    /// RFC 5545 relative duration (`reminder` property), or `"none"` when an
    /// imported timed event has no valid relative `VALARM`.
    pub reminder: Option<String>,
}

impl ImportedEvent {
    /// Format `start` as Noura stores it in frontmatter.
    pub fn start_string(&self) -> String {
        self.start.to_noura_string()
    }

    /// Format `end` as Noura stores it in frontmatter, if present.
    pub fn end_string(&self) -> Option<String> {
        self.end.as_ref().map(EventTime::to_noura_string)
    }
}

/// Why a `VEVENT` was skipped instead of imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkippedReason {
    /// The event uses an unsupported recurrence (`RDATE`, multiple `RRULE`s,
    /// unsupported `RRULE` part/frequency, or an orphaned `RECURRENCE-ID`).
    Recurring,
    /// The event has `STATUS:CANCELLED`.
    Cancelled,
    /// The event has no `DTSTART`.
    MissingStart,
    /// `DTSTART` could not be converted into a valid calendar date or instant.
    InvalidStart,
    /// `DTSTART` or `DTEND` referenced a `TZID` that could not be resolved.
    UnknownTimeZone(String),
    /// A custom `VTIMEZONE` uses `DAYLIGHT`, multiple `STANDARD` blocks, or
    /// transition rules that cannot be collapsed to a constant offset.
    UnsupportedTimeZone(String),
    /// `DTEND` or `DURATION` was malformed, mismatched kind with `DTSTART`, or
    /// ended before `DTSTART`.
    InvalidEnd,
}

/// Record of a `VEVENT` that was not imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedEvent {
    pub uid: Option<String>,
    pub title: Option<String>,
    pub reason: SkippedReason,
}

/// Output of importing one `.ics` document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportResult {
    /// First non-empty `X-WR-CALNAME` seen across the document's `VCALENDAR` blocks.
    pub calendar_name: Option<String>,
    /// Successfully imported events in file order.
    pub events: Vec<ImportedEvent>,
    /// Events that were intentionally skipped or malformed.
    pub skipped: Vec<SkippedEvent>,
}

/// Fatal errors when the input cannot be parsed as an iCalendar file at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ImportError {
    #[error("The calendar file is too large to import.")]
    TooLarge,
    #[error("The calendar file contains too many events to import.")]
    TooManyEvents,
    #[error("The calendar file is not valid UTF-8.")]
    InvalidUtf8,
    #[error("The file could not be parsed as an iCalendar document.")]
    InvalidCalendar,
}

/// Parse an `.ics` file from raw UTF-8 bytes (with an optional leading BOM).
pub fn import_ics_bytes(
    bytes: &[u8],
    options: &ImportOptions,
) -> Result<ImportResult, ImportError> {
    if bytes.len() > MAX_ICS_BYTES {
        return Err(ImportError::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| ImportError::InvalidUtf8)?;
    import_ics(text, options)
}

/// Parse an `.ics` document from a UTF-8 string (with an optional leading BOM).
///
/// Multiple top-level `VCALENDAR` blocks are parsed independently so each keeps
/// its own `VTIMEZONE` table, `X-WR-TIMEZONE`, and `X-WR-CALNAME`.
pub fn import_ics(input: &str, options: &ImportOptions) -> Result<ImportResult, ImportError> {
    if input.len() > MAX_ICS_BYTES {
        return Err(ImportError::TooLarge);
    }
    let text = input.strip_prefix('\u{feff}').unwrap_or(input);
    let blocks = raw::split_calendars(text);
    if blocks.is_empty() {
        return Err(ImportError::InvalidCalendar);
    }

    let total_raw_events: usize = blocks.iter().map(|block| block.events.len()).sum();
    if total_raw_events > MAX_EVENTS {
        return Err(ImportError::TooManyEvents);
    }

    let mut calendar_name = None;
    let mut events = Vec::new();
    let mut skipped = Vec::new();

    for block in blocks {
        let calendar = ICalendar::parse(&block.source).map_err(|_| ImportError::InvalidCalendar)?;
        if !calendar
            .components
            .iter()
            .any(|comp| comp.component_type == ICalendarComponentType::VCalendar)
        {
            return Err(ImportError::InvalidCalendar);
        }

        let resolver = calendar.build_tz_resolver();
        let root = calendar
            .components
            .iter()
            .find(|comp| comp.component_type == ICalendarComponentType::VCalendar);

        if calendar_name.is_none() {
            calendar_name = root.and_then(|comp| {
                non_empty_prop(comp, &ICalendarProperty::Other("X-WR-CALNAME".into()))
                    .map(|name| truncate_chars(&name, MAX_TITLE_CHARS))
            });
        }

        let fallback_tz = match root.and_then(|comp| {
            non_empty_prop(comp, &ICalendarProperty::Other("X-WR-TIMEZONE".into()))
        }) {
            Some(tzid) => resolve_tz(&tzid, &resolver, &block.custom_tzs)
                .ok()
                .unwrap_or_else(|| ResolvedTz::Named(options.default_time_zone.clone())),
            None => ResolvedTz::Named(options.default_time_zone.clone()),
        };

        let calcard_events: Vec<&ICalendarComponent> = calendar
            .components
            .iter()
            .filter(|comp| comp.component_type == ICalendarComponentType::VEvent)
            .collect();

        if calcard_events.len() > MAX_EVENTS
            || events
                .len()
                .saturating_add(calcard_events.len())
                .saturating_add(skipped.len())
                > MAX_EVENTS
        {
            return Err(ImportError::TooManyEvents);
        }

        let mut master_index: HashMap<String, usize> = HashMap::new();
        let mut master_tzs: HashMap<String, Option<ResolvedTz>> = HashMap::new();
        let mut overrides: Vec<(&ICalendarComponent, Option<&RawEvent>)> = Vec::new();

        for (idx, comp) in calcard_events.iter().enumerate() {
            let raw_event =
                (block.events.len() == calcard_events.len()).then(|| &block.events[idx]);

            let is_override = raw_event.is_some_and(|raw| raw.recurrence_id.is_some());
            if is_override {
                overrides.push((comp, raw_event));
                continue;
            }

            match convert_event(comp, raw_event, &resolver, &block.custom_tzs, &fallback_tz) {
                Ok((event, start_tz)) => {
                    let event_idx = events.len();
                    if event.repeat.is_some()
                        && let Some(uid) = &event.uid
                    {
                        master_index.entry(uid.clone()).or_insert(event_idx);
                        master_tzs.entry(uid.clone()).or_insert(start_tz);
                    }
                    events.push(event);
                }
                Err(skip) => skipped.push(skip),
            }
        }

        // Attach RECURRENCE-ID overrides to their matching master series.
        for (comp, raw_event) in overrides {
            let Some(raw) = raw_event else {
                continue;
            };
            let uid = non_empty_prop(comp, &ICalendarProperty::Uid)
                .or_else(|| raw.uid.clone())
                .map(|s| truncate_chars(&s, MAX_UID_CHARS));
            let title = non_empty_prop(comp, &ICalendarProperty::Summary)
                .or_else(|| raw.summary.clone())
                .map(|s| truncate_chars(&s, MAX_TITLE_CHARS));
            let skip = |reason| SkippedEvent {
                uid: uid.clone(),
                title: title.clone(),
                reason,
            };

            let Some(rec_prop) = &raw.recurrence_id else {
                skipped.push(skip(SkippedReason::Recurring));
                continue;
            };
            let Some(uid_key) = uid.as_deref() else {
                skipped.push(skip(SkippedReason::Recurring));
                continue;
            };
            let Some(&idx) = master_index.get(uid_key) else {
                skipped.push(skip(SkippedReason::Recurring));
                continue;
            };
            let master_tz = master_tzs.get(uid_key).and_then(Clone::clone);
            let Some(orig_date) = parse_raw_date(
                &rec_prop.value,
                rec_prop,
                &resolver,
                &block.custom_tzs,
                master_tz.as_ref().unwrap_or(&fallback_tz),
            ) else {
                skipped.push(skip(SkippedReason::Recurring));
                continue;
            };

            let is_cancelled = comp.status() == Some(&ICalendarStatus::Cancelled)
                || raw.status.as_deref() == Some("CANCELLED");
            if is_cancelled {
                let list = &mut events[idx].repeat_except;
                if !list.contains(&orig_date) {
                    list.push(orig_date);
                    list.sort();
                }
                continue;
            }

            let Some(start_entry) = comp.property(&ICalendarProperty::Dtstart) else {
                skipped.push(skip(SkippedReason::MissingStart));
                continue;
            };
            let (start, start_tz) =
                match parse_event_time(start_entry, &resolver, &block.custom_tzs, &fallback_tz) {
                    Ok(parsed) => parsed,
                    Err(reason) => {
                        skipped.push(skip(reason));
                        continue;
                    }
                };
            let end = match parse_end(
                comp,
                raw_event,
                start,
                start_tz.as_ref(),
                &resolver,
                &block.custom_tzs,
                &fallback_tz,
            ) {
                Ok(end) => end,
                Err(reason) => {
                    skipped.push(skip(reason));
                    continue;
                }
            };
            let override_title = title.filter(|t| !t.is_empty() && t != &events[idx].title);

            let changes = &mut events[idx].repeat_changes;
            if let Some(existing) = changes.iter_mut().find(|c| c.date == orig_date) {
                existing.start = start;
                existing.end = end;
                existing.title = override_title;
            } else {
                changes.push(EventChange {
                    date: orig_date,
                    start,
                    end,
                    title: override_title,
                });
                changes.sort_by_key(|c| c.date);
            }
        }
    }

    Ok(ImportResult {
        calendar_name,
        events,
        skipped,
    })
}

#[derive(Debug, Clone)]
enum ResolvedTz {
    Named(TimeZone),
    Fixed(Offset),
}

impl ResolvedTz {
    fn iana_name(&self) -> Option<String> {
        match self {
            Self::Named(tz) => tz.iana_name().map(str::to_owned),
            Self::Fixed(offset) if *offset == Offset::UTC => Some("UTC".to_owned()),
            Self::Fixed(_) => None,
        }
    }

    fn to_event_time(&self, dt: DateTime) -> Result<EventTime, ()> {
        match self {
            Self::Named(tz) => {
                let zoned = tz.to_zoned(dt).map_err(|_| ())?;
                Ok(EventTime::Timed {
                    timestamp: zoned.timestamp(),
                    offset: zoned.offset(),
                })
            }
            Self::Fixed(offset) => {
                let timestamp = offset.to_timestamp(dt).map_err(|_| ())?;
                Ok(EventTime::Timed {
                    timestamp,
                    offset: *offset,
                })
            }
        }
    }

    fn civil_date_of(&self, ts: Timestamp) -> Date {
        match self {
            Self::Named(tz) => ts.to_zoned(tz.clone()).date(),
            Self::Fixed(offset) => offset.to_datetime(ts).date(),
        }
    }

    /// Add `days` using calendar-day arithmetic (keeping local clock time across
    /// DST transitions when the zone is named), then add `time_seconds` as exact
    /// elapsed seconds.
    fn add_duration(
        &self,
        start: EventTime,
        days: i64,
        time_seconds: i64,
    ) -> Result<EventTime, ()> {
        let EventTime::Timed { timestamp, offset } = start else {
            return Err(());
        };
        match self {
            Self::Named(tz) => {
                let start_zoned = timestamp.to_zoned(tz.clone());
                let after_days = if days != 0 {
                    start_zoned
                        .checked_add(Span::new().days(days))
                        .map_err(|_| ())?
                } else {
                    start_zoned
                };
                let end_ts = if time_seconds != 0 {
                    after_days
                        .timestamp()
                        .checked_add(SignedDuration::from_secs(time_seconds))
                        .map_err(|_| ())?
                } else {
                    after_days.timestamp()
                };
                Ok(EventTime::Timed {
                    timestamp: end_ts,
                    offset: tz.to_offset(end_ts),
                })
            }
            Self::Fixed(_) => {
                let total_seconds = days
                    .checked_mul(86_400)
                    .and_then(|s| s.checked_add(time_seconds))
                    .ok_or(())?;
                let end_ts = timestamp
                    .checked_add(SignedDuration::from_secs(total_seconds))
                    .map_err(|_| ())?;
                Ok(EventTime::Timed {
                    timestamp: end_ts,
                    offset,
                })
            }
        }
    }
}

fn resolve_tz(
    tzid: &str,
    resolver: &TzResolver<&str>,
    custom_tzs: &HashMap<String, CustomTz>,
) -> Result<ResolvedTz, SkippedReason> {
    if let Some(tz) = resolver.resolve(tzid) {
        match tz {
            Tz::Tz(ctz) => {
                if let Ok(zone) = TimeZone::get(ctz.name()) {
                    return Ok(ResolvedTz::Named(zone));
                }
            }
            Tz::Fixed(fixed) => {
                // Verify the raw VTIMEZONE wasn't collapsed across DAYLIGHT transitions.
                if matches!(custom_tzs.get(tzid), Some(CustomTz::Unsupported)) {
                    return Err(SkippedReason::UnsupportedTimeZone(tzid.to_owned()));
                }
                if let Ok(offset) = Offset::from_seconds(fixed.local_minus_utc()) {
                    return Ok(ResolvedTz::Fixed(offset));
                }
            }
            Tz::Floating => {}
        }
    }
    if let Ok(zone) = TimeZone::get(tzid) {
        return Ok(ResolvedTz::Named(zone));
    }
    match custom_tzs.get(tzid) {
        Some(CustomTz::Fixed(offset)) => Ok(ResolvedTz::Fixed(*offset)),
        Some(CustomTz::Unsupported) => Err(SkippedReason::UnsupportedTimeZone(tzid.to_owned())),
        None => Err(SkippedReason::UnknownTimeZone(tzid.to_owned())),
    }
}

fn partial_offset(pdt: &PartialDateTime) -> Option<Offset> {
    let hours = i32::from(pdt.tz_hour?);
    let minutes = i32::from(pdt.tz_minute.unwrap_or(0));
    let mut seconds = hours
        .checked_mul(3600)?
        .checked_add(minutes.checked_mul(60)?)?;
    if pdt.tz_minus {
        seconds = -seconds;
    }
    Offset::from_seconds(seconds).ok()
}

fn partial_date(pdt: &PartialDateTime) -> Option<Date> {
    let year = i16::try_from(pdt.year?).ok()?;
    let month = i8::try_from(pdt.month?).ok()?;
    let day = i8::try_from(pdt.day?).ok()?;
    Date::new(year, month, day).ok()
}

fn partial_datetime(pdt: &PartialDateTime) -> Option<DateTime> {
    let date = partial_date(pdt)?;
    let hour = i8::try_from(pdt.hour.unwrap_or(0)).ok()?;
    let minute = i8::try_from(pdt.minute.unwrap_or(0)).ok()?;
    let second = i8::try_from(pdt.second.unwrap_or(0)).ok()?;
    DateTime::new(
        date.year(),
        date.month(),
        date.day(),
        hour,
        minute,
        second,
        0,
    )
    .ok()
}

fn has_value_date(entry: &ICalendarEntry) -> bool {
    entry.parameters(&ICalendarParameterName::Value).any(|val| {
        matches!(
            val,
            ICalendarParameterValue::Value(ICalendarValueType::Date)
        )
    })
}

fn non_empty_prop(comp: &ICalendarComponent, prop: &ICalendarProperty) -> Option<String> {
    let text = comp
        .property(prop)
        .and_then(|entry| entry.values.first())
        .and_then(ICalendarValue::as_text)?;
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn normalize_notes(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    truncate_bytes(normalized.trim_end(), MAX_NOTES_BYTES)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

fn truncate_bytes(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let mut end = max_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

fn parse_event_time(
    entry: &ICalendarEntry,
    resolver: &TzResolver<&str>,
    custom_tzs: &HashMap<String, CustomTz>,
    fallback_tz: &ResolvedTz,
) -> Result<(EventTime, Option<ResolvedTz>), SkippedReason> {
    let Some(pdt) = entry
        .values
        .first()
        .and_then(ICalendarValue::as_partial_date_time)
    else {
        return Err(SkippedReason::InvalidStart);
    };

    if has_value_date(entry) || pdt.hour.is_none() {
        let date = partial_date(pdt).ok_or(SkippedReason::InvalidStart)?;
        return Ok((EventTime::AllDay(date), None));
    }

    let dt = partial_datetime(pdt).ok_or(SkippedReason::InvalidStart)?;
    if let Some(offset) = partial_offset(pdt) {
        let resolved = ResolvedTz::Fixed(offset);
        let time = resolved
            .to_event_time(dt)
            .map_err(|()| SkippedReason::InvalidStart)?;
        return Ok((time, Some(resolved)));
    }

    if let Some(tzid) = entry.tz_id() {
        let resolved = resolve_tz(tzid, resolver, custom_tzs)?;
        let time = resolved
            .to_event_time(dt)
            .map_err(|()| SkippedReason::InvalidStart)?;
        return Ok((time, Some(resolved)));
    }

    let time = fallback_tz
        .to_event_time(dt)
        .map_err(|()| SkippedReason::InvalidStart)?;
    Ok((time, Some(fallback_tz.clone())))
}

fn parse_end(
    comp: &ICalendarComponent,
    raw_event: Option<&RawEvent>,
    start: EventTime,
    start_tz: Option<&ResolvedTz>,
    resolver: &TzResolver<&str>,
    custom_tzs: &HashMap<String, CustomTz>,
    fallback_tz: &ResolvedTz,
) -> Result<Option<EventTime>, SkippedReason> {
    if let Some(end_entry) = comp.property(&ICalendarProperty::Dtend) {
        let (end_time, _) = parse_event_time(end_entry, resolver, custom_tzs, fallback_tz)
            .map_err(|reason| match reason {
                SkippedReason::UnknownTimeZone(tz) => SkippedReason::UnknownTimeZone(tz),
                SkippedReason::UnsupportedTimeZone(tz) => SkippedReason::UnsupportedTimeZone(tz),
                _ => SkippedReason::InvalidEnd,
            })?;
        match (start, end_time) {
            (EventTime::AllDay(s), EventTime::AllDay(e)) => {
                if e < s {
                    return Err(SkippedReason::InvalidEnd);
                }
                Ok((e > s).then_some(end_time))
            }
            (EventTime::Timed { timestamp: s, .. }, EventTime::Timed { timestamp: e, .. }) => {
                if e < s {
                    return Err(SkippedReason::InvalidEnd);
                }
                Ok(Some(end_time))
            }
            _ => Err(SkippedReason::InvalidEnd),
        }
    } else if let Some(dur_entry) = comp.property(&ICalendarProperty::Duration) {
        let Some(ICalendarValue::Duration(dur)) = dur_entry.values.first() else {
            return Err(SkippedReason::InvalidEnd);
        };
        apply_duration(start, start_tz, dur).map_err(|()| SkippedReason::InvalidEnd)
    } else if raw_event.is_some_and(|raw| raw.has_duration) {
        // The raw VEVENT had a DURATION line that calcard rejected or dropped.
        Err(SkippedReason::InvalidEnd)
    } else {
        Ok(None)
    }
}

fn convert_event(
    comp: &ICalendarComponent,
    raw_event: Option<&RawEvent>,
    resolver: &TzResolver<&str>,
    custom_tzs: &HashMap<String, CustomTz>,
    fallback_tz: &ResolvedTz,
) -> Result<(ImportedEvent, Option<ResolvedTz>), SkippedEvent> {
    let uid = non_empty_prop(comp, &ICalendarProperty::Uid)
        .or_else(|| raw_event.and_then(|raw| raw.uid.clone()))
        .map(|s| truncate_chars(&s, MAX_UID_CHARS));
    let raw_title = non_empty_prop(comp, &ICalendarProperty::Summary)
        .or_else(|| raw_event.and_then(|raw| raw.summary.clone()))
        .map(|s| truncate_chars(&s, MAX_TITLE_CHARS));
    let skip = |reason| SkippedEvent {
        uid: uid.clone(),
        title: raw_title.clone(),
        reason,
    };

    if comp.status() == Some(&ICalendarStatus::Cancelled)
        || raw_event.and_then(|raw| raw.status.as_deref()) == Some("CANCELLED")
    {
        return Err(skip(SkippedReason::Cancelled));
    }

    let repeat = if let Some(raw) = raw_event {
        if raw.has_rdate || raw.rrules.len() > 1 {
            return Err(skip(SkippedReason::Recurring));
        }
        if let Some(rrule_text) = raw.rrules.first() {
            let parsed =
                repeats::Rule::parse(rrule_text).ok_or_else(|| skip(SkippedReason::Recurring))?;
            Some(parsed.text())
        } else {
            None
        }
    } else if comp.is_recurrent_or_override() {
        return Err(skip(SkippedReason::Recurring));
    } else {
        None
    };

    let start_entry = comp
        .property(&ICalendarProperty::Dtstart)
        .ok_or_else(|| skip(SkippedReason::MissingStart))?;
    let (start, start_tz) =
        parse_event_time(start_entry, resolver, custom_tzs, fallback_tz).map_err(skip)?;

    let end = parse_end(
        comp,
        raw_event,
        start,
        start_tz.as_ref(),
        resolver,
        custom_tzs,
        fallback_tz,
    )
    .map_err(skip)?;

    let notes = comp
        .property(&ICalendarProperty::Description)
        .and_then(|entry| entry.values.first())
        .and_then(ICalendarValue::as_text)
        .map(normalize_notes)
        .unwrap_or_default();
    let location = non_empty_prop(comp, &ICalendarProperty::Location)
        .map(|s| truncate_chars(&s, MAX_LOCATION_CHARS));

    let time_zone = match (&start, &start_tz) {
        (EventTime::Timed { .. }, Some(tz)) => {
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
    if let Some(raw) = raw_event {
        let ex_tz = start_tz.as_ref().unwrap_or(fallback_tz);
        for ex_prop in &raw.exdates {
            for item in ex_prop.value.split(',') {
                let item = item.trim();
                if item.is_empty() {
                    continue;
                }
                if let Some(date) = parse_raw_date(item, ex_prop, resolver, custom_tzs, ex_tz)
                    && !repeat_except.contains(&date)
                {
                    repeat_except.push(date);
                }
            }
        }
        repeat_except.sort();
    }

    let reminder = extract_reminder(
        raw_event.map(|raw| raw.alarms.as_slice()).unwrap_or(&[]),
        start.is_all_day(),
    );

    Ok((
        ImportedEvent {
            title: raw_title.unwrap_or_default(),
            start,
            end,
            notes,
            location,
            uid,
            time_zone,
            repeat,
            repeat_except,
            repeat_changes: Vec::new(),
            reminder,
        },
        start_tz,
    ))
}

fn extract_reminder(alarms: &[RawAlarm], is_all_day: bool) -> Option<String> {
    for alarm in alarms {
        let action_ok = alarm
            .action
            .as_deref()
            .is_some_and(|a| matches!(a, "DISPLAY" | "AUDIO"));
        if !action_ok {
            continue;
        }
        let Some(trigger) = &alarm.trigger else {
            continue;
        };
        if trigger.is_value_date_time() {
            continue;
        }
        if trigger
            .param("RELATED")
            .is_some_and(|r| r.eq_ignore_ascii_case("END"))
        {
            continue;
        }
        if let Some(duration) = repeats::reminder::parse_duration(&trigger.value) {
            return Some(repeats::reminder::format_duration(duration));
        }
    }
    if is_all_day {
        None
    } else {
        // Suppress Noura's default 10-minute alert on imported timed events
        // without an explicit VALARM so large imports don't flood notifications.
        Some(repeats::reminder::NONE.to_owned())
    }
}

fn parse_raw_date(
    value: &str,
    prop: &RawProp,
    resolver: &TzResolver<&str>,
    custom_tzs: &HashMap<String, CustomTz>,
    fallback_tz: &ResolvedTz,
) -> Option<Date> {
    let value = value.trim();
    if prop.is_value_date() || value.len() == 8 {
        if value.len() != 8 || !value.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let year = value[0..4].parse::<i16>().ok()?;
        let month = value[4..6].parse::<i8>().ok()?;
        let day = value[6..8].parse::<i8>().ok()?;
        return Date::new(year, month, day).ok();
    }

    let (date_part, time_part) = value.split_once('T')?;
    if date_part.len() != 8 || !date_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year = date_part[0..4].parse::<i16>().ok()?;
    let month = date_part[4..6].parse::<i8>().ok()?;
    let day = date_part[6..8].parse::<i8>().ok()?;
    let date = Date::new(year, month, day).ok()?;

    let (digits, is_utc) = match time_part.strip_suffix(['Z', 'z']) {
        Some(d) => (d, true),
        None => (time_part, false),
    };
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hour = digits[0..2].parse::<i8>().ok()?;
    let minute = digits[2..4].parse::<i8>().ok()?;
    let second = digits[4..6].parse::<i8>().ok()?;
    let dt = DateTime::new(year, month, day, hour, minute, second, 0).ok()?;

    if is_utc {
        let ts = Offset::UTC.to_timestamp(dt).ok()?;
        return Some(fallback_tz.civil_date_of(ts));
    }
    if let Some(tzid) = prop.param("TZID") {
        let source_tz = resolve_tz(tzid, resolver, custom_tzs).ok()?;
        let EventTime::Timed { timestamp, .. } = source_tz.to_event_time(dt).ok()? else {
            return None;
        };
        return Some(fallback_tz.civil_date_of(timestamp));
    }
    Some(date)
}

fn apply_duration(
    start: EventTime,
    start_tz: Option<&ResolvedTz>,
    dur: &ICalendarDuration,
) -> Result<Option<EventTime>, ()> {
    if dur.neg {
        return Err(());
    }
    let total_days = i64::from(dur.weeks)
        .checked_mul(7)
        .and_then(|d| d.checked_add(i64::from(dur.days)))
        .ok_or(())?;
    match start {
        EventTime::AllDay(date) => {
            if dur.hours != 0 || dur.minutes != 0 || dur.seconds != 0 {
                return Err(());
            }
            if total_days == 0 {
                return Ok(None);
            }
            let end_date = date
                .checked_add(Span::new().days(total_days))
                .map_err(|_| ())?;
            Ok(Some(EventTime::AllDay(end_date)))
        }
        EventTime::Timed { .. } => {
            let time_seconds = i64::from(dur.hours)
                .checked_mul(3600)
                .and_then(|s| s.checked_add(i64::from(dur.minutes).checked_mul(60)?))
                .and_then(|s| s.checked_add(i64::from(dur.seconds)))
                .ok_or(())?;
            let tz = start_tz.ok_or(())?;
            Ok(Some(tz.add_duration(start, total_days, time_seconds)?))
        }
    }
}
