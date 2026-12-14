//! Noura's menu in the menu bar or tray (ticket 19), from app-core's
//! state: Waiting for you, the runs under way with where each runs, Open
//! Noura and Stop all Orbs, with a dot while something waits.

use crate::support;

use app_core::{AiOrbState, TRAY_STOP_ALL, TrayAnswer, TrayEntry};

use support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
};

#[test]
fn menu_from_state() {
    let files = orbs::meetings(&["tasks__create"], &[], "2026-11-01T10:00:00Z");
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let fixture = Fixture::new(&files);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_ai_client(Scripted::new(|_| Reply::Text("Noted.".to_owned())));
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    let menu = app.orbs_tray_menu();
    assert!(menu.waiting.is_empty() && menu.running.is_empty());
    assert!(!menu.dot());

    // Another app widens Meetings: it waits for review.
    let bytes = orbs::orb_file(
        MEETINGS,
        "tools:\n- tasks__create\nnetwork:\n- api.stripe.com\n",
        "Follow up.\n",
        "2026-11-20T10:00:00Z",
    );
    std::fs::write(fixture.root.join(MEETINGS_FILE), bytes).unwrap();
    app.rescan();
    support::settle(&mut app);
    let menu = app.orbs_tray_menu();
    assert!(menu.dot());
    assert_eq!(
        menu.waiting,
        [TrayEntry {
            id: format!("review:{MEETINGS}"),
            label: "Meetings is paused".to_owned(),
            detail: None,
        }]
    );
    // Choosing it opens the review sheet and brings Noura forward.
    assert_eq!(app.choose_in_tray(&menu.waiting[0].id), TrayAnswer::Forward);
    assert_eq!(
        app.orb_review().map(|sheet| sheet.orb_id),
        Some(MEETINGS.to_owned())
    );
    app.answer_orb_review(MEETINGS, true).unwrap();
    assert!(!app.orbs_tray_menu().dot());

    // Stop all Orbs from the menu stops them all and leaves Noura where
    // it is.
    assert_eq!(app.choose_in_tray(TRAY_STOP_ALL), TrayAnswer::Stay);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
}
