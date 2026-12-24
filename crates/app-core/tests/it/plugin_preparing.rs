//! Seam 1: plugins load, compile and install away from the window's
//! thread. A test's own thread stands for the window's: it calls the app
//! and polls it. Holding back finished work opens the time between a
//! compile and its result, for something to change in it.

use crate::support;
use app_core::{App, PluginAction, PluginRow, PluginSource};
use support::{
    Fixture,
    plugins::{self, HELLO_MANIFEST, HELLO_PAGE, PluginFolder, files_under},
    settle, wait_until,
};

/// Counts what this thread compiles, loads and starts.
fn slow_work() -> u64 {
    plugin_host::slow_work_on_this_thread()
}

fn hello(app: &App) -> Option<PluginRow> {
    app.plugins()
        .into_iter()
        .find(|row| row.id == "hello" && row.installed)
}

fn runs(app: &App) -> bool {
    hello(app).is_some_and(|row| row.running)
}

/// The version of the hello plugin that is installed.
fn version(app: &App) -> Option<String> {
    hello(app).and_then(|row| row.version)
}

fn library(fixture: &Fixture) -> std::path::PathBuf {
    fixture.app_data.path().join("plugins").join("library")
}

/// The entries of the plugin library, work folders included.
fn in_library(fixture: &Fixture) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(library(fixture))
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// The hello plugin's manifest as the version `version`, with the
/// capability `more` added when it names one.
fn hello_manifest(version: &str, more: Option<&str>) -> String {
    let manifest = HELLO_MANIFEST.replacen(
        &HELLO_MANIFEST
            .lines()
            .find(|line| line.starts_with("version ="))
            .unwrap()
            .to_owned(),
        &format!("version = \"{version}\""),
        1,
    );
    match more {
        Some(more) => format!("{manifest}\n[[capabilities]]\nname = \"{more}\"\n"),
        None => manifest,
    }
}

/// A build of the hello plugin with this version, in a folder of its own.
fn hello_build(version: &str) -> Option<PluginFolder> {
    plugins::built("hello_plugin").map(|component| {
        PluginFolder::new(
            &hello_manifest(version, None),
            "hello_plugin.wasm",
            &component,
        )
    })
}

/// Save a new build of the hello plugin and open the app again. A folder's
/// watcher reads it as it starts, so this waits for no file event, which
/// macOS delivers late on a busy machine.
fn reopen_on(
    app: App,
    fixture: &Fixture,
    folder: &PluginFolder,
    version: &str,
    more: Option<&str>,
) -> App {
    drop(app);
    let component = plugins::built("hello_plugin").unwrap();
    folder.replace_build(&component, &hello_manifest(version, more));
    fixture.app()
}

/// Poll until `done` holds, for work that a hold keeps from settling.
fn poll_until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let deadline =
        std::time::Instant::now() + app_core::patience(std::time::Duration::from_secs(120));
    while !done(app) {
        assert!(std::time::Instant::now() < deadline, "never: {what}");
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll();
    }
}

/// Wait until a build is written whole to its work folder, so what is held
/// back is finished.
fn wait_until_staged(app: &mut App, fixture: &Fixture) {
    poll_until(app, "a build is staged", |_| {
        in_library(fixture)
            .iter()
            .filter(|name| name.starts_with(".work-"))
            .any(|name| {
                files_under(&library(fixture).join(name))
                    .iter()
                    .any(|file| file.ends_with(".cwasm"))
            })
    });
}

#[test]
fn the_window_s_thread_compiles_loads_and_starts_no_plugin() {
    let Some(folder) = hello_build("1.0.0") else {
        return;
    };
    let shipped = tempfile::tempdir().unwrap();
    for (id, name) in [("tasks", "Tasks"), ("calendar", "Calendar")] {
        let Some(built) = plugins::built(&format!("{id}_plugin")) else {
            return;
        };
        let to = shipped.path().join(id);
        std::fs::create_dir_all(&to).unwrap();
        let manifest = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../plugins")
                .join(id)
                .join("plugin.toml"),
        )
        .unwrap();
        assert!(manifest.contains(name));
        std::fs::write(to.join("plugin.toml"), manifest).unwrap();
        std::fs::write(to.join(format!("{id}_plugin.wasm")), built).unwrap();
    }
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let before = slow_work();

    // The first launch, with the plugins inside the app.
    let held = app.hold_prepared_plugins_for_testing();
    app.set_shipped_plugins(shipped.path().to_owned());
    let tasks = app
        .plugins()
        .into_iter()
        .find(|row| row.id == "tasks")
        .unwrap();
    assert!(
        tasks.shipped && tasks.preparing && !tasks.installed,
        "{tasks:?}"
    );
    assert_eq!(tasks.name, "Tasks");
    drop(held);
    settle(&mut app);
    assert!(
        app.plugins()
            .iter()
            .any(|row| row.id == "tasks" && row.installed)
    );
    // Installing from a folder.
    plugins::install(&mut app, folder.path());
    assert_eq!(slow_work(), before, "an install");
    // Turning on, off and on again.
    for on in [true, false, true] {
        assert!(app.act_on_plugin("hello", PluginAction::SetEnabled(on)));
        settle(&mut app);
        assert_eq!(runs(&app), on);
    }
    assert_eq!(slow_work(), before, "a switch");
    // A new build that adds nothing.
    app = reopen_on(app, &fixture, &folder, "1.1.0", None);
    wait_until(&mut app, "the new build runs", |app| {
        version(app).as_deref() == Some("1.1.0") && runs(app)
    });
    assert_eq!(slow_work(), before, "an update");
    // One that asks for more, which you approve.
    app = reopen_on(app, &fixture, &folder, "1.2.0", Some("commands"));
    wait_until(&mut app, "the build waits for approval", |app| {
        hello(app).is_some_and(|row| !row.update.is_empty())
    });
    assert!(app.act_on_plugin("hello", PluginAction::ApproveUpdate));
    settle(&mut app);
    assert_eq!(version(&app).as_deref(), Some("1.2.0"));
    assert!(runs(&app));
    assert_eq!(slow_work(), before, "an approval");
    // A launch whose compiled code is gone, as after an update of Noura.
    drop(app);
    let folder = library(&fixture).join("hello");
    for file in files_under(&folder) {
        if file.ends_with(".cwasm") {
            std::fs::remove_file(folder.join(file)).unwrap();
        }
    }
    let app = fixture.app();
    assert!(runs(&app));
    assert_eq!(slow_work(), before, "a launch");
}

#[test]
fn the_window_goes_on_while_a_plugin_installs_and_its_row_shows_progress() {
    let Some(folder) = PluginFolder::hello() else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let held = app.hold_prepared_plugins_for_testing();

    app.review_plugin(PluginSource::Folder(folder.path().to_owned()));
    assert!(app.plugin_install().unwrap().reading);
    app.poll();
    drop(held);
    settle(&mut app);
    assert!(!app.plugin_install().unwrap().reading);

    let held = app.hold_prepared_plugins_for_testing();
    assert!(app.approve_plugin_install());
    wait_until_staged(&mut app, &fixture);
    assert!(app.plugin_install().unwrap().installing);
    assert!(!app.approve_plugin_install(), "one press installs once");
    assert!(hello(&app).is_none());
    drop(held);
    settle(&mut app);
    assert!(app.plugin_install().is_none());

    let held = app.hold_prepared_plugins_for_testing();
    assert!(app.act_on_plugin("hello", PluginAction::SetEnabled(true)));
    poll_until(&mut app, "its row shows progress", |app| {
        hello(app).is_some_and(|row| row.preparing)
    });
    assert!(!runs(&app));
    drop(held);
    settle(&mut app);
    let row = hello(&app).unwrap();
    assert!(row.running && !row.preparing, "{row:?}");
}

#[test]
fn the_build_you_approve_is_the_one_that_installs_whatever_its_folder_holds_since() {
    let Some(folder) = hello_build("1.0.0") else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let reviewed = std::fs::read(folder.path().join("hello_plugin.wasm")).unwrap();
    app.review_plugin(PluginSource::Folder(folder.path().to_owned()));
    settle(&mut app);

    let held = app.hold_prepared_plugins_for_testing();
    folder.write("hello_plugin.wasm", b"something else");
    assert!(app.approve_plugin_install());
    drop(held);
    settle(&mut app);

    assert_eq!(version(&app).as_deref(), Some("1.0.0"));
    let installed = library(&fixture).join("hello").join("component.wasm");
    assert_eq!(std::fs::read(installed).unwrap(), reviewed);
}

#[test]
fn a_plugin_turned_off_removed_or_left_behind_while_it_compiles_never_starts() {
    let Some(folder) = PluginFolder::hello() else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    plugins::install(&mut app, folder.path());

    // Another workspace, where the plugin is off, opens before it loads.
    let elsewhere = tempfile::tempdir().unwrap();
    let first = app.workspace().unwrap().root().to_owned();
    let held = app.hold_prepared_plugins_for_testing();
    assert!(app.act_on_plugin("hello", PluginAction::SetEnabled(true)));
    app.create_workspace(elsewhere.path().join("Other"));
    drop(held);
    settle(&mut app);
    assert_ne!(app.workspace().unwrap().root(), first);
    assert!(!runs(&app), "it started in the other workspace");
    app.open_folder(first.into());
    settle(&mut app);
    assert!(runs(&app), "it starts where it is on");

    for action in [PluginAction::SetEnabled(false), PluginAction::Uninstall] {
        let held = app.hold_prepared_plugins_for_testing();
        assert!(app.act_on_plugin("hello", PluginAction::SetEnabled(true)));
        assert!(app.act_on_plugin("hello", action.clone()));
        drop(held);
        settle(&mut app);
        assert!(!runs(&app), "{action:?}");
        assert!(app.plugin_frame().page(HELLO_PAGE).is_none(), "{action:?}");
    }
    assert!(hello(&app).is_none());
    assert_eq!(in_library(&fixture), Vec::<String>::new());
}

#[test]
fn a_plugin_removed_while_its_new_build_installs_stays_removed() {
    let Some(folder) = hello_build("1.0.0") else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "hello");
    app = reopen_on(app, &fixture, &folder, "1.1.0", Some("commands"));
    wait_until(&mut app, "the build waits for approval", |app| {
        hello(app).is_some_and(|row| !row.update.is_empty())
    });

    let held = app.hold_prepared_plugins_for_testing();
    assert!(app.act_on_plugin("hello", PluginAction::ApproveUpdate));
    wait_until_staged(&mut app, &fixture);
    let row = hello(&app).unwrap();
    assert!(row.preparing && row.running, "the old build runs: {row:?}");
    assert_eq!(row.version.as_deref(), Some("1.0.0"));
    assert!(app.act_on_plugin("hello", PluginAction::Uninstall));
    drop(held);
    settle(&mut app);

    assert!(hello(&app).is_none());
    poll_until(&mut app, "the build's folder goes", |_| {
        in_library(&fixture).is_empty()
    });
}

#[test]
fn a_build_you_decline_while_it_installs_never_replaces_the_one_that_runs() {
    let Some(folder) = hello_build("1.0.0") else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "hello");
    app = reopen_on(app, &fixture, &folder, "1.1.0", Some("commands"));
    wait_until(&mut app, "the build waits for approval", |app| {
        hello(app).is_some_and(|row| !row.update.is_empty())
    });

    let held = app.hold_prepared_plugins_for_testing();
    assert!(app.act_on_plugin("hello", PluginAction::ApproveUpdate));
    assert!(app.act_on_plugin("hello", PluginAction::DeclineUpdate));
    drop(held);
    settle(&mut app);

    let row = hello(&app).unwrap();
    assert_eq!(row.version.as_deref(), Some("1.0.0"));
    assert!(row.running && !row.preparing, "{row:?}");
    assert!(row.approved.iter().all(|line| line.name != "commands"));
}

#[test]
fn a_second_install_of_the_same_plugin_waits_for_the_first() {
    let (Some(first), Some(second)) = (hello_build("1.0.0"), hello_build("2.0.0")) else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let mut other = app.new_window().expect("a second window opens");
    for (window, folder) in [(&mut app, &first), (&mut other, &second)] {
        window.review_plugin(PluginSource::Folder(folder.path().to_owned()));
        settle(window);
    }

    let held = app.hold_prepared_plugins_for_testing();
    assert!(app.approve_plugin_install());
    assert!(!other.approve_plugin_install());
    let problem = other.plugin_install().unwrap().problem.clone().unwrap();
    assert!(problem.contains("already"), "{problem}");
    drop(held);
    settle(&mut other);
    settle(&mut app);

    assert_eq!(version(&app).as_deref(), Some("1.0.0"));
    assert!(app.plugin_install().is_none());
    assert_eq!(in_library(&fixture), ["hello"]);
}

#[test]
fn the_newest_of_two_builds_of_a_plugin_is_the_one_that_installs() {
    let Some(component) = plugins::built("hello_plugin") else {
        return;
    };
    // What two versions of the app ship.
    let shipping = |version: &str| {
        let shipped = tempfile::tempdir().unwrap();
        let folder = shipped.path().join("hello");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("plugin.toml"), hello_manifest(version, None)).unwrap();
        std::fs::write(folder.join("hello_plugin.wasm"), &component).unwrap();
        shipped
    };
    let (first, second) = (shipping("1.0.0"), shipping("1.1.0"));
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();

    let held = app.hold_prepared_plugins_for_testing();
    for (shipped, builds) in [(&first, 1), (&second, 2)] {
        app.set_shipped_plugins(shipped.path().to_owned());
        poll_until(&mut app, "the build is staged", |_| {
            in_library(&fixture)
                .iter()
                .filter(|name| name.starts_with(".work-"))
                .count()
                == builds
        });
    }
    assert!(!hello(&app).is_some_and(|row| row.installed));
    drop(held);
    settle(&mut app);

    assert_eq!(version(&app).as_deref(), Some("1.1.0"));
    poll_until(&mut app, "the older build's folder goes", |_| {
        in_library(&fixture) == ["hello"]
    });
}

#[test]
fn closing_the_install_dialog_or_the_app_midway_installs_nothing_and_leaves_nothing() {
    let Some(folder) = PluginFolder::hello() else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let approve = |app: &mut App| {
        app.review_plugin(PluginSource::Folder(folder.path().to_owned()));
        settle(app);
        let held = app.hold_prepared_plugins_for_testing();
        assert!(app.approve_plugin_install());
        wait_until_staged(app, &fixture);
        held
    };

    let held = approve(&mut app);
    app.cancel_plugin_install();
    drop(held);
    settle(&mut app);
    assert!(hello(&app).is_none());
    assert_eq!(in_library(&fixture), Vec::<String>::new());

    let held = approve(&mut app);
    drop(app);
    drop(held);
    support::wait(
        "the library is empty",
        || in_library(&fixture),
        Vec::is_empty,
    );
    let mut app = fixture.app();
    assert!(hello(&app).is_none());
    plugins::install_and_enable(&mut app, folder.path(), "hello");
    assert!(runs(&app));

    // Closing while an installed plugin loads.
    let held = app.hold_prepared_plugins_for_testing();
    assert!(app.act_on_plugin("hello", PluginAction::SetEnabled(false)));
    assert!(app.act_on_plugin("hello", PluginAction::SetEnabled(true)));
    drop(app);
    drop(held);
    assert!(runs(&fixture.app()));
}

#[cfg(unix)]
#[test]
fn a_build_that_fails_to_install_leaves_the_running_version_alone() {
    let Some(folder) = hello_build("1.0.0") else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "hello");
    app = reopen_on(app, &fixture, &folder, "1.1.0", Some("commands"));
    wait_until(&mut app, "the build waits for approval", |app| {
        hello(app).is_some_and(|row| !row.update.is_empty())
    });

    support::read_only(&library(&fixture), true);
    assert!(app.act_on_plugin("hello", PluginAction::ApproveUpdate));
    settle(&mut app);
    support::read_only(&library(&fixture), false);

    let row = hello(&app).unwrap();
    assert_eq!(row.version.as_deref(), Some("1.0.0"));
    assert!(row.running && row.problem.is_some(), "{row:?}");
    assert!(row.approved.iter().all(|line| line.name != "commands"));
    assert!(plugins::texts(&app, HELLO_PAGE).is_ok());
}
