//! Scheduled and Repeat through AccessKit (ticket 18): the composer's
//! Repeat offers the fixed schedules and Custom…; sending makes an Orb
//! with the request as its instructions and the schedule as its trigger,
//! signed silently, starting no run and selecting nothing new; and
//! Scheduled lists each schedule trigger with its avatar, name, schedule
//! in words and next day, with Run now, Pause and Edit schedule in its
//! menu.

use crate::support;

use egui::{Key, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::orbs::{BOX, Setup, app, opened, record, texts};
use support::{press, settle, wait_until};

fn seeded() -> (String, String) {
    record(
        "orb-run_01jd8x3k9q2m7v4c6b1n0p5r81",
        "Tidy the garden",
        "succeeded",
        false,
        &orbs_days_ago(),
    )
}

fn orbs_days_ago() -> String {
    let then = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(24 * 30);
    then.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn has_text(harness: &support::kit::Ui, text: &str) -> bool {
    texts(harness).iter().any(|shown| shown == text)
}

fn schedule_row(harness: &support::kit::Ui, title: &str) -> Option<String> {
    harness
        .query_all(By::new().role(Role::ListBoxOption))
        .filter(|node| node.accesskit_node().label().as_deref() == Some(title))
        .find_map(|node| node.accesskit_node().description())
}

#[test]
fn repeat_makes_an_orb() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        files: vec![seeded()],
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    // The fixed choices and Custom….
    harness
        .get_by_role_and_label(Role::Button, "Repeat")
        .click();
    settle(harness);
    for choice in [
        "Every day at 9:00",
        "Weekdays at 9:00",
        "Mondays at 9:00",
        "Custom…",
    ] {
        harness.get_by_role_and_label(Role::Button, choice);
    }
    harness
        .get_by_role_and_label(Role::Button, "Weekdays at 9:00")
        .click();
    settle(harness);

    // Sending the message makes the Orb, with no run and nothing new
    // selected.
    support::orbs::write(harness, BOX, "Plan my week");
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBox, "Orbs")
            .is_some_and(|list| {
                list.query_by_role_and_label(Role::ListBoxOption, "Plan my week")
                    .is_some()
            })
    });
    harness.get_by_role_and_label(Role::Form, BOX);
    assert_eq!(
        harness
            .get_by_role_and_label(Role::ListBox, "Home")
            .get_by_role_and_label(Role::ListBoxOption, "Home")
            .accesskit_node()
            .is_selected(),
        Some(true),
        "Repeat selected nothing new"
    );
    let orb = app(harness)
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.title == "Plan my week")
        .unwrap();
    assert_eq!(orb.triggers, ["schedule 0 9 * * 1-5"]);
    assert_eq!(orb.state, app_core::AiOrbState::Idle);
    assert!(app(harness).orb_runs(&orb.id, 10).unwrap().is_empty());
    let detail = schedule_row(harness, "Plan my week").expect("the new Orb shows in Scheduled");
    assert!(detail.starts_with("Weekdays at 9:00 \u{b7} "), "{detail}");
    assert!(has_text(harness, "Scheduled"));

    // Custom… takes the words Add trigger takes.
    support::orbs::write(harness, BOX, "Water the plants");
    harness
        .get_by_role_and_label(Role::Button, "Repeat")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Button, "Custom…")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::TextInput, "Repeat")
        .focus();
    settle(harness);
    harness
        .get_by_role_and_label(Role::TextInput, "Repeat")
        .type_text("every Monday at 8");
    settle(harness);
    // Enter in the Add field sets the repeat and closes the field.
    press(harness, Key::Enter);
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Repeat")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::MultilineTextInput, BOX)
        .focus();
    settle(harness);
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBox, "Orbs")
            .is_some_and(|list| {
                list.query_by_role_and_label(Role::ListBoxOption, "Water the plants")
                    .is_some()
            })
    });
    let custom = app(harness)
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.title == "Water the plants")
        .unwrap();
    assert_eq!(custom.triggers, ["schedule 0 8 * * 1"]);
    assert!(app(harness).orb_runs(&custom.id, 10).unwrap().is_empty());
}

#[test]
fn rows_and_menu() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        files: vec![seeded()],
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness)
        .create_orb_from_request("Weekly planning", "every Wednesday at 9:00")
        .unwrap();
    settle(harness);
    wait_until(harness, |harness| {
        schedule_row(harness, "Weekly planning").is_some()
    });
    let detail = schedule_row(harness, "Weekly planning").unwrap();
    assert!(
        detail.starts_with("Every Wednesday at 9:00 \u{b7} "),
        "{detail}"
    );
    assert!(has_text(harness, "Scheduled"));
    // The Orb's avatar sits on its row.
    let frame = harness.state().app().plugin_frame();
    let view = frame.page("plugin:ai:ai").unwrap().as_ref().unwrap();
    fn avatar_on(node: &app_core::ViewNode, label: &str) -> Option<bool> {
        if let app_core::ViewKind::Item {
            label: shown,
            avatar,
            ..
        } = &node.kind
            && shown == label
        {
            return Some(avatar.is_some());
        }
        node.children
            .iter()
            .find_map(|child| avatar_on(child, label))
    }
    assert_eq!(avatar_on(view.root(), "Weekly planning"), Some(true));

    // Its menu offers Run now, Pause and Edit schedule.
    let row = harness
        .query_all(By::new().role(Role::ListBoxOption))
        .find(|node| {
            node.accesskit_node().label().as_deref() == Some("Weekly planning")
                && node.accesskit_node().description().is_some()
        })
        .unwrap();
    row.hover();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Button, "More actions")
        .click();
    settle(harness);
    harness.get_by_role_and_label(Role::Button, "Run now");
    harness.get_by_role_and_label(Role::Button, "Pause");
    harness
        .get_by_role_and_label(Role::Button, "Edit schedule")
        .click();
    settle(harness);
    let field = harness.get_by_role_and_label(Role::TextInput, "Schedule");
    assert_eq!(field.value().as_deref(), Some("Every Wednesday at 9:00"));

    // A row opens the Orb.
    let row = harness
        .query_all(By::new().role(Role::ListBoxOption))
        .find(|node| {
            node.accesskit_node().label().as_deref() == Some("Weekly planning")
                && node.accesskit_node().description().is_some()
        })
        .unwrap();
    row.click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Message Weekly planning")
            .is_some()
    });
}
