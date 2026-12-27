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
use sync_protocol::records::{LeaseState, RunLease, Signed, transition};
use sync_protocol::types::{Id, SecretKey};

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
        let mut held = self.server.held.lock().unwrap();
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
        app.set_lease_site(Some(LeaseSite {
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
        }));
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

    fn rest(&mut self, time: Duration) {
        std::thread::sleep(time);
        support::settle(&mut self.app);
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
    a.rest(Duration::from_secs(3));
    b.rest(Duration::from_secs(1));
    assert_eq!(total(&a, &b), 2);
    let asker = if a.model.requests().len() == 2 {
        &mut a
    } else {
        &mut b
    };
    assert!(asker.last_asked().contains("Make it three."));
    asker.answer("Three beds.");
    a.rest(Duration::from_secs(2));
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
    let (mut a, mut b, _server) = pair(&fixture);
    let first = a.start("Plan the beds.");
    a.answer("Two beds.");
    a.rest(Duration::from_secs(1));
    b.rest(Duration::from_secs(1));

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
    a.rest(Duration::from_secs(2));
    b.rest(Duration::from_secs(1));
    assert_eq!(total(&a, &b), 2, "one of the two runs, the other waits");
    // Whoever answers, both messages get their answer, and nothing twice.
    for _ in 0..3 {
        for computer in [&mut a, &mut b] {
            computer.answer("Yes.");
        }
        a.rest(Duration::from_secs(2));
        b.rest(Duration::from_secs(1));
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
    a.rest(Duration::from_secs(3));
    b.rest(Duration::from_secs(1));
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
    a.rest(Duration::from_secs(2));
    b.answer("Three beds.");
    b.rest(Duration::from_secs(2));
    a.rest(Duration::from_secs(1));
    assert!(a.model.cancelled(0), "A stops what it still asked");
    assert_eq!((a.model.requests().len(), b.model.requests().len()), (1, 1));
    assert_eq!(b.waits(&run.chat), 0);

    // The chat goes on from either.
    a.send(&run.chat, "Thanks.");
    a.asked(2);
}

#[test]
fn an_older_noura_that_vanishes_holds_nobody_up_for_good() {
    let fixture = fixture();
    let (mut a, mut b, server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    // Noura 0.8.0 and older take no lease for a chat.
    a.cut_off.store(true, Ordering::SeqCst);
    server.held.lock().unwrap().clear();
    b.send(&run.chat, "Make it three.");
    b.rest(Duration::from_secs(5));
    assert_eq!(b.model.requests().len(), 0, "it may still answer");
    b.asked(1);
}

#[test]
fn a_computer_that_goes_away_before_its_answer_synced_holds_nobody_up_for_good() {
    let fixture = fixture();
    let (mut a, mut b, server) = pair(&fixture);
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
    b.rest(Duration::from_secs(5));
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

#[test]
fn one_sent_offline_waits_for_the_computer_that_answers() {
    let fixture = fixture();
    let (mut a, mut b, _server) = pair(&fixture);
    let run = a.start("Plan the beds.");
    b.cut_off.store(true, Ordering::SeqCst);
    b.send(&run.chat, "Make it three.");
    b.rest(Duration::from_secs(3));
    assert_eq!((b.model.requests().len(), b.waits(&run.chat)), (0, 1));
    b.cut_off.store(false, Ordering::SeqCst);
    a.answer("Two beds.");
    a.rest(Duration::from_secs(3));
    b.rest(Duration::from_secs(1));
    assert_eq!(total(&a, &b), 2);
}

#[test]
fn a_chat_works_without_the_server() {
    let fixture = fixture();
    let (mut a, _b, _server) = pair(&fixture);
    a.cut_off.store(true, Ordering::SeqCst);
    let run = a.start("Plan the beds.");
    a.answer("Two beds.");
    a.rest(Duration::from_secs(1));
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
    let run = ana.start_again(&run.chat, "And the paths?");
    let engine = ana.app.workspace_engine().unwrap();
    let (synced, own, members) = people(ANA);
    engine.set_sync_people(synced, own, members, Vec::new());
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
}

#[test]
fn run_now_on_both_computers_starts_the_orb_once() {
    let fixture = fixture();
    let (mut a, mut b, _server) = pair(&fixture);
    a.app.send_to_orb(MEETINGS, "Hello.").unwrap();
    a.asked(1);
    a.answer("Hi.");
    a.rest(Duration::from_secs(2));
    b.rest(Duration::from_secs(1));
    let (on_a, on_b) = (a.app.ai_chats("orbs"), b.app.ai_chats("orbs"));
    std::thread::scope(|scope| {
        scope.spawn(|| on_a.run_orb(MEETINGS));
        scope.spawn(|| on_b.run_orb(MEETINGS));
    });
    a.rest(Duration::from_secs(3));
    b.rest(Duration::from_secs(1));
    assert_eq!(total(&a, &b), 2);
    a.answer("Done.");
    b.answer("Done.");
    a.rest(Duration::from_secs(3));
    b.rest(Duration::from_secs(1));
    assert_eq!(total(&a, &b), 2, "and nothing follows");
}
