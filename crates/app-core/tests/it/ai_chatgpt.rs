//! Continue with ChatGPT in the app, against a fake of OpenAI on this
//! computer: the browser opens on the sign-in, the ChatGPT provider
//! appears once you come back, a message on the AI page uses the plan,
//! the page says so, and sign-out ends the session. The tokens never
//! reach a file, a provider row or the page.

use crate::support;

use local_core::{
    chatgpt_fake::{CLIENT, EMAIL, FakeOpenAi},
    chatgpt_page::Page,
};
use support::{Call, FakeSystem, Fixture, ai, plugins};

/// The client this device's ChatGPT registration keeps, if any.
fn kept_client(fixture: &Fixture) -> Option<String> {
    let path = fixture.app_data.path().join("ai/chatgpt.json");
    let registration: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    registration["client_id"].as_str().map(str::to_owned)
}

/// Start a sign-in and wait for the browser to open on it.
fn start_sign_in(app: &mut app_core::App, system: &FakeSystem, issuer: &str) -> String {
    let before = system
        .calls()
        .into_iter()
        .filter(|call| matches!(call, Call::OpenUrl(url) if url.starts_with(issuer)))
        .count();
    app.sign_in_with_chatgpt();
    plugins::wait_until(app, "the browser opens", |_| {
        system
            .calls()
            .into_iter()
            .filter(|call| matches!(call, Call::OpenUrl(url) if url.starts_with(issuer)))
            .count()
            > before
    });
    system
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::OpenUrl(url) if url.starts_with(issuer) => Some(url),
            _ => None,
        })
        .next_back()
        .unwrap()
}

/// Every file under `folder`, as text.
fn files(folder: &std::path::Path) -> String {
    let mut all = String::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            all.push_str(&files(&path));
        } else {
            all.push_str(&String::from_utf8_lossy(
                &std::fs::read(&path).unwrap_or_default(),
            ));
        }
    }
    all
}

/// The sign-in address the browser opened, once it opened one.
fn opened(system: &FakeSystem, issuer: &str) -> Option<String> {
    system.calls().into_iter().find_map(|call| match call {
        Call::OpenUrl(url) if url.starts_with(issuer) => Some(url),
        _ => None,
    })
}

#[test]
fn continue_with_chatgpt_signs_in_and_a_message_uses_your_plan() {
    let fake = FakeOpenAi::start();
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.set_chatgpt_endpoints(fake.endpoints.clone());
    assert!(!app.chatgpt_status().signed_in);

    app.sign_in_with_chatgpt();
    let issuer = fake.endpoints.issuer.clone();
    plugins::wait_until(&mut app, "the browser opens", |_| {
        opened(&system, &issuer).is_some()
    });
    assert!(app.chatgpt_status().waiting);
    let url = opened(&system, &issuer).unwrap();
    let page = fake.browse(&url);
    assert_eq!(page.status, 200);
    // The browser hears it worked only once Noura kept the sign-in.
    assert!(
        page.body.contains(Page::SignedIn.heading()),
        "{}",
        page.body
    );
    assert!(
        app.ai_providers().iter().any(|row| row.id == "chatgpt"),
        "the provider is saved before the page says so"
    );
    plugins::wait_until(&mut app, "the sign-in finishes", |app| {
        let status = app.chatgpt_status();
        status.signed_in && !status.waiting
    });
    let status = app.chatgpt_status();
    assert!(!status.waiting);
    assert_eq!(status.problem, None);
    assert_eq!(status.email.as_deref(), Some(EMAIL));
    assert!(
        status.first_sign_in,
        "the first sign-in says Noura uses your plan"
    );
    let row = app
        .ai_providers()
        .into_iter()
        .find(|row| row.id == "chatgpt")
        .expect("the ChatGPT provider is set up");
    assert_eq!(row.kind, "chatgpt");
    // The plan's catalog has no gpt-6-luna, so its first model answers.
    assert_eq!(row.model, "gpt-6.2-sol");
    assert!(row.has_key && row.enabled);

    app.dismiss_chatgpt_notice();
    assert!(!app.chatgpt_status().first_sign_in);

    // A message on the AI page goes to the plan with its access token.
    let Some(folder) = ai::folder() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "chat");
    plugins::wait_until(&mut app, "the AI page shows", |app| {
        app.plugin_frame().page(ai::PAGE).cloned().is_some()
    });
    ai::open_panel(&mut app);
    ai::send(&mut app, "Hello", "chatgpt");
    ai::wait_until(&mut app, "the answer shows", |app| {
        ai::lines(app)
            .iter()
            .any(|line| line.contains("Adding it."))
    });
    assert!(
        ai::lines(&app)
            .iter()
            .any(|line| line.contains("Using ChatGPT plan") && line.contains("Manage usage")),
        "{:?}",
        ai::lines(&app)
    );
    let (authorization, body) = fake.state().responses[0].clone();
    assert_eq!(authorization, "Bearer access_1");
    assert_eq!(body["model"], "gpt-6.2-sol");
    assert_eq!(body["store"], false);

    // The tokens reach neither a file, a provider row nor the page.
    let everywhere = format!(
        "{}{}{:?}{:?}",
        files(fixture.app_data.path()),
        files(&fixture.root),
        app.ai_providers(),
        ai::lines(&app)
    );
    for secret in ["access_1", "refresh_1", "eyJ"] {
        assert!(!everywhere.contains(secret), "{secret} leaked");
    }

    app.sign_out_chatgpt();
    plugins::wait_until(&mut app, "the sign-out finishes", |app| {
        !app.chatgpt_status().signed_in
    });
    assert_eq!(app.chatgpt_status().problem, None);
    assert_eq!(fake.state().revoked.len(), 1);
    assert!(system.credentials.secrets().is_empty());
}

#[test]
fn declining_in_the_browser_says_so_and_sets_nothing_up() {
    let fake = FakeOpenAi::start();
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.set_chatgpt_endpoints(fake.endpoints.clone());
    app.sign_in_with_chatgpt();
    let issuer = fake.endpoints.issuer.clone();
    plugins::wait_until(&mut app, "the browser opens", |_| {
        opened(&system, &issuer).is_some()
    });
    fake.decline(&opened(&system, &issuer).unwrap());
    plugins::wait_until(&mut app, "the sign-in ends", |app| {
        !app.chatgpt_status().waiting
    });
    let status = app.chatgpt_status();
    assert!(!status.signed_in);
    assert_eq!(
        status.problem.as_deref(),
        Some("ChatGPT didn't share a plan, so sign in with ChatGPT Plus or Pro.")
    );
    assert!(app.ai_providers().is_empty());
}

/// OpenAI refuses a new registration's code once: the browser goes back
/// to OpenAI with the issued client and the sign-in finishes, with one
/// registration and its client kept.
#[test]
fn a_refused_code_still_signs_in_after_one_more_trip_to_openai() {
    let fake = FakeOpenAi::start();
    fake.state().refuse_codes = 1;
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.set_chatgpt_endpoints(fake.endpoints.clone());
    let url = start_sign_in(&mut app, &system, &fake.endpoints.issuer.clone());
    let page = fake.browse(&url);
    assert!(
        page.body.contains(Page::SignedIn.heading()),
        "{}",
        page.body
    );
    plugins::wait_until(&mut app, "the sign-in finishes", |app| {
        let status = app.chatgpt_status();
        status.signed_in && !status.waiting
    });
    assert_eq!(app.chatgpt_status().problem, None);
    assert_eq!(kept_client(&fixture).as_deref(), Some(CLIENT));
    let registrations = fake
        .state()
        .authorizations
        .iter()
        .filter(|asked| asked["client_id"] == "dynamic_agent_client")
        .count();
    assert_eq!(registrations, 1);
}

/// A sign-in whose code OpenAI keeps refusing fails in the browser and in
/// Settings, sets nothing up, and keeps the issued client: the next
/// sign-in reuses it rather than registering Noura again.
#[test]
fn a_failed_sign_in_keeps_its_client_for_the_next_one() {
    let fake = FakeOpenAi::start();
    fake.state().refuse_codes = 2;
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.set_chatgpt_endpoints(fake.endpoints.clone());
    let issuer = fake.endpoints.issuer.clone();
    let url = start_sign_in(&mut app, &system, &issuer);
    let page = fake.browse(&url);
    assert!(page.body.contains(Page::Failed.heading()), "{}", page.body);
    plugins::wait_until(&mut app, "the sign-in ends", |app| {
        !app.chatgpt_status().waiting
    });
    let status = app.chatgpt_status();
    assert!(!status.signed_in);
    assert_eq!(
        status.problem.as_deref(),
        Some("ChatGPT refused the sign-in, so check that you have ChatGPT Plus or Pro.")
    );
    assert!(app.ai_providers().iter().all(|row| row.id != "chatgpt"));
    assert_eq!(kept_client(&fixture).as_deref(), Some(CLIENT));

    let again = start_sign_in(&mut app, &system, &issuer);
    assert_eq!(local_core::chatgpt_fake::query(&again)["client_id"], CLIENT);
    assert!(fake.browse(&again).body.contains(Page::SignedIn.heading()));
    plugins::wait_until(&mut app, "the second sign-in finishes", |app| {
        app.chatgpt_status().signed_in
    });
}

/// A sign-in whose grant lacks the plan scope, as OpenAI returns for a
/// plan it doesn't share, says which plans work and sets nothing up.
#[test]
fn a_sign_in_without_the_plan_scope_names_the_plans_that_work() {
    let fake = FakeOpenAi::start();
    fake.state().scope = "openid profile email offline_access".into();
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.set_chatgpt_endpoints(fake.endpoints.clone());
    let url = start_sign_in(&mut app, &system, &fake.endpoints.issuer.clone());
    let page = fake.browse(&url);
    assert!(page.body.contains(Page::Failed.heading()), "{}", page.body);
    plugins::wait_until(&mut app, "the sign-in ends", |app| {
        !app.chatgpt_status().waiting
    });
    let status = app.chatgpt_status();
    assert!(!status.signed_in);
    assert_eq!(
        status.problem.as_deref(),
        Some(
            "This ChatGPT account can't share its plan, so sign in with Plus or Pro or use an API key."
        )
    );
    assert!(app.ai_providers().iter().all(|row| row.id != "chatgpt"));
}

#[test]
fn cancelling_a_sign_in_stops_waiting_for_the_browser() {
    let fake = FakeOpenAi::start();
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.set_chatgpt_endpoints(fake.endpoints.clone());
    app.sign_in_with_chatgpt();
    let issuer = fake.endpoints.issuer.clone();
    plugins::wait_until(&mut app, "the browser opens", |_| {
        opened(&system, &issuer).is_some()
    });
    app.cancel_chatgpt_sign_in();
    plugins::wait_until(&mut app, "the sign-in stops", |app| {
        !app.chatgpt_status().waiting
    });
    let status = app.chatgpt_status();
    assert!(!status.signed_in);
    assert_eq!(status.problem, None);
}
