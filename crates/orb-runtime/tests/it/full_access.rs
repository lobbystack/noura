//! Full access runs the same command with the same folders and environment,
//! without the sandbox.

use orb_runtime::{Mode, Sandbox};

use crate::support::{self, run, shell};

#[test]
fn commands_run_without_the_sandbox() {
    let app_data = support::app_data();
    let full = orb_runtime::full_access(support::policy(&app_data));
    assert_eq!(full.mode(), Mode::FullAccess);

    // The write outside the scratch folder lands.
    let outside = tempfile::tempdir().unwrap();
    let target = support::real(outside.path()).join("landed.txt");
    let finished = run(
        &full,
        shell(
            &format!("echo landed > '{}'", target.display()),
            &format!(
                "Set-Content -LiteralPath '{}' -Value landed",
                target.display()
            ),
        ),
    );
    assert!(finished.exit.success(), "{finished:?}");
    assert_eq!(std::fs::read_to_string(&target).unwrap().trim(), "landed");

    // The same folders and environment as the sandbox.
    let report = shell(
        "printf '%s\\n' \"$PWD\" \"$HOME\" \"$NOURA_SCRATCH\" \"$TMPDIR\" \"$PATH\"",
        "(Get-Location).Path; $env:HOME; $env:NOURA_SCRATCH; $env:TEMP; $env:PATH",
    );
    let full_report = run(&full, report.clone());
    assert!(full_report.exit.success(), "{full_report:?}");
    let lines: Vec<&str> = full_report.stdout.lines().map(str::trim).collect();
    let folders = full.policy().folders();
    let scratch = folders.scratch().display().to_string();
    assert_eq!(lines[0], scratch);
    assert_eq!(lines[1], folders.home().display().to_string());
    assert_eq!(lines[2], scratch);
    assert_eq!(lines[3], folders.tmp().display().to_string());

    let app_data_2 = support::app_data();
    if let Some(sandbox) = support::sandbox(support::policy(&app_data_2)) {
        let full_2 = orb_runtime::full_access(support::policy(&app_data_2));
        let sandboxed = run(&sandbox, report.clone());
        assert!(sandboxed.exit.success(), "{sandboxed:?}");
        let full_report = run(&full_2, report);
        let sandboxed: Vec<&str> = sandboxed.stdout.lines().map(str::trim).collect();
        let full: Vec<&str> = full_report.stdout.lines().map(str::trim).collect();
        assert_eq!(sandboxed.len(), full.len());
        for (index, (inside, outside)) in sandboxed.iter().zip(&full).enumerate() {
            if index == 3 && cfg!(windows) {
                // ProcessContainer points TEMP at the AppContainer's own
                // temporary folder, which lies in the scratch folder too.
                let scratch = sandbox.policy().folders().scratch().display().to_string();
                assert!(inside.starts_with(&scratch), "{inside}");
            } else {
                assert_eq!(inside, outside, "line {index}");
            }
        }
    }
}

/// A command can't move `HOME` or the scratch folder.
#[test]
fn the_runs_own_variables_win() {
    let app_data = support::app_data();
    let full = orb_runtime::full_access(support::policy(&app_data));
    let mut request = orb_runtime::StartRequest::new(shell(
        "printf '%s %s' \"$HOME\" \"$EXTRA\"",
        "\"$env:HOME $env:EXTRA\"",
    ));
    request.env = vec![
        ("HOME".into(), "/elsewhere".into()),
        ("EXTRA".into(), "kept".into()),
    ];
    let id = full.start(request).unwrap();
    let finished = support::finish(&full, id, std::time::Duration::from_secs(60));
    let home = full.policy().folders().home().display().to_string();
    assert_eq!(finished.stdout.trim(), format!("{home} kept"));
}
