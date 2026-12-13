//! The run's record of the programs it started.

use std::path::PathBuf;

use orb_runtime::Sandbox;

use crate::support::{self, run};

#[test]
fn each_program_is_recorded_once() {
    let app_data = support::app_data();
    let full = orb_runtime::full_access(support::policy(&app_data));
    let (shell, other) = if cfg!(windows) {
        (vec!["cmd", "/d", "/c", "exit 0"], vec!["whoami"])
    } else {
        (vec!["sh", "-c", "true"], vec!["/usr/bin/env", "true"])
    };
    let argv = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    run(&full, argv(&shell));
    run(&full, argv(&other));
    run(&full, argv(&shell));

    let programs = full.programs();
    assert_eq!(programs.len(), 2, "{programs:?}");
    assert!(
        programs
            .iter()
            .all(|path| path.is_absolute() && path.is_file())
    );
    let name = |path: &PathBuf| {
        path.file_stem()
            .unwrap()
            .to_string_lossy()
            .to_ascii_lowercase()
    };
    assert_eq!(name(&programs[0]), shell[0]);
    assert_eq!(
        name(&programs[1]),
        if cfg!(windows) { "whoami" } else { "env" }
    );

    // A program that isn't found isn't recorded.
    assert!(
        full.start(orb_runtime::StartRequest::new(["no-such-program-here"]))
            .is_err()
    );
    assert_eq!(full.programs().len(), 2);
}
