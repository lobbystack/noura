//! Idempotency keys on the tools whose effects leave the workspace (ADR
//! 0013, ADR 0010): a keyed plugin tool receives the same key on a rerun
//! after a takeover and performs its effect once; an unkeyed consequential
//! call that started before a takeover shows the model "may have run",
//! with its key, and asks again before it runs; `git push` without a force
//! option counts as keyed and with `--force` as unkeyed.

use crate::support::{
    FakeSystem, Fixture,
    commands::{Fake, FakeNet, Script},
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
    plugins,
};
use app_core::{AiOrbRunStatus, AiRunStop, App};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn meetings_with(lines: &str) -> Fixture {
    let file = orbs::orb_file(
        MEETINGS,
        lines,
        "You do the task.\n",
        "2026-11-01T10:00:00Z",
    );
    Fixture::new(&[(MEETINGS_FILE, &file)])
}

fn launch(fixture: &Fixture, provider: Arc<Scripted>) -> (App, Arc<FakeSystem>) {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(crate::support::ai::provider(
            "Local", "ollama", "llama3", None,
        ))
        .unwrap();
    }
    (app, system)
}

fn wait_until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    plugins::wait_until(app, what, done);
}

fn wait_for_stop(app: &mut App) {
    wait_until(app, "the run stops", |app| app.ai_runs_stopped() > 0);
    std::thread::sleep(Duration::from_millis(150));
}

#[test]
fn git_push() {
    // A command that pushes without a force option is keyed: after a quit
    // the call runs again with the same key. With `--force` it is not,
    // and the takeover never runs it again by itself.
    for (command, reruns) in [
        ("git push origin main", 2),
        ("git push --force origin main", 1),
    ] {
        let fixture = meetings_with("tools:\n- bash\ncode: true\nfull_access: true\n");
        let provider = || {
            let command = command.to_owned();
            Scripted::new(move |request| {
                if orbs::has_result(request) {
                    Reply::Text("Pushed.".to_owned())
                } else {
                    Reply::Call("bash".to_owned(), serde_json::json!({ "command": command }))
                }
            })
        };
        let starts = Arc::new(Mutex::new(Vec::<String>::new()));
        let host;
        {
            let (mut app, system) = launch(&fixture, provider());
            let starts_fake = starts.clone();
            let fake = Fake::new(&system, move |started| {
                starts_fake.lock().unwrap().push(started.script.clone());
                Script::prints("", 0)
            });
            let net = FakeNet::new("");
            let cmd_host = fake.host(orb_runtime::SandboxStatus::Sandboxed, &net);
            host = Some(cmd_host.clone());
            app.set_command_host(cmd_host);
            app.stop_ai_runs_at(Some(AiRunStop::AfterTool));
            app.send_to_orb(MEETINGS, "Push the branch.").unwrap();
            wait_for_stop(&mut app);
            app.close_window();
        }
        assert_eq!(starts.lock().unwrap().len(), 1, "{command}");
        {
            let (mut app, _) = launch(&fixture, provider());
            if let Some(host) = host {
                app.set_command_host(host);
            }
            app.check_orbs();
            let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
            assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded, "{runs:?}");
            let ran = starts.lock().unwrap().len();
            assert_eq!(ran, reruns, "{command}: ran {ran} times");
            if reruns == 2 {
                assert!(
                    starts
                        .lock()
                        .unwrap()
                        .iter()
                        .all(|script| script.contains(command)),
                    "{:?}",
                    starts.lock().unwrap()
                );
            }
        }
    }
}
