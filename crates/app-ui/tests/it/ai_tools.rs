//! Settings' Other AI apps section through AccessKit: one row that copies
//! the MCP configuration with the installed binary and the workspace's
//! folder, Test connection's result, and a binary path the configuration
//! can't hold.

use crate::support;
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use app_core::Platform;
use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::{FakePicker, FakeProbe, FakeSystem, create_workspace, harness_on, settle};

type Ui = Harness<'static, app_ui::NouraUi>;

const PROGRAM: &str = "/Applications/Noura.app/Contents/MacOS/noura";

struct Opened {
    harness: Ui,
    system: Arc<FakeSystem>,
    root: String,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace open with the Other AI apps section showing, the MCP server at
/// `program` and a probe that answers `answer`.
fn opened(program: PathBuf, answer: Result<&str, &str>) -> Opened {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    let system = FakeSystem::new(Platform::MacOs);
    let probe = Arc::new(FakeProbe(answer.map(str::to_owned).map_err(str::to_owned)));
    let mut harness = harness_on(
        app_data.path(),
        FakePicker::default(),
        system.clone(),
        move |app| app.set_mcp_server(Ok(program), probe),
    );
    settle(&mut harness);
    let root = harness.state().app().workspace().unwrap().root().to_owned();
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, "Other AI apps")
        .click();
    harness.run();
    Opened {
        harness,
        system,
        root,
        _folders: (app_data, parent),
    }
}

/// Run frames until a node labelled `label` shows.
fn wait_for_label(harness: &mut Ui, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while harness.query_by_label(label).is_none() {
        assert!(Instant::now() < deadline, "{label} never showed");
        std::thread::sleep(Duration::from_millis(10));
        harness.step();
    }
    harness.run();
}

#[test]
fn one_row_copies_the_configuration_without_showing_it() {
    let Opened {
        mut harness,
        system,
        root,
        _folders,
    } = opened(PROGRAM.into(), Ok("noura 0.2.0"));

    let row = harness.get_by_role_and_label(Role::Group, "MCP configuration");
    assert!(row.query_by_label_contains("mcpServers").is_none());
    let copy = row.get_by_role_and_label(Role::Button, "Copy").rect();
    let test = row
        .get_by_role_and_label(Role::Button, "Test connection")
        .rect();
    assert_eq!(copy.center().y, test.center().y, "both sit in one row");

    harness
        .get_by_role_and_label(Role::Group, "MCP configuration")
        .get_by_role_and_label(Role::Button, "Copy")
        .click();
    harness.run();

    let calls = system.calls();
    let copied = calls.iter().find(|call| call.starts_with("copy ")).unwrap();
    // The configuration is JSON, which doubles a Windows path's backslashes.
    let escaped = root.replace('\\', "\\\\");
    for part in ["mcpServers", PROGRAM, &escaped, "\"--workspace\""] {
        assert!(copied.contains(part), "{part} in {copied}");
    }
    harness.get_by_role(Role::Status);
    harness.get_by_label("Configuration copied");
}

/// A screen reader can locate the configuration's group, around its Copy
/// button, and every other node the section shows.
#[test]
fn the_configuration_group_has_bounds_around_its_copy_button() {
    let Opened {
        harness, _folders, ..
    } = opened(PROGRAM.into(), Ok("noura 0.2.0"));

    let group = harness.get_by_role_and_label(Role::Group, "MCP configuration");
    assert!(
        group.accesskit_node().bounding_box().is_some(),
        "the Configuration group has no bounds"
    );
    let copy = group.get_by_role_and_label(Role::Button, "Copy").rect();
    assert!(
        group.rect().contains_rect(copy),
        "{:?} doesn't hold Copy at {copy:?}",
        group.rect()
    );
    assert_eq!(support::unplaced(&harness), Vec::<String>::new());
}

#[test]
fn test_connection_says_when_the_server_answers() {
    let Opened {
        mut harness,
        _folders,
        ..
    } = opened(PROGRAM.into(), Ok("noura 0.2.0"));

    harness
        .get_by_role_and_label(Role::Button, "Test connection")
        .click_accesskit();
    harness.run();
    wait_for_label(&mut harness, "Connected to noura 0.2.0.");

    harness
        .get_by_role(Role::Status)
        .get_by_label("Connected to noura 0.2.0.");
}

#[test]
fn test_connection_says_why_it_doesnt_work() {
    let Opened {
        mut harness,
        _folders,
        ..
    } = opened(
        PROGRAM.into(),
        Err("The server didn't answer within 10 seconds."),
    );

    harness
        .get_by_role_and_label(Role::Button, "Test connection")
        .click_accesskit();
    harness.run();
    let message = "Connection failed. The server didn't answer within 10 seconds.";
    wait_for_label(&mut harness, message);

    harness.get_by_role(Role::Alert).get_by_label(message);
}

#[cfg(unix)]
#[test]
fn a_binary_path_the_configuration_cant_hold_shows_a_clear_error() {
    use std::os::unix::ffi::OsStrExt;

    let program = PathBuf::from(std::ffi::OsStr::from_bytes(b"/opt/No\xffura/noura"));
    let Opened {
        harness, _folders, ..
    } = opened(program, Ok("noura 0.2.0"));

    let group = harness.get_by_role_and_label(Role::Group, "MCP configuration");
    let problem = group.get_by_role(Role::Alert);
    let text = problem
        .get_by_label_contains("characters a configuration can't hold")
        .accesskit_node()
        .value()
        .unwrap();
    assert!(text.contains("Move Noura to a folder"), "{text}");
    // Copy shows, as in the legacy app, but you can't press it.
    assert!(
        group
            .get_by_role_and_label(Role::Button, "Copy")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Test connection")
            .accesskit_node()
            .is_disabled()
    );
}
