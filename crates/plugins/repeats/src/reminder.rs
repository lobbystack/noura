//! Reminder triggers for tasks and events: RFC 5545 relative durations
//! (`PT0S`, `-PT10M`, `-PT1H`, `-P1D`, `PT9H`, or `none`), their fire times,
//! defaults, picker options, and localized labels.

use jiff::{SignedDuration, Timestamp, tz::TimeZone};
#[cfg(feature = "ui")]
use plugin_sdk::{
    Color, View,
    controls::{self, ChipIcon},
    locale::{self, Lang},
};

use crate::when::When;

/// The reminder picker's control name suffix.
pub const PICKER: &str = "reminder";

/// The value written to suppress a default reminder.
pub const NONE: &str = "none";

/// Which kind of item is being reminded, which determines its default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A task: defaults to at the due time when timed, none when date-only.
    Task,
    /// An event: defaults to 10 minutes before when timed, none when all-day.
    Event,
}

/// What a file's `reminder` property says (or implies when absent).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reminder {
    /// Explicitly disabled (`reminder: none`) or absent on an all-day item.
    None,
    /// Fires at `when + offset` (for a date-only item, relative to local midnight).
    Offset(SignedDuration),
}

impl Reminder {
    /// The default reminder for `kind` at `when`: `PT0S` for timed tasks,
    /// `-PT10M` for timed events, and `None` for date-only / all-day items.
    pub fn default_for(kind: Kind, when: &When) -> Self {
        match (kind, when) {
            (Kind::Task, When::At(_)) => Self::Offset(SignedDuration::ZERO),
            (Kind::Event, When::At(_)) => Self::Offset(SignedDuration::from_mins(-10)),
            (_, When::Day(_)) => Self::None,
        }
    }

    /// Resolve a file's optional `reminder` string for `kind` at `when`.
    /// Absent or empty uses [`Self::default_for`]; an unreadable value returns
    /// [`Self::None`] so it never blocks edits or crashes notifications.
    pub fn resolve(raw: Option<&str>, kind: Kind, when: &When) -> Self {
        match raw.map(str::trim).filter(|value| !value.is_empty()) {
            None => Self::default_for(kind, when),
            Some(value) if value.eq_ignore_ascii_case(NONE) => Self::None,
            Some(value) => parse_duration(value).map_or(Self::None, Self::Offset),
        }
    }

    /// Compute the exact instant the reminder fires, or `None` when disabled.
    pub fn fire_at(self, when: &When, device: &TimeZone) -> Option<Timestamp> {
        let Self::Offset(offset) = self else {
            return None;
        };
        let base = when.instant(device)?;
        base.checked_add(offset).ok()
    }

    /// The canonical RFC 5545 duration text for this reminder, or `"none"`.
    pub fn text(self) -> String {
        match self {
            Self::None => NONE.to_owned(),
            Self::Offset(duration) => format_duration(duration),
        }
    }

    /// The value to write to the `reminder` property (`Some(value)` to set,
    /// `None` to remove the property because it equals the item's default).
    pub fn property_value(self, kind: Kind, when: &When) -> Option<String> {
        if self == Self::default_for(kind, when) {
            None
        } else {
            Some(self.text())
        }
    }
}

/// Parse an RFC 5545 duration string such as `PT0S`, `-PT10M`, `-PT1H`, `-P1D`,
/// `PT9H`, `-P1DT-9H`, or `-PT15H`. Rejects malformed or extreme values.
pub fn parse_duration(raw: &str) -> Option<SignedDuration> {
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > 32 {
        return None;
    }
    let (sign, rest) = if let Some(rest) = raw.strip_prefix('-') {
        (-1_i64, rest)
    } else if let Some(rest) = raw.strip_prefix('+') {
        (1_i64, rest)
    } else {
        (1_i64, raw)
    };
    let rest = rest.strip_prefix('P')?;
    if rest.is_empty() {
        return None;
    }
    let mut seconds: i64 = 0;
    let mut in_time = false;
    let mut any = false;
    let mut digits = String::new();
    for ch in rest.chars() {
        if ch == 'T' {
            if in_time || !digits.is_empty() {
                return None;
            }
            in_time = true;
            continue;
        }
        if ch.is_ascii_digit() {
            digits.push(ch);
            continue;
        }
        if digits.is_empty() {
            return None;
        }
        let amount: i64 = digits.parse().ok()?;
        digits.clear();
        let unit = match (in_time, ch) {
            (false, 'W') => 7 * 86_400,
            (false, 'D') => 86_400,
            (true, 'H') => 3_600,
            (true, 'M') => 60,
            (true, 'S') => 1,
            _ => return None,
        };
        seconds = seconds.checked_add(amount.checked_mul(unit)?)?;
        any = true;
    }
    if !any || !digits.is_empty() {
        return None;
    }
    // Cap at 30 days to keep schedule windows bounded.
    if seconds > 30 * 86_400 {
        return None;
    }
    Some(SignedDuration::from_secs(sign * seconds))
}

/// Format a [`SignedDuration`] as an RFC 5545 duration string (`PT0S`,
/// `-PT10M`, `-PT1H`, `-P1D`, `PT9H`, etc.).
pub fn format_duration(duration: SignedDuration) -> String {
    let total = duration.as_secs();
    if total == 0 {
        return "PT0S".to_owned();
    }
    let sign = if total < 0 { "-" } else { "" };
    let mut left = total.unsigned_abs();
    let days = left / 86_400;
    left %= 86_400;
    let hours = left / 3_600;
    left %= 3_600;
    let mins = left / 60;
    let secs = left % 60;

    let mut out = format!("{sign}P");
    if days > 0 {
        out.push_str(&format!("{days}D"));
    }
    if hours > 0 || mins > 0 || secs > 0 {
        out.push('T');
        if hours > 0 {
            out.push_str(&format!("{hours}H"));
        }
        if mins > 0 {
            out.push_str(&format!("{mins}M"));
        }
        if secs > 0 {
            out.push_str(&format!("{secs}S"));
        }
    }
    out
}

/// Presets for a timed task or event.
#[cfg(feature = "ui")]
const TIMED_PRESETS: [(&str, i64); 6] = [
    ("PT0S", 0),
    ("-PT5M", -5 * 60),
    ("-PT10M", -10 * 60),
    ("-PT30M", -30 * 60),
    ("-PT1H", -3_600),
    ("-P1D", -86_400),
];

/// Presets for a date-only task or all-day event (9:00 AM on the day, or 9:00 AM the day before).
#[cfg(feature = "ui")]
const ALL_DAY_PRESETS: [(&str, i64); 2] = [("PT9H", 9 * 3_600), ("-PT15H", -15 * 3_600)];

/// Short, human-readable label for a reminder choice.
#[cfg(feature = "ui")]
pub fn label(reminder: Reminder, timed: bool, lang: Lang) -> String {
    match reminder {
        Reminder::None => lang.pick("None", "Aucun", "Ninguno").to_owned(),
        Reminder::Offset(offset) => {
            let secs = offset.as_secs();
            if !timed {
                return match secs {
                    32_400 => {
                        let nine = locale::time(9, 0);
                        match lang {
                            Lang::En => format!("On day ({nine})"),
                            Lang::Fr => format!("Le jour même ({nine})"),
                            Lang::Es => format!("El día ({nine})"),
                        }
                    }
                    -54_000 => lang
                        .pick("1 day before", "1 jour avant", "1 día antes")
                        .to_owned(),
                    _ => format_duration(offset),
                };
            }
            match secs {
                0 => lang.pick("At time", "À l'heure", "A la hora").to_owned(),
                -300 => lang
                    .pick("5 min before", "5 min avant", "5 min antes")
                    .to_owned(),
                -600 => lang
                    .pick("10 min before", "10 min avant", "10 min antes")
                    .to_owned(),
                -1_800 => lang
                    .pick("30 min before", "30 min avant", "30 min antes")
                    .to_owned(),
                -3_600 => lang
                    .pick("1 hour before", "1 heure avant", "1 hora antes")
                    .to_owned(),
                -86_400 => lang
                    .pick("1 day before", "1 jour avant", "1 día antes")
                    .to_owned(),
                _ => format_duration(offset),
            }
        }
    }
}

/// Add the reminder picker chip to `view` under `pane`, styled with a bell icon.
#[cfg(feature = "ui")]
pub fn picker(view: &mut View, pane: u32, id: &str, current: Reminder, when: &When) {
    let lang = locale::lang();
    let timed = matches!(when, When::At(_));
    let mut entries: Vec<(String, String)> =
        vec![(NONE.to_owned(), label(Reminder::None, timed, lang))];
    let presets: &[(&str, i64)] = if timed {
        &TIMED_PRESETS
    } else {
        &ALL_DAY_PRESETS
    };
    for &(code, secs) in presets {
        entries.push((
            code.to_owned(),
            label(
                Reminder::Offset(SignedDuration::from_secs(secs)),
                timed,
                lang,
            ),
        ));
    }
    let chosen_id = current.text();
    if !entries.iter().any(|(code, _)| *code == chosen_id) {
        entries.push((chosen_id.clone(), label(current, timed, lang)));
    }
    let options: Vec<(&str, &str, Option<Color>)> = entries
        .iter()
        .map(|(code, text)| (code.as_str(), text.as_str(), None))
        .collect();
    let title = lang.pick("Reminder", "Rappel", "Recordatorio");
    view.picker(pane, id, title, &options, Some(&chosen_id));
    controls::set_chip(id, Some(ChipIcon::Reminder), None, &[]);
}

/// Parse a picker choice ID back into a [`Reminder`].
#[cfg(feature = "ui")]
pub fn choose(choice: &str) -> Option<Reminder> {
    if choice.eq_ignore_ascii_case(NONE) {
        Some(Reminder::None)
    } else {
        parse_duration(choice).map(Reminder::Offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_rfc5545_triggers() {
        for (text, secs) in [
            ("PT0S", 0),
            ("-PT5M", -300),
            ("-PT10M", -600),
            ("-PT30M", -1800),
            ("-PT1H", -3600),
            ("-P1D", -86400),
            ("PT9H", 32400),
            ("-PT15H", -54000),
        ] {
            let parsed = parse_duration(text).expect(text);
            assert_eq!(parsed.as_secs(), secs, "{text}");
            assert_eq!(format_duration(parsed), text);
        }
        assert!(parse_duration("").is_none());
        assert!(parse_duration("nonsense").is_none());
        assert!(parse_duration("P").is_none());
    }

    #[test]
    fn resolves_defaults_and_omits_default_property_value() {
        let zone = TimeZone::get("America/Toronto").unwrap();
        let timed = When::parse("2026-12-23T09:00:00-05:00", None, &zone).unwrap();
        let day = When::parse("2026-12-23", None, &zone).unwrap();

        assert_eq!(
            Reminder::resolve(None, Kind::Task, &timed),
            Reminder::Offset(SignedDuration::ZERO)
        );
        assert_eq!(
            Reminder::resolve(None, Kind::Event, &timed),
            Reminder::Offset(SignedDuration::from_mins(-10))
        );
        assert_eq!(Reminder::resolve(None, Kind::Task, &day), Reminder::None);
        assert_eq!(
            Reminder::resolve(Some("none"), Kind::Task, &timed),
            Reminder::None
        );
        assert_eq!(
            Reminder::Offset(SignedDuration::ZERO).property_value(Kind::Task, &timed),
            None
        );
        assert_eq!(
            Reminder::None.property_value(Kind::Task, &timed),
            Some("none".to_owned())
        );
        assert_eq!(
            Reminder::Offset(SignedDuration::from_hours(9)).property_value(Kind::Task, &day),
            Some("PT9H".to_owned())
        );
    }

    #[test]
    fn computes_fire_instants_for_timed_and_all_day() {
        let zone = TimeZone::get("America/Toronto").unwrap();
        let timed = When::parse("2026-12-23T09:00:00-05:00", None, &zone).unwrap();
        let fire = Reminder::Offset(SignedDuration::from_mins(-10))
            .fire_at(&timed, &zone)
            .unwrap();
        assert_eq!(fire.to_zoned(zone.clone()).hour(), 8);
        assert_eq!(fire.to_zoned(zone.clone()).minute(), 50);

        let day = When::parse("2026-12-23", None, &zone).unwrap();
        let morning = Reminder::Offset(SignedDuration::from_hours(9))
            .fire_at(&day, &zone)
            .unwrap();
        assert_eq!(
            morning.to_zoned(zone.clone()).date().to_string(),
            "2026-12-23"
        );
        assert_eq!(morning.to_zoned(zone).hour(), 9);
    }
}
