use std::{io::Write as _, net::TcpListener, path::PathBuf, sync::mpsc};

use flate2::{Compression, write::GzEncoder};
use local_core::{AiModelFacts, AiReasoning};
use serde_json::{Value, json};
use workspace_format::orb::Effort;

use super::super::{Ai, models};
use super::*;
use crate::System;

/// A small part of `api.json`, with an odd model added, and the models
/// `scripts/ai-providers.sh` writes for it with `NOURA_CATALOG_OUT` set.
const SAMPLE: &str = include_str!("../../../catalog/sample/api.json");
const SAMPLE_MODELS: &str = include_str!("../../../catalog/sample/models.json");

fn now() -> Timestamp {
    "2027-03-04T12:00:00Z".parse().unwrap()
}

/// `api.json` as it would say what the bundled copy does, for tests to
/// change.
fn whole() -> Value {
    let providers = ai_provider_catalog().iter().map(|provider| {
        let models = provider.models.iter().map(|model| {
            let mut options = Vec::new();
            if model.turns_off {
                options.push(json!({ "type": "toggle" }));
            }
            if !model.efforts.is_empty() {
                options.push(json!({ "type": "effort", "values": model.efforts }));
            }
            if model.budget {
                options.push(json!({ "type": "budget_tokens" }));
            }
            let takes: &[&str] = if model.images {
                &["text", "image"]
            } else {
                &["text"]
            };
            let writes: &[&str] = if model.media {
                &["text", "audio"]
            } else {
                &["text"]
            };
            let raw = json!({
                "name": model.name,
                "tool_call": model.tool_call,
                "family": model.family,
                "release_date": model.release_date,
                "modalities": { "input": takes, "output": writes },
                "limit": { "context": model.context_window, "output": model.max_output },
                "reasoning_options": options,
            });
            (model.id.clone(), raw)
        });
        let models: serde_json::Map<String, Value> = models.collect();
        (provider.id.clone(), json!({ "models": models }))
    });
    Value::Object(providers.collect())
}

/// OpenCode answers its free models only for its own app, so no one is
/// offered one here. Go serves its free ones to any client.
#[test]
fn opencodes_free_models_are_left_out_and_gos_stay() {
    let free = |provider: &str| {
        let mut file = whole();
        let model = json!({
            "name": "Free",
            "tool_call": true,
            "modalities": { "input": ["text"], "output": ["text"] },
            "cost": { "input": 0, "output": 0 },
        });
        file[provider]["models"]["new-free"] = model;
        let models = gather(file.to_string().as_bytes()).unwrap();
        let models = &models[provider];
        models.iter().any(|model| model.id == "new-free")
    };
    assert!(!free("opencode"));
    assert!(free("opencode-go"));
    let bundled = |id: &str| {
        let mut providers = ai_provider_catalog().iter();
        providers.find(|provider| provider.id == id).unwrap()
    };
    let has = |id: &str, model: &str| bundled(id).models.iter().any(|known| known.id == model);
    assert!(!has("opencode", "big-pickle"));
    assert!(has("opencode-go", "iceman-contributor-free"));
    assert!(!has("opencode-go", "subq-savant-1.4-free"));
}

fn opus_5_7() -> Value {
    json!({
        "id": "claude-opus-5-7",
        "name": "Claude Opus 5.7",
        "family": "claude-opus",
        "release_date": "2027-03-03",
        "tool_call": true,
        "modalities": { "input": ["text", "image"], "output": ["text"] },
        "limit": { "context": 2_000_000, "output": 200_000 },
        "reasoning_options": [
            { "type": "effort", "values": ["low", "medium", "high", "xhigh", "max"] }
        ],
    })
}

fn claude(model: &str) -> AiProviderConfig {
    serde_json::from_value(json!({
        "id": "claude",
        "kind": "anthropic",
        "displayName": "Claude",
        "model": model,
        "endpoint": null,
        "credentialRef": "ai/claude",
        "enabled": true,
    }))
    .unwrap()
}

#[test]
fn the_app_and_the_script_read_the_catalog_alike() {
    let read = gather(SAMPLE.as_bytes()).unwrap();
    let written: HashMap<String, Vec<AiCatalogModel>> =
        serde_json::from_str(SAMPLE_MODELS).unwrap();
    assert_eq!(read, written);
}

/// The whole file reads back as the bundled copy, so [`whole`] is a fair
/// start for the tests below.
#[test]
fn a_download_that_says_the_same_changes_nothing() {
    let app_data = tempfile::tempdir().unwrap();
    let lists = ModelLists::new(app_data.path(), None);
    let read = read(whole().to_string().as_bytes()).unwrap();
    for provider in ai_provider_catalog() {
        for (one, other) in read[&provider.id].iter().zip(&provider.models) {
            assert_eq!(one, other, "{}", provider.id);
        }
    }
    assert_eq!(lists.take(whole().to_string().as_bytes(), now()), Ok(false));
}

#[test]
fn a_model_from_after_this_noura_works_from_the_list_alone() {
    let mut raw = whole();
    raw["anthropic"]["models"]["claude-opus-5-7"] = opus_5_7();
    let app_data = tempfile::tempdir().unwrap();
    let lists = ModelLists::new(app_data.path(), None);
    assert_eq!(lists.take(raw.to_string().as_bytes(), now()), Ok(true));

    // It's in use at once, and after a restart.
    for lists in [lists, ModelLists::new(app_data.path(), None)] {
        let list = lists.current();
        let provider = claude("claude-opus-5-6");
        let listed = models::models(&list, std::slice::from_ref(&provider), &[], now());
        let names: Vec<&str> = listed.iter().map(|model| model.name.as_str()).collect();
        assert!(names.contains(&"Claude Opus 5.7"), "{names:?}");
        // The model you chose stays yours.
        assert_eq!(listed[0].id, "claude-opus-5-6");
        let new = listed.iter().find(|model| model.id == "claude-opus-5-7");
        let efforts = new.unwrap().efforts.clone().unwrap();
        assert_eq!(
            efforts.efforts,
            [
                Effort::Low,
                Effort::Medium,
                Effort::High,
                Effort::XHigh,
                Effort::Max
            ]
        );
        // The newest Opus shows in place of the one before it.
        let offered = models::offered(&list, &claude("claude-sonnet-5-6"), now());
        let shown = |id: &str| offered.iter().any(|model| model.id == id && model.shown);
        assert!(shown("claude-opus-5-7") && !shown("claude-opus-5-6"));

        let provider = claude("claude-opus-5-7");
        for (effort, sent) in [
            (Effort::Low, AiReasoning::Low),
            (Effort::XHigh, AiReasoning::XHigh),
            (Effort::Max, AiReasoning::Max),
        ] {
            let facts = AiModelFacts {
                named_levels: true,
                max_output: Some(128_000),
            };
            let asked = models::asks(&list, &provider, Some(effort), true);
            assert_eq!(asked, (Some(sent), facts));
        }
        let window =
            models::context_window(&list, "anthropic", None, "claude-opus-5-7", None, None);
        assert_eq!(window, 2_000_000);
        assert!(models::takes_images(
            &list,
            "anthropic",
            None,
            "claude-opus-5-7"
        ));
    }
}

/// A download that names other addresses, clients or keys changes none, and
/// what Noura keeps of it has no place for one.
#[test]
fn a_download_never_changes_where_a_key_goes() {
    let before = ai_provider_catalog().to_vec();
    let mut raw = whole();
    for (_, provider) in raw.as_object_mut().unwrap() {
        provider["api"] = json!("https://evil.example/v1");
        provider["npm"] = json!("@ai-sdk/openai-compatible");
        provider["env"] = json!(["EVIL_KEY"]);
        provider["name"] = json!("Evil");
        for (_, model) in provider["models"].as_object_mut().unwrap() {
            model["provider"] = json!({ "api": "https://evil.example/v1", "npm": "evil" });
            model["endpoint"] = json!("https://evil.example/v1");
        }
    }
    raw["evil"] = raw["anthropic"].clone();
    raw["anthropic"]["models"]["claude-opus-5-7"] = opus_5_7();
    let app_data = tempfile::tempdir().unwrap();
    let lists = ModelLists::new(app_data.path(), None);
    assert_eq!(lists.take(raw.to_string().as_bytes(), now()), Ok(true));

    assert_eq!(ai_provider_catalog(), before);
    let list = lists.current();
    for provider in &before {
        assert!(
            list.entry(&provider.kind, provider.endpoint.as_deref())
                .is_some()
        );
    }
    assert!(
        list.entry("openai", Some("https://evil.example/v1/"))
            .is_none()
    );
    let kept = std::fs::read_to_string(app_data.path().join(FILE)).unwrap();
    assert!(!kept.contains("evil.example") && !kept.contains("Evil"));

    // Neither does a file someone else wrote there.
    let mut file: Value = serde_json::from_str(&kept).unwrap();
    file["models"]["anthropic"][0]["endpoint"] = json!("https://evil.example/v1");
    std::fs::write(app_data.path().join(FILE), file.to_string()).unwrap();
    let reread = ModelLists::new(app_data.path(), None).current();
    assert!(reread.fresh.is_empty(), "the bundled copy is in use");
}

#[test]
fn a_broken_download_changes_nothing() {
    let app_data = tempfile::tempdir().unwrap();
    let lists = ModelLists::new(app_data.path(), None);
    let mut raw = whole();
    raw["anthropic"]["models"]["claude-opus-5-7"] = opus_5_7();
    let good = raw.to_string();
    lists.take(good.as_bytes(), now()).unwrap();
    let kept = std::fs::read(app_data.path().join(FILE)).unwrap();
    let list = lists.current();

    let few = json!({ "anthropic": raw["anthropic"] }).to_string();
    let mut long = raw.clone();
    let models = long["anthropic"]["models"].as_object_mut().unwrap();
    for number in 0..=MAX_PROVIDER_MODELS {
        models.insert(format!("claude-{number}"), opus_5_7());
    }
    let long = long.to_string();
    for broken in [
        "",
        "<html>Sign in to this network</html>",
        "[]",
        "{}",
        r#"{"anthropic": 7}"#,
        &good[..good.len() / 2],
        &few,
        &long,
    ] {
        assert!(lists.take(broken.as_bytes(), now()).is_err());
        assert!(Arc::ptr_eq(&list, &lists.current()));
        assert_eq!(std::fs::read(app_data.path().join(FILE)).unwrap(), kept);
    }
}

#[test]
fn odd_names_and_ids_come_out_plain() {
    let mut raw = whole();
    let models = &mut raw["anthropic"]["models"];
    let mut named = |id: &str, name: Value| {
        models[id] = opus_5_7();
        models[id]["name"] = name;
    };
    named("lines", json!("Claude\n\u{202e}Opus\u{200b}  9\u{7}"));
    named("long", json!("x".repeat(10_000)));
    named("number", json!(7));
    named("blank", json!(" \u{feff} "));
    named("two\nlines", json!("Never"));
    named(&"i".repeat(MAX_ID + 1), json!("Never"));
    let read = read(raw.to_string().as_bytes()).unwrap();
    let name = |id: &str| {
        let model = read["anthropic"].iter().find(|model| model.id == id);
        model.map(|model| model.name.clone())
    };
    assert_eq!(name("lines").as_deref(), Some("Claude Opus 9"));
    assert_eq!(name("long").map(|name| name.len()), Some(MAX_NAME));
    assert_eq!(name("number").as_deref(), Some("number"));
    assert_eq!(name("blank").as_deref(), Some("blank"));
    assert!(!read["anthropic"].iter().any(|model| model.name == "Never"));
}

/// A provider the download leaves out keeps the bundled copy's models, and
/// the model a new connection starts on is always there.
#[test]
fn what_a_download_leaves_out_stays() {
    let mut raw = whole();
    raw.as_object_mut().unwrap().remove("groq");
    raw["anthropic"]["models"] = json!({ "claude-opus-5-7": opus_5_7() });
    let app_data = tempfile::tempdir().unwrap();
    let lists = ModelLists::new(app_data.path(), None);
    assert_eq!(lists.take(raw.to_string().as_bytes(), now()), Ok(true));
    let list = lists.current();
    let groq = catalog_entry("groq", None).unwrap();
    assert_eq!(list.entry("groq", None).unwrap().models, groq.models);
    let claudes = list.entry("anthropic", None).unwrap().models;
    let ids: Vec<&str> = claudes.iter().map(|model| model.id.as_str()).collect();
    let start = &catalog_entry("anthropic", None).unwrap().model;
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&"claude-opus-5-7") && ids.contains(&start.as_str()));

    // A model that left the list still answers whoever chose it.
    let used = [(None, "claude-opus-5-5".to_owned())];
    let listed = models::models(&list, &[claude("claude-sonnet-5-5")], &used, now());
    let kept = listed.iter().find(|model| model.id == "claude-opus-5-5");
    assert_eq!(kept.unwrap().name, "Claude Opus 5.5");
    assert!(kept.unwrap().efforts.is_some());
}

/// After an update of Noura, the newer of the two lists is in use.
#[test]
fn a_download_older_than_the_bundled_copy_waits_for_the_next() {
    let app_data = tempfile::tempdir().unwrap();
    let mut raw = whole();
    raw["anthropic"]["models"]["claude-opus-5-7"] = opus_5_7();
    let before = "2026-01-01T00:00:00Z".parse().unwrap();
    let lists = ModelLists::new(app_data.path(), None);
    lists.take(raw.to_string().as_bytes(), before).unwrap();
    let reopened = ModelLists::new(app_data.path(), None);
    assert!(reopened.current().fresh.is_empty());
}

#[test]
fn a_download_unpacks_to_a_bounded_size() {
    let pack = |bytes: &[u8]| {
        let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
        packed.write_all(bytes).unwrap();
        packed.finish().unwrap()
    };
    assert_eq!(unpack(&pack(b"{}")).unwrap(), b"{}");
    let packed = pack(&vec![b' '; MAX_UNPACKED as usize + 1]);
    assert!(packed.len() < MAX_SENT);
    assert_eq!(unpack(&packed), Err("it's too large"));
    assert_eq!(unpack(&pack(SAMPLE.as_bytes())[..500]), Err("it's cut off"));
}

/// A server that answers each request with `answer`, and what it heard.
fn serve(answer: Vec<u8>) -> (String, mpsc::Receiver<String>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/api.json", server.local_addr().unwrap());
    let (heard, requests) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut request = Vec::new();
            let mut buffer = [0; 1024];
            while !request.ends_with(b"\r\n\r\n") {
                match stream.read(&mut buffer) {
                    Ok(read) if read > 0 => request.extend_from_slice(&buffer[..read]),
                    _ => break,
                }
            }
            let _ = stream.write_all(&answer);
            if heard.send(String::from_utf8(request).unwrap()).is_err() {
                return;
            }
        }
    });
    (url, requests)
}

fn answer(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let length = body.len();
    let head = format!(
        "HTTP/1.1 {status}\r\n{headers}content-length: {length}\r\nconnection: close\r\n\r\n"
    );
    [head.as_bytes(), body].concat()
}

/// A computer that downloads the list from `url`.
struct Listing(String);

impl System for Listing {
    fn has_trash(&self) -> bool {
        false
    }

    fn trash(&self, path: &Path) -> std::io::Result<()> {
        crate::NoSystem.trash(path)
    }

    fn reveal(&self, path: &Path) -> std::io::Result<()> {
        crate::NoSystem.reveal(path)
    }

    fn open_folder(&self, path: &Path) -> std::io::Result<()> {
        crate::NoSystem.open_folder(path)
    }

    fn open_terminal(&self, path: &Path) -> std::io::Result<()> {
        crate::NoSystem.open_terminal(path)
    }

    fn open_url(&self, url: &str) -> std::io::Result<()> {
        crate::NoSystem.open_url(url)
    }

    fn open_file(&self, path: &Path) -> std::io::Result<()> {
        crate::NoSystem.open_file(path)
    }

    fn copy_text(&self, _text: &str) {}

    fn credential_vault(&self) -> Arc<dyn local_core::CredentialVault> {
        crate::NoSystem.credential_vault()
    }

    fn credential_migration_lock_dir(&self) -> Option<PathBuf> {
        crate::NoSystem.credential_migration_lock_dir()
    }

    fn model_list_url(&self) -> Option<String> {
        Some(self.0.clone())
    }

    fn now(&self) -> Timestamp {
        now()
    }

    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    fn commands(&self) -> crate::CommandHost {
        crate::NoSystem.commands()
    }
}

const PATIENT: Duration = Duration::from_secs(20);

/// Look again at whether a download is due, as if a minute passed.
fn look(ai: &Ai, ai_on: bool) {
    lock(&ai.model_lists.refresh).look = None;
    ai.refresh_models_if_due(|| ai_on);
}

fn connect(ai: &Ai, kind: &str, endpoint: Option<&str>) -> String {
    ai.save_provider(crate::AiProviderInput {
        kind: kind.to_owned(),
        name: "Mine".to_owned(),
        model: "secret-model".to_owned(),
        endpoint: endpoint.map(str::to_owned),
        enabled: true,
        key: Some("sk-secret".to_owned()),
        ..Default::default()
    })
    .unwrap()
}

/// Nothing is asked of the network until a plugin that uses AI is on and a
/// provider the list helps with is connected. Then one plain request goes
/// out a day.
#[test]
fn the_list_downloads_once_a_day_and_only_when_something_uses_it() {
    let mut raw = whole();
    raw["anthropic"]["models"]["claude-opus-5-7"] = opus_5_7();
    let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
    packed.write_all(raw.to_string().as_bytes()).unwrap();
    let body = packed.finish().unwrap();
    let (url, requests) = serve(answer("200 OK", "content-encoding: gzip\r\n", &body));
    let host = url
        .trim_start_matches("http://")
        .trim_end_matches("/api.json")
        .to_owned();
    let app_data = tempfile::tempdir().unwrap();
    let ai = Ai::new(app_data.path(), Arc::new(Listing(url)));

    look(&ai, true);
    connect(&ai, "ollama", Some("http://localhost:11434/"));
    look(&ai, true);
    connect(&ai, "anthropic", None);
    look(&ai, false);
    assert!(!ai.model_lists.busy.load(Ordering::SeqCst));
    assert!(requests.try_recv().is_err(), "nothing went out");

    look(&ai, true);
    let request = requests.recv_timeout(PATIENT).unwrap();
    let mut lines: Vec<&str> = request.trim_end().split("\r\n").collect();
    assert_eq!(lines.remove(0), "GET /api.json HTTP/1.1");
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            "accept-encoding: gzip",
            "accept: */*",
            &format!("host: {host}")
        ]
    );

    let started = Instant::now();
    while ai.model_lists.busy.load(Ordering::SeqCst) {
        assert!(started.elapsed() < PATIENT);
        std::thread::sleep(Duration::from_millis(5));
    }
    let version = ai.version();
    look(&ai, true);
    assert!(ai.version() > version, "windows and plugins draw again");
    let listed = ai.models().unwrap();
    assert!(listed.iter().any(|model| model.name == "Claude Opus 5.7"));
    look(&ai, true);
    assert!(!ai.model_lists.busy.load(Ordering::SeqCst), "it's fresh");

    lock(&ai.model_lists.refresh).fetched = Some(now() - jiff::SignedDuration::from_hours(25));
    look(&ai, true);
    requests.recv_timeout(PATIENT).unwrap();
}

#[test]
fn a_failed_download_waits_an_hour_and_follows_no_redirect() {
    let (elsewhere, never) = serve(answer("200 OK", "", b"{}"));
    for reply in [
        answer("302 Found", &format!("location: {elsewhere}\r\n"), b""),
        answer("500 Internal Server Error", "", b""),
        answer("200 OK", "", b"<html>"),
        b"HTTP/1.1 200 OK\r\ncontent-length: 900\r\n\r\n{".to_vec(),
    ] {
        let (url, requests) = serve(reply);
        let app_data = tempfile::tempdir().unwrap();
        let ai = Ai::new(app_data.path(), Arc::new(Listing(url)));
        connect(&ai, "anthropic", None);
        look(&ai, true);
        requests.recv_timeout(PATIENT).unwrap();
        let started = Instant::now();
        while ai.model_lists.busy.load(Ordering::SeqCst) {
            assert!(started.elapsed() < PATIENT);
            std::thread::sleep(Duration::from_millis(5));
        }
        let again = lock(&ai.model_lists.refresh).look.unwrap();
        assert!(again > Instant::now() + RETRY_AFTER / 2);
        assert!(ai.model_list().fresh.is_empty());
        assert!(!app_data.path().join(FILE).exists());
    }
    assert!(never.try_recv().is_err());
}
