//! When a task or an event is: on a day, or at a time in a time zone.

use jiff::{Timestamp, civil::Date, civil::Time, tz::Offset, tz::TimeZone};

/// A day, or a time in the zone its series keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    Day(Date),
    At(jiff::Zoned),
}

impl When {
    /// What `value` holds: `YYYY-MM-DD`, or RFC 3339 with an offset. The
    /// time belongs to the zone `named`, such as `America/Toronto`. Without
    /// one it belongs to `device` when that had the same offset then, and
    /// otherwise to the offset itself.
    pub fn parse(value: &str, named: Option<&str>, device: &TimeZone) -> Option<Self> {
        if value.len() == 10 {
            return value.parse().ok().map(Self::Day);
        }
        let at: Timestamp = value.parse().ok()?;
        let zone = named
            .and_then(|name| TimeZone::get(name.trim()).ok())
            .or_else(|| {
                let offset = offset(value)?;
                Some(if device.to_offset(at) == offset {
                    device.clone()
                } else {
                    TimeZone::fixed(offset)
                })
            })
            .unwrap_or_else(|| device.clone());
        Some(Self::At(at.to_zoned(zone)))
    }

    /// The day in its own zone, which names the date in its series.
    pub fn day(&self) -> Date {
        match self {
            Self::Day(day) => *day,
            Self::At(at) => at.date(),
        }
    }

    /// The same time on another day. A time the clocks skip that day moves
    /// to the next one that exists, and one that happens twice takes the
    /// first.
    pub fn on(&self, day: Date) -> Option<Self> {
        match self {
            Self::Day(_) => Some(Self::Day(day)),
            Self::At(at) => day
                .to_datetime(at.time())
                .to_zoned(at.time_zone().clone())
                .ok()
                .map(Self::At),
        }
    }

    /// The same instant on the clock of `zone`. A day stays as it is.
    pub fn in_zone(self, zone: &TimeZone) -> Self {
        match self {
            Self::Day(day) => Self::Day(day),
            Self::At(at) => Self::At(at.with_time_zone(zone.clone())),
        }
    }

    /// The value as a file holds it.
    pub fn text(&self) -> String {
        match self {
            Self::Day(day) => day.to_string(),
            Self::At(at) => at.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        }
    }

    /// The instant it starts, with a day starting at its midnight in `zone`.
    pub fn instant(&self, zone: &TimeZone) -> Option<Timestamp> {
        match self {
            Self::Day(day) => day
                .to_zoned(zone.clone())
                .ok()
                .map(|start| start.timestamp()),
            Self::At(at) => Some(at.timestamp()),
        }
    }

    /// Today for this series: in its own zone when it has a time, and
    /// otherwise on the device.
    pub fn today(&self, now: Timestamp, device: &TimeZone) -> Date {
        match self {
            Self::Day(_) => now.to_zoned(device.clone()).date(),
            Self::At(at) => now.to_zoned(at.time_zone().clone()).date(),
        }
    }

    /// The last day this time of day comes no later than `at`.
    pub(crate) fn last_day_by(&self, at: Timestamp) -> Date {
        match self {
            // A day's rule ends on the day written, whatever the zone.
            Self::Day(_) => at.to_zoned(TimeZone::UTC).date(),
            Self::At(start) => {
                let at = at.to_zoned(start.time_zone().clone());
                if at.time() >= start.time() {
                    at.date()
                } else {
                    at.date().yesterday().unwrap_or(Date::MIN)
                }
            }
        }
    }

    /// The end of a rule whose last day is `day`, as RFC 5545 wants it: a
    /// day for a series of days, an instant for one with times.
    pub fn ends_on(&self, day: Date) -> crate::End {
        let Self::At(at) = self else {
            return crate::End::Day(day);
        };
        day.to_datetime(Time::constant(23, 59, 59, 0))
            .to_zoned(at.time_zone().clone())
            .map_or(crate::End::Day(day), |end| crate::End::At(end.timestamp()))
    }
}

/// The offset an RFC 3339 time ends with.
fn offset(value: &str) -> Option<Offset> {
    if value.ends_with(['Z', 'z']) {
        return Some(Offset::UTC);
    }
    let at = value.len().checked_sub(6)?;
    let (sign, rest) = value.get(at..)?.split_at_checked(1)?;
    let (hours, minutes) = rest.split_once(':')?;
    let seconds = hours.parse::<i32>().ok()? * 3600 + minutes.parse::<i32>().ok()? * 60;
    Offset::from_seconds(if sign == "-" { -seconds } else { seconds }).ok()
}

/// How long an occurrence lasts, in the terms its series keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub start: When,
    pub end: Option<When>,
}

impl Span {
    /// The start and end `start` and `end` hold. An end of the other kind,
    /// or not after the start, counts as none.
    pub fn parse(
        start: &str,
        end: Option<&str>,
        named: Option<&str>,
        device: &TimeZone,
    ) -> Option<Self> {
        let start = When::parse(start, named, device)?;
        let end = end
            .and_then(|end| When::parse(end, named, device))
            .and_then(|end| match (&start, end) {
                (When::Day(from), When::Day(to)) if to > *from => Some(When::Day(to)),
                // The end keeps the start's zone, whatever offset it holds.
                (When::At(from), When::At(to)) if to.timestamp() > from.timestamp() => {
                    Some(When::At(to.with_time_zone(from.time_zone().clone())))
                }
                _ => None,
            });
        Some(Self { start, end })
    }

    /// The same span on the clock of `zone`.
    pub fn in_zone(self, zone: &TimeZone) -> Self {
        Self {
            start: self.start.in_zone(zone),
            end: self.end.map(|end| end.in_zone(zone)),
        }
    }

    /// The same span when it starts on `day`. It keeps its clock times, so
    /// a night shift still ends at 7:00 when the clocks change.
    pub fn on(&self, day: Date) -> Option<Self> {
        let start = self.start.on(day)?;
        let end = match &self.end {
            None => None,
            Some(end) => {
                let days = self.start.day().until(end.day()).ok()?;
                let moved = end.on(day.checked_add(days).ok()?)?;
                match (&start, moved) {
                    (When::At(from), When::At(to)) if to.timestamp() <= from.timestamp() => {
                        let (When::At(first), When::At(last)) = (&self.start, end) else {
                            return None;
                        };
                        let length = first.timestamp().duration_until(last.timestamp());
                        Some(When::At(from.checked_add(length).ok()?))
                    }
                    (_, moved) => Some(moved),
                }
            }
        };
        Some(Self { start, end })
    }
}
