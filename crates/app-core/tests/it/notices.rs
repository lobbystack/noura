//! Orbs' notifications (ticket 19): one for each new item in Waiting for
//! you and each run that ended with something to say, titled with the
//! Orb's name, with the body the interface design's table gives, and none
//! while a window you work in shows the item. A click brings Noura
//! forward and opens the item.

use crate::support;
use std::sync::Arc;

use app_core::{
    App, FinishedRun, NoticeTarget, OrbBadge, RunRef, WaitingItem, WaitingKind, WaitingScope,
    finished_notice, waiting_notice,
};
use workspace_format::orb::{Limit, RunStatus};

use support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
};

fn badge() -> OrbBadge {
    OrbBadge::new(MEETINGS, "Client mail", None, None)
}

fn run() -> RunRef {
    RunRef {
        run: "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8z".to_owned(),
        chat: "chat_01jd8x3k9q2m7v4c6b1n0p5r8z".to_owned(),
        title: "Weekly client update".to_owned(),
    }
}

fn item(kind: WaitingKind) -> WaitingItem {
    WaitingItem {
        id: "question:orb-run_01jd8x3k9q2m7v4c6b1n0p5r8z".to_owned(),
        orb: badge(),
        run: Some(run()),
        since: "2026-11-16T14:00:00Z".parse().unwrap(),
        kind,
    }
}

fn ended(status: RunStatus, by_you: bool, quiet: bool) -> FinishedRun {
    FinishedRun {
        orb: badge(),
        run: run(),
        status,
        by_you,
        quiet,
        answer: Some("Telnyx is cheapest for a mobile number in Italy. It needs an ID.".to_owned()),
        failure: Some("The provider didn't answer.".to_owned()),
        finished: "2026-11-16T14:00:00Z".parse().unwrap(),
    }
}

#[test]
fn which_events_notify() {
    let sheet = |run: &RunRef| app_core::AiToolPrompt {
        run: run.run.clone(),
        chat: run.chat.clone(),
        call: "call_1".to_owned(),
        title: "Send an email to anna@acme.co".to_owned(),
        heading: "Send an email".to_owned(),
        orb: "Client mail".to_owned(),
        run_title: run.title.clone(),
        tool: "send_message".to_owned(),
        plugin_id: "mail".to_owned(),
        plugin_name: "Mail".to_owned(),
        fields: Vec::new(),
        input: "{}".to_owned(),
        scopes: Vec::new(),
        since: "2026-11-16T14:00:00Z".parse().unwrap(),
        asked: app_core::approvals::Asked {
            orb: MEETINGS.to_owned(),
            run: run.run.clone(),
            call: "call_1".to_owned(),
            tool: "mail__send_message".to_owned(),
            target: "tool".to_owned(),
            arguments: app_core::approvals::arguments_hash("{}"),
        },
        avatar: app_core::PluginAvatar {
            text: Some("C".to_owned()),
            color: Some(app_core::PluginColor::Green),
        },
        details: Vec::new(),
        always: None,
    };
    for (kind, body) in [
        (
            WaitingKind::Approval {
                action: "Send an email to anna@acme.co".to_owned(),
                prompt: Box::new(sheet(&run())),
            },
            "Wants to send an email to anna@acme.co",
        ),
        (
            WaitingKind::Question {
                text: "Compare against the 2025 or the 2026 prices?".to_owned(),
                choices: Vec::new(),
            },
            "Compare against the 2025 or the 2026 prices?",
        ),
        (
            WaitingKind::Review {
                reason: "Mara changed what it can do.".to_owned(),
                changes: Vec::new(),
                key_unavailable: false,
            },
            "Paused. Mara changed what it can do.",
        ),
        (
            WaitingKind::Limit {
                limit: Limit::Time,
                line: "Stopped after 30 minutes. Continue for up to 30 minutes more.".to_owned(),
                no_provider: false,
            },
            "Stopped after 30 minutes.",
        ),
    ] {
        let notice = waiting_notice(&item(kind), app_core::i18n::Lang::En);
        assert_eq!(notice.title, "Client mail");
        assert_eq!(notice.body, body);
    }
    let said = |run: FinishedRun| {
        finished_notice(&run, app_core::i18n::Lang::En).map(|notice| notice.body)
    };
    // A run you started.
    assert_eq!(
        said(ended(RunStatus::Succeeded, true, false)).as_deref(),
        Some("Done. Telnyx is cheapest for a mobile number in Italy.")
    );
    // A run that failed.
    assert_eq!(
        said(ended(RunStatus::Failed, false, false)).as_deref(),
        Some("Failed. The provider didn't answer.")
    );
    // A triggered run that found something.
    assert_eq!(
        said(ended(RunStatus::Succeeded, false, false)).as_deref(),
        Some("Telnyx is cheapest for a mobile number in Italy.")
    );
    // A triggered run that found nothing new, and a run you stopped, send
    // nothing. Moving a run sends nothing either: it isn't an event here.
    assert_eq!(said(ended(RunStatus::Succeeded, false, true)), None);
    assert_eq!(said(ended(RunStatus::Cancelled, true, false)), None);
    assert_eq!(said(ended(RunStatus::Interrupted, false, false)), None);
}

const SECRET: &str = "Notes/Secret.md";

fn fixture() -> Fixture {
    let file = orbs::orb_file(
        MEETINGS,
        "tools:\n- '*'\nreads:\n- '[[Garden]]'\n",
        "You keep notes.\n",
        "2026-11-01T10:00:00Z",
    );
    Fixture::new(&[
        (MEETINGS_FILE, &file),
        (
            "Projects/Garden/Garden.md",
            b"---\nid: project_01jd8x3k9q2m7v4c6b1n0p5r8g\ntype: project\nstatus: active\n---\nGrow.\n",
        ),
        (
            SECRET,
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nThe safe's code.\n",
        ),
    ])
}

fn launch(fixture: &Fixture) -> (App, Arc<FakeSystem>) {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.set_ai_client(Scripted::new(|request| {
        // A result since your last message ends the run.
        let since_you = request
            .messages
            .iter()
            .rposition(|line| line.starts_with("user:"))
            .map_or(0, |index| index + 1);
        if request.messages[since_you..]
            .iter()
            .any(|line| line.starts_with("tool: result"))
        {
            Reply::Text("Read it. The code is safe.".to_owned())
        } else {
            Reply::Call("read".to_owned(), serde_json::json!({ "path": SECRET }))
        }
    }));
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    (app, system)
}

/// The keys of what the notification center shows.
fn shown(system: &FakeSystem) -> Vec<(String, String, String)> {
    system
        .notifier
        .shown()
        .into_iter()
        .filter(|shown| shown.key.starts_with("orbs/"))
        .map(|shown| (shown.key, shown.title, shown.body))
        .collect()
}

#[test]
fn the_app_sends_each_notice_once_and_none_while_it_shows() {
    let fixture = fixture();
    let (mut app, system) = launch(&fixture);
    // Noura looks once at launch: nothing that waited before notifies.
    assert!(app.send_orb_notices(false).is_empty());

    app.send_to_orb(MEETINGS, "Read it.").unwrap();
    let prompt = ai::tool_prompt(&mut app);
    // While a window you work in shows Waiting for you, nothing notifies.
    app.set_waiting_on_screen(vec![WaitingScope::In(MEETINGS.to_owned())]);
    assert!(app.send_orb_notices(true).is_empty());
    app.set_waiting_on_screen(Vec::new());
    // It was seen there, so it doesn't notify later either.
    assert!(app.send_orb_notices(false).is_empty());
    app.answer_ai_approval(&prompt, None).unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    // The next run asks with no window on it: one notification, with no
    // button, titled with the Orb's name.
    system.advance(std::time::Duration::from_secs(60));
    let sent = app.send_orb_notices(false);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].body, "Done. Read it.");
    app.send_to_orb(MEETINGS, "Read it again.").unwrap();
    let prompt = ai::tool_prompt(&mut app);
    let sent = app.send_orb_notices(false);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].title, "Meetings");
    assert_eq!(sent[0].body, "Wants to read Notes/Secret.md");
    assert!(
        system
            .notifier
            .shown()
            .iter()
            .all(|shown| shown.actions.is_empty())
    );
    assert!(app.send_orb_notices(false).is_empty(), "once");
    // Answered, its notification goes.
    let key = sent[0].key.clone();
    app.answer_ai_approval(&prompt, None).unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);
    app.send_orb_notices(false);
    assert!(shown(&system).iter().all(|(known, _, _)| *known != key));
}

#[test]
fn a_click_opens_the_item() {
    let fixture = fixture();
    let (mut app, system) = launch(&fixture);
    app.send_orb_notices(false);
    app.send_to_orb(MEETINGS, "Read it.").unwrap();
    let prompt = ai::tool_prompt(&mut app);
    let sent = app.send_orb_notices(false);
    assert_eq!(
        app.approval_sheet(),
        None,
        "an Orb's call waits for you to open it"
    );

    system.notifier.choose(&sent[0].key, None);
    let chosen = app.take_chosen_notice().expect("the click");
    assert!(matches!(chosen, NoticeTarget::Waiting(_)));
    app.open_notice(&chosen);
    // The approval sheet shows the call.
    assert_eq!(
        app.approval_sheet().map(|shown| shown.call),
        Some(prompt.call)
    );
    assert!(app.take_chosen_notice().is_none());
}
