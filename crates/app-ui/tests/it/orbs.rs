//! The Orbs page through AccessKit: the sidebar lists the Orbs with how
//! each stands and names a new one, the message box names the open Orb,
//! the pill with its name opens and closes its side panel, and the
//! panel's Model and Effort menus write the Orb's file, or for the default
//! Orb this device's app data. A new Orb asks nothing and is granted; one
//! that someone else widened waits for review, and Review then Approve in
//! the kernel's sheet lets it run.

use crate::support;
use std::path::PathBuf;

use app_core::{AiEffort, Platform};
use egui::{Key, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{
    FakePicker, FakeSystem, create_workspace, harness_with,
    kit::{Ui, open_page},
    plugins, press, settle, wait_until,
};

struct Opened {
    harness: Ui,
    root: PathBuf,
    /// The Anthropic provider's ID.
    claude: String,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace with the AI plugin on, the providers Local and Claude set
/// up, opened on the AI page.
fn opened() -> Option<Opened> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    create_workspace(app_data.path(), &root);
    plugins::install_shipped(app_data.path(), parent.path(), &[plugins::AI], true)?;
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    settle(&mut harness);
    let app = harness.state_mut().app_mut();
    let provider =
        |name: &str, kind: &str, model: &str, key: Option<&str>| app_core::AiProviderInput {
            id: None,
            name: name.into(),
            kind: kind.into(),
            model: model.into(),
            endpoint: None,
            enabled: true,
            key: key.map(Into::into),
            context_window: None,
        };
    app.save_ai_provider(provider("Local", "ollama", "llama3", None))
        .unwrap();
    let claude = app
        .save_ai_provider(provider(
            "Claude",
            "anthropic",
            "claude-sonnet-5-5",
            Some("sk-ant-test"),
        ))
        .unwrap();
    settle(&mut harness);
    open_page(&mut harness, "AI");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Message Noura")
            .is_some()
    });
    Some(Opened {
        harness,
        root,
        claude,
        _folders: (app_data, parent),
    })
}

/// The labels of the Orbs the sidebar lists, each with how it stands.
fn orbs(harness: &Ui) -> Vec<String> {
    harness
        .query_by_role_and_label(Role::ListBox, "Orbs")
        .map(|list| {
            list.query_all(By::new().role(Role::ListBoxOption))
                .filter_map(|node| node.accesskit_node().label())
                .collect()
        })
        .unwrap_or_default()
}

/// The Orb's file `name`, as its folder holds it.
fn orb_file(root: &std::path::Path, name: &str) -> String {
    std::fs::read_to_string(root.join(format!("Orbs/{name}/{name}.md"))).unwrap_or_default()
}

/// Whether the pill `name` says its panel is open.
fn expanded(harness: &Ui, name: &str) -> Option<bool> {
    harness
        .get_by_role_and_label(Role::Button, name)
        .accesskit_node()
        .data()
        .is_expanded()
}

/// Pick `option` from the panel's menu `menu`.
fn pick(harness: &mut Ui, menu: &str, option: &str) {
    harness
        .get_by_role_and_label(Role::Complementary, "Meetings")
        .get_by_role_and_label(Role::ComboBox, menu)
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MenuItem, option)
        .click();
    settle(harness);
}

#[test]
fn new_orb_names_an_orb_and_the_sidebar_lists_each_with_how_it_stands() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    assert_eq!(orbs(harness), ["Noura"]);

    harness
        .get_by_role_and_label(Role::Button, "New Orb")
        .click();
    settle(harness);
    let field = harness.get_by_role_and_label(Role::TextInput, "Orb name");
    assert!(field.is_focused());
    field.type_text("Meetings");
    settle(harness);
    press(harness, Key::Enter);
    wait_until(harness, |harness| orbs(harness) == ["Noura", "Meetings"]);

    // Its file is in its folder, and its thread opens with its panel,
    // where its model waits.
    assert!(orb_file(&opened.root, "Meetings").contains("type: orb"));
    let harness = &mut opened.harness;
    harness.get_by_role_and_label(Role::Form, "Message Meetings");
    assert_eq!(expanded(harness, "Meetings"), Some(true));
    harness.get_by_role_and_label(Role::Complementary, "Meetings");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // A paused Orb says so after its name.
    let app = harness.state_mut().app_mut();
    let meetings = app
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.title == "Meetings")
        .unwrap();
    app.set_orb_paused(&meetings.id, true, &meetings.revision)
        .unwrap();
    wait_until(harness, |harness| {
        orbs(harness) == ["Noura", "Meetings, Paused"]
    });

    // Selecting the default Orb opens its thread.
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Noura")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Message Noura")
            .is_some()
    });
}

#[test]
fn the_pill_with_the_orbs_name_opens_and_closes_its_side_panel() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    assert_eq!(expanded(harness, "Noura"), Some(false));
    assert!(harness.query_by_role(Role::Complementary).is_none());

    harness.get_by_role_and_label(Role::Button, "Noura").click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, "Noura")
            .is_some()
    });
    assert_eq!(expanded(harness, "Noura"), Some(true));
    // The default Orb asks your first provider's own model, which takes
    // no effort.
    let panel = harness.get_by_role_and_label(Role::Complementary, "Noura");
    let model = panel.get_by_role_and_label(Role::ComboBox, "Model");
    assert_eq!(model.value().as_deref(), Some("llama3"));
    assert!(
        panel
            .query_by_role_and_label(Role::ComboBox, "Effort")
            .is_none()
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    harness.get_by_role_and_label(Role::Button, "Noura").click();
    settle(harness);
    wait_until(harness, |harness| {
        harness.query_by_role(Role::Complementary).is_none()
    });
    assert_eq!(expanded(harness, "Noura"), Some(false));
}

#[test]
fn the_panels_model_and_effort_menus_write_the_orbs_file() {
    let Some(mut opened) = opened() else {
        return;
    };
    let claude = opened.claude.clone();
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .create_orb("Meetings")
        .unwrap();
    wait_until(harness, |harness| orbs(harness).len() == 2);
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Button, "Meetings")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, "Meetings")
            .is_some()
    });

    pick(harness, "Model", "Claude Opus 5.5");
    wait_until(harness, |_| {
        orb_file(&opened.root, "Meetings").contains("model: claude-opus-5-5")
    });
    let harness = &mut opened.harness;
    let file = orb_file(&opened.root, "Meetings");
    assert!(file.contains(&format!("provider: {claude}")), "{file}");
    // Opus 5.5 reasons at Medium unless you choose.
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::ComboBox, "Effort")
            .is_some_and(|effort| effort.value().as_deref() == Some("Medium"))
    });

    pick(harness, "Effort", "High");
    wait_until(harness, |_| {
        orb_file(&opened.root, "Meetings").contains("effort: high")
    });
    let harness = &mut opened.harness;
    let meetings = harness
        .state()
        .app()
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.title == "Meetings")
        .unwrap();
    assert_eq!(meetings.model.as_deref(), Some("claude-opus-5-5"));
    assert_eq!(meetings.effort, Some(AiEffort::High));

    // Its triggers read as plain words, while its file keeps them as
    // they are.
    let app = harness.state_mut().app_mut();
    app.update_orb(
        &meetings.id,
        app_core::AiOrbChanges {
            title: None,
            instructions: None,
            avatar: None,
            color: None,
            provider: None,
            model: None,
            effort: None,
            tools: None,
            triggers: Some(vec![
                "event transcription.finished".to_owned(),
                "schedule 30 8 * * 1-5".to_owned(),
            ]),
        },
        &meetings.revision,
    )
    .unwrap();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBox, "Triggers")
            .is_some_and(|list| {
                list.query_all(By::new().role(Role::ListBoxOption))
                    .filter_map(|node| node.accesskit_node().label())
                    .collect::<Vec<_>>()
                    == ["When a meeting ends", "Weekdays at 8:30"]
            })
    });
    assert!(orb_file(&opened.root, "Meetings").contains("- schedule 30 8 * * 1-5"));
    let harness = &mut opened.harness;

    // A model that takes no effort drops it, and its menu goes.
    pick(harness, "Model", "llama3");
    wait_until(harness, |_| {
        orb_file(&opened.root, "Meetings").contains("effort: null")
    });
    let harness = &mut opened.harness;
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::ComboBox, "Effort")
            .is_none()
    });
}

/// The grant files of the Orb `id`.
fn grant_files(root: &std::path::Path, id: &str) -> usize {
    std::fs::read_dir(root.join(format!(".noura/grants/{id}")))
        .map(|entries| entries.count())
        .unwrap_or(0)
}

#[test]
fn a_new_orb_opens_no_dialog_writes_a_grant_and_stays_idle() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .get_by_role_and_label(Role::Button, "New Orb")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::TextInput, "Orb name")
        .type_text("Meetings");
    settle(harness);
    press(harness, Key::Enter);
    wait_until(harness, |harness| orbs(harness) == ["Noura", "Meetings"]);

    assert!(harness.query_by_role(Role::AlertDialog).is_none());
    let id = harness
        .state()
        .app()
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.title == "Meetings")
        .unwrap()
        .id;
    assert_eq!(grant_files(&opened.root, &id), 1);
    assert!(
        opened
            .harness
            .query_by_role_and_label(Role::Button, "Review")
            .is_none()
    );
}

/// A grant of `file`'s Orb that a device of another account signed.
fn foreign_grant(root: &std::path::Path, id: &str, file: &[u8]) -> (String, Vec<u8>) {
    use workspace_format::grants::{
        Account, DeviceId, Digest, Executors, Record, Scope, Signature, SignatureScheme,
        SignedRecord, Subject, grant_path,
    };
    let path = format!("Orbs/Meetings/Meetings.md");
    let workspace_format::ParsedMarkdown::Managed(object) =
        workspace_format::parse_markdown(&path, file)
    else {
        panic!("the Orb's file reads");
    };
    let orb = workspace_format::orb::read_orb(&object).unwrap();
    let manifest = std::fs::read_to_string(root.join(".noura/workspace.yaml")).unwrap();
    let workspace = manifest
        .lines()
        .find_map(|line| line.strip_prefix("id: "))
        .unwrap()
        .to_owned();
    let keys = sync_key_envelope::v2::DeviceKeys::from_seeds(
        &sync_protocol::types::SecretKey([9; 32]),
        sync_protocol::types::SecretKey([6; 32]),
    );
    let allows = orb.capabilities();
    let record = Record {
        workspace,
        subject: Subject::Orb {
            orb: id.to_owned(),
            capabilities: Digest(allows.hash()),
            allows,
            executors: Executors::Any,
            time_zone: "UTC".to_owned(),
        },
        scope: Scope::Always,
        account: Account::Synced([0xb2; 16]),
        seq: 2,
        signer: DeviceId(keys.device().0),
    };
    let signature = Signature {
        scheme: SignatureScheme::Ed25519,
        bytes: keys.signing().sign(&record.signed_bytes()).0.to_vec(),
    };
    let relative = grant_path(id, record.seq, &record.signer);
    (relative, SignedRecord { record, signature }.to_bytes())
}

#[test]
fn an_orb_another_account_widened_waits_until_review_and_approve() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let created = harness
        .state_mut()
        .app_mut()
        .create_orb("Meetings")
        .unwrap();
    wait_until(harness, |harness| orbs(harness) == ["Noura", "Meetings"]);

    // Another member's device widens the Orb and signs for it.
    let path = opened.root.join("Orbs/Meetings/Meetings.md");
    let widened = std::fs::read_to_string(&path)
        .unwrap()
        .replace("network: []", "network:\n- api.github.com");
    std::fs::write(&path, &widened).unwrap();
    let (grant, bytes) = foreign_grant(&opened.root, &created.id, widened.as_bytes());
    std::fs::write(opened.root.join(grant), bytes).unwrap();
    let harness = &mut opened.harness;
    harness.state_mut().app_mut().rescan();
    wait_until(harness, |harness| {
        orbs(harness) == ["Noura", "Meetings, Review"]
    });
    assert!(harness.query_by_role(Role::AlertDialog).is_none());

    // Its panel says why, with one action.
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings, Review")
        .click();
    settle(harness);
    if harness
        .query_by_role_and_label(Role::Complementary, "Meetings")
        .is_none()
    {
        harness
            .get_by_role_and_label(Role::Button, "Meetings")
            .click();
        settle(harness);
    }
    let panel = harness.get_by_role_and_label(Role::Complementary, "Meetings");
    panel.get_by_label("Someone changed what it can do.");
    panel.get_by_role_and_label(Role::Button, "Review").click();
    settle(harness);

    // The kernel's sheet lists what it may do, the new part marked, and
    // starts on Keep paused.
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, "Meetings is paused")
            .is_some()
    });
    let sheet = harness.get_by_role_and_label(Role::AlertDialog, "Meetings is paused");
    sheet.get_by_label("Someone changed what it can do.");
    sheet.get_by_label("+  Reach api.github.com");
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Keep paused")
            .is_focused()
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    harness.get_by_role_and_label(Role::Button, "Approve").click();
    settle(harness);
    wait_until(harness, |harness| {
        harness.query_by_role(Role::AlertDialog).is_none() && orbs(harness) == ["Noura", "Meetings"]
    });
    // Yours, theirs, and the one Approve signed.
    assert_eq!(grant_files(&opened.root, &created.id), 3);
}
