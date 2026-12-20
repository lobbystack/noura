//! The run view through AccessKit (ticket 13): the run bar with the Orb's
//! pill, title, status word, location chip and Stop or Continue; steps in
//! the Thread; Plan, Files with Undo run and Sources in the run panel; a
//! finished run as a card in its Orb's Thread; and the run panel taking
//! the Orb panel's place until the pill brings the Orb panel back.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::support;

use app_core::{
    RunRef, ViewKind, ViewNode,
    web_client::{
        NativeSearch, WebAccessFuture, WebAccessProvider, WebClient, WebFetchRequest,
        WebFetchResponse, WebSearchRequest, WebSearchResponse, WebSearchResult,
    },
};
use egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::orbs::{
    self, BOX, DEFAULT_ORB, Setup, app, call, opened, record, results, say, scripted,
    send_to_default_orb, texts, this_device,
};
use support::{settle, wait_until};

/// A web that finds one page for any search.
struct Found;

impl WebClient for Found {
    fn provider(&self, _native: Option<NativeSearch>) -> Arc<dyn WebAccessProvider> {
        Arc::new(FoundProvider)
    }
}

struct FoundProvider;

impl WebAccessProvider for FoundProvider {
    fn search(&self, request: WebSearchRequest) -> WebAccessFuture<'_, WebSearchResponse> {
        Box::pin(async move {
            Ok(WebSearchResponse {
                results: vec![WebSearchResult {
                    title: format!("{} guide", request.query),
                    url: "https://garden.example.com/tomatoes".into(),
                    snippet: "Water weekly.".into(),
                }],
                response_bytes: 64,
            })
        })
    }

    fn fetch(&self, request: WebFetchRequest) -> WebAccessFuture<'_, WebFetchResponse> {
        let url = request.url.to_string();
        Box::pin(async move {
            Ok(WebFetchResponse {
                url,
                status: 200,
                content_type: Some("text/html".into()),
                content: "Plant them in full sun.".into(),
                response_bytes: 64,
                truncated: false,
            })
        })
    }
}

fn run_button(harness: &support::kit::Ui, label: &str) -> Option<()> {
    harness
        .query_by_role_and_label(Role::Button, label)
        .map(|_| ())
}

fn has_text(harness: &support::kit::Ui, text: &str) -> bool {
    texts(harness).iter().any(|shown| shown == text)
}

fn last_user(request: &app_core::ai_client::ResolvedAiStreamRequest) -> String {
    request
        .messages
        .iter()
        .rev()
        .find(|message| message.role == "user")
        .map(|message| {
            message
                .content
                .iter()
                .filter_map(|part| match part {
                    app_core::ai_client::AiContentPart::Text { text } => Some(text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

fn start_and_open_run(harness: &mut support::kit::Ui, message: &str) {
    let mut seen: std::collections::HashSet<String> = app(harness)
        .orbs_home()
        .ok()
        .map(|home| {
            home.running
                .into_iter()
                .chain(home.done)
                .map(|row| row.id)
                .collect()
        })
        .unwrap_or_default();
    seen.extend(
        app(harness)
            .waiting()
            .into_iter()
            .filter_map(|item| item.run.map(|run| run.run)),
    );
    if harness.query_by_role_and_label(Role::Form, BOX).is_none() {
        harness
            .get_by_role_and_label(Role::ListBox, "Orbs")
            .get_by_role_and_label(Role::ListBoxOption, "Noura")
            .click();
        settle(harness);
        wait_until(harness, |harness| {
            harness.query_by_role_and_label(Role::Form, BOX).is_some()
        });
    }
    send_to_default_orb(harness, message);
    let mut found: Option<RunRef> = None;
    wait_until(harness, |harness| {
        found = harness
            .state()
            .app()
            .orbs_home()
            .ok()
            .and_then(|home| {
                home.running
                    .into_iter()
                    .chain(home.done)
                    .find(|row| !seen.contains(&row.id) && row.title == message)
                    .map(|row| RunRef {
                        run: row.id,
                        chat: row.thread,
                        title: row.title,
                    })
            })
            .or_else(|| {
                harness
                    .state()
                    .app()
                    .waiting()
                    .into_iter()
                    .filter_map(|item| item.run)
                    .find(|run| !seen.contains(&run.run) && run.title == message)
            });
        found.is_some()
    });
    let run = found.expect("the started run appears");
    app(harness).open_ai_run(DEFAULT_ORB, Some(&run), false);
    settle(harness);
}

#[test]
fn the_run_bar_follows_the_status() {
    let waiting_id = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r81";
    let failed_id = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r82";
    let quiet_id = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r83";
    let chat = "chat_01jd8x3k9q2m7v4c6b1n0p5r8c";
    let waiting = record(
        waiting_id,
        "Tidy the garden",
        "succeeded",
        false,
        &orbs::days_ago(1),
    )
    .1
    .replace("status: succeeded\n", "status: waiting\nlimit: rounds\n");
    let failed = record(
        failed_id,
        "Fix the fence",
        "failed",
        false,
        &orbs::days_ago(1),
    );
    let quiet = record(
        quiet_id,
        "Morning brief",
        "succeeded",
        true,
        &orbs::days_ago(1),
    );
    let Some(mut opened) = opened(Setup {
        provider: true,
        files: vec![
            (
                format!("Chats/garden--5r8c0c/Runs/2026-11-21/{waiting_id}.md"),
                waiting,
            ),
            failed,
            quiet,
        ],
        ..Setup::default()
    }) else {
        return;
    };
    let released = Arc::new(AtomicBool::new(false));
    let gate = {
        let released = released.clone();
        Arc::new(move |tool: &str| {
            if tool == "noura__search_notes" {
                while !released.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        })
    };
    let harness = &mut opened.harness;
    app(harness).set_ai_tool_gate(Some(gate));
    app(harness).set_ai_client(scripted(|request| {
        let asked = last_user(request);
        match asked.as_str() {
            "Hold the run" => call(
                "noura__search_notes",
                serde_json::json!({ "query": "launch" }),
            ),
            "Ask me first" => call(
                "noura__ask",
                serde_json::json!({ "question": "Which bed?" }),
            ),
            _ => say("All done."),
        }
    }));
    settle(harness);

    // While it runs: title, Running, location chip and Stop.
    start_and_open_run(harness, "Hold the run");
    wait_until(harness, |harness| {
        has_text(harness, "Hold the run") && has_text(harness, "Running")
    });
    harness.get_by_role_and_label(Role::Button, &format!("Run on: {}", this_device()));
    run_button(harness, "Stop").expect("Stop while it runs");
    assert!(run_button(harness, "Continue").is_none());

    // Stop ends it.
    harness.get_by_role_and_label(Role::Button, "Stop").click();
    settle(harness);
    released.store(true, Ordering::SeqCst);
    wait_until(harness, |harness| has_text(harness, "Stopped"));
    assert!(run_button(harness, "Stop").is_none());

    // Done finishes with its answer.
    start_and_open_run(harness, "Finish the job");
    wait_until(harness, |harness| has_text(harness, "Done"));
    assert!(run_button(harness, "Stop").is_none());
    assert!(has_text(harness, "All done."));

    // Waiting for you after a question, with neither Stop nor Continue.
    start_and_open_run(harness, "Ask me first");
    wait_until(harness, |harness| has_text(harness, "Waiting for you"));
    assert!(run_button(harness, "Stop").is_none());
    assert!(run_button(harness, "Continue").is_none());

    // Continue appears when a budget stopped the run; Failed and Nothing
    // new read their own words and offer neither.
    let open = |harness: &mut support::kit::Ui, run: &str, title: &str| {
        app(harness).open_ai_run(
            DEFAULT_ORB,
            Some(&RunRef {
                run: run.to_owned(),
                chat: chat.to_owned(),
                title: title.to_owned(),
            }),
            false,
        );
        settle(harness);
    };
    open(harness, waiting_id, "Tidy the garden");
    wait_until(harness, |harness| has_text(harness, "Waiting for you"));
    run_button(harness, "Continue").expect("Continue after a budget");
    assert!(run_button(harness, "Stop").is_none());

    open(harness, failed_id, "Fix the fence");
    wait_until(harness, |harness| has_text(harness, "Failed"));
    assert!(run_button(harness, "Stop").is_none());
    assert!(run_button(harness, "Continue").is_none());

    open(harness, quiet_id, "Morning brief");
    wait_until(harness, |harness| has_text(harness, "Nothing new"));
    assert!(run_button(harness, "Stop").is_none());
    assert!(run_button(harness, "Continue").is_none());
}

#[test]
fn undo_lives_in_files() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness).set_ai_asks_before_changes(false).unwrap();
    app(harness).set_ai_client(scripted(|request| {
        if results(request) == 0 {
            call(
                "noura__write",
                serde_json::json!({
                    "path": "Notes/Plan.md",
                    "content": "# Plan\n\nPlant beans.\n"
                }),
            )
        } else {
            say("Wrote the plan.")
        }
    }));
    settle(harness);
    start_and_open_run(harness, "Write the plan");
    wait_until(harness, |harness| has_text(harness, "Done"));
    assert!(opened.root.join("Notes/Plan.md").exists());

    // One Undo run lives in the Files part, not under the run in the Thread.
    let undo = harness.query_all(By::new().role(Role::Button).label("Undo run"));
    assert_eq!(undo.count(), 1);
    harness.get_by_role_and_label(Role::Heading, "Files");
    harness.get_by_role_and_label(Role::ListBox, "Files");
    assert!(has_text(harness, "Notes/Plan.md"));
    assert!(
        harness.query_all(By::new()).any(|node| {
            let node = node.accesskit_node();
            node.label().as_deref() == Some("Notes/Plan.md")
                && node.description().as_deref() == Some("New")
        }),
        "the file says it's New"
    );

    harness
        .get_by_role_and_label(Role::Button, "Undo run")
        .click();
    wait_until(harness, |harness| has_text(harness, "Undone"));
    assert!(
        !opened.root.join("Notes/Plan.md").exists(),
        "Undo run takes back the new file"
    );
}

#[test]
fn finished_runs_become_cards() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    let orb = app(harness).create_orb("Meetings").unwrap();
    app(harness).set_ai_asks_before_changes(false).unwrap();
    app(harness).set_ai_client(scripted(|request| match results(request) {
        0 => call(
            "noura__write",
            serde_json::json!({
                "path": "Notes/Followup.md",
                "content": "# Follow-up\n\nSend the deck.\n"
            }),
        ),
        1 => call(
            "noura__web_search",
            serde_json::json!({ "query": "tomato care" }),
        ),
        _ => say("Sent the follow-up."),
    }));
    settle(harness);
    // The web result has to exist for the run to end.
    app(harness).set_web_client(Arc::new(Found));
    settle(harness);
    app(harness).send_to_orb(&orb.id, "Tidy the notes").unwrap();
    wait_until(harness, |harness| {
        harness
            .state()
            .app()
            .orb_runs(&orb.id, 1)
            .is_ok_and(|runs| runs.first().is_some_and(|run| run.status_label == "Done"))
    });
    settle(harness);
    support::kit::open_orb(harness, "Meetings");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Link, "Tidy the notes")
            .is_some()
    });
    let card = harness.get_by_role_and_label(Role::Link, "Tidy the notes");
    let description = card.accesskit_node().description().unwrap_or_default();
    assert!(description.contains("Done"), "{description}");
    assert!(description.contains("1 file"), "{description}");
    assert!(description.contains("1 source"), "{description}");
    // The card's detail shows how long the run took.
    let frame = harness.state().app().plugin_frame();
    let view = frame.page("plugin:ai:ai").unwrap().as_ref().unwrap();
    fn find<'a>(node: &'a ViewNode, title: &str) -> Option<&'a ViewNode> {
        if let ViewKind::LinkRow { title: shown, .. } = &node.kind
            && shown == title
        {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, title))
    }
    let node = find(view.root(), "Tidy the notes").expect("the card draws");
    let ViewKind::LinkRow {
        subtitle,
        chip,
        detail,
        ..
    } = &node.kind
    else {
        panic!("not a link row");
    };
    let subtitle = subtitle.clone().unwrap_or_default();
    assert!(subtitle.contains("Done"), "{subtitle}");
    assert!(subtitle.contains("1 file"), "{subtitle}");
    assert!(subtitle.contains("1 source"), "{subtitle}");
    assert_eq!(chip.as_deref(), Some(this_device()));
    assert!(detail.is_some(), "the card says how long it took");

    // A click opens the run view.
    harness
        .get_by_role_and_label(Role::Link, "Tidy the notes")
        .click();
    settle(harness);
    wait_until(harness, |harness| has_text(harness, "Done"));
    harness.get_by_role_and_label(Role::Complementary, "Run");
}

#[test]
fn panel_switches() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness).set_ai_client(scripted(|_| say("All done.")));
    settle(harness);
    start_and_open_run(harness, "Plan the week");
    wait_until(harness, |harness| has_text(harness, "Done"));
    // The run panel takes the Orb panel's place.
    harness.get_by_role_and_label(Role::Complementary, "Run");
    assert!(
        harness
            .query_by_role_and_label(Role::Complementary, "Noura")
            .is_none()
    );
    // Parts with nothing to show hide, heading included.
    for heading in ["Plan", "Files", "Sources", "Browser"] {
        assert!(
            harness
                .query_by_role_and_label(Role::Heading, heading)
                .is_none(),
            "{heading} hides when empty"
        );
    }
    // The pill brings the Orb panel back.
    harness.get_by_role_and_label(Role::Button, "Noura").click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, "Noura")
            .is_some()
    });
    assert!(
        harness
            .query_by_role_and_label(Role::Complementary, "Run")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Stop")
            .is_none()
    );
}

/// Activity rows in an Orb's panel open the run view.
#[test]
fn activity_rows_open_the_run_view() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    let orb = app(harness).create_orb("Meetings").unwrap();
    app(harness).set_ai_client(scripted(|_| say("Noted.")));
    settle(harness);
    app(harness).send_to_orb(&orb.id, "Tidy the notes").unwrap();
    wait_until(harness, |harness| {
        harness
            .state()
            .app()
            .orb_runs(&orb.id, 1)
            .is_ok_and(|runs| runs.first().is_some_and(|run| run.status_label == "Done"))
    });
    settle(harness);
    support::kit::open_orb(harness, "Meetings");
    harness
        .get_by_role_and_label(Role::Button, "Meetings")
        .click();
    settle(harness);
    let panel = harness.get_by_role_and_label(Role::Complementary, "Meetings");
    let runs = panel.get_by_role_and_label(Role::ListBox, "Runs");
    runs.get_by_role_and_label(Role::ListBoxOption, "You")
        .click();
    settle(harness);
    wait_until(harness, |harness| has_text(harness, "Done"));
    harness.get_by_role_and_label(Role::Complementary, "Run");
    assert!(has_text(harness, "Tidy the notes"));
}
