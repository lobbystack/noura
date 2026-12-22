//! Writing while the AI works, through AccessKit: Send takes Stop's place
//! once the message box holds something, Escape stops the run once nothing
//! is open over it, and a message the model hasn't read says so.

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

use app_core::ai_client::{
    AiProviderEventStream, AiProviderStreamEvent, AiStreamer, ResolvedAiStreamRequest, Result,
};
use egui::{Key, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};
use futures::channel::mpsc::{UnboundedSender, unbounded};

use crate::{
    chat_files::{CHAT_BOX, Desk, ORB_BOX, chat},
    support::{
        kit::{Ui, open_orb},
        orbs::{app, say},
        press, settle, wait_until,
    },
};

type Events = UnboundedSender<Result<AiProviderStreamEvent>>;

/// A provider that streams what a test tells it to, one request at a time.
#[derive(Default)]
pub struct Held {
    requests: Mutex<Vec<(ResolvedAiStreamRequest, Option<Events>)>>,
}

impl AiStreamer for Held {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let (sender, events) = unbounded();
        self.requests.lock().unwrap().push((request, Some(sender)));
        Box::pin(async move {
            let stream: AiProviderEventStream = Box::pin(events);
            Ok(stream)
        })
    }
}

impl Held {
    pub fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }

    pub fn write(&self, text: &str) {
        let requests = self.requests.lock().unwrap();
        let sender = requests.last().unwrap().1.as_ref().unwrap();
        let text = AiProviderStreamEvent::TextDelta(text.to_owned());
        sender.unbounded_send(Ok(text)).unwrap();
    }

    /// End the last request's answer with `events`.
    pub fn end(&self, events: Vec<Result<AiProviderStreamEvent>>) {
        let sender = self.requests.lock().unwrap().last_mut().unwrap().1.take();
        for event in events {
            sender.as_ref().unwrap().unbounded_send(event).unwrap();
        }
    }

    fn last(&self) -> String {
        let requests = self.requests.lock().unwrap();
        format!("{:?}", requests.last().unwrap().0.messages.last())
    }
}

/// A chat whose first answer comes in.
fn working() -> Option<(Desk, Arc<Held>)> {
    let mut desk = chat()?;
    let held = Arc::new(Held::default());
    app(&mut desk.harness).set_ai_client(held.clone());
    desk.type_in(CHAT_BOX, "Plan the beds.");
    press(&mut desk.harness, Key::Enter);
    asked(&mut desk.harness, &held, 1);
    held.write("Two beds");
    shows(&mut desk.harness, "Two beds");
    Some((desk, held))
}

fn asked(harness: &mut Ui, held: &Arc<Held>, count: usize) {
    let held = held.clone();
    wait_until(harness, move |_| held.count() >= count);
}

fn shows(harness: &mut Ui, text: &str) {
    wait_until(harness, |harness| has(harness, text));
}

fn has(harness: &Ui, text: &str) -> bool {
    harness
        .query_all(By::new().role(Role::Label))
        .any(|node| node.accesskit_node().value().as_deref() == Some(text))
}

/// The box's Stop and Send buttons that show.
fn buttons(harness: &Ui, name: &str) -> Vec<&'static str> {
    let form = harness.get_by_role_and_label(Role::Form, name);
    ["Stop", "Send"]
        .into_iter()
        .filter(|label| form.query_by_role_and_label(Role::Button, label).is_some())
        .collect()
}

/// Your messages: the text of each, and what its article says beside it.
fn yours(harness: &Ui) -> Vec<Vec<String>> {
    harness
        .query_all(By::new().role(Role::Article).label("You"))
        .map(|article| {
            article
                .query_all(By::new().role(Role::Label))
                .filter_map(|node| node.accesskit_node().value())
                .collect()
        })
        .collect()
}

#[test]
fn text_turns_stop_into_send_and_the_message_waits_for_the_next_run() {
    let Some((mut desk, held)) = working() else {
        return;
    };
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Stop"]);
    desk.type_in(CHAT_BOX, " ");
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Stop"]);
    press(&mut desk.harness, Key::Backspace);
    desk.type_in(CHAT_BOX, "Make it three.");
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Send"]);
    assert_eq!(desk.harness.unnamed_widgets(), Vec::<String>::new());
    press(&mut desk.harness, Key::Enter);
    wait_until(&mut desk.harness, |harness| yours(harness).len() == 2);
    assert_eq!(desk.text(CHAT_BOX), "");
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Stop"]);
    assert_eq!(
        yours(&desk.harness)[1],
        ["Make it three.".to_owned(), "Pending".to_owned()]
    );
    // It's beside the message, not under it.
    let label = |text: &str| {
        let mut labels = desk.harness.query_all(By::new().role(Role::Label));
        labels
            .find(|node| node.accesskit_node().value().as_deref() == Some(text))
            .unwrap()
            .rect()
    };
    let (note, text) = (label("Pending"), label("Make it three."));
    // The run's own line stays with the run, over what waits.
    let working = desk.harness.get_by_label_contains("Working").rect();
    assert!(working.bottom() < text.top(), "{working:?} {text:?}");
    assert!(note.right() < text.left(), "{note:?} {text:?}");
    assert!((note.center().y - text.center().y).abs() < 2.0);
    assert_eq!(held.count(), 1);

    held.end(say("."));
    asked(&mut desk.harness, &held, 2);
    wait_until(&mut desk.harness, |harness| !has(harness, "Pending"));
    assert!(held.last().contains("Make it three."));
    held.end(say("Three beds."));
    shows(&mut desk.harness, "Three beds.");
    wait_until(&mut desk.harness, |harness| {
        buttons(harness, CHAT_BOX) == ["Send"]
    });
    assert_eq!(
        yours(&desk.harness),
        [["Plan the beds."], ["Make it three."]]
    );
    assert_eq!(held.count(), 2);
}

#[test]
fn a_file_turns_stop_into_send_too() {
    let Some((mut desk, held)) = working() else {
        return;
    };
    let report = desk.outside("soil.pdf", b"%PDF-1.4");
    desk.attach(CHAT_BOX, &[report]);
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Send"]);
    desk.send(CHAT_BOX);
    shows(&mut desk.harness, "Pending");
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Stop"]);
    assert_eq!(held.count(), 1);
    assert!(desk.said()[1].ends_with("/files/soil.pdf]]"));
}

#[test]
fn escape_stops_the_run_once_the_menus_are_closed() {
    let Some((mut desk, held)) = working() else {
        return;
    };
    // The `@` menu first.
    desk.type_in(CHAT_BOX, "@garl");
    desk.menu_shows(&["Garlic, Notes"]);
    press(&mut desk.harness, Key::Escape);
    settle(&mut desk.harness);
    assert!(!has(&desk.harness, "Stopped."));
    assert_eq!(desk.text(CHAT_BOX), "@garl");

    // Then another menu of the box.
    desk.harness
        .get_by_role_and_label(Role::Form, CHAT_BOX)
        .get_by_role_and_label(Role::ComboBox, "Access")
        .click();
    settle(&mut desk.harness);
    let open = |harness: &Ui| {
        harness
            .query_all(By::new().role(Role::MenuItemRadio))
            .count()
    };
    assert!(open(&desk.harness) > 0);
    press(&mut desk.harness, Key::Escape);
    settle(&mut desk.harness);
    assert_eq!(open(&desk.harness), 0);
    assert!(!has(&desk.harness, "Stopped."));

    // Then the run, and what you typed stays.
    press(&mut desk.harness, Key::Escape);
    shows(&mut desk.harness, "Stopped.");
    assert_eq!(desk.text(CHAT_BOX), "@garl");
    assert_eq!(held.count(), 1);
}

#[test]
fn escape_in_the_box_stops_the_run_and_keeps_the_keyboard() {
    let Some((mut desk, _)) = working() else {
        return;
    };
    desk.type_in(CHAT_BOX, "Wait");
    press(&mut desk.harness, Key::Escape);
    shows(&mut desk.harness, "Stopped.");
    assert_eq!(desk.text(CHAT_BOX), "Wait");
    let written = desk
        .harness
        .get_by_role_and_label(Role::MultilineTextInput, CHAT_BOX);
    assert!(written.is_focused());
}

#[test]
fn escape_in_another_field_leaves_the_run_alone() {
    let Some((mut desk, _)) = working() else {
        return;
    };
    let other = desk
        .harness
        .query_all(By::new().role(Role::Button))
        .find(|button| button.accesskit_node().label().as_deref() == Some("Attach files"))
        .unwrap();
    other.focus();
    settle(&mut desk.harness);
    press(&mut desk.harness, Key::Escape);
    settle(&mut desk.harness);
    std::thread::sleep(std::time::Duration::from_millis(200));
    settle(&mut desk.harness);
    assert!(!has(&desk.harness, "Stopped."));
}

#[test]
fn a_double_click_on_send_stops_nothing() {
    let Some((mut desk, held)) = working() else {
        return;
    };
    desk.type_in(CHAT_BOX, "Make it three.");
    let at = desk
        .harness
        .get_by_role_and_label(Role::Form, CHAT_BOX)
        .get_by_role_and_label(Role::Button, "Send")
        .rect()
        .center();
    // Frames 20 ms apart, as a double click takes less time than the
    // harness's own frames.
    let mut time = desk.harness.ctx.input(|input| input.time);
    let mut step = |harness: &mut Ui| {
        time += 0.02;
        harness.input_mut().time = Some(time);
        harness.step();
    };
    desk.harness.hover_at(at);
    step(&mut desk.harness);
    for _ in 0..2 {
        desk.harness.drag_at(at);
        step(&mut desk.harness);
        desk.harness.drop_at(at);
        step(&mut desk.harness);
    }
    desk.harness.input_mut().time = None;
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Stop"]);
    shows(&mut desk.harness, "Pending");
    std::thread::sleep(std::time::Duration::from_millis(200));
    settle(&mut desk.harness);
    assert!(!has(&desk.harness, "Stopped."));
    assert_eq!(held.count(), 1);
}

#[test]
fn an_orb_takes_a_message_while_it_works() {
    let Some(mut desk) = chat() else { return };
    let held = Arc::new(Held::default());
    app(&mut desk.harness).set_ai_client(held.clone());
    open_orb(&mut desk.harness, "Gardener");
    desk.type_in(ORB_BOX, "Look around.");
    press(&mut desk.harness, Key::Enter);
    asked(&mut desk.harness, &held, 1);
    held.write("Looking");
    shows(&mut desk.harness, "Looking");
    assert_eq!(buttons(&desk.harness, ORB_BOX), ["Stop"]);
    desk.type_in(ORB_BOX, "And the shed.");
    assert_eq!(buttons(&desk.harness, ORB_BOX), ["Send"]);
    press(&mut desk.harness, Key::Enter);
    shows(&mut desk.harness, "Pending");
    held.end(say("."));
    asked(&mut desk.harness, &held, 2);
    assert!(held.last().contains("And the shed."));
    wait_until(&mut desk.harness, |harness| !has(harness, "Pending"));
}
