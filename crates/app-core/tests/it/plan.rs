//! The plan (ticket 04): `noura__plan` rewrites `Plan.md` in the run's
//! chat folder, a Markdown checklist that every request of the chat's runs
//! recites as its last message. Noura reads the file for each request, so
//! your edit to it reaches the next one, and an Orb's thread and a plain
//! chat each keep their own.

use crate::support;
use std::sync::Arc;

use app_core::App;
use serde_json::json;

use support::{
    FakeSystem, Fixture,
    ai::{self, Request},
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
    plugins,
};

fn fixture() -> Fixture {
    let file = orbs::orb_file(
        MEETINGS,
        "tools:\n- noura__*\nwrites:\n- '*'\n",
        "You keep notes.\n",
        "2026-11-01T10:00:00Z",
    );
    Fixture::new(&[(MEETINGS_FILE, &file)])
}

/// A provider that writes a plan once per chat, named after whose chat it
/// is, then answers.
fn planning() -> Arc<Scripted> {
    Scripted::new(|request| {
        let planned = request
            .messages
            .iter()
            .any(|line| line.contains("noura__plan"));
        if planned {
            return Reply::Text("Done.".to_owned());
        }
        let first = if orbs::is_orb(request) {
            "Find the invoices"
        } else {
            "Pick a date"
        };
        Reply::Call(
            "noura__plan".to_owned(),
            json!({ "items": [
                { "text": first, "done": true },
                { "text": "Sum them", "done": false }
            ] }),
        )
    })
}

fn launch(fixture: &Fixture, provider: Arc<Scripted>) -> App {
    let mut app = fixture.app_with(FakeSystem::new());
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    app
}

/// The plan files under the workspace's chats, by path, with their text.
fn plans(fixture: &Fixture) -> Vec<(String, String)> {
    ai::chat_files(&fixture.root)
        .into_iter()
        .filter(|(path, _)| path.ends_with("/Plan.md"))
        .collect()
}

fn last(request: &Request) -> &str {
    request.messages.last().map_or("", String::as_str)
}

#[test]
fn the_plan_is_recited_last() {
    let fixture = fixture();
    let provider = planning();
    let mut app = launch(&fixture, provider.clone());
    app.send_to_orb(MEETINGS, "Add up the invoices.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    let plans = plans(&fixture);
    assert_eq!(plans.len(), 1, "{plans:?}");
    let (path, text) = &plans[0];
    assert_eq!(text, "- [x] Find the invoices\n- [ ] Sum them\n");
    let requests = provider.orb_requests();
    assert!(
        !last(&requests[0]).contains("<plan"),
        "no plan before the first one"
    );
    assert_eq!(
        last(&requests[1]),
        format!("user: <plan path=\"{path}\">\n- [x] Find the invoices\n- [ ] Sum them\n</plan>")
    );
    // The plan belongs to the chat: the run's activity log doesn't list it.
    let log = orbs::run_files(&fixture.root)
        .into_iter()
        .map(|(_, text)| text)
        .collect::<String>();
    assert!(!log.contains("Plan.md"), "{log}");
}

#[test]
fn your_edit_reaches_the_next_request() {
    let fixture = fixture();
    let provider = planning();
    let mut app = launch(&fixture, provider.clone());
    app.send_to_orb(MEETINGS, "Add up the invoices.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    let (path, _) = plans(&fixture).remove(0);

    // You tick an item and add one in the editor, or another app.
    support::write(
        &fixture.root,
        &path,
        b"- [x] Find the invoices\n- [x] Sum them\n- [ ] Send the total to Ada\n",
    );
    app.send_to_orb(MEETINGS, "And now?").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);
    let requests = provider.orb_requests();
    assert_eq!(
        last(requests.last().unwrap()),
        format!(
            "user: <plan path=\"{path}\">\n- [x] Find the invoices\n- [x] Sum them\n- [ ] Send \
             the total to Ada\n</plan>"
        )
    );

    // A plain chat keeps a plan of its own.
    let Some(folder) = ai::folder() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "chat");
    plugins::wait_until(&mut app, "the AI page shows", |app| {
        app.plugin_frame().page(ai::PAGE).cloned().is_some()
    });
    let provider_id = app.ai_providers()[0].id.clone();
    ai::new_chat(&mut app);
    ai::send(&mut app, "When do we plant?", &provider_id);
    plugins::wait_until(&mut app, "the plain chat plans", |_| {
        plans(&fixture).len() == 2
    });
    ai::wait_until(&mut app, "the plain chat answers", |_| {
        provider
            .requests()
            .iter()
            .filter(|request| !orbs::is_orb(request))
            .count()
            >= 2
    });
    let plain: Vec<Request> = provider
        .requests()
        .into_iter()
        .filter(|request| !orbs::is_orb(request))
        .collect();
    let recited = last(&plain[1]);
    assert!(recited.contains("- [x] Pick a date"), "{recited}");
    assert!(!recited.contains("invoices"), "{recited}");
    assert!(!recited.contains(&path), "{recited}");
}
