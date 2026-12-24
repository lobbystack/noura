//! Seam 1: what plugins list after you add, update or remove one, or
//! switch one of its permissions, while no file in the workspace changes.
//! Plugins keep what they read until something changes, so each of these
//! has to count as a change, for the plugin itself and for the ones that
//! show what it lists.

use crate::support;
use app_core::fake_github::{Entry, FakeGitHub, archive};
use app_core::{App, Grant, PluginAction, PluginSource};
use support::{
    Fixture,
    plugins::{self, PluginFolder},
    projects::{self, with_projects},
    settle,
    tasks::{self, A, B, H, find, labels, project_file, task_file, with_tasks},
};

/// The app with Tasks and Projects on, two tasks in Garden, all of them
/// listed on the Tasks page, and Garden's board on the Projects page.
fn opened() -> Option<(Fixture, App, [PluginFolder; 2])> {
    let task = |suffix| {
        task_file(
            suffix,
            "status: todo\npriority: medium\nproject: '[[Garden]]'\n",
            "2026-10-01T10:00:00Z",
        )
    };
    let fixture = Fixture::new(&[
        ("projects/Garden/Garden.md", &project_file(H)),
        ("tasks/Water.md", &task(A)),
        ("tasks/Weed.md", &task(B)),
    ]);
    let mut app = fixture.app();
    let folders = [with_tasks(&mut app)?, with_projects(&mut app)?];
    tasks::choose(&mut app, "views", "view:all");
    settle(&mut app);
    assert_eq!(listed(&app), ["Water", "Weed"]);
    assert_eq!(cards(&app), ["Water", "Weed"]);
    Some((fixture, app, folders))
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

/// The tasks on the Tasks page, by name.
fn listed(app: &App) -> Vec<String> {
    sorted(labels(app))
}

/// The tasks on Garden's board, by name.
fn cards(app: &App) -> Vec<String> {
    let columns = projects::board(app).into_iter();
    sorted(columns.flat_map(|(_, _, cards)| cards).collect())
}

fn act(app: &mut App, action: PluginAction) {
    assert!(app.act_on_plugin("tasks", action));
    settle(app);
}

#[test]
fn switching_off_a_permission_shows_no_list_from_before_and_switching_it_on_lists_again() {
    let Some((_fixture, mut app, _folders)) = opened() else {
        return;
    };
    let types = Grant::Capability("object-types".into());
    act(&mut app, PluginAction::Revoke(types.clone()));
    assert_eq!(listed(&app), Vec::<String>::new());
    let page = tasks::page(&app);
    assert!(find(page.root(), "problem").is_some(), "{page:?}");
    assert_eq!(cards(&app), Vec::<String>::new());

    act(&mut app, PluginAction::Allow(types));
    assert_eq!(listed(&app), ["Water", "Weed"]);
    assert_eq!(cards(&app), ["Water", "Weed"]);

    // Without the files, Tasks can't tell which projects there are.
    let files = Grant::Capability("workspace-read".into());
    let has_projects = |app: &App| {
        let shown = format!("{:?}", app.plugin_frame().sidebar(tasks::PAGE));
        shown.contains("Garden")
    };
    assert!(has_projects(&app));
    act(&mut app, PluginAction::Revoke(files.clone()));
    assert!(!has_projects(&app));
    act(&mut app, PluginAction::Allow(files));
    assert!(has_projects(&app));
}

#[test]
fn removing_a_plugin_takes_its_lists_off_the_others_and_adding_it_brings_them_back() {
    let Some((_fixture, mut app, [tasks, _projects])) = opened() else {
        return;
    };
    act(&mut app, PluginAction::Uninstall);
    assert!(app.plugin_frame().page(tasks::PAGE).is_none());
    assert_eq!(cards(&app), Vec::<String>::new());
    let page = projects::page(&app);
    assert!(find(page.root(), "board-off").is_some(), "{page:?}");

    plugins::install(&mut app, tasks.path());
    assert_eq!(cards(&app), ["Water", "Weed"]);
    tasks::choose(&mut app, "views", "view:all");
    assert_eq!(listed(&app), ["Water", "Weed"]);
}

/// A new build that may no longer add its object types lists no tasks, and
/// the next one, which you allow to, lists them again.
#[test]
fn an_updated_plugin_lists_what_the_new_build_may_read() {
    let Some((_fixture, mut app, _folders)) = opened() else {
        return;
    };
    let component = plugins::built("tasks_plugin").expect("Tasks is built");
    let github = FakeGitHub::new();
    app.set_plugin_release_transport(github.clone());
    let publish = |version: &str, manifest: &str| {
        let old = "\nversion = \"0.1.0\"";
        assert!(manifest.contains(old));
        let manifest = manifest.replacen(old, &format!("\nversion = \"{version}\""), 1);
        let files = [
            Entry::File("plugin.toml", manifest.as_bytes()),
            Entry::File("tasks_plugin.wasm", &component),
        ];
        github.publish_archive("maker/tasks", &format!("v{version}"), archive(&files));
    };
    let without = tasks::MANIFEST.replace("[[capabilities]]\nname = \"object-types\"\n", "");
    assert_ne!(without, tasks::MANIFEST);

    // From a folder to a release, so updates come when the test asks.
    act(&mut app, PluginAction::Uninstall);
    publish("0.1.1", tasks::MANIFEST);
    let release = "https://github.com/maker/tasks/releases/tag/v0.1.1";
    app.review_plugin(PluginSource::Release(release.to_owned()));
    settle(&mut app);
    assert!(app.approve_plugin_install());
    settle(&mut app);
    tasks::choose(&mut app, "views", "view:all");
    assert_eq!(listed(&app), ["Water", "Weed"]);
    assert_eq!(cards(&app), ["Water", "Weed"]);

    let update = |app: &mut App| {
        act(app, PluginAction::CheckForUpdate);
        act(app, PluginAction::ApproveUpdate);
    };
    publish("0.2.0", &without);
    update(&mut app);
    assert_eq!(listed(&app), Vec::<String>::new());
    let page = tasks::page(&app);
    assert!(find(page.root(), "problem").is_some(), "{page:?}");
    assert_eq!(cards(&app), Vec::<String>::new());

    publish("0.3.0", tasks::MANIFEST);
    update(&mut app);
    tasks::choose(&mut app, "views", "view:all");
    assert_eq!(listed(&app), ["Water", "Weed"]);
    assert_eq!(cards(&app), ["Water", "Weed"]);
}
