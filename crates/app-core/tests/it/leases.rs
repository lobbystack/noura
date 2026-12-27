//! Run leases on this device (sync-v2.md §34): an Orb's run in a workspace
//! that syncs takes its lease, renews it, and closes or releases it when it
//! ends. While its last renewal is older than 45 seconds it sends nothing
//! outside the workspace. A lease the server shows at one epoch twice pauses
//! the run. A plain chat takes its turn, and a workspace without sync takes
//! no lease.

use crate::support;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_core::{AiOrbRunStatus, App, LeaseError, LeaseSite, LeaseTransport};
use serde_json::json;
use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::records::{LeaseState, RunLease, Signed, lease_id, transition};
use sync_protocol::types::{Id, SecretKey};

use support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
    plugins,
    web::{FakeWeb, FakeWebClient, WebCall},
};

const WORKSPACE: Id = Id([0x5a; 16]);
const ACCOUNT: Id = Id([0xa1; 16]);

pub(crate) fn keys(seed: u8) -> DeviceKeys {
    DeviceKeys::from_seeds(&SecretKey([seed; 32]), SecretKey([!seed; 32]))
}

/// A sync server's lease routes, in memory: it orders records as §34 does,
/// can be cut off, and can hold a record it shouldn't, as a forked server.
#[derive(Default)]
pub(crate) struct LeaseServer {
    held: Mutex<HashMap<Id, Signed<RunLease>>>,
    /// Every record it accepted, in order.
    accepted: Mutex<Vec<Signed<RunLease>>>,
    pub(crate) cut_off: AtomicBool,
    /// It refuses every write, as once you signed out.
    pub(crate) refuses: AtomicBool,
    /// Writes it refused with `lease_conflict`.
    pub(crate) conflicts: AtomicUsize,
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

    /// The device `seed` took the lease `name` over.
    pub(crate) fn take_over(&self, name: &str, seed: u8) {
        let lease = lease_id(&WORKSPACE, name);
        let current = self.current(lease).unwrap();
        let mut record = current.body.clone();
        record.epoch += 1;
        record.holder = Some(keys(seed).device());
        record.previous = current.digest();
        record.signer = keys(seed).device();
        self.force(Signed::sign(record, keys(seed).signing()));
    }

    /// Hold `record` for its lease, accepted or not.
    fn force(&self, record: Signed<RunLease>) {
        self.held.lock().unwrap().insert(record.body.lease, record);
    }

    fn current(&self, lease: Id) -> Option<Signed<RunLease>> {
        self.held.lock().unwrap().get(&lease).cloned()
    }
}

impl LeaseTransport for LeaseServer {
    fn put(&self, record: &Signed<RunLease>) -> Result<(), LeaseError> {
        if self.cut_off.load(Ordering::SeqCst) {
            return Err(LeaseError::Unreachable);
        }
        if self.refuses.load(Ordering::SeqCst) {
            return Err(LeaseError::Refused("unauthorized".to_owned()));
        }
        let mut held = self.held.lock().unwrap();
        let current = held.get(&record.body.lease);
        if current == Some(record) {
            return Ok(());
        }
        if transition(current, false, &record.body).is_none() {
            self.conflicts.fetch_add(1, Ordering::SeqCst);
            return Err(LeaseError::Conflict(current.cloned().map(Box::new)));
        }
        held.insert(record.body.lease, record.clone());
        self.accepted.lock().unwrap().push(record.clone());
        Ok(())
    }

    fn get(&self, _: Id, lease: Id) -> Result<Option<Signed<RunLease>>, LeaseError> {
        if self.cut_off.load(Ordering::SeqCst) {
            return Err(LeaseError::Unreachable);
        }
        Ok(self.held.lock().unwrap().get(&lease).cloned())
    }
}

pub(crate) fn site(server: &Arc<LeaseServer>, keys: DeviceKeys) -> LeaseSite {
    LeaseSite {
        workspace: WORKSPACE,
        account: ACCOUNT,
        devices: BTreeMap::from([(keys.device(), keys.signing().public())]),
        keys,
        transport: server.clone(),
    }
}

fn fixture() -> Fixture {
    let file = orbs::orb_file(
        MEETINGS,
        "tools:\n- '*'\nwrites:\n- '*'\n",
        "You plan the garden.\n",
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
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    (app, system)
}

/// A provider that searches the web once, then answers.
fn searching() -> Arc<Scripted> {
    Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Done.".to_owned())
        } else {
            Reply::Call("web_search".to_owned(), json!({ "query": "tomato care" }))
        }
    })
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(std::time::Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn an_orb_run_takes_its_lease_and_closes_it() {
    let fixture = fixture();
    let (mut app, _) = launch(&fixture, Scripted::new(|_| Reply::Text("Done.".into())));
    let server = Arc::new(LeaseServer::default());
    let me = keys(7);
    let device = me.device();
    app.set_lease_site(Some(site(&server, me)));

    app.send_to_orb(MEETINGS, "Plan the beds.").unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    assert_eq!(
        server.accepted(&app),
        [
            (1, LeaseState::Held, Some(device)),
            (2, LeaseState::Closed, None),
        ]
    );
    let held = server
        .current(lease_id(&WORKSPACE, &runs[0].id))
        .expect("the run's lease");
    assert_eq!(held.body.ttl, 60);
}

#[test]
fn a_run_that_waits_for_you_releases_its_lease() {
    let fixture = fixture();
    let provider = Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Booked.".to_owned())
        } else {
            Reply::Call(
                "ask".to_owned(),
                json!({ "question": "Which bed?", "choices": ["North", "South"] }),
            )
        }
    });
    let (mut app, _) = launch(&fixture, provider);
    let server = Arc::new(LeaseServer::default());
    let me = keys(7);
    let device = me.device();
    app.set_lease_site(Some(site(&server, me)));

    app.send_to_orb(MEETINGS, "Plan the beds.").unwrap();
    plugins::wait_until(&mut app, "the question waits", |app| {
        !app.ai_waiting_questions().is_empty()
    });
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(
        server.accepted(&app),
        [
            (1, LeaseState::Held, Some(device)),
            (2, LeaseState::Released, None),
        ]
    );

    // Your answer takes it again at the next epoch, and the end closes it.
    let question = app.ai_waiting_questions().remove(0);
    app.answer_ai_question(&question.run, "North").unwrap();
    plugins::wait_until(&mut app, "the run ends", |app| {
        app.orb_runs(MEETINGS, 10).is_ok_and(|runs| {
            runs.iter()
                .any(|run| run.status == AiOrbRunStatus::Succeeded)
        })
    });
    wait_for("the lease closes", || server.accepted(&app).len() == 4);
    assert_eq!(
        server.accepted(&app)[2..],
        [
            (3, LeaseState::Held, Some(device)),
            (4, LeaseState::Closed, None),
        ]
    );
}

#[test]
fn a_plain_chat_takes_its_turn_and_no_more() {
    let fixture = fixture();
    let mut app = fixture.app_with(FakeSystem::new());
    let provider = support::ai::FakeProvider::new();
    let Some(_plugin) = ai::with_ai(&mut app, &provider) else {
        return;
    };
    let id = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    support::settle(&mut app);
    let server = Arc::new(LeaseServer::default());
    app.set_lease_site(Some(site(&server, keys(7))));

    ai::chat_once(&mut app, &provider, &id, "Hello", "Hi.");
    wait_for("the turn ends", || {
        server.accepted.lock().unwrap().len() == 2
    });
    let states: Vec<_> = server
        .accepted
        .lock()
        .unwrap()
        .iter()
        .map(|record| (record.body.epoch, record.body.state))
        .collect();
    assert_eq!(states, [(1, LeaseState::Held), (2, LeaseState::Closed)]);
    assert_eq!(server.conflicts.load(Ordering::SeqCst), 0);
}

#[test]
fn no_sync_no_lease() {
    // Without sync no run has a server to ask, and the schedule fires at
    // once, with no rank to wait.
    let mut files = orbs::meetings(&[], &["schedule 30 8 * * *"], "2026-11-16T06:00:00Z");
    files.truncate(2);
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let fixture = Fixture::new(&files);
    let system = FakeSystem::new();
    system.set_clock("2026-11-18T18:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(Scripted::new(|_| Reply::Text("Done.".into())));
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.set_trigger_rank_wait(Duration::from_secs(600));

    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    app.send_to_orb(MEETINGS, "Plan the beds.").unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 2);
    assert!(
        runs.iter()
            .all(|run| run.status == AiOrbRunStatus::Succeeded),
        "{runs:?}"
    );
}

#[test]
fn stale_holders_hold_outside_effects() {
    let fixture = fixture();
    let (mut app, system) = launch(&fixture, searching());
    let web = FakeWeb::new();
    app.set_web_client(Arc::new(FakeWebClient(web.clone())));
    let server = Arc::new(LeaseServer::default());
    app.set_lease_site(Some(site(&server, keys(7))));
    // Just before the search, the server goes out of reach and 50 seconds
    // pass: the last renewal is too old.
    let reached = Arc::new(AtomicBool::new(false));
    let gate = {
        let (server, system, reached) = (server.clone(), system.clone(), reached.clone());
        Arc::new(move |tool: &str| {
            if tool == "web_search" {
                server.cut_off.store(true, Ordering::SeqCst);
                system.set_clock("2026-11-16T14:00:50Z", "America/Toronto");
                reached.store(true, Ordering::SeqCst);
            }
        })
    };
    app.set_ai_tool_gate(Some(gate));

    app.send_to_orb(MEETINGS, "Look up tomato care.").unwrap();
    wait_for("the search is asked for", || reached.load(Ordering::SeqCst));
    // The keeper tries to renew a few times meanwhile.
    std::thread::sleep(Duration::from_millis(800));
    support::settle(&mut app);
    assert!(web.calls().is_empty(), "the search waits for a renewal");
    assert_eq!(
        server.accepted(&app).len(),
        1,
        "only the first record landed"
    );

    // Once a renewal lands, the search goes.
    server.cut_off.store(false, Ordering::SeqCst);
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    assert_eq!(web.calls(), [WebCall::Search("tomato care".to_owned())]);
    let states: Vec<_> = server
        .accepted(&app)
        .into_iter()
        .map(|(epoch, state, _)| (epoch, state))
        .collect();
    assert_eq!(
        states,
        [
            (1, LeaseState::Held),
            (1, LeaseState::Held),
            (2, LeaseState::Closed),
        ]
    );
}

#[test]
fn a_stopped_run_sends_nothing_once_its_lease_renews() {
    let fixture = fixture();
    let (mut app, system) = launch(&fixture, searching());
    let web = FakeWeb::new();
    app.set_web_client(Arc::new(FakeWebClient(web.clone())));
    let server = Arc::new(LeaseServer::default());
    app.set_lease_site(Some(site(&server, keys(7))));
    let reached = Arc::new(AtomicBool::new(false));
    let gate = {
        let (server, system, reached) = (server.clone(), system.clone(), reached.clone());
        Arc::new(move |tool: &str| {
            if tool == "web_search" {
                server.cut_off.store(true, Ordering::SeqCst);
                system.set_clock("2026-11-16T14:00:50Z", "America/Toronto");
                reached.store(true, Ordering::SeqCst);
            }
        })
    };
    app.set_ai_tool_gate(Some(gate));
    app.send_to_orb(MEETINGS, "Look up tomato care.").unwrap();
    wait_for("the search is asked for", || reached.load(Ordering::SeqCst));
    support::settle(&mut app);
    let run = app.orb_runs(MEETINGS, 1).unwrap()[0].id.clone();
    app.stop_ai_run(&run).unwrap();
    server.cut_off.store(false, Ordering::SeqCst);
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Cancelled);
    assert!(web.calls().is_empty(), "{:?}", web.calls());
}

#[test]
fn forks_pause_the_run() {
    let fixture = fixture();
    let (mut app, system) = launch(&fixture, searching());
    let web = FakeWeb::new();
    app.set_web_client(Arc::new(FakeWebClient(web.clone())));
    let server = Arc::new(LeaseServer::default());
    let mut known = site(&server, keys(7));
    known
        .devices
        .insert(keys(9).device(), keys(9).signing().public());
    app.set_lease_site(Some(known));
    // Before the search, the server starts to serve a record of another
    // device at the epoch this one holds, and a renewal comes due.
    let gate = {
        let (server, system) = (server.clone(), system.clone());
        Arc::new(move |tool: &str| {
            if tool != "web_search" {
                return;
            }
            let ours = server.accepted.lock().unwrap()[0].clone();
            let other = keys(9);
            let theirs = Signed::sign(
                RunLease {
                    holder: Some(other.device()),
                    signer: other.device(),
                    ..ours.body.clone()
                },
                other.signing(),
            );
            server.force(theirs);
            system.set_clock("2026-11-16T14:00:20Z", "America/Toronto");
            wait_for("the renewal meets the fork", || {
                server.conflicts.load(Ordering::SeqCst) > 0
            });
            // The keeper tells the run once the renewal returns.
            std::thread::sleep(Duration::from_millis(200));
        })
    };
    app.set_ai_tool_gate(Some(gate));

    app.send_to_orb(MEETINGS, "Look up tomato care.").unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Interrupted);
    let record = &orbs::run_files(&fixture.root)[0].1;
    assert_eq!(
        ai::frontmatter(record, "error_code").as_deref(),
        Some("run_lease_forked"),
        "{record}"
    );
    // The run writes no more lease records.
    assert_eq!(server.accepted(&app).len(), 1);
}

/// Noura on a computer whose local key repeats `seed`, with the Meetings
/// Orb's schedule due, and its grant naming `alone` as the only device to
/// run it when set, else any device.
fn due_schedule(seed: u8, alone: bool) -> (App, Fixture) {
    use workspace_format::grants::{Account, DeviceId, Executors};
    let files = orbs::meetings(&[], &["schedule 30 8 * * *"], "2026-11-16T06:00:00Z");
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let fixture = Fixture::new(&files);
    if alone {
        let (path, bytes) = app_core::grants::testing::grant_with(
            &fixture.root,
            MEETINGS_FILE,
            1,
            seed,
            Account::Local,
            Executors::Devices(vec![DeviceId(keys(seed).device().0)]),
        );
        let path = fixture.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let system = FakeSystem::new();
    system.on_another_computer(fixture.app_data.path(), seed);
    system.set_clock("2026-11-18T18:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(Scripted::new(|_| Reply::Text("HEARTBEAT_OK".into())));
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.set_trigger_rank_wait(Duration::ZERO);
    (app, fixture)
}

#[test]
fn offline_devices_fire_only_what_they_alone_run() {
    // Any device of the account may run it: offline, this one leaves it to
    // the others.
    let server = Arc::new(LeaseServer::default());
    server.cut_off.store(true, Ordering::SeqCst);
    let (mut app, _fixture) = due_schedule(0x41, false);
    app.set_lease_site(Some(site(&server, keys(7))));
    app.check_orbs();
    std::thread::sleep(Duration::from_millis(500));
    support::settle(&mut app);
    assert!(orbs::runs(&app, MEETINGS).is_empty());

    // The grant names this device alone: it runs, and takes the lease
    // once the server answers.
    let (mut app, _fixture) = due_schedule(0x42, true);
    app.set_lease_site(Some(site(&server, keys(8))));
    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    server.cut_off.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        server.accepted(&app).is_empty(),
        "a run that ended offline leaves no lease: {:?}",
        server.accepted(&app)
    );
}

#[test]
fn a_run_started_offline_takes_its_lease_on_reconnect() {
    let fixture = fixture();
    let (mut app, _) = launch(&fixture, searching());
    app.set_web_client(Arc::new(FakeWebClient(FakeWeb::new())));
    let server = Arc::new(LeaseServer::default());
    server.cut_off.store(true, Ordering::SeqCst);
    let me = keys(7);
    let device = me.device();
    app.set_lease_site(Some(site(&server, me)));
    // The run goes on offline; the server comes back during its search.
    let gate = {
        let server = server.clone();
        Arc::new(move |tool: &str| {
            if tool == "web_search" {
                server.cut_off.store(false, Ordering::SeqCst);
                // The run's and its chat's.
                wait_for("both leases are taken", || {
                    server.accepted.lock().unwrap().len() >= 2
                });
            }
        })
    };
    app.set_ai_tool_gate(Some(gate));

    app.send_to_orb(MEETINGS, "Look up tomato care.").unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    assert_eq!(
        server.accepted(&app),
        [
            (1, LeaseState::Held, Some(device)),
            (2, LeaseState::Closed, None),
        ]
    );
}

#[test]
fn a_handed_over_run_stops_here() {
    let fixture = fixture();
    let provider = searching();
    let (mut app, _) = launch(&fixture, provider.clone());
    let web = FakeWeb::new();
    app.set_web_client(Arc::new(FakeWebClient(web.clone())));
    let server = Arc::new(LeaseServer::default());
    app.set_lease_site(Some(site(&server, keys(7))));
    // The search waits until the test hands the run over.
    let (searching, handed) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let gate = {
        let (searching, handed) = (searching.clone(), handed.clone());
        Arc::new(move |tool: &str| {
            if tool == "web_search" {
                searching.store(true, Ordering::SeqCst);
                wait_for("the hand-over", || handed.load(Ordering::SeqCst));
            }
        })
    };
    app.set_ai_tool_gate(Some(gate));

    app.send_to_orb(MEETINGS, "Look up tomato care.").unwrap();
    wait_for("the search", || searching.load(Ordering::SeqCst));
    let run = orbs::runs(&app, MEETINGS)[0].id.clone();
    let other = keys(9).device();
    app.hand_over_run(&run, other).unwrap();
    handed.store(true, Ordering::SeqCst);

    plugins::wait_until(&mut app, "the run leaves this device", |app| {
        orbs::orb(app, MEETINGS).state != app_core::AiOrbState::Working
    });
    assert_eq!(
        server.accepted(&app)[1..],
        [(2, LeaseState::Held, Some(other))],
        "the lease names the other device, and this one writes no more"
    );
    let record = &orbs::run_files(&fixture.root)[0].1;
    assert_eq!(
        ai::frontmatter(record, "status").as_deref(),
        Some("running"),
        "the record waits for the device that takes it up: {record}"
    );
    assert_eq!(provider.orb_requests().len(), 1, "no step after the search");
    assert!(web.calls().is_empty(), "the other device searches");
}

#[test]
fn a_clock_that_goes_back_renews_at_once() {
    let fixture = fixture();
    let (mut app, system) = launch(&fixture, searching());
    let web = FakeWeb::new();
    app.set_web_client(Arc::new(FakeWebClient(web.clone())));
    let server = Arc::new(LeaseServer::default());
    app.set_lease_site(Some(site(&server, keys(7))));
    // Before the search, the clock goes back an hour.
    let gate = {
        let system = system.clone();
        Arc::new(move |tool: &str| {
            if tool == "web_search" {
                system.set_clock("2026-11-16T13:00:00Z", "America/Toronto");
            }
        })
    };
    app.set_ai_tool_gate(Some(gate));

    app.send_to_orb(MEETINGS, "Look up tomato care.").unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    assert_eq!(web.calls().len(), 1);
    let states: Vec<_> = server
        .accepted(&app)
        .into_iter()
        .map(|(epoch, state, _)| (epoch, state))
        .collect();
    assert_eq!(
        states,
        [
            (1, LeaseState::Held),
            (1, LeaseState::Held),
            (2, LeaseState::Closed),
        ],
        "the keeper renewed before the search"
    );
}

#[test]
fn a_forged_lease_record_counts_for_nothing() {
    let fixture = fixture();
    let (mut app, system) = launch(&fixture, searching());
    let web = FakeWeb::new();
    app.set_web_client(Arc::new(FakeWebClient(web.clone())));
    let server = Arc::new(LeaseServer::default());
    app.set_lease_site(Some(site(&server, keys(7))));
    // Before the search, the server serves a record no device of the
    // account signed, at the epoch this one holds, and 50 seconds pass.
    let reached = Arc::new(AtomicBool::new(false));
    let gate = {
        let (server, system, reached) = (server.clone(), system.clone(), reached.clone());
        Arc::new(move |tool: &str| {
            if tool != "web_search" {
                return;
            }
            let ours = server.accepted.lock().unwrap()[0].clone();
            let stranger = keys(9);
            server.force(Signed::sign(
                RunLease {
                    holder: Some(stranger.device()),
                    signer: stranger.device(),
                    ..ours.body.clone()
                },
                stranger.signing(),
            ));
            system.set_clock("2026-11-16T14:00:50Z", "America/Toronto");
            reached.store(true, Ordering::SeqCst);
        })
    };
    app.set_ai_tool_gate(Some(gate));

    app.send_to_orb(MEETINGS, "Look up tomato care.").unwrap();
    wait_for("the search is asked for", || reached.load(Ordering::SeqCst));
    wait_for("a renewal meets the forged record", || {
        server.conflicts.load(Ordering::SeqCst) > 0
    });
    std::thread::sleep(Duration::from_millis(300));
    support::settle(&mut app);
    // The run neither pauses nor gives the run up, and its stale lease
    // holds the search.
    assert_eq!(app.lease_problems(), ["sync_lease_forged"]);
    assert!(web.calls().is_empty());
    assert_eq!(
        orbs::runs(&app, MEETINGS)[0].status,
        AiOrbRunStatus::Running
    );

    // Once the server serves the real record again, the run renews and goes
    // on.
    let ours = server.accepted.lock().unwrap()[0].clone();
    server.force(ours);
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
    assert_eq!(web.calls().len(), 1);
    assert_eq!(app.lease_problems(), ["sync_lease_forged"]);
}
