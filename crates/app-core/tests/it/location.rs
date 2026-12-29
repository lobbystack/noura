//! Where a run runs (ticket 15): moving a run hands its lease to another
//! place, asks before something stays behind, adds one line to its
//! Thread, and follows computer sleep and a runner's takeover.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use app_core::{
    App, LeaseError, LeaseSite, LeaseTransport, MoveFacts, Platform, RunLocation, StuckReason,
    TestPlace,
    account::{AccountAction, AccountBackend, AccountPhase, AccountScreen},
};
use serde_json::json;
use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::records::{LeaseState, RunLease, Signed, transition};
use sync_protocol::types::{Id, SecretKey};

use crate::support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
};

const WORKSPACE: Id = Id([0x5a; 16]);
const ACCOUNT: Id = Id([0xa1; 16]);

fn keys(seed: u8) -> DeviceKeys {
    DeviceKeys::from_seeds(&SecretKey([seed; 32]), SecretKey([!seed; 32]))
}

/// A sync server's lease records kept in memory.
#[derive(Default)]
struct LeaseServer {
    held: Mutex<HashMap<Id, Signed<RunLease>>>,
    accepted: Mutex<Vec<(u64, LeaseState, Option<Id>)>>,
}

impl LeaseTransport for LeaseServer {
    fn put(&self, record: &Signed<RunLease>) -> Result<(), LeaseError> {
        let mut held = self.held.lock().unwrap();
        let current = held.get(&record.body.lease);
        if transition(current, false, &record.body).is_none() {
            return Err(LeaseError::Conflict(current.cloned().map(Box::new)));
        }
        held.insert(record.body.lease, record.clone());
        self.accepted.lock().unwrap().push((
            record.body.epoch,
            record.body.state,
            record.body.holder,
        ));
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

/// An account on the paid plan, so Noura Cloud is a place a run can go.
struct PaidAccount;

impl AccountBackend for PaidAccount {
    fn screen(&self) -> AccountScreen {
        AccountScreen {
            phase: AccountPhase::SignedIn(Box::new(app_core::account::SignedInView {
                plan: Some(app_core::account::PlanView {
                    plan: "plus_year".into(),
                    used: 0,
                    storage: None,
                    past_due: false,
                    paid: true,
                    over_plan: Vec::new(),
                }),
                ..Default::default()
            })),
            ..AccountScreen::default()
        }
    }

    fn act(&self, _action: AccountAction) {}

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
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

/// A provider that searches the notes once, then answers.
fn searching() -> Arc<Scripted> {
    Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Done.".to_owned())
        } else {
            Reply::Call("read".to_owned(), json!({ "path": MEETINGS_FILE }))
        }
    })
}

fn launch(fixture: &Fixture, provider: Arc<Scripted>, system: Arc<FakeSystem>) -> App {
    let mut app = fixture.app_with(system);
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A finished run of the Meetings Orb.
fn finished_run(app: &mut App) -> String {
    let provider = Scripted::new(|_| Reply::Text("Done.".to_owned()));
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    app.send_to_orb(MEETINGS, "Plan the beds.").unwrap();
    let runs = orbs::wait_for_runs(app, MEETINGS, 1);
    runs[0].id.clone()
}

fn record_of(fixture: &Fixture) -> String {
    orbs::run_files(&fixture.root)
        .into_iter()
        .next()
        .map(|(_, text)| text)
        .unwrap_or_default()
}

fn here_in_a_sentence(platform: Platform) -> String {
    let name = app_core::copy::this_device(platform);
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_lowercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

#[test]
fn a_clean_move_asks_nothing() {
    let fixture = fixture();
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = launch(&fixture, searching(), system);
    let server = Arc::new(LeaseServer::default());
    let me = keys(7);
    app.set_lease_site(Some(site(&server, me)));
    let other = keys(9).device();
    app.set_orb_places(vec![TestPlace {
        location: RunLocation::Device {
            id: other.to_hex(),
            name: "Work Mac".into(),
        },
        destination: Some(other.to_hex()),
        unavailable: None,
    }]);
    let (entered, release) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let gate = {
        let (entered, release) = (entered.clone(), release.clone());
        Arc::new(move |tool: &str| {
            if tool == "read" {
                entered.store(true, Ordering::SeqCst);
                while !release.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        })
    };
    app.set_ai_tool_gate(Some(gate));
    app.send_to_orb(MEETINGS, "Find the lawn notes.").unwrap();
    wait_for("the run reaches its search", || {
        entered.load(Ordering::SeqCst)
    });
    let run = orbs::runs(&app, MEETINGS)[0].id.clone();
    let menu = app.run_move_menu(&run).unwrap();
    assert_eq!(
        menu.chip(app.platform(), app_core::i18n::Lang::En),
        app_core::copy::this_device(app.platform())
    );
    assert!(
        menu.places
            .iter()
            .any(|place| place.name == "Work Mac" && !place.current),
        "{:?}",
        menu.places
    );

    // Nothing stays behind, so the pick moves at once with no dialog.
    app.pick_run_place(&run, &other.to_hex()).unwrap();
    let menu = app.run_move_menu(&run).unwrap();
    assert_eq!(menu.confirm, None);
    assert_eq!(
        menu.chip(app.platform(), app_core::i18n::Lang::En),
        "Running on Work Mac"
    );
    let record = record_of(&fixture);
    assert_eq!(
        ai::frontmatter(&record, "place").as_deref(),
        Some(other.to_hex().as_str())
    );
    assert_eq!(
        ai::frontmatter(&record, "moved_line").as_deref(),
        Some("Moved to Work Mac.")
    );
    // The lease's next epoch names the other device, which takes the run.
    let accepted = server.accepted.lock().unwrap().clone();
    assert!(
        accepted.iter().any(|(epoch, state, holder)| *epoch == 2
            && *state == LeaseState::Held
            && *holder == Some(other)),
        "{accepted:?}"
    );
    release.store(true, Ordering::SeqCst);
}

#[test]
fn confirm_names_what_stays() {
    let fixture = fixture();
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system);
    let run = finished_run(&mut app);
    app.set_orb_places(vec![TestPlace {
        location: RunLocation::Runner {
            id: "homeserver".into(),
            name: "Home server".into(),
        },
        destination: None,
        unavailable: None,
    }]);
    app.set_run_move_facts(
        &run,
        MoveFacts {
            command: Some("python3 prices.py".into()),
            sign_in_host: Some("github.com".into()),
            stuck: None,
        },
    );

    app.pick_run_place(&run, "runner:homeserver").unwrap();
    let menu = app.run_move_menu(&run).unwrap();
    assert_eq!(
        menu.confirm.as_deref(),
        Some("Stops `python3 prices.py`. Signs out of github.com.")
    );
    assert_eq!(menu.current.id(), "this-device", "nothing moved yet");
    assert!(ai::frontmatter(&record_of(&fixture), "place").is_none());

    // Cancel sends nothing.
    app.cancel_run_move(&run);
    let menu = app.run_move_menu(&run).unwrap();
    assert_eq!(menu.confirm, None);
    assert_eq!(menu.current.id(), "this-device");
    assert!(ai::frontmatter(&record_of(&fixture), "place").is_none());

    // Move sends it and the Thread line says what stopped.
    app.pick_run_place(&run, "runner:homeserver").unwrap();
    app.confirm_run_move(&run).unwrap();
    let record = record_of(&fixture);
    assert_eq!(
        ai::frontmatter(&record, "place").as_deref(),
        Some("runner:homeserver")
    );
    assert_eq!(
        ai::frontmatter(&record, "moved_line").as_deref(),
        Some("Moved to Home server. `python3 prices.py` stopped. Signs out of github.com.")
    );
    let view = app.read_run_view(&run).unwrap();
    assert!(view.thread.iter().any(|item| matches!(
        item,
        app_core::ThreadItem::Line(line)
            if line == "Moved to Home server. `python3 prices.py` stopped. Signs out of github.com."
    )));
}

#[test]
fn the_thread_says_where_it_went() {
    let fixture = fixture();
    let mut app = fixture.app_with(FakeSystem::new());
    app.set_account_backend(Arc::new(PaidAccount));
    let run = finished_run(&mut app);
    // No server runs Orbs yet, so even the paid plan doesn't offer one.
    let menu = app.run_move_menu(&run).unwrap();
    let names: Vec<&str> = menu
        .places
        .iter()
        .map(|place| place.name.as_str())
        .collect();
    assert_eq!(
        names,
        [app_core::RunLocation::ThisDevice(app.platform()).name(app.platform())]
    );
    assert!(app.pick_run_place(&run, "noura-cloud").is_err());
    app.set_runs_orbs_on_servers(true);
    let menu = app.run_move_menu(&run).unwrap();
    let cloud = menu
        .places
        .iter()
        .find(|place| place.name == "Noura Cloud")
        .expect("Noura Cloud is a place on the paid plan");
    assert_eq!(cloud.unavailable, None);
    app.pick_run_place(&run, &cloud.location.id()).unwrap();
    assert!(app.run_move_menu(&run).unwrap().confirm.is_none());
    let record = record_of(&fixture);
    assert_eq!(
        ai::frontmatter(&record, "place").as_deref(),
        Some("noura-cloud")
    );
    assert_eq!(
        ai::frontmatter(&record, "moved_line").as_deref(),
        Some("Moved to Noura Cloud.")
    );

    // Another device that opens the same workspace sees the same place
    // and the same Thread line.
    let other_data = tempfile::tempdir().unwrap();
    let mut other = App::launch_with(other_data.path(), FakeSystem::new());
    other.open_folder(fixture.root.clone());
    crate::support::plugins::wait_until(
        &mut other,
        "the second engine opens the workspace",
        |app| app.workspace().is_some(),
    );
    let view = other.read_run_view(&run).unwrap();
    assert_eq!(
        view.row.place.as_ref().map(|place| place.name.as_str()),
        Some("Noura Cloud")
    );
    assert!(view.thread.iter().any(|item| matches!(
        item,
        app_core::ThreadItem::Line(line) if line == "Moved to Noura Cloud."
    )));
    assert_eq!(
        other
            .run_move_menu(&run)
            .unwrap()
            .chip(other.platform(), app_core::i18n::Lang::En),
        "Noura Cloud"
    );
}

#[test]
fn stuck_lines_name_each_reason() {
    assert_eq!(
        StuckReason::UsesApp("Keynote".into()).line(Platform::MacOs),
        "Stays on this Mac while it uses Keynote."
    );
    assert_eq!(
        StuckReason::FilesOutside.line(Platform::Windows),
        "Stays on this PC while it uses files outside the workspace."
    );
    assert_eq!(
        StuckReason::OwnBrowser.line(Platform::Linux),
        "Stays on this computer while it uses your browser."
    );
}

#[test]
fn sleep_moves_runs() {
    let fixture = fixture();
    let system = FakeSystem::new();
    let mut app = launch(&fixture, searching(), system.clone());
    app.set_orbs_keep_running(true).unwrap();
    app.set_orb_places(vec![TestPlace {
        location: RunLocation::Runner {
            id: "homeserver".into(),
            name: "Home server".into(),
        },
        destination: None,
        unavailable: None,
    }]);
    let (entered, release) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let gate = {
        let (entered, release) = (entered.clone(), release.clone());
        Arc::new(move |tool: &str| {
            if tool == "read" {
                entered.store(true, Ordering::SeqCst);
                while !release.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        })
    };
    app.set_ai_tool_gate(Some(gate));
    app.send_to_orb(MEETINGS, "Find the lawn notes.").unwrap();
    wait_for("the run reaches its search", || {
        entered.load(Ordering::SeqCst)
    });
    assert_eq!(app.handles_system_sleep(), 1);
    let record = record_of(&fixture);
    assert_eq!(
        ai::frontmatter(&record, "place").as_deref(),
        Some("runner:homeserver")
    );
    let expected = format!(
        "Moved to Home server while {} slept.",
        here_in_a_sentence(app.platform())
    );
    assert_eq!(
        ai::frontmatter(&record, "moved_line").as_deref(),
        Some(expected.as_str())
    );
    release.store(true, Ordering::SeqCst);
    wait_for("the run stops working here", || {
        orbs::orb(&app, MEETINGS).state != app_core::AiOrbState::Working
    });

    // With Keep Orbs running off, sleep moves nothing.
    let second = self::fixture();
    let mut app = launch(&second, searching(), FakeSystem::new());
    app.set_orb_places(vec![TestPlace {
        location: RunLocation::Runner {
            id: "homeserver".into(),
            name: "Home server".into(),
        },
        destination: None,
        unavailable: None,
    }]);
    let (entered, release) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let gate = {
        let (entered, release) = (entered.clone(), release.clone());
        Arc::new(move |tool: &str| {
            if tool == "read" {
                entered.store(true, Ordering::SeqCst);
                while !release.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        })
    };
    app.set_ai_tool_gate(Some(gate));
    app.send_to_orb(MEETINGS, "Find the lawn notes again.")
        .unwrap();
    wait_for("the second run reaches its search", || {
        entered.load(Ordering::SeqCst)
    });
    assert_eq!(app.handles_system_sleep(), 0);
    assert!(ai::frontmatter(&record_of(&second), "place").is_none());
    release.store(true, Ordering::SeqCst);
}

#[test]
fn takeover_says_continued() {
    let fixture = fixture();
    let mut app = fixture.app_with(FakeSystem::new());
    let run = finished_run(&mut app);
    app.note_run_continued(&run, RunLocation::NouraCloud);
    let record = record_of(&fixture);
    assert_eq!(
        ai::frontmatter(&record, "continued_line").as_deref(),
        Some("Continued on Noura Cloud.")
    );
    let view = app.read_run_view(&run).unwrap();
    assert!(view.thread.iter().any(|item| matches!(
        item,
        app_core::ThreadItem::Line(line) if line == "Continued on Noura Cloud."
    )));
    assert_eq!(
        app.run_move_menu(&run)
            .unwrap()
            .chip(app.platform(), app_core::i18n::Lang::En),
        "Noura Cloud"
    );
}
