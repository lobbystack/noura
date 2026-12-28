//! Writing while the AI works, through AccessKit: Send takes Stop's place
//! once the message box holds something and Stop moves beside it, Escape stops the run once nothing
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
    chat_files::{CHAT_BOX, Desk, GARDENER_ID, ORB_BOX, chat},
    support::{
        kit::{Ui, open_orb},
        orbs::{DEFAULT_ORB, Setup, app, days_ago, opened, say},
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
fn text_puts_send_beside_stop_and_the_message_waits_for_the_next_run() {
    let Some((mut desk, held)) = working() else {
        return;
    };
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Stop"]);
    desk.type_in(CHAT_BOX, " ");
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Stop"]);
    press(&mut desk.harness, Key::Backspace);
    desk.type_in(CHAT_BOX, "Make it three.");
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Stop", "Send"]);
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
fn a_file_puts_send_beside_stop_too() {
    let Some((mut desk, held)) = working() else {
        return;
    };
    let report = desk.outside("soil.pdf", b"%PDF-1.4");
    desk.attach(CHAT_BOX, &[report]);
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Stop", "Send"]);
    desk.send(CHAT_BOX);
    shows(&mut desk.harness, "Pending");
    assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Stop"]);
    assert_eq!(held.count(), 1);
    assert!(desk.said()[1].ends_with("/files/soil.pdf]]"));
}

/// The button `label` of the box `name`.
fn button_rect(harness: &Ui, name: &str, label: &str) -> egui::Rect {
    harness
        .get_by_role_and_label(Role::Form, name)
        .get_by_role_and_label(Role::Button, label)
        .rect()
}

/// `inner` keeps inside `outer`.
fn inside(outer: egui::Rect, inner: egui::Rect) -> bool {
    outer.expand(0.5).contains_rect(inner)
}

#[test]
fn stop_stays_left_of_send_and_send_never_moves() {
    for width in [1280.0, 700.0, 560.0] {
        let Some((mut desk, held)) = working() else {
            return;
        };
        desk.harness.set_size(egui::vec2(width, 720.0));
        settle(&mut desk.harness);
        let access = |harness: &Ui| {
            harness
                .get_by_role_and_label(Role::Form, CHAT_BOX)
                .get_by_role_and_label(Role::ComboBox, "Access")
                .rect()
        };
        // An empty box has its one Stop where Send goes.
        let alone = button_rect(&desk.harness, CHAT_BOX, "Stop");
        let before = access(&desk.harness);
        desk.type_in(CHAT_BOX, "Make it three.");
        let stop = button_rect(&desk.harness, CHAT_BOX, "Stop");
        let send = button_rect(&desk.harness, CHAT_BOX, "Send");
        assert_eq!(send, alone, "at {width}");
        assert!(stop.right() <= send.left(), "at {width}: {stop:?} {send:?}");
        assert_eq!(stop.center().y, send.center().y);
        assert_eq!(access(&desk.harness), before, "at {width}");
        // Nothing in the row lies under Stop or past the box.
        let form = desk.harness.get_by_role_and_label(Role::Form, CHAT_BOX);
        assert!(inside(form.rect(), send), "at {width}");
        for role in [Role::ComboBox, Role::Button] {
            for other in form.query_all(By::new().role(role)) {
                let label = other.accesskit_node().label().unwrap_or_default();
                let rect = other.rect();
                assert!(inside(form.rect(), rect), "{label} at {width}: {rect:?}");
                if label != "Stop" && label != "Send" && rect.y_range().contains(stop.center().y) {
                    assert!(rect.right() <= stop.left() + 0.5, "{label} at {width}");
                }
            }
        }
        // It stops the run and keeps what you wrote.
        desk.harness
            .get_by_role_and_label(Role::Form, CHAT_BOX)
            .get_by_role_and_label(Role::Button, "Stop")
            .click();
        shows(&mut desk.harness, "Stopped.");
        assert_eq!(desk.text(CHAT_BOX), "Make it three.");
        assert_eq!(buttons(&desk.harness, CHAT_BOX), ["Send"]);
        assert_eq!(button_rect(&desk.harness, CHAT_BOX, "Send"), alone);
        assert_eq!(held.count(), 1);
    }
}

/// A run of the chat [`away`] makes, on another of your computers.
pub const AWAY: &str = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b";

/// The room before a small button's words.
const CHIP_INSET: f32 = 12.0;

/// The room before a small button's icon.
const ARROW_INSET: f32 = 8.0;

/// This computer, once its workspace syncs.
pub const HERE: &str = "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd";

const AWAY_DEVICE: &str = "abababababababababababababababab";

/// The other computer, for this one to know by name.
pub fn away_place() -> app_core::TestPlace {
    app_core::TestPlace {
        location: app_core::RunLocation::Device {
            id: AWAY_DEVICE.to_owned(),
            name: "Studio Mac".to_owned(),
        },
        destination: None,
        unavailable: None,
    }
}

/// The files of a chat whose run [`AWAY`] works on another computer now.
pub fn away() -> Vec<(String, String)> {
    let now = days_ago(0);
    let folder = "Chats/garden--5r8c0c";
    let chat = "chat_01jd8x3k9q2m7v4c6b1n0p5r8c";
    let times = format!("created: {now}\nupdated: {now}\n");
    let message = "chat-message_01jd8x3k9q2m7v4c6b1n0p5r81";
    let answer = "chat-message_01jd8x3k9q2m7v4c6b1n0p5r82";
    vec![
        (
            format!("{folder}/chat.md"),
            format!(
                "---\nid: {chat}\ntype: chat\ntitle: Garden\nretention: permanent\n\
                 retention_days: null\n{times}---\n"
            ),
        ),
        (
            format!("{folder}/messages/2026-12-22/{message}.md"),
            format!(
                "---\nid: {message}\ntype: chat-message\nchat_id: {chat}\nrun_id: {AWAY}\n\
                 kind: user\nstatus: completed\ncontent_type: text/markdown\n{times}---\n\n\
                 Tidy the garden notes.\n"
            ),
        ),
        (
            format!("{folder}/messages/2026-12-22/{answer}.md"),
            format!(
                "---\nid: {answer}\ntype: chat-message\nchat_id: {chat}\nrun_id: {AWAY}\n\
                 kind: assistant\nstatus: in-progress\ncontent_type: text/markdown\n\
                 provider_id: local\nmodel_id: llama3\n{times}---\n\n\
                 I'll sort them by bed.\n"
            ),
        ),
        (
            format!("{folder}/Runs/2026-12-22/{AWAY}.md"),
            format!(
                "---\nid: {AWAY}\ntype: orb-run\norb_id: {DEFAULT_ORB}\nchat_id: {chat}\n\
                 title: Tidy the garden\nstarted_by: you\nstatus: running\nquiet: false\n\
                 executor: {AWAY_DEVICE}\nplace: {AWAY_DEVICE}\nstarted: {now}\n{times}---\n"
            ),
        ),
    ]
}

/// What names a run's place, by its first words.
fn places(harness: &Ui) -> Vec<(String, egui::Rect)> {
    harness
        .query_all(By::new().role(Role::Button))
        .filter_map(|node| Some((node.accesskit_node().label()?, node.rect())))
        .filter(|(label, _)| label.starts_with("Run on") || label.starts_with("Running on"))
        .collect()
}

#[test]
fn a_chat_says_where_its_run_works_only_when_that_is_elsewhere() {
    let Some((mut desk, _)) = working() else {
        return;
    };
    assert_eq!(places(&desk.harness), []);
    app(&mut desk.harness).set_orb_places(vec![away_place()]);
    settle(&mut desk.harness);
    assert_eq!(places(&desk.harness), []);

    let Some(mut opened) = opened(Setup {
        provider: true,
        files: away(),
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness).set_device_id(Some(HERE.to_owned()));
    app(harness).set_orb_places(vec![away_place()]);
    crate::support::kit::open_page(harness, "Chat");
    wait_until(harness, |harness| !places(harness).is_empty());
    for width in [1280.0, 560.0] {
        harness.set_size(egui::vec2(width, 720.0));
        settle(harness);
        let shown = places(harness);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].0, "Running on Studio Mac");
        // Its words start where the message box does.
        let column = harness.get_by_role_and_label(Role::Form, CHAT_BOX).rect();
        let words = shown[0].1.left() + CHIP_INSET;
        assert!(
            (words - column.left()).abs() < 1.0,
            "at {width}: {words} {column:?}"
        );
    }

    // It says what the run does and stops it, as for one that works here.
    shows(harness, "I'll sort them by bed.");
    assert!(has(harness, "Working"));
    assert!(!has(harness, "Not finished."));
    assert_eq!(buttons(harness, CHAT_BOX), ["Stop"]);
    // Resume is for an answer that a quit cut off here.
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Resume")
            .is_none()
    );

    // On the run's own page it stands in line with what's over and under it.
    app(harness).open_ai_run(
        DEFAULT_ORB,
        Some(&app_core::RunRef {
            run: AWAY.to_owned(),
            chat: "chat_01jd8x3k9q2m7v4c6b1n0p5r8c".to_owned(),
            title: "Tidy the garden".to_owned(),
        }),
        false,
    );
    shows(harness, "Tidy the garden");
    wait_until(harness, |harness| !places(harness).is_empty());
    // The place says that it runs, so nothing else does.
    assert!(!has(harness, "Running"));
    let title = harness
        .query_all(By::new().role(Role::Label))
        .find(|node| node.accesskit_node().value().as_deref() == Some("Tidy the garden"))
        .unwrap()
        .rect();
    let back = harness.get_by_role_and_label(Role::Button, "Back to Chat");
    let back = back.rect();
    // No title above it names the page again.
    assert!(
        !harness.query_all_by_role(Role::Label).any(|node| node
            .accesskit_node()
            .value()
            .as_deref()
            == Some("Chat"))
    );
    // Its arrow starts where the title under it does.
    assert!(
        (back.left() + ARROW_INSET - title.left()).abs() < 1.0,
        "{back:?}"
    );
    assert!(back.bottom() <= title.top(), "{back:?} {title:?}");
    let chip = places(harness)[0].1;
    let stop = harness.get_by_role_and_label(Role::Button, "Stop").rect();
    assert!((chip.left() + CHIP_INSET - title.left()).abs() < 1.0);
    assert!((stop.left() - title.left()).abs() < 1.0, "{stop:?}");
    assert!(stop.top() >= chip.bottom(), "{stop:?} {chip:?}");
}

/// Stop in a chat whose run works on another computer asks that computer
/// to stop it, and so does Stop on the run's own page.
#[test]
fn stop_reaches_a_run_on_another_computer() {
    for page in ["chat", "run"] {
        let Some(mut opened) = opened(Setup {
            provider: true,
            files: away(),
            ..Setup::default()
        }) else {
            return;
        };
        let harness = &mut opened.harness;
        app(harness).set_device_id(Some(HERE.to_owned()));
        app(harness).set_orb_places(vec![away_place()]);
        crate::support::kit::open_page(harness, "Chat");
        wait_until(harness, |harness| !places(harness).is_empty());
        if page == "run" {
            app(harness).open_ai_run(
                DEFAULT_ORB,
                Some(&app_core::RunRef {
                    run: AWAY.to_owned(),
                    chat: "chat_01jd8x3k9q2m7v4c6b1n0p5r8c".to_owned(),
                    title: "Tidy the garden".to_owned(),
                }),
                false,
            );
            shows(harness, "Tidy the garden");
        }
        harness.get_by_role_and_label(Role::Button, "Stop").click();
        let record = opened.root.join(&away()[3].0);
        wait_until(&mut opened.harness, |_| {
            std::fs::read_to_string(&record)
                .unwrap()
                .contains("stop_requested: true")
        });
        // Nothing here settled what the other computer still writes.
        let answer = std::fs::read_to_string(opened.root.join(&away()[2].0)).unwrap();
        assert!(answer.contains("status: in-progress"), "{answer}");
    }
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
    assert_eq!(buttons(&desk.harness, ORB_BOX), ["Stop", "Send"]);
    press(&mut desk.harness, Key::Enter);
    shows(&mut desk.harness, "Pending");
    held.end(say("."));
    asked(&mut desk.harness, &held, 2);
    assert!(held.last().contains("And the shed."));
    wait_until(&mut desk.harness, |harness| !has(harness, "Pending"));
}

/// The page of a run whose message waits goes on to the run that answers
/// it: `orb` works on it, and its box is `name`.
fn an_open_page_goes_on(orb: &str, name: &str) {
    let Some(mut desk) = chat() else { return };
    let held = Arc::new(Held::default());
    app(&mut desk.harness).set_ai_client(held.clone());
    let plugin = if orb == DEFAULT_ORB { "chat" } else { "orbs" };
    if plugin == "orbs" {
        open_orb(&mut desk.harness, "Gardener");
    }
    desk.type_in(name, "Plan the beds.");
    press(&mut desk.harness, Key::Enter);
    asked(&mut desk.harness, &held, 1);
    held.write("Two beds");
    shows(&mut desk.harness, "Two beds");
    desk.type_in(name, "Make it three.");
    press(&mut desk.harness, Key::Enter);
    shows(&mut desk.harness, "Pending");

    let chats = app(&mut desk.harness).ai_chats(plugin);
    let engine = app(&mut desk.harness).workspace_engine().unwrap();
    let chat = engine.list_chats().unwrap()[0].id.clone();
    let runs = || -> Vec<String> {
        let runs = chats.chat_runs(&chat).unwrap();
        runs.into_iter().map(|run| run.id).collect()
    };
    let first = runs();
    assert_eq!(first.len(), 1);
    app(&mut desk.harness).open_ai_run(
        orb,
        Some(&app_core::RunRef {
            run: first[0].clone(),
            chat: chat.clone(),
            title: "Plan the beds.".to_owned(),
        }),
        false,
    );
    settle(&mut desk.harness);
    let back = match orb == DEFAULT_ORB {
        true => "Back to Chat",
        false => "Back to Gardener",
    };
    let on_page = |harness: &Ui| {
        harness
            .query_by_role_and_label(Role::Button, back)
            .is_some()
    };
    wait_until(&mut desk.harness, on_page);
    shows(&mut desk.harness, "Running");
    shows(&mut desk.harness, "Pending");

    held.end(say("."));
    asked(&mut desk.harness, &held, 2);
    held.write("Three beds");
    // The page shows the next run's answer, with no press, and it's still
    // a run's own page, at work.
    shows(&mut desk.harness, "Three beds");
    assert!(on_page(&desk.harness));
    assert!(has(&desk.harness, "Running"));
    wait_until(&mut desk.harness, |harness| !has(harness, "Pending"));
    assert_eq!(runs().len(), 2);
    held.end(say("."));
    shows(&mut desk.harness, "Done");
    assert!(on_page(&desk.harness));
    assert_eq!(held.count(), 2);
}

#[test]
fn an_open_chat_run_goes_on_to_the_run_that_answers_what_waits() {
    an_open_page_goes_on(DEFAULT_ORB, CHAT_BOX);
}

#[test]
fn an_open_orb_run_goes_on_to_the_run_that_answers_what_waits() {
    an_open_page_goes_on(GARDENER_ID, ORB_BOX);
}

#[test]
fn resume_after_a_restart_answers_what_waits() {
    let Some((mut desk, _)) = working() else {
        return;
    };
    desk.type_in(CHAT_BOX, "Make it three.");
    press(&mut desk.harness, Key::Enter);
    shows(&mut desk.harness, "Pending");

    let held = Arc::new(Held::default());
    let mut desk = desk.restarted(held.clone());
    crate::support::kit::open_page(&mut desk.harness, "Chat");
    wait_until(&mut desk.harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Resume")
            .is_some()
    });
    // It waits for you: nothing goes out on its own.
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        settle(&mut desk.harness);
    }
    assert_eq!(held.count(), 0);
    let both = |harness: &Ui| -> Vec<String> {
        yours(harness)
            .into_iter()
            .map(|message| message.join(" "))
            .collect()
    };
    assert_eq!(
        both(&desk.harness),
        ["Plan the beds.", "Make it three. Pending"]
    );

    desk.harness
        .get_by_role_and_label(Role::Button, "Resume")
        .click();
    asked(&mut desk.harness, &held, 1);
    assert!(held.last().contains("Make it three."));
    held.end(say("Three beds."));
    shows(&mut desk.harness, "Three beds.");
    wait_until(&mut desk.harness, |harness| {
        !has(harness, "Pending")
            && harness
                .query_by_role_and_label(Role::Button, "Resume")
                .is_none()
    });
    assert_eq!(both(&desk.harness), ["Plan the beds.", "Make it three."]);
    assert_eq!(held.count(), 1);
}

#[test]
fn resume_goes_on_with_an_answer_a_quit_cut_off_before_noura_does() {
    let Some((desk, _)) = working() else {
        return;
    };
    let held = Arc::new(Held::default());
    let mut desk = desk.restarted(held.clone());
    crate::support::kit::open_page(&mut desk.harness, "Chat");
    // Noura takes the run up by itself in a few seconds. Until then the
    // answer says that it isn't finished, and Resume goes on with it.
    shows(&mut desk.harness, "Not finished.");
    let resume = |harness: &Ui| {
        harness
            .query_by_role_and_label(Role::Button, "Resume")
            .is_some()
    };
    wait_until(&mut desk.harness, resume);
    assert_eq!(held.count(), 0);

    desk.harness
        .get_by_role_and_label(Role::Button, "Resume")
        .click();
    asked(&mut desk.harness, &held, 1);
    wait_until(&mut desk.harness, |harness| {
        !resume(harness) && !has(harness, "Not finished.")
    });
    // Noura's own look finds nothing left to take up.
    app(&mut desk.harness).check_orbs();
    settle(&mut desk.harness);
    assert_eq!(held.count(), 1);
    held.end(say("Three beds."));
    shows(&mut desk.harness, "Three beds.");
    wait_until(&mut desk.harness, |harness| {
        buttons(harness, CHAT_BOX) == ["Send"] && !resume(harness)
    });
    assert_eq!(yours(&desk.harness), [["Plan the beds."]]);
    let engine = app(&mut desk.harness).workspace_engine().unwrap();
    let runs = engine.list_objects("orb-run").unwrap();
    assert_eq!(runs.len(), 1, "the same run went on");
}

/// What the box and a waiting message say in one language.
struct Words {
    language: app_core::LanguageChoice,
    name: &'static str,
    stop: &'static str,
    send: &'static str,
    attach: &'static str,
    access: &'static str,
    you: &'static str,
    pending: &'static str,
    problem: &'static str,
}

const FRENCH: Words = Words {
    language: app_core::LanguageChoice::Fr,
    name: "Posez votre question",
    stop: "Arrêter",
    send: "Envoyer",
    attach: "Joindre des fichiers",
    access: "Accès",
    you: "Vous",
    pending: "En attente",
    problem: "« Mesures du potager pour le printemps prochain » est un dossier ou un lien. \
              Joignez le fichier lui-même.",
};

const SPANISH: Words = Words {
    language: app_core::LanguageChoice::Es,
    name: "Pregunta lo que quieras",
    stop: "Detener",
    send: "Enviar",
    attach: "Adjuntar archivos",
    access: "Acceso",
    you: "Tú",
    pending: "Pendiente",
    problem: "«Mesures du potager pour le printemps prochain» es una carpeta o un enlace. \
              Adjunta el archivo.",
};

fn fits_a_narrow_window_in(words: &Words) {
    let Some((mut desk, _)) = working() else {
        return;
    };
    app(&mut desk.harness).set_language(words.language);
    desk.harness.set_size(egui::vec2(560.0, 720.0));
    settle(&mut desk.harness);
    let name = words.name;
    wait_until(&mut desk.harness, |harness| {
        harness.query_by_role_and_label(Role::Form, name).is_some()
    });
    let alone = button_rect(&desk.harness, name, words.stop);

    // A short message has its note beside it, and a long one under it.
    for message in [
        "Trois.",
        "Dites-moi aussi lesquels ont besoin d'eau tous les jours, car je pars de jeudi à dimanche.",
    ] {
        desk.type_in(name, message);
        assert_eq!(button_rect(&desk.harness, name, words.send), alone);
        let stop = button_rect(&desk.harness, name, words.stop);
        assert!(stop.right() <= alone.left());
        press(&mut desk.harness, Key::Enter);
        shows(&mut desk.harness, message);
    }
    let folder = desk
        .outside("beside.md", b"")
        .with_file_name("Mesures du potager pour le printemps prochain");
    std::fs::create_dir_all(&folder).unwrap();
    desk.type_in(name, "Et ceci");
    desk.attach_named(name, words.attach, &[folder]);

    let form = desk.harness.get_by_role_and_label(Role::Form, name);
    let column = form.rect();
    let page = column.expand2(egui::vec2(0.5, 10_000.0));
    let problem = form.get_by_role_and_label(Role::Alert, words.problem);
    assert!(inside(column, problem.rect()), "{:?}", problem.rect());
    form.get_by_role_and_label(Role::ComboBox, words.access);
    for role in [Role::Button, Role::ComboBox] {
        for control in form.query_all(By::new().role(role)) {
            assert!(inside(column, control.rect()), "{control:?}");
            let label = control.accesskit_node().label();
            let ours = [words.stop, words.send];
            if !ours.contains(&label.as_deref().unwrap_or_default()) {
                let stop = button_rect(&desk.harness, name, words.stop);
                assert!(control.rect().right() <= stop.left() + 0.5, "{control:?}");
            }
        }
    }
    let notes: Vec<egui::Rect> = desk
        .harness
        .query_all(By::new().role(Role::Article).label(words.you))
        .flat_map(|article| {
            let labels = article.query_all(By::new().role(Role::Label));
            labels.collect::<Vec<_>>()
        })
        .inspect(|label| assert!(page.contains_rect(label.rect()), "{label:?}"))
        .filter(|label| label.accesskit_node().value().as_deref() == Some(words.pending))
        .map(|label| label.rect())
        .collect();
    assert_eq!(notes.len(), 2);
    // Each note stays on one line.
    assert!(notes.iter().all(|note| note.height() < 24.0), "{notes:?}");
    // Nothing says it in English.
    for english in ["Pending", "Stop", "Send", "Attach files", "Access"] {
        assert!(!has(&desk.harness, english), "{english}");
        assert!(form.query_by_label(english).is_none(), "{english}");
    }
    assert_eq!(desk.harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn french_fits_a_narrow_window() {
    fits_a_narrow_window_in(&FRENCH);
}

#[test]
fn spanish_fits_a_narrow_window() {
    fits_a_narrow_window_in(&SPANISH);
}
