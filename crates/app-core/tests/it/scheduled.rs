//! Scheduled Orbs (ticket 18): Repeat creates a small Orb from a request
//! and a schedule, signs its grant silently, starts no run, and Scheduled
//! lists each trigger's next time in the grant's time zone.

use app_core::AiOrbState;

use crate::support::{
    FakeSystem, Fixture, ai,
    orbs::{self, Reply, Scripted},
};

fn fixture() -> Fixture {
    Fixture::new(&[("Notes/Seed.md", b"# Seed\n\nPlant in May.\n")])
}

#[test]
fn repeat_makes_an_orb() {
    let fixture = fixture();
    let system = FakeSystem::new();
    system.set_clock("2026-11-18T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.set_ai_client(Scripted::new(|_| Reply::Text("Done.".to_owned())));
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();

    let orb = app
        .create_orb_from_request("Plan my week", "every weekday at 8")
        .unwrap();
    assert_eq!(orb.title, "Plan my week");
    assert_eq!(orb.triggers, ["schedule 0 8 * * 1-5"]);
    assert_eq!(
        orb.state,
        AiOrbState::Idle,
        "its grant is signed silently, so it doesn't wait for review"
    );
    let path = format!("Orbs/{0}/{0}.md", orb.title);
    let file = String::from_utf8(fixture.read(&path)).unwrap();
    assert_eq!(ai::body(&file).trim(), "Plan my week");
    assert!(
        file.contains("schedule 0 8 * * 1-5"),
        "trigger written by create: {file}"
    );
    // No run starts now.
    assert!(app.orb_runs(&orb.id, 10).unwrap().is_empty());
    assert!(orbs::run_files(&fixture.root).is_empty());

    // The fixed repeats parse to the schedules Repeat offers.
    let monday = app
        .create_orb_from_request("Water the plants", "Mondays at 9:00")
        .unwrap();
    assert_eq!(monday.triggers, ["schedule 0 9 * * 1"]);
    let daily = app
        .create_orb_from_request("Review the day", "every day at 9:00")
        .unwrap();
    assert_eq!(daily.triggers, ["schedule 0 9 * * *"]);
    // A schedule Noura can't read is refused and makes no Orb.
    let before = app.orbs().unwrap().len();
    assert!(
        app.create_orb_from_request("Bad schedule", "whenever")
            .is_err()
    );
    assert_eq!(app.orbs().unwrap().len(), before);
}

#[test]
fn next_time_uses_the_grant_zone() {
    let fixture = fixture();
    let system = FakeSystem::new();
    // The Orb is approved in Toronto at 9:00 there.
    system.set_clock("2026-11-18T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.set_ai_client(Scripted::new(|_| Reply::Text("Done.".to_owned())));
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    let orb = app
        .create_orb_from_request("Plan my day", "every day at 9:00")
        .unwrap();

    // The device reading it sits in Tokyo, where it's already 23:00.
    system.set_clock("2026-11-18T14:00:00Z", "Asia/Tokyo");
    let home = app.orbs_home().unwrap();
    let row = home
        .scheduled
        .iter()
        .find(|row| row.orb == orb.id)
        .expect("the Orb's schedule is listed");
    assert_eq!(row.words, "Every day at 9:00");
    assert_eq!(
        row.next, "2026-11-19T14:00:00Z",
        "9:00 in Toronto, not 9:00 in Tokyo"
    );
    assert_eq!(row.next_day, "Tomorrow");
}
