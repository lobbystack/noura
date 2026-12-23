//! Phase B proactive Orb upgrades:
//! 1. Quiet `HEARTBEAT_OK` / `NO_REPLY` with `ackMaxChars` (300) and thread hygiene
//! 2. Empty `Heartbeat.md` 0-token skip, `active_hours`, and first-fire fix
//! 3. Pre-compaction memory flush (single non-looping turn)
//! 4. `watch <glob>` triggers, OS-keychain `env` bindings, and Daily Briefing starter

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use app_core::{AiOrbRunStatus, OrbTemplate};
use serde_json::json;

use crate::support::{
    FakeSystem, Fixture, ai,
    commands::{Fake, FakeNet, Script},
    orbs::{self, MEETINGS, MEMORY_FILE, Reply, Scripted},
};

fn fixture_with(files: &[(String, Vec<u8>)]) -> Fixture {
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    Fixture::new(&refs)
}

#[test]
fn quiet_ack_max_chars_hides_chatter_from_next_request() {
    let mut files = orbs::meetings(&[], &["schedule 30 8 * * 1-5"], "2026-11-16T06:00:00Z");
    files.push((
        "Orbs/Meetings/Heartbeat.md".to_owned(),
        b"- Check open follow-ups.\n".to_vec(),
    ));
    let fixture = fixture_with(&files);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    let provider = Scripted::new(|request| {
        let joined = request.messages.join("\n");
        if joined.contains("Check open follow-ups") {
            Reply::Text("HEARTBEAT_OK. Checked 3 notes, nothing new.".to_owned())
        } else {
            Reply::Text("Ready.".to_owned())
        }
    });
    app.set_ai_client(provider.clone());
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();

    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert!(runs[0].quiet, "short HEARTBEAT_OK reply counts as quiet");
    assert_eq!(runs[0].status_label, "Nothing new");

    // Next user turn must not carry the quiet heartbeat prompt/reply in history.
    app.send_to_orb(MEETINGS, "Hello.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);
    let second = &provider.requests()[1];
    let history = second.messages.join("\n");
    assert!(!history.contains("HEARTBEAT_OK"), "{history}");
    assert!(!history.contains("Check open follow-ups"), "{history}");
}

#[test]
fn empty_heartbeat_skips_llm_and_active_hours_gates_schedule() {
    // 1. Empty/headings-only Heartbeat.md -> 0 LLM calls.
    let mut files = orbs::meetings(&[], &["schedule 0 * * * *"], "2026-11-16T06:00:00Z");
    files.push((
        "Orbs/Meetings/Heartbeat.md".to_owned(),
        b"# Morning\n\n<!-- nothing yet -->\n".to_vec(),
    ));
    let empty_fixture = fixture_with(&files);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:05:00Z", "America/Toronto");
    let mut app = empty_fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    let provider = Scripted::new(|_| Reply::Text("Should not run".to_owned()));
    app.set_ai_client(provider.clone());
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.check_orbs();
    assert!(orbs::runs(&app, MEETINGS).is_empty());
    assert!(
        provider.requests().is_empty(),
        "empty Heartbeat.md skips LLM"
    );

    // 2. active_hours blocks outside the window and fires inside it.
    let mut files = orbs::meetings(
        &[],
        &["schedule 0 * * * * active_hours 08:00-12:00"],
        "2026-11-16T06:00:00Z",
    );
    files.push((
        "Orbs/Meetings/Heartbeat.md".to_owned(),
        b"- Check today's priorities.\n".to_vec(),
    ));
    let hours_fixture = fixture_with(&files);
    let system = FakeSystem::new();
    // 06:05 in Toronto (UTC-5 in Nov) -> outside 08:00-12:00.
    system.set_clock("2026-11-16T11:05:00Z", "America/Toronto");
    let mut app = hours_fixture.app_with(system.clone());
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    let provider = Scripted::new(|_| Reply::Text("HEARTBEAT_OK".to_owned()));
    app.set_ai_client(provider.clone());
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.check_orbs();
    assert!(orbs::runs(&app, MEETINGS).is_empty());
    assert!(provider.requests().is_empty());

    // 09:05 in Toronto -> inside 08:00-12:00.
    system.set_clock("2026-11-16T14:05:00Z", "America/Toronto");
    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
}

#[test]
fn new_orb_without_updated_timestamp_still_fires_on_schedule() {
    let orb_md = "---\nid: orb_01jd8x3k9q2m7v4c6b1n0p5r8t\ntype: orb\ntools: []\nreads: []\nwrites: []\nmemory: '[[Memory]]'\ntriggers:\n- schedule 0 * * * *\n---\nCheck hourly.\n";
    let fixture = Fixture::new(&[
        ("Orbs/Meetings/Meetings.md", orb_md.as_bytes()),
        (
            MEMORY_FILE,
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8m\ntype: note\n---\n",
        ),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:05:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    let provider = Scripted::new(|_| Reply::Text("HEARTBEAT_OK".to_owned()));
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();

    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded);
}

#[test]
fn pre_compaction_memory_flush_persists_once_without_looping() {
    let files = orbs::meetings(&["read", "edit", "write"], &[], "2026-11-01T10:00:00Z");
    let fixture = fixture_with(&files);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));

    let flushes = Arc::new(AtomicUsize::new(0));
    let flushes_cb = flushes.clone();
    let provider = Scripted::new(move |request| {
        let joined = request.messages.join("\n");
        if joined.contains("Pre-compaction memory flush") {
            flushes_cb.fetch_add(1, Ordering::SeqCst);
            Reply::Call(
                "edit".to_owned(),
                json!({
                    "path": MEMORY_FILE,
                    "edits": [{ "oldText": "- Ada owns the deck.", "newText": "- Ada owns the deck.\n- Release date is Friday." }]
                }),
            )
        } else if joined.contains("Write a concise summary")
            || joined.contains("CONTEXT CHECKPOINT")
        {
            Reply::Text("Summary of prior turns.".to_owned())
        } else {
            Reply::Text("Long reply ".repeat(400))
        }
    });
    app.set_ai_client(provider);
    let mut cfg = ai::provider("Local", "ollama", "llama3", None);
    cfg.context_window = Some(4_000);
    app.save_ai_provider(cfg).unwrap();

    // First turn fits within the window; its long reply pushes turn two into compaction.
    app.send_to_orb(MEETINGS, "Share the latest update.")
        .unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    app.send_to_orb(MEETINGS, "Summarize next steps.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);

    assert_eq!(
        flushes.load(Ordering::SeqCst),
        1,
        "flush must run exactly once before compaction"
    );
    let memory = String::from_utf8(fixture.read(MEMORY_FILE)).unwrap();
    assert!(memory.contains("Release date is Friday."), "{memory}");
}

#[test]
fn watch_trigger_matches_glob_and_debounces() {
    let files = orbs::meetings(&[], &["watch Inbox/**"], "2026-11-16T06:00:00Z");
    let fixture = fixture_with(&files);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    let provider = Scripted::new(|_| Reply::Text("Triaged.".to_owned()));
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();

    // Non-matching path and Orb's own folder fire nothing.
    app.note_watched_files(&[
        "Notes/Other.md".to_owned(),
        "Orbs/Meetings/Memory.md".to_owned(),
    ]);
    app.check_orbs();
    assert!(orbs::runs(&app, MEETINGS).is_empty());

    // Two saves in a row hold still once, so the matching path fires once.
    std::fs::create_dir_all(fixture.root.join("Inbox")).unwrap();
    std::fs::write(fixture.root.join("Inbox/Lead.md"), "Hello\n").unwrap();
    app.note_watched_files(&["Inbox/Lead.md".to_owned()]);
    app.check_orbs();
    std::fs::write(fixture.root.join("Inbox/Lead.md"), "Updated\n").unwrap();
    app.note_watched_files(&["Inbox/Lead.md".to_owned()]);
    app.check_orbs();
    assert!(
        orbs::runs(&app, MEETINGS).is_empty(),
        "it holds still first"
    );
    system.advance(std::time::Duration::from_secs(5));
    app.check_orbs();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].trigger.as_deref(), Some("watch Inbox/**"));
    system.advance(std::time::Duration::from_secs(5));
    app.check_orbs();
    assert_eq!(orbs::runs(&app, MEETINGS).len(), 1, "debounced");
}

#[test]
fn keychain_env_injects_only_into_child_process_and_daily_briefing_template() {
    let orb_md = "---\nid: orb_01jd8x3k9q2m7v4c6b1n0p5r8t\ntype: orb\ntools:\n- '*'\nreads: []\nwrites: []\nmemory: '[[Memory]]'\nenv:\n- DEMO_API_KEY\ncode: true\n---\nRun commands.\n";
    let fixture = Fixture::new(&[
        ("Orbs/Meetings/Meetings.md", orb_md.as_bytes()),
        (
            MEMORY_FILE,
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8m\ntype: note\n---\n",
        ),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));

    // Secret lives in OS keychain only; API returns booleans only.
    const SECRET: &str = "sk-super-secret-value-9911";
    app.set_orb_env_secret(MEETINGS, "DEMO_API_KEY", SECRET)
        .unwrap();
    assert_eq!(
        app.orb_env_configured(MEETINGS).unwrap(),
        vec![("DEMO_API_KEY".to_owned(), true)]
    );

    let fake = Fake::new(&system, |started| {
        let got = started
            .env
            .iter()
            .find(|(key, _)| key == "DEMO_API_KEY")
            .map(|(_, value)| value.as_str());
        assert_eq!(got, Some(SECRET), "secret injected into child env");
        Script::prints("ok", 0)
    });
    app.set_command_host(fake.host(orb_runtime::SandboxStatus::Sandboxed, &FakeNet::new("")));

    let provider = Scripted::new(|request| {
        assert!(
            !request.system.join("\n").contains(SECRET),
            "secret must never enter LLM prompt"
        );
        if orbs::has_result(request) {
            Reply::Text("Done.".to_owned())
        } else {
            Reply::Call("bash".to_owned(), json!({ "command": "echo ok" }))
        }
    });
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.send_to_orb(MEETINGS, "Run a tool.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    // Never persisted to any workspace file or run record.
    for (path, bytes) in crate::support::files_recursive(&fixture.root) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(SECRET), "secret leaked into {path}");
    }

    // Daily Briefing starter template creates a ready Orb with schedule + Heartbeat.md.
    let briefing = app
        .create_orb_with_template("Morning Brief", OrbTemplate::DailyBriefing)
        .unwrap();
    assert_eq!(briefing.state, app_core::AiOrbState::Idle);
    assert!(fixture.exists("Orbs/Morning Brief/Heartbeat.md"));
    let md = String::from_utf8(fixture.read("Orbs/Morning Brief/Morning Brief.md")).unwrap();
    assert!(md.contains("active_hours 07:00-12:00"), "{md}");
}
