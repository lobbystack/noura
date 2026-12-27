//! One chat on two computers of one person, against the real server over a
//! slow connection (sync-v2.md §34, Chat turns): one answer at a time, no
//! message lost, and a computer that goes away holds nobody up for good.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_core::AiProviderInput;
use app_core::ai_client::{
    AiProviderEventStream, AiProviderStreamEvent, AiStreamer, ResolvedAiStreamRequest, Result,
};
use futures::channel::mpsc::{UnboundedSender, unbounded};
use plugin_host::{AiChats, AiRequest, AiRun};

use super::Computer;
use super::link::Quality;
use super::loss::conflicts;
use super::smooth::{Room, Who};

type Events = UnboundedSender<Result<AiProviderStreamEvent>>;

/// A model that answers when the test says so, and counts what it's asked.
#[derive(Default)]
struct Model {
    asked: Mutex<Vec<(String, Option<Events>)>>,
}

impl AiStreamer for Model {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let (sender, events) = unbounded();
        let last = format!("{:?}", request.messages.last());
        self.asked.lock().unwrap().push((last, Some(sender)));
        Box::pin(async move {
            let stream: AiProviderEventStream = Box::pin(events);
            Ok(stream)
        })
    }
}

impl Model {
    fn count(&self) -> usize {
        self.asked.lock().unwrap().len()
    }

    fn last(&self) -> String {
        self.asked.lock().unwrap().last().unwrap().0.clone()
    }

    /// Answer every request that waits with `text`.
    fn answer(&self, text: &str) {
        for (_, sender) in self.asked.lock().unwrap().iter_mut() {
            if let Some(sender) = sender.take() {
                // Noura may have stopped listening.
                let _ = sender.unbounded_send(Ok(AiProviderStreamEvent::TextDelta(text.into())));
                let _ = sender.unbounded_send(Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: Vec::new(),
                }));
            }
        }
    }
}

/// One computer's chats and its model.
struct Desk {
    chats: Arc<dyn AiChats>,
    model: Arc<Model>,
    provider: String,
}

impl Desk {
    fn at(computer: &mut Computer) -> Self {
        let model = Arc::new(Model::default());
        let app = computer.harness.state_mut().app_mut();
        app.set_ai_client(model.clone());
        let provider = app
            .save_ai_provider(AiProviderInput {
                id: None,
                name: "Local".to_owned(),
                kind: "ollama".to_owned(),
                model: "llama3".to_owned(),
                endpoint: None,
                enabled: true,
                key: None,
                context_window: None,
                shown_models: None,
                hidden_models: None,
            })
            .unwrap();
        Self {
            chats: app.ai_chats("chat"),
            model,
            provider,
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
}

/// Every message of `chat` that `computer` holds, in order.
fn said(computer: &Computer, chat: &str) -> Vec<String> {
    let engine = computer.harness.state().app().workspace_engine().unwrap();
    engine.read_chat(chat).map_or_else(
        |_| Vec::new(),
        |read| {
            read.messages
                .iter()
                .map(|message| message.content.trim().to_owned())
                .collect()
        },
    )
}

/// Two computers of one person where A answers the first message of a chat
/// that B holds too.
fn answering(quality: Quality) -> (Room, Desk, Desk, String) {
    let mut room = Room::new(Who::OnePerson, quality);
    let (a, b) = (Desk::at(&mut room.a), Desk::at(&mut room.b));
    let chat = a.chats.create_chat().unwrap().id;
    a.send(&chat, "Plan the beds.");
    room.until("A's model is asked", |_, _| a.model.count() == 1);
    room.until("B holds the chat and its run", |_, b| {
        said(b, &chat).contains(&"Plan the beds.".to_owned())
    });
    room.rest(Duration::from_secs(2));
    (room, a, b, chat)
}

/// Both hold the same words, and nothing waits.
fn settled(room: &mut Room, a: &Desk, b: &Desk, chat: &str, count: usize) -> Vec<String> {
    room.until("both hold the whole chat", |one, two| {
        let words = said(one, chat);
        words.len() == count && words == said(two, chat)
    });
    room.until("nothing waits", |_, _| {
        a.chats.pending_messages(chat).unwrap().is_empty()
            && b.chats.pending_messages(chat).unwrap().is_empty()
    });
    said(&room.a, chat)
}

fn one_answers(quality: Quality) {
    let (mut room, a, b, chat) = answering(quality);
    let started = std::time::Instant::now();
    b.send(&chat, "Make it three.");
    println!(
        "{quality:?}: B's message shows after {:?}",
        started.elapsed()
    );
    assert_eq!(b.chats.pending_messages(&chat).unwrap().len(), 1);
    room.until("A holds B's message", |one, _| {
        said(one, &chat).contains(&"Make it three.".to_owned())
    });
    let took = started.elapsed();
    println!("{quality:?}: A holds it after {took:?}");
    assert!(took < Duration::from_secs(6), "B's message took {took:?}");
    assert_eq!((a.model.count(), b.model.count()), (1, 0));
    a.model.answer("Two beds.");
    room.until("someone answers it", |_, _| {
        a.model.count() + b.model.count() == 2
    });
    a.model.answer("Three beds.");
    b.model.answer("Three beds.");
    let words = settled(&mut room, &a, &b, &chat, 4);
    assert_eq!(
        words,
        [
            "Plan the beds.",
            "Two beds.",
            "Make it three.",
            "Three beds."
        ]
    );
    room.rest(Duration::from_secs(8));
    assert_eq!(
        a.model.count() + b.model.count(),
        2,
        "nothing is paid twice"
    );
}

#[test]
fn a_message_waits_for_the_computer_that_answers() {
    one_answers(Quality::round_trip(30));
}

#[test]
fn a_message_waits_for_the_computer_that_answers_far_away() {
    one_answers(Quality::round_trip(300));
}

fn both_at_once(quality: Quality) {
    let (mut room, a, b, chat) = answering(quality);
    a.model.answer("Two beds.");
    settled(&mut room, &a, &b, &chat, 2);
    room.rest(Duration::from_secs(3));
    for round in 1..=3 {
        let before = a.model.count() + b.model.count();
        let (left, right) = (format!("Left {round}."), format!("Right {round}."));
        std::thread::scope(|scope| {
            scope.spawn(|| a.send(&chat, &left));
            scope.spawn(|| b.send(&chat, &right));
        });
        room.until("one is asked", |_, _| {
            a.model.count() + b.model.count() > before
        });
        room.rest(Duration::from_secs(6));
        assert_eq!(
            a.model.count() + b.model.count(),
            before + 1,
            "round {round}: one run at a time"
        );
        // The other message joins the run or gets the next one.
        room.within(
            "both messages are answered",
            Duration::from_secs(90),
            |one, _| {
                a.model.answer("Yes.");
                b.model.answer("Yes.");
                let words = said(one, &chat);
                words.contains(&left)
                    && words.contains(&right)
                    && words.last().is_some_and(|last| last == "Yes.")
                    && a.chats.pending_messages(&chat).unwrap().is_empty()
            },
        );
        room.rest(Duration::from_secs(6));
        let paid = a.model.count() + b.model.count() - before;
        println!("{quality:?}, round {round}: {paid} requests");
        assert!(paid <= 2, "round {round}: {paid} requests for two messages");
        room.until("both hold the same chat", |one, two| {
            said(one, &chat) == said(two, &chat)
        });
    }
}

#[test]
fn both_computers_sending_at_once_start_one_run() {
    both_at_once(Quality::round_trip(30));
}

#[test]
fn both_computers_sending_at_once_start_one_run_far_away() {
    both_at_once(Quality::round_trip(300));
}

/// A goes to sleep while it answers: B takes over once A's lease ran out,
/// and A, awake again, pays for nothing more.
#[test]
fn a_computer_that_falls_asleep_gives_the_chat_up() {
    let (mut room, a, b, chat) = answering(Quality::round_trip(100));
    b.send(&chat, "Make it three.");
    room.until("A holds B's message", |one, _| {
        said(one, &chat).contains(&"Make it three.".to_owned())
    });
    room.link_a.cut();
    let took = room.within("B takes over", Duration::from_secs(120), |_, _| {
        b.model.count() == 1
    });
    println!("B took over after {took:?}");
    assert!(b.model.last().contains("Make it three."));
    room.link_a.restore();
    room.rest(Duration::from_secs(20));
    a.model.answer("Late.");
    b.model.answer("Three beds.");
    room.rest(Duration::from_secs(20));
    println!("A {:?}\nB {:?}", said(&room.a, &chat), said(&room.b, &chat));
    assert_eq!((a.model.count(), b.model.count()), (1, 1));
    assert_eq!(said(&room.a, &chat), said(&room.b, &chat));
    assert_eq!(
        said(&room.a, &chat).last().map(String::as_str),
        Some("Three beds.")
    );
}

/// A answered B's message with its lid about to close, so nobody heard, and
/// B answered it too. Once A is back, both computers hold both answers and
/// nobody asks again. Each keeps its own version of the message and of the
/// chat's file, and Sync asks about both.
#[test]
fn a_computer_that_comes_back_with_its_own_answer_asks_nothing_again() {
    let (mut room, a, b, chat) = answering(Quality::round_trip(100));
    b.send(&chat, "Make it three.");
    room.until("A holds B's message", |one, _| {
        said(one, &chat).contains(&"Make it three.".to_owned())
    });
    room.link_a.cut();
    a.model.answer("Two beds.");
    room.until("A answers it alone", |_, _| a.model.count() == 2);
    a.model.answer("Three beds, says A.");
    room.within("B takes over", Duration::from_secs(120), |_, _| {
        b.model.count() == 1
    });
    b.model.answer("Three beds, says B.");
    room.rest(Duration::from_secs(5));
    room.link_a.restore();
    let answers = ["Three beds, says A.", "Three beds, says B."];
    room.until("both hold both answers", |one, two| {
        [one, two].iter().all(|side| {
            let said = said(side, &chat);
            said.len() == 5 && said.ends_with(&["Three beds, says B.".to_owned()])
        }) && conflicts(one) == 2
            && conflicts(two) == 2
    });
    room.rest(Duration::from_secs(20));
    println!("A {:?}\nB {:?}", said(&room.a, &chat), said(&room.b, &chat));
    for side in [&room.a, &room.b] {
        let said = said(side, &chat);
        assert_eq!(said.len(), 5, "{said:?}");
        for text in answers.iter().chain(&["Make it three."]) {
            let count = said.iter().filter(|line| line == text).count();
            assert_eq!(count, 1, "{text}: {said:?}");
        }
    }
    for desk in [&a, &b] {
        assert!(desk.chats.pending_messages(&chat).unwrap().is_empty());
    }
    assert_eq!((a.model.count(), b.model.count()), (2, 1));
}
