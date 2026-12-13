//! Settings > Orbs through AccessKit: the Skills list names each skill in
//! `.agents/skills`, shows a changed one as Changed and an invalid one as
//! Invalid, turns a skill on with a switch named after it, and opens its
//! `SKILL.md` from its name.

use crate::support;

use app_core::Platform;
use egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{FakePicker, FakeSystem, create_workspace, harness_with, kit::Ui, settle};

fn open_orbs(harness: &mut Ui) {
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Dialog, "Settings")
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, "Orbs")
        .click();
    harness.run();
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
    create_workspace(app_data.path(), &root);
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
        broken.contains(&"SKILL.md has no description.".to_owned()),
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

    harness
        .get_by_role_and_label(Role::Switch, "pdf-forms")
        .click();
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
        .click();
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
    create_workspace(app_data.path(), &parent.path().join("Garden"));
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
