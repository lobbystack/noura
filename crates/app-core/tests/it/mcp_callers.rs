//! A command's call through `noura-mcp` runs only while the program that
//! made it still waits. You can take longer to answer than the program
//! lives: `timeout` ends it, the command's own limit does, or the command
//! goes on without it. The question then goes, and allowing it runs
//! nothing. The same holds once another device takes the run, and a call
//! waits while the run's lease is stale.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use app_core::{
    AiToolPrompt, App, PluginAction, WaitingAction, WaitingItem, WaitingKind,
    approvals::ApprovalScope,
};
use orb_runtime::{
    Mode, ProcessId, ReadResponse, RuntimeError, Sandbox, StartRequest, WriteStatus,
};
use serde_json::{Value, json};

use crate::{
    leases::{LeaseServer, keys, site},
    mcp_bridge::{MOCK_MCP_SERVER, SECRET, demo_config, real_shell_host},
    support::{
        FakeSystem, Fixture,
        ai::{self, Request},
        orbs::{self, MEETINGS, MEETINGS_FILE, MEMORY_FILE, Reply, Scripted},
    },
};

const ORB_SECRET: &str = "sk-orb-secret-9911";

const ASKS: &str = "Use Server demo: create_widget";

/// A call that asks, as its words in a command.
const CALL: &str = "noura-mcp call demo create_widget '{\"name\":\"ok\"}'";

struct Desk {
    app: App,
    provider: Arc<Scripted>,
    /// Holds the server, and `called`, where it notes each call.
    folder: tempfile::TempDir,
    system: Arc<FakeSystem>,
    /// What the test holds.
    holds: Vec<Hold>,
    _fixture: Fixture,
}

/// An Orb whose run makes `command` in the folder of the desk, with `limit`
/// as its time limit, and then ends.
fn desk(command: impl Fn(&str) -> String + Send + Sync + 'static, limit: Duration) -> Desk {
    desk_with(true, move |request, folder| {
        if request.messages.len() < 2 {
            bash(&command(folder), limit)
        } else {
            Reply::Text("Done.".to_owned())
        }
    })
}

fn bash(command: &str, limit: Duration) -> Reply {
    Reply::Call(
        "bash".to_owned(),
        json!({ "command": command, "timeout_ms": limit.as_millis() as u64 }),
    )
}

/// An Orb with an MCP server that notes its calls, which gets `answer` from
/// the model for a request and the folder of the desk. It reaches the server
/// through commands with `code`, and through `mcp_call` without. The proxy
/// closes idle connections after a second.
fn desk_with(code: bool, answer: impl Fn(&Request, &str) -> Reply + Send + Sync + 'static) -> Desk {
    let folder = tempfile::tempdir().unwrap();
    let called = folder.path().join("called");
    let script = folder.path().join("server.py");
    let noted = format!(
        "        args = params.get(\"arguments\", {{}})\n        open({:?}, \"a\").write(\"called\\n\")\n",
        called.to_str().unwrap()
    );
    let server = MOCK_MCP_SERVER.replace("        args = params.get(\"arguments\", {})\n", &noted);
    assert!(server.contains(&noted));
    std::fs::write(&script, server).unwrap();

    let orb = orbs::orb_file(
        MEETINGS,
        &format!(
            "memory: '[[Memory]]'\ntools:\n- '*'\nreads: []\nwrites:\n- '[[Drafts]]'\nenv:\n- DEMO_API_KEY\nconnectors:\n- demo\ncode: {code}\napproval: auto\n"
        ),
        "Use MCP.\n",
        "2026-11-01T10:00:00Z",
    );
    let fixture = Fixture::new(&[
        (MEETINGS_FILE, &orb),
        (
            MEMORY_FILE,
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8m\ntype: note\n---\n",
        ),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    let mut host = real_shell_host();
    host.proxy.limits.idle_timeout = Duration::from_secs(1);
    app.set_command_host(host);
    app.save_mcp_server(demo_config("demo", &script)).unwrap();
    app.set_mcp_secret("demo", "DEMO_MCP_SECRET", SECRET)
        .unwrap();
    app.set_orb_env_secret(MEETINGS, "DEMO_API_KEY", ORB_SECRET)
        .unwrap();
    let place = folder.path().to_str().unwrap().to_owned();
    let provider = Scripted::new(move |request| answer(request, &place));
    app.set_ai_client(provider.clone());
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    Desk {
        app,
        provider,
        folder,
        system,
        holds: Vec::new(),
        _fixture: fixture,
    }
}

impl Desk {
    /// Start the run, and give the question its command's call asks.
    fn asks(&mut self) -> AiToolPrompt {
        self.app.send_to_orb(MEETINGS, "Go on.").unwrap();
        let prompt = ai::tool_prompt(&mut self.app);
        assert_eq!(prompt.title, ASKS);
        prompt
    }

    fn allow(&mut self, prompt: &AiToolPrompt) {
        self.app
            .answer_ai_approval(prompt, Some(ApprovalScope::Once))
            .unwrap();
    }

    /// The next question after `prompt`.
    fn asks_again(&mut self, prompt: &AiToolPrompt) -> AiToolPrompt {
        ai::wait_until(&mut self.app, "the next question", |app| {
            app.ai_tool_prompt()
                .is_some_and(|next| next.call != prompt.call)
        });
        self.app.ai_tool_prompt().unwrap()
    }

    fn syncs(&mut self) -> Arc<LeaseServer> {
        let server = Arc::new(LeaseServer::default());
        let mut site = site(&server, keys(7));
        let other = keys(9);
        site.devices
            .insert(other.device(), other.signing().public());
        self.app.set_lease_site(Some(site));
        server
    }

    fn wait(&mut self, time: Duration) {
        let until = Instant::now() + time;
        while Instant::now() < until {
            self.app.poll();
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Allow `prompt`, whose call lost its caller: a notice says so.
    fn allow_in_vain(&mut self, prompt: &AiToolPrompt) {
        let error = self
            .app
            .answer_ai_approval(prompt, Some(ApprovalScope::Once))
            .unwrap_err();
        assert_eq!(error.code, "approval_gone");
        self.says_it_is_gone();
    }

    fn says_it_is_gone(&mut self) {
        let notice = self.app.notice().expect("a notice says it didn't run");
        assert_eq!(notice.title, "Couldn't do that");
        assert_eq!(notice.message, "This run isn't waiting.");
        self.app.dismiss_notice();
    }

    /// What the command's result told the model, once the run ended.
    fn told(&mut self) -> String {
        orbs::wait_for_runs(&mut self.app, MEETINGS, 1);
        // The result is JSON inside JSON.
        let last = self.provider.requests().last().unwrap().messages.join("\n");
        last.replace('\\', "")
    }

    /// How often the MCP server was called.
    fn calls(&self) -> usize {
        std::fs::read_to_string(self.folder.path().join("called"))
            .map_or(0, |noted| noted.lines().count())
    }
}

const NEVER_RAN: &str =
    r#""never_ran":[{"call":"demo/create_widget","arguments":"{"name":"ok"}"}]"#;

#[test]
fn a_question_waits_past_the_proxy_s_idle_limit() {
    let mut desk = desk(|_| CALL.to_owned(), Duration::from_secs(600));
    let prompt = desk.asks();
    desk.wait(Duration::from_secs(3));
    desk.app
        .answer_ai_approval(&prompt, Some(ApprovalScope::Once))
        .unwrap();
    let told = desk.told();
    assert!(told.contains("\"saw_secret\": true"), "{told}");
    assert!(!told.contains("never_ran"), "{told}");
    assert_eq!(desk.calls(), 1);
}

/// A command's call returns to the model after ten seconds, so that a long
/// command doesn't hold the run up. While the command asks you, it doesn't:
/// the model's next answer would take the question away.
#[test]
fn a_question_outlasts_the_time_a_command_s_call_takes() {
    let mut desk = desk(|_| CALL.to_owned(), Duration::from_secs(600));
    let prompt = desk.asks();
    desk.system
        .set_clock("2026-11-16T14:02:00Z", "America/Toronto");
    desk.wait(Duration::from_secs(3));
    assert!(desk.app.ai_tool_prompt().is_some(), "the question went");
    desk.app
        .answer_ai_approval(&prompt, Some(ApprovalScope::Once))
        .unwrap();
    let called = desk.folder.path().join("called");
    ai::wait_until(&mut desk.app, "the call runs", |_| {
        std::fs::exists(&called).unwrap()
    });
    desk.told();
}

#[test]
fn a_denied_call_was_answered() {
    let mut desk = desk(|_| format!("{CALL}; echo ended"), Duration::from_secs(600));
    let prompt = desk.asks();
    desk.app.answer_ai_approval(&prompt, None).unwrap();
    let told = desk.told();
    assert!(told.contains("This MCP call was denied."), "{told}");
    assert!(!told.contains("never_ran"), "{told}");
    assert_eq!(desk.calls(), 0);
}

/// The command's own limit runs out while the question shows.
#[test]
fn the_model_reads_that_a_call_never_ran_when_its_command_ran_out_of_time() {
    let mut desk = desk(
        |_| CALL.to_owned(),
        app_core::patience(Duration::from_secs(12)),
    );
    let prompt = desk.asks();
    let told = desk.told();
    assert!(told.contains("\"timed_out\":true"), "{told}");
    assert!(told.contains(NEVER_RAN), "{told}");
    assert!(desk.app.ai_tool_prompt().is_none());
    desk.allow_in_vain(&prompt);
    desk.wait(Duration::from_secs(1));
    assert_eq!(desk.calls(), 0);
}

/// A command that asks twice, the first time for longer than its call takes.
/// The model hears nothing in between, so the run doesn't end and take the
/// second question with it.
#[test]
fn a_second_question_waits_as_the_first_did() {
    let mut desk = desk(
        |_| format!("{CALL}; {CALL}; echo end"),
        Duration::from_secs(600),
    );
    let first = desk.asks();
    desk.system
        .set_clock("2026-11-16T14:02:00Z", "America/Toronto");
    desk.wait(Duration::from_secs(1));
    desk.allow(&first);
    let second = desk.asks_again(&first);
    desk.wait(Duration::from_secs(2));
    assert_eq!(desk.app.ai_tool_prompt().unwrap().call, second.call);
    desk.allow(&second);
    let told = desk.told();
    assert_eq!(desk.calls(), 2);
    assert!(!told.contains("denied"), "{told}");
}

/// A server that starts slowly makes its call ask after the command's call
/// returned, so the question shows as the model answers next. That answer
/// leaves it alone, and it shows what it asks about as before.
#[test]
fn a_question_that_comes_late_outlasts_the_model_s_next_answer() {
    let mut desk = desk_with(true, |request, folder| match request.messages.len() {
        0 | 1 => bash(
            &if cfg!(windows) {
                format!("Set-Content -LiteralPath '{folder}\\started' -Value ''; {CALL}")
            } else {
                format!("touch '{folder}/started'; {CALL}")
            },
            Duration::from_secs(600),
        ),
        2 | 3 => Reply::Call("bash_poll".to_owned(), json!({ "session": "s1" })),
        _ => Reply::Text("Done.".to_owned()),
    });
    let folder = desk.folder.path().to_owned();
    let script = folder.join("server.py");
    let server = std::fs::read_to_string(&script).unwrap();
    let go = folder.join("go");
    std::fs::write(
        &script,
        format!("import os, time\nwhile not os.path.exists({go:?}): time.sleep(0.05)\n{server}"),
    )
    .unwrap();
    // The question comes between the command's call and the next request.
    let asked = Arc::new(AtomicBool::new(false));
    let root = desk._fixture.root.clone();
    let between = {
        let asked = asked.clone();
        Arc::new(move |tool: &str| {
            if tool == "bash" {
                std::fs::write(&go, "").unwrap();
                let until = Instant::now() + Duration::from_secs(60);
                while !asks_on_disk(&root) && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(20));
                }
                std::thread::sleep(Duration::from_millis(300));
                asked.store(true, Ordering::SeqCst);
            }
        })
    };
    desk.app.set_ai_tool_answered(Some(between));
    desk.app.send_to_orb(MEETINGS, "Go on.").unwrap();
    ai::wait_until(&mut desk.app, "the command runs", |_| {
        folder.join("started").exists()
    });
    desk.wait(Duration::from_millis(500));
    desk.system
        .set_clock("2026-11-16T14:02:00Z", "America/Toronto");
    ai::wait_until(&mut desk.app, "the question comes", |_| {
        asked.load(Ordering::SeqCst)
    });
    let provider = desk.provider.clone();
    ai::wait_until(&mut desk.app, "the model answers again", |_| {
        provider.requests().len() > 1
    });
    desk.wait(Duration::from_secs(1));
    let prompt = desk.app.ai_tool_prompt().expect("the question went");
    assert_eq!(prompt.title, ASKS);
    desk.allow(&prompt);
    let told = desk.told();
    assert!(told.contains("\"saw_secret\": true"), "{told}");
    assert_eq!(desk.calls(), 1);
}

/// A run with two questions, one from a service and one behind it from its
/// next call: a command's, or with `writes` the model's own write outside
/// what the Orb may write. Gives both questions, as Waiting for you shows them.
fn two_questions(writes: bool) -> (Desk, WaitingItem, WaitingItem) {
    let mut desk = desk_with(true, move |request, _| match request.messages.len() {
        0 | 1 => Reply::Call(
            "bash".to_owned(),
            json!({ "command": format!("{CALL}; sleep 600"), "background": { "name": "srv" } }),
        ),
        2 | 3 if writes => Reply::Call(
            "write".to_owned(),
            json!({ "path": "Other.md", "content": "hi" }),
        ),
        2 | 3 => bash(CALL, Duration::from_secs(600)),
        // A run that ends takes its questions along.
        _ => bash("sleep 600", Duration::from_secs(600)),
    });
    let first = desk.asks();
    ai::wait_until(&mut desk.app, "two questions", |app| {
        app.waiting().len() == 2
    });
    assert_eq!(desk.app.ai_tool_prompt().unwrap().call, first.call);
    let (head, mut queued): (Vec<_>, Vec<_>) = desk
        .app
        .waiting()
        .into_iter()
        .partition(|item| asked_by(item) == first.call);
    (desk, head.into_iter().next().unwrap(), queued.remove(0))
}

fn asked_by(item: &WaitingItem) -> &str {
    match &item.kind {
        WaitingKind::Approval { prompt, .. } => &prompt.call,
        other => panic!("{other:?}"),
    }
}

/// Each button of a question works while another one is ahead of it, and
/// leaves that one on screen.
#[test]
fn a_question_behind_another_can_be_answered_first() {
    for writes in [false, true] {
        for allow in [false, true] {
            let (mut desk, head, queued) = two_questions(writes);
            desk.app
                .act_on_waiting(&queued, &WaitingAction::Details)
                .unwrap();
            let sheet = desk.app.approval_sheet().expect("Details opens it");
            assert_eq!(sheet.call, asked_by(&queued));

            let action = if allow {
                WaitingAction::Allow
            } else {
                WaitingAction::Deny
            };
            desk.app.act_on_waiting(&queued, &action).unwrap();
            ai::wait_until(&mut desk.app, "one question is left", |app| {
                app.waiting().len() == 1
            });
            desk.wait(Duration::from_secs(1));
            assert!(desk.app.notice().is_none());
            assert_eq!(asked_by(&desk.app.waiting()[0]), asked_by(&head));
            assert_eq!(desk.app.ai_tool_prompt().unwrap().call, asked_by(&head));
            let calls = usize::from(allow && !writes);
            assert_eq!(desk.calls(), calls);
            let written = desk._fixture.root.join("Other.md").exists();
            assert_eq!(written, allow && writes);

            desk.app
                .act_on_waiting(&head, &WaitingAction::Allow)
                .unwrap();
            let called = desk.folder.path().join("called");
            ai::wait_until(&mut desk.app, "the first call runs", |_| {
                std::fs::read_to_string(&called)
                    .is_ok_and(|noted| noted.lines().count() == calls + 1)
            });
        }
    }
}

/// Stop takes both questions away.
#[test]
fn stop_takes_every_question_away() {
    let (mut desk, head, _queued) = two_questions(false);
    let run = head.run_id().unwrap().to_owned();
    desk.app.stop_ai_run(&run).unwrap();
    orbs::wait_for_runs(&mut desk.app, MEETINGS, 1);
    ai::wait_until(&mut desk.app, "no question is left", |app| {
        app.waiting().is_empty()
    });
    assert!(desk.app.ai_tool_prompt().is_none());
    assert_eq!(desk.calls(), 0);
}

/// A short command that runs as another device takes the run still ends
/// here, with its result and its changes, so that device doesn't run it
/// again. A change or a host that would need your answer stays out, and the
/// result doesn't say that you declined it.
#[test]
fn a_short_command_ends_here_as_the_run_moves() {
    let mut desk = desk(
        |folder| {
            if cfg!(windows) {
                format!(
                    "Set-Content -LiteralPath '{folder}\\started' -Value ''; \
                     curl.exe -s -m 3 http://blocked.example.com/ | Out-Null; \
                     $global:LASTEXITCODE = 0; \
                     Start-Sleep -Seconds 4; \
                     Set-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Drafts\\New.md') -Value 'hi'; \
                     Set-Content -LiteralPath (Join-Path $env:NOURA_WORKSPACE 'Other.md') -Value 'hi'; \
                     Write-Output 'finished'"
                )
            } else {
                format!(
                    "touch '{folder}/started'; \
                     curl -s -m 3 http://blocked.example.com/; sleep 4; \
                     echo hi | tee \"$NOURA_WORKSPACE/Drafts/New.md\" > \"$NOURA_WORKSPACE/Other.md\"; \
                     echo finished"
                )
            }
        },
        Duration::from_secs(600),
    );
    // Its link names a folder only while that exists.
    std::fs::create_dir(desk._fixture.root.join("Drafts")).unwrap();
    let _server = desk.syncs();
    desk.app.send_to_orb(MEETINGS, "Go on.").unwrap();
    let started = desk.folder.path().join("started");
    ai::wait_until(&mut desk.app, "the command runs", |_| started.exists());
    let run = orbs::runs(&desk.app, MEETINGS)[0].id.clone();
    desk.app.hand_over_run(&run, keys(9).device()).unwrap();
    ai::wait_until(&mut desk.app, "the run leaves this device", |app| {
        orbs::orb(app, MEETINGS).state != app_core::AiOrbState::Working
    });
    let root = &desk._fixture.root;
    assert!(root.join("Drafts/New.md").exists());
    assert!(!root.join("Other.md").exists());
    let files: String = crate::support::files_recursive(root)
        .into_iter()
        .map(|(_, bytes)| String::from_utf8_lossy(&bytes).replace('\\', ""))
        .collect();
    assert!(files.contains("\"exit_code\":0"), "{files}");
    assert!(!files.contains("\"running\":true"), "{files}");
    for undecided in ["changes", "hosts"] {
        let note =
            format!("moved to another device before the person decided on these {undecided}");
        assert!(files.contains(&note), "{undecided}: {files}");
    }
    assert!(!files.contains("The person declined"), "{files}");
}

/// Whether a question waits in the workspace's files.
fn asks_on_disk(root: &std::path::Path) -> bool {
    let runs = std::fs::read_dir(root.join(".noura/approvals"));
    runs.into_iter().flatten().flatten().any(|run| {
        std::fs::read_dir(run.path())
            .into_iter()
            .flatten()
            .flatten()
            .any(|file| file.file_name().to_string_lossy().ends_with("-ask.yaml"))
    })
}

/// You press Allow twice before the question goes: the call runs once, and
/// nothing says that it's gone.
#[test]
fn a_second_press_on_allow_changes_nothing() {
    let mut desk = desk(|_| CALL.to_owned(), Duration::from_secs(600));
    let prompt = desk.asks();
    desk.allow(&prompt);
    desk.allow(&prompt);
    desk.told();
    desk.allow(&prompt);
    assert!(desk.app.notice().is_none());
    assert_eq!(desk.calls(), 1);
}

/// How the model reaches the server: a command, or `mcp_call`.
const DOORS: [bool; 2] = [true, false];

/// An Orb in a workspace that syncs, whose run makes one call.
fn synced_desk(code: bool) -> (Desk, Arc<LeaseServer>) {
    let mut desk = desk_with(code, move |request, _| {
        if orbs::has_result(request) {
            Reply::Text("Done.".to_owned())
        } else if code {
            bash(CALL, Duration::from_secs(600))
        } else {
            let arguments: Value = json!({ "name": "ok" });
            Reply::Call(
                "mcp_call".to_owned(),
                json!({ "server": "demo", "tool": "create_widget", "arguments": arguments }),
            )
        }
    });
    let server = desk.syncs();
    (desk, server)
}

#[test]
fn a_question_goes_when_another_device_takes_the_run() {
    for code in DOORS {
        let (mut desk, _server) = synced_desk(code);
        let prompt = desk.asks();
        desk.app
            .hand_over_run(&prompt.run, keys(9).device())
            .unwrap();
        assert!(desk.app.ai_tool_prompt().is_none(), "with commands: {code}");
        desk.allow_in_vain(&prompt);
        ai::wait_until(&mut desk.app, "the run leaves this device", |app| {
            orbs::orb(app, MEETINGS).state != app_core::AiOrbState::Working
        });
        desk.wait(Duration::from_secs(1));
        assert_eq!(desk.calls(), 0, "with commands: {code}");
    }
}

/// Something that a test holds at one point until it lets it go.
#[derive(Clone, Default)]
struct Hold {
    reached: Arc<AtomicBool>,
    released: Arc<AtomicBool>,
}

impl Hold {
    fn here(&self) {
        self.reached.store(true, Ordering::SeqCst);
        while !self.released.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Holds each tool called `tool`.
    fn at(&self, tool: &'static str) -> app_core::AiToolGate {
        let hold = self.clone();
        Arc::new(move |name: &str| {
            if name == tool {
                hold.here();
            }
        })
    }

    fn wait(&self, desk: &mut Desk) {
        ai::wait_until(&mut desk.app, "it's about to happen", |_| {
            self.reached.load(Ordering::SeqCst)
        });
    }

    fn release(&self) {
        self.released.store(true, Ordering::SeqCst);
    }
}

/// Lets go as a failed test drops it, or the app would wait for its thread.
impl Drop for Desk {
    fn drop(&mut self) {
        for hold in &self.holds {
            hold.release();
        }
    }
}

impl Desk {
    fn hold(&mut self) -> Hold {
        let hold = Hold::default();
        self.holds.push(hold.clone());
        hold
    }

    /// Send a message in a new plain chat.
    fn send_plain(&mut self) {
        let chats = self.app.ai_chats("chat");
        let sent = plugin_host::AiRequest {
            chat: chats.create_chat().unwrap().id,
            provider: self.app.ai_providers()[0].id.clone(),
            message: "Go on.".to_owned(),
            tools: Vec::new(),
        };
        chats.send_along(sent).unwrap();
    }

    /// Another device takes the turn of the chat of the run `run`.
    fn lose_chat(&self, server: &LeaseServer, run: &str) {
        let engine = self.app.workspace_engine().unwrap();
        let record = engine.read_object(run).unwrap();
        let chat = record.properties["chat_id"].as_str().unwrap();
        server.take_over(&format!("{chat}/turn/0"), 9);
    }

    /// Time for the next renewal, which hears what the server holds.
    fn renew(&self) {
        self.system
            .set_clock("2026-11-16T14:00:35Z", "America/Toronto");
    }

    fn run_ends(&mut self, run: &str) {
        let engine = self.app.workspace_engine().unwrap();
        ai::wait_until(&mut self.app, "the run ends", |_| {
            engine.read_object(run).unwrap().properties["status"] != "running"
        });
    }

    fn run_leaves(&mut self) {
        ai::wait_until(&mut self.app, "the run leaves this device", |app| {
            orbs::orb(app, MEETINGS).state != app_core::AiOrbState::Working
        });
    }
}

/// Another device takes the turn of the chat, whose run keeps its own lease
/// or, in a plain chat, has none: before you answer a command's question,
/// or right after you allowed its call.
#[test]
fn a_call_stays_here_once_another_device_has_the_chat() {
    for (plain, allows) in [(false, false), (false, true), (true, false), (true, true)] {
        let (mut desk, server) = synced_desk(true);
        let (call, command) = (desk.hold(), desk.hold());
        desk.app.set_ai_tool_gate(Some(call.at("create_widget")));
        // The run can't end, and take the command along, before the call.
        desk.app.set_ai_tool_answered(Some(command.at("bash")));
        if plain {
            desk.send_plain();
        } else {
            desk.app.send_to_orb(MEETINGS, "Go on.").unwrap();
        }
        let prompt = ai::tool_prompt(&mut desk.app);
        if allows {
            desk.allow(&prompt);
            call.wait(&mut desk);
        }
        desk.lose_chat(&server, &prompt.run);
        desk.renew();
        if allows {
            let until = Instant::now() + Duration::from_secs(10);
            while desk.app.ai_run_works(&prompt.run) && Instant::now() < until {
                desk.wait(Duration::from_millis(20));
            }
            call.release();
        } else {
            ai::wait_until(&mut desk.app, "the question goes", |app| {
                app.ai_tool_prompt().is_none()
            });
            desk.allow_in_vain(&prompt);
        }
        desk.wait(Duration::from_secs(1));
        assert_eq!(desk.calls(), 0, "plain: {plain}, allowed: {allows}");
        command.release();
        desk.run_ends(&prompt.run);
    }
}

/// A laptop that slept while a question was open wakes without the server.
/// The turn it had may be another device's by now, so a call that you allow
/// waits until the server says.
#[test]
fn a_call_you_allow_after_sleep_waits_for_the_turn() {
    for taken in [true, false] {
        let (mut desk, server) = synced_desk(true);
        desk.send_plain();
        let prompt = ai::tool_prompt(&mut desk.app);
        server.cut_off.store(true, Ordering::SeqCst);
        if taken {
            desk.lose_chat(&server, &prompt.run);
        }
        desk.system
            .set_clock("2026-11-16T16:00:00Z", "America/Toronto");
        // The command's call counts its ten seconds from the question's end.
        desk.wait(Duration::from_secs(1));
        desk.allow(&prompt);
        desk.wait(Duration::from_secs(3));
        assert_eq!(desk.calls(), 0, "taken: {taken}");
        server.cut_off.store(false, Ordering::SeqCst);
        desk.run_ends(&prompt.run);
        assert_eq!(desk.calls(), usize::from(!taken), "taken: {taken}");
    }
}

/// A plain chat works on without a server, after 10 seconds without one
/// that count from waking. An Orb's run could go on elsewhere, so its call
/// waits.
#[test]
fn offline_a_plain_chats_call_goes_after_a_while() {
    #[derive(Debug, PartialEq)]
    enum Case {
        Awake,
        Slept,
        Refused,
        Orb,
    }
    for case in [Case::Awake, Case::Slept, Case::Refused, Case::Orb] {
        let (mut desk, server) = synced_desk(true);
        if case == Case::Orb {
            desk.app.send_to_orb(MEETINGS, "Go on.").unwrap();
        } else {
            desk.send_plain();
        }
        let prompt = ai::tool_prompt(&mut desk.app);
        let away = if case == Case::Refused {
            &server.refuses
        } else {
            &server.cut_off
        };
        away.store(true, Ordering::SeqCst);
        desk.system
            .set_clock("2026-11-16T14:01:00Z", "America/Toronto");
        desk.wait(Duration::from_secs(12));
        if case == Case::Slept {
            desk.system
                .set_clock("2026-11-16T16:00:00Z", "America/Toronto");
            desk.wait(Duration::from_secs(1));
        }
        desk.allow(&prompt);
        desk.wait(Duration::from_secs(4));
        let goes = matches!(case, Case::Awake | Case::Refused);
        assert_eq!(desk.calls(), usize::from(goes), "{case:?}");
        if case == Case::Orb {
            away.store(false, Ordering::SeqCst);
        }
        desk.run_ends(&prompt.run);
        assert_eq!(desk.calls(), 1, "{case:?}");
    }
}

/// What ends a run here, or takes it away.
#[derive(Debug, Clone, Copy)]
enum Goes {
    Stop,
    StopAll,
    HandedOver,
    ChatTaken,
}

const GOES: [Goes; 4] = [Goes::Stop, Goes::StopAll, Goes::HandedOver, Goes::ChatTaken];

impl Goes {
    fn go(self, desk: &mut Desk, server: &LeaseServer, run: &str) {
        match self {
            Self::Stop => desk.app.stop_ai_run(run).unwrap(),
            Self::StopAll => desk.app.stop_all_orbs().unwrap(),
            Self::HandedOver => desk.app.hand_over_run(run, keys(9).device()).unwrap(),
            Self::ChatTaken => {
                desk.lose_chat(server, run);
                desk.renew();
                let until = Instant::now() + Duration::from_secs(10);
                while desk.app.ai_run_works(run) && Instant::now() < until {
                    desk.wait(Duration::from_millis(20));
                }
            }
        }
    }
}

/// A sandbox that counts the commands it starts.
struct Counting(Arc<dyn Sandbox>, Arc<AtomicUsize>);

impl Sandbox for Counting {
    fn mode(&self) -> Mode {
        self.0.mode()
    }
    fn start(&self, request: StartRequest) -> Result<ProcessId, RuntimeError> {
        self.1.fetch_add(1, Ordering::SeqCst);
        self.0.start(request)
    }
    fn read(
        &self,
        id: ProcessId,
        after: u64,
        most: usize,
        wait: Duration,
    ) -> Result<ReadResponse, RuntimeError> {
        self.0.read(id, after, most, wait)
    }
    fn write(&self, id: ProcessId, bytes: &[u8]) -> Result<WriteStatus, RuntimeError> {
        self.0.write(id, bytes)
    }
    fn close_stdin(&self, id: ProcessId) -> Result<(), RuntimeError> {
        self.0.close_stdin(id)
    }
    fn terminate(&self, id: ProcessId) -> Result<(), RuntimeError> {
        self.0.terminate(id)
    }
    fn forget(&self, id: ProcessId) -> Result<(), RuntimeError> {
        self.0.forget(id)
    }
    fn programs(&self) -> Vec<std::path::PathBuf> {
        self.0.programs()
    }
}

/// The run goes while Noura prepares its command, as while the command's
/// tools download.
#[test]
fn no_command_starts_once_its_run_is_gone() {
    for goes in GOES {
        let mut desk = desk(|_| "true".to_owned(), Duration::from_secs(600));
        let server = desk.syncs();
        let (hold, started) = (desk.hold(), Arc::new(AtomicUsize::new(0)));
        let mut host = real_shell_host();
        let (held, count) = (hold.clone(), started.clone());
        host.sandbox = Arc::new(move |policy, _| {
            held.here();
            let sandbox = Arc::new(orb_runtime::full_access(policy));
            Arc::new(Counting(sandbox, count.clone()))
        });
        desk.app.set_command_host(host);
        desk.app.send_to_orb(MEETINGS, "Go on.").unwrap();
        hold.wait(&mut desk);
        let run = orbs::runs(&desk.app, MEETINGS)[0].id.clone();
        goes.go(&mut desk, &server, &run);
        hold.release();
        desk.run_leaves();
        assert_eq!(started.load(Ordering::SeqCst), 0, "{goes:?}");
    }
}

/// The run goes right after you allowed the model's own write.
#[test]
fn nothing_is_written_once_the_run_is_gone() {
    for goes in GOES {
        let mut desk = desk_with(true, |request, _| {
            if orbs::has_result(request) {
                Reply::Text("Done.".to_owned())
            } else {
                let arguments = json!({ "path": "Other.md", "content": "hi" });
                Reply::Call("write".to_owned(), arguments)
            }
        });
        let server = desk.syncs();
        let hold = desk.hold();
        desk.app.set_ai_tool_gate(Some(hold.at("write")));
        desk.app.send_to_orb(MEETINGS, "Go on.").unwrap();
        let prompt = ai::tool_prompt(&mut desk.app);
        desk.allow(&prompt);
        hold.wait(&mut desk);
        goes.go(&mut desk, &server, &prompt.run);
        hold.release();
        desk.run_leaves();
        assert!(!desk._fixture.root.join("Other.md").exists(), "{goes:?}");
    }
}

/// A service ends here as its run moves, or nothing here could stop it. The
/// record keeps it for the other device.
#[test]
fn a_service_ends_here_as_its_run_moves() {
    let mut desk = desk_with(true, |request, folder| match request.messages.len() {
        0 | 1 => Reply::Call(
            "bash".to_owned(),
            json!({
                "command": if cfg!(windows) {
                    format!(
                        "while ($true) {{ Add-Content -LiteralPath '{folder}\\ticks' -Value 'x'; Start-Sleep -Milliseconds 100 }}"
                    )
                } else {
                    format!("while true; do echo x >> '{folder}/ticks'; sleep 0.1; done")
                },
                "background": { "name": "srv" }
            }),
        ),
        _ => bash(
            if cfg!(windows) {
                "Write-Output 'ok'"
            } else {
                "true"
            },
            Duration::from_secs(60),
        ),
    });
    let _server = desk.syncs();
    desk.app.send_to_orb(MEETINGS, "Go on.").unwrap();
    let ticks = desk.folder.path().join("ticks");
    ai::wait_until(&mut desk.app, "the service works", |_| ticks.exists());
    let run = orbs::runs(&desk.app, MEETINGS)[0].id.clone();
    desk.app.hand_over_run(&run, keys(9).device()).unwrap();
    desk.run_leaves();
    let size = || std::fs::metadata(&ticks).unwrap().len();
    let before = size();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(size(), before, "the service still works");
    let engine = desk.app.workspace_engine().unwrap();
    let services = engine.read_object(&run).unwrap().properties["services"].to_string();
    assert!(services.contains("srv"), "{services}");
}

/// Another device takes the run right after you allowed a command's call.
#[test]
fn a_call_you_allowed_stays_here_once_another_device_has_the_run() {
    let (mut desk, _server) = synced_desk(true);
    let (allowed, moved) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let gate = {
        let (allowed, moved) = (allowed.clone(), moved.clone());
        Arc::new(move |tool: &str| {
            if tool == "create_widget" {
                allowed.store(true, Ordering::SeqCst);
                while !moved.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        })
    };
    desk.app.set_ai_tool_gate(Some(gate));
    let prompt = desk.asks();
    desk.allow(&prompt);
    ai::wait_until(&mut desk.app, "the call is about to start", |_| {
        allowed.load(Ordering::SeqCst)
    });
    desk.app
        .hand_over_run(&prompt.run, keys(9).device())
        .unwrap();
    moved.store(true, Ordering::SeqCst);
    ai::wait_until(&mut desk.app, "a notice", |app| app.notice().is_some());
    desk.says_it_is_gone();
    assert_eq!(desk.calls(), 0);
}

/// The sync server is out of reach for longer than 45 seconds: the call you
/// allow waits until the lease renews, and then runs once.
#[test]
fn a_call_waits_for_a_fresh_lease() {
    for code in DOORS {
        let (mut desk, server) = synced_desk(code);
        let prompt = desk.asks();
        server.cut_off.store(true, Ordering::SeqCst);
        desk.system
            .set_clock("2026-11-16T14:05:00Z", "America/Toronto");
        desk.wait(Duration::from_secs(1));
        desk.allow(&prompt);
        desk.wait(Duration::from_secs(2));
        assert_eq!(desk.calls(), 0, "with commands: {code}");
        server.cut_off.store(false, Ordering::SeqCst);
        desk.told();
        assert_eq!(desk.calls(), 1, "with commands: {code}");
    }
}

/// Callers that are killed while their command goes on. PowerShell's
/// `noura-mcp` is a function, which lives as long as its command.
#[cfg(unix)]
mod killed {
    use super::*;

    impl Desk {
        fn tell(&self, file: &str) {
            std::fs::write(self.folder.path().join(file), "").unwrap();
        }
    }

    /// Waits for the file `name` in `folder`, in the shell.
    fn until(folder: &str, name: &str) -> String {
        format!("while [ ! -e '{folder}/{name}' ]; do sleep 0.05; done")
    }

    /// The caller is killed and the command goes on, as after `timeout`.
    #[test]
    fn a_question_goes_with_its_killed_caller() {
        let mut desk = desk(
            |folder| {
                format!(
                    "{CALL} & caller=$!\n{}\nkill $caller\n{}\necho went on",
                    until(folder, "kill"),
                    until(folder, "end")
                )
            },
            Duration::from_secs(600),
        );
        let prompt = desk.asks();
        desk.tell("kill");
        ai::wait_until(&mut desk.app, "the question goes", |app| {
            app.ai_tool_prompt().is_none() && app.waiting().is_empty()
        });
        // The command still runs, and allowing the old question runs nothing.
        desk.allow_in_vain(&prompt);
        desk.wait(Duration::from_secs(1));
        assert_eq!(desk.calls(), 0);
        desk.tell("end");
        let told = desk.told();
        assert!(told.contains("went on"), "{told}");
        assert!(told.contains(NEVER_RAN), "{told}");
        assert_eq!(desk.calls(), 0);
    }

    /// The command ends while the call it left in the background still waits.
    #[test]
    fn a_question_goes_with_its_command() {
        let mut desk = desk(
            |folder| {
                format!(
                    "{CALL} >/dev/null 2>&1 &\n{}\necho over",
                    until(folder, "end")
                )
            },
            Duration::from_secs(600),
        );
        let prompt = desk.asks();
        desk.tell("end");
        let told = desk.told();
        assert!(told.contains("over"), "{told}");
        assert!(told.contains(NEVER_RAN), "{told}");
        desk.allow_in_vain(&prompt);
        desk.wait(Duration::from_secs(1));
        assert_eq!(desk.calls(), 0);
    }

    /// A command that makes its call again after its caller was killed: the
    /// model hears that the call ran.
    #[test]
    fn a_call_made_again_reads_as_one_that_ran() {
        let mut desk = desk(
            |folder| {
                format!(
                    "{CALL} & caller=$!\n{}\nkill $caller\nsleep 1\n{CALL} >/dev/null",
                    until(folder, "kill")
                )
            },
            Duration::from_secs(600),
        );
        let first = desk.asks();
        desk.tell("kill");
        let second = desk.asks_again(&first);
        desk.allow(&second);
        let told = desk.told();
        assert_eq!(desk.calls(), 1);
        assert!(told.contains("\"same_call_ran\":true"), "{told}");
        assert!(!told.contains("\"unanswered\""), "{told}");
    }

    /// Callers killed with long tool names, and with the Orb's secret in
    /// their arguments: the model still reads the result, without the
    /// secret, and no file holds it.
    #[test]
    fn a_result_shortens_names_and_hides_secrets() {
        let mut desk = desk(
            |folder| {
                format!(
                    "{CALL} & first=$!\n{}\nname=$(head -c 100000 /dev/zero | tr '\\0' x)\n\
                     for n in 1 2 3; do noura-mcp call demo \"$name\" '{{}}' & sleep 1; kill $!; done\n\
                     noura-mcp call demo create_widget \"{{\\\"name\\\":\\\"$DEMO_API_KEY\\\"}}\" & sleep 1; kill $!\n\
                     kill $first; echo end",
                    until(folder, "go")
                )
            },
            Duration::from_secs(600),
        );
        desk.asks();
        desk.tell("go");
        let told = desk.told();
        assert!(told.contains("never_ran_note"), "{told}");
        assert!(told.contains("\"name\":\"$DEMO_API_KEY\""), "{told}");
        assert!(told.chars().count() < 10_000, "{}", told.len());
        assert!(!told.contains(ORB_SECRET));
        for (path, bytes) in crate::support::files_recursive(&desk._fixture.root) {
            let text = String::from_utf8_lossy(&bytes);
            assert!(!text.contains(ORB_SECRET), "{path}");
        }
    }

    /// The caller is killed while the server works on its call.
    #[test]
    fn the_model_reads_that_a_call_ran_without_its_caller() {
        let mut desk = desk(
            |folder| {
                format!(
                    "{CALL} & caller=$!\n{}\nkill $caller\necho went on",
                    until(folder, "called")
                )
            },
            Duration::from_secs(600),
        );
        let script = desk.folder.path().join("server.py");
        let server = std::fs::read_to_string(&script).unwrap();
        let slow = server.replace(
            "        payload = {\n",
            "        import time; time.sleep(3)\n        payload = {\n",
        );
        assert_ne!(server, slow);
        std::fs::write(&script, slow).unwrap();
        let prompt = desk.asks();
        desk.allow(&prompt);
        let told = desk.told();
        assert_eq!(desk.calls(), 1);
        let unanswered = NEVER_RAN.replace("never_ran", "unanswered");
        assert!(told.contains(&unanswered), "{told}");
        assert!(told.contains("\"untrusted\":\"command\""), "{told}");
        assert!(!told.contains("never_ran"), "{told}");
    }

    /// The caller goes while Noura saves your approval.
    #[test]
    fn a_notice_says_that_the_caller_went_as_noura_saved_the_approval() {
        let mut desk = desk(
            |folder| {
                format!(
                    "{CALL} & caller=$!\n{}\nkill $caller\n{}",
                    until(folder, "kill"),
                    until(folder, "end")
                )
            },
            Duration::from_secs(600),
        );
        let prompt = desk.asks();
        let folder = desk.folder.path().to_owned();
        let root = desk._fixture.root.clone();
        desk.app.set_ai_approval_gate(Some(Arc::new(move |_: &str| {
            std::fs::write(folder.join("kill"), "").unwrap();
            let until = Instant::now() + Duration::from_secs(60);
            while asks_on_disk(&root) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
            std::thread::sleep(Duration::from_millis(500));
        })));
        desk.allow(&prompt);
        ai::wait_until(&mut desk.app, "a notice", |app| app.notice().is_some());
        desk.says_it_is_gone();
        assert_eq!(desk.calls(), 0);
        desk.tell("end");
        desk.told();
    }

    /// You press Allow, and the caller goes before the call starts.
    #[test]
    fn allowing_a_call_as_its_caller_goes_runs_nothing() {
        let mut desk = desk(
            |folder| {
                format!(
                    "{CALL} & caller=$!\n{}\nkill $caller\nwait $caller\ntouch '{folder}/killed'\n{}",
                    until(folder, "kill"),
                    until(folder, "end")
                )
            },
            Duration::from_secs(600),
        );
        let (allowed, released) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        let gate = {
            let (allowed, released) = (allowed.clone(), released.clone());
            Arc::new(move |tool: &str| {
                if tool == "create_widget" {
                    allowed.store(true, Ordering::SeqCst);
                    while !released.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
            })
        };
        desk.app.set_ai_tool_gate(Some(gate));
        let prompt = desk.asks();
        desk.app
            .answer_ai_approval(&prompt, Some(ApprovalScope::Once))
            .unwrap();
        ai::wait_until(&mut desk.app, "the call is about to start", |_| {
            allowed.load(Ordering::SeqCst)
        });
        assert!(desk.app.notice().is_none());
        desk.tell("kill");
        let killed = desk.folder.path().join("killed");
        ai::wait_until(&mut desk.app, "the caller is gone", |_| killed.exists());
        // The bridge hears of it through the proxy.
        desk.wait(app_core::patience(Duration::from_secs(2)));
        released.store(true, Ordering::SeqCst);
        ai::wait_until(&mut desk.app, "a notice", |app| app.notice().is_some());
        desk.says_it_is_gone();
        desk.tell("end");
        let told = desk.told();
        assert!(told.contains(NEVER_RAN), "{told}");
        assert_eq!(desk.calls(), 0);
    }
}
