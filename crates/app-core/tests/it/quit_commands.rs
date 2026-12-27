//! A quit ends what a run's commands started (ADR 0011). The commands are
//! real, and the quit is a process that ends: the ignored test
//! `quits_during_a_command` runs a command in a copy of this test binary,
//! lets its last window go as Quit does, and exits.

use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use app_core::App;
use serde_json::json;

use crate::{
    run::{BUILDER, builder, calling, launch, start},
    support::{self, FakeSystem, ai, commands, orbs},
};

const APP_DATA: &str = "NOURA_TEST_QUIT_APP_DATA";
const COMMAND: &str = "NOURA_TEST_QUIT_COMMAND";

/// The most a quit takes: 3 seconds, and some for a busy computer.
const LIMIT: Duration = Duration::from_secs(6);

/// Writes a line every 100 ms to `file`, for a minute at most.
fn ticks(file: &str) -> String {
    format!("i=0; while [ $i -lt 600 ]; do echo $i >> {file}; sleep 0.1; i=$((i+1)); done")
}

/// The command's folder, once the run has one.
fn scratch(app_data: &Path) -> Option<PathBuf> {
    let run = std::fs::read_dir(app_data.join("runs"))
        .ok()?
        .flatten()
        .next()?;
    support::files_recursive(&run.path())
        .into_iter()
        .find(|(path, _)| path.ends_with("main.txt"))
        .map(|(path, _)| run.path().join(path).parent().unwrap().to_owned())
}

fn lines(file: &Path) -> usize {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .count()
}

#[test]
#[ignore = "the quit tests run it as a process of its own"]
fn quits_during_a_command() {
    let (Some(app_data), Ok(command)) = (std::env::var_os(APP_DATA), std::env::var(COMMAND)) else {
        return;
    };
    let app_data = PathBuf::from(app_data);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = App::launch_with(&app_data, system);
    support::settle(&mut app);
    app.set_ai_client(calling(vec![("bash", json!({ "command": command }))]));
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.set_command_host(support::real_commands());
    start(&mut app);
    ai::wait_until(&mut app, "the command and its child write", |_| {
        scratch(&app_data).is_some_and(|folder| {
            lines(&folder.join("main.txt")) > 2 && lines(&folder.join("child.txt")) > 2
        })
    });
    let started = Instant::now();
    drop(app);
    let took = started.elapsed();
    assert!(took < LIMIT, "the quit took {took:?}");
    std::process::exit(0);
}

/// Quit during `command` in an Orb with `lines`, and check that nothing of
/// it goes on, and that the next launch takes the run up without running the
/// command again.
fn check(lines_of_orb: &str, command: &str) {
    let fixture = builder(lines_of_orb, &[]);
    let command = format!("{command}({}) & {}", ticks("child.txt"), ticks("main.txt"));
    let ended = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "quit_commands::quits_during_a_command",
            "--ignored",
            "--nocapture",
        ])
        .env(APP_DATA, fixture.app_data.path())
        .env(COMMAND, &command)
        .status()
        .unwrap();
    assert!(ended.success(), "the process quit");
    let folder = scratch(fixture.app_data.path()).expect("the command ran");
    let written = || ["main.txt", "child.txt"].map(|file| lines(&folder.join(file)));
    let at_quit = written();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(written(), at_quit, "the command goes on after the quit");
    let record = &orbs::run_files(&fixture.root)[0].1;
    assert_eq!(
        ai::frontmatter(record, "status").as_deref(),
        Some("running")
    );
    assert!(record.contains("- `bash` · started · key "), "{record}");

    let (mut app, _) = launch(
        &fixture,
        calling(vec![("bash", json!({ "command": command }))]),
    );
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_command_host(support::real_commands());
    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, BUILDER, 1);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].status, app_core::AiOrbRunStatus::Succeeded);
    assert_eq!(written(), at_quit, "the command ran again");
    let result = ai::message_files(&fixture.root)
        .into_iter()
        .find(|text| ai::frontmatter(text, "kind").as_deref() == Some("tool-result"))
        .expect("the call has a result");
    assert!(result.contains("\"may_have_run\":true"), "{result}");
}

#[test]
fn a_quit_ends_a_sandboxed_command() {
    if commands::real_sandbox() {
        check("", "");
    }
}

#[test]
fn a_quit_ends_a_command_with_full_access() {
    check("full_access: true\n", "");
}

#[test]
fn a_quit_ends_a_command_that_ignores_sigterm() {
    check("full_access: true\n", "trap '' TERM; ");
}
