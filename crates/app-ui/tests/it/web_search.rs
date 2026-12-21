//! The Web search section of Settings through AccessKit: one switch, on
//! until you turn it off, with no key field and no prompt per workspace.

use std::sync::Arc;

use crate::support;
use app_core::Platform;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{FakePicker, FakeSystem, create_workspace, harness_with, kit::Ui, settle};

const WEB_SEARCH: &str = "Web search";

/// The app on the AI plugin's page in Plugins, where the switch lives.
fn on_the_ai_page() -> Option<(Ui, tempfile::TempDir, tempfile::TempDir, Arc<FakeSystem>)> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let shipped = [support::plugins::ORBS];
    support::plugins::install_shipped(app_data.path(), parent.path(), &shipped, true)?;
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system.clone());
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .open_settings_at(app_core::settings_section::AI);
    settle(&mut harness);
    Some((harness, app_data, parent, system))
}

fn toggled(harness: &Ui) -> Option<Toggled> {
    harness
        .get_by_role_and_label(Role::Group, WEB_SEARCH)
        .get_by_role_and_label(Role::Switch, WEB_SEARCH)
        .accesskit_node()
        .toggled()
}

#[test]
fn web_search_is_on_by_default_and_the_switch_turns_it_off_and_on() {
    let Some((mut harness, app_data, _parent, system)) = on_the_ai_page() else {
        return;
    };

    assert_eq!(toggled(&harness), Some(Toggled::True));
    assert!(harness.state().app().web_search().enabled);
    // Web search needs no key: no field asks for one.
    let card = harness.get_by_role_and_label(Role::Group, WEB_SEARCH);
    assert!(card.query_by_role(Role::PasswordInput).is_none());
    assert!(card.query_by_role(Role::TextInput).is_none());

    harness
        .get_by_role_and_label(Role::Switch, WEB_SEARCH)
        .click_accesskit();
    settle(&mut harness);
    assert_eq!(toggled(&harness), Some(Toggled::False));
    assert!(!harness.state().app().web_search().enabled);
    let settings = std::fs::read_to_string(app_data.path().join("ai/web.json")).unwrap();
    assert!(settings.contains("\"enabled\": false"), "{settings}");

    harness
        .get_by_role_and_label(Role::Switch, WEB_SEARCH)
        .click_accesskit();
    settle(&mut harness);
    assert_eq!(toggled(&harness), Some(Toggled::True));
    assert!(harness.state().app().web_search().enabled);

    // Nothing asks per workspace, and nothing went to the credential
    // store.
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "This workspace")
            .is_none()
    );
    assert!(harness.query_by_role(Role::AlertDialog).is_none());
    assert!(system.credentials.secrets().is_empty());
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

/// The Web search card draws below the AI providers on the AI plugin's
/// page, and its label and switch keep their own room.
#[test]
fn the_web_search_card_s_label_and_switch_never_overlap() {
    let Some((mut harness, _app_data, _parent, _system)) = on_the_ai_page() else {
        return;
    };
    let card = harness.get_by_role_and_label(Role::Group, WEB_SEARCH);
    card.scroll_to_me();
    settle(&mut harness);

    let card = harness.get_by_role_and_label(Role::Group, WEB_SEARCH);
    let label = card
        .query_all(By::new().role(Role::Label))
        .find(|node| node.accesskit_node().value().as_deref() == Some(WEB_SEARCH))
        .expect("the card names itself")
        .rect();
    let switch = card.get_by_role_and_label(Role::Switch, WEB_SEARCH).rect();
    let providers = harness.get_by_role_and_label(Role::Group, "OpenAI").rect();

    assert!(
        label.right() <= switch.left(),
        "{label:?} runs into {switch:?}"
    );
    assert!(
        card.rect().top() >= providers.bottom(),
        "the card sits below the providers"
    );
}
