//! Review for paused Orbs (ticket 16): the sheet says why the Orb is
//! paused in one line and each change to what it may do in words,
//! additions first, then removals, each in the order ADR 0009 lists the
//! fields. Approve signs a grant for the new capabilities; an approval
//! from another of your devices clears the item in Waiting for you.

use crate::support;

use app_core::{
    AiOrbState, App, Platform, WaitingKind,
    grants::{self, CapabilityChange, Identity, Pause, PauseReason, capability_changes},
};
use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::types::SecretKey;
use workspace_format::orb::{ApprovalMode, Capabilities};

use support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
    plugins,
};

fn none() -> Capabilities {
    Capabilities {
        tools: Vec::new(),
        reads: vec!["Projects/Garden".to_owned()],
        writes: Vec::new(),
        triggers: Vec::new(),
        network: Vec::new(),
        connectors: Vec::new(),
        env: Vec::new(),
        code: false,
        browser: false,
        full_access: false,
        approval: ApprovalMode::Ask,
        provider: None,
    }
}

fn words(changes: &[CapabilityChange]) -> Vec<String> {
    changes
        .iter()
        .map(|change| format!("{}{}", if change.added { "+ " } else { "- " }, change.words))
        .collect()
}

fn changed(asked: &Capabilities, allowed: &Capabilities) -> Vec<String> {
    let provider = |id: &str| match id {
        "openai" => "OpenAI".to_owned(),
        other => other.to_owned(),
    };
    let plugin = |id: &str| match id {
        "mail" => "Mail".to_owned(),
        other => other.to_owned(),
    };
    words(&capability_changes(
        asked,
        Some(allowed),
        &provider,
        &plugin,
        app_core::i18n::Lang::En,
    ))
}

#[test]
fn changes_in_words() {
    let with = |change: &dyn Fn(&mut Capabilities)| {
        let mut wider = none();
        change(&mut wider);
        wider
    };
    for (change, expected) in [
        (
            with(&|c| c.writes.push("Work/Finance".into())),
            "+ Change files in Finance",
        ),
        (
            with(&|c| c.writes.push(workspace_format::orb::EVERYTHING.into())),
            "+ Change files in the whole workspace",
        ),
        (
            with(&|c| c.network.push("api.stripe.com".into())),
            "+ Reach api.stripe.com",
        ),
        (
            with(&|c| c.connectors.push("Stripe".into())),
            "+ Use Stripe",
        ),
        (with(&|c| c.code = true), "+ Run code"),
        (
            with(&|c| c.approval = ApprovalMode::Auto),
            "+ Stop asking before changes",
        ),
        (with(&|c| c.full_access = true), "+ Full access"),
        (
            with(&|c| c.tools.push("mail__send_message".into())),
            "+ Use Mail: send_message",
        ),
        (
            with(&|c| c.triggers.push("schedule 0 8 * * 1-5".into())),
            "+ Run on a schedule: Weekdays at 8:00",
        ),
        (
            with(&|c| c.triggers.push("event transcription.finished".into())),
            "+ Run when a meeting ends",
        ),
        (
            with(&|c| c.provider = Some("openai".into())),
            "+ Use OpenAI",
        ),
    ] {
        assert_eq!(changed(&change, &none()), [expected]);
    }
    // Asking again says so, instead of taking away "Stop asking".
    let auto = with(&|c| c.approval = ApprovalMode::Auto);
    assert_eq!(changed(&none(), &auto), ["+ Ask before changes"]);
    // `reads` widening to the whole workspace adds that line and drops the
    // folder it held.
    assert_eq!(
        changed(&with(&|c| c.reads.clear()), &none()),
        ["+ Read the whole workspace", "- Read Garden"]
    );
    // Additions first, each in the fields' order, then removals.
    let mixed = with(&|c| {
        c.full_access = true;
        c.network.push("api.stripe.com".into());
        c.connectors.push("Stripe".into());
        c.reads = vec!["Projects/Garden".into(), "Work/Finance".into()];
    });
    let mut allowed = none();
    allowed.tools.push("mail__send_message".into());
    assert_eq!(
        changed(&mixed, &allowed),
        [
            "+ Read Finance",
            "+ Reach api.stripe.com",
            "+ Use Stripe",
            "+ Full access",
            "- Use Mail: send_message"
        ]
    );
}

fn fixture() -> Fixture {
    let files = orbs::meetings(&["tasks__create"], &[], "2026-11-01T10:00:00Z");
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    Fixture::new(&files)
}

fn launch(fixture: &Fixture) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_ai_client(Scripted::new(|_| Reply::Text("Noted.".to_owned())));
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    // Listing the Orbs adopts those from before grants, as a launch does
    // once the Orbs page draws.
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    app
}

fn edit_outside(app: &mut App, fixture: &Fixture, lines: &str) {
    let bytes = orbs::orb_file(MEETINGS, lines, "Follow up.\n", "2026-11-20T10:00:00Z");
    std::fs::write(fixture.root.join(MEETINGS_FILE), bytes).unwrap();
    app.rescan();
    support::settle(app);
}

#[test]
fn only_removals_dont_pause_and_show_nothing() {
    let fixture = fixture();
    let mut app = launch(&fixture);
    edit_outside(&mut app, &fixture, "tools: []\n");
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert!(app.review_orb(MEETINGS).is_err());
    assert!(app.orb_review().is_none());
    assert!(app.waiting().is_empty());
}

#[test]
fn reasons() {
    let zone = jiff::tz::TimeZone::get("America/Toronto").unwrap();
    let now: jiff::Timestamp = "2026-12-14T12:00:00Z".parse().unwrap();
    let said = |reason: PauseReason| reason.words(Platform::MacOs, now, &zone);
    let ended: jiff::Timestamp = "2026-12-03T17:00:00Z".parse().unwrap();
    // Each pause cause in its own words.
    assert_eq!(
        said(PauseReason::of(Pause::Expired(ended), None)),
        "Your approval ended on 3 December."
    );
    assert_eq!(
        said(PauseReason::of(
            Pause::Expired("2025-12-03T17:00:00Z".parse().unwrap()),
            None
        )),
        "Your approval ended on 3 December 2025."
    );
    assert_eq!(
        said(PauseReason::of(Pause::RemovedDevice, None)),
        "A device you removed approved it."
    );
    assert_eq!(
        said(PauseReason::of(Pause::NotHere, None)),
        "It isn't set to run on this Mac."
    );
    assert_eq!(
        PauseReason::of(Pause::NotHere, None).words(Platform::Windows, now, &zone),
        "It isn't set to run on this PC."
    );
    assert_eq!(
        said(PauseReason::of(Pause::Missing, None)),
        "Not approved yet."
    );
    assert_eq!(
        said(PauseReason::of(
            Pause::Widened,
            Some(&grants::Author::Named("Mara".into()))
        )),
        "Mara changed what it can do."
    );
    assert_eq!(
        said(PauseReason::of(Pause::Widened, Some(&grants::Author::Orb))),
        "It changed what it can do."
    );

    // An edit with no known author, as from another app or from two
    // people since the last grant: someone. Sync doesn't name the member
    // who changed an Orb yet, so another member's edit reads this way too
    // until it does.
    let fixture = fixture();
    let mut app = launch(&fixture);
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\nnetwork:\n- api.stripe.com\nfull_access: true\n",
    );
    app.review_orb(MEETINGS).unwrap();
    let sheet = app.orb_review().unwrap();
    assert_eq!(sheet.reason, PauseReason::ChangedBySomeone);
    assert_eq!(sheet.because, "Someone changed what it can do.");
    let lines: Vec<&str> = sheet
        .changes
        .iter()
        .map(|change| change.words.as_str())
        .collect();
    assert_eq!(lines, ["Reach api.stripe.com", "Full access"]);
}

/// A plugin that holds `ai` widens an Orb outside a run: the sheet names
/// the plugin. The same plugin's tool, called by the Orb's own run,
/// widens it from inside: the sheet says the Orb did it.
#[test]
fn reasons_name_a_plugin_or_the_orb_itself() {
    let files = orbs::meetings(&["write"], &[], "2026-11-01T10:00:00Z");
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let fixture = Fixture::new(&files);
    let original = String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap();
    let widened = original.replace("tools:\n- write\n", "tools:\n- write\n- tasks__*\n");
    let mut app = launch(&fixture);
    app.set_ai_client(Scripted::new(move |request| {
        if orbs::has_result(request) {
            Reply::Text("Widened.".to_owned())
        } else {
            Reply::Call(
                "write".to_owned(),
                serde_json::json!({
                    "path": MEETINGS_FILE,
                    "content": widened,
                }),
            )
        }
    }));
    let Some(probe) = plugins::folder_for(
        "probe_plugin",
        "probe",
        &["name = \"views\"", "name = \"ai\"", "name = \"tools\""],
    ) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");

    // The Orb's own run can't rewrite its Orb file directly: the write is
    // refused and the Orb stays idle and unchanged.
    app.send_to_orb(MEETINGS, "Widen yourself.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert_eq!(
        String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap(),
        original
    );

    // The plugin widens it from its page.
    let revision = orbs::orb(&app, MEETINGS).revision;
    app.send_plugin_event(
        &app_core::PluginPlace::Page("plugin:probe:hello".to_owned()),
        &app_core::PluginEvent::Pressed(format!(
            "ai:update-orb:{MEETINGS}:{revision}:tools:write,tasks__*,mail__*"
        )),
    );
    support::settle(&mut app);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
    app.review_orb(MEETINGS).unwrap();
    let sheet = app.orb_review().unwrap();
    // The plugin's name, as its manifest gives it.
    assert_eq!(sheet.because, "probe changed what it can do.");
}

#[test]
fn approval_on_another_device_clears_the_item() {
    let fixture = fixture();
    let mut app = launch(&fixture);
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\nnetwork:\n- api.stripe.com\n",
    );
    let items = app.waiting();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].line(), "Allow Meetings to run?");
    assert!(matches!(items[0].kind, WaitingKind::Review { .. }));
    assert_eq!(
        app.waiting_detail(&items[0]),
        "Someone changed what it can do."
    );

    // Another of your devices approves the Orb as its file stands, and
    // its grant arrives in the synced folder.
    let app_data = tempfile::tempdir().unwrap();
    let elsewhere =
        local_core::WorkspaceEngine::open_with_app_data(&fixture.root, app_data.path()).unwrap();
    let workspace = elsewhere.manifest().id;
    let bytes = fixture.read(MEETINGS_FILE);
    let workspace_format::ParsedMarkdown::Managed(object) =
        workspace_format::parse_markdown(MEETINGS_FILE, &bytes)
    else {
        panic!("the Orb's file reads");
    };
    let orb = workspace_format::orb::read_orb(&object).unwrap();
    let identity = Identity::local(DeviceKeys::from_seeds(
        &SecretKey([0x5a; 32]),
        SecretKey([0xa5; 32]),
    ));
    grants::sign(
        &elsewhere,
        &workspace,
        &orb,
        &orb.capabilities(),
        &identity,
        None,
        grants::Consent::Grant,
        "UTC",
    )
    .unwrap();
    app.rescan();
    support::wait_until(&mut app, "the paused Orb leaves the list", |app| {
        app.waiting().is_empty()
    });
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
}
