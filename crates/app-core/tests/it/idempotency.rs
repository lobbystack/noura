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
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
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

fn effect_files(root: &std::path::Path) -> Vec<String> {
    let folder = root.join("Effects");
    std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn keyed_calls_run_once() {
    let fixture = meetings_with("tools:\n- probe__effect\nfull_access: true\nwrites:\n- '*'\n");
    let provider = Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Done.".to_owned())
        } else {
            Reply::Call(
                "probe__effect".to_owned(),
                serde_json::json!({ "effect": "send" }),
            )
        }
    });
    // The first device runs the keyed tool, performs its effect once, and
    // quits after the tool returned, before its result reached the chat.
    {
        let (mut app, _) = launch(&fixture, provider.clone());
        let Some(probe) = plugins::folder_for(
            "probe_plugin",
            "probe",
            &[
                "name = \"views\"",
                "name = \"tools\"",
                "name = \"object-types\"",
            ],
        ) else {
            return;
        };
        plugins::install_and_enable(&mut app, probe.path(), "probe");
        app.stop_ai_runs_at(Some(AiRunStop::AfterTool));
        app.send_to_orb(MEETINGS, "Send it.").unwrap();
        wait_for_stop(&mut app);
        app.close_window();
    }
    let effects = effect_files(&fixture.root);
    assert_eq!(effects.len(), 1, "the effect happened once: {effects:?}");
    let record = &orbs::run_files(&fixture.root)[0].1;
    let key_line = record
        .lines()
        .find(|line| line.starts_with("- `probe__effect` · started · key "))
        .unwrap_or_else(|| panic!("{record}"));
    let key = key_line.rsplit(' ').next().unwrap().to_owned();
    assert_eq!(key.len(), 64);

    // The second device takes the run up and runs the keyed call again.
    // The fixture counts effects by key, so it performs nothing new and
    // answers the repeated key as it answered the first.
    let (mut app, _) = launch(&fixture, provider);
    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded, "{runs:?}");
    assert_eq!(
        effect_files(&fixture.root).len(),
        1,
        "the keyed effect ran once across the takeover"
    );
    let results = crate::support::ai::message_files(&fixture.root)
        .into_iter()
        .filter(|text| {
            crate::support::ai::frontmatter(text, "kind").as_deref() == Some("tool-result")
                && crate::support::ai::frontmatter(text, "tool_name").as_deref()
                    == Some("probe__effect")
        })
        .collect::<Vec<_>>();
    assert_eq!(results.len(), 1, "{results:?}");
    assert!(
        crate::support::ai::body(&results[0]).contains("\"performed\":false"),
        "{results:?}"
    );
    assert!(
        crate::support::ai::body(&results[0]).contains(&key),
        "the repeated call got the same key: {results:?}"
    );
    let record = &orbs::run_files(&fixture.root)[0].1;
    assert!(
        record.contains(&format!("- `probe__effect` · completed · key {key}")),
        "the activity log keeps the call's key with its result: {record}"
    );
}

#[test]
fn unkeyed_calls_ask_again() {
    let fixture = meetings_with("tools:\n- probe__echo\nwrites:\n- '*'\n");
    // The first device starts the unkeyed consequential call and quits
    // after it ran, before its result reached the chat.
    let first_provider = Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Done.".to_owned())
        } else {
            Reply::Call(
                "probe__echo".to_owned(),
                serde_json::json!({ "text": "send once" }),
            )
        }
    });
    {
        let (mut app, _) = launch(&fixture, first_provider);
        let Some(probe) = plugins::folder_for(
            "probe_plugin",
            "probe",
            &["name = \"views\"", "name = \"tools\""],
        ) else {
            return;
        };
        plugins::install_and_enable(&mut app, probe.path(), "probe");
        app.stop_ai_runs_at(Some(AiRunStop::AfterTool));
        app.send_to_orb(MEETINGS, "Send the message.").unwrap();
        // The probe's echo doesn't declare its effect, so the first call
        // asks; allow it once.
        wait_until(&mut app, "the first call asks", |app| {
            app.ai_tool_prompt().is_some()
        });
        let prompt = crate::support::ai::tool_prompt(&mut app);
        app.answer_ai_tool(&prompt, true);
        wait_for_stop(&mut app);
        app.close_window();
    }
    let records = orbs::run_files(&fixture.root);
    let run_id = records[0]
        .0
        .rsplit('/')
        .next()
        .unwrap()
        .trim_end_matches(".md")
        .to_owned();
    let key = workspace_format::orb::call_key(&run_id, 1, "call_1");

    // The second device settles the started call as "may have run", with
    // its key, and the model asks again; the retry asks for approval
    // before it runs.
    let retried = Arc::new(AtomicUsize::new(0));
    let provider = Scripted::new({
        let retried = retried.clone();
        move |request| {
            let results = request
                .messages
                .iter()
                .filter(|message| message.starts_with("tool: result"))
                .count();
            if results == 0 {
                Reply::Call(
                    "probe__echo".to_owned(),
                    serde_json::json!({ "text": "send once" }),
                )
            } else if results == 1
                && request
                    .messages
                    .iter()
                    .any(|message| message.contains("may_have_run"))
            {
                retried.fetch_add(1, Ordering::SeqCst);
                Reply::Call(
                    "probe__echo".to_owned(),
                    serde_json::json!({ "text": "send again" }),
                )
            } else {
                Reply::Text("Done.".to_owned())
            }
        }
    });
    let (mut app, _) = launch(&fixture, provider);
    app.check_orbs();
    wait_until(&mut app, "the retry asks again", |app| {
        app.ai_tool_prompt().is_some()
    });
    let results = crate::support::ai::message_files(&fixture.root)
        .into_iter()
        .filter(|text| {
            crate::support::ai::frontmatter(text, "kind").as_deref() == Some("tool-result")
                && crate::support::ai::frontmatter(text, "tool_name").as_deref()
                    == Some("probe__echo")
        })
        .collect::<Vec<_>>();
    assert_eq!(results.len(), 1, "{results:?}");
    let body = crate::support::ai::body(&results[0]);
    assert!(body.contains("may have run"), "{body}");
    assert!(body.contains(&key), "{body}");
    // The model asked again; the consequential call asks for approval.
    assert!(app.ai_tool_prompt().is_some(), "the retry asks again");
    let prompt = crate::support::ai::tool_prompt(&mut app);
    app.answer_ai_tool(&prompt, true);
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded, "{runs:?}");
    assert_eq!(retried.load(Ordering::SeqCst), 1, "the model retried once");
    let results = crate::support::ai::message_files(&fixture.root)
        .into_iter()
        .filter(|text| {
            crate::support::ai::frontmatter(text, "kind").as_deref() == Some("tool-result")
                && crate::support::ai::frontmatter(text, "tool_name").as_deref()
                    == Some("probe__echo")
        })
        .collect::<Vec<_>>();
    assert_eq!(results.len(), 2, "the approved retry ran: {results:?}");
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
        let fixture = meetings_with("tools:\n- noura__run\ncode: true\nfull_access: true\n");
        let provider = || {
            let command = command.to_owned();
            Scripted::new(move |request| {
                if orbs::has_result(request) {
                    Reply::Text("Pushed.".to_owned())
                } else {
                    Reply::Call(
                        "noura__run".to_owned(),
                        serde_json::json!({ "command": command }),
                    )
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
