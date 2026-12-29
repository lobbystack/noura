//! Waiting for you, the review sheet and the Orb panel's settings through
//! AccessKit: each kind of item draws its line, its detail and its
//! buttons; Details opens the approval sheet and Review the review sheet;
//! Continue lets a run go on; the review sheet starts on Keep paused and
//! lists each change; the panel's Runs on and Access are Noura's; and a
//! plugin that places these parts hears nothing of what you do in them.

use crate::support;
use std::{future::Future, path::PathBuf, pin::Pin, sync::Arc, time::Duration};

use app_core::{
    AccessLevel, AiOrbState, App, Platform,
    ai_client::{
        AiContentPart, AiProviderEventStream, AiProviderStreamEvent, AiStreamer, AiToolCall,
        ResolvedAiStreamRequest, Result,
    },
};
use egui::{Key, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{
    FakePicker, FakeSystem, create_workspace, harness_on,
    kit::{Ui, last_event, open_page, opened as kit_opened},
    plugins::{self, CHAT, ORBS},
    press, settle, wait_until,
};

pub(crate) const SECRET: &str = "Notes/Secret.md";

/// What the model asks for "Plan it.", with two choices, and for "Name it.".
const BEANS: &str = "Beans or peas?";
const WHICH: &str = "Which bed?";

/// A model that reads the note outside the Orbs' reads once for "Read
/// it.", over and over for "Keep reading.", asks a question after a long
/// text for "Plan it." and "Name it.", and otherwise answers.
pub(crate) struct Script;

impl AiStreamer for Script {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let said = |part: &AiContentPart| match part {
            AiContentPart::Text { text } => Some(text.clone()),
            _ => None,
        };
        // Your last message, and the tool results since.
        let last = request
            .messages
            .iter()
            .rposition(|message| {
                message.role == "user" && message.content.iter().any(|part| said(part).is_some())
            })
            .unwrap_or(0);
        let asked = request.messages[last]
            .content
            .iter()
            .find_map(said)
            .map(|text| support::typed(&text).to_owned())
            .unwrap_or_default();
        let results = request.messages[last..]
            .iter()
            .flat_map(|message| &message.content)
            .filter(|part| matches!(part, AiContentPart::ToolResult { .. }))
            .count();
        let read = AiProviderStreamEvent::Completed {
            usage: None,
            stop_reason: None,
            tool_calls: vec![AiToolCall {
                call_id: format!("call_{}", request.messages.len()),
                name: "read".into(),
                // Each call differs, as a run that repeats itself ends sooner.
                arguments: serde_json::json!({ "path": SECRET, "note": request.messages.len() }),
            }],
        };
        let ask = |arguments: serde_json::Value| {
            let long = "Every bed has room for a row more.\n\n".repeat(60);
            vec![
                Ok(AiProviderStreamEvent::TextDelta(long)),
                Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: vec![AiToolCall {
                        call_id: format!("call_{}", request.messages.len()),
                        name: "ask".into(),
                        arguments,
                    }],
                }),
            ]
        };
        let events = if (asked == "Read it." && results == 0) || asked == "Keep reading." {
            vec![Ok(read)]
        } else if asked == "Plan it." && results == 0 {
            ask(serde_json::json!({ "question": BEANS, "choices": ["Beans", "Peas"] }))
        } else if asked == "Name it." && results == 0 {
            ask(serde_json::json!({ "question": WHICH }))
        } else {
            vec![
                Ok(AiProviderStreamEvent::TextDelta("Done.".to_owned())),
                Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: Vec::new(),
                }),
            ]
        };
        Box::pin(async move {
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

struct Opened {
    harness: Ui,
    root: PathBuf,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace with the AI plugin on and the provider Local, opened on
/// Files, where you made Meetings and Research, which read only
/// Plants, and Books. `None` when the plugin isn't built.
fn opened() -> Option<Opened> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    create_workspace(app_data.path(), &root);
    for (path, text) in [
        (
            "Projects/Plants/Plants.md",
            "---\nid: project_01jd8x3k9q2m7v4c6b1n0p5r8g\ntype: project\nstatus: active\n---\nGrow.\n",
        ),
        (
            SECRET,
            "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nThe safe's code.\n",
        ),
    ] {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    plugins::install_shipped(app_data.path(), parent.path(), &[CHAT, ORBS], true)?;
    support::set_up_provider(app_data.path());
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |app| {
        app.set_ai_client(Arc::new(Script));
    });
    settle(&mut harness);
    for title in ["Meetings", "Research", "Books"] {
        app(&mut harness).create_orb(title).unwrap();
    }
    // Meetings and Research read only Plants: a narrowing, which needs
    // no approval.
    for name in ["Meetings", "Research"] {
        let path = root.join(format!("Orbs/{name}/{name}.md"));
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("reads: []", "reads:\n- '[[Plants]]'");
        std::fs::write(&path, text).unwrap();
    }
    app(&mut harness).rescan();
    settle(&mut harness);
    assert_eq!(state(&harness, "Meetings"), AiOrbState::Idle);
    // Files' first page no longer lists Waiting for you cards.
    open_page(&mut harness, "Files");
    Some(Opened {
        harness,
        root,
        _folders: (app_data, parent),
    })
}

/// What Meetings' panel shows of what it may do.
fn capabilities(harness: &Ui) -> app_core::OrbCapabilities {
    let meetings = id(harness, "Meetings");
    harness.state().app().orb_capabilities(&meetings).unwrap()
}

/// The ID of the Orb named `title`.
fn id(harness: &Ui, title: &str) -> String {
    harness
        .state()
        .app()
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.title == title)
        .unwrap()
        .id
}

fn app(harness: &mut Ui) -> &mut App {
    harness.state_mut().app_mut()
}

fn state(harness: &Ui, title: &str) -> AiOrbState {
    harness
        .state()
        .app()
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.title == title)
        .unwrap()
        .state
}

/// Another app widens Books: it now reaches a host, with Full access.
fn widen_books(opened: &mut Opened) {
    let path = opened.root.join("Orbs/Books/Books.md");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("network: []", "network:\n- api.stripe.com")
        .replace("full_access: false", "full_access: true");
    std::fs::write(&path, text).unwrap();
    app(&mut opened.harness).rescan();
    settle(&mut opened.harness);
}

/// The item named `name` inside an inline conversation card or the legacy
/// Waiting for you list, once it shows.
fn item<'a>(harness: &'a mut Ui, name: &'a str) -> egui_kittest::Node<'a> {
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::List, "Waiting for you")
            .is_some_and(|list| list.query_by_role_and_label(Role::Group, name).is_some())
            || harness
                .query_by_role(Role::Log)
                .is_some_and(|log| log.query_by_role_and_label(Role::Group, name).is_some())
    });
    if let Some(list) = harness.query_by_role_and_label(Role::List, "Waiting for you")
        && list.query_by_role_and_label(Role::Group, name).is_some()
    {
        return harness
            .get_by_role_and_label(Role::List, "Waiting for you")
            .get_by_role_and_label(Role::Group, name);
    }
    harness
        .get_by_role(Role::Log)
        .get_by_role_and_label(Role::Group, name)
}

/// Open `orb` on the Orbs page and return its inline waiting card `name`.
fn open_orb_card<'a>(harness: &'a mut Ui, orb: &str, name: &'a str) -> egui_kittest::Node<'a> {
    open_page(harness, "Orbs");
    let option = harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .query_all(By::new().role(Role::ListBoxOption))
        .find_map(|row| {
            let label = row.accesskit_node().label()?;
            (label == orb || label.starts_with(&format!("{orb}, "))).then_some(label)
        })
        .unwrap_or_else(|| orb.to_owned());
    support::kit::open_orb(harness, &option);
    settle(harness);
    assert!(!lists(harness));
    item(harness, name)
}

fn buttons(node: &egui_kittest::Node<'_>) -> Vec<String> {
    node.query_all(By::new().role(Role::Button))
        .filter_map(|button| button.accesskit_node().label())
        .collect()
}

fn labels(node: &egui_kittest::Node<'_>) -> Vec<String> {
    node.query_all(By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .collect()
}

/// Wait, without drawing, until `done` says the app got there: a run's
/// steps come faster than the window draws.
fn wait_for(harness: &mut Ui, what: &str, done: impl Fn(&App) -> bool) {
    for _ in 0..6000 {
        let app = app(harness);
        app.poll();
        if done(app) {
            settle(harness);
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{what} never happened");
}

/// Research reads the note outside its reads until you deny it three
/// times in a row, which ends its run waiting for you.
pub(crate) fn deny_three_times(harness: &mut Ui) {
    let research = id(harness, "Research");
    app(harness)
        .send_to_orb(&research, "Keep reading.")
        .unwrap();
    for _ in 0..3 {
        wait_for(harness, "Research asks", |app| {
            app.ai_waiting_approvals()
                .iter()
                .any(|prompt| prompt.orb == "Research")
        });
        let prompt = app(harness)
            .ai_waiting_approvals()
            .into_iter()
            .find(|prompt| prompt.orb == "Research")
            .unwrap();
        app(harness).answer_ai_approval(&prompt, None).unwrap();
    }
    wait_for(harness, "the run waits for you", |app| {
        !app.ai_waiting_runs().is_empty()
    });
}

/// Meetings asks before it reads the note outside its reads.
fn ask(harness: &mut Ui) {
    let meetings = id(harness, "Meetings");
    app(harness).send_to_orb(&meetings, "Read it.").unwrap();
    wait_for(harness, "the call asks", |app| {
        app.ai_tool_prompt().is_some()
    });
}

#[test]
fn each_kind_draws_its_actions() {
    let Some(mut opened) = opened() else {
        return;
    };
    // A limit: you denied Research three times.
    deny_three_times(&mut opened.harness);
    // A review.
    widen_books(&mut opened);
    // A question.
    app(&mut opened.harness).add_ai_question(app_core::AiQuestion {
        run: "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b".to_owned(),
        chat: "chat_01jd8x3k9q2m7v4c6b1n0p5r8c".to_owned(),
        orb_id: "orb_00000000000000000000000000".to_owned(),
        orb: "Noura".to_owned(),
        run_title: "Trip".to_owned(),
        question: "Which month?".to_owned(),
        choices: vec!["May".to_owned(), "June".to_owned()],
        since: jiff::Timestamp::now(),
    });
    // An approval.
    let harness = &mut opened.harness;
    ask(harness);

    // Files home page never shows Waiting for you cards.
    assert!(!lists(harness));

    // Each kind renders inline inside its own Orb conversation with no
    // "Waiting for you" heading above it.
    let approval = open_orb_card(harness, "Meetings", "Read Notes/Secret.md, Meetings");
    assert_eq!(
        buttons(&approval),
        ["Allow", "Deny", "Always allow", "Details"]
    );
    assert!(
        !labels(&approval)
            .iter()
            .any(|label| label.starts_with("Meetings · Read it.")),
        "redundant metadata should be omitted inline: {:?}",
        labels(&approval)
    );
    let review = open_orb_card(harness, "Books", "Allow Books to run?, Books");
    assert_eq!(buttons(&review), ["Allow", "Don't allow"]);
    assert!(labels(&review).contains(&"Someone changed what it can do.".to_owned()));
    let limit = open_orb_card(harness, "Research", "Keep reading., Research");
    assert_eq!(buttons(&limit), ["Continue"]);
    assert!(labels(&limit).contains(
        &"Stopped after you said no 3 times in a row. Continue to let it try again.".to_owned()
    ));
    // An Orb's call waits here; no sheet opens by itself.
    assert!(harness.query_by_role(Role::AlertDialog).is_none());
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

/// Whether the page lists something that waits for you.
fn lists(harness: &Ui) -> bool {
    harness
        .query_by_role_and_label(Role::List, "Waiting for you")
        .is_some()
}

/// The names of `list`'s rows in the sidebar, each with how it stands.
fn sidebar(harness: &Ui, list: &str) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::ListBox, list)
        .query_all(By::new().role(Role::ListBoxOption))
        .filter_map(|row| {
            let node = row.accesskit_node();
            let stands = node.description().map(|how| format!(", {how}"));
            node.label()
                .map(|name| format!("{name}{}", stands.unwrap_or_default()))
        })
        .collect()
}

/// The count on the page `title` in the rail.
fn count(harness: &Ui, title: &str) -> Option<String> {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, title)
        .accesskit_node()
        .description()
        .filter(|said| said.parse::<u32>().is_ok())
}

/// What an Orb waits for shows in that Orb. Elsewhere its row in the
/// sidebar and the count on its page's icon say so.
#[test]
fn what_waits_shows_only_where_it_waits() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    deny_three_times(harness);

    support::kit::open_orb(harness, "Meetings");
    assert!(!lists(harness));
    let rows = sidebar(harness, "Orbs");
    assert!(
        rows.contains(&"Research, Waiting for you".to_owned()),
        "{rows:?}"
    );
    assert!(rows.contains(&"Meetings".to_owned()), "{rows:?}");
    assert_eq!(count(harness, "Orbs").as_deref(), Some("1"));
    assert_eq!(count(harness, "Chat"), None);

    open_page(harness, "Chat");
    assert!(!lists(harness), "a new chat has nothing that waits");

    support::kit::open_orb(harness, "Research, Waiting for you");
    item(harness, "Keep reading., Research");
}

/// How often the page shows `text`.
fn times(harness: &Ui, text: &str) -> usize {
    harness
        .query_all(By::new().role(Role::Label))
        .filter(|node| {
            let node = node.accesskit_node();
            node.value().or_else(|| node.label()).as_deref() == Some(text)
        })
        .count()
}

/// Write `text` to the Orb or the chat whose box is `name`, and wait for
/// the question it asks back. Meanwhile, Waiting for you never shows it.
fn ask_back(harness: &mut Ui, name: &str, text: &str, question: &str) {
    support::orbs::write(harness, name, text);
    press(harness, Key::Enter);
    for _ in 0..6000 {
        harness.step();
        assert!(!lists(harness), "the question shows twice");
        let waits = |app: &App| !app.ai_waiting_questions().is_empty();
        if waits(app(harness)) && times(harness, question) == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    settle(harness);
    assert!(!lists(harness));
    shows_in_view(harness, question);
}

/// The conversation shows `question` once, where you see it.
fn shows_in_view(harness: &Ui, question: &str) {
    assert_eq!(times(harness, question), 1);
    let talk = harness.get_by_role(Role::Log);
    let asked = talk.get_by(|node| {
        node.role() == Role::Label && node.value().or(node.label()).as_deref() == Some(question)
    });
    let (seen, asked) = (talk.rect(), asked.rect());
    assert!(
        seen.contains(asked.center_top()) && seen.contains(asked.center_bottom()),
        "{asked:?} in {seen:?}"
    );
}

/// The titles and texts of the notifications Noura sends now.
fn notices(harness: &mut Ui, focused: bool) -> Vec<(String, String)> {
    app(harness)
        .send_orb_notices(focused)
        .into_iter()
        .map(|notice| (notice.title, notice.body))
        .collect()
}

/// A question renders inside its conversation with the unified inline card
/// (no duplicate markdown line, no "Waiting for you" heading, no redundant
/// Reply button). The sidebar and rail still show the orange badge, your
/// own words answer it, and a notification comes unless seen.
#[test]
fn a_question_shows_only_in_its_conversation() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let asks = |name: &str, question: &str| (name.to_owned(), question.to_owned());
    notices(harness, true);
    support::kit::open_orb(harness, "Meetings");
    ask_back(harness, "Message Meetings", "Plan it.", BEANS);
    for choice in ["Beans", "Peas"] {
        let buttons = By::new().role(Role::Button).label(choice);
        assert_eq!(harness.query_all(buttons).count(), 1, "{choice}");
    }
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Reply")
            .is_none()
    );
    assert!(sidebar(harness, "Orbs").contains(&"Meetings, Waiting for you".to_owned()));
    assert_eq!(count(harness, "Orbs").as_deref(), Some("1"));
    assert_eq!(notices(harness, true), []);

    // It's in view each time you open the Orb.
    support::kit::open_orb(harness, "Research");
    support::kit::open_orb(harness, "Meetings, Waiting for you");
    shows_in_view(harness, BEANS);

    // Words of your own answer it, in the same run.
    let orb = id(harness, "Meetings");
    support::orbs::write(harness, "Message Meetings", "Both, please.");
    press(harness, Key::Enter);
    wait_until(harness, |harness| times(harness, "Done.") == 1);
    assert!(app(harness).ai_waiting_questions().is_empty());
    assert_eq!(app(harness).orb_runs(&orb, 9).unwrap().len(), 1);
    notices(harness, true);

    // One without choices, while Noura is in the background.
    ask_back(harness, "Message Meetings", "Name it.", WHICH);
    assert_eq!(notices(harness, false), [asks("Meetings", WHICH)]);

    // One while another page shows; Files shows no waiting cards.
    open_page(harness, "Chat");
    let research = id(harness, "Research");
    app(harness).send_to_orb(&research, "Plan it.").unwrap();
    wait_for(harness, "the question", |app| {
        app.ai_waiting_questions().len() == 2
    });
    assert!(!lists(harness));
    assert_eq!(notices(harness, true), [asks("Research", BEANS)]);
    open_page(harness, "Files");
    assert!(!lists(harness));
    assert!(harness.query_by_label(BEANS).is_none());
    // Opening Research shows its question inline with clean choices and no Reply.
    let asked = open_orb_card(harness, "Research", "Beans or peas?, Research");
    assert_eq!(buttons(&asked), ["Beans", "Peas"]);

    // Chat's own page does the same.
    open_page(harness, "Chat");
    ask_back(harness, support::orbs::CHAT_BOX, "Plan it.", BEANS);
}

/// An Orb that asks something and also needs your approval shows both as
/// inline cards inside its conversation, with no "Waiting for you" heading
/// above them.
#[test]
fn an_approval_shows_above_the_question_in_the_conversation() {
    let Some(mut opened) = opened() else {
        return;
    };
    support::kit::open_orb(&mut opened.harness, "Books");
    ask_back(&mut opened.harness, "Message Books", "Plan it.", BEANS);
    widen_books(&mut opened);
    let harness = &mut opened.harness;
    settle(harness);
    assert!(!lists(harness));
    let review = item(harness, "Allow Books to run?, Books");
    assert_eq!(buttons(&review), ["Allow", "Don't allow"]);
    let asked = item(harness, "Beans or peas?, Books");
    assert_eq!(buttons(&asked), ["Beans", "Peas"]);
    shows_in_view(harness, BEANS);
}

/// An Orb whose model isn't running says so, and answers your next message
/// once it runs.
#[test]
fn an_orb_answers_once_its_model_runs() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let model = Arc::new(crate::ai::Stopped::default());
    app(harness).set_ai_client(model.clone());
    support::kit::open_orb(harness, "Books");
    let books = id(harness, "Books");
    let ask = |harness: &mut Ui, message| app(harness).send_to_orb(&books, message).unwrap();
    ask(harness, "What did I finish?");
    wait_until(harness, |harness| {
        harness
            .query_by_label_contains("Ollama isn't running on this computer")
            .is_some()
    });
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Try again")
            .is_none()
    );

    model.run();
    ask(harness, "And now?");
    wait_until(harness, |harness| {
        harness.query_by_label("In April.").is_some()
    });
}

/// Give Books a checklist and a schedule whose time has come, open it and
/// let its run finish.
pub(crate) fn run_books_on_schedule(harness: &mut Ui, root: &std::path::Path) {
    let checklist = root.join("Orbs/Books/Heartbeat.md");
    std::fs::write(checklist, "- List the books you finished.\n").unwrap();
    let books = app(harness)
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.title == "Books")
        .unwrap();
    app(harness)
        .update_orb(
            &books.id,
            app_core::AiOrbChanges {
                title: None,
                instructions: None,
                avatar: None,
                color: None,
                provider: None,
                model: None,
                effort: None,
                tools: None,
                triggers: Some(vec!["schedule 0 * * * *".to_owned()]),
            },
            &books.revision,
        )
        .unwrap();
    // You set it a while ago, so its last time has come.
    let path = root.join("Orbs/Books/Books.md");
    let text: String = std::fs::read_to_string(&path)
        .unwrap()
        .lines()
        .map(|line| match line.starts_with("updated:") {
            true => "updated: 2026-01-01T00:00:00Z\n".to_owned(),
            false => format!("{line}\n"),
        })
        .collect();
    std::fs::write(&path, text).unwrap();
    app(harness).rescan();
    settle(harness);
    support::kit::open_orb(harness, "Books");
    app(harness).check_orbs();
    wait_for(harness, "Books ran", |app| {
        let books = app
            .orbs()
            .unwrap()
            .into_iter()
            .find(|orb| orb.title == "Books");
        books.is_some_and(|orb| orb.thread.is_some() && orb.state == AiOrbState::Idle)
    });
    settle(harness);
}

/// A run a schedule started shows its answer alone: nothing says when it
/// started, and nothing reads as if you wrote it.
#[test]
fn a_scheduled_run_shows_its_answer_and_not_what_started_it() {
    let Some(mut opened) = opened() else {
        return;
    };
    run_books_on_schedule(&mut opened.harness, &opened.root);
    let harness = &mut opened.harness;
    let shown = |harness: &Ui| crate::support::orbs::texts(harness);
    wait_until(harness, |harness| {
        shown(harness).contains(&"Done.".to_owned())
    });
    let talk = harness.get_by_role_and_label(Role::Log, "Books");
    let shown: Vec<String> = talk
        .query_all(By::new())
        .filter_map(|node| {
            let node = node.accesskit_node();
            node.label().or_else(|| node.value())
        })
        .collect();
    assert!(
        !shown.iter().any(|text| text.contains("Every hour")),
        "{shown:?}"
    );
    assert!(talk.query_by_label("You").is_none());
}

/// The file of a run opens on the run's page, and as a note once the Orbs
/// plugin is off.
#[test]
fn a_run_s_file_opens_on_the_run_s_page() {
    let Some(mut opened) = opened() else {
        return;
    };
    run_books_on_schedule(&mut opened.harness, &opened.root);
    let harness = &mut opened.harness;
    let engine = app(harness).workspace_engine().unwrap();
    let runs = engine.list_objects("orb-run").unwrap();
    let [run] = runs.as_slice() else {
        panic!("{runs:?}");
    };
    open_page(harness, "Files");

    app(harness).open_file(&run.relative_path, app_core::OpenAs::Kept);
    settle(harness);
    // The page says what started the run.
    wait_until(harness, |harness| {
        harness
            .query_all(By::new().role(Role::Label))
            .filter_map(|label| label.accesskit_node().value())
            .any(|line| line.starts_with("Every hour \u{b7} Today at "))
    });
    // The run changed no file and has no plan, so nothing sits beside it.
    assert!(harness.query_by_role(Role::Complementary).is_none());
    let shows_file = |harness: &Ui| {
        let tab = harness
            .state()
            .app()
            .active_tab()
            .and_then(|tab| tab.file());
        tab.is_some_and(|file| file.relative_path == run.relative_path)
    };
    assert!(!shows_file(harness));

    app(harness).act_on_plugin("orbs", app_core::PluginAction::SetEnabled(false));
    settle(harness);
    app(harness).open_file(&run.relative_path, app_core::OpenAs::Kept);
    settle(harness);
    assert!(shows_file(harness));
}

/// Without a provider, a run that stopped at a limit can't go on: its card
/// says what's missing and offers to connect one.
#[test]
fn without_a_provider_a_stopped_run_offers_to_connect_one() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    deny_three_times(harness);
    for provider in app(harness).ai_providers() {
        app(harness).remove_ai_provider(&provider.id).unwrap();
    }
    settle(harness);
    let limit = open_orb_card(harness, "Research", "Keep reading., Research");
    assert_eq!(buttons(&limit), ["Connect a provider"]);
    assert!(
        labels(&limit).contains(&"No provider connected".to_owned()),
        "{:?}",
        labels(&limit)
    );
    app(harness).set_language(app_core::LanguageChoice::Fr);
    settle(harness);
    item(harness, "Keep reading., Research").get_by_label("Aucun fournisseur connecté");
    app(harness).set_language(app_core::LanguageChoice::En);
    settle(harness);
    item(harness, "Keep reading., Research")
        .get_by_role_and_label(Role::Button, "Connect a provider")
        .click();
    settle(harness);
    let settings = app(harness).settings().unwrap();
    assert_eq!(settings.plugin_details.as_deref(), Some("orbs"));
}

#[test]
fn details_opens_the_approval_sheet_and_allow_answers_from_the_card() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    ask(harness);
    open_orb_card(harness, "Meetings", "Read Notes/Secret.md, Meetings")
        .get_by_role_and_label(Role::Button, "Details")
        .click();
    settle(harness);
    let sheet = harness.get_by_role_and_label(Role::AlertDialog, "Read Notes/Secret.md");
    assert!(
        sheet
            .query_by_role_and_label(Role::Button, "Deny")
            .is_some()
    );
    // Escape denies, as on the sheet; the run then ends.
    press(harness, Key::Escape);
    wait_for(harness, "the denied run ends", |app| {
        app.waiting().is_empty()
    });

    // The card's Allow runs the call once.
    ask(harness);
    item(harness, "Read Notes/Secret.md, Meetings")
        .get_by_role_and_label(Role::Button, "Allow")
        .click();
    settle(harness);
    wait_for(harness, "the allowed run ends", |app| {
        app.waiting().is_empty() && app.ai_tool_prompt().is_none()
    });
}

#[test]
fn review_opens_the_review_sheet() {
    let Some(mut opened) = opened() else {
        return;
    };
    widen_books(&mut opened);
    let harness = &mut opened.harness;
    let card = open_orb_card(harness, "Books", "Allow Books to run?, Books");
    assert!(
        card.query_by_label("Someone changed what it can do.")
            .is_some()
    );
    let changes: Vec<String> = card
        .get_by_role_and_label(Role::List, "Changes")
        .query_all(By::new().role(Role::ListItem))
        .filter_map(|change| change.accesskit_node().label())
        .collect();
    assert_eq!(changes, ["Reach api.stripe.com", "Full access"]);
    assert_eq!(buttons(&card), ["Allow", "Don't allow"]);
    assert!(harness.query_by_role(Role::Dialog).is_none());
}

#[test]
fn continue_grants_another_budget() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    deny_three_times(harness);
    let run = harness.state().app().ai_waiting_runs()[0].run.clone();
    open_orb_card(harness, "Research", "Keep reading., Research")
        .get_by_role_and_label(Role::Button, "Continue")
        .click();
    settle(harness);
    // The same run goes on with a new budget, and asks again.
    wait_for(harness, "the run asks again", |app| {
        app.ai_waiting_runs().is_empty()
            && app
                .ai_waiting_approvals()
                .iter()
                .any(|prompt| prompt.run == run)
    });
}

/// Direct inline permission card: shows the reason and each capability change,
/// `Don't allow` keeps the Orb paused without signing and dismisses the card
/// for this session (returning when you message it or its file changes), and
/// `Allow` signs the grant directly with no modal.
#[test]
fn approve_and_keep_paused() {
    let Some(mut opened) = opened() else {
        return;
    };
    widen_books(&mut opened);
    let harness = &mut opened.harness;
    let card = open_orb_card(harness, "Books", "Allow Books to run?, Books");
    assert!(
        card.query_by_label("Someone changed what it can do.")
            .is_some()
    );
    let changes: Vec<String> = card
        .get_by_role_and_label(Role::List, "Changes")
        .query_all(By::new().role(Role::ListItem))
        .filter_map(|change| change.accesskit_node().label())
        .collect();
    assert_eq!(changes, ["Reach api.stripe.com", "Full access"]);

    // Don't allow keeps the Orb paused (no grant signed) and dismisses the card.
    card.get_by_role_and_label(Role::Button, "Don't allow")
        .click();
    settle(harness);
    assert!(harness.query_by_role(Role::Dialog).is_none());
    assert_eq!(state(harness, "Books"), AiOrbState::Review);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Allow Books to run?, Books")
            .is_none()
    );

    // Trying to message the paused Orb brings the inline permission card back.
    let books = id(harness, "Books");
    assert!(app(harness).send_to_orb(&books, "Run now").is_err());
    settle(harness);
    let card = item(harness, "Allow Books to run?, Books");
    card.get_by_role_and_label(Role::Button, "Allow").click();
    settle(harness);
    assert!(harness.query_by_role(Role::Dialog).is_none());
    assert_eq!(state(harness, "Books"), AiOrbState::Idle);
    assert!(harness.state().app().waiting().is_empty());
}

/// Open the Orb `orb`'s thread and its panel.
pub(crate) fn open_panel(harness: &mut Ui, orb: &str) {
    support::kit::open_orb(harness, orb);
    // An Orb with nothing to do opens with its panel.
    if harness
        .query_by_role_and_label(Role::Complementary, orb)
        .is_none()
    {
        harness.get_by_role_and_label(Role::Button, orb).click();
        settle(harness);
    }
}

#[test]
fn runs_on_writes_executors() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    open_panel(harness, "Meetings");
    let runs_on = harness.get_by_role_and_label(Role::ComboBox, "Runs on");
    assert_eq!(
        runs_on.accesskit_node().value().as_deref(),
        Some("Anywhere")
    );
    runs_on.click();
    settle(harness);
    let here = match Platform::current() {
        Platform::MacOs => "This Mac",
        Platform::Windows => "This PC",
        Platform::Linux => "This computer",
        Platform::Ios | Platform::Android => "This device",
    };
    harness.get_by_label(here).click();
    settle(harness);
    let places = capabilities(harness).runs_on;
    assert!(places[1].current, "{places:?}");
    assert_eq!(state(harness, "Meetings"), AiOrbState::Idle);
    assert_eq!(
        harness
            .get_by_role_and_label(Role::ComboBox, "Runs on")
            .accesskit_node()
            .value()
            .as_deref(),
        Some(here)
    );
}

#[test]
fn the_panels_access_menu_sets_one_level_and_says_what_each_asks() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    open_panel(harness, "Meetings");
    for (level, line, access) in [
        (
            "Full access",
            "Acts without asking, outside the workspace too.",
            AccessLevel::Full,
        ),
        (
            "Ask first",
            "Asks before changes and risky steps",
            AccessLevel::Ask,
        ),
        ("Auto", "Asks only before risky steps", AccessLevel::Auto),
    ] {
        harness
            .get_by_role_and_label(Role::ComboBox, "Access")
            .click();
        settle(harness);
        let row = harness.get_by_role_and_label(Role::MenuItemRadio, level);
        assert_eq!(row.accesskit_node().description().as_deref(), Some(line));
        row.click();
        settle(harness);
        assert_eq!(capabilities(harness).access(), access);
        let menu = harness.get_by_role_and_label(Role::ComboBox, "Access");
        assert_eq!(menu.value().as_deref(), Some(level));
        assert!(
            harness
                .query_by_role_and_label(Role::MenuItemRadio, level)
                .is_none(),
            "a pick closes the menu"
        );
        // You chose it here, so the Orb keeps running.
        assert_eq!(state(harness, "Meetings"), AiOrbState::Idle);
    }
}

#[test]
fn chats_message_box_sets_what_the_default_orb_may_do() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    open_page(harness, "Chat");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::ComboBox, "Access")
            .is_some()
    });
    let default = "orb_00000000000000000000000000";
    for (level, expected) in [
        ("Ask first", (true, false)),
        ("Full access", (true, true)),
        ("Auto", (false, false)),
    ] {
        harness
            .get_by_role_and_label(Role::ComboBox, "Access")
            .click();
        settle(harness);
        assert!(
            harness
                .query_by_role_and_label(Role::ComboBox, "Runs on")
                .is_none()
        );
        harness
            .get_by_role_and_label(Role::MenuItemRadio, level)
            .click();
        settle(harness);
        let now = harness.state().app().orb_capabilities(default).unwrap();
        assert_eq!((now.ask_before_changes, now.full_access), expected);
        assert_eq!(
            harness
                .get_by_role_and_label(Role::ComboBox, "Access")
                .value()
                .as_deref(),
            Some(level)
        );
    }
}

/// A plugin that places Waiting for you and the Orb's settings hears
/// nothing of what you do in them; its own button still reaches it.
#[test]
fn host_nodes_keep_their_events() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = kit_opened(&kit);
    let harness = &mut opened.harness;
    app(harness).add_ai_question(app_core::AiQuestion {
        run: "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b".to_owned(),
        chat: "chat_01jd8x3k9q2m7v4c6b1n0p5r8c".to_owned(),
        orb_id: "orb_00000000000000000000000000".to_owned(),
        orb: "Noura".to_owned(),
        run_title: "Trip".to_owned(),
        question: "Which month?".to_owned(),
        choices: vec!["May".to_owned(), "June".to_owned()],
        since: jiff::Timestamp::now(),
    });
    open_page(harness, "Host");
    assert_eq!(last_event(harness), "none");
    item(harness, "Which month?, Noura")
        .get_by_role_and_label(Role::Button, "June")
        .click();
    settle(harness);
    // Take over and the page belong to Noura too: the plugin gets nothing
    // of what you do in the browser pane.
    let fake_pane = support::pane::FakePane::for_run();
    fake_pane.send_frame("https://shop.example/", [255, 0, 0]);
    harness
        .state_mut()
        .app_mut()
        .set_browser_pane_controller(Arc::new(fake_pane.clone()));
    settle(harness);
    harness
        .get_by_role_and_label(Role::Button, "Take over")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Image, "Noura's browser, https://shop.example/")
        .click();
    settle(harness);
    assert_eq!(last_event(harness), "none");
    assert_eq!(fake_pane.take_overs(), 1);
    assert!(!fake_pane.inputs().is_empty());
    // Its Access menu, on a line of its own and in a message box.
    let menus = |harness: &Ui| {
        harness
            .get_all_by_role_and_label(Role::ComboBox, "Access")
            .map(|menu| menu.value().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    for (place, level) in [(0, "Ask first"), (1, "Full access")] {
        let menu = |harness: &Ui, act: fn(&egui_kittest::Node<'_>)| {
            let menu = harness
                .get_all_by_role_and_label(Role::ComboBox, "Access")
                .nth(place)
                .expect("the menu's button");
            act(&menu);
        };
        menu(harness, |menu| menu.scroll_to_me());
        settle(harness);
        menu(harness, |menu| menu.click());
        settle(harness);
        harness
            .get_by_role_and_label(Role::MenuItemRadio, level)
            .click();
        settle(harness);
        assert_eq!(menus(harness), [level, level]);
        assert_eq!(last_event(harness), "none");
    }
    assert!(harness.state().app().ai_asks_before_changes());
    harness
        .get_by_role_and_label(Role::Button, "Mine")
        .scroll_to_me();
    settle(harness);
    harness.get_by_role_and_label(Role::Button, "Mine").click();
    settle(harness);
    assert_eq!(last_event(harness), "pressed mine");
}

/// A press or a release of the mouse button at `at`.
fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Meetings and Research both ask before they read the note.
fn ask_twice(harness: &mut Ui) {
    ask(harness);
    let research = id(harness, "Research");
    app(harness).send_to_orb(&research, "Read it.").unwrap();
    wait_for(harness, "both ask", |app| app.waiting().len() == 2);
}

/// The Orbs that wait for you, as the cards list them.
fn orbs(harness: &mut Ui) -> Vec<String> {
    let waiting = app(harness).waiting();
    waiting.into_iter().map(|item| item.orb.name).collect()
}

/// Where Allow is on the card of `orb`. Draws nothing, as time passes with
/// each frame.
fn allow(harness: &Ui, orb: &str) -> egui::Pos2 {
    harness
        .get_by_role_and_label(Role::List, "Waiting for you")
        .get_by_role_and_label(Role::Group, &format!("Read {SECRET}, {orb}"))
        .get_by_role_and_label(Role::Button, "Allow")
        .rect()
        .center()
}

/// Wait, without drawing, until only one Orb asks.
fn wait_for_one(harness: &mut Ui) {
    let deadline = std::time::Instant::now() + app_core::patience(Duration::from_secs(60));
    while orbs(harness).len() > 1 {
        assert!(std::time::Instant::now() < deadline, "both still ask");
        std::thread::sleep(Duration::from_millis(5));
        app(harness).poll();
    }
}

/// Turn the mouse wheel over `at`, by `delta` points, and draw the frame
/// that shows the page there.
fn scroll(harness: &mut Ui, at: egui::Pos2, delta: f32) {
    harness.event(egui::Event::PointerMoved(at));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, delta),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
    harness.step();
}

/// Workspace with Chat, Orbs, and `kit_plugin` so the legacy `Host` page
/// (which still renders `view.waiting`) can exercise multi-card scrolling
/// and double-click protection.
fn opened_host() -> Option<Opened> {
    let kit = plugins::built("kit_plugin")?;
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    create_workspace(app_data.path(), &root);
    for (path, text) in [
        (
            "Projects/Plants/Plants.md",
            "---\nid: project_01jd8x3k9q2m7v4c6b1n0p5r8g\ntype: project\nstatus: active\n---\nGrow.\n",
        ),
        (
            SECRET,
            "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nThe safe's code.\n",
        ),
    ] {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    plugins::install_shipped(app_data.path(), parent.path(), &[CHAT, ORBS], true)?;
    let kit_dir = plugins::folder(parent.path(), &plugins::kit_manifest(), "plugin.wasm", &kit);
    plugins::install_and_enable(app_data.path(), &kit_dir, "kit");
    support::set_up_provider(app_data.path());
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |app| {
        app.set_ai_client(Arc::new(Script));
    });
    settle(&mut harness);
    for title in ["Meetings", "Research", "Books"] {
        app(&mut harness).create_orb(title).unwrap();
    }
    for name in ["Meetings", "Research"] {
        let path = root.join(format!("Orbs/{name}/{name}.md"));
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("reads: []", "reads:\n- '[[Plants]]'");
        std::fs::write(&path, text).unwrap();
    }
    app(&mut harness).rescan();
    settle(&mut harness);
    open_page(&mut harness, "Host");
    Some(Opened {
        harness,
        root,
        _folders: (app_data, parent),
    })
}

/// A click right after you scrolled counts, as you moved the cards
/// yourself.
#[test]
fn a_click_right_after_scrolling_counts() {
    let Some(mut opened) = opened_host() else {
        return;
    };
    let harness = &mut opened.harness;
    ask_twice(harness);
    harness.set_size(egui::vec2(1000.0, 360.0));
    settle(harness);
    harness.run_steps(4);
    let before = orbs(harness);
    let was = allow(harness, &before[0]);
    scroll(harness, was, -30.0);
    let at = allow(harness, &before[0]);
    assert!(was.y - at.y > 20.0, "the page scrolls: {was} {at}");
    harness.event(button(at, true));
    harness.event(button(at, false));
    harness.step();
    wait_for_one(harness);
    assert_eq!(orbs(harness), before[1..]);
}

/// At the page's end, the page gets shorter as the last card goes, which
/// pulls the card above it under the pointer. A double-click doesn't
/// answer that one.
#[test]
fn a_double_click_at_the_page_s_end_answers_one_question() {
    let Some(mut opened) = opened_host() else {
        return;
    };
    let harness = &mut opened.harness;
    ask_twice(harness);
    // Both cards still show at the page's end.
    harness.set_size(egui::vec2(1000.0, 510.0));
    settle(harness);
    let before = orbs(harness);
    let over = allow(harness, &before[0]);
    scroll(harness, over, -5000.0);
    harness.run_steps(4);
    let at = allow(harness, &before[1]);
    harness.event(egui::Event::PointerMoved(at));
    harness.event(button(at, true));
    harness.event(button(at, false));
    harness.step();
    wait_for_one(harness);
    // The page takes its new end in the second frame.
    harness.run_steps(2);
    let now = allow(harness, &before[0]);
    assert!(
        now.distance(at) < 4.0,
        "it moved under the pointer: {at} {now}"
    );
    harness.event(button(at, true));
    harness.event(button(at, false));
    harness.step();
    settle(harness);
    assert_eq!(orbs(harness), before[..1]);
}

/// The second click of a double-click on Allow lands on the next card,
/// which moved under the pointer, and answers nothing. A click on that card
/// once you could read it does.
#[test]
fn a_double_click_answers_one_question() {
    let Some(mut opened) = opened_host() else {
        return;
    };
    let harness = &mut opened.harness;
    ask_twice(harness);
    let before = orbs(harness);
    let at = allow(harness, &before[0]);
    harness.event(egui::Event::PointerMoved(at));
    harness.event(button(at, true));
    harness.event(button(at, false));
    harness.step();
    wait_for_one(harness);
    // The next card moves to where the first one was, a frame before the
    // second click.
    harness.step();
    assert!(allow(harness, &before[1]).distance(at) < 4.0);
    harness.event(button(at, true));
    harness.event(button(at, false));
    harness.step();
    settle(harness);
    assert_eq!(orbs(harness), before[1..]);

    harness.run_steps(3);
    harness.event(button(at, true));
    harness.event(button(at, false));
    harness.step();
    wait_for(harness, "nothing waits", |app| app.waiting().is_empty());
}

/// Rail description helper for badge checks.
fn rail_description(harness: &Ui, title: &str) -> Option<String> {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, title)
        .accesskit_node()
        .description()
}

/// Orange (action required) always beats blue (finished unread), blue shows
/// on both Chat and Orbs rail + sidebar when a run finishes out of view,
/// opening clears it, and finishing while viewing does not set it.
#[test]
fn blue_and_orange_badges_for_orbs_and_chat() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let meetings = id(harness, "Meetings");
    let research = id(harness, "Research");

    // Start on Chat with a plain chat created and finished while on Files.
    open_page(harness, "Chat");
    support::orbs::write(harness, support::orbs::CHAT_BOX, "Hello there.");
    press(harness, Key::Enter);
    wait_until(harness, |harness| times(harness, "Done.") == 1);
    // Finished while viewing Chat: no blue badge.
    assert_eq!(
        app(harness).rail_badge(app_core::CHAT_PAGE),
        None,
        "finishing while viewing Chat must not mark it unread"
    );

    // Grab the plain chat's ID, switch to Files, and simulate a background finish.
    let chat_id = app(harness)
        .workspace_engine()
        .unwrap()
        .list_chats()
        .unwrap()
        .into_iter()
        .find(|chat| chat.orb_id.is_none())
        .unwrap()
        .id;
    open_page(harness, "Files");
    app(harness).mark_finished_unread(app_core::CHAT_PAGE, &chat_id);
    app(harness).mark_finished_unread(app_core::ORBS_PAGE, &meetings);
    settle(harness);

    assert_eq!(
        app(harness).rail_badge(app_core::CHAT_PAGE),
        Some(app_core::RailBadge::Finished)
    );
    assert_eq!(
        app(harness).rail_badge(app_core::ORBS_PAGE),
        Some(app_core::RailBadge::Finished)
    );
    assert_eq!(rail_description(harness, "Chat").as_deref(), Some("Unread"));
    assert_eq!(rail_description(harness, "Orbs").as_deref(), Some("Unread"));

    // Orbs sidebar shows the blue Unread dot on Meetings.
    open_page(harness, "Orbs");
    // Open Research first so Meetings stays unread.
    support::kit::open_orb(harness, "Research");
    settle(harness);
    assert!(
        sidebar(harness, "Orbs").contains(&"Meetings, Unread".to_owned()),
        "{:?}",
        sidebar(harness, "Orbs")
    );

    // Orange action-required overrides blue on both sidebar and rail.
    app(harness).send_to_orb(&meetings, "Read it.").unwrap();
    wait_for(harness, "Meetings asks", |app| {
        !app.ai_waiting_approvals().is_empty()
    });
    assert_eq!(
        app(harness).rail_badge(app_core::ORBS_PAGE),
        Some(app_core::RailBadge::Waiting(1))
    );
    assert_eq!(rail_description(harness, "Orbs").as_deref(), Some("1"));
    assert!(
        sidebar(harness, "Orbs").contains(&"Meetings, Waiting for you".to_owned()),
        "{:?}",
        sidebar(harness, "Orbs")
    );

    // Viewing Meetings clears its unread blue mark immediately (orange stays until answered).
    support::kit::open_orb(harness, "Meetings, Waiting for you");
    settle(harness);
    assert!(!app(harness).is_unread_finished(app_core::ORBS_PAGE, &meetings));

    // Finishing Research while viewing Meetings marks Research blue.
    app(harness).send_to_orb(&research, "Hi.").unwrap();
    wait_for(harness, "Research finishes", |app| {
        app.is_unread_finished(app_core::ORBS_PAGE, &research)
    });
    // Viewing Chat clears Chat's blue dot and rail badge immediately.
    open_page(harness, "Chat");
    settle(harness);
    assert_eq!(app(harness).rail_badge(app_core::CHAT_PAGE), None);
    assert_ne!(rail_description(harness, "Chat").as_deref(), Some("Unread"));
    assert!(!app(harness).is_unread_finished(app_core::CHAT_PAGE, &chat_id));
}

/// Picking a preset choice on an inline question card settles it into a
/// single non-interactive answered card and hides the redundant user bubble.
#[test]
fn answered_choice_question_renders_as_settled_card_without_user_bubble() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    open_page(harness, "Orbs");
    support::kit::open_orb(harness, "Meetings");
    ask_back(harness, "Message Meetings", "Plan it.", BEANS);
    // Click the "Peas" choice row (option B).
    item(harness, "Beans or peas?, Meetings")
        .get_by_role_and_label(Role::Button, "Peas")
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Group, "Beans or peas?: Peas")
            .is_some()
    });
    assert!(app(harness).ai_waiting_questions().is_empty());
    // No active choice button remains.
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Beans")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Peas")
            .is_none()
    );
    // No redundant standalone user bubble for "Peas".
    assert!(harness.query_by_role(Role::Log).is_some_and(|log| {
        log.query_all(By::new().role(Role::Article).label("You"))
            .all(|article| article.query_by_label("Peas").is_none())
    }));
    // The same works in plain Chat.
    open_page(harness, "Chat");
    ask_back(harness, support::orbs::CHAT_BOX, "Plan it.", BEANS);
    item(harness, "Beans or peas?, Noura")
        .get_by_role_and_label(Role::Button, "Beans")
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Group, "Beans or peas?: Beans")
            .is_some()
    });
    assert!(harness.query_by_role(Role::Log).is_some_and(|log| {
        log.query_all(By::new().role(Role::Article).label("You"))
            .all(|article| article.query_by_label("Beans").is_none())
    }));
}

/// A brand-new paused Orb with zero messages still renders the direct inline
/// permission card above the composer with no "Waiting for you" heading.
#[test]
fn empty_paused_orb_shows_inline_review_card() {
    let Some(mut opened) = opened() else {
        return;
    };
    widen_books(&mut opened);
    let harness = &mut opened.harness;
    let card = open_orb_card(harness, "Books", "Allow Books to run?, Books");
    assert_eq!(buttons(&card), ["Allow", "Don't allow"]);
    assert!(labels(&card).contains(&"Someone changed what it can do.".to_owned()));
    assert!(!lists(harness));
}

/// Hovering the Orb name pill smoothly expands it to show a chevron,
/// respects reduced motion, and keeps the accessible name unchanged.
#[test]
fn orb_pill_hover_reveals_chevron_and_respects_reduced_motion() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .ctx
        .all_styles_mut(|style| style.animation_time = 0.0);
    open_page(harness, "Orbs");
    support::kit::open_orb(harness, "Meetings");
    settle(harness);

    let pill = harness.get_by_role_and_label(Role::Button, "Meetings");
    let rest_rect = pill.rect();
    harness.event(egui::Event::PointerMoved(rest_rect.center()));
    harness.run_steps(3);
    let hovered_rect = harness
        .get_by_role_and_label(Role::Button, "Meetings")
        .rect();
    assert!(
        hovered_rect.width() > rest_rect.width() + 4.0,
        "hovered pill should widen for chevron: rest={rest_rect:?}, hovered={hovered_rect:?}"
    );

    harness.event(egui::Event::PointerMoved(egui::pos2(0.0, 0.0)));
    harness.run_steps(3);
    let left_rect = harness
        .get_by_role_and_label(Role::Button, "Meetings")
        .rect();
    assert!(
        (left_rect.width() - rest_rect.width()).abs() < 1.0,
        "unhovered pill should shrink back: rest={rest_rect:?}, left={left_rect:?}"
    );
}
