//! Integration tests for host-side `.ics` calendar import (`import_ics_into`,
//! `App::import_calendar_ics`) and CalDAV credential/state boundaries.

use crate::support::{FakeSystem, Fixture};
use app_core::{i18n::Lang, import_ics_into};
use jiff::tz::TimeZone;
use local_core::WorkspaceEngine;

#[test]
fn imports_ics_events_with_repeats_reminders_collision_naming_and_uid_idempotency() {
    let fixture = Fixture::new(&[]);
    let ics_dir = tempfile::tempdir().unwrap();
    let ics_path = ics_dir.path().join("sample.ics");
    let ics = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
X-WR-CALNAME:Team\r\n\
BEGIN:VEVENT\r\n\
UID:standup-1\r\n\
SUMMARY:Standup\r\n\
DTSTART;TZID=America/New_York:20261123T090000\r\n\
DTEND;TZID=America/New_York:20261123T091500\r\n\
RRULE:FREQ=WEEKLY;BYDAY=MO\r\n\
EXDATE;TZID=America/New_York:20261130T090000\r\n\
BEGIN:VALARM\r\n\
ACTION:DISPLAY\r\n\
TRIGGER:-PT15M\r\n\
END:VALARM\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:standup-2\r\n\
SUMMARY:Standup\r\n\
DTSTART;TZID=America/New_York:20261125T140000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:untitled-1\r\n\
DTSTART;VALUE=DATE:20261126\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";
    std::fs::write(&ics_path, ics).unwrap();

    let engine =
        WorkspaceEngine::open_with_app_data(&fixture.root, fixture.app_data.path()).unwrap();
    let tz = TimeZone::get("America/New_York").unwrap();
    let first = import_ics_into(&engine, &ics_path, None, &tz, Lang::En).unwrap();
    assert_eq!(first.imported, 3);
    assert_eq!(first.skipped, 0);

    let calendars = engine.list_objects("calendar").unwrap();
    assert_eq!(calendars.len(), 1);
    assert_eq!(calendars[0].title, "Team");

    let events = engine.list_objects("event").unwrap();
    assert_eq!(events.len(), 3);
    assert!(fixture.exists("Events/Standup.md"));
    assert!(fixture.exists("Events/2026-11-25/Standup.md"));
    assert!(fixture.exists("Events/Untitled event.md"));

    let standup1 = events
        .iter()
        .find(|e| e.properties.get("uid").and_then(|v| v.as_str()) == Some("standup-1"))
        .unwrap();
    assert_eq!(
        standup1.properties.get("repeat").and_then(|v| v.as_str()),
        Some("FREQ=WEEKLY;BYDAY=MO")
    );
    assert_eq!(
        standup1.properties.get("reminder").and_then(|v| v.as_str()),
        Some("-PT15M")
    );
    assert_eq!(
        standup1
            .properties
            .get("time_zone")
            .and_then(|v| v.as_str()),
        Some("America/New_York")
    );

    let standup2 = events
        .iter()
        .find(|e| e.properties.get("uid").and_then(|v| v.as_str()) == Some("standup-2"))
        .unwrap();
    assert_eq!(
        standup2.properties.get("reminder").and_then(|v| v.as_str()),
        Some("none")
    );

    // Re-importing the same file skips all 3 duplicate UIDs.
    let second =
        import_ics_into(&engine, &ics_path, Some(&first.calendar_id), &tz, Lang::En).unwrap();
    assert_eq!(second.imported, 0);
    assert_eq!(second.skipped, 3);
    assert_eq!(engine.list_objects("event").unwrap().len(), 3);
}

#[cfg(unix)]
#[test]
fn rejects_symlink_ics_files() {
    let fixture = Fixture::new(&[]);
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("real.ics");
    let link = dir.path().join("link.ics");
    std::fs::write(
        &target,
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nEND:VCALENDAR\r\n",
    )
    .unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();

    let engine =
        WorkspaceEngine::open_with_app_data(&fixture.root, fixture.app_data.path()).unwrap();
    let err = import_ics_into(&engine, &link, None, &TimeZone::UTC, Lang::En).unwrap_err();
    assert_eq!(err.code, "ics_invalid_file");
}

#[test]
fn app_import_calendar_ics_emits_localized_notice() {
    let fixture = Fixture::new(&[]);
    let ics_dir = tempfile::tempdir().unwrap();
    let ics_path = ics_dir.path().join("one.ics");
    std::fs::write(
        &ics_path,
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:one\r\nSUMMARY:Launch\r\nDTSTART:20261127T120000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
    )
    .unwrap();

    let system = FakeSystem::new();
    let mut app = fixture.app_with(system);
    let summary = app.import_calendar_ics(&ics_path, None).unwrap();
    assert_eq!(summary.imported, 1);
    let notice = app.notice().expect("import notice shown");
    assert_eq!(notice.message, "Imported 1 event");
}
