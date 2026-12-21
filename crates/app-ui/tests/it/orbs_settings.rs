//! The Orbs part of the AI plugin's page under Settings > Plugins,
//! through AccessKit: Settings has no section of its own for Orbs; the
//! AI plugin's page holds the Skills list, which names each skill in
//! `.agents/skills`, shows a changed one as Changed and an invalid one as
//! Invalid, turns a skill on with a switch named after it, and opens its
//! `SKILL.md` from its name, then Stop all Orbs.

use crate::support;
use std::path::Path;

use app_core::{AiOrbState, Platform};
use egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{
    FakePicker, FakeSystem, create_workspace, harness_with,
    kit::Ui,
    plugins::{self, CHAT, ORBS},
    settle,
};

/// A workspace in `root` with the Orbs plugin on, or `None` when the
/// plugin isn't built.
fn with_ai(app_data: &Path, root: &Path) -> Option<()> {
    create_workspace(app_data, root);
    plugins::install_shipped(app_data, root.parent().unwrap(), &[ORBS], true)
}

/// Open Settings on the AI plugin's page, after checking that Settings
/// lists no Orbs section of its own.
fn open_orbs(harness: &mut Ui) {
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
    let sections: Vec<String> = harness
        .get_by_role_and_label(Role::Dialog, "Settings")
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .query_all(By::new().role(Role::Button))
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert!(sections.contains(&"Plugins".to_owned()), "{sections:?}");
    assert!(!sections.contains(&"Orbs".to_owned()), "{sections:?}");
    harness
        .state_mut()
        .app_mut()
        .open_settings_at(app_core::settings_section::AI);
    harness.run();
    settle(harness);
}

fn labels_in(harness: &Ui, group: &str) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Group, group)
        .query_all(By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .collect()
}

#[test]
fn the_skills_list_turns_a_skill_on_and_opens_its_skill_md() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    if with_ai(app_data.path(), &root).is_none() {
        return;
    }
    let skills = root.join(".agents/skills");
    std::fs::create_dir_all(skills.join("pdf-forms")).unwrap();
    std::fs::write(
        skills.join("pdf-forms/SKILL.md"),
        "---\nname: pdf-forms\ndescription: Fill PDF forms from notes.\n---\nSteps.\n",
    )
    .unwrap();
    std::fs::create_dir_all(skills.join("broken")).unwrap();
    std::fs::write(skills.join("broken/SKILL.md"), "---\nname: broken\n---\n").unwrap();
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system.clone());
    settle(&mut harness);
    open_orbs(&mut harness);

    let skill = labels_in(&harness, "pdf-forms");
    assert!(
        skill.contains(&"Fill PDF forms from notes.".to_owned()),
        "{skill:?}"
    );
    let hash = harness
        .state()
        .app()
        .skills()
        .into_iter()
        .find(|row| row.name == "pdf-forms")
        .unwrap()
        .short_hash
        .unwrap();
    assert!(skill.contains(&hash), "{skill:?}");
    let broken = labels_in(&harness, "broken");
    assert!(broken.contains(&"Invalid".to_owned()), "{broken:?}");
    assert!(
        broken.contains(
            &"SKILL.md has no description; add a description field to its frontmatter.".to_owned()
        ),
        "{broken:?}"
    );
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Switch, "pdf-forms")
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    assert!(
        harness
            .get_by_role_and_label(Role::Switch, "broken")
            .accesskit_node()
            .is_disabled()
    );

    // The page is long, so these sit below its fold.
    harness
        .get_by_role_and_label(Role::Switch, "pdf-forms")
        .click_accesskit();
    settle(&mut harness);
    assert!(
        harness
            .state()
            .app()
            .skills()
            .iter()
            .any(|row| row.name == "pdf-forms" && row.on)
    );

    // A change to its files marks it Changed.
    std::fs::write(skills.join("pdf-forms/notes.md"), "More.\n").unwrap();
    harness.run();
    assert!(labels_in(&harness, "pdf-forms").contains(&"Changed".to_owned()));

    harness
        .get_by_role_and_label(Role::Link, "pdf-forms")
        .click_accesskit();
    settle(&mut harness);
    let opened = std::path::Path::new("Garden/.agents/skills/pdf-forms/SKILL.md");
    assert!(
        system.calls().iter().any(|call| call
            .strip_prefix("open file ")
            .is_some_and(|path| std::path::Path::new(path).ends_with(opened))),
        "{:?}",
        system.calls()
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn without_skills_the_list_says_where_they_go() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    if with_ai(app_data.path(), &parent.path().join("Garden")).is_none() {
        return;
    }
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(Platform::current()),
    );
    settle(&mut harness);
    open_orbs(&mut harness);

    assert_eq!(
        labels_in(&harness, "Skills"),
        ["Skills", "No skills", "Add skills to .agents/skills."]
    );
}

/// Stop all Orbs sits under Skills on the AI plugin's page, and stops
/// every Orb until you approve each again.
#[test]
fn stop_all_orbs_sits_on_the_ai_plugins_page() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    if with_ai(app_data.path(), &parent.path().join("Garden")).is_none() {
        return;
    }
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(Platform::current()),
    );
    settle(&mut harness);
    let research = harness
        .state_mut()
        .app_mut()
        .create_orb("Research")
        .unwrap();
    open_orbs(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Stop all Orbs")
        .click_accesskit();
    settle(&mut harness);
    let state = harness
        .state()
        .app()
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.id == research.id)
        .unwrap()
        .state;
    assert_eq!(state, AiOrbState::Review);
}

#[test]
fn chat_shows_shared_ai_and_web_search_settings_without_orbs_controls() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    if plugins::install_shipped(app_data.path(), parent.path(), &[CHAT], true).is_none() {
        return;
    }
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(Platform::current()),
    );
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .open_settings_at(app_core::settings_section::AI);
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Group, "OpenAI");
    harness.get_by_role_and_label(Role::Group, "Web search");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Stop all Orbs")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Skills")
            .is_none()
    );
}
