//! What the app reads and fixes before the kernel launches.

use std::{fs, path::Path};

use mobile_ffi::{relocate_workspaces, startup_diagnostics, workspaces_in_documents};

const OLD: &str = "/var/mobile/Containers/Data/Application/OLD-CONTAINER/Documents";

fn recents(app_data: &Path) -> String {
    fs::read_to_string(app_data.join("recent-workspaces.json")).unwrap()
}

fn workspace(folder: &Path) {
    fs::create_dir_all(folder.join(".noura")).unwrap();
    fs::write(folder.join(".noura/workspace.yaml"), "x").unwrap();
}

#[test]
fn an_updated_app_finds_its_workspaces_in_the_new_container() {
    let app_data = tempfile::tempdir().unwrap();
    let documents = tempfile::tempdir().unwrap();
    workspace(&documents.path().join("Garden"));
    fs::create_dir(documents.path().join("Plain")).unwrap();
    fs::write(
        app_data.path().join("recent-workspaces.json"),
        format!(
            r#"[{{"workspaceId":"a","path":"{OLD}/Garden"}},{{"workspaceId":"b","path":"{OLD}/Plain"}},{{"workspaceId":"c","path":"{OLD}/../Garden"}},{{"workspaceId":"d","path":"/elsewhere/Garden"}}]"#
        ),
    )
    .unwrap();

    relocate_workspaces(
        app_data.path().to_str().unwrap().to_owned(),
        documents.path().to_str().unwrap().to_owned(),
    );

    let saved = recents(app_data.path());
    assert!(saved.contains(documents.path().join("Garden").to_str().unwrap()));
    // A folder that holds no workspace, a path that climbs out and a folder
    // outside the app's container all keep their saved path.
    assert!(saved.contains(&format!("{OLD}/Plain")));
    assert!(saved.contains(&format!("{OLD}/../Garden")));
    assert!(saved.contains("/elsewhere/Garden"));
    // Nothing was made or moved in Documents.
    assert_eq!(fs::read_dir(documents.path()).unwrap().count(), 2);
}

#[test]
fn a_workspace_that_is_still_there_keeps_its_path() {
    let app_data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let old = home.path().join("Application/one/Documents/Garden");
    let documents = home.path().join("Application/two/Documents");
    workspace(&old);
    workspace(&documents.join("Garden"));
    fs::write(
        app_data.path().join("recent-workspaces.json"),
        format!(
            r#"[{{"workspaceId":"a","path":"{}"}}]"#,
            old.to_str().unwrap()
        ),
    )
    .unwrap();

    relocate_workspaces(
        app_data.path().to_str().unwrap().to_owned(),
        documents.to_str().unwrap().to_owned(),
    );

    assert!(recents(app_data.path()).contains(old.to_str().unwrap()));
}

#[test]
fn only_folders_that_hold_a_workspace_are_listed() {
    let documents = tempfile::tempdir().unwrap();
    workspace(&documents.path().join("work"));
    workspace(&documents.path().join("Garden"));
    fs::create_dir(documents.path().join("Photos")).unwrap();
    let path = documents.path().to_str().unwrap().to_owned();
    assert_eq!(
        workspaces_in_documents(path.clone()).unwrap(),
        ["Garden", "work"]
    );
    assert!(workspaces_in_documents(format!("{path}/missing")).is_err());
}

#[test]
fn the_startup_report_needs_a_log_and_hides_names() {
    let app_data = tempfile::tempdir().unwrap();
    let path = app_data.path().to_str().unwrap().to_owned();
    assert_eq!(startup_diagnostics(path.clone()), None);

    fs::write(
        app_data.path().join("recent-workspaces.json"),
        r#"[{"workspaceId":"a","path":"/work/Garden"}]"#,
    )
    .unwrap();
    fs::create_dir(app_data.path().join("logs")).unwrap();
    fs::write(
        app_data.path().join("logs/noura.log"),
        "WARN couldn't open Garden\n",
    )
    .unwrap();
    let report = startup_diagnostics(path).unwrap();
    assert!(report.contains("WARN"));
    assert!(!report.contains("Garden"));
}
