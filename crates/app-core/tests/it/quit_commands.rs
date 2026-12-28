//! A quit ends what a run's commands started (ADR 0011). The commands are
//! real, and the quit is a process that ends: the ignored test
//! `quits_during_a_command` runs a command in a copy of this test binary,
//! lets its last window go as Quit does, and exits.

use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use app_core::{App, CommandHost};
use orb_runtime::{
    Mode, ProcessId, ReadResponse, RuntimeError, Sandbox, StartRequest, WriteStatus,
};
use serde_json::json;

use crate::{
    run::{BUILDER, builder, calling, launch, start},
    support::{self, FakeSystem, Fixture, ai, commands, orbs},
};

const APP_DATA: &str = "NOURA_TEST_QUIT_APP_DATA";
const COMMAND: &str = "NOURA_TEST_QUIT_COMMAND";
const FOLDER: &str = "NOURA_TEST_QUIT_FOLDER";
const MOMENT: &str = "NOURA_TEST_QUIT_MOMENT";

/// The most a quit takes: 3 seconds, and a lot for a busy computer.
const LIMIT: Duration = Duration::from_secs(10);

/// How long a save on a slow disk takes: longer than a quit waits.
const SLOW_SAVE: Duration = Duration::from_millis(3500);

/// What goes on as Noura quits, besides the command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moment {
    Nothing,
    /// The disk is slow to save the files that wait.
    SlowSave,
    /// Ending the command as Stop does takes forever.
    StuckEnd,
    /// The run ended, and its command is about to.
    RunEnded,
}

const MOMENTS: [Moment; 4] = [
    Moment::Nothing,
    Moment::SlowSave,
    Moment::StuckEnd,
    Moment::RunEnded,
];

/// Where a [`Stuck`] sandbox hangs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hangs {
    /// As it starts its second command.
    SecondStart,
    /// As it ends a command.
    Terminate,
}

/// A sandbox that hangs for good at one step.
struct Stuck {
    inner: Arc<dyn Sandbox>,
    hangs: Hangs,
    starts: Arc<AtomicUsize>,
}

/// `host` with a sandbox that hangs at `hangs`, and how many commands it
/// was asked to start.
pub fn stuck(host: CommandHost, hangs: Hangs) -> (CommandHost, Arc<AtomicUsize>) {
    let starts = Arc::new(AtomicUsize::new(0));
    let (make, counted) = (host.sandbox.clone(), starts.clone());
    let host = CommandHost {
        sandbox: Arc::new(move |policy, mode| {
            Arc::new(Stuck {
                inner: make(policy, mode),
                hangs,
                starts: counted.clone(),
            })
        }),
        ..host
    };
    (host, starts)
}

fn hang() -> ! {
    loop {
        std::thread::park();
    }
}

impl Sandbox for Stuck {
    fn mode(&self) -> Mode {
        self.inner.mode()
    }

    fn start(&self, request: StartRequest) -> Result<ProcessId, RuntimeError> {
        let earlier = self.starts.fetch_add(1, Ordering::SeqCst);
        if self.hangs == Hangs::SecondStart && earlier == 1 {
            hang();
        }
        self.inner.start(request)
    }

    fn read(
        &self,
        id: ProcessId,
        after_seq: u64,
        max_bytes: usize,
        wait: Duration,
    ) -> Result<ReadResponse, RuntimeError> {
        self.inner.read(id, after_seq, max_bytes, wait)
    }

    fn write(&self, id: ProcessId, bytes: &[u8]) -> Result<WriteStatus, RuntimeError> {
        self.inner.write(id, bytes)
    }

    fn close_stdin(&self, id: ProcessId) -> Result<(), RuntimeError> {
        self.inner.close_stdin(id)
    }

    fn terminate(&self, id: ProcessId) -> Result<(), RuntimeError> {
        if self.hangs == Hangs::Terminate {
            hang();
        }
        self.inner.terminate(id)
    }

    fn kill(&self, id: ProcessId) -> Result<(), RuntimeError> {
        self.inner.kill(id)
    }

    fn forget(&self, id: ProcessId) -> Result<(), RuntimeError> {
        self.inner.forget(id)
    }

    fn programs(&self) -> Vec<PathBuf> {
        self.inner.programs()
    }
}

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

/// Make the quit's save of the files that wait slow: it first reads this
/// file, a pipe here, which gives its content late.
fn slow_save(app_data: &Path) {
    let file = waiting_files(app_data);
    let _ = std::fs::remove_file(&file);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(&file)
            .status()
            .unwrap()
            .success()
    );
    std::thread::spawn(move || {
        std::thread::sleep(SLOW_SAVE);
        std::fs::write(&file, "{}").unwrap();
    });
}

fn waiting_files(app_data: &Path) -> PathBuf {
    app_data.join("ai/orb-watches.json")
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
    let (Some(app_data), Ok(command), Ok(moment)) = (
        std::env::var_os(APP_DATA),
        std::env::var(COMMAND),
        std::env::var(MOMENT),
    ) else {
        return;
    };
    let moment = MOMENTS
        .into_iter()
        .find(|known| format!("{known:?}") == moment)
        .unwrap();
    let app_data = PathBuf::from(app_data);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = App::launch_with(&app_data, system.clone());
    support::settle(&mut app);
    app.set_ai_client(calling(vec![("bash", json!({ "command": command }))]));
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    let mut host = support::real_commands();
    if moment == Moment::StuckEnd {
        host = stuck(host, Hangs::Terminate).0;
    }
    app.set_command_host(host);
    start(&mut app);
    let folder = || match std::env::var_os(FOLDER) {
        Some(folder) => Some(PathBuf::from(folder)),
        None => scratch(&app_data),
    };
    ai::wait_until(&mut app, "the command and its child write", |_| {
        folder().is_some_and(|folder| {
            lines(&folder.join("main.txt")) > 2 && lines(&folder.join("child.txt")) > 2
        })
    });
    match moment {
        Moment::Nothing | Moment::StuckEnd => {}
        Moment::SlowSave => slow_save(&app_data),
        Moment::RunEnded => {
            // The call returns after 10 seconds on the clock, and the model
            // is done.
            system.advance(Duration::from_secs(11));
            ai::wait_until(&mut app, "the run ends its command", |_| {
                folder().is_some_and(|folder| folder.join("asked.txt").exists())
            });
        }
    }
    let started = Instant::now();
    drop(app);
    let took = started.elapsed();
    assert!(took < LIMIT, "the quit took {took:?}");
    std::process::exit(0);
}

/// How many lines the command and its child wrote into `folder`.
fn written(folder: &Path) -> [usize; 2] {
    ["main.txt", "child.txt"].map(|file| lines(&folder.join(file)))
}

/// Quit during `command` at `moment`, and check that nothing of it goes on.
/// It writes into `folder`, or its own when there is none.
fn quit(fixture: &Fixture, command: &str, folder: Option<&Path>, moment: Moment) {
    let ended = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "quit_commands::quits_during_a_command",
            "--ignored",
            "--nocapture",
        ])
        .env(APP_DATA, fixture.app_data.path())
        .env(COMMAND, command)
        .env(MOMENT, format!("{moment:?}"))
        .envs(folder.map(|folder| (FOLDER, folder)))
        .status()
        .unwrap();
    assert!(ended.success(), "the process quit");
    let folder = folder.map_or_else(
        || scratch(fixture.app_data.path()).expect("the command ran"),
        Path::to_owned,
    );
    // A busy computer may take a moment to end what was killed.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let before = written(&folder);
        std::thread::sleep(Duration::from_secs(1));
        if written(&folder) == before {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the command goes on after the quit"
        );
    }
}

/// Quit during `command` in an Orb with `lines` at `moment`, and check that
/// nothing of it goes on, and that the next launch takes the run up without
/// running the command again.
fn check(lines_of_orb: &str, command: &str, moment: Moment) {
    let fixture = builder(lines_of_orb, &[]);
    let command = format!("{command}({}) & {}", ticks("child.txt"), ticks("main.txt"));
    quit(&fixture, &command, None, moment);
    if moment == Moment::SlowSave {
        let _ = std::fs::remove_file(waiting_files(fixture.app_data.path()));
    }
    let folder = scratch(fixture.app_data.path()).unwrap();
    let at_quit = written(&folder);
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
    assert_eq!(written(&folder), at_quit, "the command ran again");
    let result = ai::message_files(&fixture.root)
        .into_iter()
        .find(|text| ai::frontmatter(text, "kind").as_deref() == Some("tool-result"))
        .expect("the call has a result");
    assert!(result.contains("\"may_have_run\":true"), "{result}");
}

#[test]
fn a_quit_ends_a_sandboxed_command() {
    if commands::real_sandbox() {
        check("", "", Moment::Nothing);
    }
}

#[test]
fn a_quit_ends_a_command_with_full_access() {
    check("full_access: true\n", "", Moment::Nothing);
}

#[test]
fn a_quit_ends_a_command_that_ignores_sigterm() {
    check("full_access: true\n", "trap '' TERM; ", Moment::Nothing);
}

#[test]
fn a_slow_save_takes_no_time_from_ending_a_command() {
    check("full_access: true\n", "trap '' TERM; ", Moment::SlowSave);
}

#[test]
fn a_quit_kills_a_command_that_takes_too_long_to_end() {
    check("full_access: true\n", "", Moment::StuckEnd);
}

#[test]
fn a_quit_ends_the_command_of_a_run_that_just_ended() {
    let fixture = builder("full_access: true\n", &[]);
    let folder = tempfile::tempdir().unwrap();
    let command = format!(
        "cd '{}'; trap 'echo asked >> asked.txt' TERM; ({}) & {}",
        folder.path().display(),
        ticks("child.txt"),
        ticks("main.txt"),
    );
    quit(&fixture, &command, Some(folder.path()), Moment::RunEnded);
}
