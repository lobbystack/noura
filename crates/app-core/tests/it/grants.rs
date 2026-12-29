//! Device-signed grants for Orbs (ADR 0009). Your device signs a grant,
//! without asking, when you create an Orb or change what it may do, and
//! once for the Orbs a workspace held before grants. An Orb runs while its
//! file asks for no more than a grant from your account allows. It waits
//! for review, and runs nothing, when the file asks for more and none of
//! your devices signed for that, when the grant comes from another account
//! or a device you removed, ran out, names other devices, was revoked or
//! was replaced by an older copy, or when there is none. Narrowing an Orb,
//! or editing its instructions, never pauses it, whoever does it. Review
//! then Approve signs a grant for what the file asks, and Noura never writes
//! the Orb's file to pause it. local-core's `grants` tests show that
//! nothing but the kernel writes grants.

use crate::support;
use crate::sync_support;
use std::sync::Arc;

use app_core::{
    AiOrbChanges, AiOrbState, App,
    grants::{self, Card, Consent, Identity, Mark, Pause},
};
use local_core::ConsentFile;
use sync_key_envelope::v2::DeviceKeys;
use sync_protocol::types::SecretKey;
use workspace_format::{
    ParsedMarkdown,
    grants::{
        Account, DeviceId, Digest, Executors, GRANTS_FOLDER, Record, Scope, SignedRecord, Subject,
        grant_folder, grant_path,
    },
    orb::{Capabilities, Orb},
};

use support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
    plugins,
};

const WORKSPACE: &str = "workspace_01jd8x3k9q2m7v4c6b1n0p5r8a";
const ACCOUNT: [u8; 16] = [0xa1; 16];
const OTHER_ACCOUNT: [u8; 16] = [0xb2; 16];

fn keys(seed: u8) -> DeviceKeys {
    DeviceKeys::from_seeds(&SecretKey([seed; 32]), SecretKey([!seed; 32]))
}

fn device(keys: &DeviceKeys) -> DeviceId {
    DeviceId(keys.device().0)
}

fn card(keys: &DeviceKeys, active: bool) -> Card {
    Card {
        device: device(keys),
        public_key: keys.signing().public().0.to_vec(),
        active,
    }
}

/// The Orb a file with these frontmatter `lines` holds.
fn orb(lines: &str) -> Orb {
    let bytes = orbs::orb_file(MEETINGS, lines, "Follow up.\n", "2026-11-01T10:00:00Z");
    match workspace_format::parse_markdown(MEETINGS_FILE, &bytes) {
        ParsedMarkdown::Managed(object) => workspace_format::orb::read_orb(&object).unwrap(),
        other => panic!("{other:?}"),
    }
}

/// A record of `orb` that `signer` signed for `account`.
struct Signing<'a> {
    signer: &'a DeviceKeys,
    account: Account,
    allows: Capabilities,
    scope: Scope,
    executors: Executors,
    seq: u64,
}

impl Signing<'_> {
    fn file(self, orb: &Orb, workspace: &str) -> ConsentFile {
        let record = Record {
            workspace: workspace.to_owned(),
            subject: Subject::Orb {
                orb: orb.id.clone(),
                capabilities: Digest(self.allows.hash()),
                allows: self.allows,
                executors: self.executors,
                time_zone: "UTC".to_owned(),
            },
            scope: self.scope,
            account: self.account,
            seq: self.seq,
            signer: device(self.signer),
        };
        let signature = workspace_format::grants::Signature {
            scheme: workspace_format::grants::SignatureScheme::Ed25519,
            bytes: self
                .signer
                .signing()
                .sign(&record.signed_bytes())
                .0
                .to_vec(),
        };
        let relative_path = grant_path(&orb.id, record.seq, &record.signer);
        ConsentFile {
            relative_path,
            bytes: SignedRecord { record, signature }.to_bytes(),
        }
    }
}

fn signing<'a>(signer: &'a DeviceKeys, orb: &Orb, seq: u64) -> Signing<'a> {
    Signing {
        signer,
        account: Account::Synced(ACCOUNT),
        allows: orb.capabilities(),
        scope: Scope::Always,
        executors: Executors::Any,
        seq,
    }
}

fn now() -> jiff::Timestamp {
    "2026-12-12T12:00:00Z".parse().unwrap()
}

fn judge(
    files: &[ConsentFile],
    orb: &Orb,
    identity: &Identity,
    mark: Option<Mark>,
) -> grants::Verdict {
    grants::judge(files, orb, &[WORKSPACE.to_owned()], identity, mark, now())
}

/// This device, `desktop`, and the laptop of the same account.
fn own_devices() -> (DeviceKeys, DeviceKeys, Identity) {
    let laptop = keys(1);
    let desktop = keys(2);
    let identity = Identity::with_cards(
        Account::Synced(ACCOUNT),
        desktop.clone(),
        vec![card(&laptop, true), card(&desktop, true)],
    );
    (laptop, desktop, identity)
}

const TOOLS: &str = "tools:\n- tasks__create\ntriggers:\n- event transcription.finished\n";

#[test]
fn pauses() {
    let (laptop, _, identity) = own_devices();
    let granted = orb(TOOLS);
    let grant = signing(&laptop, &granted, 1).file(&granted, WORKSPACE);
    assert!(judge(std::slice::from_ref(&grant), &granted, &identity, None).is_ok());

    // An edited capability field: one more tool than the grant allows.
    let widened = orb(&format!("{TOOLS}network:\n- api.github.com\n"));
    assert_eq!(
        judge(std::slice::from_ref(&grant), &widened, &identity, None),
        Err(Pause::Widened)
    );

    // Full access turned on by another member, or by the Orb itself.
    let full = orb(&format!("{TOOLS}full_access: true\n"));
    assert_eq!(
        judge(std::slice::from_ref(&grant), &full, &identity, None),
        Err(Pause::Widened)
    );

    // A grant from another account's device.
    let stranger = keys(9);
    let foreign = Signing {
        account: Account::Synced(OTHER_ACCOUNT),
        ..signing(&stranger, &granted, 1)
    }
    .file(&granted, WORKSPACE);
    assert_eq!(
        judge(&[foreign], &granted, &identity, None),
        Err(Pause::OtherAccount)
    );

    // A grant from a device your account removed.
    let removed = Identity::with_cards(
        Account::Synced(ACCOUNT),
        keys(2),
        vec![card(&laptop, false), card(&keys(2), true)],
    );
    assert_eq!(
        judge(std::slice::from_ref(&grant), &granted, &removed, None),
        Err(Pause::RemovedDevice)
    );

    // A grant whose `until` passed.
    let expired = Signing {
        scope: Scope::Until("2026-12-01T00:00:00Z".parse().unwrap()),
        ..signing(&laptop, &granted, 1)
    }
    .file(&granted, WORKSPACE);
    assert_eq!(
        judge(&[expired], &granted, &identity, None),
        Err(Pause::Expired("2026-12-01T00:00:00Z".parse().unwrap()))
    );

    // A grant for other devices than this one.
    let elsewhere = Signing {
        executors: Executors::Devices(vec![device(&laptop)]),
        ..signing(&laptop, &granted, 1)
    }
    .file(&granted, WORKSPACE);
    assert_eq!(
        judge(&[elsewhere], &granted, &identity, None),
        Err(Pause::NotHere)
    );

    // A grant at or below a revocation's seq.
    let revoked = Signing {
        scope: Scope::Revoked,
        ..signing(&laptop, &granted, 2)
    }
    .file(&granted, WORKSPACE);
    assert_eq!(
        judge(&[grant.clone(), revoked], &granted, &identity, None),
        Err(Pause::Revoked)
    );

    // A restored older grant file, once a later one counted here.
    let later = signing(&laptop, &granted, 2).file(&granted, WORKSPACE);
    let mark = judge(std::slice::from_ref(&later), &granted, &identity, None).unwrap();
    assert_eq!(
        judge(
            std::slice::from_ref(&grant),
            &granted,
            &identity,
            Some(mark)
        ),
        Err(Pause::Older)
    );

    // A missing grant.
    assert_eq!(judge(&[], &granted, &identity, None), Err(Pause::Missing));

    // A grant with a byte changed after signing.
    let mut tampered = grant.clone();
    let text = String::from_utf8(tampered.bytes).unwrap();
    tampered.bytes = text
        .replace("time_zone: UTC", "time_zone: GMT")
        .into_bytes();
    assert_eq!(
        judge(&[tampered], &granted, &identity, None),
        Err(Pause::BadSignature)
    );
}

#[test]
fn a_narrower_file_fits_within_its_grant() {
    let (laptop, _, identity) = own_devices();
    let granted = orb(&format!("{TOOLS}code: true\nbrowser: true\n"));
    let grant = signing(&laptop, &granted, 1).file(&granted, WORKSPACE);
    for narrower in [
        "tools: []\n",
        "tools:\n- tasks__create\napproval: ask\n",
        "tools:\n- tasks__create\ncode: true\n",
        "triggers:\n- event transcription.finished\nreads:\n- '[[Acme]]'\n",
    ] {
        assert!(
            judge(
                std::slice::from_ref(&grant),
                &orb(narrower),
                &identity,
                None
            )
            .is_ok(),
            "{narrower}"
        );
    }
}

#[test]
fn a_local_key_becomes_the_card_key() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let server = sync_support::Server::start().await;
        let secrets = Arc::new(sync_support::MemorySecrets::default());
        // Before sync, this device signs with a key it keeps.
        let local = grants::local_or_new_keys(&*secrets).unwrap();
        let before = Identity::local(local.clone());
        let granted = orb(TOOLS);
        let grant = Signing {
            account: Account::Local,
            ..signing(&local, &granted, 1)
        }
        .file(&granted, WORKSPACE);
        assert!(judge(std::slice::from_ref(&grant), &granted, &before, None).is_ok());
        // Another computer's local grant doesn't count here.
        assert_eq!(
            judge(
                std::slice::from_ref(&grant),
                &granted,
                &Identity::local(keys(7)),
                None
            ),
            Err(Pause::OtherAccount)
        );

        let account = server.person("ana@example.com").await;
        let signed_in = server.sign_in(account, &server.base).await;
        let credentials = match app_core::sync::device::join(&signed_in, &*secrets)
            .await
            .expect("enrolled")
        {
            app_core::sync::device::Joined::First(credentials) => credentials,
            _ => panic!("the first device starts the chain"),
        };
        // The card uses the same key, and the grant still counts.
        assert_eq!(credentials.keys.device(), local.device());
        let heads = tempfile::tempdir().unwrap();
        let after = Identity::synced(account, credentials.keys.clone(), heads.path(), &*secrets);
        assert!(judge(std::slice::from_ref(&grant), &granted, &after, None).is_ok());
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_devices_of_one_account_both_honour_one_grant_after_sync() {
    let sync_support::Pair {
        server: _server,
        proxy: _proxy,
        laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = sync_support::pair().await;
    let bytes = orbs::orb_file(MEETINGS, TOOLS, "Follow up.\n", "2026-11-01T10:00:00Z");
    a.write(MEETINGS_FILE, &bytes);
    let granted = orb(TOOLS);
    // Each copy keeps its own local ID, so a grant names the sync
    // workspace.
    let workspace = sync_a.workspace().to_hex();
    let on_laptop = Identity::synced(
        laptop.credentials.account,
        laptop.credentials.keys.clone(),
        laptop.state.path(),
        &*laptop.secrets,
    );
    grants::sign(
        &a.engine,
        &workspace,
        &granted,
        &granted.capabilities(),
        &on_laptop,
        None,
        Consent::Grant,
        "UTC",
    )
    .unwrap();
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");

    let on_desktop = Identity::synced(
        desktop.credentials.account,
        desktop.credentials.keys.clone(),
        desktop.state.path(),
        &*desktop.secrets,
    );
    for (engine, identity) in [(&a.engine, &on_laptop), (&b.engine, &on_desktop)] {
        let files = engine
            .read_consent_records(&grant_folder(MEETINGS))
            .unwrap();
        assert_eq!(files.len(), 1);
        assert!(
            grants::judge(
                &files,
                &granted,
                std::slice::from_ref(&workspace),
                identity,
                None,
                now()
            )
            .is_ok(),
            "{identity:?}"
        );
    }
    // The grants folder syncs, and the rest of `.noura` doesn't.
    assert!(b.path(GRANTS_FOLDER).is_dir());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reader_that_refuses_a_grant_path_keeps_syncing_everything_else() {
    let sync_support::Pair {
        server: _server,
        proxy: _proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = sync_support::pair().await;
    // Noura 0.4.8 refuses `.noura/grants/...` exactly as this build refuses
    // `.noura/leases/...`, which no rule takes yet.
    let rid = sync_b
        .sign_file_at_any_path(&format!(".noura/leases/{MEETINGS}/1.yaml"), b"lease\n")
        .expect("signed");
    b.write("After.md", b"# After\n");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a
        .round(&mut service, 0)
        .await
        .expect("the record doesn't stop the round");
    assert_eq!(a.files()["After.md"], b"# After\n");
    assert_eq!(sync_a.unreadable()[0].0, rid);
}

// The app: grants you never see.

fn fixture_with(files: &[(String, Vec<u8>)]) -> Fixture {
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
    app
}

/// The grant files of the Orb `id` on disk.
fn grant_files(fixture: &Fixture, id: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(fixture.root.join(grant_folder(id)))
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Write the Orb's file as another app or another member would, and let
/// the app see it.
fn edit_outside(app: &mut App, fixture: &Fixture, lines: &str, body: &str) {
    let bytes = orbs::orb_file(MEETINGS, lines, body, "2026-11-20T10:00:00Z");
    std::fs::write(fixture.root.join(MEETINGS_FILE), bytes).unwrap();
    app.rescan();
    support::settle(app);
}

fn no_changes() -> AiOrbChanges {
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

#[test]
fn a_new_orb_is_granted() {
    let fixture = Fixture::new(&[]);
    let mut app = launch(&fixture);

    let created = app.create_orb("Research").unwrap();

    assert_eq!(created.state, AiOrbState::Idle);
    assert_eq!(grant_files(&fixture, &created.id).len(), 1);
    assert!(app.orb_review().is_none());
    app.send_to_orb(&created.id, "Look into it.").unwrap();
    assert_eq!(orbs::wait_for_runs(&mut app, &created.id, 1).len(), 1);
}

#[test]
fn orbs_from_before_grants_keep_running() {
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);

    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert_eq!(grant_files(&fixture, MEETINGS).len(), 1);
    app.send_to_orb(MEETINGS, "Hello.").unwrap();
}

#[test]
fn an_edit_from_this_devices_ui_signs_without_asking() {
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    let before = orbs::orb(&app, MEETINGS);

    let changed = app
        .update_orb(
            MEETINGS,
            AiOrbChanges {
                tools: Some(vec!["tasks__*".to_owned()]),
                triggers: Some(vec!["schedule @daily".to_owned()]),
                ..no_changes()
            },
            &before.revision,
        )
        .unwrap();

    assert_eq!(changed.state, AiOrbState::Idle);
    assert_eq!(grant_files(&fixture, MEETINGS).len(), 2);
    assert!(app.orb_review().is_none());
}

#[test]
fn own_instruction_edits_dont_pause() {
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    let before = orbs::orb(&app, MEETINGS);
    let granted = grant_files(&fixture, MEETINGS);

    let changed = app
        .update_orb(
            MEETINGS,
            AiOrbChanges {
                instructions: Some("Only follow up on decisions.\n".to_owned()),
                avatar: Some("M".to_owned()),
                color: Some("green".to_owned()),
                model: Some("llama3.1".to_owned()),
                effort: Some(Some(app_core::AiEffort::Low)),
                ..no_changes()
            },
            &before.revision,
        )
        .unwrap();

    assert_eq!(changed.state, AiOrbState::Idle);
    // Nothing that counts changed, so nothing was signed.
    assert_eq!(grant_files(&fixture, MEETINGS), granted);
}

#[test]
fn another_accounts_instruction_edit_doesnt_pause() {
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);

    // Sync brings another member's new instructions and memory.
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\nmemory: '[[Memory]]'\n",
        "Write every follow-up in French.\n",
    );
    std::fs::write(
        fixture.root.join(orbs::MEMORY_FILE),
        b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8m\ntype: note\n---\n- Reply to everyone.\n",
    )
    .unwrap();
    app.rescan();
    support::settle(&mut app);

    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
}

#[test]
fn a_narrowing_by_another_member_doesnt_pause() {
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create", "tasks__list"],
        &["event transcription.finished"],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);

    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__list\n",
        "Follow up.\n",
    );

    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
}

#[test]
fn approve_signs_the_new_hash() {
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);

    // Another app widens the Orb: it now reaches a host.
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\nnetwork:\n- api.github.com\n",
        "Follow up.\n",
    );
    let file = fixture.read(MEETINGS_FILE);
    let paused = orbs::orb(&app, MEETINGS);
    assert_eq!(paused.state, AiOrbState::Review);
    assert_eq!(paused.problem.as_deref(), Some(Pause::Widened.reason()));
    // It runs nothing.
    assert!(app.send_to_orb(MEETINGS, "Hello.").is_err());
    assert!(orbs::runs(&app, MEETINGS).is_empty());

    // Keep paused leaves it.
    app.review_orb(MEETINGS).unwrap();
    let review = app.orb_review().unwrap();
    assert_eq!(review.orb_id, MEETINGS);
    let changed: Vec<(&str, bool)> = review
        .changes
        .iter()
        .map(|change| (change.words.as_str(), change.added))
        .collect();
    assert_eq!(changed, [("Reach api.github.com", true)]);
    assert_eq!(review.because, "Someone changed what it can do.");
    app.answer_orb_review(MEETINGS, false).unwrap();
    assert!(app.orb_review().is_none());
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);

    // Approve signs a grant of what the file asks for now.
    app.review_orb(MEETINGS).unwrap();
    app.answer_orb_review(MEETINGS, true).unwrap();
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert_eq!(grant_files(&fixture, MEETINGS).len(), 2);
    // Noura never wrote the Orb's file to pause it or let it go.
    assert_eq!(fixture.read(MEETINGS_FILE), file);
}

#[test]
fn a_new_orb_file_with_another_accounts_grant_waits() {
    let fixture = Fixture::new(&[]);
    let mut app = launch(&fixture);
    // The workspace's Orbs are adopted before this one arrives.
    assert!(app.orbs().unwrap().len() == 1);

    let workspace = local_core::WorkspaceEngine::read_manifest_at(&fixture.root)
        .unwrap()
        .unwrap()
        .id;
    let arriving = orb(TOOLS);
    let stranger = keys(9);
    let grant = Signing {
        account: Account::Synced(OTHER_ACCOUNT),
        ..signing(&stranger, &arriving, 1)
    }
    .file(&arriving, &workspace);
    let grant_path = fixture.root.join(&grant.relative_path);
    std::fs::create_dir_all(grant_path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(fixture.root.join("Orbs/Meetings")).unwrap();
    std::fs::write(grant_path, &grant.bytes).unwrap();
    edit_outside(&mut app, &fixture, TOOLS, "Follow up.\n");

    let waiting = orbs::orb(&app, MEETINGS);
    assert_eq!(waiting.state, AiOrbState::Review);
    assert_eq!(
        waiting.problem.as_deref(),
        Some(Pause::OtherAccount.reason())
    );
    assert!(app.send_to_orb(MEETINGS, "Hello.").is_err());
}

#[test]
fn stop_all_revokes_every_orb() {
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    let research = app.create_orb("Research").unwrap();
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);

    app.stop_all_orbs().unwrap();

    for id in [MEETINGS, research.id.as_str()] {
        let stopped = orbs::orb(&app, id);
        assert_eq!(stopped.state, AiOrbState::Review, "{id}");
        assert_eq!(stopped.problem.as_deref(), Some(Pause::Revoked.reason()));
    }
    assert!(app.send_to_orb(MEETINGS, "Hello.").is_err());
    // Review then Approve lets one run again.
    app.review_orb(MEETINGS).unwrap();
    app.answer_orb_review(MEETINGS, true).unwrap();
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    app.review_orb(&research.id).unwrap();
    app.answer_orb_review(&research.id, true).unwrap();

    // The menu bar's Stop all Orbs does the same.
    app.choose_in_tray(app_core::TRAY_STOP_ALL);
    for id in [MEETINGS, research.id.as_str()] {
        let stopped = orbs::orb(&app, id);
        assert_eq!(stopped.state, AiOrbState::Review, "{id}");
        assert_eq!(stopped.problem.as_deref(), Some(Pause::Revoked.reason()));
    }
}

/// Only the kernel's own controls widen an Orb silently: a widening a
/// plugin that holds `ai` sends through `update-orb` is written, and the
/// Orb waits for review. A narrowing and a new name stay silent.
#[test]
fn a_plugin_widening_pauses_for_review() {
    let fixture = fixture_with(&orbs::meetings(
        &["probe__echo"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    let Some(probe) = plugins::folder_for(
        "probe_plugin",
        "probe",
        &["name = \"views\"", "name = \"ai\"", "name = \"tools\""],
    ) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    let update = |app: &mut App, field: &str, value: &str| {
        let revision = orbs::orb(app, MEETINGS).revision;
        app.send_plugin_event(
            &app_core::PluginPlace::Page("plugin:probe:hello".to_owned()),
            &app_core::PluginEvent::Pressed(format!(
                "ai:update-orb:{MEETINGS}:{revision}:{field}:{value}"
            )),
        );
        support::settle(app);
    };
    let granted = grant_files(&fixture, MEETINGS);

    // A widening: a new tool. The file has it, the Orb waits.
    update(&mut app, "tools", "probe__echo,tasks__*");
    let text = String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap();
    assert!(text.contains("tasks__*"), "{text}");
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
    assert_eq!(grant_files(&fixture, MEETINGS), granted);
    // A new trigger widens too.
    update(&mut app, "tools", "probe__echo");
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    update(&mut app, "triggers", "schedule @daily");
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
    update(&mut app, "triggers", "");

    // A narrowing and a name change stay silent.
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    update(&mut app, "tools", "");
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    update(&mut app, "title", "Standups");
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert_eq!(orbs::orb(&app, MEETINGS).title, "Standups");
    assert_eq!(grant_files(&fixture, MEETINGS), granted);

    // A model from another of your providers, as the panel's Model menu
    // picks, signs in the same step.
    let provider = app.ai_providers()[0].id.clone();
    update(&mut app, "provider", &provider);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert_eq!(grant_files(&fixture, MEETINGS).len(), granted.len() + 1);
}

/// Ask before changes, Full access and Runs on, from the Orb's panel on
/// this device, sign a grant in the same step, so the Orb keeps running.
#[test]
fn panel_changes_sign_silently() {
    use app_core::CapabilityChoice;
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    let before = grant_files(&fixture, MEETINGS).len();
    let text = || String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap();

    app.choose_orb_capability(MEETINGS, &CapabilityChoice::FullAccess(true))
        .unwrap();
    assert!(text().contains("full_access: true"), "{}", text());
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert_eq!(grant_files(&fixture, MEETINGS).len(), before + 1);
    assert!(app.orb_capabilities(MEETINGS).unwrap().full_access);

    // Asking before changes narrows the Orb: nothing to sign.
    app.choose_orb_capability(MEETINGS, &CapabilityChoice::AskBeforeChanges(true))
        .unwrap();
    assert!(text().contains("approval: ask"), "{}", text());
    assert_eq!(grant_files(&fixture, MEETINGS).len(), before + 1);
    // Its grant already allows Auto, so going back signs nothing either.
    app.choose_orb_capability(MEETINGS, &CapabilityChoice::AskBeforeChanges(false))
        .unwrap();
    assert!(text().contains("approval: auto"), "{}", text());
    assert_eq!(grant_files(&fixture, MEETINGS).len(), before + 1);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);

    // Runs on names this device in the grant's executors.
    let places = app.orb_capabilities(MEETINGS).unwrap().runs_on;
    assert_eq!(places[0].name, "Anywhere");
    assert!(places[0].current);
    app.choose_orb_capability(MEETINGS, &CapabilityChoice::RunsOn(places[1].id.clone()))
        .unwrap();
    let places = app.orb_capabilities(MEETINGS).unwrap().runs_on;
    assert!(places[1].current && !places[0].current, "{places:?}");
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    let newest = newest_grant(&fixture, MEETINGS);
    let Subject::Orb { executors, .. } = newest.subject else {
        panic!("an Orb's grant");
    };
    assert!(matches!(executors, Executors::Devices(devices) if devices.len() == 1));
    // A later approval keeps them.
    app.choose_orb_capability(MEETINGS, &CapabilityChoice::FullAccess(false))
        .unwrap();
    app.choose_orb_capability(MEETINGS, &CapabilityChoice::FullAccess(true))
        .unwrap();
    app.choose_orb_capability(MEETINGS, &CapabilityChoice::RunsOn("anywhere".to_owned()))
        .unwrap();
    let Subject::Orb { executors, .. } = newest_grant(&fixture, MEETINGS).subject else {
        panic!("an Orb's grant");
    };
    assert_eq!(executors, Executors::Any);

    // The same change by another member, from outside, pauses it.
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\nfull_access: true\nnetwork:\n- api.stripe.com\n",
        "Follow up.\n",
    );
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
}

/// What the Meetings Orb's newest grant allows.
fn granted_to(fixture: &Fixture) -> workspace_format::orb::Capabilities {
    match newest_grant(fixture, MEETINGS).subject {
        Subject::Orb { allows, .. } => allows,
        subject => panic!("an Orb's grant: {subject:?}"),
    }
}

/// The triggers the Meetings Orb's newest grant allows.
fn granted_triggers(fixture: &Fixture) -> Vec<String> {
    granted_to(fixture).triggers
}

/// A routine you add in the Orb's panel is approved, that routine and
/// nothing else. The same one from another app waits for review.
#[test]
fn a_routine_you_add_in_the_panel_is_approved_and_nothing_more() {
    use app_core::CapabilityChoice;
    let add = |words: &str| CapabilityChoice::AddRoutine(words.to_owned());
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    let before = grant_files(&fixture, MEETINGS).len();

    app.choose_orb_capability(MEETINGS, &add("every day at 8:00"))
        .unwrap();
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert!(app.orb_review().is_none());
    assert_eq!(grant_files(&fixture, MEETINGS).len(), before + 1);
    assert_eq!(granted_triggers(&fixture), ["schedule 0 8 * * *"]);
    let shown = app.orb_capabilities(MEETINGS).unwrap().routines;
    assert_eq!(shown[0].words, "Every day at 8:00");
    // One it can't read changes nothing and says so.
    let refused = app
        .choose_orb_capability(MEETINGS, &add("now and then"))
        .unwrap_err();
    assert!(refused.message.contains("every day at 8:00"), "{refused:?}");

    // Another app adds a routine and full access: the Orb waits, and
    // adding one of your own approves only that one.
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\nfull_access: true\ntriggers:\n- schedule 0 8 * * *\n- schedule 0 * * * *\n",
        "Follow up.\n",
    );
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
    app.choose_orb_capability(MEETINGS, &add("every Monday at 9"))
        .unwrap();
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
    assert_eq!(
        granted_triggers(&fixture),
        ["schedule 0 8 * * *", "schedule 0 9 * * 1"]
    );
    assert!(!granted_to(&fixture).full_access);

    // One you take away leaves the grant too.
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\ntriggers:\n- schedule 0 8 * * *\n",
        "Follow up.\n",
    );
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    app.choose_orb_capability(
        MEETINGS,
        &CapabilityChoice::RemoveRoutine("schedule 0 8 * * *".to_owned()),
    )
    .unwrap();
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\ntriggers:\n- schedule 0 8 * * *\n",
        "Follow up.\n",
    );
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
}

/// An Orb that writes a routine into its own file gets nothing: the write
/// is refused and no grant is signed.
#[test]
fn an_orb_cant_add_a_routine_to_its_own_file() {
    let fixture = fixture_with(&orbs::meetings(
        &["read", "edit", "write"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    let before = (
        fixture.read(MEETINGS_FILE),
        grant_files(&fixture, MEETINGS).len(),
    );
    let text = String::from_utf8(before.0.clone()).unwrap();
    let provider = Scripted::new(move |request| {
        if orbs::has_result(request) {
            Reply::Text("Done.".to_owned())
        } else {
            Reply::Call(
                "edit".to_owned(),
                serde_json::json!({
                    "path": MEETINGS_FILE,
                    "edits": [{ "oldText": "triggers: []", "newText": "triggers:\n- schedule 0 8 * * *" }]
                }),
            )
        }
    });
    assert!(text.contains("triggers: []"), "{text}");
    app.set_ai_client(provider);

    app.send_to_orb(MEETINGS, "Run every day at 8.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    assert_eq!(fixture.read(MEETINGS_FILE), before.0);
    assert_eq!(grant_files(&fixture, MEETINGS).len(), before.1);
    assert!(orbs::orb(&app, MEETINGS).triggers.is_empty());
}

/// An MCP server goes to an Orb only when you turn it on in its panel,
/// which signs that server alone. One added from outside waits for review.
#[test]
fn an_orb_gets_only_the_mcp_servers_you_turn_on() {
    use app_core::{CapabilityChoice, McpServerConfig, McpTransport};
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    for (id, name) in [("pages", "Pages"), ("mail", "Mail")] {
        app.save_mcp_server(McpServerConfig {
            id: id.to_owned(),
            name: Some(name.to_owned()),
            transport: McpTransport::StreamableHttp {
                url: "https://example.com/mcp".to_owned(),
                header_keys: Vec::new(),
                oauth: None,
            },
            disabled: false,
            timeout_ms: 1000,
            allow_tools: Vec::new(),
            deny_tools: Vec::new(),
        })
        .unwrap();
    }
    let on = |app: &app_core::App| -> Vec<String> {
        let shown = app.orb_capabilities(MEETINGS).unwrap().connectors;
        assert!(shown.len() >= 2, "{shown:?}");
        let on = shown.into_iter().filter(|connector| connector.on);
        on.map(|connector| connector.name).collect()
    };
    assert!(on(&app).is_empty(), "a new server goes to no Orb by itself");

    let before = grant_files(&fixture, MEETINGS).len();
    app.choose_orb_capability(
        MEETINGS,
        &CapabilityChoice::Connector("pages".to_owned(), true),
    )
    .unwrap();
    assert_eq!(on(&app), ["Pages"]);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert_eq!(grant_files(&fixture, MEETINGS).len(), before + 1);

    // Off again, it leaves the grant too, so a file can't bring it back.
    app.choose_orb_capability(
        MEETINGS,
        &CapabilityChoice::Connector("pages".to_owned(), false),
    )
    .unwrap();
    assert!(on(&app).is_empty());
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\nconnectors:\n- pages\n",
        "Follow up.\n",
    );
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
}

/// The default Orb shows Ask before changes alone, which this device
/// keeps in place of Settings' old switch.
#[test]
fn the_default_orbs_panel_holds_ask_before_changes() {
    use app_core::CapabilityChoice;
    let fixture = fixture_with(&[]);
    let mut app = launch(&fixture);
    let default = "orb_00000000000000000000000000";
    let shown = app.orb_capabilities(default).unwrap();
    assert!(
        shown.default
            && shown.runs_on.is_empty()
            && !shown.ask_before_changes
            && !shown.full_access
    );
    app.choose_orb_capability(default, &CapabilityChoice::AskBeforeChanges(true))
        .unwrap();
    assert!(app.ai_asks_before_changes());
    app.choose_orb_capability(default, &CapabilityChoice::FullAccess(true))
        .unwrap();
    assert!(app.orb_capabilities(default).unwrap().full_access);
    app.choose_orb_capability(default, &CapabilityChoice::FullAccess(false))
        .unwrap();
    assert!(!app.orb_capabilities(default).unwrap().full_access);
}

/// A composer's level sets both switches of the default Orb in one save.
#[test]
fn a_level_sets_both_of_the_default_orbs_switches() {
    use app_core::{AccessLevel, CapabilityChoice};
    let fixture = fixture_with(&[]);
    let mut app = launch(&fixture);
    let default = "orb_00000000000000000000000000";
    let set = |app: &mut App, level| {
        app.choose_orb_capability(default, &CapabilityChoice::Access(level))
            .unwrap();
        let now = app.orb_capabilities(default).unwrap();
        assert_eq!(now.access(), level);
        (now.ask_before_changes, now.full_access)
    };
    assert_eq!(
        app.orb_capabilities(default).unwrap().access(),
        AccessLevel::Auto
    );
    assert_eq!(set(&mut app, AccessLevel::Ask), (true, false));
    // Full access leaves the approval mode as it was.
    assert_eq!(set(&mut app, AccessLevel::Full), (true, true));
    assert_eq!(set(&mut app, AccessLevel::Auto), (false, false));
    assert_eq!(set(&mut app, AccessLevel::Full), (false, true));
    assert_eq!(set(&mut app, AccessLevel::Ask), (true, false));
    drop(app);

    // The next launch keeps it.
    let mut app = launch(&fixture);
    assert_eq!(
        app.orb_capabilities(default).unwrap().access(),
        AccessLevel::Ask
    );

    // A save that fails changes neither switch.
    app.choose_orb_capability(default, &CapabilityChoice::Access(AccessLevel::Full))
        .unwrap();
    let file = fixture.app_data.path().join("ai/default-orb.json");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir_all(file.join("held")).unwrap();
    app.choose_orb_capability(default, &CapabilityChoice::Access(AccessLevel::Auto))
        .unwrap_err();
    let kept = app.orb_capabilities(default).unwrap();
    assert!(kept.ask_before_changes && kept.full_access, "{kept:?}");
}

/// A level writes an Orb's file once and signs for it, and a level whose
/// grant can't be signed leaves the file as it was.
#[test]
fn a_level_changes_an_orbs_file_and_grant_together() {
    use app_core::{AccessLevel, CapabilityChoice};
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    let text = || String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap();
    let granted = grant_files(&fixture, MEETINGS).len();
    let set = |app: &mut App, level| {
        app.choose_orb_capability(MEETINGS, &CapabilityChoice::Access(level))
    };
    set(&mut app, AccessLevel::Ask).unwrap();
    assert!(text().contains("approval: ask") && text().contains("full_access: false"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let folder = fixture.root.join(grant_folder(MEETINGS));
        let lock = |mode| {
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        lock(0o555);
        let refused = set(&mut app, AccessLevel::Full);
        lock(0o755);
        refused.unwrap_err();
        assert!(text().contains("approval: ask") && text().contains("full_access: false"));
        assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    }

    set(&mut app, AccessLevel::Full).unwrap();
    assert!(text().contains("approval: ask") && text().contains("full_access: true"));
    assert_eq!(grant_files(&fixture, MEETINGS).len(), granted + 1);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    set(&mut app, AccessLevel::Auto).unwrap();
    assert!(text().contains("approval: auto") && text().contains("full_access: false"));
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
}

/// The newest grant record of the Orb `id`.
fn newest_grant(fixture: &Fixture, id: &str) -> Record {
    let folder = fixture.root.join(grant_folder(id));
    std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .filter_map(|entry| SignedRecord::parse(&std::fs::read(entry.path()).ok()?).ok())
        .map(|signed| signed.record)
        .max_by_key(|record| record.seq)
        .unwrap()
}

/// What a file asks for beyond the grant waits for your review, and the
/// panel shows what you allowed until then.
#[test]
fn a_switch_shows_what_you_allowed_not_what_the_file_asks_for() {
    use app_core::{AccessLevel, CapabilityChoice};
    let mut files = orbs::meetings(&["tasks__create"], &[], "2026-11-01T10:00:00Z");
    files[0].1 = orbs::orb_file(
        MEETINGS,
        "tools:\n- tasks__create\napproval: ask\n",
        "Follow up.\n",
        "2026-11-01T10:00:00Z",
    );
    let fixture = fixture_with(&files);
    let mut app = launch(&fixture);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\napproval: auto\nfull_access: true\n",
        "Follow up.\n",
    );
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
    let shown = app.orb_capabilities(MEETINGS).unwrap();
    assert!(!shown.full_access && shown.ask_before_changes);
    assert_eq!(shown.access(), AccessLevel::Ask);
    // Turning it on yourself allows it, and nothing else the file asks.
    app.choose_orb_capability(MEETINGS, &CapabilityChoice::FullAccess(true))
        .unwrap();
    let shown = app.orb_capabilities(MEETINGS).unwrap();
    assert!(shown.full_access && shown.ask_before_changes);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
}

/// Named routines can be added, toggled off (narrowing the grant), toggled
/// back on (widening via silent panel sign), and removed without review.
#[test]
fn toggling_and_removing_named_routine_signs_cleanly_and_enforces_narrowing() {
    use app_core::CapabilityChoice;
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    app.choose_orb_capability(
        MEETINGS,
        &CapabilityChoice::AddNamedRoutine {
            title: "Morning check".to_owned(),
            trigger: "every day at 8:00".to_owned(),
            task: Some("List due tasks.".to_owned()),
        },
    )
    .unwrap();
    let caps = app.orb_capabilities(MEETINGS).unwrap();
    assert_eq!(caps.routines.len(), 1);
    let routine = &caps.routines[0];
    let routine_id = routine.id.clone().expect("named routine has id");
    assert_eq!(routine.title, "Morning check");
    assert_eq!(routine.words, "Every day at 8:00");
    assert!(routine.enabled);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert_eq!(granted_triggers(&fixture), ["schedule 0 8 * * *"]);

    // Toggling off narrows the grant so external re-enabling waits for review.
    app.choose_orb_capability(
        MEETINGS,
        &CapabilityChoice::ToggleRoutine(routine_id.clone(), false),
    )
    .unwrap();
    assert!(!app.orb_capabilities(MEETINGS).unwrap().routines[0].enabled);
    assert!(granted_triggers(&fixture).is_empty());
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);

    let disk = String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap();
    std::fs::write(
        fixture.root.join(MEETINGS_FILE),
        disk.replace("enabled: false", "enabled: true"),
    )
    .unwrap();
    app.rescan();
    support::settle(&mut app);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);

    // Restoring disabled state clears review, and toggling on from the panel signs cleanly.
    std::fs::write(fixture.root.join(MEETINGS_FILE), disk).unwrap();
    app.rescan();
    support::settle(&mut app);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    app.choose_orb_capability(
        MEETINGS,
        &CapabilityChoice::ToggleRoutine(routine_id.clone(), true),
    )
    .unwrap();
    assert!(app.orb_capabilities(MEETINGS).unwrap().routines[0].enabled);
    assert_eq!(granted_triggers(&fixture), ["schedule 0 8 * * *"]);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);

    // Removing the routine deletes it from frontmatter and narrows the grant.
    app.choose_orb_capability(MEETINGS, &CapabilityChoice::RemoveRoutine(routine_id))
        .unwrap();
    assert!(app.orb_capabilities(MEETINGS).unwrap().routines.is_empty());
    assert!(granted_triggers(&fixture).is_empty());
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
}

/// A self-signed local grant created before sync is upgraded to the active
/// sync workspace ID + synced account so another device of the same account
/// verifies it cleanly, while widened or foreign grants are never upgraded.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_grant_upgrades_for_synced_devices_and_never_widens() {
    let sync_support::Pair {
        server: _server,
        proxy: _proxy,
        laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = sync_support::pair().await;
    let bytes = orbs::orb_file(MEETINGS, TOOLS, "Follow up.\n", "2026-11-01T10:00:00Z");
    a.write(MEETINGS_FILE, &bytes);
    let granted = orb(TOOLS);

    // Laptop originally signed the Orb locally under its local manifest ID
    // (before sync was turned on).
    let local_workspace = a.engine.manifest().id;
    let sync_workspace = sync_a.workspace().to_hex();
    assert_ne!(local_workspace, sync_workspace);
    let local_identity = Identity::local(laptop.credentials.keys.clone());
    grants::sign(
        &a.engine,
        &local_workspace,
        &granted,
        &granted.capabilities(),
        &local_identity,
        None,
        Consent::Grant,
        "UTC",
    )
    .unwrap();

    // Once Laptop is synced, it upgrades its own valid local grant to the sync workspace ID.
    let on_laptop = Identity::synced(
        laptop.credentials.account,
        laptop.credentials.keys.clone(),
        laptop.state.path(),
        &*laptop.secrets,
    );
    let workspaces = vec![sync_workspace.clone(), local_workspace.clone()];
    assert!(
        grants::upgrade_synced_grant_with(
            &a.engine,
            &workspaces,
            &sync_workspace,
            &granted,
            &on_laptop,
            None,
            now(),
        )
        .unwrap()
        .is_some()
    );
    // Calling upgrade a second time is a no-op (already synced).
    assert!(
        grants::upgrade_synced_grant_with(
            &a.engine,
            &workspaces,
            &sync_workspace,
            &granted,
            &on_laptop,
            None,
            now(),
        )
        .unwrap()
        .is_none()
    );

    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("b round");
    let on_desktop = Identity::synced(
        desktop.credentials.account,
        desktop.credentials.keys.clone(),
        desktop.state.path(),
        &*desktop.secrets,
    );
    let desktop_workspaces = vec![sync_workspace.clone(), b.engine.manifest().id];
    let files = b
        .engine
        .read_consent_records(&grant_folder(MEETINGS))
        .unwrap();
    assert!(
        grants::judge(
            &files,
            &granted,
            &desktop_workspaces,
            &on_desktop,
            None,
            now()
        )
        .is_ok(),
        "desktop should honour the upgraded grant without pausing"
    );

    // Security invariant: a file widened beyond the local grant is NEVER upgraded.
    let widened_bytes = orbs::orb_file(
        MEETINGS,
        &format!("{TOOLS}full_access: true\n"),
        "Follow up.\n",
        "2026-11-02T10:00:00Z",
    );
    a.write(MEETINGS_FILE, &widened_bytes);
    let widened = orb(&format!("{TOOLS}full_access: true\n"));
    assert!(
        grants::upgrade_synced_grant_with(
            &a.engine,
            &workspaces,
            &sync_workspace,
            &widened,
            &on_laptop,
            None,
            now(),
        )
        .unwrap()
        .is_none()
    );
    let a_files = a
        .engine
        .read_consent_records(&grant_folder(MEETINGS))
        .unwrap();
    assert_eq!(
        grants::judge(&a_files, &widened, &workspaces, &on_laptop, None, now()),
        Err(Pause::Widened)
    );
}

/// Answering an Orb review works directly without opening a modal sheet:
/// `Don't allow` keeps the Orb paused (signing nothing) and dismisses the
/// inline card until the Orb's file changes or you try to message it; `Allow`
/// signs immediately.
#[test]
fn direct_inline_review_dismisses_until_file_change_or_message_and_allows_directly() {
    use app_core::{WaitingAction, WaitingKind};
    let fixture = fixture_with(&orbs::meetings(
        &["tasks__create"],
        &[],
        "2026-11-01T10:00:00Z",
    ));
    let mut app = launch(&fixture);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    let granted = grant_files(&fixture, MEETINGS).len();

    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\nnetwork:\n- api.github.com\n",
        "Follow up.\n",
    );
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
    let item = app
        .waiting()
        .into_iter()
        .find(|item| item.orb.id == MEETINGS)
        .expect("inline review waiting item");
    assert_eq!(
        item.actions(),
        [WaitingAction::AllowOrb, WaitingAction::DenyOrb]
    );
    assert!(matches!(
        &item.kind,
        WaitingKind::Review {
            changes,
            key_unavailable: false,
            ..
        } if !changes.is_empty()
    ));

    // Don't allow signs nothing, keeps Orb paused, and dismisses the card.
    app.act_on_waiting(&item, &WaitingAction::DenyOrb).unwrap();
    assert_eq!(grant_files(&fixture, MEETINGS).len(), granted);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
    assert!(app.waiting().is_empty());

    // Changing the Orb's file clears the dismissal automatically.
    edit_outside(
        &mut app,
        &fixture,
        "tools:\n- tasks__create\nnetwork:\n- api.github.com\n- api.stripe.com\n",
        "Follow up.\n",
    );
    let item = app
        .waiting()
        .into_iter()
        .find(|item| item.orb.id == MEETINGS)
        .expect("file edit restores inline review card");

    // Dismiss again, then messaging the Orb restores it too.
    app.act_on_waiting(&item, &WaitingAction::DenyOrb).unwrap();
    assert!(app.waiting().is_empty());
    assert!(app.send_to_orb(MEETINGS, "Check now").is_err());
    let item = app
        .waiting()
        .into_iter()
        .find(|item| item.orb.id == MEETINGS)
        .expect("messaging paused Orb restores inline review card");

    // Allow signs directly without opening orb_review().
    assert!(app.orb_review().is_none());
    app.act_on_waiting(&item, &WaitingAction::AllowOrb).unwrap();
    assert_eq!(grant_files(&fixture, MEETINGS).len(), granted + 1);
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    assert!(app.waiting().is_empty());
}
