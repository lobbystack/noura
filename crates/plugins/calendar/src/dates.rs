//! The device's day and time zone, the bounds of the days a view shows,
//! and how a date reads in the Inbox.

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use plugin_sdk::{
    clock,
    locale::{self, Lang},
};
use repeats::when::When;

/// The day it is in this device's time zone, and that zone.
pub(crate) struct Now {
    pub(crate) zone: TimeZone,
    pub(crate) today: Date,
}

impl Now {
    /// The device's clock, which the host gives: plugins have no other.
    pub(crate) fn read() -> Self {
        let reading = clock::now();
        let instant = reading.instant.parse().unwrap_or(Timestamp::UNIX_EPOCH);
        let zone = zone(&reading.time_zone);
        let today = instant.to_zoned(zone.clone()).date();
        Self { zone, today }
    }

    /// The first instant of `day` in the device's time zone, in RFC 3339
    /// with the offset the zone has then, such as
    /// `2026-10-21T00:00:00-04:00`: the bound a range of days starts or
    /// ends at.
    pub(crate) fn midnight(&self, day: Date) -> String {
        self.at(day, jiff::civil::Time::midnight())
    }

    /// The instant `time` on `day` in the device's time zone, in RFC 3339
    /// with the offset the zone has then, such as
    /// `2026-10-21T09:00:00-04:00`.
    pub(crate) fn at(&self, day: Date, time: jiff::civil::Time) -> String {
        match day.to_datetime(time).to_zoned(self.zone.clone()) {
            Ok(start) => written(&start),
            Err(_) => format!("{day}T{}Z", time.strftime("%H:%M:%S")),
        }
    }

    /// The instant `at` in RFC 3339 with the offset the device's time zone
    /// has then, as a file holds it.
    pub(crate) fn stamp(&self, at: Timestamp) -> String {
        written(&at.to_zoned(self.zone.clone()))
    }

    /// `at` in the device's time zone.
    pub(crate) fn local(&self, at: Timestamp) -> jiff::Zoned {
        at.to_zoned(self.zone.clone())
    }

    /// The day `when` shows on here.
    pub(crate) fn day(&self, when: &When) -> Date {
        when.clone().in_zone(&self.zone).day()
    }

    /// The instant `start`, a date or an instant, begins at on this
    /// device: a date at its first instant in the device's time zone,
    /// where the rules put it at midnight in UTC. `None` for a malformed
    /// start.
    pub(crate) fn instant(&self, start: &str) -> Option<Timestamp> {
        if start.len() == 10 {
            let day = start.parse::<Date>().ok()?;
            return day
                .to_zoned(self.zone.clone())
                .ok()
                .map(|day| day.timestamp());
        }
        start.parse().ok()
    }

    /// How `start`, a date or an instant, reads in a list: Today,
    /// Tomorrow, a weekday within the week or a short date, and the time
    /// on the device's clock for an instant, alone when it falls today.
    pub(crate) fn label(&self, start: &str) -> String {
        if start.len() == 10 {
            return start
                .parse::<Date>()
                .map_or_else(|_| start.to_owned(), |day| day_name(day, self.today));
        }
        let Ok(at) = start.parse::<Timestamp>() else {
            return start.to_owned();
        };
        let local = at.to_zoned(self.zone.clone());
        let time = locale::time(local.hour(), local.minute());
        if local.date() == self.today {
            time
        } else {
            format!("{} {time}", day_name(local.date(), self.today))
        }
    }
}

/// `at` in RFC 3339 with its offset, to the second.
fn written(at: &jiff::Zoned) -> String {
    let offset = at.offset().seconds();
    let sign = if offset < 0 { '-' } else { '+' };
    let minutes = offset.unsigned_abs() / 60;
    format!(
        "{}T{}{sign}{:02}:{:02}",
        at.date(),
        at.time().strftime("%H:%M:%S"),
        minutes / 60,
        minutes % 60
    )
}

/// The time zone the host names: an IANA name, or an offset such as
/// `-04:00` for a zone without one. Anything else reads as UTC.
fn zone(name: &str) -> TimeZone {
    if let Some(sign) = name.chars().next().filter(|sign| matches!(sign, '+' | '-')) {
        let (hours, minutes) = name[1..].split_once(':').unwrap_or((&name[1..], "0"));
        let seconds =
            hours.parse::<i32>().unwrap_or(0) * 3600 + minutes.parse::<i32>().unwrap_or(0) * 60;
        let seconds = if sign == '-' { -seconds } else { seconds };
        return jiff::tz::Offset::from_seconds(seconds).map_or(TimeZone::UTC, TimeZone::fixed);
    }
    TimeZone::get(name).unwrap_or(TimeZone::UTC)
}

/// `day` as a list reads it, from `today`.
pub(crate) fn day_name(day: Date, today: Date) -> String {
    day_name_in(day, today, locale::lang())
}

pub(crate) fn day_name_in(day: Date, today: Date, lang: Lang) -> String {
    // Subtracting dates gives a span of whole days.
    let offset = (day - today).get_days();
    lang.format_relative_day(
        offset,
        usize::try_from(day.weekday().to_monday_zero_offset()).unwrap_or(0),
        day.year(),
        day.month(),
        day.day(),
        day.year() == today.year(),
    )
}

/// `day` moved by `days`, or `day` itself at the ends of the calendar.
pub(crate) fn add_days(day: Date, days: i64) -> Date {
    day.checked_add(days.days()).unwrap_or(day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_names_localize_across_en_fr_es() {
        let today: Date = "2026-11-21".parse().unwrap();
        let tomorrow: Date = "2026-11-22".parse().unwrap();
        let later: Date = "2026-12-03".parse().unwrap();
        let next_year: Date = "2027-01-10".parse().unwrap();

        assert_eq!(day_name_in(today, today, Lang::En), "Today");
        assert_eq!(day_name_in(today, today, Lang::Fr), "Aujourd'hui");
        assert_eq!(day_name_in(today, today, Lang::Es), "Hoy");
        assert_eq!(day_name_in(tomorrow, today, Lang::Fr), "Demain");
        assert_eq!(day_name_in(tomorrow, today, Lang::Es), "Mañana");
        assert_eq!(day_name_in(later, today, Lang::En), "Dec 3");
        assert_eq!(day_name_in(later, today, Lang::Fr), "3 déc.");
        assert_eq!(day_name_in(later, today, Lang::Es), "3 dic");
        assert_eq!(day_name_in(next_year, today, Lang::Fr), "10 janv. 2027");
        assert_eq!(day_name_in(next_year, today, Lang::Es), "10 ene 2027");
    }
}
