//! Seam 1: the plugins Noura makes and doesn't carry inside the app.
//! Their files come from a stand-in for GitHub's servers, through the web
//! access boundary, into real app data and workspace folders.

use crate::support::{self, Fixture, plugins, settle};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use app_core::fake_github::{Entry, FakeGitHub, archive};
use app_core::{
    App, DOWNLOADED_PLUGINS, DownloadProblem, Grant, PendingUpdate, PinnedArchive, PluginAction,
    PluginDownload, PluginDownloads, PluginRow, UpdateError, UpdateSource, UpdateStatus,
    check_downloaded_plugins,
};

const NOURA: &str = "lobbystack/noura";
const DRAWS: [&str; 2] = ["name = \"workspace-read\"", "name = \"views\""];

/// The archive of the plugin `id` at `version`, around a test plugin that
/// adds one page. `None` when it isn't built.
fn file(id: &str, version: &str, capabilities: &[&str]) -> Option<Vec<u8>> {
    let component = plugins::built("hello_plugin")?;
    let manifest = plugins::manifest(id, "plugin.wasm", capabilities).replace(
        "version = \"0.1.0\"\ninterface",
        &format!("version = \"{version}\"\ninterface"),
    );
    Some(archive(&[
        Entry::File("plugin.toml", manifest.as_bytes()),
        Entry::File("plugin.wasm", &component),
    ]))
}

fn publish(github: &FakeGitHub, noura: &str, files: &[(&str, &[u8])]) {
    github.publish(
        NOURA,
        &format!("v{noura}"),
        files
            .iter()
            .map(|(id, bytes)| (PinnedArchive::file_name(id), bytes.to_vec()))
            .collect(),
    );
}

/// What Noura `noura` carries: the hashes of `files`.
fn pins(noura: &str, files: &[(&str, &[u8])]) -> PluginDownloads {
    let files = files
        .iter()
        .map(|(id, bytes)| PinnedArchive::of(id, bytes))
        .collect();
    PluginDownloads::new(noura, files, None).unwrap()
}

/// Noura with `downloads`, as the desktop launches it. The workspace opens
/// after.
fn launch(app_data: &Path, github: &Arc<FakeGitHub>, downloads: PluginDownloads) -> App {
    let mut app = App::launch(app_data);
    app.set_plugin_release_transport(github.clone());
    app.set_plugin_downloads(downloads);
    app
}

fn open(app: &mut App, root: &Path) {
    app.open_folder(root.to_owned());
    settle(app);
}

/// A workspace with only Tasks on.
fn workspace(number: u8) -> Fixture {
    let manifest = format!(
        "id: workspace_01majdkyt05ke2dzcb7h9ck03{number}\nformat_version: 1\n\
         created: 2026-01-01T00:00:00Z\nupdated: 2026-01-01T00:00:00Z\n\
         enabled_plugins:\n- tasks\nignore: []\n"
    );
    Fixture::new(&[
        (".noura/workspace.yaml", manifest.as_bytes()),
        ("Plan.md", b"# Plan\n"),
    ])
}

fn row(app: &App, id: &str) -> PluginRow {
    app.plugins()
        .into_iter()
        .find(|row| row.id == id)
        .unwrap_or_else(|| panic!("{id} has a row"))
}

fn pages(app: &App) -> Vec<String> {
    app.rail()
        .iter()
        .filter(|page| app.is_plugin_page(&page.id))
        .map(|page| page.id.clone())
        .collect()
}

fn enabled(root: &Path) -> bool {
    let manifest = std::fs::read_to_string(root.join(".noura/workspace.yaml")).unwrap();
    manifest.contains("projects")
}

/// The files of the plugin library, work in progress included.
fn library(app_data: &Path) -> Vec<String> {
    let library = app_data.join("plugins/library");
    if library.exists() {
        plugins::files_under(&library)
    } else {
        Vec::new()
    }
}

struct Setup {
    fixture: Fixture,
    data: tempfile::TempDir,
    github: Arc<FakeGitHub>,
    projects: Vec<u8>,
}

impl Setup {
    fn new() -> Option<Self> {
        let github = FakeGitHub::new();
        let projects = file("projects", "1.0.0", &DRAWS)?;
        publish(&github, "1.0.0", &[("projects", &projects)]);
        Some(Self {
            fixture: workspace(1),
            data: tempfile::tempdir().unwrap(),
            github,
            projects,
        })
    }

    fn root(&self) -> PathBuf {
        self.fixture.root.clone()
    }

    fn pins(&self) -> PluginDownloads {
        pins("1.0.0", &[("projects", &self.projects)])
    }

    fn app(&self) -> App {
        let mut app = launch(self.data.path(), &self.github, self.pins());
        open(&mut app, &self.root());
        app
    }
}

#[test]
fn a_plugin_downloads_and_runs_from_one_press_and_then_needs_no_internet() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    let offered = row(&app, "projects");
    assert!(!offered.installed && !offered.enabled, "{offered:?}");
    assert_eq!(offered.name, "Projects");
    assert_eq!(offered.download, Some(PluginDownload::Idle));
    // Nobody asked for anything yet.
    assert_eq!(setup.github.requests(), Vec::<String>::new());
    assert_eq!(pages(&app), Vec::<String>::new());

    setup.github.hold_downloads(true);
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    let total = setup.projects.len() as u64;
    let half = PluginDownload::Running {
        received: total / 2,
        total,
    };
    support::wait_until(&mut app, "half of it arrives", |app| {
        row(app, "projects").download == Some(half.clone())
    });
    assert!(app.is_plugin_work_pending());
    // Nothing reaches the library before the whole file matched.
    assert_eq!(library(setup.data.path()), Vec::<String>::new());
    setup.github.hold_downloads(false);
    settle(&mut app);

    let added = row(&app, "projects");
    assert!(
        added.installed && added.enabled && added.running,
        "{added:?}"
    );
    assert!(added.shipped && added.folder.is_none(), "{added:?}");
    assert_eq!(added.approved.len(), 2, "it installs approved");
    assert_eq!(pages(&app).len(), 1);
    assert_eq!(
        setup.github.requests()[0],
        "https://github.com/lobbystack/noura/releases/download/v1.0.0/projects.noura-plugin.zip"
    );

    drop(app);
    setup.github.set_offline(true);
    let asked = setup.github.lookups().len();
    let app = setup.app();
    assert_eq!(pages(&app).len(), 1);
    assert_eq!(setup.github.lookups().len(), asked, "it asks nobody again");
}

#[test]
fn a_file_with_another_hash_never_installs() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    setup.github.tamper_with_downloads();
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    let refused = row(&app, "projects");
    assert!(!refused.installed, "{refused:?}");
    assert_eq!(
        refused.download,
        Some(PluginDownload::Failed(DownloadProblem::WrongFile))
    );
    assert_eq!(library(setup.data.path()), Vec::<String>::new());
}

#[test]
fn a_file_larger_than_the_app_says_never_installs() {
    let Some(setup) = Setup::new() else { return };
    let mut app = launch(
        setup.data.path(),
        &setup.github,
        pins("1.0.0", &[("projects", &setup.projects[..100])]),
    );
    open(&mut app, &setup.root());
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    let refused = row(&app, "projects");
    assert!(!refused.installed, "{refused:?}");
    assert!(matches!(refused.download, Some(PluginDownload::Failed(_))));
    assert_eq!(library(setup.data.path()), Vec::<String>::new());
}

#[test]
fn a_cut_off_download_leaves_nothing_and_a_second_try_finishes_it() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    setup.github.cut_downloads(Some(1000));
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    assert_eq!(
        row(&app, "projects").download,
        Some(PluginDownload::Failed(DownloadProblem::Unreachable))
    );
    assert_eq!(library(setup.data.path()), Vec::<String>::new());
    // Noura tries again by itself later.
    assert!(app.next_plugin_retry().unwrap() > Instant::now());

    setup.github.cut_downloads(None);
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    assert!(row(&app, "projects").running);
}

#[test]
fn a_choice_made_offline_is_finished_at_a_later_launch() {
    let Some(setup) = Setup::new() else { return };
    setup.github.set_offline(true);
    let mut app = setup.app();
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    let waiting = row(&app, "projects");
    assert!(waiting.enabled && !waiting.installed, "{waiting:?}");
    assert_eq!(
        waiting.download,
        Some(PluginDownload::Failed(DownloadProblem::Unreachable))
    );
    drop(app);

    setup.github.set_offline(false);
    let app = setup.app();
    assert!(row(&app, "projects").running);
}

#[test]
fn removing_it_keeps_your_files_and_it_stays_away_until_you_add_it_again() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    let files = setup.fixture.snapshot();
    assert!(app.act_on_plugin("projects", PluginAction::Uninstall));
    settle(&mut app);
    assert_eq!(setup.fixture.snapshot(), files);
    assert_eq!(library(setup.data.path()), Vec::<String>::new());
    assert_eq!(pages(&app), Vec::<String>::new());
    let removed = row(&app, "projects");
    assert!(!removed.installed && removed.enabled, "{removed:?}");
    assert_eq!(removed.download, Some(PluginDownload::Idle));

    // The workspace still has it on for your other computers. This one
    // leaves it alone.
    drop(app);
    let asked = setup.github.requests().len();
    let mut app = setup.app();
    assert!(!row(&app, "projects").installed);
    assert_eq!(setup.github.requests().len(), asked);

    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    assert!(row(&app, "projects").running);
}

#[test]
fn a_download_you_give_up_installs_nothing_and_is_not_tried_again() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    setup.github.hold_downloads(true);
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    assert!(app.act_on_plugin("projects", PluginAction::Uninstall));
    setup.github.hold_downloads(false);
    settle(&mut app);
    std::thread::sleep(std::time::Duration::from_millis(500));
    settle(&mut app);
    assert!(!row(&app, "projects").installed);
    drop(app);
    let app = setup.app();
    assert!(!row(&app, "projects").installed);
}

#[test]
fn one_download_serves_every_workspace_on_this_computer() {
    let Some(setup) = Setup::new() else { return };
    let other = workspace(2);
    let mut app = setup.app();
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    let asked = setup.github.requests().len();

    open(&mut app, &other.root);
    let there = row(&app, "projects");
    assert!(
        there.installed && !there.enabled && !there.running,
        "{there:?}"
    );
    assert!(app.act_on_plugin("projects", PluginAction::SetEnabled(true)));
    settle(&mut app);
    assert!(row(&app, "projects").running);
    assert_eq!(setup.github.requests().len(), asked);
}

#[test]
fn a_workspace_from_your_other_computer_brings_the_plugin_it_has_on() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    assert!(enabled(&setup.root()));
    drop(app);

    let second = tempfile::tempdir().unwrap();
    let mut app = launch(second.path(), &setup.github, setup.pins());
    open(&mut app, &setup.root());
    assert!(row(&app, "projects").running);
}

#[test]
fn a_plugin_noura_does_not_make_never_downloads_because_a_workspace_lists_it() {
    let Some(setup) = Setup::new() else { return };
    let stranger = file("stranger", "1.0.0", &DRAWS).unwrap();
    publish(&setup.github, "1.0.0", &[("stranger", &stranger)]);
    let mut app = setup.app();
    assert!(app.act_on_plugin("stranger", PluginAction::SetEnabled(true)));
    drop(app);
    let mut app = launch(
        setup.data.path(),
        &setup.github,
        pins("1.0.0", &[("stranger", &stranger)]),
    );
    open(&mut app, &setup.root());
    let unknown = row(&app, "stranger");
    assert!(
        !unknown.installed && unknown.download.is_none(),
        "{unknown:?}"
    );
    assert_eq!(setup.github.requests(), Vec::<String>::new());
}

/// After an update, the earlier build runs offline, and the matching one
/// takes its place once GitHub answers.
#[test]
fn an_update_keeps_the_earlier_build_running_until_the_new_one_is_in() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    let views = Grant::Capability("views".into());
    let read = Grant::Capability("workspace-read".into());
    assert!(app.act_on_plugin("projects", PluginAction::Revoke(read.clone())));
    drop(app);

    let newer = file(
        "projects",
        "2.0.0",
        &[DRAWS[0], DRAWS[1], "name = \"commands\""],
    )
    .unwrap();
    let after = pins("2.0.0", &[("projects", &newer)]);
    setup.github.set_offline(true);
    let mut app = launch(setup.data.path(), &setup.github, after.clone());
    open(&mut app, &setup.root());
    let earlier = row(&app, "projects");
    assert!(earlier.running && earlier.problem.is_none(), "{earlier:?}");
    assert_eq!(earlier.version.as_deref(), Some("1.0.0"));
    assert_eq!(pages(&app).len(), 1);
    drop(app);

    publish(&setup.github, "2.0.0", &[("projects", &newer)]);
    setup.github.set_offline(false);
    let mut app = launch(setup.data.path(), &setup.github, after);
    open(&mut app, &setup.root());
    support::wait_until(&mut app, "the new build runs", |app| {
        row(app, "projects").version.as_deref() == Some("2.0.0")
    });
    let updated = row(&app, "projects");
    assert!(updated.running, "{updated:?}");
    // What the new build adds is approved, and what you revoked stays so.
    let grants: Vec<&Grant> = updated.approved.iter().map(|line| &line.grant).collect();
    assert!(grants.contains(&&views), "{grants:?}");
    assert!(
        grants.contains(&&Grant::Capability("commands".into())),
        "{grants:?}"
    );
    assert_eq!(updated.revoked.len(), 1);
    assert_eq!(updated.revoked[0].grant, read);
}

#[test]
fn a_release_that_left_a_plugin_as_it_was_downloads_nothing() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    drop(app);
    let asked = setup.github.requests().len();
    let mut app = launch(
        setup.data.path(),
        &setup.github,
        pins("1.0.1", &[("projects", &setup.projects)]),
    );
    open(&mut app, &setup.root());
    assert!(row(&app, "projects").running);
    assert_eq!(setup.github.requests().len(), asked);
}

/// A release that downloads at once.
struct Update(&'static str);

impl PendingUpdate for Update {
    fn version(&self) -> &str {
        self.0
    }
    fn notes(&self) -> Option<&str> {
        None
    }
    fn download(&mut self) -> Result<(), UpdateError> {
        Ok(())
    }
    fn install(&mut self) -> Result<(), UpdateError> {
        Ok(())
    }
}

struct Feed(Mutex<Option<Update>>);

impl UpdateSource for Feed {
    fn check(&self) -> Result<Option<Box<dyn PendingUpdate>>, UpdateError> {
        let update = self.0.lock().unwrap().take();
        Ok(update.map(|update| Box::new(update) as Box<dyn PendingUpdate>))
    }
    fn restart(&self) -> Result<(), UpdateError> {
        Ok(())
    }
}

/// Check for updates, and wait until Noura offers `version`.
fn update_to(app: &mut App, version: &'static str) {
    let feed = Arc::new(Feed(Mutex::new(Some(Update(version)))));
    app.enable_updates("1.0.0", feed, Instant::now());
    app.check_for_updates();
    support::wait_until(app, "the update is ready", |app| {
        matches!(app.updates().status(), UpdateStatus::Ready { .. })
    });
}

#[test]
fn the_updater_brings_the_next_version_s_plugins_before_it_restarts() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    let newer = file("projects", "2.0.0", &DRAWS).unwrap();
    publish(&setup.github, "2.0.0", &[("projects", &newer)]);
    update_to(&mut app, "2.0.0");
    // This version goes on with its own build.
    assert_eq!(row(&app, "projects").version.as_deref(), Some("1.0.0"));
    drop(app);

    setup.github.set_offline(true);
    let mut app = launch(
        setup.data.path(),
        &setup.github,
        pins("2.0.0", &[("projects", &newer)]),
    );
    open(&mut app, &setup.root());
    support::wait_until(&mut app, "the new build runs", |app| {
        row(app, "projects").version.as_deref() == Some("2.0.0")
    });
    assert!(row(&app, "projects").running);
    let left = plugins::files_under(&setup.data.path().join("plugins/downloads"));
    assert_eq!(left, Vec::<String>::new());
}

#[test]
fn a_file_the_updater_left_that_does_not_match_is_not_used() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    let newer = file("projects", "2.0.0", &DRAWS).unwrap();
    publish(&setup.github, "2.0.0", &[("projects", &newer)]);
    setup.github.tamper_with_downloads();
    update_to(&mut app, "2.0.0");
    drop(app);

    setup.github.set_offline(true);
    let mut app = launch(
        setup.data.path(),
        &setup.github,
        pins("2.0.0", &[("projects", &newer)]),
    );
    open(&mut app, &setup.root());
    let kept = row(&app, "projects");
    assert_eq!(kept.version.as_deref(), Some("1.0.0"));
    assert!(kept.running, "{kept:?}");
}

/// Each plugin Noura offers, as the release carries it.
#[test]
fn every_plugin_noura_downloads_installs_and_starts() {
    let folder = tempfile::tempdir().unwrap();
    let Some(files) = plugins::first_party_archives() else {
        return;
    };
    for (id, bytes) in &files {
        std::fs::write(folder.path().join(PinnedArchive::file_name(id)), bytes).unwrap();
    }
    let named: Vec<(&str, &[u8])> = files.iter().map(|(id, bytes)| (*id, &bytes[..])).collect();
    let all = pins("1.0.0", &named);
    assert_eq!(check_downloaded_plugins(&all, Some(folder.path())), []);

    let github = FakeGitHub::new();
    publish(&github, "1.0.0", &named);
    let data = tempfile::tempdir().unwrap();
    let fixture = workspace(3);
    let mut app = launch(data.path(), &github, all.clone());
    open(&mut app, &fixture.root);
    for (id, name) in DOWNLOADED_PLUGINS {
        assert_eq!(row(&app, id).name, name);
        assert!(app.act_on_plugin(id, PluginAction::Add), "{id}");
    }
    settle(&mut app);
    for (id, _) in DOWNLOADED_PLUGINS {
        let row = row(&app, id);
        assert!(row.running && row.problem.is_none(), "{row:?}");
    }

    // A release that carries another file, or none, doesn't pass.
    std::fs::write(
        folder.path().join(PinnedArchive::file_name("chat")),
        b"other",
    )
    .unwrap();
    std::fs::remove_file(folder.path().join(PinnedArchive::file_name("orbs"))).unwrap();
    let names = |problems: Vec<app_core::ShippedProblem>| -> Vec<&str> {
        problems.iter().map(|problem| problem.name).collect()
    };
    assert_eq!(
        names(check_downloaded_plugins(&all, Some(folder.path()))),
        ["Chat", "Orbs"]
    );
    let some = pins("1.0.0", &named[..4]);
    assert_eq!(
        names(check_downloaded_plugins(&some, None)),
        ["Projects", "Transcription"]
    );
}

/// A folder nobody may write to stands in for a full disk: both refuse
/// the write.
#[cfg(unix)]
#[test]
fn a_disk_that_takes_nothing_says_so_and_a_later_try_works() {
    let Some(setup) = Setup::new() else { return };
    let mut app = setup.app();
    let library = setup.data.path().join("plugins/library");
    std::fs::create_dir_all(&library).unwrap();
    support::read_only(&library, true);
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    let failed = row(&app, "projects");
    support::read_only(&library, false);
    assert_eq!(
        failed.download,
        Some(PluginDownload::Failed(DownloadProblem::NotSaved))
    );
    assert!(!failed.installed);
    assert_eq!(plugins::files_under(&library), Vec::<String>::new());

    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    assert!(row(&app, "projects").running);
}

/// Before 0.8.0 every plugin came inside the app, which an update replaces.
/// The library in the app data folder keeps its builds, and the records
/// still name the folder that is gone.
#[test]
fn plugins_from_0_7_1_keep_running_offline_and_update_later() {
    let Some(setup) = Setup::new() else { return };
    let bundle = tempfile::tempdir().unwrap();
    let earlier = plugins::folder_for("hello_plugin", "projects", &DRAWS).unwrap();
    let shipped = bundle.path().join("plugins/projects");
    std::fs::create_dir_all(&shipped).unwrap();
    for name in ["plugin.toml", "plugin.wasm"] {
        std::fs::copy(earlier.path().join(name), shipped.join(name)).unwrap();
    }
    let mut app = App::launch(setup.data.path());
    app.set_shipped_plugins(bundle.path().join("plugins"));
    open(&mut app, &setup.root());
    assert!(app.act_on_plugin("projects", PluginAction::SetEnabled(true)));
    settle(&mut app);
    assert!(row(&app, "projects").running);
    drop(app);
    // 0.7.1 wrote no archive hash, and named its own folder.
    let records =
        std::fs::read_to_string(setup.data.path().join("plugins/installed.json")).unwrap();
    assert!(!records.contains("\"archive\""), "{records}");
    drop(bundle);

    setup.github.set_offline(true);
    let mut app = setup.app();
    let kept = row(&app, "projects");
    assert!(kept.running && kept.shipped, "{kept:?}");
    assert_eq!(
        (kept.version.as_deref(), &kept.folder),
        (Some("0.1.0"), &None)
    );
    assert_eq!(pages(&app).len(), 1);

    setup.github.set_offline(false);
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    let updated = row(&app, "projects");
    assert!(updated.running, "{updated:?}");
    assert_eq!(updated.version.as_deref(), Some("1.0.0"));
}

/// The welcome dialog never waits for a download. What you chose there
/// arrives after the workspace opened, or says once that it didn't.
#[test]
fn plugins_chosen_in_the_welcome_dialog_arrive_after_the_workspace_opens() {
    let Some(setup) = Setup::new() else { return };
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("Plan.md"), "# Plan\n").unwrap();
    setup.github.set_offline(true);
    let mut app = launch(setup.data.path(), &setup.github, setup.pins());
    app.choose_folder(folder.path().to_owned());
    settle(&mut app);
    app.set_onboarding_plugin("projects", true);
    app.finish_onboarding();
    settle(&mut app);
    assert!(app.workspace().is_some());
    let notice = app.notice().expect("it says what didn't arrive");
    assert_eq!(notice.title, "Couldn't download Projects");
    assert_eq!(notice.message, "Try again in Settings > Plugins.");
    drop(app);

    setup.github.set_offline(false);
    setup.github.hold_downloads(true);
    let mut app = launch(setup.data.path(), &setup.github, setup.pins());
    app.open_folder(folder.path().to_owned());
    support::wait_until(&mut app, "the workspace opens", |app| {
        app.workspace().is_some()
    });
    assert!(!row(&app, "projects").installed);
    assert_eq!(app.notice(), None);
    setup.github.hold_downloads(false);
    settle(&mut app);
    assert!(row(&app, "projects").running);
}

/// A workspace whose plugins aren't on this computer, opened offline. Its
/// pages are missing, so one notice names them all, once per launch.
#[test]
fn plugins_that_are_on_and_not_here_are_named_in_one_notice_per_launch() {
    let Some(setup) = Setup::new() else { return };
    let dictation = file("dictation", "1.0.0", &DRAWS).unwrap();
    let files: [(&str, &[u8]); 2] = [("projects", &setup.projects), ("dictation", &dictation)];
    let both_on = |root: &Path| {
        let manifest = root.join(".noura/workspace.yaml");
        let text = std::fs::read_to_string(&manifest).unwrap();
        let text = text.replace("- tasks\n", "- dictation\n- projects\n- tasks\n");
        std::fs::write(manifest, text).unwrap();
    };
    let other = workspace(2);
    both_on(&setup.root());
    both_on(&other.root);
    publish(&setup.github, "1.0.0", &files);
    setup.github.set_offline(true);

    let mut app = launch(setup.data.path(), &setup.github, pins("1.0.0", &files));
    open(&mut app, &setup.root());
    let notice = app.notice().expect("it says what is missing");
    assert_eq!(notice.title, "Couldn't download Dictation, Projects");
    assert_eq!(notice.message, "Try again in Settings > Plugins.");

    app.dismiss_notice();
    assert!(app.act_on_plugin("projects", PluginAction::Add));
    settle(&mut app);
    open(&mut app, &other.root);
    assert_eq!(app.notice(), None, "it says so once");
    drop(app);

    // Once they are here, a launch without internet has nothing to say.
    for offline in [false, true] {
        setup.github.set_offline(offline);
        let mut app = launch(setup.data.path(), &setup.github, pins("1.0.0", &files));
        open(&mut app, &setup.root());
        assert!(row(&app, "projects").running && row(&app, "dictation").running);
        assert_eq!(app.notice(), None);
    }
}
