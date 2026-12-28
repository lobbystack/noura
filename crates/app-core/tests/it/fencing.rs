//! Fencing of run checkpoints by lease epoch (ADR 0013): a device that lost
//! its lease writes nothing and its checkpoint refuses with `lease_lost`,
//! and when two devices write one run record under different epochs every
//! device keeps the higher epoch, moves the other to review, and reports
//! the lower epoch's messages as stale.

use crate::support::{
    FakeSystem, Fixture,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
};
use app_core::{App, LeaseError, LeaseSite, LeaseTransport};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::records::{RunLease, Signed, lease_id, transition};
use sync_protocol::types::{Id, SecretKey};

const WORKSPACE: Id = Id([0x5a; 16]);
const ACCOUNT: Id = Id([0xa1; 16]);

fn keys(seed: u8) -> DeviceKeys {
    DeviceKeys::from_seeds(&SecretKey([seed; 32]), SecretKey([!seed; 32]))
}

#[derive(Default)]
struct LeaseServer {
    held: Mutex<HashMap<Id, Signed<RunLease>>>,
    conflicts: AtomicUsize,
}

impl LeaseServer {
    fn force(&self, record: Signed<RunLease>) {
        self.held.lock().unwrap().insert(record.body.lease, record);
    }
}

impl LeaseTransport for LeaseServer {
    fn put(&self, record: &Signed<RunLease>) -> Result<(), LeaseError> {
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
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(crate::support::ai::provider(
            "Local", "ollama", "llama3", None,
        ))
        .unwrap();
    }
    (app, system)
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(std::time::Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_lost_lease_writes_nothing() {
    let fixture = fixture();
    let provider = Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Done.".to_owned())
        } else {
            Reply::Call(
                "read".to_owned(),
                serde_json::json!({ "path": MEETINGS_FILE }),
            )
        }
    });
    let (mut app, system) = launch(&fixture, provider);
    let server = Arc::new(LeaseServer::default());
    let mut known = site(&server, keys(7));
    known
        .devices
        .insert(keys(9).device(), keys(9).signing().public());
    app.set_lease_site(Some(known));

    // Hold the tool call at its gate, so the run stays at the checkpoint
    // it just wrote while the lease moves to another device.
    let reached = Arc::new(AtomicBool::new(false));
    let release = Arc::new(AtomicBool::new(false));
    let gate = {
        let (reached, release) = (reached.clone(), release.clone());
        Arc::new(move |tool: &str| {
            if tool != "read" {
                return;
            }
            reached.store(true, Ordering::SeqCst);
            while !release.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(10));
            }
        })
    };
    app.set_ai_tool_gate(Some(gate));
    app.send_to_orb(MEETINGS, "List my notes.").unwrap();
    wait_for("the tool call waits", || reached.load(Ordering::SeqCst));
    let run = orbs::runs(&app, MEETINGS)[0].id.clone();
    assert_eq!(app.lease_epoch(&run), Some(1));
    wait_for("the first checkpoint", || {
        let record = &orbs::run_files(&fixture.root)[0].1;
        crate::support::ai::frontmatter(record, "step").as_deref() == Some("1")
    });
    let before = orbs::run_files(&fixture.root)[0].1.clone();

    // Another device takes the lease at the next epoch while this one is
    // renewing, so its renewal conflicts and this device holds none.
    // The run's lease, not its chat's turn, which is one too.
    let lease = lease_id(&WORKSPACE, &run);
    let ours = server.held.lock().unwrap()[&lease].clone();
    let other = keys(9);
    let theirs = Signed::sign(
        RunLease {
            epoch: 2,
            holder: Some(other.device()),
            signer: other.device(),
            ..ours.body.clone()
        },
        other.signing(),
    );
    server.force(theirs);
    system.set_clock("2026-11-16T14:00:20Z", "America/Toronto");
    wait_for("the renewal meets the theft", || {
        server.conflicts.load(Ordering::SeqCst) > 0
    });
    // The keeper's renewal notice clears this device's lease.
    wait_for("this device drops the lease", || {
        app.lease_epoch(&run).is_none()
    });

    let refused = app.checkpoint_run_at(&run, 9).unwrap_err();
    assert_eq!(refused.code, "lease_lost");
    let after = orbs::run_files(&fixture.root)[0].1.clone();
    assert_eq!(before, after, "a lost lease writes no checkpoint");
    release.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(50));
    crate::support::settle(&mut app);
}

#[test]
fn higher_epoch_wins() {
    // Two engines sync one workspace through the real test sync server.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let (chosen, stale, files) = runtime.block_on(async {
        let crate::sync_support::Pair {
            server: _server,
            proxy: _proxy,
            laptop,
            mut service,
            a,
            mut sync_a,
            mut desktop,
            b,
            mut sync_b,
        } = crate::sync_support::pair().await;
        let path = "Orbs/Meetings/Runs/2026-12-14/orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b.md";
        let record = |epoch: u64, step_epochs: &str, body: &str| {
            format!(
                "---\nid: orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b\ntype: orb-run\n\
                 orb_id: orb_00000000000000000000000000\n\
                 chat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\n\
                 started_by: you\nstatus: running\nstep: 1\nexecutor: null\n\
                 epoch: {epoch}\nstep_epochs:\n{step_epochs}finished: null\n---\n{body}"
            )
        };
        a.write(path, record(1, "- 1\n", "").as_bytes());
        sync_a.round(&mut service, 0).await.expect("a round");
        sync_b.round(&mut desktop.service, 0).await.expect("a round");

        // Each device writes the same step under a different epoch.
        let ours = record(3, "- 3\n", "- `read` · completed\n");
        let theirs = record(4, "- 4\n", "- `read` · completed\n");
        a.write(path, ours.as_bytes());
        b.write(path, theirs.as_bytes());
        sync_a.round(&mut service, 0).await.expect("a round");
        sync_b.round(&mut desktop.service, 0).await.expect("a round");
        sync_a.round(&mut service, 0).await.expect("a round");
        // Both devices send the resolutions they signed.
        for _ in 0..3 {
            sync_b.round(&mut desktop.service, 0).await.expect("a round");
            sync_a.round(&mut service, 0).await.expect("a round");
        }

        let chosen = theirs.into_bytes();
        let stale = ours.into_bytes();
        assert_eq!(a.files()[path], chosen, "the laptop keeps epoch 4");
        assert_eq!(b.files()[path], chosen, "the desktop keeps epoch 4");

        // The lower epoch lands in each device's review store, not in a
        // conflict that waits for you.
        let review = |folder: &crate::sync_support::Folder, device: Id| {
            let dir = folder
                .path(".noura/sync")
                .join(device.to_hex())
                .join("conflicts");
            let mut found = Vec::new();
            let mut stack = vec![dir];
            while let Some(next) = stack.pop() {
                for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
                    if entry.path().is_dir() {
                        stack.push(entry.path());
                    } else {
                        found.push(std::fs::read(entry.path()).unwrap());
                    }
                }
            }
            found
        };
        assert!(
            review(&a, laptop.id()).contains(&stale),
            "epoch 3 went to review on the laptop"
        );
        assert!(
            review(&b, desktop.id()).contains(&stale),
            "epoch 3 went to review on the desktop"
        );
        assert_eq!(sync_a.status().conflicts, 0);
        assert_eq!(sync_b.status().conflicts, 0);

        // Fold the synced files into a workspace fixture to read the run
        // view: the epoch 3 message the record doesn't list is stale.
        let record_bytes = b.files()[path].clone();
        let chat_id = "chat_01jd8x3k9q2m7v4c6b1n0p5r8c";
        let chat = format!(
            "---\nid: {chat_id}\ntype: chat\ntitle: Thread\nretention: permanent\nretention_days: null\n\
             created: 2026-12-14T10:00:00Z\nupdated: 2026-12-14T10:01:00Z\n---\n"
        );
        let message = |id: &str, epoch: u64, content: &str| {
            format!(
                "---\nid: chat-message_{id}\ntype: chat-message\nchat_id: {chat_id}\n\
                 run_id: orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b\nkind: assistant\nstatus: completed\n\
                 content_type: text/markdown\nprovider_id: local\nmodel_id: llama3\n\
                 error_code: null\nsummarizes_through_message_id: null\nepoch: {epoch}\n\
                 created: 2026-12-14T10:00:00Z\nupdated: 2026-12-14T10:00:00Z\n---\n{content}"
            )
        };
        let files: Vec<(String, Vec<u8>)> = vec![
            (path.to_owned(), record_bytes),
            (
                "Chats/Thread--5r8c0c/chat.md".to_owned(),
                chat.into_bytes(),
            ),
            (
                "Chats/Thread--5r8c0c/messages/2026-12-14/chat-message_01jd8x3k9q2m7v4c6b1n0p5r8d.md"
                    .to_owned(),
                message("01jd8x3k9q2m7v4c6b1n0p5r8d", 4, "Fresh answer.").into_bytes(),
            ),
            (
                "Chats/Thread--5r8c0c/messages/2026-12-14/chat-message_01jd8x3k9q2m7v4c6b1n0p5r8e.md"
                    .to_owned(),
                message("01jd8x3k9q2m7v4c6b1n0p5r8e", 3, "Stale answer.").into_bytes(),
            ),
        ];
        (chosen, stale, files)
    });
    assert_ne!(chosen, stale);
    let files_ref: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let fixture = Fixture::new(&files_ref);
    let app = fixture.app();
    let view = app
        .read_run_view("orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b")
        .unwrap();
    assert!(
        view.stale_messages
            .iter()
            .any(|m| m.text == "Stale answer."),
        "epoch 3's message is stale: {:?}",
        view.stale_messages
    );
    assert!(
        view.stale_messages
            .iter()
            .all(|m| m.text != "Fresh answer."),
        "epoch 4's message is current"
    );
    assert!(
        !view.thread.iter().any(|item| matches!(
            item,
            app_core::ThreadItem::Message(m) if m.text == "Stale answer."
        )),
        "the stale message stays out of the Thread"
    );
}

#[test]
fn state_resumes_on_another_device() {
    // A run that waits for approval at each step boundary, with its
    // checkpoint and messages written, on one engine.
    let file = orbs::orb_file(
        MEETINGS,
        "tools:\n- write\napproval: ask\nwrites:\n- '*'\n",
        "You do the task.\n",
        "2026-11-01T10:00:00Z",
    );
    let fixture = Fixture::new(&[(MEETINGS_FILE, &file)]);
    let provider = Scripted::new(|request| {
        let results = request
            .messages
            .iter()
            .filter(|message| message.starts_with("tool: result"))
            .count();
        if results < 2 {
            Reply::Call(
                "write".to_owned(),
                serde_json::json!({
                    "path": format!("Notes/Hi-{results}.md"),
                    "content": "hi\n",
                }),
            )
        } else {
            Reply::Text("Done.".to_owned())
        }
    });
    let (mut first, _) = launch(&fixture, provider.clone());
    let Some(probe) = crate::support::plugins::folder_for(
        "probe_plugin",
        "probe",
        &["name = \"views\"", "name = \"tools\""],
    ) else {
        return;
    };
    crate::support::plugins::install_and_enable(&mut first, probe.path(), "probe");
    first.send_to_orb(MEETINGS, "Say hi.").unwrap();
    let mut run = String::new();
    for boundary in 0..2 {
        crate::support::plugins::wait_until(&mut first, "the run asks before its call", |app| {
            app.ai_tool_prompt().is_some()
        });
        let id = orbs::runs(&first, MEETINGS)[0].id.clone();
        if run.is_empty() {
            run = id;
        } else {
            assert_eq!(run, id);
        }
        let live = first
            .live_run_state(&run)
            .expect("the live machine state at the boundary");

        // Another engine reads the workspace's files as sync delivered
        // them.
        let copied: Vec<(String, Vec<u8>)> = crate::support::files_recursive(&fixture.root)
            .into_iter()
            .filter(|(path, _)| !path.starts_with(".noura/"))
            .collect();
        let copied_refs: Vec<(&str, &[u8])> = copied
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
            .collect();
        let other_fixture = Fixture::new(&copied_refs);
        let (mut second, _) = launch(&other_fixture, provider.clone());
        let probe2 = crate::support::plugins::folder_for(
            "probe_plugin",
            "probe",
            &["name = \"views\"", "name = \"tools\""],
        )
        .unwrap();
        crate::support::plugins::install_and_enable(&mut second, probe2.path(), "probe");
        let resumed = second
            .resumed_run_state(&run)
            .expect("the resumed state from the files");
        assert!(
            live.equals_apart_from_transient(&resumed),
            "boundary {boundary}: live {live:?} and resumed {resumed:?} agree"
        );
        second.close_window();
        if boundary == 0 {
            let prompt = crate::support::ai::tool_prompt(&mut first);
            first.answer_ai_tool(&prompt, true);
        }
    }
    first.close_window();
}

const RUN: &str = "Orbs/Meetings/Runs/2026-12-14/orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b.md";

/// A run record as a device writes it, with the computer or none as its
/// executor.
fn run_record(status: &str, step: u32, epoch: u64, executor: Option<&str>) -> String {
    let executor = executor.unwrap_or("null");
    format!(
        "---\nid: orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b\ntype: orb-run\n\
         orb_id: orb_00000000000000000000000000\n\
         chat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\n\
         started_by: you\nstatus: {status}\nstep: {step}\nexecutor: {executor}\n\
         epoch: {epoch}\nfinished: null\n---\n"
    )
}

const COMPUTER: &str = "01jd8x3k9q2m7v4c6b1n0p5r8d";
const RUNNER: &str = "01jd8x3k9q2m7v4c6b1n0p5r8e";

/// What one device writes between the rounds.
enum Turn {
    /// The phone writes this record.
    Phone(String),
    /// The computer writes this record.
    Computer(String),
    /// The phone syncs once.
    PhoneSyncs,
    /// The computer syncs once.
    ComputerSyncs,
}

/// Queues a run on both devices, plays `turns`, then syncs until nothing is
/// left to send. Returns the record each device ends with and how many
/// conflicts each shows, the phone's first.
fn cross(turns: Vec<Turn>) -> [(String, u64); 2] {
    cross_with(None, turns)
}

/// [`cross`], with `beside`, a file the phone writes along with its first
/// record, which both devices have to end with as it was.
fn cross_with(beside: Option<(&str, &str)>, turns: Vec<Turn>) -> [(String, u64); 2] {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let crate::sync_support::Pair {
            server: _server,
            proxy: _proxy,
            laptop: _laptop,
            mut service,
            a,
            mut sync_a,
            mut desktop,
            b,
            mut sync_b,
        } = crate::sync_support::pair().await;
        a.write(RUN, run_record("queued", 0, 0, None).as_bytes());
        sync_a.round(&mut service, 0).await.expect("a round");
        sync_b
            .round(&mut desktop.service, 0)
            .await
            .expect("a round");
        if let Some((path, text)) = beside {
            a.write(path, text.as_bytes());
        }
        for turn in turns {
            match turn {
                Turn::Phone(record) => a.write(RUN, record.as_bytes()),
                Turn::Computer(record) => b.write(RUN, record.as_bytes()),
                Turn::PhoneSyncs => {
                    sync_a.round(&mut service, 0).await.expect("a round");
                }
                Turn::ComputerSyncs => {
                    sync_b
                        .round(&mut desktop.service, 0)
                        .await
                        .expect("a round");
                }
            }
        }
        for _ in 0..4 {
            sync_a.round(&mut service, 0).await.expect("a round");
            sync_b
                .round(&mut desktop.service, 0)
                .await
                .expect("a round");
        }
        if let Some((path, text)) = beside {
            for files in [a.files(), b.files()] {
                let held = files.get(path).map(|bytes| String::from_utf8_lossy(bytes));
                assert_eq!(held.as_deref(), Some(text));
            }
        }
        let record = |files: &BTreeMap<String, Vec<u8>>| {
            String::from_utf8(files[RUN].clone()).expect("a text record")
        };
        [
            (record(&a.files()), sync_a.status().conflicts as u64),
            (record(&b.files()), sync_b.status().conflicts as u64),
        ]
    })
}

fn read_run(record: &str) -> workspace_format::orb::OrbRun {
    let workspace_format::ParsedMarkdown::Managed(object) =
        workspace_format::parse_markdown(RUN, record.as_bytes())
    else {
        panic!("the record still parses");
    };
    workspace_format::orb::read_orb_run(&object).unwrap()
}

/// The one record both devices end with, once they agree with no conflict.
fn agreed([phone, computer]: [(String, u64); 2]) -> workspace_format::orb::OrbRun {
    assert_eq!(phone.0, computer.0, "both end on the same bytes");
    assert_eq!((phone.1, computer.1), (0, 0), "no conflict shows");
    read_run(&phone.0)
}

/// A phone cancels a queued run while a computer claims it, so the two
/// records cross. The claim's higher epoch wins, and the stop goes with it.
#[test]
fn a_cancel_that_crosses_the_claim_still_stops_the_run() {
    use Turn::{Computer, Phone};
    let run = agreed(cross(vec![
        Phone(run_record("cancelled", 0, 0, None)),
        Computer(run_record("running", 0, 1, Some(COMPUTER))),
    ]));
    assert_eq!(run.status, workspace_format::orb::RunStatus::Running);
    assert_eq!(run.epoch, 1, "the claim wins");
    assert!(run.stop_requested, "the stop goes with it");
}

/// Both devices resolve the crossing, and the computer writes its next
/// record before it receives the phone's resolution: both are the
/// computer's, at one epoch, so the later one stays and nobody is asked.
#[test]
fn the_computers_next_write_between_the_two_resolutions_is_no_conflict() {
    use Turn::{Computer, ComputerSyncs, Phone, PhoneSyncs};
    for computer_first in [false, true] {
        for (status, step) in [("cancelled", 0), ("running", 1)] {
            let mut turns = vec![
                Phone(run_record("cancelled", 0, 0, None)),
                Computer(run_record("running", 0, 1, Some(COMPUTER))),
            ];
            // Each device sees both records and signs a resolution. Neither
            // has the other's yet when the computer writes.
            turns.extend(if computer_first {
                [ComputerSyncs, PhoneSyncs, ComputerSyncs]
            } else {
                [PhoneSyncs, ComputerSyncs, PhoneSyncs]
            });
            turns.push(Computer(run_record(status, step, 1, Some(COMPUTER))));
            let run = agreed(cross(turns));
            assert_eq!(run.epoch, 1);
            assert_eq!(run.step, step, "{status}: the later step stays");
            if status == "cancelled" {
                assert_eq!(run.status, workspace_format::orb::RunStatus::Cancelled);
            } else {
                assert_eq!(run.status, workspace_format::orb::RunStatus::Running);
                assert!(run.stop_requested, "the stop goes with the later step");
            }
        }
    }
}

/// The same race without a cancel: two versions of the computer's record
/// at one epoch, as when another device resolved an older one meanwhile.
#[test]
fn two_versions_by_one_holder_keep_the_later_step() {
    use Turn::{Computer, Phone};
    for swap in [false, true] {
        let old = run_record("running", 1, 1, Some(COMPUTER));
        let new = run_record("running", 2, 1, Some(COMPUTER));
        let (phone, computer) = if swap { (new, old) } else { (old, new) };
        let run = agreed(cross(vec![Phone(phone), Computer(computer)]));
        assert_eq!(run.step, 2);
        assert!(!run.stop_requested, "nobody asked for a stop");
    }
}

/// A message you send from the phone while the run works waits in the
/// chat, not in the run's record, so it stays whichever record is kept and
/// whichever device syncs first, and the stop you sent with it does too.
#[test]
fn a_message_that_waits_outlasts_the_settling_of_its_runs_records() {
    use Turn::{Computer, ComputerSyncs, Phone, PhoneSyncs};
    let path = "Chats/meetings/messages/2026-12-22/chat-message_01jd8x3k9q2m7v4c6b1n0p5r8f.md";
    let message = "---\nid: chat-message_01jd8x3k9q2m7v4c6b1n0p5r8f\ntype: chat-message\n\
         chat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\n\
         run_id: orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b\nrole: user\npending: true\n---\n\
         Make it three.\n";
    let stopping = run_record("running", 1, 1, Some(COMPUTER))
        .replace("finished: null", "stop_requested: true\nfinished: null");
    for order in [
        [PhoneSyncs, ComputerSyncs, PhoneSyncs],
        [ComputerSyncs, PhoneSyncs, ComputerSyncs],
    ] {
        let mut turns = vec![
            Phone(stopping.clone()),
            Computer(run_record("running", 2, 1, Some(COMPUTER))),
        ];
        turns.extend(order);
        let run = agreed(cross_with(Some((path, message)), turns));
        assert_eq!(run.step, 2, "the later step stays");
        assert!(run.stop_requested, "the stop goes with it");
    }
}

/// Two executors at one epoch mean the server let two hold the run: the
/// conflict waits for you, as it does when a record names none.
#[test]
fn two_holders_at_one_epoch_still_conflict() {
    use Turn::{Computer, Phone};
    for (one, other) in [(Some(RUNNER), Some(COMPUTER)), (None, None)] {
        let [phone, computer] = cross(vec![
            Phone(run_record("running", 1, 1, one)),
            Computer(run_record("running", 2, 1, other)),
        ]);
        assert_eq!((phone.1, computer.1), (1, 1), "{one:?} {other:?}");
    }
}
