//! An Orb's runs: you write to an Orb and it answers in its one thread,
//! with its instructions and memory, running the tools its file lists,
//! reads and changes you can undo without asking in Auto mode. Each run leaves a record. A run Noura's quit cut off
//! answers again once at the next launch, and one a quit stopped during a
//! tool call ends as interrupted without running the call again. Plugins
//! reach all of it through the `ai` interface.

use crate::support;
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    sync::{Arc, mpsc},
    time::Duration,
};

use app_core::{AiOrbRunStatus, AiOrbStart, AiOrbState, App, PluginEvent, PluginPlace};
use plugin_host::AiRequest;
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
    orbs::{self, MEETINGS, MEMORY_FILE, Reply, Scripted},
    plugins,
};

fn fixture_with(files: &[(String, Vec<u8>)]) -> Fixture {
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    Fixture::new(&files)
}

/// The app on `fixture`, talking to `provider` through the provider Local.
fn app_with(fixture: &Fixture, provider: Arc<dyn local_core::AiStreamer>) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    app
}

#[test]
fn an_orb_runs_the_tools_it_lists_without_asking_and_records_each_call() {
    let mut files = orbs::meetings(&["write"], &[], "2026-11-01T10:00:00Z");
    files[0].1 = String::from_utf8(files[0].1.clone())
        .unwrap()
        .replace("memory:", "writes:\n- '*'\nmemory:")
        .into_bytes();
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Done: one task.".to_owned())
        } else {
            Reply::Call(
                "write".to_owned(),
                serde_json::json!({
                    "path": "Tasks/Send the deck.md",
                    "content": "---\nid: task_01jd8x3k9q2m7v4c6b1n0p5r8k\ntype: task\ntitle: Send the deck\nstatus: todo\n---\n",
                }),
            )
        }
    });
    let mut app = app_with(&fixture, provider.clone());

    let run = app
        .send_to_orb(MEETINGS, "Ada will send the deck on Friday.")
        .unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert!(app.ai_tool_prompt().is_none());
    assert!(fixture.exists("Tasks/Send the deck.md"));
    assert_eq!(runs[0].id, run.id);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    assert_eq!(runs[0].started_by, AiOrbStart::You);
    assert_eq!(runs[0].trigger, None);
    assert_eq!(runs[0].tool_calls, 1);
    let asked = provider.requests();
    assert_eq!(asked.len(), 2);
    // Only the tools the file lists.
    assert_eq!(asked[0].tools, ["write"]);
    assert!(
        orbs::section(&asked[0], "identity")
            .unwrap()
            .starts_with("You are Meetings, an Orb")
    );
    let orb = orbs::section(&asked[0], "orb").unwrap();
    assert!(
        orb.contains("<instructions path=\"Orbs/Meetings/Meetings.md\">\nYou turn meetings"),
        "{orb}"
    );
    assert!(
        orb.contains(&format!(
            "<memory path=\"{MEMORY_FILE}\">\n- Ada owns the deck."
        )),
        "{orb}"
    );
    assert_eq!(
        asked[1].messages,
        [
            "user: Ada will send the deck on Friday.",
            &format!(
                "assistant: call call_1 write {}",
                serde_json::json!({
                    "path": "Tasks/Send the deck.md",
                    "content": "---\nid: task_01jd8x3k9q2m7v4c6b1n0p5r8k\ntype: task\ntitle: Send the deck\nstatus: todo\n---\n",
                })
            ),
            &format!(
                "tool: result call_1 {}",
                support::ai::tool_result(&mut app, &fixture.root, "call_1")
            ),
        ]
    );

    // A second message goes to the same thread.
    app.send_to_orb(MEETINGS, "Thanks.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);
    let chats: Vec<String> = ai::chat_files(&fixture.root)
        .into_iter()
        .filter(|(path, _)| path.ends_with("/chat.md"))
        .map(|(_, text)| text)
        .collect();
    assert_eq!(chats.len(), 1, "one thread: {chats:?}");
    assert_eq!(
        ai::frontmatter(&chats[0], "orb_id").as_deref(),
        Some(MEETINGS)
    );
    let state = orbs::orb(&app, MEETINGS).state;
    assert_eq!(state, AiOrbState::Idle);
}

#[test]
fn an_orb_remembers_and_reads_only_what_its_reads_allow() {
    let mut files = orbs::meetings(&["read", "edit"], &[], "2026-11-01T10:00:00Z");
    // Its reads name the project Garden, whose folder holds a note it may
    // read, while the note Secret lies outside.
    files[0].1 = String::from_utf8(files[0].1.clone())
        .unwrap()
        .replace("memory:", "reads:\n- '[[Garden]]'\nmemory:")
        .into_bytes();
    files.push((
        "Projects/Garden/Garden.md".to_owned(),
        b"---\nid: project_01jd8x3k9q2m7v4c6b1n0p5r8g\ntype: project\nstatus: active\n---\nGrow.\n"
            .to_vec(),
    ));
    files.push((
        "Projects/Garden/Beds.md".to_owned(),
        b"Tomatoes by the wall.\n".to_vec(),
    ));
    files.push(("Notes/Secret.md".to_owned(), b"The safe's code.\n".to_vec()));
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|request| {
        let results = request
            .messages
            .iter()
            .filter(|message| message.starts_with("tool: result"))
            .count();
        match results {
            0 => Reply::Call(
                "read".to_owned(),
                serde_json::json!({ "path": MEMORY_FILE }),
            ),
            1 => Reply::Call(
                "edit".to_owned(),
                serde_json::json!({
                    "path": MEMORY_FILE,
                    "edits": [{ "oldText": "- Ada owns the deck.", "newText": "- Ada owns the deck.\n- Ada prefers Fridays." }]
                }),
            ),
            2 => Reply::Call("read".to_owned(), serde_json::json!({ "link": "[[Beds]]" })),
            3 => Reply::Call("read".to_owned(), serde_json::json!({ "link": "Secret" })),
            _ => Reply::Text("Noted.".to_owned()),
        }
    });
    let mut app = app_with(&fixture, provider.clone());

    app.send_to_orb(MEETINGS, "Remember that Ada prefers Fridays.")
        .unwrap();
    // The note outside its reads asks first, and you deny it.
    let prompt = support::ai::tool_prompt(&mut app);
    assert_eq!(prompt.title, "Read Notes/Secret.md");
    app.answer_ai_tool(&prompt, false);
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded, "{runs:?}");
    assert_eq!(runs[0].tool_calls, 4);
    let memory = String::from_utf8(fixture.read(MEMORY_FILE)).unwrap();
    assert!(
        memory.ends_with("---\n- Ada owns the deck.\n- Ada prefers Fridays.\n"),
        "{memory}"
    );
    let asked = provider.requests();
    assert!(
        !asked[1].system[1].contains("- Ada prefers Fridays."),
        "memory loads once per run"
    );
    let read = support::ai::tool_result(&mut app, &fixture.root, "call_3");
    assert_eq!(read["body"], "Tomatoes by the wall.\n", "{read}");
    let refused = support::ai::tool_result(&mut app, &fixture.root, "call_4");
    assert_eq!(refused["denied"], true, "{refused}");
    assert!(!refused.to_string().contains("safe"), "{refused}");
}

/// An Orb that lists the note tools searches and lists only inside its
/// reads, as its reads limit what it may open.
#[cfg(any(target_os = "ios", target_os = "android"))]
#[test]
fn an_orb_s_note_search_stays_inside_its_reads() {
    let mut files = orbs::meetings(&["*"], &[], "2026-11-01T10:00:00Z");
    files[0].1 = String::from_utf8(files[0].1.clone())
        .unwrap()
        .replace("memory:", "reads:\n- '[[Garden]]'\nmemory:")
        .into_bytes();
    files.push((
        "Projects/Garden/Garden.md".to_owned(),
        b"---\nid: project_01jd8x3k9q2m7v4c6b1n0p5r8g\ntype: project\nstatus: active\n---\nGrow.\n"
            .to_vec(),
    ));
    files.push((
        "Projects/Garden/Beds.md".to_owned(),
        b"Compost the tomato beds.\n".to_vec(),
    ));
    files.push((
        "Notes/Secret.md".to_owned(),
        b"Compost hides the safe's key.\n".to_vec(),
    ));
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|request| {
        let results = request
            .messages
            .iter()
            .filter(|message| message.starts_with("tool: result"))
            .count();
        match results {
            0 => Reply::Call(
                "search".to_owned(),
                serde_json::json!({ "query": "compost" }),
            ),
            1 => Reply::Call("list".to_owned(), serde_json::json!({ "folder": "Notes" })),
            _ => Reply::Text("Found it.".to_owned()),
        }
    });
    let mut app = app_with(&fixture, provider.clone());

    app.send_to_orb(MEETINGS, "Where do I mention compost?")
        .unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded, "{runs:?}");
    let offered = provider.requests()[0].tools.clone();
    for tool in ai::NOTE_TOOLS {
        assert!(offered.contains(&tool.to_owned()), "{tool}: {offered:?}");
    }
    let found = support::ai::tool_result(&mut app, &fixture.root, "call_1");
    let paths: Vec<&str> = found["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["Projects/Garden/Beds.md"], "{found}");
    let listed = support::ai::tool_result(&mut app, &fixture.root, "call_2");
    assert_eq!(listed["entries"], serde_json::json!([]), "{listed}");
}

#[test]
fn the_default_orb_comes_first_and_holds_plain_chats() {
    let fixture = fixture_with(&orbs::meetings(&[], &[], "2026-11-01T10:00:00Z"));
    let app = app_with(&fixture, FakeProvider::new());

    let listed = app.orbs().unwrap();

    assert_eq!(listed[0].id, workspace_format::orb::DEFAULT_ORB_ID);
    assert_eq!(listed[0].title, "Noura");
    assert_eq!(listed[0].revision, "");
    assert_eq!(listed[1].id, MEETINGS);
    assert_eq!(listed[1].title, "Meetings");
    assert_eq!(listed[1].thread, None);
    assert_eq!(listed.len(), 2);
}

/// Where the stopping process finds the app data.
const APP_DATA: &str = "NOURA_TEST_ORB_STOPPING_APP_DATA";

/// What the stopping process prints once the Orb's request left.
const READY: &str = "noura-test-orb-stopping-ready";

/// The process the resume test stops: Noura on the app data the parent
/// set up sends a message to the Meetings Orb and waits while the answer
/// streams in.
#[test]
#[ignore = "the resume test runs it as a process of its own"]
fn orb_stops_mid_answer() {
    let Some(app_data) = std::env::var_os(APP_DATA) else {
        return;
    };
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = App::launch_with(Path::new(&app_data), system);
    support::settle(&mut app);
    let provider = FakeProvider::new();
    app.set_ai_client(provider.clone());
    app.send_to_orb(MEETINGS, "Plan Friday.").unwrap();
    ai::wait_until(&mut app, "the request leaves", |_| {
        provider.requests().len() == 1
    });
    provider.say(0, "First,");
    std::thread::sleep(Duration::from_millis(200));
    println!("{READY}");
    loop {
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Run [`orb_stops_mid_answer`] on `app_data`, wait until it's ready, then
/// kill it, as a crash or a forced quit stops Noura.
fn stop_mid_answer(app_data: &Path) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "orb_runs::orb_stops_mid_answer",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(APP_DATA, app_data)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (ready, said) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else {
                return;
            };
            if line.contains(READY) {
                let _ = ready.send(());
            }
        }
    });
    let waited = said.recv_timeout(Duration::from_secs(60));
    child.kill().unwrap();
    child.wait().unwrap();
    waited.expect("the stopping process got ready");
}

#[test]
fn a_run_a_quit_cut_off_answers_again_once_at_the_next_launch() {
    let fixture = fixture_with(&orbs::meetings(&[], &[], "2026-11-01T10:00:00Z"));
    {
        let mut app = app_with(&fixture, FakeProvider::new());
        support::settle(&mut app);
        app.close_window();
    }
    stop_mid_answer(fixture.app_data.path());
    let records = orbs::run_files(&fixture.root);
    assert_eq!(records.len(), 1);
    assert_eq!(
        ai::frontmatter(&records[0].1, "status").as_deref(),
        Some("running"),
        "the quit left the run running"
    );

    let provider = Scripted::new(|_| Reply::Text("Start with the deck.".to_owned()));
    let mut app = app_with(&fixture, provider.clone());
    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert_eq!(runs.len(), 1, "the same run, taken up");
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    let record = &orbs::run_files(&fixture.root)[0].1;
    assert_eq!(ai::frontmatter(record, "resumed").as_deref(), Some("1"));
    // It answers your message again, which it doesn't write twice.
    assert_eq!(provider.requests()[0].messages, ["user: Plan Friday."]);
    let statuses: Vec<String> = ai::message_files(&fixture.root)
        .iter()
        .filter(|text| ai::frontmatter(text, "kind").as_deref() == Some("assistant"))
        .map(|text| ai::frontmatter(text, "status").unwrap())
        .collect();
    let mut statuses = statuses;
    statuses.sort();
    assert_eq!(statuses, ["completed", "interrupted"]);

    // A later check takes up nothing more.
    app.check_orbs();
    support::settle(&mut app);
    assert_eq!(provider.requests().len(), 1);
}

/// A thread with your message of the run `run`, then the model's call
/// `call_1`, which a quit left in progress without its result.
fn stopped_during_a_call(run: &str, resumed: u32) -> Vec<(String, Vec<u8>)> {
    let chat = "chat_01jd8x3k9q2m7v4c6b1n0p5r8c";
    let folder = "Chats/meetings--5r8c0c";
    let message = |id: &str, lines: &str, body: &str| {
        (
            format!("{folder}/messages/2026-11-16/chat-message_{id}.md"),
            format!(
                "---\nid: chat-message_{id}\ntype: chat-message\nchat_id: {chat}\nrun_id: {run}\n{lines}\
                 created: 2026-11-16T13:00:00Z\nupdated: 2026-11-16T13:00:00Z\n---\n{body}"
            )
            .into_bytes(),
        )
    };
    let mut files = orbs::meetings(&["tasks__create"], &[], "2026-11-01T10:00:00Z");
    files.push((
        format!("{folder}/chat.md"),
        format!(
            "---\nid: {chat}\ntype: chat\ntitle: Meetings\norb_id: {MEETINGS}\nretention: permanent\n\
             retention_days: null\ncreated: 2026-11-16T13:00:00Z\nupdated: 2026-11-16T13:00:00Z\n---\n"
        )
        .into_bytes(),
    ));
    files.push(message(
        "01jd8x3k9q2m7v4c6b1n0p5r81",
        "kind: user\nstatus: completed\ncontent_type: text/markdown\n",
        "\nAda sends the deck.\n",
    ));
    files.push(message(
        "01jd8x3k9q2m7v4c6b1n0p5r82",
        "kind: assistant\nstatus: completed\ncontent_type: text/markdown\nprovider_id: local\nmodel_id: llama3\n",
        "",
    ));
    files.push(message(
        "01jd8x3k9q2m7v4c6b1n0p5r83",
        "kind: tool-call\nstatus: in-progress\ncontent_type: application/json\ntool_call_id: call_1\ntool_name: tasks__create\n",
        "{\"title\":\"Send the deck\"}\n",
    ));
    files.push((
        format!("Orbs/Meetings/Runs/2026-11-16/{run}.md"),
        format!(
            "---\nid: {run}\ntype: orb-run\norb_id: {MEETINGS}\nchat_id: {chat}\nstarted_by: you\n\
             status: running\nresumed: {resumed}\ncreated: 2026-11-16T13:00:00Z\n\
             updated: 2026-11-16T13:00:00Z\n---\n"
        )
        .into_bytes(),
    ));
    files
}

#[test]
fn a_run_a_quit_stopped_during_a_tool_call_ends_interrupted_and_runs_nothing_again() {
    let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8r";
    let fixture = fixture_with(&stopped_during_a_call(run, 0));
    let provider = FakeProvider::new();
    let mut app = app_with(&fixture, provider.clone());
    let Some(_tasks) = support::tasks::with_tasks(&mut app) else {
        return;
    };

    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert_eq!(runs[0].status, AiOrbRunStatus::Interrupted);
    assert_eq!(runs[0].error_code.as_deref(), Some("orb_interrupted"));
    assert!(runs[0].finished.is_some());
    std::thread::sleep(Duration::from_millis(200));
    assert!(provider.requests().is_empty(), "nothing asks again");
    assert!(
        !fixture.exists("Tasks/Send the deck.md"),
        "the call never runs again"
    );
    let call = ai::message_files(&fixture.root)
        .into_iter()
        .find(|text| ai::frontmatter(text, "kind").as_deref() == Some("tool-call"))
        .unwrap();
    assert_eq!(
        ai::frontmatter(&call, "status").as_deref(),
        Some("interrupted")
    );
}

#[test]
fn a_run_that_starts_as_noura_looks_at_what_a_quit_left_goes_on() {
    // Once for a message you send, and once for one that waited.
    for waited in [false, true] {
        let fixture = fixture_with(&orbs::meetings(&[], &[], "2026-11-16T06:00:00Z"));
        let provider = FakeProvider::new();
        let mut app = app_with(&fixture, provider.clone());
        app.hold_orb_checks();
        let mut count = 1;
        if waited {
            let first = app.send_to_orb(MEETINGS, "Plan Friday.").unwrap();
            ai::wait_until(&mut app, "the first is asked", |_| {
                provider.requests().len() == 1
            });
            let request = AiRequest {
                chat: first.chat,
                provider: app.ai_providers()[0].id.clone(),
                message: "And Monday.".to_owned(),
                tools: Vec::new(),
            };
            app.ai_chats("orbs").send_along(request).unwrap();
            app.check_orbs_as_runs_start();
            provider.say(0, "Noted.");
            provider.finish(0);
            count = 2;
        } else {
            app.check_orbs_as_runs_start();
            app.send_to_orb(MEETINGS, "And Monday.").unwrap();
        }
        ai::wait_until(&mut app, "it's asked", |_| {
            provider.requests().len() == count
        });
        // Its page says that it works, not that it stopped.
        let working = app.orb_runs(MEETINGS, 5).unwrap();
        let statuses: Vec<_> = working.iter().map(|run| run.status).collect();
        assert_eq!(statuses[0], AiOrbRunStatus::Running, "waited {waited}");
        provider.say(count - 1, "Noted.");
        provider.finish(count - 1);
        let runs = orbs::wait_for_runs(&mut app, MEETINGS, count);
        for run in &runs {
            assert_eq!(run.status, AiOrbRunStatus::Succeeded, "waited {waited}");
        }
        assert_eq!(provider.requests().len(), count, "waited {waited}");
    }
}

/// The folder of the run records of [`stopped_during_a_call`], which takes
/// no write while `refuses`, as a disk that's full or a locked file.
#[cfg(unix)]
fn refuse_records(fixture: &Fixture, refuses: bool) {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = fixture.root.join("Orbs/Meetings/Runs/2026-11-16");
    let mode = if refuses { 0o555 } else { 0o755 };
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// The `status` that the workspace's one run record holds.
#[cfg(unix)]
fn recorded_status(fixture: &Fixture) -> String {
    let files = orbs::run_files(&fixture.root);
    assert_eq!(files.len(), 1, "{files:?}");
    ai::frontmatter(&files[0].1, "status").unwrap()
}

#[cfg(unix)]
#[test]
fn a_run_a_quit_stopped_ends_at_a_later_check_when_the_disk_refused_the_first_write() {
    // Once for a run Noura takes up, and once for one it only closes.
    for resumed in [0, 1] {
        let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8v";
        let mut files = stopped_during_a_call(run, resumed);
        files.retain(|(path, _)| !path.ends_with("p5r82.md") && !path.ends_with("p5r83.md"));
        let fixture = fixture_with(&files);
        let provider = Scripted::new(|_| Reply::Text("Noted.".to_owned()));
        let mut app = app_with(&fixture, provider.clone());
        refuse_records(&fixture, true);

        app.check_orbs();
        support::settle(&mut app);
        refuse_records(&fixture, false);
        assert_eq!(recorded_status(&fixture), "running", "resumed {resumed}");
        assert!(provider.requests().is_empty(), "resumed {resumed}");

        app.check_orbs();
        let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

        let (status, asked) = if resumed == 0 {
            (AiOrbRunStatus::Succeeded, 1)
        } else {
            (AiOrbRunStatus::Interrupted, 0)
        };
        assert_eq!(runs[0].status, status);
        assert_eq!(provider.requests().len(), asked);

        // It's taken care of once.
        app.check_orbs();
        support::settle(&mut app);
        assert_eq!(provider.requests().len(), asked);
    }
}

#[cfg(unix)]
#[test]
fn a_run_whose_end_the_disk_refused_to_write_says_so_at_a_later_check() {
    let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8w";
    let mut files = stopped_during_a_call(run, 0);
    files.retain(|(path, _)| !path.contains("p5r8") || path.starts_with("Orbs/Meetings/M"));
    let fixture = fixture_with(&files);
    std::fs::create_dir_all(fixture.root.join("Orbs/Meetings/Runs/2026-11-16")).unwrap();
    let provider = FakeProvider::new();
    let mut app = app_with(&fixture, provider.clone());
    app.send_to_orb(MEETINGS, "Plan Friday.").unwrap();
    ai::wait_until(&mut app, "the request leaves", |_| {
        provider.requests().len() == 1
    });
    refuse_records(&fixture, true);
    provider.say(0, "Start with the deck.");
    provider.finish(0);
    // The app shows the run as ended before its record can say so.
    ai::wait_until(&mut app, "the Orb is done", |app| {
        app.orbs().is_ok_and(|orbs| {
            orbs.iter()
                .all(|orb| orb.id != MEETINGS || orb.state != AiOrbState::Working)
        })
    });
    refuse_records(&fixture, false);
    assert_eq!(recorded_status(&fixture), "running");

    app.check_orbs();

    assert_ne!(recorded_status(&fixture), "running");
}

#[test]
fn a_run_noura_took_up_once_ends_interrupted_after_another_quit() {
    let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8s";
    let mut files = stopped_during_a_call(run, 1);
    // No call waits this time: only your message, and the answer the quit
    // cut off.
    files.retain(|(path, _)| !path.ends_with("p5r83.md"));
    let fixture = fixture_with(&files);
    let provider = FakeProvider::new();
    let mut app = app_with(&fixture, provider.clone());

    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert_eq!(runs[0].status, AiOrbRunStatus::Interrupted);
    assert!(provider.requests().is_empty());
}

#[test]
fn a_plugin_reaches_orbs_through_the_ai_interface() {
    let mut files = orbs::meetings(&["write"], &["event probe.ping"], "2026-11-01T10:00:00Z");
    files[0].1 = String::from_utf8(files[0].1.clone())
        .unwrap()
        .replace("memory:", "writes:\n- '*'\nmemory:")
        .into_bytes();
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Wrote it.".to_owned())
        } else {
            Reply::Call(
                "write".to_owned(),
                serde_json::json!({
                    "path": "Notes/Hi.md",
                    "content": "hi\n",
                }),
            )
        }
    });
    let mut app = app_with(&fixture, provider);
    let Some(probe) = plugins::folder_for(
        "probe_plugin",
        "probe",
        &["name = \"views\"", "name = \"ai\"", "name = \"tools\""],
    ) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");
    let lines = |app: &App, page: &str| plugins::texts(app, &format!("plugin:probe:{page}"));
    // The lines a press records. The page may not yet show lines the probe
    // recorded before the press, as when the Orb's run called its tool,
    // so only the lines the press itself records count.
    let press = |app: &mut App, node: &str| {
        let seen = lines(app, "events").unwrap().len();
        app.send_plugin_event(
            &PluginPlace::Page("plugin:probe:hello".to_owned()),
            &PluginEvent::Pressed(node.to_owned()),
        );
        support::settle(app);
        lines(app, "events").unwrap()[seen..]
            .iter()
            .filter(|line| line.starts_with("hello "))
            .cloned()
            .collect::<Vec<_>>()
    };

    let listed = press(&mut app, "ai:orbs");
    assert!(
        listed[0].starts_with("hello ai orb orb_00000000000000000000000000 OrbState::Idle  Noura"),
        "{listed:?}"
    );
    assert!(
        listed[1].starts_with(&format!(
            "hello ai orb {MEETINGS} OrbState::Idle {} Meetings thread - tools [write] triggers [event probe.ping]",
            orbs::orb(&app, MEETINGS).revision
        )),
        "{listed:?}"
    );
    let sent = press(&mut app, &format!("ai:send-to-orb:{MEETINGS}:Write hi"));
    assert!(sent[0].starts_with("hello ai run orb-run_"), "{sent:?}");
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    // The probe records a tool call the page draws only at the next poll,
    // as the run's call can, so the press below finds it undrawn.
    app.call_plugin_tool("probe", "echo", r#"{"text":"again"}"#)
        .unwrap();
    let history = press(&mut app, &format!("ai:orb-runs:{MEETINGS}"));
    assert_eq!(history.len(), 1);
    assert!(
        history[0].contains("OrbStart::You OrbRunStatus::Succeeded - calls 1 quiet false error -"),
        "{history:?}"
    );
    let read = press(&mut app, &format!("ai:read-orb:{MEETINGS}"));
    assert!(read[1].starts_with("hello ai chat chat_"), "{read:?}");
    assert!(read[1].ends_with("Meetings"), "{read:?}");
    assert_eq!(read.len(), 2 + 5, "the thread's five messages: {read:?}");
    let revision = orbs::orb(&app, MEETINGS).revision;
    let paused = press(
        &mut app,
        &format!("ai:set-orb-paused:{MEETINGS}:{revision}:true"),
    );
    assert!(paused[0].contains(" OrbState::Paused "), "{paused:?}");
    let stale = press(
        &mut app,
        &format!("ai:set-orb-paused:{MEETINGS}:{revision}:false"),
    );
    assert!(stale[0].contains("revision-conflict"), "{stale:?}");
    let held = press(&mut app, "ai:orbs-held");
    assert_eq!(held, ["hello ai orbs-held false"]);

    // A message the chat calls send to the Orb's thread goes to the Orb,
    // and no plugin answers an Orb's tool calls for it.
    let thread = orbs::orb(&app, MEETINGS).thread.unwrap();
    let provider = app.ai_providers()[0].id.clone();
    let sent = press(&mut app, &format!("ai:send:{thread}:{provider}:Echo again"));
    let run = sent[0]
        .strip_prefix("hello ai run ")
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap()
        .to_owned();
    assert!(run.starts_with("orb-run_"), "{sent:?}");
    orbs::wait_for_runs(&mut app, MEETINGS, 2);
    let refused = press(&mut app, &format!("ai:answer-tools:{run}:{{}}"));
    assert!(
        refused[0].contains("Noura runs an Orb's tool calls itself."),
        "{refused:?}"
    );
    let resumed = press(&mut app, &format!("ai:resume:{thread}:{provider}"));
    assert!(
        resumed[0].contains("takes up an Orb's runs by itself"),
        "{resumed:?}"
    );
}

/// A page asks for an Orb's runs each time it draws, so however many there
/// are, the chat they share reads once for them all.
#[test]
fn a_list_of_runs_reads_their_chat_once() {
    const CHAT: &str = "chat_01jd8x3k9q2m7v4c6b1n0p5r8c";
    let mut files = orbs::meetings(&[], &[], "2026-11-16T06:00:00Z");
    for number in 0..60 {
        let run = format!("orb-run_01jd8x3k9q2m7v4c6b1n0r{number:04}");
        let at = format!("2026-11-15T10:{number:02}:00Z");
        files.push((
            format!("Orbs/Meetings/Runs/2026-11-15/{run}.md"),
            format!(
                "---\nid: {run}\ntype: orb-run\norb_id: {MEETINGS}\nchat_id: {CHAT}\n\
                 title: null\nstarted_by: schedule\nstatus: succeeded\nquiet: false\n\
                 started: {at}\nfinished: {at}\ncreated: {at}\nupdated: {at}\n---\n"
            )
            .into_bytes(),
        ));
    }
    let fixture = fixture_with(&files);
    let app = app_with(&fixture, Scripted::new(|_| Reply::Text("Done.".to_owned())));
    let (_, before) = app.chat_draws();
    assert_eq!(app.orb_runs(MEETINGS, 100).unwrap().len(), 60);
    let (_, after) = app.chat_draws();
    assert_eq!(after - before, 1);
}
