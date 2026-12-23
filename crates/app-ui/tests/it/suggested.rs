//! Suggested through AccessKit (ticket 18): a custom Orb's panel shows
//! up to three suggestions from `Orbs/Suggested.md` with Show all when
//! there are more, each with Start and Hide; Hide moves the title to
//! `hidden`, and Start runs the Default Orb on it and removes the item.

use crate::support;

use egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::orbs::{Setup, app, opened, say, scripted, texts};
use support::{settle, wait_until};

const SUGGESTIONS: &str = "Orbs/Suggested.md";

fn file() -> &'static str {
    "---\nhidden: []\n---\n\
     - [ ] Draft the launch email\n  Due Thursday\n\
     - [ ] Summarize the call\n  Transcript from Friday\n\
     - [ ] Water the plants\n  No rain this week\n\
     - [ ] Review notes\n  New notes\n"
}

fn has_text(harness: &support::kit::Ui, text: &str) -> bool {
    texts(harness).iter().any(|shown| shown == text)
}

fn buttons(harness: &support::kit::Ui, label: &str) -> usize {
    harness
        .query_all(By::new().role(Role::Button))
        .filter(|node| node.accesskit_node().label().as_deref() == Some(label))
        .count()
}

fn read(root: &std::path::Path) -> String {
    std::fs::read_to_string(root.join(SUGGESTIONS)).unwrap_or_default()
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
        files: vec![(SUGGESTIONS.into(), file().into())],
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness).create_orb("Meetings").unwrap();
    open_orb_panel(harness, "Meetings");
    wait_until(harness, |harness| {
        has_text(harness, "Suggested") && has_text(harness, "Draft the launch email")
    });
    harness.get_by_role_and_label(Role::Heading, "Suggested");
    assert!(has_text(harness, "Draft the launch email"));
    assert!(has_text(harness, "Due Thursday"));
    assert!(has_text(harness, "Summarize the call"));
    assert!(has_text(harness, "Water the plants"));
    assert!(
        !has_text(harness, "Review notes"),
        "the panel shows at most three"
    );
    assert_eq!(buttons(harness, "Hide"), 3);
    assert_eq!(buttons(harness, "Start"), 3);
    harness.get_by_role_and_label(Role::Button, "Show all");

    harness
        .get_by_role_and_label(Role::Button, "Show all")
        .scroll_to_me();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Button, "Show all")
        .click();
    settle(harness);
    wait_until(harness, |harness| has_text(harness, "Review notes"));
    assert_eq!(buttons(harness, "Hide"), 4);
    assert_eq!(buttons(harness, "Start"), 4);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Show all")
            .is_none()
    );
}

#[test]
fn start_and_hide_in_panel() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        files: vec![(SUGGESTIONS.into(), file().into())],
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness).create_orb("Meetings").unwrap();
    app(harness).set_ai_client(scripted(|_| say("Done.")));
    settle(harness);
    open_orb_panel(harness, "Meetings");
    wait_until(harness, |harness| {
        has_text(harness, "Draft the launch email")
    });

    // Hide moves the title to `hidden` and removes the row.
    harness
        .query_all(By::new().role(Role::Button))
        .filter(|node| node.accesskit_node().label().as_deref() == Some("Hide"))
        .nth(1)
        .unwrap()
        .scroll_to_me();
    settle(harness);
    harness
        .query_all(By::new().role(Role::Button))
        .filter(|node| node.accesskit_node().label().as_deref() == Some("Hide"))
        .nth(1)
        .unwrap()
        .click();
    settle(harness);
    wait_until(harness, |harness| !has_text(harness, "Summarize the call"));
    let written = read(&opened.root);
    assert!(
        written.contains("hidden:\n- Summarize the call"),
        "{written}"
    );
    assert!(!written.contains("- [ ] Summarize the call"), "{written}");

    // Start runs the Default Orb on the first suggestion and removes it.
    app(harness).set_ai_client(scripted(|_| say("Done.")));
    settle(harness);
    harness
        .query_all(By::new().role(Role::Button))
        .find(|node| node.accesskit_node().label().as_deref() == Some("Start"))
        .unwrap()
        .scroll_to_me();
    settle(harness);
    harness
        .query_all(By::new().role(Role::Button))
        .find(|node| node.accesskit_node().label().as_deref() == Some("Start"))
        .unwrap()
        .click();
    settle(harness);
    wait_until(harness, |harness| has_text(harness, "Done"));
    let written = read(&opened.root);
    assert!(!written.contains("Draft the launch email"), "{written}");
    assert!(written.contains("- [ ] Water the plants"), "{written}");

    // Turning Suggestions off on the Orbs plugin's page hides the section
    // and leaves the file.
    let before = read(&opened.root);
    app(harness).set_ai_suggestions(false).unwrap();
    open_orb_panel(harness, "Meetings");
    assert!(!app(harness).ai_suggestions_on());
    assert!(!has_text(harness, "Suggested"));
    assert!(!has_text(harness, "Water the plants"));
    assert_eq!(read(&opened.root), before);
}
