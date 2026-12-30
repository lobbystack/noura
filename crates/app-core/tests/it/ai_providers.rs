//! Seam 1: AI providers in Settings. You add several, each with a kind
//! Noura's provider client supports, a model and an optional endpoint
//! that must use HTTPS unless it points at this computer. Their settings
//! stay in this device's app data, and their keys only in the credential
//! store: after a chat, no key is in the workspace, the index, the app
//! data or the logs, and the AI page never shows one.

use crate::support;

use app_core::AiProviderInput;
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
};

const KEY: &str = "sk-live-0123456789abcdef";

#[test]
fn you_add_several_providers_each_with_a_supported_kind_model_and_endpoint() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();

    let cloud = app
        .save_ai_provider(ai::provider("Cloud", "openai", "gpt-test", None))
        .unwrap();
    let local = app
        .save_ai_provider(AiProviderInput {
            endpoint: Some("http://localhost:11434/v1/".into()),
            ..ai::provider("Local", "ollama", "llama3", None)
        })
        .unwrap();
    let hosted = app
        .save_ai_provider(AiProviderInput {
            endpoint: Some("https://models.example.com/v1/".into()),
            ..ai::provider("Hosted", "anthropic", "claude-test", None)
        })
        .unwrap();
    let rows: Vec<(String, String, String, Option<String>)> = app
        .ai_providers()
        .into_iter()
        .map(|row| (row.id, row.kind, row.model, row.endpoint))
        .collect();
    assert_eq!(
        rows,
        [
            (cloud.clone(), "openai".into(), "gpt-test".into(), None),
            (
                local,
                "ollama".into(),
                "llama3".into(),
                Some("http://localhost:11434/v1/".into())
            ),
            (
                hosted,
                "anthropic".into(),
                "claude-test".into(),
                Some("https://models.example.com/v1/".into())
            ),
        ]
    );
    assert!(
        app.ai_provider_kinds()
            .iter()
            .any(|(kind, _)| *kind == "ollama")
    );

    // A kind the client doesn't support, and plain HTTP to another
    // computer, are refused, and nothing changes.
    let unknown = app
        .save_ai_provider(ai::provider("Odd", "not-a-provider", "m", None))
        .unwrap_err();
    assert_eq!(unknown.code, "provider_kind_invalid");
    let insecure = app
        .save_ai_provider(AiProviderInput {
            endpoint: Some("http://192.168.1.20:11434/".into()),
            ..ai::provider("Office", "ollama", "llama3", None)
        })
        .unwrap_err();
    assert_eq!(insecure.code, "endpoint_insecure");
    let changed = app
        .save_ai_provider(AiProviderInput {
            id: Some(cloud.clone()),
            endpoint: Some("http://api.example.com/v1/".into()),
            ..ai::provider("Cloud", "openai", "gpt-test", None)
        })
        .unwrap_err();
    assert_eq!(changed.code, "endpoint_insecure");
    assert_eq!(app.ai_providers().len(), 3);
    assert_eq!(app.ai_providers()[0].endpoint, None);

    // The settings live in this device's app data, outside the workspace.
    let settings =
        std::fs::read_to_string(fixture.app_data.path().join("ai/providers.json")).unwrap();
    assert!(settings.contains("gpt-test"));
    let workspace = fixture.snapshot();
    assert!(
        workspace.iter().all(|(_, bytes)| bytes
            .as_deref()
            .is_none_or(|bytes| !String::from_utf8_lossy(bytes).contains("gpt-test"))),
        "{workspace:?}"
    );

    // A relaunch reads them back.
    drop(app);
    let app = fixture.app();
    assert_eq!(app.ai_providers().len(), 3);

    // Removing one takes it out.
    let mut app = app;
    app.remove_ai_provider(&cloud).unwrap();
    assert_eq!(app.ai_providers().len(), 2);
}

/// Every file under `folder` that holds `secret`.
fn files_holding(folder: &std::path::Path, secret: &[u8], found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_holding(&path, secret, found);
        } else if std::fs::read(&path)
            .unwrap_or_default()
            .windows(secret.len())
            .any(|window| window == secret)
        {
            found.push(path);
        }
    }
}

#[test]
fn a_key_reaches_only_the_credential_store_and_the_provider() {
    // Every thread logs here, the app's own included.
    let log = support::logs::Capture::all();

    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let provider = FakeProvider::new();
    let Some(_plugin) = ai::with_ai(&mut app, &provider) else {
        return;
    };
    let id = app
        .save_ai_provider(ai::provider("Cloud", "openai", "gpt-test", Some(KEY)))
        .unwrap();
    support::settle(&mut app);
    assert!(app.ai_providers()[0].has_key);
    assert_eq!(system.credentials.secrets(), [KEY.to_owned()]);

    ai::send(&mut app, "Hello", &id);
    ai::wait_until(&mut app, "the request leaves", |_| {
        provider.requests().len() == 1
    });
    assert_eq!(provider.requests()[0].key.as_deref(), Some(KEY));
    provider.say(0, "Hi.");
    provider.fail(0);
    ai::wait_until(&mut app, "the answer ends", |app| {
        ai::buttons(app).is_empty()
    });

    // No plugin view shows it.
    let mut shown = ai::lines(&app);
    shown.extend(ai::chat_titles(&app));
    assert!(shown.iter().all(|line| !line.contains(KEY)), "{shown:?}");
    drop(app);

    let mut found = Vec::new();
    for folder in [fixture.app_data.path(), fixture.root.as_path()] {
        files_holding(folder, KEY.as_bytes(), &mut found);
    }
    assert_eq!(found, Vec::<std::path::PathBuf>::new());
    let log = String::from_utf8(log.bytes()).unwrap();
    assert!(!log.contains(KEY), "{log}");
    // Nor does what the provider answered when it failed.
    assert!(!log.contains("sk-raw-key"), "{log}");
    let mut found = Vec::new();
    for folder in [fixture.app_data.path(), fixture.root.as_path()] {
        files_holding(folder, b"sk-raw-key", &mut found);
    }
    assert_eq!(found, Vec::<std::path::PathBuf>::new());

    // Removing the key takes it out of the store.
    let mut app = fixture.app_with(system.clone());
    app.remove_ai_provider_key(&id).unwrap();
    assert!(system.credentials.secrets().is_empty());
    assert!(!app.ai_providers()[0].has_key);
}

#[test]
fn a_listed_provider_connects_with_only_its_key_and_gets_its_default_model() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());

    let choices = app.ai_provider_choices();
    let ids: Vec<&str> = choices.iter().map(|choice| choice.id).collect();
    let catalog: Vec<&str> = app_core::ai_provider_catalog()
        .iter()
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(ids, catalog);
    assert!(choices.iter().all(|choice| !choice.connected));
    let openai = choices.iter().find(|choice| choice.id == "openai").unwrap();
    assert_eq!(
        (openai.name, openai.kind, openai.endpoint, openai.featured),
        ("OpenAI", "openai", None, true)
    );

    assert!(app.connect_ai_provider("anthropic", "  ").is_err());
    let id = app.connect_ai_provider("anthropic", KEY).unwrap();

    let row = app
        .ai_providers()
        .into_iter()
        .find(|row| row.id == id)
        .unwrap();
    assert_eq!(
        (row.kind.as_str(), row.model.as_str(), row.name.as_str()),
        ("anthropic", "claude-sonnet-5-5", "Anthropic")
    );
    assert!(row.enabled && row.has_key && row.endpoint.is_none());
    assert_eq!(system.credentials.secrets(), [KEY.to_owned()]);
    let anthropic = |app: &app_core::App| {
        app.ai_provider_choices()
            .into_iter()
            .find(|choice| choice.id == "anthropic")
            .unwrap()
    };
    assert!(anthropic(&app).connected);
    assert_eq!(anthropic(&app).provider.as_deref(), Some(id.as_str()));

    // A new key replaces the old one and keeps the provider's settings.
    app.save_ai_provider(AiProviderInput {
        id: Some(id.clone()),
        context_window: Some(64_000),
        enabled: false,
        ..ai::provider("Mine", "anthropic", "claude-other", None)
    })
    .unwrap();
    app.connect_ai_provider("anthropic", "sk-second").unwrap();
    let row = app
        .ai_providers()
        .into_iter()
        .find(|row| row.id == id)
        .unwrap();
    assert_eq!(
        (row.name.as_str(), row.model.as_str()),
        ("Mine", "claude-other")
    );
    assert_eq!((row.enabled, row.context_window), (false, Some(64_000)));
    assert_eq!(system.credentials.secrets(), ["sk-second".to_owned()]);

    app.remove_ai_provider_key(&id).unwrap();
    assert!(!anthropic(&app).connected);
    assert!(system.credentials.secrets().is_empty());
    assert!(app.connect_ai_provider("ollama", KEY).is_err());
    assert!(app.connect_ai_provider("not-in-the-catalog", KEY).is_err());
}

/// The key goes to the provider first, and in only when it isn't refused.
#[test]
fn a_key_is_checked_before_it_counts_as_connected() {
    use app_core::{AiKeyState, AiKeyTryState, ai_client::AiKeyCheck};

    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let provider = FakeProvider::new();
    app.set_ai_client(provider.clone());
    let openai = |app: &app_core::App| {
        let mut choices = app.ai_provider_choices().into_iter();
        choices.find(|choice| choice.id == "openai").unwrap()
    };
    let state = |app: &app_core::App| app.ai_key_try().map(|tried| tried.state);

    app.try_ai_provider_key("openai", "sk-wrong").unwrap();
    assert_eq!(state(&app), Some(AiKeyTryState::Checking));
    assert!(!openai(&app).connected);
    *provider.key_check.lock().unwrap() = Some(AiKeyCheck::Refused);
    ai::wait_until(&mut app, "the provider refuses the key", |app| {
        state(app) == Some(AiKeyTryState::Refused)
    });
    assert!(!openai(&app).connected);
    assert!(system.credentials.secrets().is_empty());

    // Without a connection the key is kept, and says it wasn't checked,
    // also after a restart.
    *provider.key_check.lock().unwrap() = Some(AiKeyCheck::Unknown);
    app.try_ai_provider_key("openai", KEY).unwrap();
    ai::wait_until(&mut app, "the key is in", |app| state(app).is_none());
    assert_eq!(openai(&app).key_state, Some(AiKeyState::Unchecked));
    assert_eq!(system.credentials.secrets(), [KEY.to_owned()]);
    let again = fixture.app_with(system.clone());
    assert_eq!(openai(&again).key_state, Some(AiKeyState::Unchecked));
    drop(again);

    *provider.key_check.lock().unwrap() = Some(AiKeyCheck::Accepted);
    let id = openai(&app).provider.unwrap();
    app.check_ai_provider_key(&id);
    ai::wait_until(&mut app, "the check works", |app| {
        openai(app).key_state.is_none()
    });

    // A wrong new key leaves the one that works.
    *provider.key_check.lock().unwrap() = Some(AiKeyCheck::Refused);
    app.try_ai_provider_key("openai", "sk-wrong").unwrap();
    ai::wait_until(&mut app, "the provider refuses the key", |app| {
        state(app) == Some(AiKeyTryState::Refused)
    });
    assert_eq!(system.credentials.secrets(), [KEY.to_owned()]);
    assert!(openai(&app).connected && openai(&app).key_state.is_none());
}

/// A provider models.dev lists at an OpenAI-compatible address, such as
/// Neuralwatt, connects with only its key, and its requests go to that
/// address. A custom server at another address stays under Local or
/// custom.
#[test]
fn a_catalog_provider_at_its_own_address_connects_with_only_its_key() {
    const NEURALWATT: &str = "https://api.neuralwatt.com/v1/";
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());

    let custom = app
        .save_ai_provider(AiProviderInput {
            endpoint: Some("https://models.example.com/v1/".into()),
            ..ai::provider("Office", "openai", "office-model", Some("sk-office"))
        })
        .unwrap();
    let entry = app_core::ai_provider_catalog()
        .iter()
        .find(|entry| entry.id == "neuralwatt")
        .unwrap();
    let neuralwatt = |app: &app_core::App| {
        app.ai_provider_choices()
            .into_iter()
            .find(|choice| choice.id == "neuralwatt")
            .unwrap()
    };
    assert!(!neuralwatt(&app).connected && neuralwatt(&app).provider.is_none());
    assert!(!neuralwatt(&app).featured);

    let id = app.connect_ai_provider("neuralwatt", KEY).unwrap();
    let row = app
        .ai_providers()
        .into_iter()
        .find(|row| row.id == id)
        .unwrap();
    assert_eq!(
        (
            row.name.as_str(),
            row.kind.as_str(),
            row.endpoint.as_deref(),
            row.model.as_str(),
            row.context_window,
        ),
        (
            "Neuralwatt",
            "openai",
            Some(NEURALWATT),
            entry.model.as_str(),
            // Noura reads the window from the catalog for whichever model
            // the provider asks, so none is set.
            None,
        )
    );
    assert!(row.enabled && row.has_key);
    assert!(neuralwatt(&app).connected);
    assert_eq!(neuralwatt(&app).provider.as_deref(), Some(id.as_str()));

    // The custom server matches no catalog entry.
    let choices = app.ai_provider_choices();
    assert!(
        choices
            .iter()
            .all(|choice| choice.provider.as_deref() != Some(custom.as_str())),
        "{choices:?}"
    );

    // A new key keeps the address.
    app.connect_ai_provider("neuralwatt", "sk-second").unwrap();
    let row = app
        .ai_providers()
        .into_iter()
        .find(|row| row.id == id)
        .unwrap();
    assert_eq!(row.endpoint.as_deref(), Some(NEURALWATT));

    // Its requests go to that address.
    let provider = FakeProvider::new();
    let Some(_plugin) = ai::with_ai(&mut app, &provider) else {
        return;
    };
    ai::send(&mut app, "Hello", &id);
    ai::wait_until(&mut app, "the request leaves", |_| {
        provider.requests().len() == 1
    });
    let request = &provider.requests()[0];
    assert_eq!(
        (request.kind.as_str(), request.endpoint.as_deref()),
        ("openai", Some(NEURALWATT))
    );
    assert_eq!(request.key.as_deref(), Some("sk-second"));
    provider.say(0, "Hi.");
    provider.fail(0);
    ai::wait_until(&mut app, "the answer ends", |app| {
        ai::buttons(app).is_empty()
    });
}

/// The IDs of the models `provider` offers the plugins' model pickers.
fn picker_models(app: &app_core::App, provider: &str) -> Vec<String> {
    app.ai_models()
        .unwrap()
        .into_iter()
        .filter(|model| model.provider == provider)
        .map(|model| model.id)
        .collect()
}

/// A system whose clock stands at the day these tests were written, so
/// which models show at first doesn't change with time. The bundled
/// catalog is fixed too: refreshing it may change the lists below.
fn on_2026_12_02() -> std::sync::Arc<FakeSystem> {
    let system = FakeSystem::new();
    system.set_clock("2026-12-02T12:00:00Z", "UTC");
    system
}

/// A catalog provider lists every model the catalog has for it, its own
/// first and by the catalog's names. A model you show or hide stays that
/// way after a relaunch and a new key.
#[test]
fn a_catalog_providers_models_stay_as_you_chose() {
    let fixture = Fixture::new(&[]);
    let system = on_2026_12_02();
    let mut app = fixture.app_with(system.clone());
    let entry = app_core::ai_provider_catalog()
        .iter()
        .find(|entry| entry.id == "neuralwatt")
        .unwrap();

    let id = app.connect_ai_provider("neuralwatt", KEY).unwrap();
    let first = &app.ai_models().unwrap()[0];
    let own = entry.models.iter().find(|model| model.id == entry.model);
    assert_eq!((&first.id, &first.name), (&entry.model, &own.unwrap().name));

    // Settings lists every model, with whether it shows.
    let settings = app.ai_provider_models(&id);
    assert_eq!(settings.len(), entry.models.len());
    assert_eq!(settings[0].id, entry.model);
    assert!(settings[0].default && settings[1..].iter().all(|model| !model.default));
    let shown: Vec<&str> = settings
        .iter()
        .filter(|model| model.enabled)
        .map(|model| model.id.as_str())
        .collect();
    assert_eq!(shown, picker_models(&app, &id));
    assert!(app.ai_provider_models("not-a-provider").is_empty());
    let model = |app: &app_core::App, model: &str| {
        app.ai_provider_models(&id)
            .into_iter()
            .find(|listed| listed.id == model)
            .unwrap()
    };

    // A model you show is there, and one you hide goes, whatever showed
    // before.
    app.set_ai_model_enabled(&id, "gemma-4-31b", true).unwrap();
    app.set_ai_model_enabled(&id, "glm-5.3", false).unwrap();
    // Choosing twice changes nothing more.
    app.set_ai_model_enabled(&id, "glm-5.3", false).unwrap();
    let chosen = picker_models(&app, &id);
    assert!(chosen.contains(&"gemma-4-31b".to_owned()));
    assert!(!chosen.contains(&"glm-5.3".to_owned()));

    // A choice is kept even when the model already showed.
    app.set_ai_model_enabled(&id, "nw-small", true).unwrap();
    app.set_ai_model_enabled(&id, "nw-small", true).unwrap();
    let chosen = picker_models(&app, &id);
    assert!(chosen.contains(&"nw-small".to_owned()));
    let row = |app: &app_core::App| {
        app.ai_providers()
            .into_iter()
            .find(|row| row.id == id)
            .unwrap()
    };
    assert_eq!(row(&app).shown_models, ["gemma-4-31b", "nw-small"]);
    assert_eq!(row(&app).hidden_models, ["glm-5.3"]);

    // The provider's own model always shows, and a model it doesn't
    // offer can't be chosen.
    let own = app
        .set_ai_model_enabled(&id, &entry.model, false)
        .unwrap_err();
    assert_eq!(own.code, "model_required");
    for enabled in [true, false] {
        let unknown = app
            .set_ai_model_enabled(&id, "not-a-model", enabled)
            .unwrap_err();
        assert_eq!(unknown.code, "model_not_found");
    }
    let missing = app
        .set_ai_model_enabled("not-a-provider", "glm-5.3", false)
        .unwrap_err();
    assert_eq!(missing.code, "provider_not_found");

    // A relaunch keeps the choices.
    drop(app);
    let mut app = fixture.app_with(system.clone());
    assert_eq!(picker_models(&app, &id), chosen);

    // So does a new key.
    app.connect_ai_provider("neuralwatt", "sk-second").unwrap();
    assert_eq!(picker_models(&app, &id), chosen);
    assert_eq!(row(&app).hidden_models, ["glm-5.3"]);

    // Showing a hidden model moves it to the shown ones.
    app.set_ai_model_enabled(&id, "glm-5.3", true).unwrap();
    assert!(row(&app).hidden_models.is_empty());
    assert!(model(&app, "glm-5.3").enabled);

    // Making a hidden model the provider's own shows it.
    app.set_ai_model_enabled(&id, "gemma-4-31b", false).unwrap();
    app.save_ai_provider(AiProviderInput {
        id: Some(id.clone()),
        endpoint: row(&app).endpoint,
        ..ai::provider("Neuralwatt", "openai", "gemma-4-31b", None)
    })
    .unwrap();
    assert_eq!(picker_models(&app, &id)[0], "gemma-4-31b");
    assert!(row(&app).hidden_models.is_empty());
}

/// Turn all off leaves only the provider's own model showing, and Turn
/// all on shows every model, each with one call.
#[test]
fn a_providers_models_turn_off_and_on_together() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(on_2026_12_02());
    let id = app.connect_ai_provider("neuralwatt", KEY).unwrap();
    let every: Vec<String> = app
        .ai_provider_models(&id)
        .into_iter()
        .map(|model| model.id)
        .collect();
    assert!(every.len() > 1);
    let ids: Vec<&str> = every.iter().map(String::as_str).collect();

    app.set_ai_models_enabled(&id, &ids, false).unwrap();
    assert_eq!(picker_models(&app, &id), [every[0].clone()]);
    let models = app.ai_provider_models(&id);
    assert!(models[0].default && models[0].enabled);
    assert!(models[1..].iter().all(|model| !model.enabled));

    app.set_ai_models_enabled(&id, &ids, true).unwrap();
    assert_eq!(picker_models(&app, &id), every);

    let unknown = app
        .set_ai_models_enabled(&id, &["not-a-model"], false)
        .unwrap_err();
    assert_eq!(unknown.code, "model_not_found");
    assert_eq!(picker_models(&app, &id), every);
    let missing = app
        .set_ai_models_enabled("not-a-provider", &ids, false)
        .unwrap_err();
    assert_eq!(missing.code, "provider_not_found");
}

/// OpenRouter lists hundreds of models, and shows a short list of them
/// until you choose.
#[test]
fn a_large_catalog_provider_shows_a_short_list_at_first() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(on_2026_12_02());
    let id = app.connect_ai_provider("openrouter", KEY).unwrap();
    let every = app.ai_provider_models(&id).len();
    let shown = picker_models(&app, &id).len();
    assert!(every > 300, "{every}");
    // At most 28, and the provider's own model.
    assert!((10..=29).contains(&shown), "{shown} of {every}");
}

/// A provider without a catalog entry shows every model it offers: its
/// own, and an Anthropic one at another address also Anthropic's current
/// models.
#[test]
fn a_provider_outside_the_catalog_shows_every_model_it_offers() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(on_2026_12_02());
    let local = app
        .save_ai_provider(AiProviderInput {
            endpoint: Some("http://localhost:11434/v1/".into()),
            ..ai::provider("Local", "ollama", "llama3", None)
        })
        .unwrap();
    let proxy = app
        .save_ai_provider(AiProviderInput {
            endpoint: Some("https://claude.example.com/v1/".into()),
            ..ai::provider("Proxy", "anthropic", "claude-sonnet-5-5", None)
        })
        .unwrap();

    assert_eq!(picker_models(&app, &local), ["llama3"]);
    let models = app.ai_provider_models(&local);
    assert_eq!(models.len(), 1);
    assert!(models[0].enabled && models[0].default);
    assert_eq!(
        picker_models(&app, &proxy),
        [
            "claude-sonnet-5-5",
            "claude-fable-5-2",
            "claude-haiku-5-5",
            "claude-opus-5-6",
            "claude-sonnet-5-6"
        ]
    );
    app.set_ai_model_enabled(&proxy, "claude-fable-5-2", false)
        .unwrap();
    assert_eq!(picker_models(&app, &proxy).len(), 4);
}

/// Provider settings saved before you could choose models load, with the
/// models shown as Noura chooses.
#[test]
fn settings_saved_before_model_choices_load() {
    let fixture = Fixture::new(&[]);
    let folder = fixture.app_data.path().join("ai");
    std::fs::create_dir_all(&folder).unwrap();
    let entry = app_core::ai_provider_catalog()
        .iter()
        .find(|entry| entry.id == "neuralwatt")
        .unwrap();
    let saved = r#"[{"id":"neuralwatt","kind":"openai","displayName":"Neuralwatt","model":"MODEL","endpoint":"https://api.neuralwatt.com/v1/","enabled":true,"contextWindow":1048560}]"#;
    std::fs::write(
        folder.join("providers.json"),
        saved.replace("MODEL", &entry.model),
    )
    .unwrap();
    let app = fixture.app_with(on_2026_12_02());

    assert_eq!(app.ai_settings_problem(), None);
    let row = &app.ai_providers()[0];
    assert!(row.shown_models.is_empty() && row.hidden_models.is_empty());

    // They show what a new connection shows.
    let new = Fixture::new(&[]);
    let mut other = new.app_with(on_2026_12_02());
    let id = other.connect_ai_provider("neuralwatt", KEY).unwrap();
    assert_eq!(
        picker_models(&app, "neuralwatt"),
        picker_models(&other, &id)
    );
}

#[test]
fn lm_studio_saves_default_endpoint_discovers_models_and_persists_choices() {
    use app_core::{LM_STUDIO_DEFAULT_ENDPOINT, LM_STUDIO_KIND, LmStudioModelsStatus};

    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let provider = FakeProvider::new();
    *provider.listed_models.lock().unwrap() = Some(Ok(vec![
        "qwen2.5-7b-instruct".into(),
        "llama-3.2-3b-instruct".into(),
        "mistral-7b-instruct".into(),
    ]));
    app.set_ai_client(provider.clone());

    let kinds = app.ai_provider_kinds();
    let ollama_pos = kinds
        .iter()
        .position(|(kind, _)| *kind == "ollama")
        .unwrap();
    assert_eq!(kinds[ollama_pos + 1], (LM_STUDIO_KIND, "LM Studio"));

    // Probing with non-local plain HTTP fails without network I/O.
    app.fetch_lm_studio_models("http://192.168.1.20:1234", None);
    assert!(matches!(
        app.lm_studio_models().map(|state| state.status),
        Some(LmStudioModelsStatus::Failed(_))
    ));
    let insecure = app
        .save_ai_provider(AiProviderInput {
            endpoint: Some("http://192.168.1.20:1234".into()),
            ..ai::provider("LM Studio", LM_STUDIO_KIND, "qwen2.5-7b-instruct", None)
        })
        .unwrap_err();
    assert_eq!(insecure.code, "endpoint_insecure");

    // Probing localhost normalizes the endpoint and loads the models.
    app.fetch_lm_studio_models("http://localhost:1234", None);
    ai::wait_until(&mut app, "LM Studio models load", |app| {
        matches!(
            app.lm_studio_models().map(|state| state.status),
            Some(LmStudioModelsStatus::Loaded(_))
        )
    });
    let state = app.lm_studio_models().unwrap();
    assert_eq!(state.endpoint, LM_STUDIO_DEFAULT_ENDPOINT);
    assert_eq!(
        state.status,
        LmStudioModelsStatus::Loaded(vec![
            "qwen2.5-7b-instruct".into(),
            "llama-3.2-3b-instruct".into(),
            "mistral-7b-instruct".into(),
        ])
    );

    // Saving seeds discovered models immediately and normalizes the endpoint.
    let id = app
        .save_ai_provider(AiProviderInput {
            endpoint: Some("http://localhost:1234".into()),
            ..ai::provider("LM Studio", LM_STUDIO_KIND, "qwen2.5-7b-instruct", None)
        })
        .unwrap();
    let row = app
        .ai_providers()
        .into_iter()
        .find(|row| row.id == id)
        .unwrap();
    assert_eq!(row.kind, LM_STUDIO_KIND);
    assert_eq!(row.endpoint.as_deref(), Some(LM_STUDIO_DEFAULT_ENDPOINT));
    assert!(!row.has_key);

    let listed: Vec<String> = app
        .ai_provider_models(&id)
        .into_iter()
        .map(|model| model.id)
        .collect();
    assert_eq!(
        listed,
        [
            "qwen2.5-7b-instruct",
            "llama-3.2-3b-instruct",
            "mistral-7b-instruct"
        ]
    );
    assert_eq!(
        picker_models(&app, &id),
        [
            "qwen2.5-7b-instruct",
            "llama-3.2-3b-instruct",
            "mistral-7b-instruct"
        ]
    );

    // Hiding a discovered model removes it from Chat/Orbs pickers.
    app.set_ai_model_enabled(&id, "mistral-7b-instruct", false)
        .unwrap();
    assert_eq!(
        picker_models(&app, &id),
        ["qwen2.5-7b-instruct", "llama-3.2-3b-instruct"]
    );
}
