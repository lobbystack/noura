//! Raw RFC 5545 pre-pass: splits multi-`VCALENDAR` streams, unfolds folded
//! lines, inspects `VTIMEZONE` blocks for DST rules, and extracts `VEVENT`
//! properties that need exact raw handling (`DURATION` presence, `RRULE`,
//! `RDATE`, `EXDATE`, `RECURRENCE-ID`, and `VALARM` triggers).

use std::collections::HashMap;

use jiff::tz::Offset;

/// How a `VTIMEZONE` block defined inside a `VCALENDAR` can be handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CustomTz {
    /// A single `STANDARD` component with a constant offset and no `DAYLIGHT`
    /// transitions or recurrence rules.
    Fixed(Offset),
    /// Uses `DAYLIGHT` transitions, multiple `STANDARD` entries, or transition
    /// rules that cannot be safely collapsed to one fixed offset.
    Unsupported,
}

/// A raw property line with its uppercased name, parameters, and raw value.
#[derive(Debug, Clone)]
pub(crate) struct RawProp {
    pub(crate) name: String,
    pub(crate) params: Vec<(String, String)>,
    pub(crate) value: String,
}

impl RawProp {
    pub(crate) fn param(&self, key: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value.as_str())
    }

    pub(crate) fn is_value_date(&self) -> bool {
        self.param("VALUE")
            .is_some_and(|value| value.eq_ignore_ascii_case("DATE"))
    }

    pub(crate) fn is_value_date_time(&self) -> bool {
        self.param("VALUE")
            .is_some_and(|value| value.eq_ignore_ascii_case("DATE-TIME"))
    }
}

/// A `VALARM` block nested inside a `VEVENT`.
#[derive(Debug, Clone, Default)]
pub(crate) struct RawAlarm {
    pub(crate) action: Option<String>,
    pub(crate) trigger: Option<RawProp>,
}

/// Raw metadata collected for one `VEVENT` inside a `VCALENDAR`.
#[derive(Debug, Clone, Default)]
pub(crate) struct RawEvent {
    pub(crate) has_duration: bool,
    pub(crate) rrules: Vec<String>,
    pub(crate) has_rdate: bool,
    pub(crate) exdates: Vec<RawProp>,
    pub(crate) recurrence_id: Option<RawProp>,
    pub(crate) alarms: Vec<RawAlarm>,
    pub(crate) uid: Option<String>,
    pub(crate) status: Option<String>,
    pub(crate) summary: Option<String>,
}

/// One top-level `VCALENDAR` block sliced from the input along with its
/// pre-parsed custom time zones and raw `VEVENT` metadata.
pub(crate) struct RawCalendarBlock {
    pub(crate) source: String,
    pub(crate) custom_tzs: HashMap<String, CustomTz>,
    pub(crate) events: Vec<RawEvent>,
}

/// Split an iCalendar text stream into independent top-level `VCALENDAR` blocks.
///
/// Each block is normalized to CRLF line endings so `calcard::ICalendar::parse`
/// always receives one self-contained `VCALENDAR` document.
pub(crate) fn split_calendars(text: &str) -> Vec<RawCalendarBlock> {
    let mut blocks = Vec::new();
    let mut depth: usize = 0;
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
                    let source = format!("{}\r\n", current.join("\r\n"));
                    let (custom_tzs, events) = scan_calendar(&current);
                    blocks.push(RawCalendarBlock {
                        source,
                        custom_tzs,
                        events,
                    });
                    current.clear();
                }
            }
        } else if depth > 0 {
            current.push(line);
        }
    }

    blocks
}

/// Unfold RFC 5545 content lines (CRLF/LF followed by a single space or tab).
pub(crate) fn unfold_lines(lines: &[&str]) -> Vec<String> {
    let mut unfolded: Vec<String> = Vec::with_capacity(lines.len());
    for line in lines {
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t'))
            && let Some(last) = unfolded.last_mut()
        {
            last.push_str(rest);
            continue;
        }
        unfolded.push((*line).to_owned());
    }
    unfolded
}

/// Parse one unfolded RFC 5545 content line into its property name, parameters,
/// and raw value string.
pub(crate) fn parse_prop_line(line: &str) -> Option<RawProp> {
    let mut in_quotes = false;
    let mut split_at = None;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ':' if !in_quotes => {
                split_at = Some(idx);
                break;
            }
            _ => {}
        }
    }
    let colon = split_at?;
    let head = &line[..colon];
    let value = line[colon + 1..].to_owned();

    let mut parts = split_params(head);
    let name = parts.first()?.trim().to_ascii_uppercase();
    if name.is_empty() {
        return None;
    }

    let mut params = Vec::new();
    for part in parts.drain(1..) {
        if let Some((k, v)) = part.split_once('=') {
            let key = k.trim().to_ascii_uppercase();
            let val = v.trim();
            let val = val
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(val)
                .to_owned();
            if !key.is_empty() {
                params.push((key, val));
            }
        }
    }

    Some(RawProp {
        name,
        params,
        value,
    })
}

fn split_params(head: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut in_quotes = false;
    let mut start = 0;
    for (idx, ch) in head.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ';' if !in_quotes => {
                parts.push(&head[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(&head[start..]);
    parts
}

/// Unescape RFC 5545 TEXT escapes (`\\`, `\;`, `\,`, `\n`, `\N`).
pub(crate) fn unescape_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(';') => out.push(';'),
                Some(',') => out.push(','),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Parse an RFC 5545 UTC offset string (`+0530`, `-0400`, `+053015`).
pub(crate) fn parse_offset(raw: &str) -> Option<Offset> {
    let raw = raw.trim();
    let (sign, rest) = if let Some(r) = raw.strip_prefix('-') {
        (-1_i32, r)
    } else {
        (1_i32, raw.strip_prefix('+')?)
    };
    if !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (hours, minutes, seconds) = match rest.len() {
        4 => (
            rest[0..2].parse::<i32>().ok()?,
            rest[2..4].parse::<i32>().ok()?,
            0_i32,
        ),
        6 => (
            rest[0..2].parse::<i32>().ok()?,
            rest[2..4].parse::<i32>().ok()?,
            rest[4..6].parse::<i32>().ok()?,
        ),
        _ => return None,
    };
    if minutes >= 60 || seconds >= 60 {
        return None;
    }
    let total = hours
        .checked_mul(3600)?
        .checked_add(minutes.checked_mul(60)?)?
        .checked_add(seconds)?;
    Offset::from_seconds(sign * total).ok()
}

#[derive(Default)]
struct TzScan {
    tzid: Option<String>,
    standard_count: usize,
    daylight_count: usize,
    has_transition_rule: bool,
    offset_from: Option<Offset>,
    offset_to: Option<Offset>,
}

fn scan_calendar(lines: &[&str]) -> (HashMap<String, CustomTz>, Vec<RawEvent>) {
    let unfolded = unfold_lines(lines);
    let mut custom_tzs = HashMap::new();
    let mut events = Vec::new();

    let mut stack = Vec::<String>::new();
    let mut current_tz: Option<TzScan> = None;
    let mut current_event: Option<RawEvent> = None;
    let mut current_alarm: Option<RawAlarm> = None;

    for line in unfolded {
        let Some(prop) = parse_prop_line(&line) else {
            continue;
        };
        if prop.name == "BEGIN" {
            let comp = prop.value.trim().to_ascii_uppercase();
            match comp.as_str() {
                "VTIMEZONE" if stack.last().map(String::as_str) == Some("VCALENDAR") => {
                    current_tz = Some(TzScan::default());
                }
                "STANDARD" if stack.last().map(String::as_str) == Some("VTIMEZONE") => {
                    if let Some(tz) = &mut current_tz {
                        tz.standard_count += 1;
                    }
                }
                "DAYLIGHT" if stack.last().map(String::as_str) == Some("VTIMEZONE") => {
                    if let Some(tz) = &mut current_tz {
                        tz.daylight_count += 1;
                    }
                }
                "VEVENT" if stack.last().map(String::as_str) == Some("VCALENDAR") => {
                    current_event = Some(RawEvent::default());
                }
                "VALARM" if stack.last().map(String::as_str) == Some("VEVENT") => {
                    current_alarm = Some(RawAlarm::default());
                }
                _ => {}
            }
            stack.push(comp);
            continue;
        }
        if prop.name == "END" {
            let comp = prop.value.trim().to_ascii_uppercase();
            if stack.last().map(String::as_str) == Some(comp.as_str()) {
                stack.pop();
            }
            match comp.as_str() {
                "VTIMEZONE" => {
                    if let Some(tz) = current_tz.take()
                        && let Some(tzid) = tz.tzid.filter(|s| !s.is_empty())
                    {
                        let classified = if tz.daylight_count > 0
                            || tz.standard_count != 1
                            || tz.has_transition_rule
                            || tz.offset_from != tz.offset_to
                        {
                            CustomTz::Unsupported
                        } else if let Some(offset) = tz.offset_to {
                            CustomTz::Fixed(offset)
                        } else {
                            CustomTz::Unsupported
                        };
                        custom_tzs.insert(tzid, classified);
                    }
                }
                "VALARM" => {
                    if let Some(alarm) = current_alarm.take()
                        && let Some(event) = &mut current_event
                    {
                        event.alarms.push(alarm);
                    }
                }
                "VEVENT" => {
                    if let Some(event) = current_event.take() {
                        events.push(event);
                    }
                }
                _ => {}
            }
            continue;
        }

        match stack.last().map(String::as_str) {
            Some("VTIMEZONE") => {
                if let Some(tz) = &mut current_tz
                    && prop.name == "TZID"
                {
                    let val = prop.value.trim();
                    if !val.is_empty() {
                        tz.tzid = Some(val.to_owned());
                    }
                }
            }
            Some("STANDARD") if current_tz.is_some() => {
                if let Some(tz) = &mut current_tz {
                    match prop.name.as_str() {
                        "RRULE" | "RDATE" => tz.has_transition_rule = true,
                        "TZOFFSETFROM" => tz.offset_from = parse_offset(&prop.value),
                        "TZOFFSETTO" => tz.offset_to = parse_offset(&prop.value),
                        _ => {}
                    }
                }
            }
            Some("VALARM") => {
                if let Some(alarm) = &mut current_alarm {
                    match prop.name.as_str() {
                        "ACTION" => alarm.action = Some(prop.value.trim().to_ascii_uppercase()),
                        "TRIGGER" => alarm.trigger = Some(prop),
                        _ => {}
                    }
                }
            }
            Some("VEVENT") => {
                if let Some(event) = &mut current_event {
                    match prop.name.as_str() {
                        "DURATION" => event.has_duration = true,
                        "RRULE" => {
                            let val = prop.value.trim();
                            if !val.is_empty() {
                                event.rrules.push(val.to_owned());
                            }
                        }
                        "RDATE" => event.has_rdate = true,
                        "EXDATE" => event.exdates.push(prop),
                        "RECURRENCE-ID" => event.recurrence_id = Some(prop),
                        "UID" => {
                            let val = unescape_text(prop.value.trim());
                            let val = val.trim();
                            if !val.is_empty() {
                                event.uid = Some(val.to_owned());
                            }
                        }
                        "STATUS" => {
                            event.status = Some(prop.value.trim().to_ascii_uppercase());
                        }
                        "SUMMARY" => {
                            let val = unescape_text(&prop.value);
                            let val = val.trim();
                            if !val.is_empty() {
                                event.summary = Some(val.to_owned());
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    (custom_tzs, events)
}

pub(crate) fn scan_calendar_vtodos(lines: &[&str]) -> (HashMap<String, CustomTz>, Vec<RawTodo>) {
    let unfolded = unfold_lines(lines);
    let mut custom_tzs = HashMap::new();
    let mut todos = Vec::new();

    let mut stack = Vec::<String>::new();
    let mut current_tz: Option<TzScan> = None;
    let mut current_todo: Option<RawTodo> = None;
    let mut current_alarm: Option<RawAlarm> = None;

    for line in unfolded {
        let Some(prop) = parse_prop_line(&line) else {
            continue;
        };
        if prop.name == "BEGIN" {
            let comp = prop.value.trim().to_ascii_uppercase();
            match comp.as_str() {
                "VTIMEZONE" if stack.last().map(String::as_str) == Some("VCALENDAR") => {
                    current_tz = Some(TzScan::default());
                }
                "STANDARD" if stack.last().map(String::as_str) == Some("VTIMEZONE") => {
                    if let Some(tz) = &mut current_tz {
                        tz.standard_count += 1;
                    }
                }
                "DAYLIGHT" if stack.last().map(String::as_str) == Some("VTIMEZONE") => {
                    if let Some(tz) = &mut current_tz {
                        tz.daylight_count += 1;
                    }
                }
                "VTODO" if stack.last().map(String::as_str) == Some("VCALENDAR") => {
                    current_todo = Some(RawTodo::default());
                }
                "VALARM" if stack.last().map(String::as_str) == Some("VTODO") => {
                    current_alarm = Some(RawAlarm::default());
                }
                _ => {}
            }
            stack.push(comp);
            continue;
        }
        if prop.name == "END" {
            let comp = prop.value.trim().to_ascii_uppercase();
            if stack.last().map(String::as_str) == Some(comp.as_str()) {
                stack.pop();
            }
            match comp.as_str() {
                "VTIMEZONE" => {
                    if let Some(tz) = current_tz.take()
                        && let Some(tzid) = tz.tzid.filter(|s| !s.is_empty())
                    {
                        let classified = if tz.daylight_count > 0
                            || tz.standard_count != 1
                            || tz.has_transition_rule
                            || tz.offset_from != tz.offset_to
                        {
                            CustomTz::Unsupported
                        } else if let Some(offset) = tz.offset_to {
                            CustomTz::Fixed(offset)
                        } else {
                            CustomTz::Unsupported
                        };
                        custom_tzs.insert(tzid, classified);
                    }
                }
                "VALARM" => {
                    if let Some(alarm) = current_alarm.take()
                        && let Some(todo) = &mut current_todo
                    {
                        todo.alarms.push(alarm);
                    }
                }
                "VTODO" => {
                    if let Some(todo) = current_todo.take() {
                        todos.push(todo);
                    }
                }
                _ => {}
            }
            continue;
        }

        match stack.last().map(String::as_str) {
            Some("VTIMEZONE") => {
                if let Some(tz) = &mut current_tz
                    && prop.name == "TZID"
                {
                    let val = prop.value.trim();
                    if !val.is_empty() {
                        tz.tzid = Some(val.to_owned());
                    }
                }
            }
            Some("STANDARD") if current_tz.is_some() => {
                if let Some(tz) = &mut current_tz {
                    match prop.name.as_str() {
                        "RRULE" | "RDATE" => tz.has_transition_rule = true,
                        "TZOFFSETFROM" => tz.offset_from = parse_offset(&prop.value),
                        "TZOFFSETTO" => tz.offset_to = parse_offset(&prop.value),
                        _ => {}
                    }
                }
            }
            Some("VALARM") => {
                if let Some(alarm) = &mut current_alarm {
                    match prop.name.as_str() {
                        "ACTION" => alarm.action = Some(prop.value.trim().to_ascii_uppercase()),
                        "TRIGGER" => alarm.trigger = Some(prop),
                        _ => {}
                    }
                }
            }
            Some("VTODO") => {
                if let Some(todo) = &mut current_todo {
                    match prop.name.as_str() {
                        "UID" => {
                            let val = unescape_text(prop.value.trim());
                            let val = val.trim();
                            if !val.is_empty() {
                                todo.uid = Some(val.to_owned());
                            }
                        }
                        "SUMMARY" => {
                            let val = unescape_text(&prop.value);
                            let val = val.trim();
                            if !val.is_empty() {
                                todo.summary = Some(val.to_owned());
                            }
                        }
                        "DESCRIPTION" => {
                            todo.description = Some(unescape_text(&prop.value));
                        }
                        "STATUS" => {
                            todo.status = Some(prop.value.trim().to_ascii_uppercase());
                        }
                        "PRIORITY" => {
                            todo.priority = prop.value.trim().parse::<u8>().ok();
                        }
                        "DUE" => todo.due = Some(prop),
                        "RRULE" => {
                            let val = prop.value.trim();
                            if !val.is_empty() {
                                todo.rrules.push(val.to_owned());
                            }
                        }
                        "EXDATE" => todo.exdates.push(prop),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    (custom_tzs, todos)
}

/// Raw metadata collected for one `VTODO` inside a `VCALENDAR`.
#[derive(Debug, Clone, Default)]
pub(crate) struct RawTodo {
    pub(crate) uid: Option<String>,
    pub(crate) summary: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) status: Option<String>,
    pub(crate) priority: Option<u8>,
    pub(crate) due: Option<RawProp>,
    pub(crate) rrules: Vec<String>,
    pub(crate) exdates: Vec<RawProp>,
    pub(crate) alarms: Vec<RawAlarm>,
}

/// Extract `X-WR-TIMEZONE` from a `VCALENDAR`'s raw lines, if declared.
pub(crate) fn scan_wr_timezone(lines: &[&str]) -> Option<String> {
    let unfolded = unfold_lines(lines);
    let mut depth = 0usize;
    for line in unfolded {
        let Some(prop) = parse_prop_line(&line) else {
            continue;
        };
        if prop.name == "BEGIN" {
            depth += 1;
        } else if prop.name == "END" {
            depth = depth.saturating_sub(1);
        } else if depth == 1 && prop.name == "X-WR-TIMEZONE" {
            let trimmed = prop.value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}
