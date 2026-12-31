use std::collections::BTreeMap;

use ics_import::{
    EventTime, ExportEvent, ImportError, ImportOptions, ImportedEvent, MAX_EVENTS, MAX_ICS_BYTES,
    SkippedReason, export_event_ics, import_ics, import_ics_bytes,
};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use workspace_format::{ObjectTypeRegistry, WorkspaceObject};

const EVENT_SCHEMA: &str = r#"{"properties":[
  {"name":"calendar","kind":{"id":"calendar"}},
  {"name":"start","kind":"date"},
  {"name":"end","kind":"date","nullable":true}
]}"#;

fn event_registry() -> ObjectTypeRegistry {
    let mut registry = ObjectTypeRegistry::new();
    registry
        .register("event", serde_json::from_str(EVENT_SCHEMA).unwrap())
        .unwrap();
    registry
}

fn utc_options() -> ImportOptions {
    ImportOptions::with_time_zone(TimeZone::UTC)
}

fn assert_valid_noura_event(registry: &ObjectTypeRegistry, event: &ImportedEvent) {
    let mut properties = BTreeMap::new();
    properties.insert(
        "calendar".into(),
        Value::String("calendar_01j00000000000000000000001".into()),
    );
    properties.insert("start".into(), Value::String(event.start_string()));
    properties.insert(
        "end".into(),
        event.end_string().map_or(Value::Null, Value::String),
    );
    if let Some(tz) = &event.time_zone {
        properties.insert("time_zone".into(), Value::String(tz.clone()));
    }
    if let Some(repeat) = &event.repeat {
        properties.insert("repeat".into(), Value::String(repeat.clone()));
    }
    if !event.repeat_except.is_empty() {
        properties.insert(
            "repeat_except".into(),
            json!(
                event
                    .repeat_except
                    .iter()
                    .map(Date::to_string)
                    .collect::<Vec<_>>()
            ),
        );
    }
    if !event.repeat_changes.is_empty() {
        let changes: Vec<Value> = event
            .repeat_changes
            .iter()
            .map(|change| {
                let mut map = serde_json::Map::new();
                map.insert("date".into(), Value::String(change.date.to_string()));
                map.insert(
                    "start".into(),
                    Value::String(change.start.to_noura_string()),
                );
                if let Some(end) = change.end {
                    map.insert("end".into(), Value::String(end.to_noura_string()));
                }
                if let Some(title) = &change.title {
                    map.insert("title".into(), Value::String(title.clone()));
                }
                Value::Object(map)
            })
            .collect();
        properties.insert("repeat_changes".into(), Value::Array(changes));
    }
    if let Some(reminder) = &event.reminder {
        properties.insert("reminder".into(), Value::String(reminder.clone()));
    }
    if let Some(uid) = &event.uid {
        properties.insert("uid".into(), Value::String(uid.clone()));
    }
    let mut object = WorkspaceObject {
        id: "event_01j00000000000000000000002".into(),
        object_type: "event".into(),
        title: if event.title.is_empty() {
            "Untitled event".into()
        } else {
            event.title.clone()
        },
        body: event.notes.clone(),
        relative_path: "Events/Imported.md".into(),
        revision: String::new(),
        created: None,
        updated: None,
        properties,
    };
    registry
        .normalize(&mut object)
        .unwrap_or_else(|error| panic!("invalid event {:?}: {error:?}", event));
    let bytes = registry.serialize(&object).unwrap();
    assert!(!bytes.is_empty());
}

#[test]
fn google_calendar_export_handles_utc_dst_all_day_notes_and_recurrence() {
    let ics = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
PRODID:-//Google Inc//Google Calendar 70.9054//EN\r\n\
X-WR-CALNAME:Work\r\n\
X-WR-TIMEZONE:America/New_York\r\n\
BEGIN:VEVENT\r\n\
UID:utc-1@google.com\r\n\
SUMMARY:Sync call\r\n\
DTSTART:20261121T150000Z\r\n\
DTEND:20261121T153000Z\r\n\
DESCRIPTION:Line one\\nLine two\\, with comma and a folded\r\n\
\x20 continuation.\r\n\
LOCATION:Meet\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:ny-winter@google.com\r\n\
SUMMARY:Winter review\r\n\
DTSTART;TZID=America/New_York:20260115T090000\r\n\
DTEND;TZID=America/New_York:20260115T100000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:ny-summer@google.com\r\n\
SUMMARY:Summer review\r\n\
DTSTART;TZID=America/New_York:20260715T090000\r\n\
DTEND;TZID=America/New_York:20260715T100000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:retreat@google.com\r\n\
SUMMARY:Team retreat\r\n\
DTSTART;VALUE=DATE:20261121\r\n\
DTEND;VALUE=DATE:20261123\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:weekly@google.com\r\n\
SUMMARY:Weekly standup\r\n\
DTSTART;TZID=America/New_York:20261123T100000\r\n\
DTEND;TZID=America/New_York:20261123T101500\r\n\
RRULE:FREQ=WEEKLY;BYDAY=MO\r\n\
EXDATE;TZID=America/New_York:20261207T100000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:weekly@google.com\r\n\
RECURRENCE-ID;TZID=America/New_York:20261130T100000\r\n\
SUMMARY:Long standup\r\n\
DTSTART;TZID=America/New_York:20261130T110000\r\n\
DTEND;TZID=America/New_York:20261130T114500\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:weekly@google.com\r\n\
RECURRENCE-ID;TZID=America/New_York:20261214T100000\r\n\
STATUS:CANCELLED\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:hourly@google.com\r\n\
SUMMARY:Too frequent\r\n\
DTSTART:20261123T100000Z\r\n\
RRULE:FREQ=HOURLY;INTERVAL=2\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

    let result = import_ics(ics, &utc_options()).unwrap();
    let registry = event_registry();

    assert_eq!(result.calendar_name.as_deref(), Some("Work"));
    assert_eq!(result.events.len(), 5);
    assert_eq!(result.skipped.len(), 1);
    assert_eq!(result.skipped[0].uid.as_deref(), Some("hourly@google.com"));
    assert_eq!(result.skipped[0].reason, SkippedReason::Recurring);

    for event in &result.events {
        assert_valid_noura_event(&registry, event);
    }

    assert_eq!(result.events[0].start_string(), "2026-11-21T15:00:00Z");
    assert_eq!(
        result.events[0].end_string().as_deref(),
        Some("2026-11-21T15:30:00Z")
    );
    assert_eq!(result.events[0].reminder.as_deref(), Some("none"));
    assert_eq!(
        result.events[0].notes,
        "Line one\nLine two, with comma and a folded continuation."
    );
    assert_eq!(result.events[0].location.as_deref(), Some("Meet"));

    assert_eq!(result.events[1].start_string(), "2026-01-15T09:00:00-05:00");
    assert_eq!(result.events[2].start_string(), "2026-07-15T09:00:00-04:00");

    assert_eq!(
        result.events[3].start,
        EventTime::AllDay(Date::constant(2026, 11, 21))
    );
    assert_eq!(
        result.events[3].end,
        Some(EventTime::AllDay(Date::constant(2026, 11, 23)))
    );
    assert!(result.events[3].start.is_all_day());
    assert_eq!(result.events[3].reminder, None);

    let weekly = &result.events[4];
    assert_eq!(weekly.time_zone.as_deref(), Some("America/New_York"));
    assert_eq!(weekly.repeat.as_deref(), Some("FREQ=WEEKLY;BYDAY=MO"));
    assert_eq!(
        weekly.repeat_except,
        vec![Date::constant(2026, 12, 7), Date::constant(2026, 12, 14)]
    );
    assert_eq!(weekly.repeat_changes.len(), 1);
    assert_eq!(weekly.repeat_changes[0].date, Date::constant(2026, 11, 30));
    assert_eq!(
        weekly.repeat_changes[0].start.to_noura_string(),
        "2026-11-30T11:00:00-05:00"
    );
    assert_eq!(
        weekly.repeat_changes[0].title.as_deref(),
        Some("Long standup")
    );
}

#[test]
fn apple_calendar_export_handles_vtimezone_duration_and_valarm() {
    let ics = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
PRODID:-//Apple Inc.//macOS 15.0//EN\r\n\
BEGIN:VTIMEZONE\r\n\
TZID:America/Los_Angeles\r\n\
X-LIC-LOCATION:America/Los_Angeles\r\n\
BEGIN:STANDARD\r\n\
TZOFFSETFROM:-0700\r\n\
TZOFFSETTO:-0800\r\n\
DTSTART:19701101T020000\r\n\
END:STANDARD\r\n\
END:VTIMEZONE\r\n\
BEGIN:VEVENT\r\n\
UID:apple-1\r\n\
SUMMARY:Dentist\r\n\
DTSTART;TZID=America/Los_Angeles:20261121T090000\r\n\
DURATION:PT45M\r\n\
LOCATION:Downtown Clinic\r\n\
BEGIN:VALARM\r\n\
ACTION:EMAIL\r\n\
TRIGGER:-PT60M\r\n\
END:VALARM\r\n\
BEGIN:VALARM\r\n\
ACTION:DISPLAY\r\n\
TRIGGER:-PT15M\r\n\
DESCRIPTION:Reminder\r\n\
END:VALARM\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

    let result = import_ics(ics, &utc_options()).unwrap();
    let registry = event_registry();

    assert_eq!(result.events.len(), 1);
    assert!(result.skipped.is_empty());
    let event = &result.events[0];
    assert_valid_noura_event(&registry, event);
    assert_eq!(event.title, "Dentist");
    assert_eq!(event.start_string(), "2026-11-21T09:00:00-08:00");
    assert_eq!(
        event.end_string().as_deref(),
        Some("2026-11-21T09:45:00-08:00")
    );
    assert_eq!(event.reminder.as_deref(), Some("-PT15M"));
    assert_eq!(event.location.as_deref(), Some("Downtown Clinic"));
    assert_eq!(event.notes, "");
}

#[test]
fn outlook_export_handles_bom_windows_time_zones_and_cancelled_events() {
    let ics = "\u{feff}\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
PRODID:Microsoft Exchange Server 2010\r\n\
BEGIN:VEVENT\r\n\
UID:outlook-1\r\n\
SUMMARY:Planning\r\n\
DTSTART;TZID=Eastern Standard Time:20261121T100000\r\n\
DTEND;TZID=Pacific Standard Time:20261121T080000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:outlook-cancelled\r\n\
SUMMARY:Cancelled sync\r\n\
STATUS:CANCELLED\r\n\
DTSTART:20261122T100000Z\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

    let result = import_ics_bytes(ics.as_bytes(), &utc_options()).unwrap();
    let registry = event_registry();

    assert_eq!(result.events.len(), 1);
    assert_valid_noura_event(&registry, &result.events[0]);
    assert_eq!(result.events[0].start_string(), "2026-11-21T10:00:00-05:00");
    assert_eq!(
        result.events[0].end_string().as_deref(),
        Some("2026-11-21T08:00:00-08:00")
    );
    assert_eq!(result.skipped.len(), 1);
    assert_eq!(result.skipped[0].reason, SkippedReason::Cancelled);
}

#[test]
fn handles_floating_custom_vtimezone_dst_and_edge_cases() {
    let ics = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
PRODID:-//Test//Test//EN\r\n\
BEGIN:VTIMEZONE\r\n\
TZID:Custom/India\r\n\
BEGIN:STANDARD\r\n\
TZOFFSETFROM:+0530\r\n\
TZOFFSETTO:+0530\r\n\
DTSTART:19700101T000000\r\n\
END:STANDARD\r\n\
END:VTIMEZONE\r\n\
BEGIN:VTIMEZONE\r\n\
TZID:Custom/DstZone\r\n\
BEGIN:STANDARD\r\n\
TZOFFSETFROM:-0400\r\n\
TZOFFSETTO:-0500\r\n\
DTSTART:19701101T020000\r\n\
END:STANDARD\r\n\
BEGIN:DAYLIGHT\r\n\
TZOFFSETFROM:-0500\r\n\
TZOFFSETTO:-0400\r\n\
DTSTART:19700308T020000\r\n\
END:DAYLIGHT\r\n\
END:VTIMEZONE\r\n\
BEGIN:VEVENT\r\n\
UID:floating\r\n\
DTSTART:20261121T090000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:custom-tz\r\n\
SUMMARY:Tea\r\n\
DTSTART;TZID=Custom/India:20261121T160000\r\n\
DTEND;TZID=Custom/India:20261121T163000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:custom-dst-tz\r\n\
SUMMARY:Summer call\r\n\
DTSTART;TZID=Custom/DstZone:20260715T090000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:flight\r\n\
SUMMARY:NYC to London\r\n\
DTSTART;TZID=America/New_York:20261121T190000\r\n\
DTEND;TZID=Europe/London:20261122T070000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:one-day\r\n\
SUMMARY:Holiday\r\n\
DTSTART;VALUE=DATE:20261125\r\n\
DTEND;VALUE=DATE:20261125\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:bad-duration\r\n\
SUMMARY:Malformed duration\r\n\
DTSTART:20261121T090000Z\r\n\
DURATION:NOT_A_DURATION\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:unknown-tz\r\n\
SUMMARY:Bad zone\r\n\
DTSTART;TZID=Mars/Olympus_Mons:20261121T090000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:backwards\r\n\
SUMMARY:Backwards\r\n\
DTSTART;VALUE=DATE:20261125\r\n\
DTEND;VALUE=DATE:20261124\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:no-start\r\n\
SUMMARY:No start\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

    let options = ImportOptions::with_time_zone(TimeZone::get("America/Chicago").unwrap());
    let result = import_ics(ics, &options).unwrap();
    let registry = event_registry();

    assert_eq!(result.events.len(), 4);
    for event in &result.events {
        assert_valid_noura_event(&registry, event);
    }

    assert_eq!(result.events[0].title, "");
    assert_eq!(result.events[0].start_string(), "2026-11-21T09:00:00-06:00");
    assert_eq!(result.events[0].end, None);

    assert_eq!(result.events[1].start_string(), "2026-11-21T16:00:00+05:30");
    assert_eq!(
        result.events[1].end_string().as_deref(),
        Some("2026-11-21T16:30:00+05:30")
    );

    assert_eq!(result.events[2].start_string(), "2026-11-21T19:00:00-05:00");
    assert_eq!(
        result.events[2].end_string().as_deref(),
        Some("2026-11-22T07:00:00Z")
    );

    assert_eq!(result.events[3].start_string(), "2026-11-25");
    assert_eq!(result.events[3].end, None);

    assert_eq!(result.skipped.len(), 5);
    assert_eq!(
        result.skipped[0].reason,
        SkippedReason::UnsupportedTimeZone("Custom/DstZone".into())
    );
    assert_eq!(result.skipped[1].reason, SkippedReason::InvalidEnd);
    assert_eq!(
        result.skipped[2].reason,
        SkippedReason::UnknownTimeZone("Mars/Olympus_Mons".into())
    );
    assert_eq!(result.skipped[3].reason, SkippedReason::InvalidEnd);
    assert_eq!(result.skipped[4].reason, SkippedReason::MissingStart);
}

#[test]
fn parses_multiple_vcalendar_blocks_independently() {
    let ics = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
X-WR-CALNAME:East\r\n\
X-WR-TIMEZONE:America/New_York\r\n\
BEGIN:VEVENT\r\n\
UID:east-1\r\n\
SUMMARY:Morning east\r\n\
DTSTART:20261121T090000\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
X-WR-CALNAME:Tokyo\r\n\
X-WR-TIMEZONE:Asia/Tokyo\r\n\
BEGIN:VEVENT\r\n\
UID:tokyo-1\r\n\
SUMMARY:Morning tokyo\r\n\
DTSTART:20261121T090000\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

    let result = import_ics(ics, &utc_options()).unwrap();
    assert_eq!(result.calendar_name.as_deref(), Some("East"));
    assert_eq!(result.events.len(), 2);
    assert_eq!(result.events[0].start_string(), "2026-11-21T09:00:00-05:00");
    assert_eq!(result.events[1].start_string(), "2026-11-21T09:00:00+09:00");
}

#[test]
fn duration_p1d_keeps_local_clock_time_across_dst_transitions() {
    let ics = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VEVENT\r\n\
UID:spring-forward\r\n\
SUMMARY:Spring\r\n\
DTSTART;TZID=America/New_York:20260307T100000\r\n\
DURATION:P1D\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:fall-back\r\n\
SUMMARY:Fall\r\n\
DTSTART;TZID=America/New_York:20261031T100000\r\n\
DURATION:P1D\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

    let result = import_ics(ics, &utc_options()).unwrap();
    assert_eq!(result.events.len(), 2);
    assert_eq!(
        result.events[0].end_string().as_deref(),
        Some("2026-03-08T10:00:00-04:00")
    );
    assert_eq!(
        result.events[1].end_string().as_deref(),
        Some("2026-11-01T10:00:00-05:00")
    );
}

#[test]
fn export_event_ics_roundtrips_repeating_event_with_valarm_and_folding() {
    let ny = TimeZone::get("America/New_York").unwrap();
    let start_z = ny
        .to_zoned(jiff::civil::date(2026, 11, 23).at(10, 0, 0, 0))
        .unwrap();
    let end_z = ny
        .to_zoned(jiff::civil::date(2026, 11, 23).at(10, 45, 0, 0))
        .unwrap();
    let override_start_z = ny
        .to_zoned(jiff::civil::date(2026, 11, 30).at(11, 0, 0, 0))
        .unwrap();
    let override_end_z = ny
        .to_zoned(jiff::civil::date(2026, 11, 30).at(12, 0, 0, 0))
        .unwrap();
    let long_notes = format!("Line one; with, commas\\and slash\n{}", "é".repeat(80));
    let changes = vec![ics_import::EventChange {
        date: Date::constant(2026, 11, 30),
        start: EventTime::Timed {
            timestamp: override_start_z.timestamp(),
            offset: override_start_z.offset(),
        },
        end: Some(EventTime::Timed {
            timestamp: override_end_z.timestamp(),
            offset: override_end_z.offset(),
        }),
        title: Some("Extended standup".into()),
    }];
    let except = vec![Date::constant(2026, 12, 7)];

    let exported = export_event_ics(&ExportEvent {
        uid: "roundtrip-1@noura.app\r\nINJECTED:bad",
        title: "Team sync; weekly, review",
        start: EventTime::Timed {
            timestamp: start_z.timestamp(),
            offset: start_z.offset(),
        },
        end: Some(EventTime::Timed {
            timestamp: end_z.timestamp(),
            offset: end_z.offset(),
        }),
        time_zone: Some("America/New_York"),
        notes: &long_notes,
        location: Some("Room A"),
        repeat: Some("FREQ=WEEKLY;BYDAY=MO"),
        repeat_except: &except,
        repeat_changes: &changes,
        reminder: Some("-PT15M"),
        dtstamp: Timestamp::from_second(1_795_000_000).unwrap(),
        sequence: Some(2),
    });

    assert!(exported.contains("\r\n"));
    assert!(!exported.contains("\nINJECTED:"));
    for line in exported.split("\r\n") {
        assert!(line.len() <= 75, "line exceeds 75 octets: {line:?}");
    }

    let reimported = import_ics(&exported, &utc_options()).unwrap();
    assert_eq!(reimported.events.len(), 1);
    let event = &reimported.events[0];
    assert_eq!(event.title, "Team sync; weekly, review");
    assert_eq!(event.start_string(), "2026-11-23T10:00:00-05:00");
    assert_eq!(
        event.end_string().as_deref(),
        Some("2026-11-23T10:45:00-05:00")
    );
    assert_eq!(event.time_zone.as_deref(), Some("America/New_York"));
    assert_eq!(event.repeat.as_deref(), Some("FREQ=WEEKLY;BYDAY=MO"));
    assert_eq!(event.repeat_except, except);
    assert_eq!(event.repeat_changes.len(), 1);
    assert_eq!(
        event.repeat_changes[0].title.as_deref(),
        Some("Extended standup")
    );
    assert_eq!(event.reminder.as_deref(), Some("-PT15M"));
    assert_eq!(event.notes, long_notes);
    assert_eq!(event.location.as_deref(), Some("Room A"));
}

#[test]
fn vtodo_roundtrips_status_priority_due_repeat_and_valarm() {
    let ics = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VTODO\r\n\
UID:todo-1@noura.app\r\n\
SUMMARY:Ship calendar sync\r\n\
DESCRIPTION:Verify Nextcloud and Fastmail.\r\n\
STATUS:IN-PROCESS\r\n\
PRIORITY:2\r\n\
DUE;TZID=America/New_York:20261201T093000\r\n\
RRULE:FREQ=WEEKLY;BYDAY=TU\r\n\
EXDATE;TZID=America/New_York:20261208T093000\r\n\
BEGIN:VALARM\r\n\
ACTION:DISPLAY\r\n\
TRIGGER:-PT30M\r\n\
END:VALARM\r\n\
END:VTODO\r\n\
END:VCALENDAR\r\n";

    let tasks = ics_import::import_vtodos_ics(ics, &utc_options()).unwrap();
    assert_eq!(tasks.len(), 1);
    let task = &tasks[0];
    assert_eq!(task.title, "Ship calendar sync");
    assert_eq!(task.notes, "Verify Nextcloud and Fastmail.");
    assert_eq!(task.status, ics_import::TaskStatus::InProgress);
    assert_eq!(task.status.as_noura_str(), "in-progress");
    assert_eq!(task.priority, ics_import::TaskPriority::High);
    assert_eq!(task.priority.as_noura_str(), "high");
    assert_eq!(
        task.due.unwrap().to_noura_string(),
        "2026-12-01T09:30:00-05:00"
    );
    assert_eq!(task.time_zone.as_deref(), Some("America/New_York"));
    assert_eq!(task.repeat.as_deref(), Some("FREQ=WEEKLY;BYDAY=TU"));
    assert_eq!(task.repeat_except, vec![Date::constant(2026, 12, 8)]);
    assert_eq!(task.reminder.as_deref(), Some("-PT30M"));

    // Export as completed and verify COMPLETED timestamp + status roundtrip.
    let exported = ics_import::export_task_ics(&ics_import::ExportTask {
        uid: "todo-1@noura.app",
        title: &task.title,
        notes: &task.notes,
        status: ics_import::TaskStatus::Done,
        priority: "low",
        due: task.due,
        time_zone: task.time_zone.as_deref(),
        repeat: task.repeat.as_deref(),
        repeat_except: &task.repeat_except,
        reminder: task.reminder.as_deref(),
        completed_at: Some(Timestamp::from_second(1_795_000_000).unwrap()),
        dtstamp: Timestamp::from_second(1_795_000_000).unwrap(),
    });
    assert!(exported.contains("STATUS:COMPLETED\r\n"));
    assert!(exported.contains("COMPLETED:"));
    assert!(exported.contains("PRIORITY:9\r\n"));

    let reimported = ics_import::import_vtodos_ics(&exported, &utc_options()).unwrap();
    assert_eq!(reimported.len(), 1);
    assert_eq!(reimported[0].status, ics_import::TaskStatus::Done);
    assert_eq!(reimported[0].priority, ics_import::TaskPriority::Low);
    assert_eq!(
        reimported[0].repeat.as_deref(),
        Some("FREQ=WEEKLY;BYDAY=TU")
    );
    assert_eq!(
        reimported[0].repeat_except,
        vec![Date::constant(2026, 12, 8)]
    );
    assert_eq!(reimported[0].reminder.as_deref(), Some("-PT30M"));
}

#[test]
fn rejects_invalid_utf8_non_calendar_and_oversized_inputs() {
    assert_eq!(
        import_ics_bytes(&[0xff, 0xfe], &utc_options()),
        Err(ImportError::InvalidUtf8)
    );
    assert_eq!(
        import_ics("not an ics file", &utc_options()),
        Err(ImportError::InvalidCalendar)
    );
    let too_big = vec![b'a'; MAX_ICS_BYTES + 1];
    assert_eq!(
        import_ics_bytes(&too_big, &utc_options()),
        Err(ImportError::TooLarge)
    );
    let mut many = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n");
    for idx in 0..=MAX_EVENTS {
        many.push_str(&format!(
            "BEGIN:VEVENT\r\nUID:{idx}\r\nDTSTART:20261121T090000Z\r\nEND:VEVENT\r\n"
        ));
    }
    many.push_str("END:VCALENDAR\r\n");
    assert_eq!(
        import_ics(&many, &utc_options()),
        Err(ImportError::TooManyEvents)
    );
}
