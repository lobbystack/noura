//! RFC 5545 serializer for pushing Noura calendar events to CalDAV servers.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::{EventChange, EventTime};

/// An event snapshot serialized into a single `VCALENDAR` document.
#[derive(Debug, Clone)]
pub struct ExportEvent<'a> {
    pub uid: &'a str,
    pub title: &'a str,
    pub start: EventTime,
    pub end: Option<EventTime>,
    /// IANA time zone name for timed events (e.g. `"America/Toronto"` or `"UTC"`).
    pub time_zone: Option<&'a str>,
    pub notes: &'a str,
    pub location: Option<&'a str>,
    /// RFC 5545 recurrence rule without the `RRULE:` prefix.
    pub repeat: Option<&'a str>,
    pub repeat_except: &'a [Date],
    pub repeat_changes: &'a [EventChange],
    /// RFC 5545 relative duration (e.g. `"-PT10M"`) or `"none"`.
    pub reminder: Option<&'a str>,
    pub dtstamp: Timestamp,
    pub sequence: Option<u32>,
}

/// Serialize one event (and any `repeat_changes` overrides) as an RFC 5545
/// `.ics` document with CRLF endings, proper escaping, and 75-octet line folding.
pub fn export_event_ics(event: &ExportEvent<'_>) -> String {
    let mut out = String::new();
    push_line(&mut out, "BEGIN:VCALENDAR");
    push_line(&mut out, "VERSION:2.0");
    push_line(&mut out, "PRODID:-//Noura//Calendar//EN");
    push_line(&mut out, "CALSCALE:GREGORIAN");

    let named_zone = event
        .time_zone
        .map(sanitize_header)
        .filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case("UTC"))
        .and_then(|name| TimeZone::get(&name).ok().map(|tz| (name, tz)));

    let uid = sanitize_header(event.uid);
    let dtstamp = format_utc(event.dtstamp);
    let title = escape_text(event.title);

    push_line(&mut out, "BEGIN:VEVENT");
    push_line(&mut out, &format!("UID:{uid}"));
    push_line(&mut out, &format!("DTSTAMP:{dtstamp}"));
    if let Some(seq) = event.sequence {
        push_line(&mut out, &format!("SEQUENCE:{seq}"));
    }
    if !title.is_empty() {
        push_line(&mut out, &format!("SUMMARY:{title}"));
    }

    push_event_time(&mut out, "DTSTART", event.start, named_zone.as_ref());
    if let Some(end) = event.end {
        push_event_time(&mut out, "DTEND", end, named_zone.as_ref());
    }

    if let Some(rule) = event.repeat {
        let rule = sanitize_header(rule);
        let rule = rule
            .strip_prefix("RRULE:")
            .or_else(|| rule.strip_prefix("rrule:"))
            .unwrap_or(&rule);
        if !rule.is_empty() {
            push_line(&mut out, &format!("RRULE:{rule}"));
        }
    }

    for &date in event.repeat_except {
        push_exdate(&mut out, date, event.start, named_zone.as_ref());
    }

    if !event.notes.trim_end().is_empty() {
        let desc = escape_text(event.notes.trim_end());
        push_line(&mut out, &format!("DESCRIPTION:{desc}"));
    }
    if let Some(location) = event.location {
        let loc = location.trim();
        if !loc.is_empty() {
            push_line(&mut out, &format!("LOCATION:{}", escape_text(loc)));
        }
    }

    if let Some(raw_reminder) = event.reminder {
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

    push_line(&mut out, "END:VEVENT");

    for change in event.repeat_changes {
        push_line(&mut out, "BEGIN:VEVENT");
        push_line(&mut out, &format!("UID:{uid}"));
        push_line(&mut out, &format!("DTSTAMP:{dtstamp}"));
        push_recurrence_id(&mut out, change.date, event.start, named_zone.as_ref());
        let override_title = change
            .title
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .map(escape_text)
            .unwrap_or_else(|| title.clone());
        if !override_title.is_empty() {
            push_line(&mut out, &format!("SUMMARY:{override_title}"));
        }
        push_event_time(&mut out, "DTSTART", change.start, named_zone.as_ref());
        if let Some(end) = change.end {
            push_event_time(&mut out, "DTEND", end, named_zone.as_ref());
        }
        push_line(&mut out, "END:VEVENT");
    }

    push_line(&mut out, "END:VCALENDAR");
    out
}

pub(crate) fn push_event_time(
    out: &mut String,
    prop: &str,
    time: EventTime,
    named_zone: Option<&(String, TimeZone)>,
) {
    match time {
        EventTime::AllDay(date) => {
            push_line(
                out,
                &format!(
                    "{prop};VALUE=DATE:{:04}{:02}{:02}",
                    date.year(),
                    date.month(),
                    date.day()
                ),
            );
        }
        EventTime::Timed { timestamp, .. } => {
            if let Some((name, tz)) = named_zone {
                let local = timestamp.to_zoned(tz.clone());
                push_line(
                    out,
                    &format!(
                        "{prop};TZID={name}:{:04}{:02}{:02}T{:02}{:02}{:02}",
                        local.year(),
                        local.month(),
                        local.day(),
                        local.hour(),
                        local.minute(),
                        local.second()
                    ),
                );
            } else {
                push_line(out, &format!("{prop}:{}", format_utc(timestamp)));
            }
        }
    }
}

fn push_exdate(
    out: &mut String,
    date: Date,
    master_start: EventTime,
    named_zone: Option<&(String, TimeZone)>,
) {
    push_dated_occurrence(out, "EXDATE", date, master_start, named_zone);
}

fn push_recurrence_id(
    out: &mut String,
    date: Date,
    master_start: EventTime,
    named_zone: Option<&(String, TimeZone)>,
) {
    push_dated_occurrence(out, "RECURRENCE-ID", date, master_start, named_zone);
}

pub(crate) fn push_dated_occurrence(
    out: &mut String,
    prop: &str,
    date: Date,
    master_start: EventTime,
    named_zone: Option<&(String, TimeZone)>,
) {
    match master_start {
        EventTime::AllDay(_) => {
            push_line(
                out,
                &format!(
                    "{prop};VALUE=DATE:{:04}{:02}{:02}",
                    date.year(),
                    date.month(),
                    date.day()
                ),
            );
        }
        EventTime::Timed { timestamp, .. } => {
            if let Some((name, tz)) = named_zone {
                let time = timestamp.to_zoned(tz.clone()).time();
                push_line(
                    out,
                    &format!(
                        "{prop};TZID={name}:{:04}{:02}{:02}T{:02}{:02}{:02}",
                        date.year(),
                        date.month(),
                        date.day(),
                        time.hour(),
                        time.minute(),
                        time.second()
                    ),
                );
            } else {
                let time = timestamp.to_zoned(TimeZone::UTC).time();
                let utc = date
                    .to_datetime(time)
                    .to_zoned(TimeZone::UTC)
                    .map_or(timestamp, |z| z.timestamp());
                push_line(out, &format!("{prop}:{}", format_utc(utc)));
            }
        }
    }
}

pub(crate) fn format_utc(ts: Timestamp) -> String {
    let dt = ts.to_zoned(TimeZone::UTC);
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        dt.year(),
        dt.month(),
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second()
    )
}

/// Remove line breaks and NULs so untrusted values cannot inject ICS properties.
pub(crate) fn sanitize_header(raw: &str) -> String {
    raw.chars()
        .filter(|ch| !matches!(ch, '\r' | '\n' | '\0'))
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Escape an RFC 5545 TEXT value (`\`, `;`, `,`, and line breaks).
pub(crate) fn escape_text(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len());
    for ch in normalized.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\0' => {}
            other => out.push(other),
        }
    }
    out
}

/// Write one RFC 5545 line folded at 75 octets with `\r\n ` continuations,
/// never splitting a multi-byte UTF-8 character.
pub(crate) fn push_line(out: &mut String, line: &str) {
    let mut limit = 75usize;
    let mut current = 0usize;

    for ch in line.chars() {
        let len = ch.len_utf8();
        if current > 0 && current + len > limit {
            out.push_str("\r\n ");
            limit = 74;
            current = 0;
        }
        out.push(ch);
        current += len;
    }
    out.push_str("\r\n");
}
