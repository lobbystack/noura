//! Repeating tasks and events: reading and writing their rules, the dates
//! those rules give, and how the rules read in words.
//!
//! A rule is an RFC 5545 recurrence rule, as a file's `repeat` property
//! holds it. The `rrule` crate works out its dates. It only sees plain
//! dates: [`when`] puts them in a time zone with `jiff`, so daylight
//! saving has one answer everywhere. A rule nobody can read stays as text,
//! and [`Rule::parse`] returns `None` for it.

#[cfg(feature = "ui")]
pub mod controls;
pub mod log;
pub mod plain;
pub mod reminder;
pub mod when;
#[cfg(feature = "ui")]
pub mod words;

use jiff::{
    Timestamp, ToSpan,
    civil::{Date, date},
    tz::TimeZone,
};
use rrule::{Frequency, NWeekday, RRule, Tz};

/// The longest rule read, in bytes.
const LONGEST: usize = 1_000;

/// The most dates one question looks at, so a rule can't run forever.
const MOST: usize = 20_000;

/// How often a rule repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Every {
    Day,
    Week,
    Month,
    Year,
}

/// When a rule stops giving dates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Never,
    /// After this many dates, the first included.
    Count(u32),
    /// On this day, included.
    Day(Date),
    /// At this instant, included.
    At(Timestamp),
}

/// A recurrence rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// The rule's parts as written, without `COUNT` and `UNTIL`.
    parts: Vec<(String, String)>,
    pub every: Every,
    pub interval: u16,
    pub end: End,
}

/// The values of a part, such as `1,15`.
fn list<T: std::str::FromStr>(value: &str) -> Option<Vec<T>> {
    value
        .split(',')
        .map(|item| item.trim().parse().ok())
        .collect()
}

/// Weekdays such as `MO` or `-1FR`.
fn days(value: &str) -> Option<Vec<NWeekday>> {
    let readable = |day: &str| {
        let number = day.len().checked_sub(2).and_then(|end| day.get(..end));
        number.is_some_and(|number| number.is_empty() || number.parse::<i16>().is_ok())
    };
    value
        .split(',')
        .map(str::trim)
        .all(readable)
        .then(|| list(value))?
}

fn months(value: &str) -> Option<Vec<chrono::Month>> {
    list::<u8>(value)?
        .into_iter()
        .map(|month| chrono::Month::try_from(month).ok())
        .collect()
}

/// `day` as the crate takes it: its first instant in UTC.
fn midnight(day: Date) -> Option<chrono::DateTime<Tz>> {
    let second = day.to_zoned(TimeZone::UTC).ok()?.timestamp().as_second();
    Some(chrono::DateTime::from_timestamp(second, 0)?.with_timezone(&Tz::UTC))
}

/// The parts a rule may have besides `FREQ`, `COUNT` and `UNTIL`. The ones
/// that name hours, minutes or seconds repeat within a day, which one file
/// per series doesn't hold.
const PARTS: [&str; 8] = [
    "INTERVAL",
    "WKST",
    "BYDAY",
    "BYMONTH",
    "BYMONTHDAY",
    "BYSETPOS",
    "BYYEARDAY",
    "BYWEEKNO",
];

impl Rule {
    /// The rule `text` holds, or `None` when Noura can't follow it.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() || text.len() > LONGEST || !text.is_ascii() {
            return None;
        }
        let text = text.to_ascii_uppercase();
        let text = text.strip_prefix("RRULE:").unwrap_or(&text);
        let mut parts: Vec<(String, String)> = Vec::new();
        let mut every = None;
        let mut interval = 1;
        let mut end = End::Never;
        let mut seen: Vec<&str> = Vec::new();
        for part in text.split(';').filter(|part| !part.is_empty()) {
            let (name, value) = part.split_once('=')?;
            let (name, value) = (name.trim(), value.trim());
            if seen.contains(&name) || value.is_empty() {
                return None;
            }
            seen.push(name);
            match name {
                "FREQ" => {
                    every = Some(match value {
                        "DAILY" => Every::Day,
                        "WEEKLY" => Every::Week,
                        "MONTHLY" => Every::Month,
                        "YEARLY" => Every::Year,
                        _ => return None,
                    });
                }
                // RFC 5545 allows only one of the two.
                "COUNT" if end == End::Never => {
                    end = End::Count(value.parse().ok().filter(|count| *count > 0)?);
                }
                "UNTIL" if end == End::Never => end = until(value)?,
                "INTERVAL" => {
                    interval = value.parse().ok().filter(|interval| *interval > 0)?;
                }
                name if PARTS.contains(&name) => {}
                _ => return None,
            }
            if !matches!(name, "COUNT" | "UNTIL") {
                parts.push((name.to_owned(), value.to_owned()));
            }
        }
        let rule = Self {
            parts,
            every: every?,
            interval,
            end,
        };
        // Whatever the crate refuses for one start, it refuses for all.
        drop(rule.dates_from(date(2024, 1, 1), date(2024, 1, 1))?);
        Some(rule)
    }

    /// The value of the part `name`, when the rule has it.
    pub fn part(&self, name: &str) -> Option<&str> {
        self.parts
            .iter()
            .find(|(part, _)| part == name)
            .map(|(_, value)| value.as_str())
    }

    /// This rule with `value` for the part `name`.
    pub fn with_part(&self, name: &str, value: String) -> Self {
        let mut rule = self.clone();
        match rule.parts.iter_mut().find(|(part, _)| part == name) {
            Some((_, held)) => *held = value,
            None => rule.parts.push((name.to_owned(), value)),
        }
        rule
    }

    /// This rule with another end.
    pub fn ending(&self, end: End) -> Self {
        Self {
            end,
            ..self.clone()
        }
    }

    /// The rule as a file holds it.
    pub fn text(&self) -> String {
        let mut parts: Vec<String> = self
            .parts
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        match self.end {
            End::Never => {}
            End::Count(count) => parts.push(format!("COUNT={count}")),
            End::Day(day) => parts.push(format!("UNTIL={}", day.strftime("%Y%m%d"))),
            End::At(at) => parts.push(format!("UNTIL={}", at.strftime("%Y%m%dT%H%M%SZ"))),
        }
        parts.join(";")
    }

    /// The last day the rule may give, for a series that starts on `start`.
    /// `None` when it never ends or ends after a number of dates.
    pub fn last_day(&self, start: &when::When) -> Option<Date> {
        match self.end {
            End::Never | End::Count(_) => None,
            End::Day(day) => Some(day),
            End::At(at) => Some(start.last_day_by(at)),
        }
    }

    /// The rule for the crate, with what the start implies written out, so
    /// an anchor other than the start gives the same dates. `None` when a
    /// part holds something else than it should.
    fn explicit(&self, start: Date) -> Option<RRule<rrule::Unvalidated>> {
        let mut rule = RRule::new(match self.every {
            Every::Day => Frequency::Daily,
            Every::Week => Frequency::Weekly,
            Every::Month => Frequency::Monthly,
            Every::Year => Frequency::Yearly,
        })
        .interval(self.interval);
        for (name, value) in &self.parts {
            rule = match name.as_str() {
                "WKST" => match days(value)?[..] {
                    [NWeekday::Every(day)] => rule.week_start(day),
                    _ => return None,
                },
                "BYDAY" => rule.by_weekday(days(value)?),
                "BYMONTH" => rule.by_month(&months(value)?),
                "BYMONTHDAY" => rule.by_month_day(list(value)?),
                "BYSETPOS" => rule.by_set_pos(list(value)?),
                "BYYEARDAY" => rule.by_year_day(list(value)?),
                "BYWEEKNO" => rule.by_week_no(list(value)?),
                _ => rule,
            };
        }
        let has = |name: &str| self.part(name).is_some();
        let weekday = |rule: RRule<_>| Some(rule.by_weekday(days(plain::code(start.weekday()))?));
        let month_day = |rule: RRule<_>| rule.by_month_day(vec![start.day()]);
        Some(match self.every {
            Every::Week if !has("BYDAY") => weekday(rule)?,
            Every::Month if !has("BYDAY") && !has("BYMONTHDAY") => month_day(rule),
            Every::Year if !has("BYDAY") && !has("BYMONTHDAY") && !has("BYYEARDAY") => {
                if has("BYWEEKNO") {
                    weekday(rule)?
                } else if has("BYMONTH") {
                    month_day(rule)
                } else {
                    month_day(rule.by_month(&months(&start.month().to_string())?))
                }
            }
            Every::Day | Every::Week | Every::Month | Every::Year => rule,
        })
    }

    fn dates_from(&self, start: Date, to: Date) -> Option<impl Iterator<Item = Date> + use<>> {
        self.dates_near(start, start, to)
    }

    /// The dates the rule gives up to `to` for a series that starts on
    /// `start`, from about `from` on: whole periods before it are skipped,
    /// not counted. They never come before `start`, and ignore the rule's
    /// end.
    fn dates_near(
        &self,
        start: Date,
        from: Date,
        to: Date,
    ) -> Option<impl Iterator<Item = Date> + use<>> {
        let anchor = self.anchor(start, from.max(start))?;
        let set = self
            .explicit(start)?
            .until(midnight(to.max(anchor))?)
            .build(midnight(anchor)?)
            .ok()?;
        Some(
            (&set.limit())
                .into_iter()
                .filter_map(|at| {
                    let at = Timestamp::from_second(at.timestamp()).ok()?;
                    Some(at.to_zoned(TimeZone::UTC).date())
                })
                .filter(move |day| *day >= start),
        )
    }

    /// How far past `day` to look for the next date. A rule that has none by
    /// then, such as one for February 30, has none at all.
    fn horizon(&self, day: Date) -> Date {
        let step = i64::from(self.interval) * 10;
        let years = match self.every {
            Every::Day => step / 365,
            Every::Week => step / 52,
            Every::Month => step / 12,
            Every::Year => step,
        };
        day.checked_add((years + 10).min(9_000).years())
            .unwrap_or(Date::MAX)
    }

    /// A date in the same phase as `start` from which the rule gives every
    /// date on or after `from`.
    fn anchor(&self, start: Date, from: Date) -> Option<Date> {
        let step = i64::from(self.interval);
        let whole = |distance: i64, unit: i64| ((distance / (unit * step)) - 1).max(0) * step;
        match self.every {
            Every::Day => {
                let days = whole(days_between(start, from), 1);
                start.checked_add(days.days()).ok()
            }
            Every::Week => {
                let weeks = whole(days_between(start, from), 7);
                start.checked_add(weeks.weeks()).ok()
            }
            Every::Month => {
                let months = whole(months_between(start, from), 1);
                start.first_of_month().checked_add(months.months()).ok()
            }
            // A week's number can belong to the year next to its dates.
            Every::Year if self.part("BYWEEKNO").is_some() => Some(start),
            Every::Year => {
                let years = whole(i64::from(from.year()) - i64::from(start.year()), 1);
                start.first_of_year().checked_add(years.years()).ok()
            }
        }
    }

    /// The first date the rule itself gives for a series that starts on
    /// `start`, which may be later than the start. `None` when it gives none.
    pub fn first(&self, start: &when::When) -> Option<Date> {
        let day = start.day();
        let last = self.last_day(start);
        self.dates_from(day, self.horizon(day))?
            .next()
            .filter(|day| last.is_none_or(|last| *day <= last))
    }

    /// The first date after `after`, for a series that starts on `start`,
    /// and the rule from that date on. A count counts down by the dates
    /// passed. `None` when the series ends first.
    pub fn after(&self, start: &when::When, after: Date) -> Option<(Date, Self)> {
        let first = start.day();
        let last = self.last_day(start);
        let within = |day: &Date| last.is_none_or(|last| *day <= last);
        if after < first {
            return within(&first).then(|| (first, self.clone()));
        }
        if let End::Count(count) = self.end {
            // The start is the first date, whether the rule gives it or not.
            let mut left = count.checked_sub(1)?;
            let dates = self.dates_from(first, self.horizon(after))?;
            for day in dates.filter(|day| *day > first).take(MOST) {
                if left == 0 {
                    return None;
                }
                if day > after {
                    return Some((day, self.ending(End::Count(left))));
                }
                left -= 1;
            }
            return None;
        }
        self.dates_near(first, after, self.horizon(after))?
            .take(MOST)
            .find(|day| *day > after)
            .filter(within)
            .map(|day| (day, self.clone()))
    }

    /// The dates of a series that starts on `start`, from `from` up to but
    /// not including `to`, in order. The start is one of them even when the
    /// rule doesn't give it.
    pub fn between(&self, start: &when::When, from: Date, to: Date) -> Vec<Date> {
        let first = start.day();
        let last = self.last_day(start);
        let mut found = Vec::new();
        if first >= from && first < to && last.is_none_or(|last| first <= last) {
            found.push(first);
        }
        let past = |day: &Date| *day < to && last.is_none_or(|last| *day <= last);
        if let End::Count(count) = self.end {
            let more = usize::try_from(count).unwrap_or(MOST).saturating_sub(1);
            if let Some(dates) = self.dates_from(first, to) {
                found.extend(
                    dates
                        .filter(|day| *day > first)
                        .take(more.min(MOST))
                        .take_while(past)
                        .filter(|day| *day >= from),
                );
            }
        } else if let Some(dates) = self.dates_near(first, from, to) {
            found.extend(
                dates
                    .take(MOST)
                    .take_while(past)
                    .filter(|day| *day > first && *day >= from),
            );
        }
        found
    }

    /// How many of the series' dates come before `day`.
    pub fn passed(&self, start: &when::When, day: Date) -> usize {
        self.between(start, start.day(), day).len()
    }

    /// The next date for something that started on `start`, was done on
    /// `done` and repeats some time after that, and the rule from there on.
    pub fn after_done(&self, start: &when::When, done: Date) -> Option<(Date, Self)> {
        let left = match self.end {
            End::Count(count) => End::Count(count.checked_sub(1).filter(|left| *left > 0)?),
            end => end,
        };
        let step = i64::from(self.interval);
        let next = if self.parts.iter().any(|(name, _)| name.starts_with("BY")) {
            self.dates_from(done, self.horizon(done))?
                .take(MOST)
                .find(|day| *day > done)?
        } else {
            let span = match self.every {
                Every::Day => step.days(),
                Every::Week => step.weeks(),
                Every::Month => step.months(),
                Every::Year => step.years(),
            };
            done.checked_add(span).ok()?
        };
        let ended = self.last_day(start).is_some_and(|last| next > last);
        (!ended).then(|| (next, self.ending(left)))
    }
}

/// An `UNTIL` value: a day, or an instant in UTC. A local time, which RFC
/// 5545 allows for times without a zone, ends that day.
fn until(value: &str) -> Option<End> {
    let day = |text: &str| -> Option<Date> {
        (text.len() == 8 && text.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| {
                Date::new(
                    text[..4].parse().ok()?,
                    text[4..6].parse().ok()?,
                    text[6..].parse().ok()?,
                )
                .ok()
            })
            .flatten()
    };
    let Some((written, time)) = value.split_once('T') else {
        return day(value).map(End::Day);
    };
    let written = day(written)?;
    let digits = time.strip_suffix('Z').unwrap_or(time);
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if !time.ends_with('Z') {
        return Some(End::Day(written));
    }
    let number = |at: usize| digits[at..at + 2].parse().ok();
    let time = jiff::civil::Time::new(number(0)?, number(2)?, number(4)?.min(59), 0).ok()?;
    written
        .to_datetime(time)
        .to_zoned(TimeZone::UTC)
        .ok()
        .map(|at| End::At(at.timestamp()))
}

fn days_between(from: Date, to: Date) -> i64 {
    from.until(to)
        .map_or(0, |span| i64::from(span.get_days()))
        .max(0)
}

fn months_between(from: Date, to: Date) -> i64 {
    let months = |day: Date| i64::from(day.year()) * 12 + i64::from(day.month());
    (months(to) - months(from)).max(0)
}

#[cfg(all(test, feature = "ui"))]
mod tests;
