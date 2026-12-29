//! What starts Orbs without you. A schedule missed while Noura was closed
//! runs once at the next launch, with the checklist in `Heartbeat.md`, and
//! a key keeps it from running twice. A paused Orb fires nothing. After a
//! week away Noura holds every Orb's triggers until you say whether to
//! keep them running. A plugin's event starts the Orbs whose triggers name
//! it, once for each object revision, but an event an Orb's own tool call
//! causes starts no Orb.

use crate::support;
use std::{sync::Arc, time::Duration};

use app_core::{
    AiOrbRunStatus, AiOrbStart, AiOrbState, App, LeaseTransport, PluginEvent, PluginPlace,
};
use support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
    plugins,
};

/// The Orb Triage, which lists the probe's `emit` tool, and the Meetings
/// Orb, whose trigger names the probe's event `ping`.
const TRIAGE: &str = "orb_01jd8x3k9q2m7v4c6b1n0p5r9a";

fn fixture_with(files: &[(String, Vec<u8>)]) -> Fixture {
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    Fixture::new(&files)
}

/// Noura on `fixture` at `now` in Toronto, talking to `provider`.
fn launch(fixture: &Fixture, now: &str, provider: &Arc<Scripted>) -> (App, Arc<FakeSystem>) {
    let system = FakeSystem::new();
    system.set_clock(now, "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(provider.clone());
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    (app, system)
}

/// Check the triggers and let what they started finish.
fn check(app: &mut App) {
    app.check_orbs();
    support::settle(app);
    for _ in 0..100 {
        if app
            .orbs()
            .unwrap()
            .iter()
            .all(|orb| orb.state != AiOrbState::Working)
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
        support::settle(app);
    }
}

#[test]
fn a_schedule_missed_while_noura_was_closed_runs_once_at_launch_with_its_checklist() {
    let mut files = orbs::meetings(&[], &["schedule 30 8 * * 1-5"], "2026-11-16T06:00:00Z");
    files.push((
        "Orbs/Meetings/Heartbeat.md".to_owned(),
        b"- Read today's meetings.\n- Say HEARTBEAT_OK when nothing needs you.\n".to_vec(),
    ));
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|_| Reply::Text("HEARTBEAT_OK".to_owned()));
    // Wednesday 18 November 2026, 13:00 in Toronto: Monday's, Tuesday's
    // and Wednesday's 8:30 went by while Noura was closed.
    let (mut app, system) = launch(&fixture, "2026-11-18T18:00:00Z", &provider);

    check(&mut app);

    let runs = orbs::runs(&app, MEETINGS);
    assert_eq!(runs.len(), 1, "one run for every missed time: {runs:?}");
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    assert_eq!(runs[0].started_by, AiOrbStart::Schedule);
    assert_eq!(runs[0].trigger.as_deref(), Some("schedule 30 8 * * 1-5"));
    assert!(runs[0].quiet, "HEARTBEAT_OK is a quiet answer");
    let record = &orbs::run_files(&fixture.root)[0].1;
    assert_eq!(
        ai::frontmatter(record, "slot").as_deref(),
        Some("2026-11-18T13:30:00Z"),
        "it runs for the last time it missed"
    );
    let asked = provider.requests();
    assert_eq!(
        asked[0].messages,
        [
            "user: Weekdays at 8:30 · 2026-11-18 08:30\n\n- Read today's meetings.\n\
          - Say HEARTBEAT_OK when nothing needs you."
        ]
    );

    // The run's view says what started it, and not that you wrote it.
    let view = app.read_run_view(&runs[0].id).unwrap();
    assert!(
        matches!(
            &view.thread[0],
            app_core::ThreadItem::Line(line) if line == "Weekdays at 8:30 \u{b7} Today at 8:30 AM"
        ),
        "{:?}",
        view.thread
    );

    // Checking again, or after a relaunch, starts nothing more.
    check(&mut app);
    assert_eq!(orbs::runs(&app, MEETINGS).len(), 1);
    drop(system);
    app.close_window();
    drop(app);
    let (mut app, system) = launch(&fixture, "2026-11-18T18:05:00Z", &provider);
    check(&mut app);
    assert_eq!(orbs::runs(&app, MEETINGS).len(), 1);

    // The next morning's time runs while Noura stays open.
    system.set_clock("2026-11-19T13:31:00Z", "America/Toronto");
    check(&mut app);
    let runs = orbs::runs(&app, MEETINGS);
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(
        ai::frontmatter(&orbs::run_files(&fixture.root)[1].1, "slot").as_deref(),
        Some("2026-11-19T13:30:00Z")
    );
}

/// What starts a run that nobody typed is for the model: it stays in the
/// chat's files, and the chat shows the answer without it.
#[test]
fn a_chat_leaves_out_what_started_a_run_nobody_typed() {
    let mut files = orbs::meetings(&[], &["schedule 30 8 * * 1-5"], "2026-11-16T06:00:00Z");
    files.push((
        "Orbs/Meetings/Heartbeat.md".to_owned(),
        b"- Read today's meetings.\n".to_vec(),
    ));
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|_| Reply::Text("Two meetings today.".to_owned()));
    let (mut app, _) = launch(&fixture, "2026-11-18T18:00:00Z", &provider);
    check(&mut app);
    let chat = orbs::wait_for_runs(&mut app, MEETINGS, 1)[0].thread.clone();
    app.send_to_orb(MEETINGS, "Run now").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);
    app.ai_chats("orbs").run_orb(MEETINGS).unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 3);

    let engine = app.workspace_engine().unwrap();
    let read = engine.read_chat(&chat).unwrap();
    let mine: Vec<&str> = read
        .messages
        .iter()
        .filter(|message| message.kind == local_core::ChatMessageKind::User)
        .map(|message| message.content.trim())
        .collect();
    assert_eq!(mine.len(), 3, "{mine:?}");
    assert!(mine[0].starts_with("Weekdays at 8:30"), "{mine:?}");

    // Each answer still ends its turn, and what you typed shows, even when
    // it says the same as Run now.
    let shown: Vec<String> = app
        .ai_chats("orbs")
        .chat_flow(&chat, "en")
        .unwrap()
        .into_iter()
        .map(|item| {
            let said = |id: &str| {
                let message = read.messages.iter().find(|message| message.id == id);
                message.unwrap().content.trim().to_owned()
            };
            match item {
                plugin_host::AiFlowItem::Message(id) => said(&id),
                plugin_host::AiFlowItem::Answer(answer) => format!("= {}", said(&answer.message)),
                plugin_host::AiFlowItem::Steps(_) => "steps".to_owned(),
            }
        })
        .collect();
    assert_eq!(
        shown,
        [
            "= Two meetings today.",
            "Run now",
            "= Two meetings today.",
            "= Two meetings today."
        ]
    );
}

#[test]
fn a_paused_orb_fires_no_trigger() {
    let mut files = orbs::meetings(&[], &["schedule 30 8 * * *"], "2026-11-16T06:00:00Z");
    files[0].1 = String::from_utf8(files[0].1.clone())
        .unwrap()
        .replace("memory:", "paused: true\nmemory:")
        .into_bytes();
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|_| Reply::Text("Done.".to_owned()));
    let (mut app, _) = launch(&fixture, "2026-11-18T18:00:00Z", &provider);

    check(&mut app);

    assert!(orbs::runs(&app, MEETINGS).is_empty());
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Paused);
    // Letting it fire again skips what it missed while paused, since its
    // file changed now.
    let revision = orbs::orb(&app, MEETINGS).revision;
    app.set_orb_paused(MEETINGS, false, &revision).unwrap();
    check(&mut app);
    assert!(orbs::runs(&app, MEETINGS).is_empty());
    assert!(provider.requests().is_empty());
}

#[test]
fn after_a_week_away_noura_holds_the_triggers_until_you_answer() {
    let files = orbs::meetings(&[], &["schedule 30 8 * * *"], "2026-11-01T06:00:00Z");
    let fixture = fixture_with(&files);
    // You last used Noura on this device ten days ago.
    let activity = fixture.app_data.path().join("ai/orbs.json");
    std::fs::create_dir_all(activity.parent().unwrap()).unwrap();
    std::fs::write(&activity, br#"{"last_active":"2026-11-08T18:00:00Z"}"#).unwrap();
    let provider = Scripted::new(|_| Reply::Text("Done.".to_owned()));
    let (mut app, _) = launch(&fixture, "2026-11-18T18:00:00Z", &provider);

    check(&mut app);

    assert!(app.orbs_held());
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Held);
    assert!(orbs::runs(&app, MEETINGS).is_empty());
    assert!(provider.requests().is_empty());

    // The hold survives a relaunch until you answer.
    app.close_window();
    drop(app);
    let (mut app, _) = launch(&fixture, "2026-11-18T18:10:00Z", &provider);
    check(&mut app);
    assert!(app.orbs_held());
    assert!(orbs::runs(&app, MEETINGS).is_empty());

    // Keep them running: the schedule catches up once.
    app.keep_orbs_running(true).unwrap();
    check(&mut app);
    assert!(!app.orbs_held());
    assert_eq!(orbs::runs(&app, MEETINGS).len(), 1);
}

#[test]
fn answering_no_after_a_week_away_pauses_every_orb_with_triggers() {
    let files = orbs::meetings(&[], &["schedule 30 8 * * *"], "2026-11-01T06:00:00Z");
    let fixture = fixture_with(&files);
    let activity = fixture.app_data.path().join("ai/orbs.json");
    std::fs::create_dir_all(activity.parent().unwrap()).unwrap();
    std::fs::write(&activity, br#"{"last_active":"2026-11-08T18:00:00Z"}"#).unwrap();
    let provider = Scripted::new(|_| Reply::Text("Done.".to_owned()));
    let (mut app, _) = launch(&fixture, "2026-11-18T18:00:00Z", &provider);
    check(&mut app);
    assert!(app.orbs_held());

    app.keep_orbs_running(false).unwrap();
    check(&mut app);

    assert!(!app.orbs_held());
    let file = String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap();
    assert!(file.contains("\npaused: true\n"), "{file}");
    assert!(orbs::runs(&app, MEETINGS).is_empty());
}

#[test]
fn an_event_starts_its_orbs_once_per_object_but_never_from_an_orbs_own_tool_call() {
    let mut files = orbs::meetings(&[], &["event probe.ping"], "2026-11-01T06:00:00Z");
    files.push((
        "Orbs/Triage/Triage.md".to_owned(),
        orbs::orb_file(
            TRIAGE,
            "tools:\n- probe__emit\n",
            "Call the emit tool once.\n",
            "2026-11-01T06:00:00Z",
        ),
    ));
    files.push((
        "Notes/Plan.md".to_owned(),
        b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r9b\ntype: note\n---\nShip on Friday.\n".to_vec(),
    ));
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|request| {
        let triage = request.system[0].contains("You are Triage");
        if triage && !orbs::has_result(request) {
            Reply::Call("probe__emit".to_owned(), serde_json::json!({}))
        } else {
            Reply::Text("Done.".to_owned())
        }
    });
    let (mut app, _) = launch(&fixture, "2026-11-18T18:00:00Z", &provider);
    let Some(probe) = plugins::folder_for(
        "probe_plugin",
        "probe",
        &[
            "name = \"views\"",
            "name = \"tools\"",
            "name = \"events\"\nevents = [{ id = \"ping\", title = \"Ping\" }]",
        ],
    ) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");

    // Plugin tools aren't offered to Orb runs, so Triage's call to
    // `probe__emit` is refused and Meetings stays still.
    app.send_to_orb(TRIAGE, "Go.").unwrap();
    orbs::wait_for_runs(&mut app, TRIAGE, 1);
    check(&mut app);
    let triage = orbs::runs(&app, TRIAGE);
    assert_eq!(triage[0].tool_calls, 1);
    let emitted = support::ai::tool_result(&mut app, &fixture.root, "call_1");
    assert_eq!(emitted["error"]["code"], "tool-not-found", "{emitted}");
    assert!(
        orbs::runs(&app, MEETINGS).is_empty(),
        "an Orb's own call starts no Orb"
    );

    // The same event from the plugin itself starts Meetings, with the
    // note it names, once for the note as it stands.
    let note = "note_01jd8x3k9q2m7v4c6b1n0p5r9b";
    app.send_plugin_event(
        &PluginPlace::Page("plugin:probe:hello".to_owned()),
        &PluginEvent::Pressed(format!("emit:ping:{note}")),
    );
    support::settle(&mut app);
    check(&mut app);
    app.send_plugin_event(
        &PluginPlace::Page("plugin:probe:hello".to_owned()),
        &PluginEvent::Pressed(format!("emit:ping:{note}")),
    );
    support::settle(&mut app);
    check(&mut app);
    let runs = orbs::runs(&app, MEETINGS);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].started_by, AiOrbStart::Event);
    assert_eq!(runs[0].trigger.as_deref(), Some("event probe.ping"));
    let opening = provider
        .requests()
        .into_iter()
        .find(|request| request.system[0].contains("You are Meetings"))
        .unwrap()
        .messages[0]
        .clone();
    assert_eq!(opening, "user: Ping · [[Plan]]\n\nShip on Friday.");

    // Once the note changes, the event starts it again.
    let plan = fixture.root.join("Notes/Plan.md");
    let text = std::fs::read_to_string(&plan).unwrap();
    std::fs::write(&plan, text.replace("Friday", "Monday")).unwrap();
    support::settle(&mut app);
    app.send_plugin_event(
        &PluginPlace::Page("plugin:probe:hello".to_owned()),
        &PluginEvent::Pressed(format!("emit:ping:{note}")),
    );
    support::settle(&mut app);
    check(&mut app);
    assert_eq!(orbs::runs(&app, MEETINGS).len(), 2);

    // An event the manifest doesn't declare is refused.
    let seen = plugins::texts(&app, "plugin:probe:events").unwrap().len();
    app.send_plugin_event(
        &PluginPlace::Page("plugin:probe:hello".to_owned()),
        &PluginEvent::Pressed("emit:pong".to_owned()),
    );
    support::settle(&mut app);
    let refused = plugins::texts(&app, "plugin:probe:events").unwrap()[seen..].to_vec();
    assert!(refused[0].contains("failed"), "{refused:?}");
}

/// One schedule trigger on two devices of one account that sync one
/// workspace through a server in this process, each running the Meetings
/// Orb from a folder of its own (sync-v2.md §34).
struct Executors {
    runtime: tokio::runtime::Runtime,
    pair: crate::sync_support::Pair<sync_store_sqlite::SqliteBackend>,
    /// The laptop's app, then the desktop's.
    apps: [(App, Fixture); 2],
    provider: Arc<Scripted>,
    /// The app whose device the grants name first, when they name devices.
    first: Option<usize>,
    /// An app's own way to the server's leases.
    leases: Arc<app_core::sync::leases::ServerLeases>,
}

/// The run the schedule `30 8 * * *` starts for 18 November 2026.
fn the_run() -> String {
    app_core::trigger_run_id(&format!(
        "{MEETINGS}|schedule 30 8 * * *|2026-11-18T13:30:00Z"
    ))
}

/// The local key seeds of the laptop's app and the desktop's.
const SEEDS: [u8; 2] = [0x31, 0x32];

impl Executors {
    /// The two devices. With `named`, their grants name first the device
    /// that `BLAKE3(run ID || device)` ranks second, so a race the grant
    /// decides differs from one the hash decides; else any device may run
    /// the Orb.
    fn start(named: bool) -> Self {
        use workspace_format::grants::{Account, DeviceId, Executors};
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let pair = runtime.block_on(crate::sync_support::pair());
        let workspace = pair.sync_a.workspace();
        let provider = Scripted::new(|_| Reply::Text("HEARTBEAT_OK".to_owned()));
        let local = |seed: u8| {
            let keys = sync_key_envelope::v2::DeviceKeys::from_seeds(
                &sync_protocol::types::SecretKey([seed; 32]),
                sync_protocol::types::SecretKey([!seed; 32]),
            );
            DeviceId(keys.device().0)
        };
        let credentials = [&pair.laptop.credentials, &pair.desktop.credentials];
        let devices = std::collections::BTreeMap::from([0, 1].map(|me| {
            (
                credentials[me].keys.device(),
                credentials[me].keys.signing().public(),
            )
        }));
        let first = named.then(|| {
            let rank = |device: &sync_protocol::types::Id| {
                let mut input = the_run().into_bytes();
                input.extend_from_slice(&device.0);
                *blake3::hash(&input).as_bytes()
            };
            let [laptop, desktop] = [0, 1].map(|me| credentials[me].keys.device());
            usize::from(rank(&laptop) < rank(&desktop))
        });
        let apps = [0, 1].map(|me| {
            let fixture = fixture_with(&orbs::meetings(
                &[],
                &["schedule 30 8 * * *"],
                "2026-11-16T06:00:00Z",
            ));
            if let Some(first) = first {
                let order = vec![local(SEEDS[first]), local(SEEDS[1 - first])];
                let (path, bytes) = app_core::grants::testing::grant_with(
                    &fixture.root,
                    MEETINGS_FILE,
                    1,
                    SEEDS[me],
                    Account::Local,
                    Executors::Devices(order),
                );
                std::fs::create_dir_all(fixture.root.join(&path).parent().unwrap()).unwrap();
                std::fs::write(fixture.root.join(&path), bytes).unwrap();
            }
            let system = FakeSystem::new();
            system.on_another_computer(fixture.app_data.path(), SEEDS[me]);
            system.set_clock("2026-11-18T18:00:00Z", "America/Toronto");
            let mut app = fixture.app_with(system);
            app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
            app.set_ai_client(provider.clone());
            app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
                .unwrap();
            app.set_trigger_rank_wait(Duration::from_millis(400));
            let transport = app_core::sync::leases::ServerLeases::new(
                &pair.server.base,
                &credentials[me].session_token,
            )
            .unwrap();
            app.set_lease_site(Some(app_core::LeaseSite {
                workspace,
                account: credentials[me].account,
                keys: credentials[me].keys.clone(),
                devices: devices.clone(),
                transport,
            }));
            support::settle(&mut app);
            (app, fixture)
        });
        let leases = app_core::sync::leases::ServerLeases::new(
            &pair.server.base,
            &credentials[0].session_token,
        )
        .unwrap();
        Self {
            runtime,
            pair,
            apps,
            leases,
            provider,
            first,
        }
    }

    /// Each app's runs of Meetings.
    fn runs(&self) -> [usize; 2] {
        [0, 1].map(|me| orbs::runs(&self.apps[me].0, MEETINGS).len())
    }

    /// Wait until one run ended, then as long as the last rank waits, and
    /// return each app's runs.
    fn settle(&mut self) -> [usize; 2] {
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        loop {
            for (app, _) in &mut self.apps {
                support::settle(app);
            }
            let ended = self.apps.iter().any(|(app, _)| {
                orbs::runs(app, MEETINGS)
                    .iter()
                    .any(|run| run.status != AiOrbRunStatus::Running)
            });
            if ended {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "no run ended");
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(1_200));
        for (app, _) in &mut self.apps {
            support::settle(app);
        }
        self.runs()
    }

    /// The device that holds the run's lease last, and how it stands.
    fn lease(
        &mut self,
    ) -> (
        Option<sync_protocol::types::Id>,
        LeaseState,
        sync_protocol::types::Id,
    ) {
        let workspace = self.pair.sync_a.workspace();
        let lease = sync_protocol::records::lease_id(&workspace, &the_run());
        let response = self
            .runtime
            .block_on(self.pair.laptop.service.client().lease(workspace, lease))
            .expect("the lease");
        // The app reads the same, and hears of one the server doesn't hold.
        let record = response.record.0;
        assert_eq!(self.leases.get(workspace, lease), Ok(Some(record.clone())));
        let unknown = sync_protocol::records::lease_id(&workspace, "unknown");
        assert_eq!(self.leases.get(workspace, unknown), Ok(None));
        let record = record.body;
        (record.holder, record.state, record.signer)
    }
}

use sync_protocol::records::LeaseState;

#[test]
fn fire_once() {
    let mut executors = Executors::start(false);
    for (app, _) in &mut executors.apps {
        app.check_orbs();
    }

    let runs = executors.settle();
    assert_eq!(
        runs.iter().sum::<usize>(),
        1,
        "one run between them: {runs:?}"
    );
    let winner = runs.iter().position(|count| *count == 1).unwrap();
    let ran = orbs::runs(&executors.apps[winner].0, MEETINGS);
    assert_eq!(ran[0].id, the_run());
    assert_eq!(ran[0].status, AiOrbRunStatus::Succeeded);
    assert_eq!(executors.provider.orb_requests().len(), 1);
    let devices = [executors.pair.laptop.id(), executors.pair.desktop.id()];
    let (holder, state, signer) = executors.lease();
    assert_eq!((holder, state), (None, LeaseState::Closed));
    assert_eq!(signer, devices[winner], "the device that ran it closed it");
}

#[test]
fn first_executor_wins() {
    let mut executors = Executors::start(true);
    let first = executors.first.unwrap();
    // The first executor's check takes its lease in well under the rank
    // wait, which 400 ms cut too fine on a busy machine.
    let wait = app_core::patience(Duration::from_secs(3));
    for (app, _) in &mut executors.apps {
        app.set_trigger_rank_wait(wait);
    }
    // The other device checks first, and still waits its rank.
    let checked = std::time::Instant::now();
    executors.apps[1 - first].0.check_orbs();
    std::thread::sleep(Duration::from_millis(100));
    executors.apps[first].0.check_orbs();

    executors.settle();
    // Once its rank's wait is over, the other device finds the lease taken.
    std::thread::sleep(
        (checked + wait + Duration::from_millis(500))
            .saturating_duration_since(std::time::Instant::now()),
    );
    let runs = executors.settle();
    let mut expected = [0, 0];
    expected[first] = 1;
    assert_eq!(runs, expected, "the grant's first executor ran it");
    let devices = [executors.pair.laptop.id(), executors.pair.desktop.id()];
    let (holder, state, signer) = executors.lease();
    assert_eq!((holder, state), (None, LeaseState::Closed));
    assert_eq!(signer, devices[first]);
}

#[test]
fn disabling_orbs_plugin_stops_triggers_and_client_only_refuses_orb_runs() {
    let mut files = orbs::meetings(&[], &["schedule 30 8 * * 1-5"], "2026-11-16T06:00:00Z");
    files.push((
        "Orbs/Meetings/Heartbeat.md".to_owned(),
        b"- Check notes.\n".to_vec(),
    ));
    let fixture = fixture_with(&files);
    let provider = Scripted::new(|_| Reply::Text("HEARTBEAT_OK".to_owned()));
    let (mut app, _) = launch(&fixture, "2026-11-18T15:00:00Z", &provider);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(false));

    check(&mut app);
    assert!(
        orbs::runs(&app, MEETINGS).is_empty(),
        "disabled orbs plugin must not fire scheduled triggers"
    );
    assert!(provider.orb_requests().is_empty());

    // ClientOnly refuses local Orb runs with a clear message.
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_executor_role(app_core::ExecutorRole::ClientOnly);
    let error = app.send_to_orb(MEETINGS, "Run now").unwrap_err();
    assert_eq!(
        error.message,
        "Orbs run on a paired computer or runner, not on this phone."
    );
    check(&mut app);
    assert!(orbs::runs(&app, MEETINGS).is_empty());
}

/// A person's first Orb, from nothing to its first morning: a routine
/// waits for something to do and says so, and then runs at its time.
#[test]
fn a_new_orbs_routine_needs_something_to_do_and_then_runs_at_its_time() {
    let fixture = fixture_with(&[]);
    let provider = Scripted::new(|_| Reply::Text("Three tasks are due.".to_owned()));
    // The file's own dates come from this computer's clock, so the test
    // starts now.
    let now = jiff::Zoned::now().in_tz("America/Toronto").unwrap();
    let (mut app, system) = launch(&fixture, &now.timestamp().to_string(), &provider);
    let changes = |instructions: Option<&str>, trigger: Option<&str>| app_core::AiOrbChanges {
        title: None,
        instructions: instructions.map(str::to_owned),
        avatar: None,
        color: None,
        provider: None,
        model: None,
        effort: None,
        tools: None,
        triggers: trigger.map(|trigger| vec![trigger.to_owned()]),
    };
    let orb = app.create_orb("Morning").unwrap();

    let daily = Some("every day at 8:00");
    let refused = app
        .update_orb(&orb.id, changes(None, daily), &orb.revision)
        .unwrap_err();
    assert_eq!(
        refused.message,
        "Tell this Orb what to do before you add a routine."
    );
    assert!(orbs::orb(&app, &orb.id).triggers.is_empty());

    // A checklist that lists nothing is nothing to do either.
    let heartbeat = fixture.root.join("Orbs/Morning/Heartbeat.md");
    std::fs::write(&heartbeat, "# Each morning\n").unwrap();
    let told = app
        .update_orb(
            &orb.id,
            changes(Some("List the tasks due today."), None),
            &orb.revision,
        )
        .unwrap();
    let refused = app
        .update_orb(&orb.id, changes(None, daily), &told.revision)
        .unwrap_err();
    assert!(refused.message.contains("Heartbeat"), "{refused:?}");
    std::fs::remove_file(&heartbeat).unwrap();

    app.update_orb(&orb.id, changes(None, daily), &told.revision)
        .unwrap();
    check(&mut app);
    assert!(orbs::runs(&app, &orb.id).is_empty(), "its time is to come");
    let morning = now.tomorrow().unwrap().with().hour(8).minute(1).build();
    let morning = morning.unwrap().timestamp().to_string();
    system.set_clock(&morning, "America/Toronto");
    check(&mut app);

    let runs = orbs::runs(&app, &orb.id);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].started_by, AiOrbStart::Schedule);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    assert!(
        provider.requests()[0]
            .system
            .join("\n")
            .contains("List the tasks due today.")
    );
}

/// A named routine runs with its own task even when the Orb's About body is
/// empty, and does not run while toggled off.
#[test]
fn named_routine_fires_with_its_own_task_and_skips_when_disabled() {
    use app_core::CapabilityChoice;
    let fixture = fixture_with(&[]);
    let provider = Scripted::new(|_| Reply::Text("Checked inbox.".to_owned()));
    let now = jiff::Zoned::now().in_tz("America/Toronto").unwrap();
    let (mut app, system) = launch(&fixture, &now.timestamp().to_string(), &provider);
    let orb = app.create_orb("Assistant").unwrap();

    // Add a named routine with its own task while the Orb's About body is empty.
    app.choose_orb_capability(
        &orb.id,
        &CapabilityChoice::AddNamedRoutine {
            title: "Morning digest".to_owned(),
            trigger: "every day at 8:00".to_owned(),
            task: Some("Summarize unread priorities.".to_owned()),
        },
    )
    .unwrap();
    let routine_id = app.orb_capabilities(&orb.id).unwrap().routines[0]
        .id
        .clone()
        .expect("routine id");

    // Disable it before the first morning: nothing fires.
    app.choose_orb_capability(
        &orb.id,
        &CapabilityChoice::ToggleRoutine(routine_id.clone(), false),
    )
    .unwrap();
    let day1 = now
        .tomorrow()
        .unwrap()
        .with()
        .hour(8)
        .minute(1)
        .build()
        .unwrap();
    system.set_clock(&day1.timestamp().to_string(), "America/Toronto");
    check(&mut app);
    assert!(
        orbs::runs(&app, &orb.id).is_empty(),
        "disabled routine must not fire"
    );

    // Re-enable it and advance to the next morning: fires with its own task.
    app.choose_orb_capability(&orb.id, &CapabilityChoice::ToggleRoutine(routine_id, true))
        .unwrap();
    let day2 = day1
        .tomorrow()
        .unwrap()
        .with()
        .hour(8)
        .minute(1)
        .build()
        .unwrap();
    system.set_clock(&day2.timestamp().to_string(), "America/Toronto");
    check(&mut app);

    let runs = orbs::runs(&app, &orb.id);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].started_by, AiOrbStart::Schedule);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    let request = &provider.requests()[0];
    let sent = request.messages.join("\n");
    assert!(
        sent.contains("Summarize unread priorities."),
        "routine task should be passed to the run: {sent:?}"
    );
}
