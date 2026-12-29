//! Messages you send while a run works in the chat: each is on disk at
//! once, waits for the run's next step, and goes to the model after the
//! results of the calls it was making. When the run ends first, a new run
//! answers it. None is lost, and none goes twice.

use std::{
    sync::{Arc, Condvar, Mutex, mpsc},
    time::Duration,
};

use app_core::{AiRunStop, App, PluginAction};
use local_core::{AiToolCall, ChatMessage, ChatMessageKind, ChatMessageStatus};
use plugin_host::{AiChats, AiFlowItem, AiRequest, AiRun, AiRunStatus};
use serde_json::json;
use workspace_format::orb::{RunStatus, read_orb_run};

use crate::support::{
    self, FakeSystem, Fixture,
    ai::{self, FakeProvider},
    orbs::{self, MEETINGS, MEETINGS_FILE},
};

const GARDEN: &str = "Notes/Garden.md";
const SHED: &str = "Notes/Shed.md";

/// Holds each tool call until the test lets them go.
#[derive(Default)]
pub struct Hold {
    state: Mutex<(bool, usize)>,
    changed: Condvar,
}

impl Hold {
    pub fn gate(self: &Arc<Self>) -> app_core::AiToolGate {
        let hold = self.clone();
        Arc::new(move |_| {
            let mut state = hold.state.lock().unwrap();
            state.1 += 1;
            hold.changed.notify_all();
            while !state.0 {
                state = hold.changed.wait(state).unwrap();
            }
        })
    }

    pub fn wait_for(&self, calls: usize) {
        let state = self.state.lock().unwrap();
        let (state, _) = self
            .changed
            .wait_timeout_while(state, Duration::from_secs(60), |state| state.1 < calls)
            .unwrap();
        assert_eq!(state.1, calls, "the calls that started");
    }

    pub fn release(&self) {
        self.state.lock().unwrap().0 = true;
        self.changed.notify_all();
    }
}

/// Holds each tool call until the test lets the ones on its path go.
#[derive(Default)]
pub struct HoldPaths {
    state: Mutex<(Vec<String>, usize)>,
    changed: Condvar,
}

impl HoldPaths {
    pub fn gate(self: &Arc<Self>) -> app_core::AiToolGate {
        let hold = self.clone();
        Arc::new(move |arguments| {
            let arguments: serde_json::Value = serde_json::from_str(arguments).unwrap();
            let path = arguments["path"].as_str().unwrap_or_default();
            let mut state = hold.state.lock().unwrap();
            state.1 += 1;
            hold.changed.notify_all();
            while !state.0.iter().any(|known| known == path) {
                state = hold.changed.wait(state).unwrap();
            }
        })
    }

    /// Wait until `calls` calls have started.
    pub fn wait_for(&self, calls: usize) {
        let state = self.state.lock().unwrap();
        let (state, _) = self
            .changed
            .wait_timeout_while(state, Duration::from_secs(60), |state| state.1 < calls)
            .unwrap();
        assert_eq!(state.1, calls, "the calls that started");
    }

    pub fn release(&self, path: &str) {
        self.state.lock().unwrap().0.push(path.to_owned());
        self.changed.notify_all();
    }
}

struct Desk {
    app: App,
    provider: String,
    model: Arc<FakeProvider>,
    chats: Arc<dyn AiChats>,
    fixture: Fixture,
}

fn fixture() -> Fixture {
    let orb = orbs::orb_file(
        MEETINGS,
        "tools:\n- '*'\nwrites:\n- '*'\n",
        "Follow up.\n",
        "2026-11-01T10:00:00Z",
    );
    Fixture::new(&[
        (MEETINGS_FILE, &orb),
        (GARDEN, b"Beds.\n"),
        (SHED, b"Tools.\n"),
    ])
}

fn open(fixture: Fixture) -> Desk {
    let system = FakeSystem::new();
    system.set_clock("2026-12-20T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    let model = FakeProvider::new();
    app.set_ai_client(model.clone());
    let provider = match app.ai_providers().first() {
        Some(known) => known.id.clone(),
        None => app
            .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap(),
    };
    support::settle(&mut app);
    let chats = app.ai_chats("chat");
    Desk {
        app,
        provider,
        model,
        chats,
        fixture,
    }
}

fn desk() -> Desk {
    open(fixture())
}

fn read_call(id: &str, path: &str) -> AiToolCall {
    AiToolCall {
        call_id: id.to_owned(),
        name: "read".to_owned(),
        arguments: json!({ "path": path }),
    }
}

fn live(run: &AiRun) -> bool {
    matches!(
        run.status,
        AiRunStatus::Streaming | AiRunStatus::WaitingForApproval
    )
}

impl Desk {
    fn request(&self, chat: &str, message: &str) -> AiRequest {
        AiRequest {
            chat: chat.to_owned(),
            provider: self.provider.clone(),
            message: message.to_owned(),
            tools: Vec::new(),
        }
    }

    /// Start a chat with `message`, up to its first request.
    fn start(&mut self, message: &str) -> AiRun {
        let chat = self.chats.create_chat().unwrap().id;
        let run = self.chats.send(self.request(&chat, message)).unwrap();
        self.asked(1);
        run
    }

    fn add(&self, chat: &str, message: &str) -> AiRun {
        self.chats.send_along(self.request(chat, message)).unwrap()
    }

    /// Wait until the model was asked `count` times.
    fn asked(&mut self, count: usize) {
        let model = self.model.clone();
        ai::wait_until(&mut self.app, "the model is asked", |_| {
            model.requests().len() >= count
        });
        assert_eq!(self.model.requests().len(), count);
    }

    /// The chat's part of request `index`: what follows the prompt.
    fn sent(&self, index: usize) -> Vec<String> {
        self.model.requests()[index]
            .messages
            .iter()
            .map(|line| {
                // A result's content is the tool's business.
                match line.strip_prefix("tool: result ") {
                    Some(rest) => format!("result {}", rest.split(' ').next().unwrap()),
                    None => line.clone(),
                }
            })
            .collect()
    }

    fn messages(&self, chat: &str) -> Vec<ChatMessage> {
        self.app
            .workspace_engine()
            .unwrap()
            .read_chat(chat)
            .unwrap()
            .messages
            .into_iter()
            .filter(|message| message.tool_name.as_deref() != Some("noura__instructions"))
            .collect()
    }

    /// The chat as its files hold it: who says what, and what waits.
    fn shown(&self, chat: &str) -> Vec<String> {
        self.messages(chat)
            .iter()
            .map(|message| {
                let what = match message.kind {
                    ChatMessageKind::User if message.pending() => "waits",
                    ChatMessageKind::User => "you",
                    ChatMessageKind::Assistant => "model",
                    ChatMessageKind::ToolCall => return "call".to_owned(),
                    ChatMessageKind::ToolResult => return "result".to_owned(),
                    ChatMessageKind::ContextSummary => "summary",
                };
                format!("{what}: {}", message.content.trim())
            })
            .collect()
    }

    fn ended(&mut self, run: &str) -> AiRun {
        let chats = self.chats.clone();
        ai::wait_until(&mut self.app, "the run ends", |_| {
            chats.read_run(run).is_ok_and(|run| !live(&run))
        });
        self.chats.read_run(run).unwrap()
    }

    /// The runs the chat's messages belong to, in order, each once.
    fn runs(&self, chat: &str) -> Vec<String> {
        let mut runs: Vec<String> = Vec::new();
        for message in self.messages(chat) {
            if !runs.contains(&message.run_id) {
                runs.push(message.run_id);
            }
        }
        runs
    }

    fn close(mut self) -> Fixture {
        self.app.close_window();
        self.fixture
    }
}

#[test]
fn one_sent_during_the_last_answer_gets_a_run_of_its_own() {
    let mut desk = desk();
    let run = desk.start("Plan the beds.");
    let chat = run.chat.clone();
    desk.model.say(0, "Two ");
    // `send` keeps refusing: only the new function adds to a run.
    assert!(desk.chats.send(desk.request(&chat, "And?")).is_err());

    let joined = desk.add(&chat, "Make it three.");
    assert_eq!(joined.id, run.id);
    // It's on disk at once, last, and says that it waits.
    assert_eq!(
        desk.shown(&chat),
        ["you: Plan the beds.", "model: ", "waits: Make it three."]
    );
    let waits = desk.messages(&chat).pop().unwrap();
    assert_eq!(desk.chats.pending_messages(&chat).unwrap(), [waits.id]);
    let file = desk.fixture.read(&waits.relative_path);
    assert!(
        String::from_utf8(file)
            .unwrap()
            .contains("\npending: true\n")
    );

    desk.model.say(0, "beds.");
    desk.model.finish(0);
    desk.asked(2);
    assert_eq!(
        desk.sent(1),
        [
            "user: Plan the beds.",
            "assistant: Two beds.",
            "user: Make it three."
        ]
    );
    assert!(desk.chats.pending_messages(&chat).unwrap().is_empty());
    let runs = desk.runs(&chat);
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0], run.id);
    desk.model.say(1, "Three beds.");
    desk.model.finish(1);
    desk.ended(&runs[1]);
    assert_eq!(
        desk.shown(&chat),
        [
            "you: Plan the beds.",
            "model: Two beds.",
            "you: Make it three.",
            "model: Three beds."
        ]
    );
    assert_eq!(desk.model.requests().len(), 2);
}

#[test]
fn several_sent_during_parallel_calls_go_together_after_every_result() {
    let mut desk = desk();
    let hold = Arc::new(Hold::default());
    desk.app.set_ai_tool_gate(Some(hold.gate()));
    let run = desk.start("What's in my notes?");
    let chat = run.chat.clone();
    desk.model.say(0, "Looking.");
    desk.model.call_tools(
        0,
        vec![read_call("call_1", GARDEN), read_call("call_2", SHED)],
    );
    hold.wait_for(2);
    desk.add(&chat, "Only the garden.");
    desk.add(&chat, "In French.");
    let waiting = desk.chats.pending_messages(&chat).unwrap();
    assert_eq!(waiting.len(), 2);

    hold.release();
    desk.asked(2);
    let expected = [
        "user: What's in my notes?".to_owned(),
        format!(
            "assistant: Looking. | call call_1 read {} | call call_2 read {}",
            json!({ "path": GARDEN }),
            json!({ "path": SHED })
        ),
        "result call_1".to_owned(),
        "result call_2".to_owned(),
        "user: Only the garden.".to_owned(),
        "user: In French.".to_owned(),
    ];
    assert_eq!(desk.sent(1), expected);
    assert_eq!(desk.runs(&chat), std::slice::from_ref(&run.id));
    // Each is placed when the model got it, and has its own file still.
    let given: Vec<ChatMessage> = desk
        .messages(&chat)
        .into_iter()
        .filter(|message| message.given().is_some())
        .collect();
    let ids: Vec<&String> = given.iter().map(|message| &message.id).collect();
    assert_eq!(ids, waiting.iter().collect::<Vec<_>>());

    // The run goes on as one: its next answer follows them.
    desk.model.call_tools(1, vec![read_call("call_3", GARDEN)]);
    desk.asked(3);
    let sent = desk.sent(2);
    assert_eq!(sent[4..6], expected[4..6]);
    assert!(sent[6].starts_with("assistant: call call_3"), "{sent:?}");
    assert_eq!(sent[7..], ["result call_3"]);
    desk.model.say(2, "Des carrés.");
    desk.model.finish(2);
    assert_eq!(desk.ended(&run.id).status, AiRunStatus::Completed);
    assert_eq!(desk.model.requests().len(), 3);
}

/// The chat as a page draws it: each message's text, `= ` before one that
/// ends its turn, and `steps` for a line of steps.
fn drawn(desk: &Desk, chat: &str) -> Vec<String> {
    let messages = desk.messages(chat);
    let text = |id: &str| {
        let message = messages.iter().find(|message| message.id == id).unwrap();
        message.content.trim().to_owned()
    };
    desk.chats
        .chat_flow(chat, "en")
        .unwrap()
        .iter()
        .map(|item| match item {
            AiFlowItem::Message(id) => text(id),
            AiFlowItem::Answer(answer) => format!("= {}", text(&answer.message)),
            AiFlowItem::Steps(_) => "steps".to_owned(),
        })
        .collect()
}

/// What a run wrote before it took your message is no answer that ended:
/// it gets no footer while the run works, and a run has one footer.
#[test]
fn a_run_that_takes_what_waits_ends_in_one_answer() {
    let mut desk = desk();
    let hold = Arc::new(Hold::default());
    desk.app.set_ai_tool_gate(Some(hold.gate()));
    let run = desk.start("What's in my notes?");
    let chat = run.chat.clone();
    desk.model.say(0, "Looking.");
    desk.model.call_tools(0, vec![read_call("call_1", GARDEN)]);
    hold.wait_for(1);
    desk.add(&chat, "In French.");
    assert_eq!(
        drawn(&desk, &chat),
        ["What's in my notes?", "Looking.", "In French.", "steps"]
    );
    hold.release();
    desk.asked(2);
    assert_eq!(
        drawn(&desk, &chat),
        [
            "What's in my notes?",
            "Looking.",
            "steps",
            "In French.",
            "steps"
        ]
    );
    desk.model.say(1, "Des carrés.");
    desk.model.finish(1);
    desk.ended(&run.id);
    assert_eq!(
        drawn(&desk, &chat),
        [
            "What's in my notes?",
            "Looking.",
            "steps",
            "In French.",
            "= Des carrés."
        ]
    );
    // Your next message starts another turn, so this one keeps its answer.
    desk.chats.send(desk.request(&chat, "Thanks.")).unwrap();
    desk.asked(3);
    assert_eq!(drawn(&desk, &chat)[4..6], ["= Des carrés.", "Thanks."]);
}

#[test]
fn one_sent_while_an_approval_waits_answers_nothing() {
    let mut desk = desk();
    desk.app.set_ai_asks_before_changes(true).unwrap();
    let run = desk.start("Note the shed.");
    let chat = run.chat.clone();
    desk.model.call_tools(
        0,
        vec![AiToolCall {
            call_id: "call_1".to_owned(),
            name: "write".to_owned(),
            arguments: json!({ "path": "Notes/New.md", "content": "Shed.\n" }),
        }],
    );
    let prompt = ai::tool_prompt(&mut desk.app);
    let joined = desk.add(&chat, "Yes, do that.");
    assert_eq!(joined.id, run.id);
    assert_eq!(joined.status, AiRunStatus::WaitingForApproval);
    std::thread::sleep(Duration::from_millis(700));
    support::settle(&mut desk.app);
    assert_eq!(ai::tool_prompt(&mut desk.app).run, prompt.run);
    assert!(!desk.fixture.exists("Notes/New.md"));
    assert_eq!(desk.model.requests().len(), 1);
    assert_eq!(desk.chats.pending_messages(&chat).unwrap().len(), 1);

    desk.app.answer_ai_tool(&prompt, false);
    desk.asked(2);
    let sent = desk.sent(1);
    assert_eq!(sent[2..], ["result call_1", "user: Yes, do that."]);
}

#[test]
fn stop_ends_the_run_and_a_new_one_answers_what_waits() {
    let mut desk = desk();
    let run = desk.start("Plan the beds.");
    let chat = run.chat.clone();
    desk.model.say(0, "One ");
    desk.add(&chat, "Stop, only herbs.");
    desk.chats.stop(&run.id).unwrap();
    desk.asked(2);
    assert_eq!(desk.ended(&run.id).status, AiRunStatus::Cancelled);
    assert_eq!(
        desk.sent(1),
        [
            "user: Plan the beds.",
            "assistant: One",
            "user: Stop, only herbs."
        ]
    );
    // Nothing waits now, so Stop only stops.
    let second = desk.runs(&chat).pop().unwrap();
    desk.chats.stop(&second).unwrap();
    desk.ended(&second);
    std::thread::sleep(Duration::from_millis(300));
    support::settle(&mut desk.app);
    assert_eq!(desk.model.requests().len(), 2);
}

#[test]
fn a_failed_run_keeps_what_waits_for_the_next() {
    let mut desk = desk();
    let run = desk.start("Plan the beds.");
    let chat = run.chat.clone();
    desk.add(&chat, "Three of them.");
    desk.model.fail(0);
    desk.asked(2);
    assert_eq!(desk.ended(&run.id).status, AiRunStatus::Failed);
    assert_eq!(
        desk.sent(1),
        ["user: Plan the beds.", "user: Three of them."]
    );
    // The new run fails too, with nothing waiting: no third one starts,
    // and `resume` answers the same message.
    desk.model.fail(1);
    let second = desk.runs(&chat).pop().unwrap();
    desk.ended(&second);
    support::settle(&mut desk.app);
    assert_eq!(desk.model.requests().len(), 2);
    desk.chats
        .resume(&chat, &desk.provider, Vec::new())
        .unwrap();
    desk.asked(3);
    assert_eq!(desk.sent(2), desk.sent(1));
    let said = desk.shown(&chat);
    let mine = said.iter().filter(|line| line.contains("Three of them."));
    assert_eq!(mine.count(), 1);
}

#[test]
fn one_sent_just_as_the_run_ends_goes_out_once() {
    let mut desk = desk();
    let chat = desk.start("Message 0.").chat;
    let mut open = 0;
    for round in 1..=25_u32 {
        // The answer ends and the message arrives together.
        let (chats, request) = (
            desk.chats.clone(),
            desk.request(&chat, &format!("Message {round}.")),
        );
        let (go, wait) = mpsc::channel();
        let sender = std::thread::spawn(move || {
            wait.recv().unwrap();
            std::thread::sleep(Duration::from_micros(u64::from(round % 9) * 400));
            chats.send_along(request)
        });
        desk.model.say(open, "Done.");
        go.send(()).unwrap();
        desk.model.finish(open);
        sender.join().unwrap().unwrap();
        open += 1;
        desk.asked(open + 1);
        let sent = desk.sent(open);
        assert_eq!(sent.last(), Some(&format!("user: Message {round}.")));
        for known in 0..=round {
            let line = format!("user: Message {known}.");
            let count = sent.iter().filter(|sent| **sent == line).count();
            assert_eq!(count, 1, "{line} in {sent:?}");
        }
    }
    assert!(desk.chats.pending_messages(&chat).unwrap().is_empty());
}

#[test]
fn one_sent_before_the_ended_run_is_recorded_keeps_its_turn() {
    let mut desk = desk();
    for round in 0..5 {
        let before = desk.model.requests().len();
        let chat = desk.chats.create_chat().unwrap().id;
        let run = desk.chats.send(desk.request(&chat, "Plan.")).unwrap();
        desk.asked(before + 1);
        desk.add(&chat, "First.");
        desk.model.say(before, "Done.");
        desk.model.finish(before);
        // The run says it ended a moment before its files do.
        while live(&desk.chats.read_run(&run.id).unwrap()) {
            std::hint::spin_loop();
        }
        desk.add(&chat, "Second.");
        let model = desk.model.clone();
        ai::wait_until(&mut desk.app, "a run answers", |_| {
            model.requests().len() > before + 1
        });
        let next = model.requests().len() - 1;
        model.say(next, "Both.");
        model.finish(next);
        let chats = desk.chats.clone();
        ai::wait_until(&mut desk.app, "nothing waits", |_| {
            chats.pending_messages(&chat).unwrap().is_empty()
        });
        let shown = desk.shown(&chat);
        let place = |text: &str| shown.iter().position(|line| line == text).unwrap();
        assert!(
            place("you: First.") < place("you: Second."),
            "round {round}: {shown:?}"
        );
        for run in desk.runs(&chat) {
            let _ = desk.chats.stop(&run);
            desk.ended(&run);
        }
        support::settle(&mut desk.app);
    }
}

/// A message that waits in `chat` as another device wrote it: for the run
/// `run`, with `created` from that device's clock.
fn from_elsewhere(desk: &Desk, chat: &str, run: &str, text: &str, created: &str) {
    let engine = desk.app.workspace_engine().unwrap();
    let read = engine.read_chat(chat).unwrap();
    let written = engine
        .append_pending_chat_message(local_core::AppendChatUserMessageInput {
            chat_id: chat.to_owned(),
            run_id: run.to_owned(),
            content: text.to_owned(),
            epoch: None,
            expected_chat_revision: read.chat.revision,
        })
        .unwrap()
        .value;
    let file = String::from_utf8(desk.fixture.read(&written.relative_path)).unwrap();
    let file: String = file
        .lines()
        .map(|line| match line.starts_with("created: ") {
            true => format!("created: {created}\n"),
            false => format!("{line}\n"),
        })
        .collect();
    support::write(&desk.fixture.root, &written.relative_path, file.as_bytes());
    engine.rebuild_index().unwrap();
}

#[test]
fn one_from_a_device_whose_clock_is_behind_still_goes_last() {
    let mut desk = desk();
    let hold = Arc::new(Hold::default());
    desk.app.set_ai_tool_gate(Some(hold.gate()));
    let run = desk.start("What's in the garden?");
    desk.model.call_tools(0, vec![read_call("call_1", GARDEN)]);
    hold.wait_for(1);
    let early = "2020-01-01T00:00:00Z";
    from_elsewhere(&desk, &run.chat, &run.id, "And the shed?", early);
    hold.release();
    desk.asked(2);
    let sent = desk.sent(1);
    assert_eq!(sent[0], "user: What's in the garden?");
    assert_eq!(sent[2..], ["result call_1", "user: And the shed?"]);
}

/// As when sync brings in what another device writes to the chat.
#[test]
fn one_sent_while_the_chat_keeps_changing_on_disk_is_kept() {
    let mut desk = desk();
    let run = desk.start("What's in the garden?");
    let engine = desk.app.workspace_engine().unwrap();
    let path = engine.read_chat(&run.chat).unwrap().chat.relative_path;
    let file = String::from_utf8(desk.fixture.read(&path)).unwrap();
    let (target, swap) = (
        desk.fixture.root.join(&path),
        desk.fixture.root.join(".swap"),
    );
    std::thread::scope(|scope| {
        let (changing, changed) = std::sync::mpsc::channel();
        scope.spawn(move || {
            let begun = std::time::Instant::now();
            let mut count = 0;
            while begun.elapsed() < Duration::from_millis(400) {
                count += 1;
                let title = format!("title: {count} ");
                std::fs::write(&swap, file.replace("title: ", &title)).unwrap();
                std::fs::rename(&swap, &target).unwrap();
                let _ = changing.send(());
            }
        });
        changed.recv().unwrap();
        desk.add(&run.chat, "And the shed?");
    });
    assert_eq!(desk.chats.pending_messages(&run.chat).unwrap().len(), 1);
}

/// Without sync, nobody can tell whether the other device still works.
#[test]
fn one_another_device_left_joins_the_run_here_without_sync() {
    let mut desk = desk();
    let hold = Arc::new(Hold::default());
    desk.app.set_ai_tool_gate(Some(hold.gate()));
    let run = desk.start("What's in the garden?");
    desk.model.call_tools(0, vec![read_call("call_1", GARDEN)]);
    hold.wait_for(1);
    // The other device's run, which works in the same chat.
    let engine = desk.app.workspace_engine().unwrap();
    let path = engine.read_object(&run.id).unwrap().relative_path;
    let theirs = local_core::new_object_id("orb-run");
    let record = String::from_utf8(desk.fixture.read(&path)).unwrap();
    let mut lines: Vec<String> = record.lines().map(str::to_owned).collect();
    for line in &mut lines {
        if line.starts_with("executor: ") {
            *line = "executor: dev_01arz3ndektsv4rrffq69g5fav".to_owned();
        }
    }
    let record = lines.join("\n").replace(&run.id, &theirs) + "\n";
    let other = path.replace(&run.id, &theirs);
    assert_ne!(other, path);
    support::write(&desk.fixture.root, &other, record.as_bytes());
    let now = "2026-12-20T14:00:00Z";
    from_elsewhere(&desk, &run.chat, &theirs, "And the shed?", now);
    hold.release();
    desk.asked(2);
    assert_eq!(desk.sent(1).last().unwrap(), "user: And the shed?");
}

#[test]
fn a_run_taken_up_after_a_quit_takes_what_waits() {
    let mut desk = desk();
    let hold = Arc::new(Hold::default());
    desk.app.set_ai_tool_gate(Some(hold.gate()));
    let run = desk.start("What's in the garden?");
    let chat = run.chat.clone();
    desk.model.call_tools(0, vec![read_call("call_1", GARDEN)]);
    hold.wait_for(1);
    desk.add(&chat, "And the shed?");
    desk.app.stop_ai_runs_at(Some(AiRunStop::AfterEffects(2)));
    hold.release();
    ai::wait_until(&mut desk.app, "the run stops", |app| {
        app.ai_runs_stopped() > 0
    });
    std::thread::sleep(Duration::from_millis(150));
    let mut desk = open(desk.close());
    assert_eq!(desk.shown(&chat).last().unwrap(), "waits: And the shed?");
    // One sent before Noura takes the run up joins it too.
    desk.add(&chat, "In French.");
    assert!(desk.model.requests().is_empty());

    desk.app.check_orbs();
    desk.asked(1);
    let sent = desk.sent(0);
    assert_eq!(
        sent[2..],
        ["result call_1", "user: And the shed?", "user: In French."],
        "{sent:?}"
    );
    assert_eq!(desk.runs(&chat), [run.id]);
}

/// Leaves a chat whose run ended as `status`, with a message that waits,
/// as a quit between the run's end and the next run does.
fn left_waiting(status: RunStatus) -> (Desk, String, String) {
    let mut desk = desk();
    // The run's last effect ends it and looks for a message to answer. The
    // one below comes after that, or the run would answer it here.
    desk.app.stop_ai_runs_at(Some(AiRunStop::AfterEffects(2)));
    let run = desk.start("Plan the beds.");
    desk.model.say(0, "Two beds.");
    desk.model.finish(0);
    desk.ended(&run.id);
    ai::wait_until(&mut desk.app, "the run's last look", |app| {
        app.ai_runs_stopped() > 0
    });
    support::settle(&mut desk.app);
    let engine = desk.app.workspace_engine().unwrap();
    let read = engine.read_chat(&run.chat).unwrap();
    engine
        .append_pending_chat_message(local_core::AppendChatUserMessageInput {
            chat_id: run.chat.clone(),
            run_id: run.id.clone(),
            content: "Make it three.".to_owned(),
            epoch: None,
            expected_chat_revision: read.chat.revision,
        })
        .unwrap();
    let path = engine.read_object(&run.id).unwrap().relative_path;
    let text = String::from_utf8(desk.fixture.read(&path)).unwrap();
    let text = text.replace("status: succeeded", &format!("status: {}", status.as_str()));
    drop(engine);
    let fixture = desk.close();
    support::write(&fixture.root, &path, text.as_bytes());
    (open(fixture), run.chat, run.id)
}

#[test]
fn noura_answers_at_launch_what_a_quit_left_after_a_run() {
    let (mut desk, chat, run) = left_waiting(RunStatus::Succeeded);
    desk.app.check_orbs();
    desk.asked(1);
    assert_eq!(
        desk.sent(0),
        [
            "user: Plan the beds.",
            "assistant: Two beds.",
            "user: Make it three."
        ]
    );
    assert_eq!(desk.runs(&chat).len(), 2);
    assert_ne!(desk.runs(&chat)[1], run);
}

#[test]
fn an_interrupted_chat_keeps_what_waits_for_your_next_message() {
    let (mut desk, chat, _) = left_waiting(RunStatus::Interrupted);
    desk.app.check_orbs();
    support::settle(&mut desk.app);
    std::thread::sleep(Duration::from_millis(300));
    assert!(desk.model.requests().is_empty());
    assert_eq!(desk.chats.pending_messages(&chat).unwrap().len(), 1);
    let run = desk.add(&chat, "And a path.");
    desk.asked(1);
    assert_eq!(
        desk.sent(0),
        [
            "user: Plan the beds.",
            "assistant: Two beds.",
            "user: Make it three.",
            "user: And a path."
        ]
    );
    assert!(desk.chats.pending_messages(&chat).unwrap().is_empty());
    desk.model.say(0, "Three beds and a path.");
    desk.model.finish(0);
    desk.ended(&run.id);
    support::settle(&mut desk.app);
    assert_eq!(desk.model.requests().len(), 1);
    assert_eq!(
        desk.shown(&chat),
        [
            "you: Plan the beds.",
            "model: Two beds.",
            "you: Make it three.",
            "you: And a path.",
            "model: Three beds and a path."
        ]
    );
}

/// An answer fails, or a quit cuts it off for good, after a tool ran. Your
/// next message goes on from there: the model reads what the tool gave and
/// how far the answer got.
#[test]
fn your_next_message_goes_on_from_a_cut_off_answer() {
    for quit in [false, true] {
        let mut desk = desk();
        let run = desk.start("What's in the garden?");
        let chat = run.chat.clone();
        desk.model.call_tools(0, vec![read_call("call_1", GARDEN)]);
        desk.asked(2);
        desk.model.say(1, "Beds, and");
        desk.model.fail(1);
        assert_eq!(desk.ended(&run.id).status, AiRunStatus::Failed);
        support::settle(&mut desk.app);
        if quit {
            let answer = desk.messages(&chat).pop().unwrap();
            assert_eq!(answer.kind, ChatMessageKind::Assistant);
            let engine = desk.app.workspace_engine().unwrap();
            let record = engine.read_object(&run.id).unwrap().relative_path;
            drop(engine);
            let fixture = desk.close();
            for path in [answer.relative_path, record] {
                let text = String::from_utf8(fixture.read(&path)).unwrap();
                assert!(text.contains("status: failed"), "{text}");
                let text = text.replace("status: failed", "status: interrupted");
                support::write(&fixture.root, &path, text.as_bytes());
            }
            desk = open(fixture);
            desk.app.check_orbs();
        }
        let before = desk.model.requests().len();
        desk.add(&chat, "And the shed?");
        desk.asked(before + 1);
        let sent = desk.sent(before);
        assert_eq!(sent.len(), 5, "{sent:?}");
        assert_eq!(sent[0], "user: What's in the garden?");
        assert!(sent[1].contains("call_1"), "{sent:?}");
        assert_eq!(
            sent[2..],
            [
                "result call_1",
                "assistant: Beds, and",
                "user: And the shed?"
            ]
        );
    }
}

#[test]
fn an_orb_takes_what_you_add_and_shows_it_even_when_it_ends_quietly() {
    let mut desk = desk();
    let orbs = desk.app.ai_chats("orbs");
    let run = orbs.send_to_orb(MEETINGS, "Check the notes.").unwrap();
    desk.asked(1);
    let hold = Arc::new(Hold::default());
    desk.app.set_ai_tool_gate(Some(hold.gate()));
    desk.model.call_tools(0, vec![read_call("call_1", GARDEN)]);
    hold.wait_for(1);
    let joined = orbs
        .send_along(desk.request(&run.chat, "Look at [[Shed]] too."))
        .unwrap();
    assert_eq!(joined.id, run.id);
    hold.release();
    desk.asked(2);
    let sent = desk.sent(1);
    assert_eq!(sent[2], "result call_1");
    assert!(
        sent[3].starts_with("user: Look at [[Shed]] too.") && sent[3].contains(SHED),
        "{sent:?}"
    );
    // One more while it ends: the Orb's next run answers it.
    orbs.send_along(desk.request(&run.chat, "Anything new?"))
        .unwrap();
    desk.model.say(1, "HEARTBEAT_OK");
    desk.model.finish(1);
    desk.asked(3);
    let sent = desk.sent(2);
    assert_eq!(sent[sent.len() - 2], "assistant: HEARTBEAT_OK");
    assert_eq!(sent[sent.len() - 1], "user: Anything new?");
    let (_, _, messages) = orbs.read_orb(MEETINGS).unwrap();
    assert!(
        messages
            .iter()
            .any(|message| message.content.contains("Look at [[Shed]] too."))
    );
    let engine = desk.app.workspace_engine().unwrap();
    let record = read_orb_run(&engine.read_object(&run.id).unwrap()).unwrap();
    assert!(!record.quiet);
}

#[test]
fn stop_all_orbs_starts_nothing_for_what_waits() {
    let fixture = fixture();
    // Withdrawing the approval of each takes a while, and the run ends
    // before that.
    for index in 0..30 {
        let id = local_core::new_object_id("orb");
        let orb = orbs::orb_file(&id, "", "Wait.\n", "2026-11-01T10:00:00Z");
        let path = MEETINGS_FILE.replace("Meetings", &format!("Aid {index}"));
        assert_ne!(path, MEETINGS_FILE);
        support::write(&fixture.root, &path, &orb);
    }
    let mut desk = open(fixture);
    let orbs = desk.app.ai_chats("orbs");
    let run = orbs.send_to_orb(MEETINGS, "Check the notes.").unwrap();
    desk.asked(1);
    orbs.send_along(desk.request(&run.chat, "And the shed."))
        .unwrap();
    desk.app.stop_all_orbs().unwrap();
    ai::wait_until(&mut desk.app, "the run ends", |_| {
        orbs.read_run(&run.id).is_ok_and(|run| !live(&run))
    });
    std::thread::sleep(Duration::from_millis(300));
    support::settle(&mut desk.app);
    assert_eq!(desk.model.requests().len(), 1);
    assert_eq!(orbs.pending_messages(&run.chat).unwrap().len(), 1);
}

#[test]
fn a_file_attached_to_one_goes_by_the_rules_of_the_run_that_takes_it() {
    let mut desk = desk();
    let run = desk.start("Plan the beds.");
    let chat = run.chat.clone();
    let hold = Arc::new(Hold::default());
    desk.app.set_ai_tool_gate(Some(hold.gate()));
    desk.model.call_tools(0, vec![read_call("call_1", GARDEN)]);
    hold.wait_for(1);
    let outside = desk.fixture.outside().join("soil.pdf");
    std::fs::write(&outside, b"%PDF-1.4").unwrap();
    desk.app.attach_file("chat", &chat, &outside).unwrap();
    // The file alone is a message.
    desk.add(&chat, "");
    assert!(desk.app.attachments("chat", &chat).is_empty());
    let waits = desk.messages(&chat).pop().unwrap();
    assert!(waits.pending() && waits.content.contains("/files/soil.pdf]]"));
    hold.release();
    desk.asked(2);
    let last = desk.sent(1).pop().unwrap();
    assert!(
        last.contains("[Files the person mentioned in this message: Chats/"),
        "{last}"
    );
    assert_eq!(
        desk.messages(&chat)
            .iter()
            .filter(|message| message.status == ChatMessageStatus::Failed)
            .count(),
        0
    );
}
