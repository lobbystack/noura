//! An Orb's model and effort: the model and effort an Orb's file names
//! reach its provider's request, each provider takes the effort in its
//! own terms or not at all, the default Orb keeps its choice on this
//! device, and the models list each provider's own model first.

use crate::support;

use app_core::{AiEffort, AiEffortLevel, AiOrbChanges, App};
use local_core::AiReasoning;
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
};
use workspace_format::orb::DEFAULT_ORB_ID;

fn fixture() -> Fixture {
    let files = orbs::meetings(&[], &[], "2026-11-01T10:00:00Z");
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    Fixture::new(&files)
}

fn launch(fixture: &Fixture, provider: std::sync::Arc<dyn local_core::AiStreamer>) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_ai_client(provider);
    app
}

fn changes() -> AiOrbChanges {
    AiOrbChanges {
        title: None,
        instructions: None,
        avatar: None,
        color: None,
        provider: None,
        model: None,
        effort: None,
        tools: None,
        triggers: None,
    }
}

/// Point the Meetings Orb at `model` of `provider`, reasoning with
/// `effort`.
fn choose(app: &mut App, provider: &str, model: &str, effort: AiEffort) {
    let revision = orbs::orb(app, MEETINGS).revision;
    app.update_orb(
        MEETINGS,
        AiOrbChanges {
            provider: Some(provider.to_owned()),
            model: Some(model.to_owned()),
            effort: Some(Some(effort)),
            ..changes()
        },
        &revision,
    )
    .unwrap();
}

#[test]
fn an_orbs_model_and_effort_reach_its_providers_request() {
    let fixture = fixture();
    let provider = Scripted::new(|_| Reply::Text("Done.".to_owned()));
    let mut app = launch(&fixture, provider.clone());
    let claude = app
        .save_ai_provider(ai::provider(
            "Claude",
            "anthropic",
            "claude-sonnet-4-5",
            Some("sk-ant-test"),
        ))
        .unwrap();

    choose(&mut app, &claude, "claude-opus-5-5", AiEffort::High);
    app.send_to_orb(MEETINGS, "What's next?").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    let asked = provider.orb_requests();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].provider, claude);
    assert_eq!(asked[0].model, "claude-opus-5-5");
    assert_eq!(asked[0].reasoning, Some(AiReasoning::High));
    let file = String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap();
    assert_eq!(
        ai::frontmatter(&file, "model").as_deref(),
        Some("claude-opus-5-5")
    );
    assert_eq!(ai::frontmatter(&file, "effort").as_deref(), Some("high"));
    let listed = orbs::orb(&app, MEETINGS);
    assert_eq!(listed.model.as_deref(), Some("claude-opus-5-5"));
    assert_eq!(listed.effort, Some(AiEffort::High));

    // Clearing the effort leaves the model's own default.
    let revision = listed.revision;
    app.update_orb(
        MEETINGS,
        AiOrbChanges {
            effort: Some(None),
            ..changes()
        },
        &revision,
    )
    .unwrap();
    app.send_to_orb(MEETINGS, "And after that?").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);
    assert_eq!(provider.orb_requests()[1].reasoning, None);
    let file = String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap();
    assert_eq!(ai::frontmatter(&file, "effort").as_deref(), Some("null"));
}

#[test]
fn each_provider_takes_the_effort_in_its_own_terms() {
    let fixture = fixture();
    let provider = Scripted::new(|_| Reply::Text("Done.".to_owned()));
    let mut app = launch(&fixture, provider.clone());
    let mut save = |name: &str, kind: &str, model: &str| {
        app.save_ai_provider(ai::provider(name, kind, model, Some("test-key")))
            .unwrap()
    };
    let claude = save("Claude", "anthropic", "claude-sonnet-4-5");
    let openai = save("OpenAI", "openai", "gpt-4.1-mini");
    let gemini = save("Gemini", "gemini", "gemini-2.5-flash");
    let local = save("Local", "ollama", "llama3");
    let cases = [
        (
            &claude,
            "claude-opus-5-5",
            AiEffort::Medium,
            Some(AiReasoning::Medium),
        ),
        (
            &claude,
            "claude-haiku-5-5",
            AiEffort::Off,
            Some(AiReasoning::Zero),
        ),
        // Opus 5.5 can't turn its reasoning off, so it gets its lowest.
        (
            &claude,
            "claude-opus-5-5",
            AiEffort::Off,
            Some(AiReasoning::Low),
        ),
        (&openai, "gpt-5.1", AiEffort::Off, Some(AiReasoning::Zero)),
        (
            &openai,
            "gpt-5-mini",
            AiEffort::Off,
            Some(AiReasoning::Minimal),
        ),
        (&openai, "o4-mini", AiEffort::High, Some(AiReasoning::High)),
        (&openai, "gpt-4.1-mini", AiEffort::High, None),
        (
            &gemini,
            "gemini-3-pro",
            AiEffort::Low,
            Some(AiReasoning::Low),
        ),
        (&local, "llama3", AiEffort::High, None),
    ];

    for (index, (id, model, effort, expected)) in cases.into_iter().enumerate() {
        choose(&mut app, id, model, effort);
        app.send_to_orb(MEETINGS, &format!("Message {index}"))
            .unwrap();
        orbs::wait_for_runs(&mut app, MEETINGS, index + 1);
        let asked = provider.orb_requests();
        let last = asked.last().unwrap();
        assert_eq!(
            (last.provider.as_str(), last.model.as_str(), last.reasoning),
            (id.as_str(), model, expected),
            "{model} at {effort:?}"
        );
    }
}

#[test]
fn the_default_orb_keeps_its_model_and_effort_on_this_device() {
    let fixture = fixture();
    let mut app = launch(&fixture, FakeProvider::new());
    let claude = app
        .save_ai_provider(ai::provider(
            "Claude",
            "anthropic",
            "claude-sonnet-4-5",
            Some("sk-ant-test"),
        ))
        .unwrap();

    let changed = app
        .update_orb(
            DEFAULT_ORB_ID,
            AiOrbChanges {
                provider: Some(claude.clone()),
                model: Some("claude-sonnet-5-5".to_owned()),
                effort: Some(Some(AiEffort::Low)),
                ..changes()
            },
            "",
        )
        .unwrap();
    assert_eq!(changed.id, DEFAULT_ORB_ID);
    assert_eq!(changed.model.as_deref(), Some("claude-sonnet-5-5"));
    assert_eq!(changed.effort, Some(AiEffort::Low));
    // It has no file to rename.
    let refused = app.update_orb(
        DEFAULT_ORB_ID,
        AiOrbChanges {
            title: Some("Helper".to_owned()),
            ..changes()
        },
        "",
    );
    assert!(refused.is_err());
    drop(app);

    // The workspace holds none of it, and the next launch keeps it.
    assert!(!fixture.root.join("Orbs/Noura").exists());
    let app = launch(&fixture, FakeProvider::new());
    let default = app.orbs().unwrap().remove(0);
    assert_eq!(default.title, "Noura");
    assert_eq!(default.provider.as_deref(), Some(claude.as_str()));
    assert_eq!(default.model.as_deref(), Some("claude-sonnet-5-5"));
    assert_eq!(default.effort, Some(AiEffort::Low));
}

#[test]
fn the_models_list_each_providers_own_model_first() {
    let fixture = fixture();
    let mut app = launch(&fixture, FakeProvider::new());
    let claude = app
        .save_ai_provider(ai::provider(
            "Claude",
            "anthropic",
            "claude-opus-5-5",
            Some("sk-ant-test"),
        ))
        .unwrap();
    let local = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();

    let models = app.ai_models().unwrap();

    assert_eq!(
        (
            models[0].provider.as_str(),
            models[0].id.as_str(),
            models[0].name.as_str()
        ),
        (claude.as_str(), "claude-opus-5-5", "Claude Opus 5.5")
    );
    // Then the provider's other models that show, in the order Settings
    // lists them, and the next provider's.
    let listed: Vec<(&str, &str)> = models
        .iter()
        .map(|model| (model.provider.as_str(), model.id.as_str()))
        .collect();
    let settings = app.ai_provider_models(&claude);
    let mut expected: Vec<(&str, &str)> = settings
        .iter()
        .filter(|model| model.enabled)
        .map(|model| (claude.as_str(), model.id.as_str()))
        .collect();
    expected.push((local.as_str(), "llama3"));
    assert_eq!(listed, expected);
    assert_eq!(
        models[0].efforts,
        [AiEffort::Low, AiEffort::Medium, AiEffort::High]
    );
    assert_eq!(models[0].default_effort, Some(AiEffort::Medium));
    assert!(models.last().unwrap().efforts.is_empty());
    // The levels have those above High too, and leave out the local model.
    use AiEffortLevel::{ExtraHigh, High, Low, Max, Medium};
    let levels = app.ai_model_levels().unwrap();
    assert_eq!(levels[0].levels, [Low, Medium, High, ExtraHigh, Max]);
    assert_eq!(levels[0].default_level, Some(Medium));
    assert!(levels.iter().all(|model| model.provider == claude));
}

#[test]
fn saving_an_orb_keeps_a_level_above_high() {
    let fixture = fixture();
    let mut app = launch(&fixture, FakeProvider::new());
    for (level, line) in [
        (AiEffortLevel::ExtraHigh, "\neffort: xhigh\n"),
        (AiEffortLevel::Max, "\neffort: max\n"),
    ] {
        let revision = orbs::orb(&app, MEETINGS).revision;
        app.set_orb_level(MEETINGS, Some(level), &revision).unwrap();
        // One save leaves the effort out, the other sends back High, which
        // is how the first interface shows the levels above it.
        for (color, effort) in [("blue", None), ("green", Some(Some(AiEffort::High)))] {
            let revision = orbs::orb(&app, MEETINGS).revision;
            let changes = AiOrbChanges {
                color: Some(color.to_owned()),
                effort,
                ..changes()
            };
            app.update_orb(MEETINGS, changes, &revision).unwrap();
            let file = std::fs::read_to_string(fixture.root.join(MEETINGS_FILE)).unwrap();
            assert!(file.contains(line), "{file}");
            assert!(file.contains(&format!("\ncolor: {color}\n")), "{file}");
        }
    }
}

#[test]
fn a_model_a_chat_or_an_orb_uses_is_listed_while_its_provider_hides_it() {
    let fixture = fixture();
    let mut app = launch(&fixture, FakeProvider::new());
    let openai = app
        .save_ai_provider(ai::provider(
            "OpenAI",
            "openai",
            "gpt-6-luna",
            Some("sk-test"),
        ))
        .unwrap();
    let hidden: Vec<String> = app
        .ai_provider_models(&openai)
        .into_iter()
        .filter(|model| !model.enabled && model.id.starts_with("gpt-5"))
        .map(|model| model.id)
        .collect();
    let [for_chat, for_orb, ..] = hidden.as_slice() else {
        panic!("OpenAI starts with every GPT-5 model on: {hidden:?}");
    };
    let listed = |app: &App| -> Vec<String> {
        let models = app.ai_models().unwrap();
        models.into_iter().map(|model| model.id).collect()
    };
    let at_first = listed(&app);
    assert!(!at_first.contains(for_chat) && !at_first.contains(for_orb));

    let use_in_chat = |app: &mut App, model: &str| {
        let changes = AiOrbChanges {
            provider: Some(openai.clone()),
            model: Some(model.to_owned()),
            ..changes()
        };
        app.update_orb(DEFAULT_ORB_ID, changes, "").unwrap();
    };
    use_in_chat(&mut app, for_chat);
    choose(&mut app, &openai, for_orb, AiEffort::Low);
    let models = app.ai_models().unwrap();
    for id in [for_chat, for_orb] {
        let model = models.iter().find(|model| model.id == *id).unwrap();
        assert_ne!(model.name, *id, "it shows its name");
        assert!(!model.efforts.is_empty(), "{id} keeps its efforts");
    }
    assert_eq!(
        models.len(),
        at_first.len() + 2,
        "no other hidden one shows"
    );
    // Settings still says it's off.
    let settings = app.ai_provider_models(&openai);
    assert!(
        settings
            .iter()
            .any(|model| model.id == *for_chat && !model.enabled)
    );

    // Once nothing uses it, it's hidden again.
    use_in_chat(&mut app, "gpt-6-luna");
    assert!(!listed(&app).contains(for_chat));
}

/// Max reaches the file and the request. A plugin from before Noura had it
/// sees High, and sending that back keeps Max.
#[test]
fn an_orb_at_max_stays_there_through_an_older_plugin() {
    let fixture = fixture();
    let provider = Scripted::new(|_| Reply::Text("Done.".to_owned()));
    let mut app = launch(&fixture, provider.clone());
    let claude = app
        .save_ai_provider(ai::provider(
            "Claude",
            "anthropic",
            "claude-sonnet-5-6",
            Some("sk-ant-test"),
        ))
        .unwrap();
    for id in [MEETINGS, DEFAULT_ORB_ID] {
        let revision = orbs::orb(&app, id).revision;
        let set = app
            .set_orb_level(id, Some(AiEffortLevel::Max), &revision)
            .unwrap();
        assert_eq!(set.effort, Some(AiEffort::High));
        assert_eq!(app.orb_level(id).unwrap(), Some(AiEffortLevel::Max));

        let kept = app
            .update_orb(
                id,
                AiOrbChanges {
                    provider: Some(claude.clone()),
                    model: Some("claude-opus-5-6".to_owned()),
                    effort: Some(Some(AiEffort::High)),
                    ..changes()
                },
                &set.revision,
            )
            .unwrap();
        assert_eq!(app.orb_level(id).unwrap(), Some(AiEffortLevel::Max));
        if id == MEETINGS {
            let file = String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap();
            assert_eq!(ai::frontmatter(&file, "effort").as_deref(), Some("max"));
            app.send_to_orb(MEETINGS, "Think hard.").unwrap();
            orbs::wait_for_runs(&mut app, MEETINGS, 1);
            let asked = provider.orb_requests();
            assert_eq!(asked[0].reasoning, Some(AiReasoning::Max));
            // A stale revision writes nothing.
            let stale = app.set_orb_level(id, None, "0").unwrap_err();
            assert_eq!(stale.code, "revision_conflict");
        }
        // A lower one is a real choice.
        let revision = orbs::orb(&app, id).revision;
        assert_eq!(kept.revision, revision);
        app.update_orb(
            id,
            AiOrbChanges {
                effort: Some(Some(AiEffort::Low)),
                ..changes()
            },
            &revision,
        )
        .unwrap();
        assert_eq!(app.orb_level(id).unwrap(), Some(AiEffortLevel::Low));
    }
}
