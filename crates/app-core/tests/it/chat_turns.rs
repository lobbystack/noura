//! One run at a time in a chat across your devices (sync-v2.md §34): a
//! message you send on one computer while another answers in the chat waits
//! for that answer, as it would on the computer that answers. It never
//! starts a second run, it's never lost, and a computer that goes away
//! holds nobody up for long.
//!
//! Two whole apps share one folder here, as if sync took no time, and one
//! lease server. `crates/live-tests` runs the same with a real server and
//! a slow connection.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_core::{App, LeaseError, LeaseSite, LeaseTransport, PluginAction};
use plugin_host::{AiChats, AiRequest, AiRun, AiRunStatus};
use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::records::{LEASE_TTL, LeaseState, RunLease, Signed, lease_id, transition};
use sync_protocol::types::{Digest, Id, SecretKey};
use workspace_format::orb::{RunStatus, read_orb_run};

use crate::support::{
    self, FakeSystem, Fixture,
    ai::{self, FakeProvider},
    orbs::{self, MEETINGS, MEETINGS_FILE},
};

const WORKSPACE: Id = Id([0x5a; 16]);
const ANA: Id = Id([0xa1; 16]);
const BEN: Id = Id([0xb2; 16]);

fn keys(seed: u8) -> DeviceKeys {
    DeviceKeys::from_seeds(&SecretKey([seed; 32]), SecretKey([!seed; 32]))
}

/// The lease routes of a sync server, each account's leases apart.
#[derive(Default)]
struct Server {
    held: Mutex<HashMap<(Id, Id), Signed<RunLease>>>,
    /// The devices whose leases ran out.
    gone: Mutex<Vec<Id>>,
    /// The device whose renewal lands right before its next last record.
    renews: Mutex<Option<u8>>,
    /// Holds the writes that take or renew a lease on their way.
    slow: AtomicBool,
    /// One of them is on its way.
    slowed: AtomicBool,
}

impl Server {
    fn turn(&self, chat: &str, count: usize) -> Option<LeaseState> {
        let lease = lease_id(&WORKSPACE, &format!("{chat}/turn/{count}"));
        let held = self.held.lock().unwrap();
        held.get(&(ANA, lease)).map(|record| record.body.state)
    }

    /// The device `seed` of Ana has the turn `count` of `chat`.
    fn give_turn(&self, chat: &str, count: usize, seed: u8) {
        self.write(&format!("{chat}/turn/{count}"), seed, LeaseState::Held);
    }

    /// The device `seed` of Ana leaves the lease `name` in `state`.
    fn write(&self, name: &str, seed: u8, state: LeaseState) {
        let lease = lease_id(&WORKSPACE, name);
        let device = keys(seed).device();
        let record = RunLease {
            workspace: WORKSPACE,
            lease,
            account: ANA,
            epoch: 1,
            holder: (state == LeaseState::Held).then_some(device),
            previous: Digest::ZERO,
            ttl: LEASE_TTL,
            state,
            signer: device,
        };
        let record = Signed::sign(record, keys(seed).signing());
        self.held.lock().unwrap().insert((ANA, lease), record);
    }
}

/// One device's way to the server.
struct Way {
    server: Arc<Server>,
    cut_off: Arc<AtomicBool>,
}

impl LeaseTransport for Way {
    fn put(&self, record: &Signed<RunLease>) -> Result<(), LeaseError> {
        if self.cut_off.load(Ordering::SeqCst) {
            return Err(LeaseError::Unreachable);
        }
        let key = (record.body.account, record.body.lease);
        while record.body.state == LeaseState::Held && self.server.slow.load(Ordering::SeqCst) {
            self.server.slowed.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut held = self.server.held.lock().unwrap();
        if record.body.state == LeaseState::Closed
            && let Some(seed) = self.server.renews.lock().unwrap().take()
            && let Some(current) = held.get_mut(&key)
        {
            let mut renewal = current.body.clone();
            renewal.previous = current.digest();
            *current = Signed::sign(renewal, keys(seed).signing());
        }
        let current = held.get(&key);
        if current == Some(record) {
            return Ok(());
        }
        let lapsed = current
            .and_then(|current| current.body.holder)
            .is_some_and(|holder| self.server.gone.lock().unwrap().contains(&holder));
        if transition(current, lapsed, &record.body).is_none() {
            return Err(LeaseError::Conflict(current.cloned().map(Box::new)));
        }
        held.insert(key, record.clone());
        Ok(())
    }

    fn get(&self, _: Id, lease: Id) -> Result<Option<Signed<RunLease>>, LeaseError> {
        if self.cut_off.load(Ordering::SeqCst) {
            return Err(LeaseError::Unreachable);
        }
        Ok(self.server.held.lock().unwrap().get(&(ANA, lease)).cloned())
    }
}

/// A computer with Noura open.
struct Computer {
    app: App,
    system: Arc<FakeSystem>,
    provider: String,
    model: Arc<FakeProvider>,
    /// How many of the model's requests got their answer.
    answered: usize,
    chats: Arc<dyn AiChats>,
    device: Id,
    cut_off: Arc<AtomicBool>,
}

fn fixture() -> Fixture {
    let orb = orbs::orb_file(
        MEETINGS,
        "tools:\n- '*'\nwrites:\n- '*'\n",
        "Follow up.\n",
        "2026-11-01T10:00:00Z",
    );
    Fixture::new(&[(MEETINGS_FILE, &orb), ("Notes/Garden.md", b"Beds.\n")])
}

/// Where the computer `seed` of `account`, whose computers are `all`,
/// takes its turns.
fn site(
    server: &Arc<Server>,
    account: Id,
    seed: u8,
    all: &[u8],
    cut_off: &Arc<AtomicBool>,
) -> LeaseSite {
    LeaseSite {
        workspace: WORKSPACE,
        account,
        devices: all
            .iter()
            .map(|seed| (keys(*seed).device(), keys(*seed).signing().public()))
            .collect::<BTreeMap<_, _>>(),
        keys: keys(seed),
        transport: Arc::new(Way {
            server: server.clone(),
            cut_off: cut_off.clone(),
        }),
    }
}

impl Computer {
    /// The computer `seed` of `account`, whose computers are `all`.
    fn open(fixture: &Fixture, server: &Arc<Server>, account: Id, seed: u8, all: &[u8]) -> Self {
        let system = FakeSystem::new();
        system.set_clock("2026-12-20T14:00:00Z", "America/Toronto");
        let mut app = fixture.app_with(system.clone());
        app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
        let model = FakeProvider::new();
        app.set_ai_client(model.clone());
        let provider = match app.ai_providers().first() {
            Some(known) => known.id.clone(),
            None => app
                .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
                .unwrap(),
        };
        let cut_off = Arc::new(AtomicBool::new(false));
        app.set_lease_site(Some(site(server, account, seed, all, &cut_off)));
        app.hasten_chat_turns(20);
        support::settle(&mut app);
        let chats = app.ai_chats("chat");
        Self {
            app,
            system,
            provider,
            model,
            answered: 0,
            chats,
            device: keys(seed).device(),
            cut_off,
        }
    }

    fn send(&self, chat: &str, message: &str) -> AiRun {
        self.chats
            .send_along(AiRequest {
                chat: chat.to_owned(),
                provider: self.provider.clone(),
                message: message.to_owned(),
                tools: Vec::new(),
            })
            .unwrap()
    }

    fn start(&mut self, message: &str) -> AiRun {
        let chat = self.chats.create_chat().unwrap().id;
        let run = self.send(&chat, message);
        self.asked(1);
        run
    }

    /// Send `message` to `chat`, up to its request.
    fn start_again(&mut self, chat: &str, message: &str) -> AiRun {
        let count = self.model.requests().len();
        let run = self.send(chat, message);
        self.asked(count + 1);
        run
    }

    fn asked(&mut self, count: usize) {
        let model = self.model.clone();
        ai::wait_until(&mut self.app, "the model is asked", |_| {
            model.requests().len() >= count
        });
        assert_eq!(self.model.requests().len(), count);
    }

    /// What the last request asked last.
    fn last_asked(&self) -> String {
        let requests = self.model.requests();
        requests.last().unwrap().messages.last().unwrap().clone()
    }

    /// Answer every request that waits with `text`.
    fn answer(&mut self, text: &str) {
        for index in self.answered..self.model.requests().len() {
            self.model.say(index, text);
            self.model.finish(index);
        }
        self.answered = self.model.requests().len();
    }

    /// The path and text of every plain chat's run record in the folder.
    fn records(&self) -> Vec<(String, String)> {
        let engine = self.app.workspace_engine().unwrap();
        let mut found = ai::chat_files(engine.root());
        found.retain(|(path, _)| path.contains("/orb-run_"));
        found
    }

    /// Wait until `count` runs ended well.
    fn ended(&mut self, count: usize) {
        let mut last = 0;
        for _ in 0..1200 {
            self.rest(Duration::from_millis(50));
            last = self
                .records()
                .iter()
                .filter(|(_, text)| text.contains("status: succeeded"))
                .count();
            if last == count {
                return;
            }
        }
        panic!("{last} runs ended, not {count}");
    }

    fn waits(&self, chat: &str) -> usize {
        self.chats.pending_messages(chat).unwrap().len()
    }

    /// Every message of the chat by its text, as this computer reads it.
    fn said(&self, chat: &str) -> Vec<String> {
        let engine = self.app.workspace_engine().unwrap();
        engine
            .read_chat(chat)
            .unwrap()
            .messages
            .iter()
            .filter(|message| message.tool_name.is_none())
            .map(|message| message.content.trim().to_owned())
            .collect()
    }

    /// What the record of the run `run` says, as this computer reads it.
    fn status(&self, run: &str) -> RunStatus {
        let engine = self.app.workspace_engine().unwrap();
        read_orb_run(&engine.read_object(run).unwrap())
            .unwrap()
            .status
    }

    /// This computer's clock shows `minutes` more than the real one, which
    /// dates the messages.
    fn minutes_pass(&self, minutes: i64) {
        let later = jiff::Timestamp::now() + jiff::SignedDuration::from_mins(minutes);
        self.system.set_clock(&later.to_string(), "America/Toronto");
    }

    fn rest(&mut self, time: Duration) {
        std::thread::sleep(time);
        support::settle(&mut self.app);
    }

    fn wait_status(&mut self, run: &str, expected: RunStatus) {
        let what = format!("run {run} reaches {expected:?}");
        ai::wait_until(&mut self.app, &what, |app| {
            let Some(engine) = app.workspace_engine() else {
                return false;
            };
            engine
                .read_object(run)
                .ok()
                .and_then(|record| read_orb_run(&record).ok())
                .is_some_and(|record| record.status == expected)
        });
    }

    fn wait_turn(&mut self, server: &Server, chat: &str, count: usize, expected: LeaseState) {
        let what = format!("turn {count} of {chat} reaches {expected:?}");
        ai::wait_until(&mut self.app, &what, |_| {
            server.turn(chat, count) == Some(expected)
        });
    }

    fn wait_waits(&mut self, chat: &str, expected: usize) {
        let chats = self.chats.clone();
        let what = format!("{expected} messages wait in {chat}");
        ai::wait_until(&mut self.app, &what, |_| {
            chats.pending_messages(chat).ok().map(|list| list.len()) == Some(expected)
        });
    }

    fn wait_cancelled(&mut self, index: usize) {
        let model = self.model.clone();
        let what = format!("request {index} is cancelled");
        ai::wait_until(&mut self.app, &what, |_| model.cancelled(index));
    }

    fn wait_said(&mut self, chat: &str, expected: &[&str]) {
        let what = format!("chat {chat} contains expected messages");
        ai::wait_until(&mut self.app, &what, |app| {
            let Some(engine) = app.workspace_engine() else {
                return false;
            };
            let Ok(read) = engine.read_chat(chat) else {
                return false;
            };
            let said: Vec<&str> = read
                .messages
                .iter()
                .filter(|message| message.tool_name.is_none())
                .map(|message| message.content.trim())
                .collect();
            expected.iter().all(|text| said.contains(text))
        });
    }
}

fn live(run: &AiRun) -> bool {
    matches!(
        run.status,
        AiRunStatus::Streaming | AiRunStatus::WaitingForApproval
    )
}

/// Two computers of one person.
fn pair(fixture: &Fixture) -> (Computer, Computer, Arc<Server>) {
    let server = Arc::new(Server::default());
    let a = Computer::open(fixture, &server, ANA, 7, &[7, 8]);
    let b = Computer::open(fixture, &server, ANA, 8, &[7, 8]);
    (a, b, server)
}

fn total(a: &Computer, b: &Computer) -> usize {
    a.model.requests().len() + b.model.requests().len()
}

#[test]
fn one_sent_while_the_other_computer_answers_waits_for_it() {
    let fixture = fixture();
    let (mut a, mut b, _server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    let sent = b.send(&run.chat, "Make it three.");
    // B shows it at once, with the run of the other computer, which it can
    // follow and stop.
    assert_eq!(sent.id, run.id);
    assert!(live(&sent));
    assert_eq!(b.waits(&run.chat), 1);
    b.rest(Duration::from_secs(2));
    assert_eq!(total(&a, &b), 1, "one answer at a time is paid for");

    a.answer("Two beds.");
    let (a_model, b_model) = (a.model.clone(), b.model.clone());
    ai::wait_until(&mut a.app, "the waiting message starts a run", |_| {
        a_model.requests().len() + b_model.requests().len() >= 2
    });
    support::settle(&mut b.app);
    assert_eq!(total(&a, &b), 2);
    let asker = if a.model.requests().len() == 2 {
        &mut a
    } else {
        &mut b
    };
    assert!(asker.last_asked().contains("Make it three."));
    asker.answer("Three beds.");
    a.wait_said(
        &run.chat,
        &[
            "Plan the beds.",
            "Two beds.",
            "Make it three.",
            "Three beds.",
        ],
    );
    assert_eq!(total(&a, &b), 2);
    assert_eq!(
        a.said(&run.chat),
        [
            "Plan the beds.",
            "Two beds.",
            "Make it three.",
            "Three beds."
        ]
    );
}

#[test]
fn both_sending_at_once_start_one_run() {
    let fixture = fixture();
    let (mut a, mut b, server) = pair(&fixture);
    let first = a.start("Plan the beds.");
    a.answer("Two beds.");
    a.wait_status(&first.id, RunStatus::Succeeded);
    a.wait_turn(&server, &first.chat, 0, LeaseState::Closed);
    support::settle(&mut b.app);

    std::thread::scope(|scope| {
        let from = |computer: &Computer| {
            let (chats, provider) = (computer.chats.clone(), computer.provider.clone());
            let chat = first.chat.clone();
            move |message: &str| {
                chats
                    .send_along(AiRequest {
                        chat,
                        provider,
                        message: message.to_owned(),
                        tools: Vec::new(),
                    })
                    .unwrap();
            }
        };
        let (on_a, on_b) = (from(&a), from(&b));
        scope.spawn(move || on_a("From A."));
        scope.spawn(move || on_b("From B."));
    });
    let model = b.model.clone();
    let here = a.model.clone();
    ai::wait_until(&mut a.app, "one of them is asked", |_| {
        here.requests().len() + model.requests().len() > 1
    });
    a.rest(Duration::from_secs(2));
    b.rest(Duration::from_secs(1));
    assert_eq!(total(&a, &b), 2, "one of the two runs, the other waits");
    // Whoever answers, both messages get their answer, and nothing twice.
    let deadline = std::time::Instant::now() + app_core::patience(Duration::from_secs(120));
    loop {
        for computer in [&mut a, &mut b] {
            computer.answer("Yes.");
        }
        support::settle(&mut a.app);
        support::settle(&mut b.app);
        let said = a.said(&first.chat);
        let answered = ["From A.", "From B."]
            .iter()
            .all(|text| said.iter().any(|line| line == text))
            && a.waits(&first.chat) == 0
            && a.records()
                .iter()
                .all(|(_, text)| !text.contains("status: running"));
        if answered {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "both messages never finished: {said:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let said = a.said(&first.chat);
    for text in ["From A.", "From B."] {
        assert_eq!(
            said.iter().filter(|line| *line == text).count(),
            1,
            "{said:?}"
        );
    }
    assert_eq!(a.waits(&first.chat), 0, "{said:?}");
    // The one that waits joins the run, or gets the next one.
    assert!((2..=3).contains(&total(&a, &b)), "{said:?}");
}

#[test]
fn stop_on_the_other_computer_ends_the_run_and_the_message_gets_its_own() {
    let fixture = fixture();
    let (mut a, mut b, _server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    let sent = b.send(&run.chat, "Only one bed.");
    b.chats.stop(&sent.id).unwrap();
    a.wait_cancelled(0);
    let (a_model, b_model) = (a.model.clone(), b.model.clone());
    ai::wait_until(&mut b.app, "a run answers what waited", |_| {
        a_model.requests().len() + b_model.requests().len() >= 2
    });
    support::settle(&mut a.app);
    assert!(a.model.cancelled(0), "A stops paying");
    assert_eq!(total(&a, &b), 2, "one run answers what waited");
}

#[test]
fn a_computer_that_goes_away_holds_nobody_up_and_pays_nothing_more() {
    let fixture = fixture();
    let (mut a, mut b, server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    b.send(&run.chat, "Make it three.");
    b.rest(Duration::from_secs(2));
    assert_eq!(b.model.requests().len(), 0, "A still has the chat");

    // A sleeps: its lease runs out and it writes nothing more.
    a.cut_off.store(true, Ordering::SeqCst);
    server.gone.lock().unwrap().push(a.device);
    b.asked(1);
    assert!(b.last_asked().contains("Make it three."));

    // A is back: its clock moved on, its lease is B's, so it asks nothing.
    server.gone.lock().unwrap().clear();
    a.cut_off.store(false, Ordering::SeqCst);
    a.system
        .set_clock("2026-12-20T14:02:00Z", "America/Toronto");
    a.wait_cancelled(0);
    a.wait_status(&run.id, RunStatus::Interrupted);
    b.answer("Three beds.");
    b.ended(1);
    b.wait_turn(&server, &run.chat, 0, LeaseState::Closed);
    b.wait_waits(&run.chat, 0);
    b.wait_said(&run.chat, &["Three beds."]);
    support::settle(&mut a.app);
    assert!(a.model.cancelled(0), "A stops what it still asked");
    assert_eq!((a.model.requests().len(), b.model.requests().len()), (1, 1));
    assert_eq!(b.waits(&run.chat), 0);

    // The chat goes on from either.
    a.send(&run.chat, "Thanks.");
    a.asked(2);
}

/// Noura 0.8.0 and older take no lease for a chat, so nobody can tell
/// whether one still answers. Two answers do less harm than a wait.
#[test]
fn an_older_noura_holds_nobody_up_and_keeps_its_run() {
    let fixture = fixture();
    let (mut a, mut b, server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    a.cut_off.store(true, Ordering::SeqCst);
    server.held.lock().unwrap().clear();
    b.send(&run.chat, "Make it three.");
    b.asked(1);
    assert_eq!(b.status(&run.id), RunStatus::Running, "it may still answer");
    b.answer("Three beds.");
    b.ended(1);

    // Once it wrote nothing for a while, the chat says that its run is over.
    b.minutes_pass(6);
    b.send(&run.chat, "And a path.");
    b.asked(2);
    assert_eq!(b.status(&run.id), RunStatus::Interrupted);
}

#[test]
fn a_computer_that_goes_away_before_its_answer_synced_holds_nobody_up_for_good() {
    let fixture = fixture();
    let (mut a, mut b, server) = pair(&fixture);
    b.app.hasten_chat_turns(4);
    let run = a.start("Plan the beds.");
    // A's run ended on the server, but its files still say that it runs.
    a.cut_off.store(true, Ordering::SeqCst);
    for lease in server.held.lock().unwrap().values_mut() {
        let mut ended = lease.body.clone();
        ended.state = LeaseState::Closed;
        ended.holder = None;
        *lease = Signed::sign(ended, keys(7).signing());
    }
    b.send(&run.chat, "Make it three.");
    b.rest(Duration::from_millis(500));
    assert_eq!(b.model.requests().len(), 0, "the files may still come");
    b.asked(1);
    assert!(b.last_asked().contains("Make it three."));
}

/// Noura learns which device it is from the sync server. Until then, a run
/// that another computer works on looks like one that a quit left here.
#[test]
fn a_computer_that_does_not_know_itself_yet_leaves_the_others_runs_alone() {
    let fixture = fixture();
    let (mut a, _b, _server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    let system = FakeSystem::new();
    system.set_clock("2026-12-20T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    let model = FakeProvider::new();
    app.set_ai_client(model.clone());
    support::settle(&mut app);
    let chats = app.ai_chats("chat");
    assert!(chats.resume(&run.chat, &a.provider, Vec::new()).is_err());
    // Its first look at what a quit left comes after 10 seconds.
    std::thread::sleep(Duration::from_secs(13));
    support::settle(&mut app);
    let engine = app.workspace_engine().unwrap();
    let record = engine.read_object(&run.id).unwrap();
    let record = workspace_format::orb::read_orb_run(&record).unwrap();
    assert_eq!(record.status, workspace_format::orb::RunStatus::Running);
    assert_eq!(model.requests().len(), 0);
}

/// Offline, nobody can say whether the other computer still works. So this
/// one waits a moment, once, then answers, and the other goes on too.
#[test]
fn one_sent_offline_gets_its_answer_and_cuts_no_other_off() {
    let fixture = fixture();
    let (mut a, mut b, _server) = pair(&fixture);
    b.app.hasten_chat_turns(2);
    let run = a.start("Plan the beds.");
    b.cut_off.store(true, Ordering::SeqCst);
    b.send(&run.chat, "Make it three.");
    b.rest(Duration::from_secs(1));
    assert_eq!((b.model.requests().len(), b.waits(&run.chat)), (0, 1));
    b.asked(1);
    b.answer("Three beds.");
    b.ended(1);
    let sent = std::time::Instant::now();
    b.send(&run.chat, "And a path.");
    b.asked(2);
    assert!(sent.elapsed() < Duration::from_secs(4), "it waited again");

    // B is back while both answer: neither is cut off.
    b.cut_off.store(false, Ordering::SeqCst);
    b.rest(Duration::from_secs(3));
    assert_eq!(b.status(&run.id), RunStatus::Running);
    a.answer("Two beds.");
    b.answer("Gravel.");
    a.wait_status(&run.id, RunStatus::Succeeded);
    b.wait_said(&run.chat, &["Two beds.", "Three beds.", "Gravel."]);
    assert_eq!((a.model.requests().len(), b.model.requests().len()), (1, 2));
    let said = b.said(&run.chat);
    for text in ["Two beds.", "Three beds.", "Gravel."] {
        assert!(said.iter().any(|line| line == text), "{said:?}");
    }
    assert_eq!(b.status(&run.id), RunStatus::Succeeded);
}

#[test]
fn a_chat_works_without_the_server() {
    let fixture = fixture();
    let (mut a, _b, _server) = pair(&fixture);
    a.cut_off.store(true, Ordering::SeqCst);
    let run = a.start("Plan the beds.");
    a.answer("Two beds.");
    a.wait_status(&run.id, RunStatus::Succeeded);
    a.send(&run.chat, "Make it three.");
    a.asked(2);
}

#[test]
fn nobody_pays_for_what_someone_else_asks() {
    let fixture = fixture();
    let server = Arc::new(Server::default());
    let mut ana = Computer::open(&fixture, &server, ANA, 7, &[7]);
    let mut ben = Computer::open(&fixture, &server, BEN, 9, &[9]);
    let run = ana.start("Plan the beds.");
    // Ben's own run answers him, on his key.
    ben.send(&run.chat, "Make it three.");
    ben.asked(1);
    ana.answer("Two beds.");
    ana.rest(Duration::from_secs(2));
    ben.answer("Three beds.");
    ben.rest(Duration::from_secs(2));
    assert_eq!(
        (ana.model.requests().len(), ben.model.requests().len()),
        (1, 1)
    );

    // One of Ben's that waits is his run's to take, never Ana's.
    let people = |own: Id| {
        let person = |account: Id| local_core::Person {
            account: account.to_hex(),
            label: String::new(),
        };
        (true, Some(own.to_hex()), vec![person(ANA), person(BEN)])
    };
    for (computer, account) in [(&ana, ANA), (&ben, BEN)] {
        let (synced, own, members) = people(account);
        let engine = computer.app.workspace_engine().unwrap();
        engine.set_sync_people(synced, own, members, Vec::new());
    }
    let run = ana.start_again(&run.chat, "And the paths?");
    let engine = ana.app.workspace_engine().unwrap();
    let read = engine.read_chat(&run.chat).unwrap();
    let waits = engine
        .append_pending_chat_message(local_core::AppendChatUserMessageInput {
            chat_id: run.chat.clone(),
            run_id: local_core::new_object_id("orb-run"),
            content: "Ben's.".to_owned(),
            epoch: None,
            expected_chat_revision: read.chat.revision,
        })
        .unwrap()
        .value;
    engine.note_file_author(&waits.relative_path, &waits.revision, Some(&BEN.to_hex()));
    ana.answer("Gravel.");
    ana.rest(Duration::from_secs(3));
    assert_eq!(
        ana.model.requests().len(),
        2,
        "Ana pays for nothing of Ben's"
    );
    // The chat takes `resume`, as something waits.
    let said = ana.said(&run.chat);
    ana.chats
        .resume(&run.chat, &ana.provider, Vec::new())
        .unwrap();
    ana.rest(Duration::from_secs(2));
    assert_eq!(ana.model.requests().len(), 2, "nor asks her own again");
    assert_eq!(ana.said(&run.chat), said);
}

#[test]
fn run_now_on_both_computers_starts_the_orb_once() {
    let fixture = fixture();
    let (mut a, mut b, _server) = pair(&fixture);
    a.app.send_to_orb(MEETINGS, "Hello.").unwrap();
    a.asked(1);
    a.answer("Hi.");
    orbs::wait_for_runs(&mut a.app, MEETINGS, 1);
    support::settle(&mut b.app);
    let (on_a, on_b) = (a.app.ai_chats("orbs"), b.app.ai_chats("orbs"));
    std::thread::scope(|scope| {
        scope.spawn(|| on_a.run_orb(MEETINGS));
        scope.spawn(|| on_b.run_orb(MEETINGS));
    });
    let (a_model, b_model) = (a.model.clone(), b.model.clone());
    ai::wait_until(&mut a.app, "one computer runs the orb", |_| {
        a_model.requests().len() + b_model.requests().len() >= 2
    });
    a.rest(Duration::from_secs(2));
    b.rest(Duration::from_secs(1));
    assert_eq!(total(&a, &b), 2);
    a.answer("Done.");
    b.answer("Done.");
    orbs::wait_for_runs(&mut a.app, MEETINGS, 2);
    a.rest(Duration::from_secs(2));
    b.rest(Duration::from_secs(1));
    assert_eq!(total(&a, &b), 2, "and nothing follows");
}

fn reads_a_note() -> Vec<local_core::AiToolCall> {
    calls("read", serde_json::json!({"path": "Notes/Garden.md"}))
}

fn calls(name: &str, arguments: serde_json::Value) -> Vec<local_core::AiToolCall> {
    vec![local_core::AiToolCall {
        call_id: "c1".to_owned(),
        name: name.to_owned(),
        arguments,
    }]
}

#[test]
fn sync_that_connects_during_an_answer_does_not_cut_it_off() {
    let fixture = fixture();
    let server = Arc::new(Server::default());
    let mut a = Computer::open(&fixture, &server, ANA, 7, &[7, 8]);
    a.app.set_lease_site(None);
    let run = a.start("Plan the beds.");
    a.app
        .set_lease_site(Some(site(&server, ANA, 7, &[7, 8], &a.cut_off)));
    a.model.call_tools(0, reads_a_note());
    a.answered = 1;
    a.asked(2);
    // From here on the other computers wait for it.
    a.wait_turn(&server, &run.chat, 0, LeaseState::Held);
    a.answer("Two beds.");
    a.wait_status(&run.id, RunStatus::Succeeded);
    a.wait_turn(&server, &run.chat, 0, LeaseState::Closed);
}

#[test]
fn a_short_outage_does_not_take_over_a_run_that_works() {
    let fixture = fixture();
    let (mut a, mut b, _server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    b.send(&run.chat, "Make it three.");
    // A works on something long, so its files say nothing new.
    b.minutes_pass(40);
    b.rest(Duration::from_secs(2));
    b.cut_off.store(true, Ordering::SeqCst);
    b.rest(Duration::from_secs(1));
    b.cut_off.store(false, Ordering::SeqCst);
    b.rest(Duration::from_secs(3));
    assert_eq!(b.model.requests().len(), 0);
    assert_eq!(b.status(&run.id), RunStatus::Running);
    assert!(!a.model.cancelled(0));
}

#[test]
fn a_message_that_waits_for_a_computer_that_left_the_account_gets_its_answer() {
    let fixture = fixture();
    let (mut a, mut b, server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    b.send(&run.chat, "Make it three.");
    a.cut_off.store(true, Ordering::SeqCst);
    server.gone.lock().unwrap().push(a.device);
    b.app
        .set_lease_site(Some(site(&server, ANA, 8, &[8], &b.cut_off)));
    b.asked(1);
    b.answer("Three beds.");
    b.wait_waits(&run.chat, 0);
    assert_eq!(b.waits(&run.chat), 0);
}

#[test]
fn a_message_that_waits_when_sync_stops_gets_its_answer() {
    for how in ["paused", "off", "off after a restart"] {
        let fixture = fixture();
        let (mut a, mut b, server) = pair(&fixture);
        let run = a.start("Plan the beds.");
        b.send(&run.chat, "Make it three.");
        b.rest(Duration::from_secs(1));
        assert_eq!((b.model.requests().len(), b.waits(&run.chat)), (0, 1));
        if how == "off after a restart" {
            drop(b);
            b = Computer::open(&fixture, &server, ANA, 8, &[7, 8]);
        }
        if how == "paused" {
            b.app.set_sync_paused(true);
        } else {
            b.app.set_lease_site(None);
            b.app.set_device_id(Some(b.device.to_hex()));
        }
        if how == "off after a restart" {
            // Another computer may share the folder in some other way.
            b.rest(Duration::from_secs(2));
            assert_eq!(b.model.requests().len(), 0, "{how}");
            b.minutes_pass(6);
        }
        b.asked(1);
        b.answer("Three beds.");
        b.wait_waits(&run.chat, 0);
        assert_eq!(b.waits(&run.chat), 0, "{how}");
        assert_eq!(b.status(&run.id), RunStatus::Running, "{how}");
        assert!(!a.model.cancelled(0), "{how}");
    }
}

/// This computer's files can lack runs that ended on another one.
#[test]
fn missing_records_delay_no_message() {
    let fixture = fixture();
    let (mut a, mut b, _server) = pair(&fixture);
    let run = a.start("One.");
    a.answer("1");
    a.ended(1);
    a.start_again(&run.chat, "Two.");
    a.answer("2");
    a.ended(2);
    let engine = b.app.workspace_engine().unwrap();
    let records = b.records();
    assert_eq!(records.len(), 2);
    for (path, _) in records {
        std::fs::remove_file(engine.root().join(path)).unwrap();
    }
    b.rest(Duration::from_secs(2));
    drop(a);
    // The waits at their real length.
    b.app.hasten_chat_turns(1);
    for (index, text) in ["Three.", "Four.", "Five."].iter().enumerate() {
        let sent = std::time::Instant::now();
        b.send(&run.chat, text);
        b.asked(index + 1);
        assert!(sent.elapsed() < Duration::from_secs(9), "{text} waited");
        b.answer("ok");
        b.ended(index + 1);
    }
}

#[test]
fn stop_ends_a_run_that_waits_for_its_turn() {
    let fixture = fixture();
    let (mut a, _b, server) = pair(&fixture);
    let run = a.app.send_to_orb(MEETINGS, "Book the trip.").unwrap();
    a.asked(1);
    let question = serde_json::json!({ "question": "Which month?", "choices": ["May"] });
    a.model.call_tools(0, calls("ask", question));
    a.answered = 1;
    ai::wait_until(&mut a.app, "the question waits", |app| {
        !app.ai_waiting_questions().is_empty()
    });
    let asked = a.app.ai_waiting_questions().remove(0).run;
    let chat = a.chats.read_run(&asked).map_or(run.chat, |run| run.chat);
    // The server keeps a released lease for good, and a closed one a day.
    a.wait_turn(&server, &chat, 0, LeaseState::Closed);

    server.give_turn(&chat, 1, 8);
    a.app.answer_ai_question(&asked, "May").unwrap();
    a.rest(Duration::from_secs(1));
    assert_eq!(a.model.requests().len(), 1, "it waits for its turn");
    a.app.ai_chats("orbs").stop(&asked).unwrap();
    a.wait_status(&asked, RunStatus::Cancelled);
    assert_eq!(a.model.requests().len(), 1);
}

#[test]
fn a_renewal_on_its_way_as_the_answer_ends_holds_nobody_up() {
    let fixture = fixture();
    let (mut a, _b, server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    *server.renews.lock().unwrap() = Some(7);
    a.answer("Two beds.");
    ai::wait_until(&mut a.app, "the turn ends", |_| {
        server.turn(&run.chat, 0) == Some(LeaseState::Closed)
    });
    let left = *server.renews.lock().unwrap();
    assert_eq!(left, None, "the renewal came first");
}

/// Write `message` to the files of `chat` as sync brings it from a computer
/// that sent it while the run `run` worked.
fn arrives(computer: &Computer, chat: &str, run: &str, message: &str) {
    let engine = computer.app.workspace_engine().unwrap();
    let read = engine.read_chat(chat).unwrap();
    engine
        .append_pending_chat_message(local_core::AppendChatUserMessageInput {
            chat_id: chat.to_owned(),
            run_id: run.to_owned(),
            content: message.to_owned(),
            epoch: None,
            expected_chat_revision: read.chat.revision,
        })
        .unwrap();
}

/// The computer that sent them is gone, and the one that worked is past its
/// look at what a quit left.
#[test]
fn one_that_arrives_after_its_run_ended_gets_its_answer() {
    let fixture = fixture();
    let (mut a, b, _server) = pair(&fixture);
    let beds = a.start("Plan the beds.");
    a.answer("Two beds.");
    a.ended(1);
    let path = a.chats.create_chat().unwrap().id;
    let path = a.start_again(&path, "Plan the path.");
    a.answer("Gravel.");
    a.ended(2);
    drop(b);
    // As one that reached a limit and waits for Continue.
    let engine = a.app.workspace_engine().unwrap();
    engine
        .update_run_record(&path.id, None, |record| {
            record.properties.insert("status".into(), "waiting".into());
            record.properties.insert("limit".into(), "rounds".into());
        })
        .unwrap();
    a.rest(Duration::from_secs(12));
    arrives(&a, &beds.chat, &beds.id, "Make it three.");
    arrives(&a, &path.chat, &path.id, "Make it wide.");
    a.asked(4);
    assert_eq!(a.waits(&beds.chat) + a.waits(&path.chat), 0);
}

/// B went away and comes back with sync off. A ended without its message.
#[test]
fn one_left_under_a_run_that_ended_gets_its_answer_without_sync() {
    let fixture = fixture();
    let (mut a, mut b, _server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    a.answer("Two beds.");
    a.ended(1);
    drop(a);
    let me = b.device.to_hex();
    b.app.set_lease_site(None);
    b.app.set_device_id(Some(me));
    arrives(&b, &run.chat, &run.id, "Make it three.");
    b.minutes_pass(6);
    b.asked(1);
    assert!(b.last_asked().contains("Make it three."));
}

/// B answered by itself while it was offline, so it counts one run more
/// than A, which still works.
#[test]
fn back_online_a_computer_waits_for_the_run_that_still_works() {
    let fixture = fixture();
    let (mut a, mut b, server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    b.cut_off.store(true, Ordering::SeqCst);
    b.send(&run.chat, "Make it three.");
    b.asked(1);
    b.answer("Three beds.");
    b.ended(1);
    b.cut_off.store(false, Ordering::SeqCst);
    // Until B asks a server that didn't answer it again.
    b.rest(Duration::from_secs(33));
    b.send(&run.chat, "And a path.");
    b.rest(Duration::from_secs(3));
    b.minutes_pass(6);
    b.send(&run.chat, "And a gate.");
    b.rest(Duration::from_secs(3));
    assert_eq!(b.model.requests().len(), 1, "A still works");
    assert_eq!(b.status(&run.id), RunStatus::Running);
    assert_eq!(server.turn(&run.chat, 0), Some(LeaseState::Held));

    a.answer("Two beds.");
    let (here, there) = (a.model.clone(), b.model.clone());
    ai::wait_until(&mut a.app, "one of them answers what waits", |_| {
        here.requests().len() + there.requests().len() > 2
    });
    a.rest(Duration::from_secs(2));
    assert_eq!(total(&a, &b), 3);
    assert_eq!(a.waits(&run.chat), 0);
}

#[test]
fn stop_all_orbs_stops_one_that_starts_meanwhile() {
    let fixture = fixture();
    // Enough of them that withdrawing their approvals takes a moment.
    for index in 0..60 {
        let id = local_core::new_object_id("orb");
        let orb = orbs::orb_file(&id, "", "Wait.\n", "2026-11-01T10:00:00Z");
        let path = MEETINGS_FILE.replace("Meetings", &format!("Aid {index}"));
        support::write(&fixture.root, &path, &orb);
    }
    let server = Arc::new(Server::default());
    let mut a = Computer::open(&fixture, &server, ANA, 7, &[7]);
    a.app.set_lease_site(None);
    a.app.send_to_orb(MEETINGS, "Hello.").unwrap();
    a.asked(1);
    a.answer("Hi.");
    a.rest(Duration::from_secs(1));
    let chats = a.app.ai_chats("orbs");
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(15));
            // Refused when Stop was faster.
            let _ = chats.send_to_orb(MEETINGS, "Go on.");
        });
        a.app.stop_all_orbs().unwrap();
    });
    a.rest(Duration::from_secs(2));
    assert!(a.model.requests().len() == 1 || a.model.cancelled(1));
}

/// A message sent offline gets its answer, and the server is back. You press
/// Stop while the turn's late record is on its way: this computer gives the
/// turn back, or keeps it for a message that you send right after.
#[test]
fn a_turn_taken_as_its_run_ends_is_given_back() {
    for again in [false, true] {
        let fixture = fixture();
        let (mut a, mut b, server) = pair(&fixture);
        let run = a.start("Plan the beds.");
        a.answer("Two beds.");
        a.ended(1);
        a.rest(Duration::from_secs(1));
        a.cut_off.store(true, Ordering::SeqCst);
        let second = a.start_again(&run.chat, "Make it three.");
        server.slow.store(true, Ordering::SeqCst);
        a.cut_off.store(false, Ordering::SeqCst);
        ai::wait_until(&mut a.app, "the late record is on its way", |_| {
            server.slowed.load(Ordering::SeqCst)
        });
        a.chats.stop(&second.id).unwrap();
        let engine = a.app.workspace_engine().unwrap();
        ai::wait_until(&mut a.app, "the run ends", |_| {
            engine.read_object(&second.id).unwrap().properties["status"] == "cancelled"
        });
        a.rest(Duration::from_secs(1));
        if again {
            a.start_again(&run.chat, "Make it four.");
        }
        server.slow.store(false, Ordering::SeqCst);
        if again {
            a.wait_turn(&server, &run.chat, 1, LeaseState::Held);
            continue;
        }
        a.wait_turn(&server, &run.chat, 1, LeaseState::Closed);
        b.send(&run.chat, "And a path.");
        b.asked(1);
    }
}

/// Bring the chats of `from` to `to`, as sync does. With `new`, only the
/// files that `to` doesn't have.
fn bring(from: &Fixture, to: &Fixture, new: bool) {
    let there = ai::chat_files(&to.root);
    let files = ai::chat_files(&from.root);
    if !new {
        for (path, _) in &there {
            std::fs::remove_file(to.root.join(path)).unwrap();
        }
    }
    for (path, text) in files {
        if !new || !there.iter().any(|(known, _)| *known == path) {
            support::write(&to.root, &path, text.as_bytes());
        }
    }
}

/// B sends a message while A works, and A answers it. A's files reach
/// nobody for long after its turn ended: B, which sent the message, and C,
/// which only has it, hear from the server that it has its answer. One that
/// can't hear so answers, and a message never waits for good.
#[test]
fn a_message_gets_one_answer_when_the_files_are_late() {
    const ALL: [u8; 6] = [7, 8, 9, 10, 11, 12];
    let folders = [(); 6].map(|()| fixture());
    let server = Arc::new(Server::default());
    let open = |index: usize| Computer::open(&folders[index], &server, ANA, ALL[index], &ALL);
    let mut a = open(0);
    let run = a.start("Plan the beds.");
    a.answer("Two beds.");
    a.ended(1);
    for folder in &folders[1..] {
        bring(&folders[0], folder, false);
    }
    a.start_again(&run.chat, "And a path.");
    let mut b = open(1);
    b.send(&run.chat, "Make it three.");
    b.rest(Duration::from_secs(1));
    assert_eq!((b.waits(&run.chat), b.model.requests().len()), (1, 0));
    for index in [0, 2, 3, 4, 5] {
        bring(&folders[1], &folders[index], true);
    }
    a.app.rescan();
    a.rest(Duration::from_secs(1));
    a.model.call_tools(1, reads_a_note());
    a.answered = 2;
    a.asked(3);
    assert!(a.last_asked().contains("Make it three."));
    a.answer("Three beds and a path.");
    a.ended(2);

    let mut c = open(2);
    for _ in 0..30 {
        b.rest(Duration::from_millis(250));
        c.rest(Duration::from_millis(250));
    }
    assert_eq!((b.waits(&run.chat), b.model.requests().len()), (1, 0));
    assert_eq!((c.waits(&run.chat), c.model.requests().len()), (1, 0));

    // One that you use next can't tell late files from files that never
    // come, so what you send there takes the message that waits with it.
    let mut d = open(5);
    d.start_again(&run.chat, "And a pond.");
    assert_eq!(d.waits(&run.chat), 0);
    d.answer("Three beds and a pond.");
    d.ended(2);

    // One without the server, and one that asks after the server forgot.
    let mut offline = open(3);
    offline.cut_off.store(true, Ordering::SeqCst);
    offline.asked(1);
    server
        .held
        .lock()
        .unwrap()
        .retain(|_, record| record.body.state != LeaseState::Closed);
    open(4).asked(1);

    bring(&folders[0], &folders[1], false);
    b.app.rescan();
    b.rest(Duration::from_secs(2));
    assert_eq!((b.waits(&run.chat), b.model.requests().len()), (0, 0));
}

/// A answered B's message, and its lid closed before its files went out. On
/// B the message still waits, and B asks nothing by itself. The next message
/// you send there has both answered, once and in order, also after a restart.
#[test]
fn your_next_message_takes_one_that_another_computer_answered() {
    for restart in [false, true] {
        next_message_takes_it(restart);
    }
}

fn next_message_takes_it(restart: bool) {
    let folders = [(); 2].map(|()| fixture());
    let server = Arc::new(Server::default());
    let mut a = Computer::open(&folders[0], &server, ANA, 7, &[7, 8]);
    let run = a.start("Plan the beds.");
    a.answer("Two beds.");
    a.ended(1);
    bring(&folders[0], &folders[1], false);
    a.start_again(&run.chat, "And a path.");
    let mut b = Computer::open(&folders[1], &server, ANA, 8, &[7, 8]);
    b.send(&run.chat, "Make it three.");
    b.rest(Duration::from_secs(1));
    bring(&folders[1], &folders[0], true);
    a.app.rescan();
    a.rest(Duration::from_secs(1));
    a.model.call_tools(1, reads_a_note());
    a.answered = 2;
    a.asked(3);
    a.answer("Three beds and a path.");
    a.ended(2);
    ai::wait_until(&mut a.app, "A's turn ends", |_| {
        server.turn(&run.chat, 1) == Some(LeaseState::Closed)
    });
    a.cut_off.store(true, Ordering::SeqCst);
    b.rest(Duration::from_secs(5));
    assert_eq!((b.waits(&run.chat), b.model.requests().len()), (1, 0));
    if restart {
        drop(b);
        b = Computer::open(&folders[1], &server, ANA, 8, &[7, 8]);
    }

    b.rest(Duration::from_secs(1));
    assert_eq!((b.waits(&run.chat), b.model.requests().len()), (1, 0));

    b.start_again(&run.chat, "And a pond.");
    let said = [
        "Plan the beds.",
        "Two beds.",
        "Make it three.",
        "And a pond.",
    ];
    let asked = b.model.requests()[0].messages.clone();
    assert_eq!(asked.len(), said.len(), "{asked:?}");
    for (line, text) in asked.iter().zip(said) {
        assert!(line.contains(text), "{asked:?}");
    }
    b.answer("Three beds and a pond.");
    b.ended(2);
    b.rest(Duration::from_secs(2));
    assert_eq!((b.waits(&run.chat), b.model.requests().len()), (0, 1));
    assert_eq!(b.said(&run.chat)[..4], said);
    assert_eq!(b.said(&run.chat)[4..], ["Three beds and a pond."]);
}

/// B's message to an Orb waited for A, which answered it, and A's files
/// don't come. B asks the model nothing once it has the turn, nor after a
/// quit that left the message's run as it began.
#[test]
fn a_run_left_without_a_message_asks_nothing() {
    let fixture = fixture();
    let server = Arc::new(Server::default());
    let mut b = Computer::open(&fixture, &server, ANA, 8, &[7, 8]);
    let chat = b.app.send_to_orb(MEETINGS, "Book a trip.").unwrap().chat;
    b.asked(1);
    b.answer("Booked.");
    orbs::wait_for_runs(&mut b.app, MEETINGS, 1);
    b.rest(Duration::from_secs(1));

    server.give_turn(&chat, 1, 7);
    let sent = b.app.send_to_orb(MEETINGS, "Make it May.").unwrap();
    b.rest(Duration::from_secs(1));
    let message = b.chats.pending_messages(&chat).unwrap().remove(0);
    server.write(&format!("{chat}/answer/{message}"), 7, LeaseState::Closed);
    server.write(&format!("{chat}/turn/1"), 7, LeaseState::Closed);
    b.wait_status(&sent.id, RunStatus::Cancelled);
    b.rest(Duration::from_secs(1));
    let said = ["Book a trip.", "Booked.", "Make it May."];
    assert_eq!((b.waits(&chat), b.model.requests().len()), (1, 1));
    assert_eq!(b.said(&chat), said);

    let engine = b.app.workspace_engine().unwrap();
    let record = fixture
        .root
        .join(engine.read_object(&sent.id).unwrap().relative_path);
    let text = std::fs::read_to_string(&record).unwrap();
    assert!(text.contains("status: cancelled"), "{text}");
    drop((engine, b));
    let left = text.replace("status: cancelled", "status: running");
    std::fs::write(&record, left).unwrap();
    let lease = lease_id(&WORKSPACE, &sent.id);
    server.held.lock().unwrap().remove(&(ANA, lease));
    let mut b = Computer::open(&fixture, &server, ANA, 8, &[7, 8]);
    b.app.check_orbs();
    b.wait_status(&sent.id, RunStatus::Cancelled);
    b.rest(Duration::from_secs(1));
    assert_eq!(b.status(&sent.id), RunStatus::Cancelled);
    assert_eq!((b.waits(&chat), b.model.requests().len()), (1, 0));
    assert_eq!(b.said(&chat), said);
}
