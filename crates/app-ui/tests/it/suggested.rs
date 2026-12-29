//! Contextual Suggested section in a custom Orb's side panel through
//! AccessKit: offers "Create a routine" until the Orb has at least one
//! routine, lets you hide it for this session, and sends the conversational
//! prompt when clicked.

use crate::support;

use egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::orbs::{Setup, app, opened, say, scripted, texts};
use support::{settle, wait_until};

fn has_text(harness: &support::kit::Ui, text: &str) -> bool {
    texts(harness).iter().any(|shown| shown == text)
}

pub(crate) fn open_orb_panel(harness: &mut support::kit::Ui, orb: &str) {
    support::kit::open_orb(harness, orb);
    if harness
        .query_by_role_and_label(Role::Complementary, orb)
        .is_none()
    {
        harness.get_by_role_and_label(Role::Button, orb).click();
        settle(harness);
    }
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, orb)
            .is_some()
    });
}

#[test]
fn panel_shows_three_and_show_all() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    let orb = app(harness).create_orb("Meetings").unwrap();
    open_orb_panel(harness, "Meetings");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Heading, "Suggested")
            .is_some()
    });
    let panel = harness.get_by_role_and_label(Role::Complementary, "Meetings");
    panel.get_by_role_and_label(Role::Heading, "Suggested");
    panel.get_by_role_and_label(Role::Button, "Hide");
    panel.get_by_role_and_label(Role::Button, "Create a routine");
    assert!(
        panel
            .query_by_role_and_label(Role::List, "Routines")
            .is_none()
    );

    // Adding a routine hides Suggested and displays the Routines section.
    app(harness)
        .choose_orb_capability(
            &orb.id,
            &app_core::CapabilityChoice::AddNamedRoutine {
                title: "Morning check".to_owned(),
                trigger: "weekdays at 9:00".to_owned(),
                task: Some("List due tasks.".to_owned()),
            },
        )
        .unwrap();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::List, "Routines")
            .is_some_and(|list| {
                list.query_all(By::new().role(Role::ListItem))
                    .filter_map(|node| node.accesskit_node().label())
                    .collect::<Vec<_>>()
                    == ["Morning check"]
            })
    });
    let panel = harness.get_by_role_and_label(Role::Complementary, "Meetings");
    assert!(
        panel
            .query_by_role_and_label(Role::Heading, "Suggested")
            .is_none()
    );
}

#[test]
fn start_and_hide_in_panel() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness).create_orb("Meetings").unwrap();
    app(harness).set_ai_client(scripted(|_| say("What should it do and when?")));
    settle(harness);
    open_orb_panel(harness, "Meetings");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Create a routine")
            .is_some()
    });

    // Clicking "Create a routine" sends the conversational starter to the Orb.
    harness
        .get_by_role_and_label(Role::Complementary, "Meetings")
        .get_by_role_and_label(Role::Button, "Create a routine")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        has_text(harness, "Help me create a routine.")
            && has_text(harness, "What should it do and when?")
    });

    // Clicking "Hide" dismisses the Suggested section for this Orb.
    harness
        .get_by_role_and_label(Role::Complementary, "Meetings")
        .get_by_role_and_label(Role::Button, "Hide")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Heading, "Suggested")
            .is_none()
    });
}
