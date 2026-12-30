//! The dialog that creates a workspace or sets up a plain folder: nothing
//! reaches the disk before its last button, and then all of it does.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use app_core::{App, DEFAULT_PLUGINS, Layer, NewPlace, OnboardingStep, Platform, Screen};

use crate::support::{self, FakeSystem, Fixture, files_recursive, settle};

/// A computer Noura never ran on, with a home folder and Documents in it.
struct Fresh {
    app_data: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl Fresh {
    fn new() -> Self {
        let fresh = Self {
            app_data: tempfile::tempdir().unwrap(),
            home: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir(fresh.documents()).unwrap();
        fresh
    }

    fn documents(&self) -> PathBuf {
        self.home.path().join("Documents")
    }

    fn system(&self) -> Arc<FakeSystem> {
        let system = FakeSystem::on(Platform::MacOs);
        *system.home.lock().unwrap() = Some(self.home.path().to_owned());
        system
    }

    fn app(&self) -> App {
        let mut app = App::launch_with(self.app_data.path(), self.system());
        settle(&mut app);
        app
    }

    /// Every file and folder name in the home folder.
    fn names(&self) -> Vec<String> {
        fn walk(folder: &Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                found.push(path.to_str().unwrap().to_owned());
                if path.is_dir() {
                    walk(&path, found);
                }
            }
        }
        let mut found = Vec::new();
        walk(self.home.path(), &mut found);
        found
    }
}

fn step(app: &App) -> Option<OnboardingStep> {
    app.onboarding().map(app_core::Onboarding::step)
}

fn place(app: &mut App) -> NewPlace {
    settle_look(app);
    app.onboarding().unwrap().place().clone()
}

/// Wait for the last look at the disk, which only a press counts as busy.
fn settle_look(app: &mut App) {
    support::wait_until(app, "the folder check", |app| {
        !app.onboarding()
            .is_some_and(app_core::Onboarding::is_checking)
    });
}

fn enabled(root: &Path) -> Vec<String> {
    let bytes = std::fs::read(root.join(".noura/workspace.yaml")).unwrap();
    let manifest: local_core::WorkspaceManifest = serde_yaml_ng::from_slice(&bytes).unwrap();
    manifest.enabled_plugins
}

#[test]
fn a_new_workspace_starts_with_the_plugins_chosen_and_an_empty_note() {
    let fresh = Fresh::new();
    let mut app = fresh.app();
    assert_eq!(step(&app), Some(OnboardingStep::Start));

    app.start_new_workspace("My workspace");
    assert_eq!(place(&mut app), NewPlace::Free);
    let shown = Path::new("~").join("Documents").join("My workspace");
    assert_eq!(app.new_workspace_path(), shown.to_str().unwrap());
    app.name_new_workspace("Été 🌱");
    app.continue_onboarding();
    settle(&mut app);
    assert_eq!(step(&app), Some(OnboardingStep::Plugins));
    for id in DEFAULT_PLUGINS {
        assert!(app.onboarding().unwrap().has_plugin(id), "{id}");
    }
    for id in [
        "projects",
        "graph",
        "dictation",
        "transcription",
        "chat",
        "orbs",
    ] {
        assert!(!app.onboarding().unwrap().has_plugin(id), "{id}");
    }
    app.set_onboarding_plugin("calendar", false);
    app.set_onboarding_plugin("chat", true);
    assert_eq!(fresh.names(), [fresh.documents().to_str().unwrap()]);

    app.finish_onboarding();
    settle(&mut app);

    let root = fresh.documents().join("Été 🌱");
    assert_eq!(app.screen(), &Screen::Workspace);
    assert_eq!(step(&app), None);
    assert_eq!(app.workspace().unwrap().name(), "Été 🌱");
    assert_eq!(enabled(&root), ["chat", "tasks"]);
    let note = app.active_tab().unwrap().id();
    assert_eq!(app.note(note).unwrap().text(), "");
    assert_eq!(app.tree().unwrap().rows().len(), 1);
}

#[test]
fn a_new_workspace_with_every_plugin_off_starts_with_an_empty_note() {
    let fresh = Fresh::new();
    let mut app = fresh.app();
    app.start_new_workspace("Home");
    app.continue_onboarding();
    settle(&mut app);
    for id in DEFAULT_PLUGINS {
        app.set_onboarding_plugin(id, false);
    }
    app.finish_onboarding();
    settle(&mut app);

    assert_eq!(app.screen(), &Screen::Workspace);
    assert!(enabled(&fresh.documents().join("Home")).is_empty());
    assert!(support::document(&app).is_some());
}

#[test]
fn going_back_or_quitting_at_any_step_leaves_nothing() {
    for steps in 0..4 {
        let fresh = Fresh::new();
        let before = fresh.names();
        let mut app = fresh.app();
        if steps > 0 {
            app.start_new_workspace("Home");
        }
        if steps > 1 {
            app.continue_onboarding();
            settle(&mut app);
            app.set_onboarding_plugin("orbs", true);
        }
        if steps > 2 {
            app.back_in_onboarding();
            assert_eq!(step(&app), Some(OnboardingStep::Create));
            assert_eq!(app.onboarding().unwrap().name(), "Home");
            assert!(app.onboarding().unwrap().has_plugin("orbs"));
            app.back_in_onboarding();
            assert_eq!(step(&app), Some(OnboardingStep::Start));
        }
        drop(app);
        assert_eq!(fresh.names(), before, "after {steps} steps");
        assert_eq!(step(&fresh.app()), Some(OnboardingStep::Start));
    }
}

#[test]
fn a_plain_folder_keeps_its_files_and_shows_them() {
    let fresh = Fresh::new();
    let folder = fresh.documents().join("Recipes");
    support::write(&folder, "Bread.md", b"flour\n");
    support::write(&folder, "Soups/Leek.md", b"leeks\n");
    let before = files_recursive(&folder);
    let mut app = fresh.app();

    app.choose_folder(folder.clone());
    settle(&mut app);
    assert_eq!(step(&app), Some(OnboardingStep::Plugins));
    assert!(app.onboarding().unwrap().for_folder());
    assert_eq!(files_recursive(&folder), before);
    app.back_in_onboarding();
    assert_eq!(step(&app), Some(OnboardingStep::Start));
    assert_eq!(files_recursive(&folder), before);

    app.choose_folder(folder.clone());
    settle(&mut app);
    for id in DEFAULT_PLUGINS {
        app.set_onboarding_plugin(id, id == "tasks");
    }
    app.finish_onboarding();
    settle(&mut app);

    assert_eq!(support::rows(&app), ["Soups", "Bread"]);
    assert_eq!(support::document(&app), None);
    assert_eq!(enabled(&folder), ["tasks"]);
    let after: Vec<_> = files_recursive(&folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".noura"))
        .collect();
    assert_eq!(after, before);
}

#[test]
fn an_empty_folder_starts_with_a_note_too() {
    let fresh = Fresh::new();
    let folder = fresh.documents().join("Empty");
    std::fs::create_dir(&folder).unwrap();
    let mut app = fresh.app();
    app.choose_folder(folder);
    settle(&mut app);
    app.finish_onboarding();
    settle(&mut app);
    assert!(support::document(&app).is_some());
}

#[test]
fn a_workspace_opens_at_once_and_keeps_its_plugins() {
    let fixture = Fixture::new(&[("Plan.md", b"plan")]);
    let before = enabled(&fixture.root);
    let fresh = Fresh::new();
    let mut app = fresh.app();
    app.choose_folder(fixture.root.clone());
    settle(&mut app);
    assert_eq!(app.screen(), &Screen::Workspace);
    assert_eq!(support::rows(&app), ["Plan"]);
    assert_eq!(enabled(&fixture.root), before);
}

#[test]
fn a_taken_name_offers_the_folder_that_has_it() {
    let fresh = Fresh::new();
    support::write(&fresh.documents().join("Home"), "Plan.md", b"plan");
    let mut app = fresh.app();
    app.start_new_workspace("Home");
    assert_eq!(app.onboarding().unwrap().name(), "Home 2");
    app.name_new_workspace("Home");
    assert_eq!(place(&mut app), NewPlace::Taken);
    app.continue_onboarding();
    settle(&mut app);
    assert_eq!(step(&app), Some(OnboardingStep::Create));

    app.open_taken_folder();
    settle(&mut app);
    assert_eq!(step(&app), Some(OnboardingStep::Plugins));
    assert!(app.onboarding().unwrap().for_folder());
    assert!(!fresh.documents().join("Home/.noura").exists());
}

#[test]
fn a_name_taken_after_the_check_goes_back_to_it_and_touches_nothing() {
    let fresh = Fresh::new();
    let mut app = fresh.app();
    app.start_new_workspace("Home");
    app.continue_onboarding();
    settle(&mut app);
    support::write(&fresh.documents().join("Home"), "Other.md", b"x");

    app.finish_onboarding();
    settle(&mut app);

    assert_eq!(step(&app), Some(OnboardingStep::Create));
    assert_eq!(app.onboarding().unwrap().place(), &NewPlace::Taken);
    assert!(!fresh.documents().join("Home/.noura").exists());
}

#[test]
fn a_place_that_goes_away_says_so_and_works_once_it_is_back() {
    let fresh = Fresh::new();
    let drive = fresh.home.path().join("Drive");
    std::fs::create_dir(&drive).unwrap();
    let mut app = fresh.app();
    app.start_new_workspace("Home");
    app.place_new_workspace(drive.clone());
    app.continue_onboarding();
    settle(&mut app);
    std::fs::remove_dir(&drive).unwrap();

    app.finish_onboarding();
    settle(&mut app);

    assert_eq!(step(&app), Some(OnboardingStep::Plugins));
    assert!(app.onboarding().unwrap().problem().is_some());
    assert!(!drive.exists(), "Noura made the drive's folder itself");

    app.back_in_onboarding();
    app.continue_onboarding();
    settle(&mut app);
    let place = app.onboarding().unwrap().place().clone();
    assert!(
        matches!(&place, NewPlace::Refused(why) if why.contains("Connect its drive")),
        "{place:?}"
    );

    std::fs::create_dir(&drive).unwrap();
    app.continue_onboarding();
    settle(&mut app);
    app.finish_onboarding();
    settle(&mut app);
    assert!(drive.join("Home/.noura/workspace.yaml").is_file());
}

#[cfg(unix)]
#[test]
fn a_read_only_folder_is_refused_with_nothing_written() {
    let fresh = Fresh::new();
    let folder = fresh.documents().join("Archive");
    support::write(&folder, "Old.md", b"old");
    support::read_only(&folder, true);
    let mut app = fresh.app();
    if std::fs::write(folder.join("try"), b"").is_ok() {
        return; // An administrator may write anywhere.
    }

    app.choose_folder(folder.clone());
    settle(&mut app);
    assert_eq!(step(&app), Some(OnboardingStep::Start));
    assert!(app.notice().unwrap().message.contains("can't save"));

    app.start_new_workspace("Home");
    app.place_new_workspace(folder.clone());
    assert!(matches!(place(&mut app), NewPlace::Refused(_)));

    // The folder locks between the check and the last button.
    support::read_only(&folder, false);
    app.continue_onboarding();
    settle(&mut app);
    support::read_only(&folder, true);
    app.finish_onboarding();
    settle(&mut app);
    assert!(app.onboarding().unwrap().problem().is_some());
    support::read_only(&folder, false);
    assert_eq!(files_recursive(&folder).len(), 1);
    assert!(!folder.join("Home").exists());
}

#[test]
fn a_name_that_cannot_be_a_folder_never_reaches_the_plugins() {
    let fresh = Fresh::new();
    let mut app = fresh.app();
    app.start_new_workspace("Home");
    for name in ["", "../Home", "a/b", "CON", "."] {
        app.name_new_workspace(name);
        app.continue_onboarding();
        settle(&mut app);
        assert_eq!(step(&app), Some(OnboardingStep::Create), "{name}");
    }
}

#[test]
fn over_an_open_workspace_escape_walks_back_and_the_workspace_stays() {
    let fixture = Fixture::new(&[("Plan.md", b"plan")]);
    let mut app = fixture.app();
    assert!(app.onboarding().is_none());
    let place = tempfile::tempdir().unwrap();

    app.start_new_workspace("Second");
    app.place_new_workspace(place.path().to_owned());
    app.continue_onboarding();
    settle(&mut app);
    assert_eq!(app.layers(), [Layer::NewWorkspace]);
    assert_eq!(app.escape(), Some(Layer::NewWorkspace));
    assert_eq!(step(&app), Some(OnboardingStep::Create));
    app.escape();
    assert!(app.onboarding().is_none());
    assert_eq!(app.workspace().unwrap().name(), "Garden");

    app.start_new_workspace("Second");
    app.place_new_workspace(place.path().to_owned());
    app.continue_onboarding();
    settle(&mut app);
    app.finish_onboarding();
    settle(&mut app);
    assert_eq!(app.workspace().unwrap().name(), "Second");
    assert!(app.onboarding().is_none());
}

#[test]
fn someone_with_a_workspace_never_sees_the_dialog() {
    let fixture = Fixture::new(&[]);
    let mut app = App::launch(fixture.app_data.path());
    while app.is_busy() {
        assert!(app.onboarding().is_none());
        app.poll();
    }
    assert_eq!(app.screen(), &Screen::Workspace);
    assert!(app.onboarding().is_none());
}

#[test]
fn a_new_workspace_created_in_french_spanish_and_english_uses_localized_starter_names() {
    for (choice, workspace_name, initial_note, created_folder) in [
        (
            app_core::LanguageChoice::Fr,
            "Mon espace",
            "Sans titre.md",
            "Sans titre",
        ),
        (
            app_core::LanguageChoice::Es,
            "Mi espacio",
            "Sin título.md",
            "Sin título",
        ),
        (
            app_core::LanguageChoice::En,
            "My workspace",
            "Untitled.md",
            "Untitled",
        ),
    ] {
        let fresh = Fresh::new();
        let mut app = fresh.app();
        app.set_language(choice);
        app.start_new_workspace(workspace_name);
        app.continue_onboarding();
        settle(&mut app);
        app.finish_onboarding();
        settle(&mut app);

        let root = fresh.documents().join(workspace_name);
        assert!(root.join(initial_note).is_file(), "{choice:?}: {root:?}");

        app.new_folder(Some(""));
        assert!(root.join(created_folder).is_dir(), "{choice:?}: {root:?}");
    }
}
