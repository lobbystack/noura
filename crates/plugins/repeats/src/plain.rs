//! The rules people pick, which have a short wording and a row in the
//! repeat menu. Any other rule Noura can follow reads "Custom".

use jiff::civil::{Date, Weekday};

use crate::{End, Every, Rule};

/// The weekdays, Monday first, with their RFC 5545 codes.
pub const WEEKDAYS: [(Weekday, &str); 7] = [
    (Weekday::Monday, "MO"),
    (Weekday::Tuesday, "TU"),
    (Weekday::Wednesday, "WE"),
    (Weekday::Thursday, "TH"),
    (Weekday::Friday, "FR"),
    (Weekday::Saturday, "SA"),
    (Weekday::Sunday, "SU"),
];

/// A weekday's RFC 5545 code.
pub fn code(day: Weekday) -> &'static str {
    WEEKDAYS[usize::try_from(day.to_monday_zero_offset()).unwrap_or(0)].1
}

/// Which dates of its period a rule gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum On {
    /// Every one: a daily rule.
    Each,
    /// These days of the week, Monday first.
    Weekdays(Vec<Weekday>),
    /// This day of the month, or the last one of a shorter month.
    MonthDay(i8),
    /// The first to fourth such weekday of the month, or the last for -1.
    Nth(i8, Weekday),
    /// This day of the year, February 28 standing in for February 29.
    YearDay(i8, i8),
    /// Such a weekday of this month, once a year.
    YearNth(i8, i8, Weekday),
    /// The day the series starts on, which the rule doesn't name.
    Start,
}

/// A rule with a short wording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plain {
    pub every: Every,
    pub interval: u16,
    pub on: On,
}

impl Plain {
    /// The plain rule for `every` that `day` falls on.
    pub fn on_day(every: Every, interval: u16, day: Date) -> Self {
        let on = match every {
            Every::Day => On::Each,
            Every::Week => On::Weekdays(vec![day.weekday()]),
            Every::Month => On::MonthDay(day.day()),
            Every::Year => On::YearDay(day.month(), day.day()),
        };
        Self {
            every,
            interval,
            on,
        }
    }

    /// Which of its kind `day`'s weekday is in its month: 1 to 4, or -1 for
    /// a fifth, since not every month has one.
    pub fn nth(day: Date) -> i8 {
        match (day.day() - 1) / 7 + 1 {
            5 => -1,
            nth => nth,
        }
    }

    /// The rule this stands for, ending as `end` says.
    pub fn rule(&self, end: End) -> Option<Rule> {
        let freq = match self.every {
            Every::Day => "DAILY",
            Every::Week => "WEEKLY",
            Every::Month => "MONTHLY",
            Every::Year => "YEARLY",
        };
        let mut text = format!("FREQ={freq}");
        if self.interval > 1 {
            text.push_str(&format!(";INTERVAL={}", self.interval));
        }
        match &self.on {
            On::Each | On::Start => {}
            On::Weekdays(days) => {
                let codes: Vec<&str> = WEEKDAYS
                    .iter()
                    .filter(|(day, _)| days.contains(day))
                    .map(|(_, code)| *code)
                    .collect();
                if codes.is_empty() {
                    return None;
                }
                text.push_str(&format!(";BYDAY={}", codes.join(",")));
            }
            // Short months take their last day.
            On::MonthDay(day @ 29..=31) => {
                let days: Vec<String> = (28..=*day).map(|day| day.to_string()).collect();
                text.push_str(&format!(";BYMONTHDAY={};BYSETPOS=-1", days.join(",")));
            }
            On::MonthDay(day) => text.push_str(&format!(";BYMONTHDAY={day}")),
            On::Nth(nth, day) => text.push_str(&format!(";BYDAY={nth}{}", code(*day))),
            On::YearDay(2, 29) => text.push_str(";BYMONTH=2;BYMONTHDAY=28,29;BYSETPOS=-1"),
            On::YearDay(month, day) => {
                text.push_str(&format!(";BYMONTH={month};BYMONTHDAY={day}"));
            }
            On::YearNth(month, nth, day) => {
                text.push_str(&format!(";BYMONTH={month};BYDAY={nth}{}", code(*day)));
            }
        }
        Some(Rule::parse(&text)?.ending(end))
    }

    /// The plain rule `rule` is, apart from its end, or `None` when it has
    /// no short wording.
    pub fn of(rule: &Rule) -> Option<Self> {
        let on = on(rule)?;
        Some(Self {
            every: rule.every,
            interval: rule.interval,
            on,
        })
    }
}

fn numbers(list: &str) -> Option<Vec<i8>> {
    list.split(',').map(|day| day.trim().parse().ok()).collect()
}

/// Each `BYDAY` value: which one, when it says, and the weekday.
fn weekdays(list: &str) -> Option<Vec<(Option<i8>, Weekday)>> {
    list.split(',')
        .map(|value| {
            let value = value.trim();
            let (nth, day) = value.split_at_checked(value.len().checked_sub(2)?)?;
            let (day, _) = WEEKDAYS.iter().find(|(_, code)| *code == day)?;
            let nth = match nth {
                "" => None,
                nth => Some(nth.parse().ok()?),
            };
            Some((nth, *day))
        })
        .collect()
}

fn on(rule: &Rule) -> Option<On> {
    let by_day = match rule.part("BYDAY") {
        Some(list) => Some(weekdays(list)?),
        None => None,
    };
    let by_month_day = match rule.part("BYMONTHDAY") {
        Some(list) => Some(numbers(list)?),
        None => None,
    };
    let by_month = match rule.part("BYMONTH") {
        Some(list) => Some(numbers(list)?),
        None => None,
    };
    let position = match rule.part("BYSETPOS") {
        Some(list) => Some(numbers(list)?),
        None => None,
    };
    if rule.part("BYYEARDAY").is_some() || rule.part("BYWEEKNO").is_some() {
        return None;
    }
    let month_day = |days: &[i8]| match (days, position.as_deref()) {
        ([-1], None) => Some(31),
        ([day @ 1..=31], None) => Some(*day),
        // The last of a run that starts at 28, as Noura writes it.
        (days, Some([-1])) if (2..=4).contains(&days.len()) => (28..)
            .zip(days)
            .all(|(want, day)| want == *day)
            .then(|| days[days.len() - 1]),
        _ => None,
    };
    // "2TU", and "TU" with a position of 2, both mean the second Tuesday.
    let nth = |days: &[(Option<i8>, Weekday)]| match (days, position.as_deref()) {
        ([(Some(nth), day)], None) => Some((*nth, *day)),
        ([(None, day)], Some([nth])) => Some((*nth, *day)),
        _ => None,
    };
    let named = |(nth, day): (i8, Weekday)| matches!(nth, -1 | 1..=4).then_some((nth, day));
    match (rule.every, by_day, by_month_day, by_month) {
        (Every::Day, None, None, None) if position.is_none() => Some(On::Each),
        // Every weekday, as some calendars write it.
        (Every::Day, Some(days), None, None) if position.is_none() && rule.interval == 1 => {
            week(&days)
        }
        (Every::Week, Some(days), None, None) if position.is_none() => week(&days),
        (_, None, None, None) if position.is_none() => Some(On::Start),
        // A 29th to 31st written alone skips the months without one.
        (Every::Month, None, Some(days), None) => month_day(&days)
            .filter(|day| *day <= 28 || days.len() > 1 || days == [-1])
            .map(On::MonthDay),
        (Every::Month, Some(days), None, None) => nth(&days)
            .and_then(named)
            .map(|(nth, day)| On::Nth(nth, day)),
        (Every::Year, None, Some(days), Some(months)) => match (months.as_slice(), days.as_slice())
        {
            ([2], [28, 29]) if position.as_deref() == Some(&[-1]) => Some(On::YearDay(2, 29)),
            ([2], [day]) if *day > 28 => None,
            ([month], [day @ 1..=31]) if position.is_none() => Some(On::YearDay(*month, *day)),
            _ => None,
        },
        (Every::Year, Some(days), None, Some(months)) => match months.as_slice() {
            [month] => nth(&days)
                .and_then(named)
                .map(|(nth, day)| On::YearNth(*month, nth, day)),
            _ => None,
        },
        _ => None,
    }
}

fn week(days: &[(Option<i8>, Weekday)]) -> Option<On> {
    if days.iter().any(|(nth, _)| nth.is_some()) {
        return None;
    }
    Some(On::Weekdays(
        WEEKDAYS
            .iter()
            .map(|(day, _)| *day)
            .filter(|day| days.iter().any(|(_, listed)| listed == day))
            .collect(),
    ))
}
