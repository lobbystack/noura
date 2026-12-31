//! Settings' Updates section and the slim rail's update button, through AccessKit.

use crate::support;
use std::{
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use app_core::{App, PendingUpdate, UpdateError, UpdateErrorKind, UpdateSource, settings_section};
use app_ui::NouraUi;
use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::FakePicker;

#[derive(Clone, Default)]
struct FakeSource {
    log: Arc<Mutex<Vec<String>>>,
    release: Arc<Mutex<Option<String>>>,
    unreachable: Arc<Mutex<bool>>,
    gate: Arc<Mutex<Option<Receiver<()>>>>,
}

impl FakeSource {
    fn hold_downloads(&self) -> Sender<()> {
        let (sender, receiver) = channel();
        *self.gate.lock().unwrap() = Some(receiver);
        sender
    }
}

impl UpdateSource for FakeSource {
    fn check(&self) -> Result<Option<Box<dyn PendingUpdate>>, UpdateError> {
        self.log.lock().unwrap().push("check".into());
        if *self.unreachable.lock().unwrap() {
            return Err(UpdateError::new(UpdateErrorKind::Unreachable, "offline"));
        }
        Ok(self.release.lock().unwrap().clone().map(|version| {
            Box::new(FakeUpdate {
                version,
                log: self.log.clone(),
                gate: self.gate.lock().unwrap().take(),
            }) as Box<dyn PendingUpdate>
        }))
    }

    fn restart(&self) -> Result<(), UpdateError> {
        self.log.lock().unwrap().push("restart".into());
        Ok(())
    }
}

struct FakeUpdate {
    version: String,
    log: Arc<Mutex<Vec<String>>>,
    gate: Option<Receiver<()>>,
}

impl PendingUpdate for FakeUpdate {
    fn version(&self) -> &str {
        &self.version
    }

    fn notes(&self) -> Option<&str> {
        Some("Faster search.")
    }

    fn download(&mut self) -> Result<(), UpdateError> {
        if let Some(gate) = &self.gate {
            gate.recv().unwrap();
        }
        self.log.lock().unwrap().push("download".into());
        Ok(())
    }

    fn install(&mut self) -> Result<(), UpdateError> {
        self.log.lock().unwrap().push("install".into());
        Ok(())
    }
}

/// An app whose updates come from `source`. The scheduled check stays
/// hours away, so only the tests' own actions check.
fn app_with(source: &FakeSource, app_data: &std::path::Path) -> App {
    let mut app = App::launch(app_data);
    let far_future = Instant::now() + Duration::from_secs(60 * 60);
    app.enable_updates("0.2.0", Arc::new(source.clone()), far_future);
    app
}

/// Offer Restart for the version `version` in `app`'s window.
pub(crate) fn offer_restart(app: &mut App, version: &str) {
    let source = FakeSource::default();
    *source.release.lock().unwrap() = Some(version.into());
    let far_future = Instant::now() + Duration::from_secs(60 * 60);
    app.enable_updates("0.8.0", Arc::new(source), far_future);
    app.check_for_updates();
}

/// The window with Settings open on General, which shows Updates.
fn section(mut app: App) -> Harness<'static, NouraUi> {
    app.open_settings_at(settings_section::GENERAL);
    let ui = NouraUi::new(app, Box::new(FakePicker::default()));
    let mut harness = Harness::builder()
        .with_size([1000.0, 700.0])
        .build_ui_state(|ui, state: &mut NouraUi| state.ui(ui), ui);
    harness.step();
    let general = harness
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, "General");
    assert_eq!(
        general.accesskit_node().aria_current(),
        Some(egui::accesskit::AriaCurrent::Page)
    );
    harness
}

/// The open Settings dialog.
fn dialog<'a>(harness: &'a Harness<'static, NouraUi>) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::Dialog, "Settings")
}

/// Run frames until `label` shows. Steps one frame at a time, because the
/// spinner keeps repainting while work runs.
fn wait_for<State>(harness: &mut Harness<'static, State>, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        harness.step();
        if harness.query_by_label(label).is_some() {
            harness.step();
            return;
        }
        assert!(Instant::now() < deadline, "{label:?} never showed");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn check_for_updates_says_when_noura_is_up_to_date() {
    let app_data = tempfile::tempdir().unwrap();
    let source = FakeSource::default();
    // The clock says 9:15 in the morning in Toronto.
    let system = support::FakeSystem::new(app_core::Platform::current());
    system.set_now("2026-11-04T14:15:00Z");
    let mut app = App::launch_with(app_data.path(), system);
    let far_future = Instant::now() + Duration::from_secs(60 * 60);
    app.enable_updates("0.2.0", Arc::new(source.clone()), far_future);
    let mut harness = section(app);
    harness.run();

    dialog(&harness).get_by_label("Version 0.2.0");
    dialog(&harness)
        .get_by_role_and_label(Role::Button, "Check for updates")
        .click();
    wait_for(&mut harness, "Up to date as of 9:15 AM.");

    assert_eq!(*source.log.lock().unwrap(), ["check"]);
    assert!(harness.unnamed_widgets().is_empty());
}

#[test]
fn the_section_shows_the_download_then_offers_restart() {
    let app_data = tempfile::tempdir().unwrap();
    let source = FakeSource::default();
    *source.release.lock().unwrap() = Some("0.3.0".into());
    let release = source.hold_downloads();
    let mut harness = section(app_with(&source, app_data.path()));
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Check for updates")
        .click();
    wait_for(&mut harness, "Downloading version 0.3.0…");
    let check = harness.get_by_role_and_label(Role::Button, "Check for updates");
    assert!(check.accesskit_node().is_disabled());

    release.send(()).unwrap();
    wait_for(&mut harness, "Version 0.3.0 is ready");
    harness.get_by_label("Faster search.");
    harness
        .get_by_role_and_label(Role::Button, "Restart to update")
        .scroll_to_me();
    support::settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Restart to update")
        .click();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !source.log.lock().unwrap().contains(&"restart".to_owned()) {
        assert!(Instant::now() < deadline, "restart never ran");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        *source.log.lock().unwrap(),
        ["check", "download", "install", "restart"]
    );
}

#[test]
fn a_failed_check_says_why() {
    let app_data = tempfile::tempdir().unwrap();
    let source = FakeSource::default();
    *source.unreachable.lock().unwrap() = true;
    let mut harness = section(app_with(&source, app_data.path()));
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Check for updates")
        .click();
    wait_for(
        &mut harness,
        "Can't reach the update server. Check your connection.",
    );
    let check = harness.get_by_role_and_label(Role::Button, "Check for updates");
    assert!(!check.accesskit_node().is_disabled(), "you can try again");
}

#[test]
fn a_build_without_updates_explains_and_offers_no_check() {
    let app_data = tempfile::tempdir().unwrap();
    let mut app = App::launch(app_data.path());
    app.disable_updates("0.2.0", "Install new versions from noura.app.");
    let mut harness = section(app);
    harness.run();

    harness.get_by_label("Version 0.2.0. Install new versions from noura.app.");
    assert!(harness.query_by_label("Check for updates").is_none());
}

fn workspace_window(
    source: &FakeSource,
    app_data: &std::path::Path,
    workspace_parent: &std::path::Path,
) -> (Harness<'static, NouraUi>, Instant) {
    let folder = workspace_parent.join("Garden");
    support::create_workspace(app_data, &folder);
    let mut app = App::launch(app_data);
    let far_future = Instant::now() + Duration::from_secs(60 * 60);
    app.enable_updates("0.2.0", Arc::new(source.clone()), far_future);
    let mut harness = support::test_window(
        app,
        app_core::Platform::current(),
        FakePicker::default(),
        (),
    );
    support::settle(&mut harness);
    (harness, far_future)
}

#[test]
fn rail_update_button_is_hidden_when_up_to_date_or_checking() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let source = FakeSource::default();
    let (mut harness, _) = workspace_window(&source, app_data.path(), parent.path());
    assert!(!harness.state().app().updates().show_in_rail());
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Restart to update to 0.3.0")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Retry update")
            .is_none()
    );

    harness.state_mut().app_mut().check_for_updates();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !matches!(
        harness.state().app().updates().status(),
        app_core::UpdateStatus::UpToDate
    ) {
        assert!(Instant::now() < deadline, "update check never finished");
        assert!(!harness.state().app().updates().show_in_rail());
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run();
    assert!(!harness.state().app().updates().show_in_rail());
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Retry update")
            .is_none()
    );
}

#[test]
fn rail_update_button_sits_above_workspace_switcher_and_restarts() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let source = FakeSource::default();
    *source.release.lock().unwrap() = Some("0.3.0".into());
    let release = source.hold_downloads();
    let (mut harness, _) = workspace_window(&source, app_data.path(), parent.path());

    harness.state_mut().app_mut().check_for_updates();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !matches!(
        harness.state().app().updates().status(),
        app_core::UpdateStatus::Downloading { .. }
    ) {
        assert!(Instant::now() < deadline, "update download never started");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run();
    assert!(!harness.state().app().updates().show_in_rail());
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Restart to update to 0.3.0")
            .is_none()
    );

    release.send(()).unwrap();
    wait_for(&mut harness, "Restart to update to 0.3.0");
    assert!(harness.query_by_label("Noura 0.3.0 is ready").is_none());
    let switcher = harness
        .get_by_role_and_label(Role::Button, "Workspace: Garden")
        .rect();
    let ready = harness.get_by_role_and_label(Role::Button, "Restart to update to 0.3.0");
    assert!(!ready.accesskit_node().is_disabled());
    assert_eq!(ready.rect().size(), egui::vec2(32.0, 32.0));
    assert_eq!(ready.rect().left(), switcher.left());
    assert_eq!(switcher.top() - ready.rect().bottom(), 4.0);

    ready.click();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !source.log.lock().unwrap().contains(&"restart".to_owned()) {
        assert!(Instant::now() < deadline, "restart never ran");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        *source.log.lock().unwrap(),
        ["check", "download", "install", "restart"]
    );
}

#[test]
fn rail_update_button_shows_user_failed_check_and_hides_background_failure() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let source = FakeSource::default();
    *source.unreachable.lock().unwrap() = true;
    let (mut harness, far_future) = workspace_window(&source, app_data.path(), parent.path());

    // Scheduled background failure stays hidden from the rail.
    harness
        .state_mut()
        .app_mut()
        .poll_at(far_future + app_core::FIRST_UPDATE_CHECK);
    let deadline = Instant::now() + Duration::from_secs(20);
    while !matches!(
        harness.state().app().updates().status(),
        app_core::UpdateStatus::Failed { .. }
    ) {
        assert!(Instant::now() < deadline, "background check never failed");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run();
    assert!(!harness.state().app().updates().show_in_rail());
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Retry update")
            .is_none()
    );

    // User-initiated failure shows the button with the error description and
    // clicking retries.
    harness.state_mut().app_mut().check_for_updates();
    wait_for(&mut harness, "Retry update");
    let switcher = harness
        .get_by_role_and_label(Role::Button, "Workspace: Garden")
        .rect();
    let retry = harness.get_by_role_and_label(Role::Button, "Retry update");
    assert_eq!(retry.rect().size(), egui::vec2(32.0, 32.0));
    assert_eq!(retry.rect().left(), switcher.left());
    assert_eq!(switcher.top() - retry.rect().bottom(), 4.0);
    assert_eq!(
        retry.accesskit_node().description().as_deref(),
        Some("Can't reach the update server. Check your connection.")
    );
    retry.click();
    let deadline = Instant::now() + Duration::from_secs(20);
    while source
        .log
        .lock()
        .unwrap()
        .iter()
        .filter(|entry| *entry == "check")
        .count()
        < 2
    {
        assert!(Instant::now() < deadline, "retry never checked again");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn rail_update_button_localizes_to_french_and_spanish() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let source = FakeSource::default();
    *source.release.lock().unwrap() = Some("0.3.0".into());
    let (mut harness, _) = workspace_window(&source, app_data.path(), parent.path());

    harness.state_mut().app_mut().check_for_updates();
    wait_for(&mut harness, "Restart to update to 0.3.0");

    harness
        .state_mut()
        .app_mut()
        .set_language(app_core::LanguageChoice::Fr);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Redémarrer pour passer à 0.3.0");

    harness
        .state_mut()
        .app_mut()
        .set_language(app_core::LanguageChoice::Es);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Reiniciar para actualizar a 0.3.0");
}
