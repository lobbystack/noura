use jiff::civil::date;

use super::*;

fn zone() -> TimeZone {
    TimeZone::get("America/Toronto").unwrap()
}

fn map(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

/// Mondays at 9:00 in Toronto, from December 21, 2026.
fn mondays() -> Map<String, Value> {
    map(json!({
        "calendar": "calendar_01j00000000000000000000001",
        "start": "2026-12-21T09:00:00-05:00",
        "end": "2026-12-21T10:00:00-05:00",
        "time_zone": "America/Toronto",
        "repeat": "FREQ=WEEKLY;BYDAY=MO",
    }))
}

fn read(properties: &Map<String, Value>) -> Series {
    Series::read(properties, &zone()).unwrap()
}

fn applied(properties: &Map<String, Value>, plan: &Plan) -> Map<String, Value> {
    let mut after = properties.clone();
    after.extend(plan.set.clone());
    for key in &plan.remove {
        after.remove(key);
    }
    after
}

fn starts(properties: &Map<String, Value>, from: Date, to: Date) -> Vec<String> {
    let mut starts: Vec<String> = read(properties)
        .occurrences(from, to)
        .into_iter()
        .map(|occurrence| occurrence.start[..16].to_owned())
        .collect();
    starts.sort();
    starts
}

fn span(start: &str, end: &str) -> Span {
    Span::parse(start, Some(end), Some("America/Toronto"), &zone()).unwrap()
}

const FROM: Date = date(2026, 12, 21);
const TO: Date = date(2027, 1, 18);

#[test]
fn a_change_to_one_date_stays_in_the_series() {
    let before = mondays();
    let to = span("2027-01-05T14:00:00-05:00", "2027-01-05T15:00:00-05:00");
    let plan = read(&before)
        .change_to(
            &before,
            date(2027, 1, 4),
            Scope::One,
            &to,
            Some("Planning with Ada"),
        )
        .unwrap();
    assert_eq!(plan.create, None);
    let after = applied(&before, &plan);
    assert_eq!(after["repeat_changes"][0]["title"], "Planning with Ada");
    assert_eq!(
        starts(&after, FROM, TO),
        [
            "2026-12-21T09:00",
            "2026-12-28T09:00",
            "2027-01-05T14:00",
            "2027-01-11T09:00",
            "2027-01-18T09:00"
        ]
    );
    // Moving it again replaces its entry and keeps its title.
    let to = span("2027-01-06T14:00:00-05:00", "2027-01-06T15:00:00-05:00");
    let plan = read(&after)
        .change_to(&after, date(2027, 1, 4), Scope::One, &to, None)
        .unwrap();
    let again = applied(&after, &plan);
    assert_eq!(again["repeat_changes"].as_array().unwrap().len(), 1);
    assert_eq!(again["repeat_changes"][0]["title"], "Planning with Ada");
    assert_eq!(again["repeat_changes"][0]["date"], "2027-01-04");
}

#[test]
fn deleting_one_date_leaves_the_others() {
    let before = mondays();
    let after = applied(
        &before,
        &read(&before).delete(date(2026, 12, 28), Scope::One),
    );
    assert_eq!(after["repeat_except"], json!(["2026-12-28"]));
    assert_eq!(
        starts(&after, FROM, date(2027, 1, 10)),
        ["2026-12-21T09:00", "2027-01-04T09:00"]
    );
}

#[test]
fn deleting_the_last_date_left_trashes_the_file() {
    let mut one = mondays();
    one.insert("repeat".into(), json!("FREQ=WEEKLY;BYDAY=MO;COUNT=2"));
    one.insert("repeat_except".into(), json!(["2026-12-21"]));
    assert!(read(&one).delete(date(2026, 12, 28), Scope::One).trash);
    assert!(read(&mondays()).delete(FROM, Scope::Following).trash);
    assert!(read(&mondays()).delete(date(2027, 1, 4), Scope::All).trash);
}

#[test]
fn the_following_dates_move_to_a_series_of_their_own() {
    let mut before = mondays();
    before.insert("repeat".into(), json!("FREQ=WEEKLY;BYDAY=MO;COUNT=5"));
    before.insert("repeat_except".into(), json!(["2026-12-28", "2027-01-11"]));
    // The Monday of January 4 goes to Tuesday at 14:00, with the rest.
    let to = span("2027-01-05T14:00:00-05:00", "2027-01-05T15:30:00-05:00");
    let plan = read(&before)
        .change_to(&before, date(2027, 1, 4), Scope::Following, &to, None)
        .unwrap();
    let old = applied(&before, &plan);
    let new = plan.create.unwrap();
    assert_eq!(old["repeat"], "FREQ=WEEKLY;BYDAY=MO;COUNT=2");
    assert_eq!(old["repeat_except"], json!(["2026-12-28"]));
    assert_eq!(new["repeat"], "FREQ=WEEKLY;BYDAY=TU;COUNT=3");
    assert_eq!(new["repeat_except"], json!(["2027-01-12"]));
    assert_eq!(new["calendar"], before["calendar"]);
    assert_eq!(starts(&old, FROM, date(2027, 3, 1)), ["2026-12-21T09:00"]);
    assert_eq!(
        starts(&new, FROM, date(2027, 3, 1)),
        ["2027-01-05T14:00", "2027-01-19T14:00"]
    );
}

#[test]
fn deleting_the_following_dates_ends_the_series_the_day_before() {
    let before = mondays();
    let after = applied(
        &before,
        &read(&before).delete(date(2027, 1, 4), Scope::Following),
    );
    assert_eq!(
        after["repeat"],
        "FREQ=WEEKLY;BYDAY=MO;UNTIL=20270104T045959Z"
    );
    assert_eq!(after["start"], before["start"]);
    assert_eq!(
        starts(&after, FROM, date(2027, 3, 1)),
        ["2026-12-21T09:00", "2026-12-28T09:00"]
    );
}

#[test]
fn a_change_to_all_moves_every_date_as_much_as_this_one() {
    let mut before = mondays();
    before.insert("repeat_except".into(), json!(["2026-12-28"]));
    let to = span("2027-01-06T08:00:00-05:00", "2027-01-06T08:30:00-05:00");
    let plan = read(&before)
        .change_to(&before, date(2027, 1, 4), Scope::All, &to, None)
        .unwrap();
    let after = applied(&before, &plan);
    assert_eq!(after["start"], "2026-12-23T08:00:00-05:00");
    assert_eq!(after["end"], "2026-12-23T08:30:00-05:00");
    assert_eq!(after["repeat"], "FREQ=WEEKLY;BYDAY=WE");
    assert_eq!(after["repeat_except"], json!(["2026-12-30"]));
}

#[test]
fn a_new_time_keeps_a_rule_noura_has_no_words_for() {
    let mut before = mondays();
    let rule = "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1";
    before.insert("repeat".into(), json!(rule));
    before.insert("start".into(), json!("2026-12-31T09:00:00-05:00"));
    before.insert("end".into(), json!("2026-12-31T10:00:00-05:00"));
    let day = date(2026, 12, 31);
    let later = span("2026-12-31T11:00:00-05:00", "2026-12-31T12:00:00-05:00");
    let plan = read(&before)
        .change_to(&before, day, Scope::All, &later, None)
        .unwrap();
    assert_eq!(applied(&before, &plan)["repeat"], rule);
    let other_day = span("2026-12-30T11:00:00-05:00", "2026-12-30T12:00:00-05:00");
    assert_eq!(
        read(&before).change_to(&before, day, Scope::All, &other_day, None),
        Err(Fixed)
    );
    assert!(
        read(&before)
            .change_to(&before, day, Scope::One, &other_day, None)
            .is_ok()
    );
}

#[test]
fn a_new_rule_or_none_applies_from_a_date_on() {
    let before = mondays();
    let daily = Rule::parse("FREQ=DAILY").unwrap();
    let plan = read(&before)
        .repeat_by(&before, date(2027, 1, 4), Scope::Following, Some(&daily))
        .unwrap();
    let new = plan.create.as_ref().unwrap();
    assert_eq!(new["repeat"], "FREQ=DAILY");
    assert_eq!(new["start"], "2027-01-04T09:00:00-05:00");
    let once = read(&before)
        .repeat_by(&before, FROM, Scope::All, None)
        .unwrap();
    let after = applied(&before, &once);
    assert_eq!(after["start"], before["start"]);
    assert!(!after.contains_key("repeat"));
}

#[test]
fn a_long_event_that_began_before_the_days_shown_shows() {
    let retreat = map(json!({
        "start": "2026-12-01", "end": "2026-12-05", "repeat": "FREQ=MONTHLY;BYMONTHDAY=1",
    }));
    let shown = read(&retreat).occurrences(date(2027, 1, 4), date(2027, 1, 5));
    assert!(
        shown
            .iter()
            .any(|one| one.start == "2027-01-01" && one.end.as_deref() == Some("2027-01-05"))
    );
}

#[test]
fn an_entry_noura_cannot_read_stays() {
    let mut before = mondays();
    before.insert(
        "repeat_changes".into(),
        json!(["by hand", {"date": "2026-12-28"}]),
    );
    let plan = read(&before).delete(date(2027, 1, 4), Scope::Following);
    assert_eq!(
        applied(&before, &plan)["repeat_changes"],
        before["repeat_changes"]
    );
}

/// Five thousand series, ten years old, drawn for one month.
#[test]
fn thousands_of_old_series_show_a_month_quickly() {
    let rules = [
        "FREQ=DAILY",
        "FREQ=WEEKLY;BYDAY=MO,WE",
        "FREQ=MONTHLY;BYDAY=2TU",
        "FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=21",
    ];
    let all: Vec<Map<String, Value>> = (0..5_000)
        .map(|at| {
            let mut one = mondays();
            one.insert("start".into(), json!("2016-12-21T09:00:00-05:00"));
            one.insert("end".into(), json!("2016-12-21T10:00:00-05:00"));
            one.insert("repeat".into(), json!(rules[at % rules.len()]));
            one
        })
        .collect();
    let started = std::time::Instant::now();
    let shown: usize = all
        .iter()
        .map(|one| {
            read(one)
                .occurrences(date(2026, 12, 1), date(2027, 1, 5))
                .len()
        })
        .sum();
    let took = started.elapsed();
    println!("{shown} dates of 5,000 series in {took:?}");
    assert!(shown > 5_000);
    // Slack for a debug build on a busy machine.
    assert!(took.as_secs() < 5, "{took:?}");
}
