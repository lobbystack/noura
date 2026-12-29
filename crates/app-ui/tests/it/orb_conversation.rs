//! An Orb's conversation: what you and the Orb said, with one line where a
//! run ended without an answer, and nothing about the runs themselves,
//! which its Activity lists.

use std::{
    future::Future,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use app_core::ai_client::{
    AiProviderEventStream, AiProviderStreamEvent, AiStreamer, ResolvedAiStreamRequest, Result,
};
use egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};

use crate::support::{
    kit::{Ui, open_orb},
    orbs::{Opened, Setup, app, opened, texts, write},
    press, settle, wait_until,
};

const ORB: &str = "orb_01jd8x3k9q2m7v4c6b1n0p5r8d";
const CHAT: &str = "chat_01jd8x3k9q2m7v4c6b1n0p5r8c";

/// `minutes` before now, in RFC 3339.
fn ago(minutes: u32) -> String {
    let then = jiff::Timestamp::now() - jiff::SignedDuration::from_mins(i64::from(minutes));
    then.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// The files of the Orb Gardener, which reaches `network`, and its chat.
fn gardener(network: &str) -> Vec<(String, String)> {
    let at = ago(0);
    vec![
        (
            "Orbs/Gardener/Gardener.md".to_owned(),
            format!(
                "---\nid: {ORB}\ntype: orb\ntitle: Gardener\nnetwork: {network}\n\
                 updated: {at}\n---\nLook after the garden.\n"
            ),
        ),
        (
            "Chats/garden--5r8c0c/chat.md".to_owned(),
            format!(
                "---\nid: {CHAT}\ntype: chat\ntitle: Gardener\norb_id: {ORB}\n\
                 retention: permanent\nretention_days: null\ncreated: {at}\nupdated: {at}\n---\n"
            ),
        ),
    ]
}

/// The Orb's run `number`, which started `minutes` ago, and its messages.
/// Without `typed`, a schedule started it.
struct Run {
    number: u32,
    minutes: u32,
    typed: Option<&'static str>,
    ended: &'static str,
    /// Each message after yours: its kind, more of its frontmatter and its
    /// text.
    messages: Vec<(&'static str, &'static str, &'static str)>,
}

impl Run {
    fn files(&self) -> Vec<(String, String)> {
        let run = format!("orb-run_01jd8x3k9q2m7v4c6b1n0r{:04}", self.number);
        let at = ago(self.minutes);
        let (by, title) = match self.typed {
            Some(typed) => ("you", format!("'{typed}'")),
            None => ("schedule", "null".to_owned()),
        };
        let mut files = vec![(
            format!("Orbs/Gardener/Runs/2026-12-28/{run}.md"),
            format!(
                "---\nid: {run}\ntype: orb-run\norb_id: {ORB}\nchat_id: {CHAT}\n\
                 title: {title}\nstarted_by: {by}\n{}\nquiet: false\nstarted: {at}\n\
                 finished: {at}\ncreated: {at}\nupdated: {at}\n---\n",
                self.ended
            ),
        )];
        let start = self
            .typed
            .unwrap_or("Every day at 8:00 \u{b7} 2026-12-28 08:00");
        let first = ("user", "status: completed", start);
        for (index, (kind, more, text)) in [first].iter().chain(&self.messages).enumerate() {
            let id = format!(
                "chat-message_01jd8x3k9q2m7v4c6b1n{:04}{index:02}",
                self.number
            );
            let at = ago(self.minutes);
            let content = match *kind {
                "tool-call" | "tool-result" => "application/json",
                _ => "text/markdown",
            };
            let provider = if *kind == "assistant" {
                "provider_id: local\nmodel_id: llama3\n"
            } else {
                ""
            };
            files.push((
                format!("Chats/garden--5r8c0c/messages/2026-12-28/{id}.md"),
                format!(
                    "---\nid: {id}\ntype: chat-message\nchat_id: {CHAT}\nrun_id: {run}\n\
                     kind: {kind}\n{more}\ncontent_type: {content}\n{provider}created: {at}\n\
                     updated: {at}\n---\n\n{text}\n"
                ),
            ));
        }
        files
    }
}

const DONE: &str = "status: succeeded";

fn answer(text: &'static str) -> (&'static str, &'static str, &'static str) {
    ("assistant", "status: completed", text)
}

/// Orbs on `files`, with a provider when `provider`.
fn start(files: Vec<(String, String)>, provider: bool) -> Option<Opened> {
    opened(Setup {
        files,
        provider,
        ..Setup::default()
    })
}

/// Let Gardener do what its file says, and open it.
fn approve_and_open(harness: &mut Ui) {
    harness.set_size(egui::vec2(1200.0, 1000.0));
    app(harness).review_orb(ORB).unwrap();
    app(harness).answer_orb_review(ORB, true).unwrap();
    settle(harness);
    let name = ["Gardener", "Gardener, Failed"];
    let listed = |harness: &Ui| {
        name.into_iter().find(|name| {
            harness
                .query_by_role_and_label(Role::ListBoxOption, name)
                .is_some()
        })
    };
    wait_until(harness, |harness| listed(harness).is_some());
    let name = listed(harness).unwrap();
    open_orb(harness, name);
}

/// The top of the text `said`, which shows once.
fn top(harness: &Ui, said: &str) -> f32 {
    let found: Vec<f32> = harness
        .query_all(By::new())
        .filter(|node| {
            let node = node.accesskit_node();
            let text = node.label().or_else(|| node.value());
            text.as_deref() == Some(said) && node.role() == Role::Label
        })
        .map(|node| node.rect().top())
        .collect();
    assert_eq!(found.len(), 1, "{said}: {:?}", texts(harness));
    found[0]
}

const DOWN: &str = "The provider was down or busy.";

#[test]
fn a_conversation_shows_what_was_said_and_where_a_run_ended_without_an_answer() {
    let mut files = gardener("[]");
    let runs = [
        Run {
            number: 1,
            minutes: 500,
            typed: Some("Which beds are dry?"),
            ended: DONE,
            messages: vec![answer("Bed 1 is dry.")],
        },
        Run {
            number: 2,
            minutes: 400,
            typed: None,
            ended: DONE,
            messages: vec![answer("I watered bed 1.")],
        },
        Run {
            number: 3,
            minutes: 300,
            typed: None,
            ended: "status: failed\nerror_code: provider_overloaded",
            messages: Vec::new(),
        },
        Run {
            number: 4,
            minutes: 200,
            typed: None,
            ended: DONE,
            messages: vec![answer("Every bed has water.")],
        },
        // One that stopped after a call, with no word about it.
        Run {
            number: 5,
            minutes: 100,
            typed: Some("Plan bed 3."),
            ended: "status: cancelled",
            messages: vec![
                answer("Let me look."),
                (
                    "tool-call",
                    "status: cancelled\ntool_call_id: call_1\ntool_name: read",
                    "{\"path\":\"Beds.md\"}",
                ),
            ],
        },
        // One whose answer says it was cut off, so no line does.
        Run {
            number: 6,
            minutes: 50,
            typed: Some("And bed 4?"),
            ended: "status: interrupted\nerror_code: orb_interrupted",
            messages: vec![("assistant", "status: interrupted", "Bed 4 gets")],
        },
    ];
    for run in &runs {
        files.extend(run.files());
    }
    let Some(mut opened) = start(files, true) else {
        return;
    };
    let harness = &mut opened.harness;
    approve_and_open(harness);
    wait_until(harness, |harness| {
        texts(harness).contains(&"Bed 4 gets".to_owned())
    });
    let order = [
        "Which beds are dry?",
        "Bed 1 is dry.",
        "I watered bed 1.",
        DOWN,
        "Every bed has water.",
        "Plan bed 3.",
        "Let me look.",
        "Stopped.",
        "And bed 4?",
        "Bed 4 gets",
        "Noura stopped before this answer finished.",
    ];
    let tops: Vec<f32> = order.iter().map(|said| top(harness, said)).collect();
    assert!(tops.is_sorted(), "{tops:?}");

    // The Orb was told when, and you weren't: no line repeats it, and no
    // run has a row of its own between the messages.
    let shown = texts(harness);
    assert!(
        !shown.iter().any(|text| text.contains("Every day at")),
        "{shown:?}"
    );
    for instruction in ["next message", "Manage usage", "below", "send a message"] {
        assert!(
            !shown.iter().any(|text| text.contains(instruction)),
            "{instruction}: {shown:?}"
        );
    }
    let page = harness.get_by_role_and_label(Role::Log, "Gardener");
    let rows: Vec<String> = page
        .query_all(By::new().role(Role::Button))
        .filter_map(|button| button.accesskit_node().label())
        .filter(|label| label.contains("Run") || label.contains("beds are dry"))
        .collect();
    assert_eq!(rows, Vec::<String>::new());
}

/// A run that failed in history says what happened, with no instruction for
/// your next message and nothing that points below it.
#[test]
fn ended_failed_runs_in_history_say_what_happened_without_next_steps() {
    let mut files = gardener("[]");
    let runs = [
        Run {
            number: 1,
            minutes: 400,
            typed: Some("Water the beds."),
            ended: "status: failed\nerror_code: provider_billing",
            messages: Vec::new(),
        },
        Run {
            number: 2,
            minutes: 300,
            typed: Some("Plan bed 3."),
            ended: "status: failed\nerror_code: provider_rate_limited",
            messages: Vec::new(),
        },
        Run {
            number: 3,
            minutes: 200,
            typed: Some("Try the model."),
            ended: "status: failed\nerror_code: provider_plan_limit",
            messages: Vec::new(),
        },
        Run {
            number: 4,
            minutes: 100,
            typed: Some("Try it again."),
            ended: "status: failed\nerror_code: ai_request_failed",
            messages: Vec::new(),
        },
        Run {
            number: 5,
            minutes: 50,
            typed: Some("Give me the plan."),
            ended: "status: failed\nerror_code: provider_plan_limit",
            messages: vec![(
                "assistant",
                "status: failed\nerror_code: provider_plan_limit",
                "Bed 3 gets the most sun.",
            )],
        },
        Run {
            number: 6,
            minutes: 20,
            typed: Some("Thanks."),
            ended: DONE,
            messages: vec![answer("You're welcome.")],
        },
    ];
    for run in &runs {
        files.extend(run.files());
    }
    let Some(mut opened) = start(files, true) else {
        return;
    };
    let harness = &mut opened.harness;
    approve_and_open(harness);
    wait_until(harness, |harness| {
        texts(harness).contains(&"Bed 3 gets the most sun.".to_owned())
    });
    let shown = texts(harness);
    for past in [
        "Your provider account was out of credit or at its spending limit.",
        "The provider was limiting requests.",
        "Noura used its share of your ChatGPT plan.",
        "Noura couldn't finish this answer.",
    ] {
        assert!(shown.contains(&past.to_owned()), "{past}: {shown:?}");
    }
    for instruction in [
        "next message",
        "Manage usage",
        "below",
        "send a message",
        "check its billing",
    ] {
        assert!(
            !shown.iter().any(|text| text.contains(instruction)),
            "{instruction}: {shown:?}"
        );
    }
    assert!(
        harness
            .query_by_role_and_label(Role::Link, "Manage usage")
            .is_none()
    );
}

/// A model that refuses with `code` until switched to work.
struct Refuses {
    code: &'static str,
    working: AtomicBool,
}

impl AiStreamer for Refuses {
    fn stream(
        &self,
        _: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let working = self.working.load(Ordering::SeqCst);
        let code = self.code;
        Box::pin(async move {
            if !working {
                return Err(app_core::ai_client::CoreError::new(
                    code,
                    app_core::ai_client::ErrorCategory::Provider,
                    "The provider refused the request",
                    "ai_stream",
                ));
            }
            let events = vec![
                Ok(AiProviderStreamEvent::TextDelta("In April.".to_owned())),
                Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: Vec::new(),
                }),
            ];
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

/// The answer that just failed keeps its next step and Manage usage link;
/// once another answer follows, it only says what happened.
#[test]
fn a_live_failed_orb_message_keeps_its_link_and_history_only_says_what_happened() {
    let Some(mut opened) = start(gardener("[]"), true) else {
        return;
    };
    let harness = &mut opened.harness;
    approve_and_open(harness);
    let model = Arc::new(Refuses {
        code: "provider_plan_limit",
        working: AtomicBool::new(false),
    });
    app(harness).set_ai_client(model.clone());
    write(harness, "Message Gardener", "Plan the beds.");
    press(harness, egui::Key::Enter);
    let live = "Noura used its share of your ChatGPT plan, so check Manage usage below.";
    wait_until(harness, |harness| texts(harness).contains(&live.to_owned()));
    harness.get_by_role_and_label(Role::Link, "Manage usage");

    model.working.store(true, Ordering::SeqCst);
    write(harness, "Message Gardener", "And now?");
    press(harness, egui::Key::Enter);
    wait_until(harness, |harness| {
        texts(harness).contains(&"In April.".to_owned())
    });
    let shown = texts(harness);
    assert!(
        shown.contains(&"Noura used its share of your ChatGPT plan.".to_owned()),
        "{shown:?}"
    );
    assert!(
        !shown
            .iter()
            .any(|text| text.contains("Manage usage") || text.contains("below")),
        "{shown:?}"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Link, "Manage usage")
            .is_none()
    );
}

#[test]
fn activity_opens_every_run_also_the_oldest() {
    let mut files = gardener("[]");
    for number in 1..=30 {
        let run = Run {
            number,
            minutes: 3000 - number * 60,
            typed: (number == 1).then_some("Which beds are dry?"),
            ended: DONE,
            messages: vec![answer(if number == 1 {
                "Bed 1 is dry."
            } else {
                "Every bed has water."
            })],
        };
        files.extend(run.files());
    }
    let Some(mut opened) = start(files, true) else {
        return;
    };
    let harness = &mut opened.harness;
    approve_and_open(harness);
    harness.set_size(egui::vec2(1200.0, 3000.0));
    harness
        .get_by_role_and_label(Role::Complementary, "Gardener")
        .get_by_role_and_label(Role::Button, "Activity")
        .click();
    settle(harness);
    let listed = |harness: &Ui| {
        harness
            .query_by_role_and_label(Role::ListBox, "Runs")
            .map_or(0, |list| {
                list.query_all(By::new().role(Role::ListBoxOption)).count()
            })
    };
    wait_until(harness, |harness| listed(harness) == 8);
    let panel = harness.get_by_role_and_label(Role::Complementary, "Gardener");
    panel
        .get_by_role_and_label(Role::Button, "Show all")
        .click();
    wait_until(harness, |harness| listed(harness) == 30);
    let panel = harness.get_by_role_and_label(Role::Complementary, "Gardener");
    assert!(
        panel
            .query_by_role_and_label(Role::Button, "Show all")
            .is_none()
    );

    // Only the oldest is yours.
    panel
        .get_by_role_and_label(Role::ListBox, "Runs")
        .get_by_role_and_label(Role::ListBoxOption, "You")
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Back to Gardener")
            .is_some()
            && texts(harness).contains(&"Bed 1 is dry.".to_owned())
    });
}

/// Activity lists eight runs, and offers Show all only when there are more.
#[test]
fn activity_offers_show_all_only_above_eight_runs() {
    for count in [8u32, 9] {
        let mut files = gardener("[]");
        for number in 1..=count {
            let run = Run {
                number,
                minutes: 3000 - number * 60,
                typed: None,
                ended: DONE,
                messages: vec![answer("Every bed has water.")],
            };
            files.extend(run.files());
        }
        let Some(mut opened) = start(files, true) else {
            return;
        };
        let harness = &mut opened.harness;
        approve_and_open(harness);
        harness.set_size(egui::vec2(1200.0, 3000.0));
        harness
            .get_by_role_and_label(Role::Complementary, "Gardener")
            .get_by_role_and_label(Role::Button, "Activity")
            .click();
        settle(harness);
        let listed = |harness: &Ui| {
            harness
                .query_by_role_and_label(Role::ListBox, "Runs")
                .map_or(0, |list| {
                    list.query_all(By::new().role(Role::ListBoxOption)).count()
                })
        };
        wait_until(harness, |harness| listed(harness) == 8);
        let panel = harness.get_by_role_and_label(Role::Complementary, "Gardener");
        let show_all = panel
            .query_by_role_and_label(Role::Button, "Show all")
            .is_some();
        assert_eq!(show_all, count > 8, "{count} runs");
        if count > 8 {
            panel
                .get_by_role_and_label(Role::Button, "Show all")
                .click();
            wait_until(harness, |harness| {
                listed(harness) == usize::try_from(count).unwrap()
            });
        }
    }
}

/// An Orb that you haven't approved says so once, in the card with Review,
/// whether you talked with it or not and with no provider connected.
#[test]
fn an_orb_that_waits_for_review_says_so_once() {
    for (provider, talked) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut files = gardener("[api.github.com]");
        let (path, orb) = files.remove(0);
        if talked {
            let run = Run {
                number: 1,
                minutes: 500,
                typed: Some("Which beds are dry?"),
                ended: DONE,
                messages: vec![answer("Bed 1 is dry.")],
            };
            files.extend(run.files());
        } else {
            files.clear();
        }
        let Some(mut opened) = start(files, provider) else {
            return;
        };
        // It comes once Noura is open, so nothing approved it.
        let path = opened.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, orb).unwrap();
        let harness = &mut opened.harness;
        harness.set_size(egui::vec2(1200.0, 1000.0));
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(Role::ListBoxOption, "Gardener, Review")
                .is_some()
        });
        open_orb(harness, "Gardener, Review");
        harness.get_by_role_and_label(Role::Complementary, "Gardener");
        let count = |harness: &Ui, role, label: &str| {
            harness.query_all(By::new().role(role).label(label)).count()
        };
        let state = format!("provider: {provider}, talked: {talked}");
        for _ in 0..2 {
            assert_eq!(count(harness, Role::Button, "Allow"), 1, "{state}");
            assert_eq!(count(harness, Role::Button, "Don't allow"), 1, "{state}");
            let says = |said: &str| {
                harness
                    .query_all(By::new().role(Role::Label))
                    .filter(|node| {
                        let node = node.accesskit_node();
                        node.value().or_else(|| node.label()).as_deref() == Some(said)
                    })
                    .count()
            };
            assert_eq!(
                says("Not approved yet."),
                1,
                "{state}: {:?}",
                texts(harness)
            );
            // The same with the panel closed.
            harness
                .get_by_role_and_label(Role::Button, "Gardener")
                .click();
            settle(harness);
        }
        harness
            .get_by_role_and_label(Role::Group, "Allow Gardener to run?, Gardener")
            .get_by_role_and_label(Role::List, "Changes")
            .get_by_role_and_label(Role::ListItem, "Reach api.github.com");
        assert!(harness.query_by_role(Role::Dialog).is_none());
    }
}

/// An Unread divider renders before the first message that arrived while the
/// conversation wasn't open, and clears once the user replies.
#[test]
fn unread_divider_shows_before_new_messages_and_clears_on_reply() {
    let mut files = gardener("[]");
    files.extend(
        Run {
            number: 1,
            minutes: 100,
            typed: Some("Which beds are dry?"),
            ended: DONE,
            messages: vec![answer("Bed 1 is dry.")],
        }
        .files(),
    );
    files.extend(
        Run {
            number: 2,
            minutes: 50,
            typed: None,
            ended: DONE,
            messages: vec![answer("I watered bed 1.")],
        }
        .files(),
    );
    let Some(mut opened) = start(files, true) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness).set_ai_client(Arc::new(crate::orbs::Answering));
    approve_and_open(harness);
    // Navigate away to Files so Gardener is not on screen when a background
    // run finishes.
    crate::support::kit::open_page(harness, "Files");
    settle(harness);
    let second_answer_id = "chat-message_01jd8x3k9q2m7v4c6b1n000201";
    app(harness).mark_finished_unread_from(app_core::ORBS_PAGE, ORB, second_answer_id);
    // Return to Orbs: the Unread divider shows above the new message.
    crate::support::kit::open_page(harness, "Orbs");
    wait_until(harness, |harness| {
        texts(harness).contains(&"I watered bed 1.".to_owned())
            && harness
                .query_by_role_and_label(Role::Label, "Unread")
                .is_some()
    });
    let divider_top = harness
        .get_by_role_and_label(Role::Label, "Unread")
        .rect()
        .top();
    assert!(top(harness, "Bed 1 is dry.") < divider_top);
    assert!(divider_top < top(harness, "I watered bed 1."));

    // Replying clears the Unread divider immediately.
    write(harness, "Message Gardener", "Thanks!");
    press(harness, egui::Key::Enter);
    wait_until(harness, |harness| {
        texts(harness).contains(&"Noted.".to_owned())
            && harness
                .query_by_role_and_label(Role::Label, "Unread")
                .is_none()
    });
}
