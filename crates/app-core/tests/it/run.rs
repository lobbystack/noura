//! Commands in a run (ADR 0011): `noura__run` runs a command in the
//! sandbox over the run's stage and returns its output, a command still
//! running after 10 seconds yields a session that `noura__run_poll`
//! follows, a background command stays listed in the run's record until
//! the run ends, and long output reaches the model as its head and tail
//! with the whole of it in the scratch folder.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_core::App;
use serde_json::{Value, json};

use crate::support::{
    self, FakeSystem, Fixture,
    ai::{self, Request},
    commands::{self, Fake, FakeNet, Script},
    orbs::{self, Reply, Scripted},
};

/// The Builder Orb, which runs code.
pub const BUILDER: &str = "orb_01jd8x3k9q2m7v4c6b1n0p5r8w";
pub const BUILDER_FILE: &str = "Orbs/Builder/Builder.md";

/// The Builder Orb's file with `lines` added, beside `files`.
pub fn builder(lines: &str, files: &[(&str, &[u8])]) -> Fixture {
    let file = orbs::orb_file(
        BUILDER,
        &format!("tools:\n- noura__*\ncode: true\nmemory: '[[Memory]]'\n{lines}"),
        "You build things.\n",
        "2026-11-01T10:00:00Z",
    );
    let mut all: Vec<(&str, &[u8])> = vec![
        (BUILDER_FILE, &file),
        (
            "Orbs/Builder/Memory.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8n\ntype: note\n---\n",
        ),
    ];
    all.extend_from_slice(files);
    Fixture::new(&all)
}

/// The app on `fixture`, asking `provider`, with the clock set.
pub fn launch(fixture: &Fixture, provider: Arc<Scripted>) -> (App, Arc<FakeSystem>) {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    (app, system)
}

/// The tool results a request carries since your last message.
pub fn results_since_you(request: &Request) -> usize {
    let start = request
        .messages
        .iter()
        .rposition(|line| line.starts_with("user:"))
        .map_or(0, |index| index + 1);
    request.messages[start..]
        .iter()
        .filter(|line| line.starts_with("tool: result"))
        .count()
}

/// A provider that makes `calls` in order, one per answer, then says
/// it's done.
pub fn calling(calls: Vec<(&'static str, Value)>) -> Arc<Scripted> {
    Scripted::new(move |request| match calls.get(results_since_you(request)) {
        Some((tool, arguments)) => Reply::Call((*tool).to_owned(), arguments.clone()),
        None => Reply::Text("Done.".to_owned()),
    })
}

/// Start a run of the Builder.
pub fn start(app: &mut App) {
    app.send_to_orb(BUILDER, "Build it.").unwrap();
}

/// Wait for the Builder's runs to reach `count`, answering nothing.
pub fn finished(app: &mut App, count: usize) {
    orbs::wait_for_runs(app, BUILDER, count);
}

/// Move the fake clock on a second at a time until the tool result of
/// `call` is written, and return it.
fn result_on_the_clock(app: &mut App, system: &FakeSystem, root: &Path, call: &str) -> Value {
    for _ in 0..3000 {
        let written = ai::message_files(root).into_iter().find(|text| {
            ai::frontmatter(text, "kind").as_deref() == Some("tool-result")
                && ai::frontmatter(text, "tool_call_id").as_deref() == Some(call)
        });
        if written.is_some() {
            return ai::tool_result(app, root, call);
        }
        system.advance(Duration::from_secs(1));
        support::settle(app);
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!("no result for {call}");
}

#[test]
fn commands_run_in_the_sandbox() {
    let skill = if cfg!(windows) {
        (
            ".agents/skills/hello/scripts/hello.ps1",
            &b"Write-Output 'hello from the skill'\n"[..],
        )
    } else {
        (
            ".agents/skills/hello/scripts/hello.sh",
            &b"echo 'hello from the skill'\n"[..],
        )
    };
    let fixture = builder(
        "writes:\n- '*'\n",
        &[
            ("Projects/App/main.py", b"print(1)\n"),
            (
                ".agents/skills/hello/SKILL.md",
                b"---\nname: hello\ndescription: Say hello.\n---\nRun scripts/hello.sh.\n",
            ),
            skill,
        ],
    );
    let project = fixture.root.join("Projects/App");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(args)
            .current_dir(&project)
            .output()
            .is_ok_and(|output| output.status.success())
    };
    let has_git = git(&["init", "--quiet"])
        && git(&["add", "main.py"])
        && git(&["commit", "--quiet", "-m", "First"]);
    let (python, status, script) = if cfg!(windows) {
        (
            "Write-Output 1",
            "Set-Location (Join-Path $env:NOURA_WORKSPACE 'Projects\\App'); git status --porcelain; git log --format=%s",
            "powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $env:NOURA_WORKSPACE '.agents\\skills\\hello\\scripts\\hello.ps1')",
        )
    } else {
        (
            "python3 -c \"print(1)\"",
            "cd \"$NOURA_WORKSPACE/Projects/App\" && git status --porcelain && git log --format=%s",
            "sh \"$NOURA_WORKSPACE/.agents/skills/hello/scripts/hello.sh\"",
        )
    };
    let provider = calling(vec![
        ("noura__run", json!({ "command": python })),
        ("noura__run", json!({ "command": status })),
        ("noura__run", json!({ "command": script })),
    ]);
    let (mut app, _) = launch(&fixture, provider);
    app.set_command_host(support::real_commands());
    app.set_skill_on("hello", true).unwrap();
    let sandboxed = commands::real_sandbox();
    start(&mut app);
    if !sandboxed {
        // Without a sandbox each command asks first.
        for _ in 0..3 {
            let prompt = ai::tool_prompt(&mut app);
            assert!(prompt.title.starts_with("Run "), "{}", prompt.title);
            app.answer_ai_approval(&prompt, Some(app_core::approvals::ApprovalScope::Once))
                .unwrap();
        }
    }
    finished(&mut app, 1);

    let printed = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert_eq!(printed["exit_code"], 0, "{printed}");
    assert_eq!(printed["output"].as_str().unwrap().trim(), "1", "{printed}");
    if has_git {
        let status = ai::tool_result(&mut app, &fixture.root, "call_2");
        assert_eq!(status["exit_code"], 0, "{status}");
        let output = status["output"].as_str().unwrap();
        assert!(output.contains("First"), "{status}");
        assert!(
            !output.contains("main.py"),
            "the staged project is clean: {status}"
        );
    }
    let skill = ai::tool_result(&mut app, &fixture.root, "call_3");
    assert_eq!(skill["exit_code"], 0, "{skill}");
    assert!(
        skill["output"]
            .as_str()
            .unwrap()
            .contains("hello from the skill"),
        "{skill}"
    );
    assert!(skill.get("untrusted").is_none() || !sandboxed, "{skill}");
}

#[test]
fn long_commands_yield() {
    let fixture = builder("", &[]);
    let provider = calling(vec![
        ("noura__run", json!({ "command": "sleep 30" })),
        (
            "noura__run_poll",
            json!({ "session": "s1", "wait_ms": 30000 }),
        ),
        ("noura__run", json!({ "command": "tail -f log" })),
        ("noura__run_poll", json!({ "session": "s2", "stop": true })),
    ]);
    let (mut app, system) = launch(&fixture, provider);
    let fake = Fake::new(&system, |started| {
        if started.script.contains("sleep 30") {
            Script {
                output: vec![(0, b"started\n".to_vec()), (30, b"finished\n".to_vec())],
                exit: Some((30, 0)),
                timed_out: false,
            }
        } else {
            Script::runs("following\n")
        }
    });
    let net = FakeNet::new("");
    app.set_command_host(fake.host(orb_runtime::SandboxStatus::Sandboxed, &net));
    start(&mut app);
    ai::wait_until(&mut app, "the command starts", |_| {
        fake.started().len() == 1
    });

    // At 9 seconds on the clock the call still waits; at 10 it returns
    // what the command printed so far, and a session.
    system.advance(Duration::from_secs(9));
    for _ in 0..25 {
        support::settle(&mut app);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        !ai::message_files(&fixture.root)
            .iter()
            .any(|text| { ai::frontmatter(text, "kind").as_deref() == Some("tool-result") }),
        "the call returned before 10 seconds"
    );
    system.advance(Duration::from_secs(1));
    let yielded = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert_eq!(yielded["running"], true, "{yielded}");
    assert_eq!(yielded["session"], "s1", "{yielded}");
    assert_eq!(yielded["output"], "started\n", "{yielded}");
    assert!(yielded.get("exit_code").is_none(), "{yielded}");

    // Polling returns the rest and the exit code.
    let rest = result_on_the_clock(&mut app, &system, &fixture.root, "call_2");
    assert_eq!(rest["output"], "finished\n", "{rest}");
    assert_eq!(rest["exit_code"], 0, "{rest}");
    assert!(rest.get("session").is_none(), "{rest}");

    // Stop ends a command that runs on.
    let running = result_on_the_clock(&mut app, &system, &fixture.root, "call_3");
    assert_eq!(running["session"], "s2", "{running}");
    let stopped = result_on_the_clock(&mut app, &system, &fixture.root, "call_4");
    assert_eq!(stopped["stopped"], true, "{stopped}");
    assert_eq!(stopped["exit_code"], Value::Null, "{stopped}");
    finished(&mut app, 1);
    assert!(fake.running().is_empty());
}

#[test]
fn services_are_recorded() {
    let fixture = builder("", &[]);
    let root = fixture.root.clone();
    let listed: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let seen = listed.clone();
    let provider = Scripted::new(move |request| match results_since_you(request) {
        0 => Reply::Call(
            "noura__run".to_owned(),
            json!({
                "command": "npm run dev",
                "background": { "name": "web", "restart": "npm run dev -- --port 4173" }
            }),
        ),
        1 => {
            // The record lists the service while the run goes on.
            if let Some((_, text)) = orbs::run_files(&root).into_iter().next() {
                *seen.lock().unwrap() = commands::list_property(&text, "services");
            }
            Reply::Call(
                "noura__run".to_owned(),
                json!({ "command": "echo checked" }),
            )
        }
        2 => Reply::Call(
            "noura__run_poll".to_owned(),
            json!({ "session": "s1", "wait_ms": 0 }),
        ),
        _ => Reply::Text("Done.".to_owned()),
    });
    let (mut app, system) = launch(&fixture, provider);
    let fake = Fake::new(&system, |started| {
        if started.script.contains("npm run dev") {
            Script::runs("listening on 4173\n")
        } else {
            Script::prints("checked\n", 0)
        }
    });
    let net = FakeNet::new("");
    app.set_command_host(fake.host(orb_runtime::SandboxStatus::Sandboxed, &net));
    start(&mut app);
    finished(&mut app, 1);

    let started = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert_eq!(started["service"], "web", "{started}");
    assert_eq!(started["running"], true, "{started}");
    assert!(
        started["output"]
            .as_str()
            .unwrap()
            .contains("listening on 4173")
    );
    assert_eq!(
        *listed.lock().unwrap(),
        ["web · npm run dev -- --port 4173"],
        "the record lists the service and its restart command"
    );
    // It kept running across the steps after it.
    let later = ai::tool_result(&mut app, &fixture.root, "call_3");
    assert_eq!(later["running"], true, "{later}");
    // The run ended: the service stopped and left the record.
    assert!(fake.running().is_empty(), "{:?}", fake.running());
    let (_, record) = orbs::run_files(&fixture.root).into_iter().next().unwrap();
    assert!(
        commands::list_property(&record, "services").is_empty(),
        "{record}"
    );
}

#[test]
fn long_output_is_cut() {
    let fixture = builder("", &[]);
    let provider = calling(vec![("noura__run", json!({ "command": "cat big.log" }))]);
    let (mut app, system) = launch(&fixture, provider);
    let big: String = (0..10_000)
        .map(|line| format!("line {line:05}\n"))
        .collect();
    let printed = big.clone();
    let fake = Fake::new(&system, move |_| Script::prints(printed.clone(), 0));
    let net = FakeNet::new("");
    app.set_command_host(fake.host(orb_runtime::SandboxStatus::Sandboxed, &net));
    start(&mut app);
    finished(&mut app, 1);

    let result = ai::tool_result(&mut app, &fixture.root, "call_1");
    let output = result["output"].as_str().unwrap();
    assert!(
        output.len() <= app_core::COMMAND_OUTPUT_LIMIT + 200,
        "{}",
        output.len()
    );
    assert!(output.starts_with("line 00000\n"), "the head stays");
    assert!(output.ends_with("line 09999\n"), "the tail stays");
    assert!(output.contains("The whole output is in $NOURA_SCRATCH/.output/call_1.log"));
    assert_eq!(result["log"], "$NOURA_SCRATCH/.output/call_1.log");
    let run = commands::first_run(&fixture.root).unwrap();
    let log = commands::scratch_file(fixture.app_data.path(), &run, ".output/call_1.log")
        .expect("the log sits in the scratch folder");
    assert_eq!(String::from_utf8(log).unwrap(), big);
}
