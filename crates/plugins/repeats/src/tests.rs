use jiff::{
    ToSpan,
    civil::{Date, Weekday, date},
    tz::TimeZone,
};
use plugin_sdk::locale::Lang;
use proptest::prelude::*;
use serde_json::json;

use crate::{
    End, Every, Rule,
    log::{self, Did, Entry},
    plain::{On, Plain},
    when::{Span, When},
    words,
};

fn rule(text: &str) -> Rule {
    Rule::parse(text).unwrap_or_else(|| panic!("{text} should read"))
}

fn dates(text: &str, start: Date, to: Date) -> Vec<String> {
    rule(text)
        .between(&When::Day(start), start, to)
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn next(text: &str, due: Date, after: Date) -> Option<(String, String)> {
    rule(text)
        .after(&When::Day(due), after)
        .map(|(day, rule)| (day.to_string(), rule.text()))
}

#[test]
fn rules_noura_cannot_follow_do_not_read() {
    for text in [
        "",
        "every monday",
        "FREQ=HOURLY",
        "FREQ=DAILY;BYHOUR=9,17",
        "FREQ=DAILY;INTERVAL=0",
        "FREQ=DAILY;COUNT=0",
        "FREQ=DAILY;COUNT=2;UNTIL=20270101",
        "FREQ=DAILY;FREQ=WEEKLY",
        "FREQ=DAILY;RSCALE=GREGORIAN",
        "FREQ=DAILY;X-FOO=1",
        "FREQ=WEEKLY;BYDAY=XX",
        "FREQ=MONTHLY;BYDAY=xMO",
        "FREQ=WEEKLY;WKST=2MO",
        "FREQ=YEARLY;BYMONTH=13",
        "FREQ=MONTHLY;BYMONTHDAY=40",
        "FREQ=DAILY;UNTIL=soon",
        "INTERVAL=2",
    ] {
        assert_eq!(Rule::parse(text), None, "{text}");
    }
    assert_eq!(Rule::parse(&"A".repeat(2_000)), None);
}

#[test]
fn a_rule_keeps_its_text() {
    for text in [
        "FREQ=DAILY",
        "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;WKST=SU",
        "FREQ=MONTHLY;BYDAY=2TU;COUNT=5",
        "FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=23;UNTIL=20301231",
        "FREQ=DAILY;UNTIL=20270105T045959Z",
    ] {
        assert_eq!(rule(text).text(), text);
    }
    assert_eq!(rule("rrule:freq=daily").text(), "FREQ=DAILY");
}

#[test]
fn the_last_days_of_a_month_do_not_skip_short_months() {
    let on = |day| {
        Plain {
            every: Every::Month,
            interval: 1,
            on: On::MonthDay(day),
        }
        .rule(End::Never)
        .unwrap()
        .text()
    };
    assert_eq!(
        dates(&on(31), date(2027, 1, 31), date(2027, 6, 1)),
        [
            "2027-01-31",
            "2027-02-28",
            "2027-03-31",
            "2027-04-30",
            "2027-05-31"
        ]
    );
    assert_eq!(
        dates(&on(30), date(2027, 1, 30), date(2027, 4, 1)),
        ["2027-01-30", "2027-02-28", "2027-03-30"]
    );
    // The standard's own meaning stays for a rule written elsewhere.
    assert_eq!(
        dates(
            "FREQ=MONTHLY;BYMONTHDAY=31",
            date(2027, 1, 31),
            date(2027, 6, 1)
        ),
        ["2027-01-31", "2027-03-31", "2027-05-31"]
    );
}

#[test]
fn february_29_falls_on_the_28th_in_other_years() {
    let leap = Plain::on_day(Every::Year, 1, date(2028, 2, 29))
        .rule(End::Never)
        .unwrap();
    assert_eq!(
        dates(&leap.text(), date(2028, 2, 29), date(2033, 1, 1)),
        [
            "2028-02-29",
            "2029-02-28",
            "2030-02-28",
            "2031-02-28",
            "2032-02-29"
        ]
    );
}

#[test]
fn weeks_months_and_years_keep_their_phase() {
    assert_eq!(
        dates(
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE",
            date(2026, 12, 21),
            date(2027, 1, 20)
        ),
        [
            "2026-12-21",
            "2026-12-23",
            "2027-01-04",
            "2027-01-06",
            "2027-01-18"
        ]
    );
    assert_eq!(
        dates(
            "FREQ=MONTHLY;BYDAY=2TU",
            date(2027, 1, 12),
            date(2027, 4, 1)
        ),
        ["2027-01-12", "2027-02-09", "2027-03-09"]
    );
}

#[test]
fn the_next_date_comes_after_both_the_due_date_and_today() {
    let weekly = "FREQ=WEEKLY;BYDAY=MO";
    let monday = date(2026, 12, 21);
    // On the day, three weeks late, and early.
    for (today, want) in [
        (monday, "2026-12-28"),
        (date(2027, 1, 13), "2027-01-18"),
        (date(2026, 12, 18), "2026-12-28"),
    ] {
        let (day, _) = next(weekly, monday, today.max(monday)).unwrap();
        assert_eq!(day, want, "{today}");
    }
}

#[test]
fn a_count_counts_down_and_ends() {
    let daily = "FREQ=DAILY;COUNT=4";
    let first = date(2026, 12, 21);
    assert_eq!(
        next(daily, first, first),
        Some(("2026-12-22".into(), "FREQ=DAILY;COUNT=3".into()))
    );
    assert_eq!(
        next(daily, first, date(2026, 12, 23)),
        Some(("2026-12-24".into(), "FREQ=DAILY;COUNT=1".into()))
    );
    assert_eq!(next(daily, first, date(2026, 12, 24)), None);
    assert_eq!(next("FREQ=DAILY;COUNT=1", first, first), None);
    assert_eq!(dates(daily, first, date(2028, 1, 1)).len(), 4);
}

#[test]
fn an_end_date_is_the_last_one_included() {
    let start = date(2026, 12, 21);
    let text = "FREQ=DAILY;UNTIL=20261223";
    assert_eq!(dates(text, start, date(2027, 1, 1)).len(), 3);
    assert_eq!(next(text, start, date(2026, 12, 23)), None);
    // At 22:00 in Toronto, an end at 23:59:59 there keeps that day.
    let zone = TimeZone::get("America/Toronto").unwrap();
    let at = When::parse("2026-12-21T22:00:00-05:00", Some("America/Toronto"), &zone).unwrap();
    let end = at.ends_on(date(2026, 12, 23));
    let rule = rule("FREQ=DAILY").ending(end);
    assert_eq!(rule.text(), "FREQ=DAILY;UNTIL=20261224T045959Z");
    assert_eq!(rule.between(&at, start, date(2027, 1, 1)).len(), 3);
}

#[test]
fn counting_from_completion_ignores_the_due_date() {
    let done = date(2026, 12, 25);
    let after = |text: &str, done| {
        rule(text)
            .after_done(&When::Day(done), done)
            .map(|(day, rule)| (day.to_string(), rule.text()))
    };
    assert_eq!(
        after("FREQ=DAILY;INTERVAL=3;COUNT=2", done),
        Some(("2026-12-28".into(), "FREQ=DAILY;INTERVAL=3;COUNT=1".into()))
    );
    assert_eq!(after("FREQ=DAILY;COUNT=1", done), None);
    assert_eq!(
        after("FREQ=MONTHLY", date(2027, 1, 31)).unwrap().0,
        "2027-02-28"
    );
    assert_eq!(after("FREQ=WEEKLY;UNTIL=20261226", done), None);
    // An end on the 26th in Toronto is an instant on the 27th in UTC.
    let toronto = TimeZone::get("America/Toronto").unwrap();
    let evening = When::parse("2026-12-25T20:00:00-05:00", None, &toronto).unwrap();
    let ending = rule("FREQ=DAILY;INTERVAL=2").ending(evening.ends_on(date(2026, 12, 26)));
    assert_eq!(ending.after_done(&evening, done), None);
}

#[test]
fn a_rule_without_dates_ends_quickly() {
    let started = std::time::Instant::now();
    assert_eq!(
        next(
            "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
            date(2026, 12, 21),
            date(2026, 12, 21)
        ),
        None
    );
    assert_eq!(
        next(
            "FREQ=DAILY;BYMONTH=2;BYMONTHDAY=30",
            date(2026, 12, 21),
            date(2026, 12, 21)
        ),
        None
    );
    assert!(started.elapsed().as_millis() < 1_000);
}

#[test]
fn a_series_keeps_its_clock_time_across_daylight_saving() {
    let paris = TimeZone::get("Europe/Paris").unwrap();
    let span = Span::parse(
        "2027-03-08T09:00:00-05:00",
        Some("2027-03-08T10:00:00-05:00"),
        Some("America/Toronto"),
        &paris,
    )
    .unwrap();
    let later = span.on(date(2027, 3, 15)).unwrap();
    assert_eq!(later.start.text(), "2027-03-15T09:00:00-04:00");
    assert_eq!(later.end.unwrap().text(), "2027-03-15T10:00:00-04:00");
}

#[test]
fn a_time_the_clocks_skip_or_repeat_has_one_answer() {
    let zone = TimeZone::get("America/Toronto").unwrap();
    let at = |text: &str, day| {
        When::parse(text, Some("America/Toronto"), &zone)
            .unwrap()
            .on(day)
            .unwrap()
            .text()
    };
    assert_eq!(
        at("2027-03-13T02:30:00-05:00", date(2027, 3, 14)),
        "2027-03-14T03:30:00-04:00"
    );
    assert_eq!(
        at("2026-10-31T01:30:00-04:00", date(2026, 11, 1)),
        "2026-11-01T01:30:00-04:00"
    );
}

#[test]
fn a_night_shift_ends_at_the_same_clock_time() {
    let zone = TimeZone::get("America/Toronto").unwrap();
    let span = Span::parse(
        "2027-03-12T23:00:00-05:00",
        Some("2027-03-13T07:00:00-05:00"),
        Some("America/Toronto"),
        &zone,
    )
    .unwrap();
    assert_eq!(
        span.on(date(2027, 3, 13)).unwrap().end.unwrap().text(),
        "2027-03-14T07:00:00-04:00"
    );
}

#[test]
fn a_time_without_a_named_zone_takes_the_devices_when_it_fits() {
    let toronto = TimeZone::get("America/Toronto").unwrap();
    let paris = TimeZone::get("Europe/Paris").unwrap();
    let summer = |device: &TimeZone| {
        When::parse("2027-01-04T09:00:00-05:00", None, device)
            .unwrap()
            .on(date(2027, 7, 5))
            .unwrap()
            .text()
    };
    assert_eq!(summer(&toronto), "2027-07-05T09:00:00-04:00");
    assert_eq!(summer(&paris), "2027-07-05T09:00:00-05:00");
}

#[test]
fn log_lines_round_trip_and_stay_bounded() {
    let line = "2026-12-21 done 2026-12-21T14:03:00Z";
    let entry = Entry::parse(line).unwrap();
    assert_eq!((entry.did, entry.day), (Did::Done, date(2026, 12, 21)));
    assert_eq!(entry.text(), line);
    assert_eq!(Entry::parse("2026-12-21 maybe 2026-12-21T14:03:00Z"), None);
    assert_eq!(Entry::parse("a note by hand"), None);
    let lines = log::with(vec!["by hand".into(); log::MOST], &entry);
    assert_eq!(lines.len(), log::MOST);
    assert_eq!(lines.last().unwrap(), line);
    // What isn't a line Noura writes stays, whatever it is.
    let held = json!([line, 7, {"by": "hand"}]);
    assert_eq!(json!(log::lines(Some(&held))), held);
    assert_eq!(log::lines(Some(&json!("by hand"))), ["by hand"]);
    assert!(log::lines(None).is_empty());
}

#[test]
fn rules_read_naturally_in_each_language() {
    let start = When::Day(date(2026, 12, 23));
    for (text, en, fr, es) in [
        (
            "FREQ=DAILY",
            "Every day",
            "Tous les jours",
            "Todos los días",
        ),
        (
            "FREQ=DAILY;INTERVAL=2",
            "Every other day",
            "Un jour sur deux",
            "Cada 2 días",
        ),
        (
            "FREQ=DAILY;INTERVAL=3",
            "Every 3 days",
            "Tous les 3 jours",
            "Cada 3 días",
        ),
        (
            "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
            "Every weekday",
            "Du lundi au vendredi",
            "De lunes a viernes",
        ),
        (
            "FREQ=WEEKLY",
            "Every Wednesday",
            "Tous les mercredis",
            "Todos los miércoles",
        ),
        (
            "FREQ=WEEKLY;BYDAY=SA,SU",
            "Every Saturday and Sunday",
            "Tous les samedis et dimanches",
            "Todos los sábados y domingos",
        ),
        (
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU",
            "Every other Tuesday",
            "Un mardi sur deux",
            "Un martes de cada dos",
        ),
        (
            "FREQ=WEEKLY;INTERVAL=3;BYDAY=MO,WE",
            "Every 3 weeks on Monday and Wednesday",
            "Toutes les 3 semaines, le lundi et le mercredi",
            "Cada 3 semanas, el lunes y el miércoles",
        ),
        (
            "FREQ=MONTHLY",
            "Every month on the 23rd",
            "Le 23 de chaque mois",
            "El 23 de cada mes",
        ),
        (
            "FREQ=MONTHLY;BYMONTHDAY=1",
            "Every month on the 1st",
            "Le 1er de chaque mois",
            "El 1 de cada mes",
        ),
        (
            "FREQ=MONTHLY;BYMONTHDAY=11",
            "Every month on the 11th",
            "Le 11 de chaque mois",
            "El 11 de cada mes",
        ),
        (
            "FREQ=MONTHLY;BYMONTHDAY=28,29,30,31;BYSETPOS=-1",
            "Every month on the last day",
            "Le dernier jour de chaque mois",
            "El último día de cada mes",
        ),
        (
            "FREQ=MONTHLY;BYDAY=2TU",
            "Every month on the second Tuesday",
            "Le deuxième mardi de chaque mois",
            "El segundo martes de cada mes",
        ),
        (
            "FREQ=MONTHLY;INTERVAL=3;BYDAY=-1FR",
            "Every 3 months on the last Friday",
            "Tous les 3 mois, le dernier vendredi",
            "Cada 3 meses, el último viernes",
        ),
        (
            "FREQ=YEARLY",
            "Every year on December 23",
            "Le 23 décembre de chaque année",
            "El 23 de diciembre de cada año",
        ),
        (
            "FREQ=YEARLY;BYMONTH=4;BYDAY=1SU",
            "Every year on the first Sunday of April",
            "Le premier dimanche d'avril de chaque année",
            "El primer domingo de abril de cada año",
        ),
        (
            "FREQ=DAILY;COUNT=5",
            "Every day, 5 times",
            "Tous les jours, 5 fois",
            "Todos los días, 5 veces",
        ),
        (
            "FREQ=DAILY;UNTIL=20270105",
            "Every day, until Jan 5, 2027",
            "Tous les jours, jusqu'au 5 janv. 2027",
            "Todos los días, hasta el 5 ene 2027",
        ),
        (
            "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
            "Custom",
            "Personnalisé",
            "Personalizado",
        ),
        (
            "FREQ=MONTHLY;BYMONTHDAY=31",
            "Custom",
            "Personnalisé",
            "Personalizado",
        ),
    ] {
        let read = |lang| words::rule(&rule(text), &start, false, lang);
        assert_eq!(
            [read(Lang::En), read(Lang::Fr), read(Lang::Es)],
            [en, fr, es],
            "{text}"
        );
    }
    let done = |lang| words::rule(&rule("FREQ=DAILY;INTERVAL=3"), &start, true, lang);
    assert_eq!(done(Lang::En), "3 days after completion");
    assert_eq!(done(Lang::Fr), "3 jours après l'avoir terminée");
    assert_eq!(done(Lang::Es), "3 días después de completarla");
}

#[test]
fn an_end_reads_as_the_last_day_on_the_series_own_clock() {
    let zone = TimeZone::get("America/Toronto").unwrap();
    let start = When::parse("2026-12-21T09:00:00-05:00", None, &zone).unwrap();
    let read = |rule: &Rule| words::rule(rule, &start, false, Lang::En);
    let ending = rule("FREQ=DAILY").ending(start.ends_on(date(2027, 1, 5)));
    assert_eq!(ending.text(), "FREQ=DAILY;UNTIL=20270106T045959Z");
    assert_eq!(read(&ending), "Every day, until Jan 5, 2027");
    // The end other calendars write: the instant of the last date.
    assert_eq!(
        read(&rule("FREQ=DAILY;UNTIL=20270105T140000Z")),
        "Every day, until Jan 5, 2027"
    );
}

fn any_day() -> impl Strategy<Value = Date> {
    (0i64..25_000).prop_map(|days| date(1990, 1, 1).checked_add(days.days()).unwrap())
}

fn any_plain() -> impl Strategy<Value = (Plain, Date)> {
    let every = prop_oneof![
        Just(Every::Day),
        Just(Every::Week),
        Just(Every::Month),
        Just(Every::Year)
    ];
    (every, 1u16..8, any_day(), any::<bool>(), 1u8..127).prop_map(
        |(every, interval, start, nth, mask)| {
            let mut plain = Plain::on_day(every, interval, start);
            if every == Every::Month && nth {
                plain.on = On::Nth(Plain::nth(start), start.weekday());
            }
            if every == Every::Week {
                let days: Vec<Weekday> = crate::plain::WEEKDAYS
                    .iter()
                    .enumerate()
                    .filter(|(at, (day, _))| mask & (1 << at) != 0 || *day == start.weekday())
                    .map(|(_, (day, _))| *day)
                    .collect();
                plain.on = On::Weekdays(days);
            }
            (plain, start)
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn a_picked_rule_reads_back_as_picked((plain, _) in any_plain(), count in 1u32..500) {
        let rule = plain.rule(End::Count(count)).unwrap();
        prop_assert_eq!(Plain::of(&rule), Some(plain));
        prop_assert_eq!(Rule::parse(&rule.text()), Some(rule));
    }

    /// Skipping whole periods gives what counting every date gives.
    #[test]
    fn jumping_ahead_finds_the_same_dates((plain, start) in any_plain(), ahead in 0i64..9_000) {
        let rule = plain.rule(End::Never).unwrap();
        let start = When::Day(start);
        let from = start.day().checked_add(ahead.days()).unwrap();
        let to = from.checked_add(800.days()).unwrap();
        let counted: Vec<Date> = rule
            .ending(End::Count(100_000))
            .between(&start, start.day(), to)
            .into_iter()
            .filter(|day| *day >= from)
            .collect();
        prop_assert_eq!(rule.between(&start, from, to), counted);
    }

    /// Completing one date after another walks the same dates the calendar
    /// shows, whatever the end.
    #[test]
    fn completing_walks_the_series((plain, start) in any_plain(), count in 1u32..12) {
        let mut rule = plain.rule(End::Count(count)).unwrap();
        let shown = rule.between(&When::Day(start), start, date(2600, 1, 1));
        let mut walked = vec![start];
        let mut due = start;
        while let Some((day, rest)) = rule.after(&When::Day(due), due) {
            prop_assert!(day > due);
            walked.push(day);
            (due, rule) = (day, rest);
        }
        prop_assert_eq!(walked.len(), count as usize);
        prop_assert_eq!(walked, shown);
    }

    #[test]
    fn any_text_reads_or_is_refused(text in "\\PC{0,60}") {
        let _ = Rule::parse(&text);
    }

    #[test]
    fn any_rule_like_text_gives_ordered_dates(
        freq in "(DAILY|WEEKLY|MONTHLY|YEARLY)",
        part in "(BYDAY=(MO|2TU|-1FR|5SU)|BYMONTHDAY=(-31|-1|1|31)|BYMONTH=(2|12)|BYYEARDAY=(-1|366)|BYWEEKNO=(1|53))",
        interval in 1u16..200,
        start in any_day(),
    ) {
        if let Some(rule) = Rule::parse(&format!("FREQ={freq};INTERVAL={interval};{part}")) {
            let to = start.checked_add(2_000.days()).unwrap();
            let dates = rule.between(&When::Day(start), start, to);
            prop_assert!(dates.windows(2).all(|pair| pair[0] < pair[1]));
            prop_assert!(dates.iter().all(|day| *day >= start && *day < to));
        }
    }
}
