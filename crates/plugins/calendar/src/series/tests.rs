use jiff::civil::date;
use proptest::prelude::*;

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
        .map(|occurrence| occurrence.span.start.text()[..16].to_owned())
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
        .change_to(&before, date(2027, 1, 4), Scope::One, &to)
        .unwrap();
    assert_eq!(plan.create, None);
    let after = applied(&before, &plan);
    let plan = read(&after)
        .rename(
            &after,
            date(2027, 1, 4),
            Scope::One,
            Some("Planning with Ada"),
        )
        .unwrap();
    let after = applied(&after, &plan);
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
        .change_to(&after, date(2027, 1, 4), Scope::One, &to)
        .unwrap();
    let again = applied(&after, &plan);
    assert_eq!(again["repeat_changes"].as_array().unwrap().len(), 1);
    assert_eq!(again["repeat_changes"][0]["title"], "Planning with Ada");
    assert_eq!(again["repeat_changes"][0]["date"], "2027-01-04");
}

#[test]
fn a_date_that_says_what_the_rule_does_needs_no_entry() {
    let day = date(2027, 1, 4);
    let named = |properties: &Map<String, Value>, title| {
        let plan = read(properties).rename(properties, day, Scope::One, title);
        applied(properties, &plan.unwrap())
    };
    let before = mondays();
    let own = named(&before, Some("Planning with Ada"));
    assert_eq!(
        own["repeat_changes"],
        json!([{ "date": "2027-01-04", "start": "2027-01-04T09:00:00-05:00",
                 "end": "2027-01-04T10:00:00-05:00", "title": "Planning with Ada" }])
    );
    // Its series' name again.
    assert_eq!(named(&own, None), before);
    // One with a time of its own keeps it.
    let to = span("2027-01-05T14:00:00-05:00", "2027-01-05T15:00:00-05:00");
    let plan = read(&own).change_to(&own, day, Scope::One, &to).unwrap();
    let moved = named(&applied(&own, &plan), None);
    assert_eq!(moved["repeat_changes"][0].get("title"), None);
    // Back at its time, it's like the others.
    let to = span("2027-01-04T09:00:00-05:00", "2027-01-04T10:00:00-05:00");
    let plan = read(&moved)
        .change_to(&moved, day, Scope::One, &to)
        .unwrap();
    assert_eq!(applied(&moved, &plan), before);
    // What Noura doesn't know in it stays.
    let mut red = before;
    red.insert(
        "repeat_changes".into(),
        json!([{ "date": "2027-01-04", "start": "2027-01-04T09:00:00-05:00",
                 "end": "2027-01-04T10:00:00-05:00", "title": "Ada", "color": "red" }]),
    );
    assert_eq!(named(&red, None)["repeat_changes"][0]["color"], "red");
}

#[test]
fn a_title_for_more_dates_leaves_none_on_the_one_you_typed_it_in() {
    let day = date(2027, 1, 4);
    let mut before = mondays();
    before.insert(
        "repeat_changes".into(),
        json!([
            { "date": "2027-01-04", "start": "2027-01-04T09:00:00-05:00",
              "end": "2027-01-04T10:00:00-05:00", "title": "Review" },
            { "date": "2027-01-11", "start": "2027-01-11T09:00:00-05:00",
              "end": "2027-01-11T10:00:00-05:00", "title": "Party" },
        ]),
    );
    let plan = read(&before)
        .rename(&before, day, Scope::All, Some("Review"))
        .unwrap();
    assert_eq!(plan.create, None);
    let all = applied(&before, &plan);
    let changes = &all["repeat_changes"];
    assert_eq!(changes.as_array().unwrap().len(), 1);
    assert_eq!(changes[0]["title"], "Party", "a name of its own stays");
    let plan = read(&before)
        .rename(&before, day, Scope::Following, Some("Review"))
        .unwrap();
    let old = applied(&before, &plan);
    assert_eq!(old.get("repeat_changes"), None);
    assert!(old["repeat"].as_str().unwrap().contains("UNTIL"));
    let new = plan.create.unwrap();
    assert_eq!(new["start"], "2027-01-04T09:00:00-05:00");
    assert_eq!(new["repeat"], before["repeat"]);
    assert_eq!(new["repeat_changes"], *changes);
}

#[test]
fn a_new_rule_starts_on_a_day_it_gives() {
    let before = mondays();
    let all = |rule: &str| {
        let rule = Rule::parse(rule).unwrap();
        let plan = read(&before).repeat_by(&before, date(2027, 1, 4), Scope::All, Some(&rule));
        plan.map(|plan| applied(&before, &plan))
    };
    let tuesdays = all("FREQ=WEEKLY;BYDAY=TU").unwrap();
    assert_eq!(tuesdays["start"], "2026-12-22T09:00:00-05:00");
    assert_eq!(tuesdays["end"], "2026-12-22T10:00:00-05:00");
    let both = all("FREQ=WEEKLY;BYDAY=MO,TU").unwrap();
    assert_eq!(both["start"], before["start"]);
    // One that ends before it starts would leave an event with no date.
    assert_eq!(all("FREQ=WEEKLY;BYDAY=MO;UNTIL=20261201"), None);
}

/// With the dates before it deleted, a date is the first that shows, so
/// "this and the following" is all of them and no empty file stays behind.
#[test]
fn a_date_with_none_before_it_leads_its_series() {
    let mut before = mondays();
    before.insert("repeat_except".into(), json!(["2026-12-21", "2026-12-28"]));
    let day = date(2027, 1, 4);
    assert!(read(&before).leads(day));
    assert!(!read(&before).leads(date(2027, 1, 11)));
    assert!(read(&before).delete(day, Scope::Following).trash);
    let to = span("2027-01-04T14:00:00-05:00", "2027-01-04T15:00:00-05:00");
    let plan = read(&before)
        .change_to(&before, day, Scope::Following, &to)
        .unwrap();
    assert_eq!(plan.create, None);
}

/// A rule changed from the third of five dates on, with its end left alone,
/// has three to go.
#[test]
fn a_new_rule_keeps_counting_unless_you_change_its_end() {
    let mut before = mondays();
    before.insert("repeat".into(), json!("FREQ=WEEKLY;BYDAY=MO;COUNT=5"));
    let from_third = |rule: &str| {
        let rule = Rule::parse(rule).unwrap();
        let plan =
            read(&before).repeat_by(&before, date(2027, 1, 4), Scope::Following, Some(&rule));
        plan.unwrap().create.unwrap()["repeat"].clone()
    };
    assert_eq!(from_third("FREQ=DAILY;COUNT=5"), "FREQ=DAILY;COUNT=3");
    assert_eq!(from_third("FREQ=DAILY;COUNT=8"), "FREQ=DAILY;COUNT=8");
    assert_eq!(from_third("FREQ=DAILY"), "FREQ=DAILY");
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
        .change_to(&before, date(2027, 1, 4), Scope::Following, &to)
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
        .change_to(&before, date(2027, 1, 4), Scope::All, &to)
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
        .change_to(&before, day, Scope::All, &later)
        .unwrap();
    assert_eq!(applied(&before, &plan)["repeat"], rule);
    let other_day = span("2026-12-30T11:00:00-05:00", "2026-12-30T12:00:00-05:00");
    assert_eq!(
        read(&before).change_to(&before, day, Scope::All, &other_day),
        Err(Fixed)
    );
    assert!(
        read(&before)
            .change_to(&before, day, Scope::One, &other_day)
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
    assert!(shown.iter().any(
        |one| one.span == Span::parse("2027-01-01", Some("2027-01-05"), None, &zone()).unwrap()
    ));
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

#[test]
fn a_changed_date_that_lasts_longer_shows_on_each_of_its_days() {
    let mut before = mondays();
    before.insert(
        "repeat_changes".into(),
        json!([{"date": "2027-01-04", "start": "2027-01-04T09:00:00-05:00",
                "end": "2027-01-08T17:00:00-05:00"}]),
    );
    let shown = read(&before).occurrences(date(2027, 1, 8), date(2027, 1, 9));
    assert!(shown.iter().any(|one| one.date == date(2027, 1, 4)));
}

#[test]
fn changed_dates_move_along_with_all_of_them() {
    let mut before = mondays();
    before.insert(
        "repeat_changes".into(),
        json!([{"date": "2027-01-11", "start": "2027-01-12T14:00:00-05:00",
                "end": "2027-01-12T16:00:00-05:00", "title": "Longer", "color": "red"}]),
    );
    // A day later, an hour earlier and half an hour longer.
    let to = span("2027-01-05T08:00:00-05:00", "2027-01-05T09:30:00-05:00");
    let plan = read(&before)
        .change_to(&before, date(2027, 1, 4), Scope::All, &to)
        .unwrap();
    let after = applied(&before, &plan);
    assert_eq!(after["start"], "2026-12-22T08:00:00-05:00");
    assert_eq!(after["end"], "2026-12-22T09:30:00-05:00");
    assert_eq!(
        after["repeat_changes"],
        json!([{"date": "2027-01-12", "start": "2027-01-13T13:00:00-05:00",
                "end": "2027-01-13T15:30:00-05:00", "title": "Longer", "color": "red"}])
    );
    // Moving the changed date for all moves the others as far, not to it.
    let to = span("2027-01-12T15:00:00-05:00", "2027-01-12T17:00:00-05:00");
    let plan = read(&before)
        .change_to(&before, date(2027, 1, 11), Scope::All, &to)
        .unwrap();
    let after = applied(&before, &plan);
    assert_eq!(after["start"], "2026-12-21T10:00:00-05:00");
    assert_eq!(after["end"], "2026-12-21T11:00:00-05:00");
    assert_eq!(
        after["repeat_changes"][0]["start"],
        "2027-01-12T15:00:00-05:00"
    );
}

#[test]
fn all_day_for_all_of_them_reaches_the_changed_dates() {
    let mut before = mondays();
    before.insert(
        "repeat_changes".into(),
        json!([{"date": "2027-01-11", "start": "2027-01-12T14:00:00-05:00",
                "end": "2027-01-12T16:00:00-05:00"}]),
    );
    let to = Span::parse("2027-01-04", None, None, &zone()).unwrap();
    let plan = read(&before)
        .change_to(&before, date(2027, 1, 4), Scope::All, &to)
        .unwrap();
    let after = applied(&before, &plan);
    assert_eq!(after["start"], "2026-12-21");
    assert!(!after.contains_key("end") && !after.contains_key("time_zone"));
    assert_eq!(
        after["repeat_changes"],
        json!([{"date": "2027-01-11", "start": "2027-01-12"}])
    );
}

#[test]
fn a_change_made_in_another_time_zone_keeps_the_series_own() {
    let before = mondays();
    // 16:00 in Paris on January 4 is 10:00 in Toronto.
    let to = Span::parse(
        "2027-01-04T16:00:00+01:00",
        Some("2027-01-04T17:00:00+01:00"),
        Some("Europe/Paris"),
        &zone(),
    )
    .unwrap();
    let plan = read(&before)
        .change_to(&before, date(2027, 1, 4), Scope::All, &to)
        .unwrap();
    let after = applied(&before, &plan);
    assert_eq!(after["start"], "2026-12-21T10:00:00-05:00");
    assert_eq!(after["time_zone"], "America/Toronto");
}

#[test]
fn an_end_before_the_time_of_day_adds_no_date() {
    let mut before = mondays();
    // It ends an hour before the event of January 11 would start.
    before.insert(
        "repeat".into(),
        json!("FREQ=WEEKLY;BYDAY=MO;UNTIL=20270111T130000Z"),
    );
    let to = span("2026-12-21T09:15:00-05:00", "2026-12-21T10:15:00-05:00");
    let plan = read(&before)
        .change_to(&before, FROM, Scope::All, &to)
        .unwrap();
    let shown = starts(&applied(&before, &plan), FROM, date(2027, 3, 1));
    assert_eq!(shown.last().unwrap(), "2027-01-04T09:15");
}

#[test]
fn a_new_rule_starts_where_a_moved_date_shows() {
    let mut before = mondays();
    before.insert(
        "repeat_changes".into(),
        json!([{"date": "2027-01-04", "start": "2027-01-05T14:00:00-05:00",
                "end": "2027-01-05T15:00:00-05:00"}]),
    );
    let tuesdays = Rule::parse("FREQ=WEEKLY;BYDAY=TU").unwrap();
    let plan = read(&before)
        .repeat_by(&before, date(2027, 1, 4), Scope::Following, Some(&tuesdays))
        .unwrap();
    let new = plan.create.as_ref().unwrap();
    assert_eq!(new["start"], "2027-01-05T14:00:00-05:00");
    assert!(!new.contains_key("repeat_changes"));
}

#[test]
fn dates_a_new_rule_does_not_give_come_back_with_the_old_one() {
    let mut before = mondays();
    before.insert("repeat_except".into(), json!(["2026-12-28"]));
    before.insert(
        "repeat_changes".into(),
        json!([{"date": "2027-01-04", "start": "2027-01-05T14:00:00-05:00",
                "title": "Planning with Ada"}]),
    );
    let by = |properties: &Map<String, Value>, rule: &str| {
        let rule = Rule::parse(rule).unwrap();
        let plan = read(properties)
            .repeat_by(properties, FROM, Scope::All, Some(&rule))
            .unwrap();
        applied(properties, &plan)
    };
    let monthly = by(&before, "FREQ=MONTHLY;BYMONTHDAY=21");
    assert_eq!(
        starts(&monthly, FROM, date(2027, 1, 30)),
        ["2026-12-21T09:00", "2027-01-21T09:00"]
    );
    assert_eq!(by(&monthly, "FREQ=WEEKLY;BYDAY=MO"), before);
}

#[test]
fn what_noura_cannot_read_stays_through_every_change() {
    let mut before = mondays();
    before.insert("repeat_except".into(), json!(["Christmas", "2026-12-28"]));
    before.insert("repeat_changes".into(), json!({"by": "hand"}));
    let series = read(&before);
    let to = span("2027-01-06T08:00:00-05:00", "2027-01-06T08:30:00-05:00");
    let day = date(2027, 1, 4);
    for scope in [Scope::One, Scope::Following, Scope::All] {
        let plan = series.change_to(&before, day, scope, &to).unwrap();
        let after = applied(&before, &plan);
        for file in [Some(&after), plan.create.as_ref()].into_iter().flatten() {
            assert_eq!(file["repeat_except"][0], "Christmas", "{scope:?}");
            assert!(
                file["repeat_changes"]
                    .to_string()
                    .contains(r#"{"by":"hand"}"#),
                "{scope:?}"
            );
        }
    }
    let plan = series.delete(day, Scope::One);
    assert!(plan.set["repeat_except"].to_string().contains("Christmas"));
}

proptest! {
    /// Moving all dates of a daily or weekly rule moves each by as much,
    /// and so do the ones that follow a date.
    #[test]
    fn every_date_moves_as_far(
        weekly in any::<bool>(),
        interval in 1u16..5,
        mask in 1u8..127,
        sunday in any::<bool>(),
        end in 0u8..3,
        moved in -9i64..10,
        at in 0usize..6,
    ) {
        let start = date(2027, 1, 6);
        let days: Vec<&str> = plain::WEEKDAYS.iter().enumerate()
            .filter(|(n, (day, _))| mask & (1 << n) != 0 || *day == start.weekday())
            .map(|(_, (_, code))| *code).collect();
        let mut rule = if weekly {
            format!("FREQ=WEEKLY;INTERVAL={interval};BYDAY={}", days.join(","))
        } else {
            format!("FREQ=DAILY;INTERVAL={interval}")
        };
        if weekly && sunday { rule.push_str(";WKST=SU"); }
        match end {
            1 => rule.push_str(";COUNT=9"),
            2 => rule.push_str(";UNTIL=20270301T045959Z"),
            _ => {}
        }
        let mut before = mondays();
        before.insert("start".into(), json!("2027-01-06T09:00:00-05:00"));
        before.insert("end".into(), json!("2027-01-06T10:00:00-05:00"));
        before.insert("repeat".into(), json!(rule));
        // March 14 brings daylight saving, which the clock time ignores.
        let shown = |properties: &Map<String, Value>| -> Vec<Date> {
            let mut days: Vec<Date> = read(properties)
                .rule
                .between(&read(properties).span.start, Date::MIN, date(2030, 1, 1));
            days.truncate(20);
            days
        };
        let old = shown(&before);
        let day = old[at.min(old.len() - 1)];
        let to = read(&before).span.on(day.checked_add(moved.days()).unwrap()).unwrap();
        let later = |day: &Date| day.checked_add(moved.days()).unwrap();
        let all = read(&before).change_to(&before, day, Scope::All, &to).unwrap();
        let after = shown(&applied(&before, &all));
        let count = old.len().min(after.len());
        prop_assert!(count == 20 || old.len() == after.len());
        prop_assert_eq!(&after[..count], &old.iter().map(later).collect::<Vec<_>>()[..count]);

        let plan = read(&before).change_to(&before, day, Scope::Following, &to).unwrap();
        if let Some(create) = &plan.create {
            let kept = shown(&applied(&before, &plan));
            let rest: Vec<Date> = shown(create);
            let split = old.iter().position(|date| *date == day).unwrap();
            prop_assert_eq!(&kept[..], &old[..split]);
            let count = (old.len() - split).min(rest.len());
            prop_assert_eq!(&rest[..count], &old[split..split + count].iter().map(later).collect::<Vec<_>>()[..]);
        }
    }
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
