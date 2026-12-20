//! Orbs default landing and sidebar badge through AccessKit: the page opens
//! straight on the default Orb with no Home row, the rail counts what waits
//! for you, and without a provider the Orb view offers stacked equal-width
//! sign-in and provider buttons.

use crate::support;
use std::path::PathBuf;

use app_core::{App, Platform};
use egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{
    FakePicker, FakeSystem, create_workspace, harness_on,
    kit::{Ui, open_page},
    plugins::{self, AI},
    settle, wait_until,
};

/// A workspace with the AI plugin on, opened on Orbs.
struct Opened {
    harness: Ui,
    root: PathBuf,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

#[derive(Default)]
struct Setup {
    provider: bool,
}

/// A workspace with the AI plugin on, opened on Orbs. `None` when the
/// plugin isn't built.
fn opened(setup: Setup) -> Option<Opened> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    create_workspace(app_data.path(), &root);
    plugins::install_shipped(app_data.path(), parent.path(), &[AI], true)?;
    if setup.provider {
        support::set_up_provider(app_data.path());
    }
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |_| {});
    settle(&mut harness);
    open_page(&mut harness, "Orbs");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBox, "Orbs")
            .is_some()
    });
    Some(Opened {
        harness,
        root,
        _folders: (app_data, parent),
    })
}

fn app(harness: &mut Ui) -> &mut App {
    harness.state_mut().app_mut()
}

/// The names of the Orbs the sidebar lists, each with how it stands.
fn orbs(harness: &Ui) -> Vec<String> {
    harness
        .query_by_role_and_label(Role::ListBox, "Orbs")
        .map(|list| {
            list.query_all(By::new().role(Role::ListBoxOption))
                .map(|option| {
                    let node = option.accesskit_node();
                    match (node.label(), node.description()) {
                        (Some(label), Some(detail)) => format!("{label}, {detail}"),
                        (Some(label), None) => label,
                        _ => String::new(),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn opens_on_default_orb_without_home() {
    let Some(mut opened) = opened(Setup { provider: true }) else {
        return;
    };
    let harness = &mut opened.harness;
    assert!(
        harness
            .query_by_role_and_label(Role::ListBox, "Home")
            .is_none()
    );
    let list = harness.get_by_role_and_label(Role::ListBox, "Orbs");
    let noura = list.get_by_role_and_label(Role::ListBoxOption, "Noura");
    assert_eq!(noura.accesskit_node().is_selected(), Some(true));
    harness.get_by_role_and_label(Role::Button, "New orb");
    harness.get_by_role_and_label(Role::ListBox, "Chats");
    harness.get_by_role_and_label(Role::Button, "New chat");
    harness.get_by_role_and_label(Role::Form, "Message Noura");
}

#[test]
fn the_rail_counts_what_waits() {
    let Some(mut opened) = opened(Setup { provider: true }) else {
        return;
    };
    let harness = &mut opened.harness;
    let rail = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Navigation, "Pages")
            .get_by_role_and_label(Role::Link, "Orbs")
            .accesskit_node()
            .description()
    };
    // Nothing waits: no count on the rail.
    assert!(
        rail(harness).is_none_or(|said| said.parse::<u32>().is_err()),
        "{:?}",
        rail(harness)
    );

    // Someone widens an Orb, so it waits for review.
    app(harness).create_orb("Research").unwrap();
    wait_until(harness, |harness| orbs(harness) == ["Noura", "Research"]);
    let path = opened.root.join("Orbs/Research/Research.md");
    let widened = std::fs::read_to_string(&path)
        .unwrap()
        .replace("network: []", "network:\n- api.github.com");
    std::fs::write(&path, widened).unwrap();
    let harness = &mut opened.harness;
    app(harness).rescan();
    wait_until(harness, |harness| {
        orbs(harness) == ["Noura", "Research, Review"]
    });
    wait_until(harness, |harness| rail(harness).as_deref() == Some("1"));
}

#[test]
fn without_a_provider() {
    let Some(mut opened) = opened(Setup::default()) else {
        return;
    };
    let harness = &mut opened.harness;
    // Connect a provider takes the box's place, with two stacked equal-width
    // buttons.
    wait_until(harness, |harness| {
        harness.query_by_label("Connect a provider").is_some()
    });
    assert!(
        harness
            .query_by_role_and_label(Role::Form, "Message Noura")
            .is_none()
    );
    let chatgpt = harness
        .get_by_role_and_label(Role::Button, "Sign in with ChatGPT")
        .rect();
    let other = harness
        .get_by_role_and_label(Role::Button, "Other providers")
        .rect();
    assert!(chatgpt.width() >= 200.0, "{chatgpt:?}");
    assert_eq!(chatgpt.width(), other.width(), "{chatgpt:?} vs {other:?}");
    assert!(other.top() > chatgpt.bottom(), "{chatgpt:?} vs {other:?}");
    harness
        .get_by_role_and_label(Role::Button, "Other providers")
        .click();
    settle(harness);
    // Other providers opens Settings on the AI providers.
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_some_and(|settings| {
                settings
                    .query_by_role_and_label(Role::Group, "Anthropic")
                    .is_some()
            })
    });
}
