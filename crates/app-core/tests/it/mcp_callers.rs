//! A command's call through `noura-mcp` runs only while the program that
//! made it still waits. You can take longer to answer than the program
//! lives: `timeout` ends it, the command's own limit does, or the command
//! goes on without it. The question then goes, and allowing it runs
//! nothing.

use std::sync::Arc;
use std::time::{Duration, Instant};

use app_core::{AiToolPrompt, App, PluginAction, approvals::ApprovalScope};
use serde_json::json;

use crate::{
    mcp_bridge::{MOCK_MCP_SERVER, SECRET, demo_config, real_shell_host},
    support::{
        FakeSystem, Fixture, ai,
        orbs::{self, MEETINGS, MEETINGS_FILE, MEMORY_FILE, Reply, Scripted},
    },
};

/// A call that asks, as its words in a command.
const CALL: &str = "noura-mcp call demo create_widget '{\"name\":\"ok\"}'";

struct Desk {
    app: App,
    provider: Arc<Scripted>,
    /// Holds the server, and `called`, where it notes each call.
    folder: tempfile::TempDir,
    system: Arc<FakeSystem>,
    _fixture: Fixture,
}

/// An Orb with an MCP server that notes its calls, whose run makes
/// `command` in the folder of the desk, with `limit` as its time limit. The
/// proxy closes idle connections after a second.
fn desk(command: impl Fn(&str) -> String, limit: Duration) -> Desk {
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
        "memory: '[[Memory]]'\ntools:\n- '*'\nreads: []\nconnectors:\n- demo\ncode: true\napproval: auto\n",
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
    let command = command(folder.path().to_str().unwrap());
    let provider = Scripted::new(move |request| {
        if request.messages.len() < 2 {
            Reply::Call(
                "bash".to_owned(),
                json!({ "command": command, "timeout_ms": limit.as_millis() as u64 }),
            )
        } else {
            Reply::Text("Done.".to_owned())
        }
    });
    app.set_ai_client(provider.clone());
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    Desk {
        app,
        provider,
        folder,
        system,
        _fixture: fixture,
    }
}

impl Desk {
    /// Start the run, and give the question its command's call asks.
    fn asks(&mut self) -> AiToolPrompt {
        self.app.send_to_orb(MEETINGS, "Go on.").unwrap();
        let prompt = ai::tool_prompt(&mut self.app);
        assert_eq!(prompt.title, "Use Server demo: create_widget");
        prompt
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

const NEVER_RAN: &str = "\"never_ran\":[\"demo/create_widget\"]";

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

/// Callers that are killed while their command goes on. PowerShell's
/// `noura-mcp` is a function, which lives as long as its command.
#[cfg(unix)]
mod killed {
    use std::sync::atomic::{AtomicBool, Ordering};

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
