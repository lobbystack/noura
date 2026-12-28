//! Remote-controlled Orbs over synced workspaces (Phase 2): a `ClientOnly`
//! phone queues a run, requests cancellation, discovers pending tool-call
//! asks written under `.noura/approvals/<run-id>/<call-id>-ask.yaml`, and
//! signs durable Allow or Deny records; the desktop executor claims the run
//! lease, executes, wakes on Allow/Deny/Stop, cleans up `-ask.yaml`, and
//! closes the lease.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_core::{
    AiOrbRunStatus, App, ExecutorKind, ExecutorPresence, ExecutorRole, LeaseError, LeaseSite,
    LeaseTransport, RunLocation, approvals::ApprovalScope, i18n::Lang,
};
use serde_json::json;
use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::records::{LeaseState, RunLease, Signed, lease_id, transition};
use sync_protocol::types::{Id, SecretKey};
use workspace_format::grants::{approval_path, pending_ask_path};
use workspace_format::orb::{self, RunStatus};

use crate::support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
    plugins,
};

const WORKSPACE: Id = Id([0x5a; 16]);
const ACCOUNT: Id = Id([0xa1; 16]);

fn keys(seed: u8) -> DeviceKeys {
    DeviceKeys::from_seeds(&SecretKey([seed; 32]), SecretKey([!seed; 32]))
}

#[derive(Default)]
struct LeaseServer {
    held: Mutex<HashMap<Id, Signed<RunLease>>>,
    accepted: Mutex<Vec<Signed<RunLease>>>,
    /// What happens elsewhere while the next lease is being taken.
    meanwhile: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl LeaseServer {
    /// The records of the leases of the Orb's runs, as `app` lists them. The
    /// turns of their chats are leases of their own.
    fn accepted(&self, app: &App) -> Vec<(u64, LeaseState, Option<Id>)> {
        let runs: Vec<Id> = orbs::runs(app, MEETINGS)
            .iter()
            .map(|run| lease_id(&WORKSPACE, &run.id))
            .collect();
        self.accepted
            .lock()
            .unwrap()
            .iter()
            .filter(|record| runs.contains(&record.body.lease))
            .map(|record| (record.body.epoch, record.body.state, record.body.holder))
            .collect()
    }

    fn current(&self, lease: Id) -> Option<Signed<RunLease>> {
        self.held.lock().unwrap().get(&lease).cloned()
    }
}

impl LeaseTransport for LeaseServer {
    fn put(&self, record: &Signed<RunLease>) -> Result<(), LeaseError> {
        if let Some(meanwhile) = self.meanwhile.lock().unwrap().take() {
            meanwhile();
        }
        let mut held = self.held.lock().unwrap();
        let current = held.get(&record.body.lease);
        if current == Some(record) {
            return Ok(());
        }
        if transition(current, false, &record.body).is_none() {
            return Err(LeaseError::Conflict(current.cloned().map(Box::new)));
        }
        held.insert(record.body.lease, record.clone());
        self.accepted.lock().unwrap().push(record.clone());
        Ok(())
    }

    fn get(&self, _: Id, lease: Id) -> Result<Option<Signed<RunLease>>, LeaseError> {
        Ok(self.held.lock().unwrap().get(&lease).cloned())
    }
}

fn site(server: &Arc<LeaseServer>, keys: DeviceKeys) -> LeaseSite {
    LeaseSite {
        workspace: WORKSPACE,
        account: ACCOUNT,
        devices: BTreeMap::from([(keys.device(), keys.signing().public())]),
        keys,
        transport: server.clone(),
    }
}

fn fixture() -> Fixture {
    let orb = orbs::orb_file(
        MEETINGS,
        "tools:\n- '*'\nreads:\n- '[[Public]]'\nwrites:\n- '*'\n",
        "Follow up carefully.\n",
        "2026-11-01T10:00:00Z",
    );
    Fixture::new(&[
        (MEETINGS_FILE, &orb),
        (
            "Notes/Public.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8a\ntype: note\n---\nPublic.\n",
        ),
        (
            "Notes/Secret.md",
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8b\ntype: note\n---\nTop secret.\n",
        ),
    ])
}

fn reading_secret() -> Arc<Scripted> {
    Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("All done.".to_owned())
        } else {
            Reply::Call("read".to_owned(), json!({ "path": "Notes/Secret.md" }))
        }
    })
}

fn desktop(fixture: &Fixture, provider: Arc<Scripted>) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-12-20T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_executor_role(ExecutorRole::Local);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    app
}

fn phone(fixture: &Fixture, server: Option<&Arc<LeaseServer>>) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-12-20T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_executor_role(ExecutorRole::ClientOnly);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    if let Some(server) = server {
        app.set_lease_site(Some(site(server, keys(8))));
    }
    app
}

fn read_run_record(fixture: &Fixture, run_id: &str) -> orb::OrbRun {
    let engine = local_core::WorkspaceEngine::open_with_app_data(
        &fixture.root,
        tempfile::tempdir().unwrap().path(),
    )
    .unwrap();
    let object = engine.read_object(run_id).expect("run record exists");
    orb::read_orb_run(&object).expect("valid orb-run")
}

#[test]
fn client_only_refuses_unsynced_orb_run() {
    let fixture = fixture();
    let mut phone = phone(&fixture, None);
    let err = phone
        .send_to_orb(MEETINGS, "Read the secret.")
        .expect_err("unsynced phone must refuse");
    assert_eq!(
        err.message,
        "Orbs run on a paired computer or runner, not on this phone."
    );
}

#[test]
fn phone_queues_desktop_claims_and_approves_remotely() {
    let fixture = fixture();
    let server = Arc::new(LeaseServer::default());
    let desktop_keys = keys(7);
    let desktop_device = desktop_keys.device();

    let mut phone = phone(&fixture, Some(&server));
    let mut desktop = desktop(&fixture, reading_secret());
    desktop.set_lease_site(Some(site(&server, desktop_keys)));

    let queued = phone
        .send_to_orb(MEETINGS, "Read the secret note.")
        .expect("synced phone queues run");
    let record = read_run_record(&fixture, &queued.id);
    assert_eq!(record.status, RunStatus::Queued);
    assert!(!record.stop_requested);
    let home = phone.orbs_home().unwrap();
    assert_eq!(home.running.len(), 1);
    assert_eq!(home.running[0].id, queued.id);

    // Desktop claims the queued run, acquires the lease, and pauses on approval.
    desktop.check_orbs();
    plugins::wait_until(&mut desktop, "desktop pauses at approval gate", |app| {
        !app.ai_waiting_approvals().is_empty()
    });
    let desktop_prompt = desktop.ai_waiting_approvals().remove(0);
    let ask_rel = pending_ask_path(&queued.id, &desktop_prompt.call);
    assert!(
        fixture.root.join(&ask_rel).exists(),
        "expected pending ask file at {ask_rel}"
    );
    let lease = server
        .current(lease_id(&WORKSPACE, &queued.id))
        .expect("desktop claimed lease");
    assert_eq!(lease.body.state, LeaseState::Held);
    assert_eq!(lease.body.holder, Some(desktop_device));

    // Phone discovers the pending ask from disk and signs Allow (Once).
    let remote_prompts = phone.ai_waiting_approvals();
    assert_eq!(remote_prompts.len(), 1);
    assert_eq!(remote_prompts[0].run, queued.id);
    assert_eq!(remote_prompts[0].call, desktop_prompt.call);
    phone
        .answer_ai_approval(&remote_prompts[0], Some(ApprovalScope::Once))
        .expect("phone signs remote approval");
    assert!(
        fixture
            .root
            .join(approval_path(&queued.id, &desktop_prompt.call))
            .exists()
    );

    // Desktop wakes, completes the run, cleans up `-ask.yaml`, and closes the lease.
    plugins::wait_until(&mut desktop, "desktop finishes approved run", |app| {
        app.orb_runs(MEETINGS, 10).is_ok_and(|runs| {
            runs.iter()
                .any(|r| r.id == queued.id && r.status == AiOrbRunStatus::Succeeded)
        })
    });
    assert!(!fixture.root.join(&ask_rel).exists(), "ask file cleaned up");
    assert_eq!(
        server.accepted(&desktop),
        [
            (1, LeaseState::Held, Some(desktop_device)),
            (2, LeaseState::Closed, None),
        ]
    );
    let chat = desktop
        .workspace_engine()
        .unwrap()
        .read_chat(&queued.chat)
        .unwrap();
    assert!(
        chat.messages
            .iter()
            .any(|m| m.content.contains("Top secret.")),
        "approved read should succeed"
    );
}

#[test]
fn phone_queues_desktop_claims_and_denies_remotely() {
    let fixture = fixture();
    let server = Arc::new(LeaseServer::default());
    let desktop_keys = keys(7);
    let desktop_device = desktop_keys.device();

    let mut phone = phone(&fixture, Some(&server));
    let mut desktop = desktop(&fixture, reading_secret());
    desktop.set_lease_site(Some(site(&server, desktop_keys)));

    let queued = phone
        .send_to_orb(MEETINGS, "Read the secret note.")
        .expect("synced phone queues run");
    desktop.check_orbs();
    plugins::wait_until(&mut desktop, "desktop pauses at approval gate", |app| {
        !app.ai_waiting_approvals().is_empty()
    });

    // Phone discovers the ask and durably signs `scope: denied`.
    let remote_prompts = phone.ai_waiting_approvals();
    assert_eq!(remote_prompts.len(), 1);
    let call_id = remote_prompts[0].call.clone();
    phone
        .answer_ai_approval(&remote_prompts[0], None)
        .expect("phone signs durable denial");
    let decision_bytes = fixture.read(&approval_path(&queued.id, &call_id));
    let decision_text = String::from_utf8(decision_bytes).unwrap();
    assert!(
        decision_text.contains("scope: denied\n"),
        "expected durable denial record, got:\n{decision_text}"
    );
    assert!(
        phone.ai_waiting_approvals().is_empty(),
        "denied ask must disappear from phone waiting list"
    );

    // Desktop receives Denied without executing the tool and closes the lease.
    plugins::wait_until(&mut desktop, "desktop finishes after denial", |app| {
        app.orb_runs(MEETINGS, 10).is_ok_and(|runs| {
            runs.iter()
                .any(|r| r.id == queued.id && r.status == AiOrbRunStatus::Succeeded)
        })
    });
    assert!(
        !fixture
            .root
            .join(pending_ask_path(&queued.id, &call_id))
            .exists(),
        "ask file cleaned up"
    );
    assert_eq!(
        server.accepted(&desktop),
        [
            (1, LeaseState::Held, Some(desktop_device)),
            (2, LeaseState::Closed, None),
        ]
    );
    let chat = desktop
        .workspace_engine()
        .unwrap()
        .read_chat(&queued.chat)
        .unwrap();
    assert!(
        !chat
            .messages
            .iter()
            .any(|m| m.content.contains("Top secret.")),
        "denied read must never execute"
    );
}

#[test]
fn phone_stops_queued_and_running_orb_runs_remotely() {
    let fixture = fixture();
    let server = Arc::new(LeaseServer::default());
    let desktop_keys = keys(7);
    let desktop_device = desktop_keys.device();

    let mut phone = phone(&fixture, Some(&server));
    let mut desktop = desktop(&fixture, reading_secret());
    desktop.set_lease_site(Some(site(&server, desktop_keys)));

    // 1. Stop a queued run before any executor picks it up.
    let queued_only = phone
        .send_to_orb(MEETINGS, "Never mind.")
        .expect("phone queues run");
    phone
        .stop_ai_run(&queued_only.id)
        .expect("phone cancels queued run");
    let stopped = read_run_record(&fixture, &queued_only.id);
    assert_eq!(stopped.status, RunStatus::Cancelled);
    assert!(!stopped.stop_requested);

    // 2. Stop a run already executing and waiting at an approval gate on desktop.
    let running = phone
        .send_to_orb(MEETINGS, "Read the secret note.")
        .expect("phone queues second run");
    desktop.check_orbs();
    plugins::wait_until(&mut desktop, "desktop pauses at approval gate", |app| {
        !app.ai_waiting_approvals().is_empty()
    });
    let call_id = desktop.ai_waiting_approvals()[0].call.clone();
    assert!(
        fixture
            .root
            .join(pending_ask_path(&running.id, &call_id))
            .exists(),
        "ask file exists while waiting"
    );
    // The desktop clears the request as it cancels, so it waits until the
    // record was read.
    desktop.hold_remote_ai_stops(true);
    phone
        .stop_ai_run(&running.id)
        .expect("phone requests remote stop");
    let asked = read_run_record(&fixture, &running.id);
    assert!(asked.stop_requested, "stop_requested persisted on orb-run");
    assert_eq!(asked.status, RunStatus::Running);
    desktop.hold_remote_ai_stops(false);

    plugins::wait_until(&mut desktop, "desktop cancels on remote stop", |app| {
        app.orb_runs(MEETINGS, 10).is_ok_and(|runs| {
            runs.iter()
                .any(|r| r.id == running.id && r.status == AiOrbRunStatus::Cancelled)
        })
    });
    let cancelled = read_run_record(&fixture, &running.id);
    assert_eq!(cancelled.status, RunStatus::Cancelled);
    assert!(!cancelled.stop_requested);
    assert!(
        !fixture
            .root
            .join(pending_ask_path(&running.id, &call_id))
            .exists(),
        "ask file cleaned up on stop"
    );
    let lease_deadline = std::time::Instant::now() + Duration::from_secs(5);
    while server.accepted(&desktop).len() < 2 && std::time::Instant::now() < lease_deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        server.accepted(&desktop),
        [
            (1, LeaseState::Held, Some(desktop_device)),
            (2, LeaseState::Closed, None),
        ]
    );
}

#[test]
fn executor_presence_surfaces_online_places() {
    let fixture = fixture();
    let server = Arc::new(LeaseServer::default());
    let mut phone = phone(&fixture, Some(&server));
    let studio_id = keys(9).device().to_hex();
    phone.set_executor_presence(vec![ExecutorPresence {
        device_id: studio_id.clone(),
        label: "Studio Mac".to_owned(),
        kind: ExecutorKind::Desktop,
        sandboxed: true,
        active_runs: 1,
    }]);
    let home = phone.orbs_home().unwrap();
    assert!(home.places.iter().any(|place| matches!(
        place,
        RunLocation::Device { id, name } if id == &studio_id && name == "Studio Mac"
    )));
    phone.set_executor_presence(Vec::new());
    let home_after = phone.orbs_home().unwrap();
    assert!(
        !home_after
            .places
            .iter()
            .any(|place| matches!(place, RunLocation::Device { id, .. } if id == &studio_id))
    );
}

/// While the desktop works in a chat, a plugin on the phone sees the run as
/// its record and its messages say, names the desktop, and stops it.
/// Looking at the chat settles nothing the desktop still writes.
#[test]
fn a_run_the_desktop_works_on_reads_and_stops_from_the_phone() {
    let fixture = fixture();
    let server = Arc::new(LeaseServer::default());
    let desktop_keys = keys(7);
    let device = desktop_keys.device().to_hex();
    let mut phone = phone(&fixture, Some(&server));
    let mut desktop = desktop(&fixture, reading_secret());
    desktop.set_lease_site(Some(site(&server, desktop_keys)));
    let run = phone
        .send_to_orb(MEETINGS, "Read the secret note.")
        .unwrap();
    desktop.check_orbs();
    plugins::wait_until(&mut desktop, "desktop pauses at approval gate", |app| {
        !app.ai_waiting_approvals().is_empty()
    });
    let place = |app: &App| {
        let view = app.ai_chats("orbs").read_run_view(&run.id).unwrap();
        view.row.place.unwrap()
    };
    assert_eq!(place(&desktop).id, app_core::copy::THIS_DEVICE);
    assert_eq!(
        place(&phone).name,
        format!("Computer {}", &device[..8]),
        "a computer that's offline"
    );
    phone.set_executor_presence(vec![ExecutorPresence {
        device_id: device.clone(),
        label: "Studio Mac".to_owned(),
        kind: ExecutorKind::Desktop,
        sandboxed: true,
        active_runs: 1,
    }]);
    assert_eq!(place(&phone).id, device);
    let chip = |app: &App| {
        let menu = app.run_move_menu(&run.id).unwrap();
        [Lang::En, Lang::Fr, Lang::Es].map(|lang| menu.chip(app_core::Platform::MacOs, lang))
    };
    assert_eq!(
        chip(&phone),
        [
            "Running on Studio Mac",
            "En cours sur Studio Mac",
            "En ejecución en Studio Mac",
        ]
    );
    assert_eq!(chip(&desktop)[0], "This Mac");

    let chats = phone.ai_chats("orbs");
    let status = |app: &App| {
        let engine = app.workspace_engine().unwrap();
        let read = engine.read_chat(&run.chat).unwrap();
        let call = read
            .messages
            .iter()
            .find(|message| message.tool_name.as_deref() == Some("read"));
        call.unwrap().status.clone()
    };
    let before = status(&desktop);
    assert_eq!(before, local_core::ChatMessageStatus::InProgress);
    chats.read_chat(&run.chat).unwrap();
    assert_eq!(
        chats.read_run(&run.id).unwrap().status,
        plugin_host::AiRunStatus::Streaming
    );
    let flow = chats.chat_flow(&run.chat, "en-US").unwrap();
    let Some(plugin_host::AiFlowItem::Steps(line)) = flow.last() else {
        panic!("the chat ends with what the run does: {flow:?}");
    };
    assert_eq!(line.state, plugin_host::AiStepState::Running);
    assert_eq!(line.words, "Reading Notes/Secret.md");
    assert_eq!(status(&desktop), before);

    chats.stop(&run.id).unwrap();
    plugins::wait_until(&mut desktop, "desktop cancels on remote stop", |app| {
        app.orb_runs(MEETINGS, 10)
            .is_ok_and(|runs| runs[0].status == AiOrbRunStatus::Cancelled)
    });
    plugins::wait_until(&mut phone, "the phone reads that it ended", |app| {
        let ended = app.ai_chats("orbs").read_run(&run.id).is_err();
        ended && chip(app)[0] == "Studio Mac"
    });
}

/// A computer that opens a workspace takes up no run another one works on:
/// not a plain chat's, and not one of an Orb it may not run. One without an
/// ID can't tell whose they are, and settles them as its own.
#[test]
fn a_computer_that_opens_leaves_the_runs_of_another() {
    let runs = [
        ("orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b", orb::DEFAULT_ORB_ID),
        ("orb-run_01jd8x3k9q2m7v4c6b1n0p5r8c", MEETINGS),
    ];
    for synced in [true, false] {
        let fixture = fixture();
        for (id, orb) in runs {
            let record = format!(
                "---\nid: {id}\ntype: orb-run\norb_id: {orb}\n\
                 chat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\nstarted_by: you\n\
                 status: running\nexecutor: {}\nstarted: 2026-12-20T14:00:00Z\n---\n",
                "ab".repeat(16),
            );
            crate::support::write(
                &fixture.root,
                &format!("Chats/Runs/{id}.md"),
                record.as_bytes(),
            );
        }
        let provider = reading_secret();
        let mut app = desktop(&fixture, provider.clone());
        app.set_device_id(synced.then(|| "cd".repeat(16)));
        app.check_orbs();
        let expected = if synced {
            RunStatus::Running
        } else {
            RunStatus::Interrupted
        };
        for (id, _) in runs {
            assert_eq!(read_run_record(&fixture, id).status, expected, "{id}");
        }
        assert!(provider.requests().is_empty());
    }
}

/// A plain chat's run on another computer is Chat's own there too.
#[test]
fn only_chat_reaches_a_plain_chats_run_on_another_computer() {
    let id = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b";
    let record = format!(
        "---\nid: {id}\ntype: orb-run\norb_id: {}\n\
         chat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\nstarted_by: you\nstatus: running\n\
         executor: {}\nstarted: 2026-12-20T14:00:00Z\n---\n",
        orb::DEFAULT_ORB_ID,
        "ab".repeat(16),
    );
    let fixture = Fixture::new(&[(&format!("Chats/Runs/{id}.md"), record.as_bytes())]);
    let app = phone(&fixture, None);
    let chat = app.ai_chats("chat");
    assert!(chat.read_run(id).is_ok());
    let other = app.ai_chats("orbs");
    assert!(other.read_run(id).is_err());
    assert!(other.stop(id).is_err());
    assert!(!read_run_record(&fixture, id).stop_requested);
    chat.stop(id).unwrap();
    assert!(read_run_record(&fixture, id).stop_requested);
}

/// A phone queues a message for the desktop with its files beside the
/// thread it starts, and one it can't queue leaves nothing.
#[test]
fn a_message_a_phone_queues_has_its_files_in_the_thread() {
    let fixture = fixture();
    let path = fixture.outside().join("a.txt");
    std::fs::write(&path, b"a").unwrap();
    let mut alone = phone(&fixture, None);
    alone.attach_file("orbs", MEETINGS, &path).unwrap();
    let send = |app: &App| app.ai_chats("orbs").send_to_orb(MEETINGS, "Go");
    send(&alone).unwrap_err();
    let files = crate::support::files_recursive(&fixture.root);
    assert!(!files.iter().any(|(path, _)| path.starts_with("Chats/")));
    assert_eq!(alone.attachments("orbs", MEETINGS).len(), 1);
    drop(alone);

    let server = Arc::new(LeaseServer::default());
    let mut phone = phone(&fixture, Some(&server));
    phone.attach_file("orbs", MEETINGS, &path).unwrap();
    let run = send(&phone).unwrap();
    assert!(phone.attachments("orbs", MEETINGS).is_empty());
    let engine = phone.workspace_engine().unwrap();
    let copy = format!("{}/files/a.txt", engine.chat_folder(&run.chat).unwrap());
    assert_eq!(fixture.read(&copy), b"a");
    let read = engine.read_chat(&run.chat).unwrap();
    assert_eq!(read.chat.orb_id.as_deref(), Some(MEETINGS));
    assert_eq!(
        read.messages[0].content.trim(),
        format!("Go\n\n![[{copy}]]")
    );
    // The thread is the Orb's from now on.
    assert_eq!(send(&phone).unwrap().chat, run.chat);
}

#[test]
fn a_message_from_the_phone_joins_the_run_the_desktop_works_on() {
    let fixture = fixture();
    let server = Arc::new(LeaseServer::default());
    let provider = reading_secret();
    let mut phone = phone(&fixture, Some(&server));
    let mut desktop = desktop(&fixture, provider.clone());
    desktop.set_lease_site(Some(site(&server, keys(7))));

    let first = phone
        .send_to_orb(MEETINGS, "Read the secret note.")
        .unwrap();
    desktop.check_orbs();
    plugins::wait_until(&mut desktop, "desktop pauses at approval gate", |app| {
        !app.ai_waiting_approvals().is_empty()
    });
    let second = phone.send_to_orb(MEETINGS, "Keep it short.").unwrap();
    assert_ne!(second.id, first.id);
    let waits = phone.ai_chats("orbs").pending_messages(&first.chat);
    assert_eq!(waits.unwrap().len(), 1);

    let prompt = desktop.ai_waiting_approvals().remove(0);
    desktop
        .answer_ai_approval(&prompt, Some(ApprovalScope::Once))
        .unwrap();
    plugins::wait_until(&mut desktop, "desktop finishes the run", |app| {
        app.orb_runs(MEETINGS, 10).is_ok_and(|runs| {
            runs.iter()
                .any(|run| run.id == first.id && run.status == AiOrbRunStatus::Succeeded)
        })
    });
    // The run took it after the read's result, so nothing answers it twice.
    let record = read_run_record(&fixture, &second.id);
    assert_eq!(record.status, RunStatus::Cancelled);
    desktop.check_orbs();
    crate::support::settle(&mut desktop);
    std::thread::sleep(Duration::from_millis(300));
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    let roles: Vec<&str> = requests[1]
        .messages
        .iter()
        .map(|message| message.split(':').next().unwrap())
        .collect();
    assert_eq!(roles[roles.len() - 2..], ["tool", "user"]);
    let engine = desktop.workspace_engine().unwrap();
    let chat = engine.read_chat(&first.chat).unwrap();
    let mine: Vec<_> = chat
        .messages
        .iter()
        .filter(|message| message.content.trim() == "Keep it short.")
        .collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].run_id, first.id);
    assert!(mine[0].given().is_some());
}

/// A stop that reaches the computer after it listed the queued runs, but
/// before it claims this one, still stops it.
#[test]
fn a_stop_that_lands_while_a_computer_claims_the_run_still_stops_it() {
    for stop in [
        vec![("status", json!("cancelled"))],
        vec![("stop_requested", json!(true))],
    ] {
        let fixture = fixture();
        let server = Arc::new(LeaseServer::default());
        let mut phone = phone(&fixture, Some(&server));
        let provider = Scripted::new(|_| Reply::Text("All done.".to_owned()));
        let mut desktop = desktop(&fixture, provider.clone());
        desktop.set_lease_site(Some(site(&server, keys(7))));
        let queued = phone
            .send_to_orb(MEETINGS, "Never mind.")
            .expect("phone queues run");

        let engine = phone.workspace_engine().unwrap();
        let run = queued.id.clone();
        *server.meanwhile.lock().unwrap() = Some(Box::new(move || {
            engine
                .update_run_record(&run, None, |record| {
                    for (name, value) in stop {
                        record.properties.insert(name.to_owned(), value);
                    }
                })
                .expect("the stop lands");
        }));
        desktop.check_orbs();
        crate::support::settle(&mut desktop);
        assert!(server.meanwhile.lock().unwrap().is_none(), "it was claimed");

        let record = read_run_record(&fixture, &queued.id);
        assert_eq!(record.status, RunStatus::Cancelled);
        assert!(!record.stop_requested);
        assert_eq!(record.step, 0, "the model never answered");
        let lease = server
            .current(lease_id(&WORKSPACE, &queued.id))
            .expect("the claim took a lease");
        assert_eq!(lease.body.state, LeaseState::Closed);
    }
}

/// An Orb you write to from a phone runs on a computer, with that
/// computer's provider. So with none connected on the phone, the Orb's
/// message box takes the message, and only a computer's asks for one.
#[test]
fn a_phone_without_a_provider_still_writes_to_an_orb() {
    use app_core::{InputValue, PluginEvent, PluginPlace, ViewKind};
    let Some(plugin) = ai::orbs_folder() else {
        return;
    };
    for role in [ExecutorRole::ClientOnly, ExecutorRole::Local] {
        let fixture = fixture();
        let server = Arc::new(LeaseServer::default());
        let mut app = phone(&fixture, Some(&server));
        app.set_executor_role(role);
        plugins::install_and_enable(&mut app, plugin.path(), "orbs");
        assert!(app.ai_providers().is_empty());
        app.send_plugin_event(
            &PluginPlace::Sidebar(ai::ORBS_PAGE.to_owned()),
            &PluginEvent::Selected(app_core::Target {
                node: "orbs".to_owned(),
                item: MEETINGS.to_owned(),
            }),
        );
        crate::support::settle(&mut app);
        let page = |app: &App| {
            let view = app.plugin_frame().page(ai::ORBS_PAGE).cloned();
            view.expect("the page shows").expect("the page draws")
        };
        let phone = role == ExecutorRole::ClientOnly;
        let view = page(&app);
        assert_eq!(
            ai::find(view.root(), "no-providers").is_none(),
            phone,
            "{role:?}"
        );
        let Some(shown) = ai::message_box(view.root()) else {
            assert!(!phone, "the phone shows the message box");
            continue;
        };
        assert!(
            matches!(&shown.kind, ViewKind::Composer { label, .. } if label.contains("Message"))
        );
        let node = shown.id.clone();
        app.send_plugin_event(
            &PluginPlace::Page(ai::ORBS_PAGE.to_owned()),
            &PluginEvent::Submitted(app_core::Submission {
                node: node.clone(),
                fields: vec![app_core::Field {
                    node,
                    value: InputValue::Multiline("Read the notes.".to_owned()),
                }],
            }),
        );
        plugins::wait_until(&mut app, "the run is queued", |app| {
            app.orbs_home().is_ok_and(|home| home.running.len() == 1)
        });
        assert!(app.settings().is_none(), "no settings open");
        // The thread it started reads the same.
        let view = page(&app);
        assert!(ai::find(view.root(), "orb-other-providers").is_none());
    }
}
