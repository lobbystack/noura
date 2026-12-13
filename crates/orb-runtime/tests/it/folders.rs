//! Each run's folders in the app data.

use orb_runtime::{RunFolders, RuntimeError};

use crate::support;

#[test]
fn a_run_gets_scratch_home_and_tmp() {
    let app_data = support::app_data();
    let folders = RunFolders::create(&app_data.path, "01JF-run_7").unwrap();
    let root = app_data.path.join("runs").join("01JF-run_7");
    assert_eq!(folders.root(), root);
    assert_eq!(folders.scratch(), root.join("scratch"));
    assert_eq!(folders.home(), root.join("scratch").join(".home"));
    assert!(folders.home().is_dir() && folders.tmp().is_dir());
    // Creating them again reuses them.
    std::fs::write(folders.scratch().join("kept"), "x").unwrap();
    let again = RunFolders::create(&app_data.path, "01JF-run_7").unwrap();
    assert!(again.scratch().join("kept").is_file());
}

#[test]
fn run_ids_cant_name_another_folder() {
    let app_data = support::app_data();
    for id in ["..", "../x", "a/b", "", "a b"] {
        assert!(matches!(
            RunFolders::create(&app_data.path, id),
            Err(RuntimeError::InvalidRunId(_))
        ));
    }
    assert!(!app_data.path.join("x").exists());
}

#[test]
fn the_proxy_must_be_on_loopback() {
    let app_data = support::app_data();
    let policy = support::policy(&app_data);
    assert!(
        policy
            .clone()
            .with_proxy("127.0.0.1:3128".parse().unwrap())
            .is_ok()
    );
    assert!(matches!(
        policy.with_proxy("10.0.0.1:3128".parse().unwrap()),
        Err(RuntimeError::ProxyNotLoopback)
    ));
}
