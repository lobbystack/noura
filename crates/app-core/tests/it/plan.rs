//! Plans are still recited when `Plan.md` exists beside a chat, even though
//! the `plan` tool is no longer injected into AI prompts.

use crate::support;
use std::sync::Arc;

use app_core::App;
use support::{
    FakeSystem, Fixture,
    ai::{self, Request},
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
};

fn fixture() -> Fixture {
    let file = orbs::orb_file(
        MEETINGS,
        "tools:\n- '*'\nwrites:\n- '*'\n",
        "You keep notes.\n",
        "2026-11-01T10:00:00Z",
    );
    Fixture::new(&[(MEETINGS_FILE, &file)])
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

fn last(request: &Request) -> &str {
    request.messages.last().map_or("", String::as_str)
}

#[test]
fn your_plan_file_reaches_the_next_request() {
    let fixture = fixture();
    let provider = Scripted::new(|_| Reply::Text("Done.".to_owned()));
    let mut app = launch(&fixture, provider.clone());
    app.send_to_orb(MEETINGS, "Add up the invoices.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    let first = provider.orb_requests().remove(0);
    assert!(!first.tools.iter().any(|tool| tool == "plan"));
    assert!(!last(&first).contains("<plan"));

    // A chat folder exists after the first run; writing Plan.md there makes
    // the next request recite it.
    let chat_file = ai::chat_files(&fixture.root)
        .into_iter()
        .map(|(path, _)| path)
        .find(|path| path.ends_with("/chat.md"))
        .expect("chat.md exists");
    let path = chat_file.replace("/chat.md", "/Plan.md");
    support::write(
        &fixture.root,
        &path,
        b"- [x] Find the invoices\n- [ ] Sum them\n",
    );
    app.send_to_orb(MEETINGS, "And now?").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);
    let requests = provider.orb_requests();
    assert_eq!(
        last(requests.last().unwrap()),
        format!("user: <plan path=\"{path}\">\n- [x] Find the invoices\n- [ ] Sum them\n</plan>")
    );
}
