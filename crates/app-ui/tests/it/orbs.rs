//! The Orbs page through AccessKit: the sidebar lists the Orbs with how
//! each stands and names a new one, the message box names the open Orb,
//! the pill with its name opens and closes its side panel, and the
//! panel's Model and Effort menus write the Orb's file, or for the default
//! Orb this device's app data. A new Orb asks nothing and is granted; one
//! that someone else widened waits for review, and Review then Approve in
//! the kernel's sheet lets it run. The panel's Activity list shows the
//! Orb's runs newest first, with what started each and how it ended. The
//! Model picker lists the models asked last, then each provider's models
//! under its name.

use crate::{own_object, support};
use std::{
    future::Future,
    path::PathBuf,
    pin::Pin,
    time::{Duration, Instant},
};

use app_core::{
    AiEffort, AiEffortLevel, Platform,
    ai_client::{
        AiProviderEventStream, AiProviderStreamEvent, AiStreamer, ResolvedAiStreamRequest,
    },
};
use egui::{Event, Key, Modifiers, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{
    FakePicker, FakeSystem, create_workspace, harness_with, kit::Ui, plugins, press, press_with,
    settle, wait_until,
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
    plugins::install_shipped(
        app_data.path(),
        parent.path(),
        &[plugins::CHAT, plugins::ORBS],
        true,
    )?;
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system.clone());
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
            shown_models: None,
            hidden_models: None,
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
    support::kit::open_page(&mut harness, "Orbs");
    wait_until(&mut harness, |harness| {
        harness.query_by_label("Create your first Orb").is_some()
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

/// Open the Model picker of the panel `panel`, find `model` by typing its
/// name, and pick it from the section of `provider`.
fn pick_model(harness: &mut Ui, panel: &str, provider: &str, model: &str) {
    harness
        .get_by_role_and_label(Role::Complementary, panel)
        .get_by_role_and_label(Role::ComboBox, "Model")
        .click();
    settle(harness);
    harness
        .input_mut()
        .events
        .push(Event::Text(model.to_owned()));
    settle(harness);
    harness
        .get_by_role_and_label(Role::ListBox, "Model")
        .get_by_role_and_label(Role::Group, provider)
        .get_by_role_and_label(Role::ListBoxOption, model)
        .click();
    settle(harness);
}

/// The sections the open Model picker shows, each its heading and the
/// models in view under it.
fn model_sections(harness: &Ui) -> Vec<(String, Vec<String>)> {
    harness
        .get_by_role_and_label(Role::ListBox, "Model")
        .get_all_by_role(Role::Group)
        .map(|group| {
            let models = group
                .get_all_by_role(Role::ListBoxOption)
                .filter_map(|option| option.accesskit_node().label())
                .collect();
            (group.accesskit_node().label().unwrap_or_default(), models)
        })
        .collect()
}

/// A provider that answers every message with `Noted.`
pub(crate) struct Answering;

impl AiStreamer for Answering {
    fn stream(
        &self,
        _request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = app_core::ai_client::Result<AiProviderEventStream>> + Send + '_>>
    {
        Box::pin(async {
            let events = [
                AiProviderStreamEvent::TextDelta("Noted.".to_owned()),
                AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: Vec::new(),
                },
            ];
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events.map(Ok)));
            Ok(stream)
        })
    }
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
    assert_eq!(orbs(harness), Vec::<String>::new());

    wait_until(harness, |harness| {
        harness
            .query_all(By::new().role(Role::Button).label("New Orb"))
            .next()
            .is_some()
    });
    harness
        .query_all(By::new().role(Role::Button).label("New Orb"))
        .next()
        .unwrap()
        .click();
    settle(harness);
    // The first Orb's name goes where the page's button was, once.
    let field = harness.get_by_role_and_label(Role::TextInput, "Orb name");
    assert!(field.is_focused());
    let title = harness.get_by_label("Create your first Orb").rect();
    assert!(field.rect().top() > title.bottom());
    assert!((field.rect().center().x - title.center().x).abs() < 40.0);
    field.type_text("Meetings");
    settle(harness);
    press(harness, Key::Enter);
    wait_until(harness, |harness| orbs(harness) == ["Meetings"]);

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
    wait_until(harness, |harness| orbs(harness) == ["Meetings, Paused"]);

    // Opening Orbs with a custom Orb shows the Orb directly with no Overview/Home row.
    assert!(
        harness
            .query_by_role_and_label(Role::ListBox, "Overview")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::ListBoxOption, "Home")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Heading, "Home")
            .is_none()
    );
}

#[test]
fn an_unsent_message_stays_with_its_orb() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    for name in ["Meetings", "Garden"] {
        harness
            .query_all(By::new().role(Role::Button).label("New Orb"))
            .next()
            .unwrap()
            .click();
        settle(harness);
        harness
            .get_by_role_and_label(Role::TextInput, "Orb name")
            .type_text(name);
        settle(harness);
        press(harness, Key::Enter);
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(Role::Form, &format!("Message {name}"))
                .is_some()
        });
    }
    let written = |harness: &Ui, orb: &str| {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, &format!("Message {orb}"))
            .value()
            .unwrap_or_default()
    };
    let open = |harness: &mut Ui, orb: &str| {
        harness
            .get_by_role_and_label(Role::ListBox, "Orbs")
            .get_by_role_and_label(Role::ListBoxOption, orb)
            .click();
        settle(harness);
    };
    support::orbs::write(harness, "Message Garden", "Which pots?");
    open(harness, "Meetings");
    assert_eq!(written(harness, "Meetings"), "");
    support::orbs::write(harness, "Message Meetings", "Who comes?");
    open(harness, "Garden");
    assert_eq!(written(harness, "Garden"), "Which pots?");
    open(harness, "Meetings");
    assert_eq!(written(harness, "Meetings"), "Who comes?");
}

#[test]
fn chat_names_the_chat_at_its_top_and_has_no_side_panel() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    support::kit::open_page(harness, "Chat");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Ask anything")
            .is_some()
    });
    // The name is text in the middle of the page, and the only title.
    let headings: Vec<_> = harness
        .query_all(By::new().role(Role::Heading))
        .map(|heading| (heading.accesskit_node().label(), heading.rect()))
        .collect();
    let [(name, title)] = headings.as_slice() else {
        panic!("one title: {headings:?}");
    };
    assert_eq!(name.as_deref(), Some("Chat"));
    let form = harness.get_by_role_and_label(Role::Form, "Ask anything");
    assert!((title.center().x - form.rect().center().x).abs() < 2.0);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Chat")
            .is_none()
    );
    harness.get_by_role(Role::Heading).click();
    settle(harness);
    assert!(harness.query_by_role(Role::Complementary).is_none());

    // What the panel held is in the message box: the access menu first,
    // then the model. Chat asks your first provider's own model.
    let form = harness.get_by_role_and_label(Role::Form, "Ask anything");
    let access = form.get_by_role_and_label(Role::ComboBox, "Access");
    let model = form.get_by_role_and_label(Role::ComboBox, "Model");
    assert_eq!(access.value().as_deref(), Some("Auto"));
    assert_eq!(model.value().as_deref(), Some("Local / llama3"));
    assert!(access.rect().right() < model.rect().left());
    assert!(form.query_by_role(Role::Switch).is_none());
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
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
    wait_until(harness, |harness| orbs(harness).len() == 1);
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, "Meetings")
            .is_some()
    });

    pick_model(harness, "Meetings", "Claude", "Claude Opus 5.6");
    wait_until(harness, |_| {
        orb_file(&opened.root, "Meetings").contains("model: claude-opus-5-6")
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

    pick(harness, "Effort", "Max");
    wait_until(harness, |_| {
        orb_file(&opened.root, "Meetings").contains("effort: max")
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
    assert_eq!(meetings.model.as_deref(), Some("claude-opus-5-6"));
    assert_eq!(meetings.effort, Some(AiEffort::High));

    // Its triggers read as plain words in Profile's Routines list, while its
    // file keeps them as they are.
    let app = harness.state_mut().app_mut();
    app.update_orb(
        &meetings.id,
        app_core::AiOrbChanges {
            title: None,
            instructions: Some("Turn meetings into tasks.\n".to_owned()),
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
            .query_by_role_and_label(Role::List, "Routines")
            .is_some_and(|list| {
                list.query_all(By::new().role(Role::ListItem))
                    .filter_map(|node| node.accesskit_node().label())
                    .collect::<Vec<_>>()
                    == ["When a meeting ends", "Weekdays at 8:30"]
            })
    });
    assert!(orb_file(&opened.root, "Meetings").contains("- schedule 30 8 * * 1-5"));
    let harness = &mut opened.harness;

    // A model that takes no effort has no menu for it, and the choice stays
    // for the next model.
    pick_model(harness, "Meetings", "Local", "llama3");
    wait_until(harness, |_| {
        orb_file(&opened.root, "Meetings").contains("model: llama3")
    });
    assert!(orb_file(&opened.root, "Meetings").contains("effort: max"));
    let harness = &mut opened.harness;
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::ComboBox, "Effort")
            .is_none()
    });
}

/// Where nobody says which effort a provider uses by itself, the menu says
/// Default, and goes back to it.
#[test]
fn a_model_without_a_known_effort_starts_at_default() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let app = harness.state_mut().app_mut();
    app.save_ai_provider(app_core::AiProviderInput {
        id: None,
        name: "Neuralwatt".into(),
        kind: "openai".into(),
        model: "kimi-k3.1-pro".into(),
        endpoint: Some("https://api.neuralwatt.com/v1/".into()),
        enabled: true,
        key: Some("test".into()),
        context_window: None,
        shown_models: None,
        hidden_models: None,
    })
    .unwrap();
    app.create_orb("Meetings").unwrap();
    wait_until(harness, |harness| orbs(harness).len() == 1);
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings")
        .click();
    settle(harness);
    pick_model(harness, "Meetings", "Neuralwatt", "Kimi K3.1 Pro");
    let shows = |harness: &Ui, level: &str| {
        harness
            .query_by_role_and_label(Role::ComboBox, "Effort")
            .is_some_and(|effort| effort.value().as_deref() == Some(level))
    };
    wait_until(harness, |harness| shows(harness, "Default"));
    pick(harness, "Effort", "High");
    wait_until(harness, |harness| shows(harness, "High"));
    pick(harness, "Effort", "Default");
    wait_until(harness, |harness| shows(harness, "Default"));
    assert!(!orb_file(&opened.root, "Meetings").contains("effort: high"));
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
        .query_all(By::new().role(Role::Button).label("New Orb"))
        .next()
        .unwrap()
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::TextInput, "Orb name")
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::TextInput, "Orb name")
        .type_text("Meetings");
    settle(harness);
    press(harness, Key::Enter);
    wait_until(harness, |harness| orbs(harness) == ["Meetings"]);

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
    wait_until(harness, |harness| orbs(harness) == ["Meetings"]);

    // Another member's device widens the Orb and signs for it.
    let path = opened.root.join("Orbs/Meetings/Meetings.md");
    let widened = std::fs::read_to_string(&path)
        .unwrap()
        .replace("network: []", "network:\n- api.github.com");
    std::fs::write(&path, &widened).unwrap();
    let (grant, bytes) = app_core::grants::testing::grant_from(
        &opened.root,
        "Orbs/Meetings/Meetings.md",
        2,
        9,
        [0xb2; 16],
    );
    std::fs::write(opened.root.join(grant), bytes).unwrap();
    let harness = &mut opened.harness;
    harness.state_mut().app_mut().rescan();
    wait_until(harness, |harness| orbs(harness) == ["Meetings, Review"]);
    assert!(harness.query_by_role(Role::AlertDialog).is_none());

    // The inline permission card inside its conversation shows why, lists
    // the new capability, and lets you allow directly with no modal sheet.
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings, Review")
        .click();
    settle(harness);
    assert!(
        harness
            .query_by_role_and_label(Role::List, "Waiting for you")
            .is_none()
    );
    let waits = harness
        .get_by_role(Role::Log)
        .get_by_role_and_label(Role::Group, "Allow Meetings to run?, Meetings");
    waits.get_by_label("Someone changed what it can do.");
    waits
        .get_by_role_and_label(Role::List, "Changes")
        .get_by_role_and_label(Role::ListItem, "Reach api.github.com");
    waits.get_by_role_and_label(Role::Button, "Don't allow");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    waits.get_by_role_and_label(Role::Button, "Allow").click();
    settle(harness);
    wait_until(harness, |harness| {
        harness.query_by_role(Role::Dialog).is_none()
            && harness.query_by_role(Role::AlertDialog).is_none()
            && orbs(harness) == ["Meetings"]
    });
    // Yours, theirs, and the one Allow signed.
    assert_eq!(grant_files(&opened.root, &created.id), 3);
}

/// A run record of the Orb `orb` started by `started_by` at `created`,
/// ended as `status`.
fn run_record(orb: &str, run: &str, started_by: &str, status: &str, created: &str) -> String {
    format!(
        "---\nid: {run}\ntype: orb-run\norb_id: {orb}\n\
         chat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\nstarted_by: {started_by}\n\
         status: {status}\ncreated: {created}\nupdated: {created}\n---\n"
    )
}

#[test]
fn the_activity_list_shows_runs_newest_first_with_what_started_each_and_how_it_ended() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let meetings = harness
        .state_mut()
        .app_mut()
        .create_orb("Meetings")
        .unwrap();
    let runs = opened.root.join("Orbs/Meetings/Runs/2026-12-12");
    std::fs::create_dir_all(&runs).unwrap();
    for (run, started_by, status, created) in [
        (
            "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8a",
            "schedule",
            "succeeded",
            "2026-12-12T08:30:00Z",
        ),
        (
            "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b",
            "you",
            "failed",
            "2026-12-12T10:00:00Z",
        ),
        (
            "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8d",
            "event",
            "interrupted",
            "2026-12-12T09:00:00Z",
        ),
    ] {
        std::fs::write(
            runs.join(format!("{run}.md")),
            run_record(&meetings.id, run, started_by, status, created),
        )
        .unwrap();
    }
    let harness = &mut opened.harness;
    // Its last run failed, and the sidebar says so after its name.
    wait_until(harness, |harness| orbs(harness) == ["Meetings, Failed"]);
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings, Failed")
        .click();
    settle(harness);
    if expanded(harness, "Meetings") == Some(false) {
        harness
            .get_by_role_and_label(Role::Button, "Meetings")
            .click();
        settle(harness);
    }
    harness
        .get_by_role_and_label(Role::Complementary, "Meetings")
        .get_by_role_and_label(Role::Button, "Activity")
        .click();
    settle(harness);
    let shown = |harness: &Ui| -> Vec<(String, String)> {
        harness
            .query_by_role_and_label(Role::ListBox, "Runs")
            .map(|list| {
                list.query_all(By::new().role(Role::ListBoxOption))
                    .map(|node| {
                        let node = node.accesskit_node();
                        (
                            node.label().unwrap_or_default(),
                            node.description().unwrap_or_default(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    // The list draws the rows in view, and it's under the Orb's settings.
    harness.set_size(egui::vec2(1200.0, 1200.0));
    wait_until(harness, |harness| shown(harness).len() == 3);
    let shown = shown(harness);
    let started: Vec<&str> = shown.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(started, ["You", "Event", "Schedule"], "{shown:?}");
    for ((_, detail), status) in shown.iter().zip(["Failed", "Stopped", "Done"]) {
        assert!(detail.starts_with(status), "{shown:?}");
    }
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn the_model_picker_lists_recent_models_then_each_providers_under_its_name() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .set_ai_client(std::sync::Arc::new(Answering));
    support::kit::open_page(harness, "Chat");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Ask anything")
            .is_some()
    });
    let form = harness.get_by_role_and_label(Role::Form, "Ask anything");
    form.get_by_role_and_label(Role::MultilineTextInput, "Ask anything")
        .focus();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Ask anything")
        .type_text("Plan the beds");
    settle(harness);
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        harness
            .query_all(By::new().role(Role::Label))
            .any(|label| label.accesskit_node().value().as_deref() == Some("Noted."))
    });

    harness
        .get_by_role_and_label(Role::Form, "Ask anything")
        .get_by_role_and_label(Role::ComboBox, "Model")
        .click();
    settle(harness);

    // Recent names each model's provider; then each provider's models
    // follow under its name, in the order Settings lists them.
    let sections = model_sections(harness);
    let headings: Vec<&str> = sections
        .iter()
        .map(|(heading, _)| heading.as_str())
        .collect();
    assert_eq!(headings, ["Recent", "Local", "Claude"]);
    assert_eq!(sections[0].1, ["llama3"]);
    assert_eq!(sections[1].1, ["llama3"]);
    assert!(!sections[2].1.is_empty());
    let listbox = harness.get_by_role_and_label(Role::ListBox, "Model");
    let recent = listbox
        .get_by_role_and_label(Role::Group, "Recent")
        .get_by_role_and_label(Role::ListBoxOption, "llama3");
    assert_eq!(
        recent.accesskit_node().description().as_deref(),
        Some("Local")
    );
    assert_eq!(recent.accesskit_node().is_selected(), Some(true));
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Typing a provider's name keeps its section.
    harness
        .input_mut()
        .events
        .push(Event::Text("claude".to_owned()));
    settle(harness);
    let sections = model_sections(harness);
    assert_eq!(sections[0].0, "Claude");
    assert!(
        sections[0].1.contains(&"Claude Opus 5.6".to_owned()),
        "{sections:?}"
    );
    press(harness, Key::Escape);
    assert!(
        harness
            .query_by_role_and_label(Role::ListBox, "Model")
            .is_none()
    );
}

/// The default Orb, which holds plain chats' model and effort.
fn default_orb(harness: &Ui) -> app_core::AiOrb {
    harness
        .state()
        .app()
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.id == "orb_00000000000000000000000000")
        .expect("the default Orb")
}

#[test]
fn a_model_and_an_effort_picked_in_chats_message_box_reach_the_default_orb() {
    let Some(mut opened) = opened() else {
        return;
    };
    let claude = opened.claude.clone();
    let harness = &mut opened.harness;
    support::kit::open_page(harness, "Chat");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Ask anything")
            .is_some()
    });
    assert!(harness.query_by_role(Role::Complementary).is_none());
    harness
        .get_by_role_and_label(Role::Form, "Ask anything")
        .get_by_role_and_label(Role::ComboBox, "Model")
        .click();
    settle(harness);
    harness
        .input_mut()
        .events
        .push(Event::Text("opus 5.6".to_owned()));
    settle(harness);
    harness
        .get_by_role_and_label(Role::ListBox, "Model")
        .get_by_role_and_label(Role::Group, "Claude")
        .get_by_role_and_label(Role::ListBoxOption, "Claude Opus 5.6")
        .click();
    // The popup stays open, and the model's efforts show in it.
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::RadioGroup, "Effort")
            .is_some()
    });
    assert_eq!(
        default_orb(harness).model.as_deref(),
        Some("claude-opus-5-6")
    );
    assert_eq!(
        default_orb(harness).provider.as_deref(),
        Some(claude.as_str())
    );
    harness
        .get_by_role_and_label(Role::RadioGroup, "Effort")
        .get_by_role_and_label(Role::RadioButton, "Extra high")
        .click();
    wait_until(harness, |harness| {
        let level = harness.state().app().orb_level(&default_orb(harness).id);
        level.unwrap() == Some(AiEffortLevel::ExtraHigh)
    });
    assert!(
        harness
            .query_by_role_and_label(Role::ListBox, "Model")
            .is_some()
    );
    press(harness, Key::Escape);
    settle(harness);
    let model = harness
        .get_by_role_and_label(Role::Form, "Ask anything")
        .get_by_role_and_label(Role::ComboBox, "Model")
        .value();
    assert_eq!(
        model.as_deref(),
        Some("Claude / Claude Opus 5.6 Extra high")
    );
}

#[test]
fn a_model_noura_cant_save_says_why_and_the_message_box_keeps_the_old_one() {
    let Some(mut opened) = opened() else {
        return;
    };
    // A folder where the setting's file goes, so no save replaces it.
    let settings = opened._folders.0.path().join("ai/default-orb.json");
    std::fs::create_dir_all(settings.join("held")).unwrap();
    let harness = &mut opened.harness;
    support::kit::open_page(harness, "Chat");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Ask anything")
            .is_some()
    });
    let model = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Form, "Ask anything")
            .get_by_role_and_label(Role::ComboBox, "Model")
            .value()
    };
    assert_eq!(model(harness).as_deref(), Some("Local / llama3"));
    harness
        .get_by_role_and_label(Role::Form, "Ask anything")
        .get_by_role_and_label(Role::ComboBox, "Model")
        .click();
    settle(harness);
    harness
        .input_mut()
        .events
        .push(Event::Text("opus 5.6".to_owned()));
    settle(harness);
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Claude Opus 5.6")
        .click();
    wait_until(harness, |harness| {
        harness.query_all(By::new().role(Role::Label)).any(|label| {
            label
                .accesskit_node()
                .value()
                .is_some_and(|text| text.contains("couldn't save"))
        })
    });
    settle(harness);
    assert_eq!(model(harness).as_deref(), Some("Local / llama3"));
}

/// The Markdown files under `root` that hold a chat.
fn chat_files(root: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "md")
                && std::fs::read_to_string(&path).is_ok_and(|text| text.contains("type: chat\n"))
            {
                let relative = path.strip_prefix(root).unwrap();
                found.push(relative.to_string_lossy().into_owned());
            }
        }
    }
    found
}

#[test]
fn an_orbs_message_box_holds_no_model_or_access_and_its_chat_shows_a_bare_one_in_chat() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .set_ai_client(std::sync::Arc::new(Answering));
    harness
        .state_mut()
        .app_mut()
        .create_orb("Meetings")
        .unwrap();
    wait_until(harness, |harness| orbs(harness).len() == 1);
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings")
        .click();
    settle(harness);
    // The Orb keeps its model and its access directly in its side panel, and
    // its message box holds neither.
    let form = harness.get_by_role_and_label(Role::Form, "Message Meetings");
    assert!(form.query_by_role(Role::ComboBox).is_none());
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, "Meetings")
            .is_some_and(|panel| {
                panel
                    .query_by_role_and_label(Role::ComboBox, "Model")
                    .is_some()
            })
    });
    let panel = harness.get_by_role_and_label(Role::Complementary, "Meetings");
    panel.get_by_role_and_label(Role::ComboBox, "Access");

    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Message Meetings")
        .focus();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Message Meetings")
        .type_text("Plan the week");
    settle(harness);
    press(harness, Key::Enter);
    // The file takes its title from the message, so wait for the answer.
    wait_until(harness, |harness| {
        harness
            .query_all(By::new().role(Role::Label))
            .any(|label| label.accesskit_node().value().as_deref() == Some("Noted."))
    });
    let chat = chat_files(&opened.root).remove(0);
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .open_file(&chat, app_core::OpenAs::Kept);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Open chat")
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::Button, "Open chat")
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Ask anything")
            .is_some()
            && harness
                .query_all(By::new().role(Role::Label))
                .any(|label| label.accesskit_node().value().as_deref() == Some("Plan the week"))
    });
    let form = harness.get_by_role_and_label(Role::Form, "Ask anything");
    assert!(form.query_by_role(Role::ComboBox).is_none());
}

#[test]
fn an_orbs_answer_ends_in_copy_with_its_details() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let app = harness.state_mut().app_mut();
    app.set_ai_client(std::sync::Arc::new(Answering));
    app.create_orb("Meetings").unwrap();
    wait_until(harness, |harness| orbs(harness).len() == 1);
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings")
        .click();
    settle(harness);
    for answers in 1..=2 {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Message Meetings")
            .focus();
        settle(harness);
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Message Meetings")
            .type_text("Plan the week");
        settle(harness);
        press(harness, Key::Enter);
        wait_until(harness, |harness| {
            harness
                .query_all_by_role_and_label(Role::Button, "Copy")
                .count()
                == answers
        });
    }
    for copy in harness.query_all_by_role_and_label(Role::Button, "Copy") {
        let details = copy.accesskit_node().description().unwrap_or_default();
        assert_eq!(details.split(" \u{b7} ").count(), 3, "{details}");
        assert!(details.starts_with("llama3 \u{b7} "), "{details}");
    }
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn new_chat_opens_clean_chat_chrome() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    support::kit::open_page(harness, "Chat");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "New chat")
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::Button, "New chat")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Ask anything")
            .is_some()
            && harness
                .query_by_role_and_label(Role::Log, "New chat")
                .is_some()
    });
    let draft = harness
        .get_by_role_and_label(Role::ListBox, "Chats")
        .get_by_role_and_label(Role::ListBoxOption, "New chat");
    assert_eq!(draft.accesskit_node().is_selected(), Some(true));
}

/// A provider that calls `suggest_routine` once, then says "Done.".
struct SuggestsRoutine;

impl AiStreamer for SuggestsRoutine {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = app_core::ai_client::Result<AiProviderEventStream>> + Send + '_>>
    {
        let already_called = request
            .messages
            .iter()
            .any(|message| message.role == "tool");
        Box::pin(async move {
            let events = if already_called {
                vec![
                    AiProviderStreamEvent::TextDelta("All set.".to_owned()),
                    AiProviderStreamEvent::Completed {
                        usage: None,
                        stop_reason: None,
                        tool_calls: Vec::new(),
                    },
                ]
            } else {
                vec![AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: Some(app_core::ai_client::AiStopReason::ToolCall {
                        raw: "tool_use".to_owned(),
                    }),
                    tool_calls: vec![app_core::ai_client::AiToolCall {
                        call_id: "call_routine_1".to_owned(),
                        name: "suggest_routine".to_owned(),
                        arguments: serde_json::json!({
                            "title": "Morning check",
                            "when": "weekdays at 9:00",
                            "task": "List the tasks due today."
                        }),
                    }],
                }]
            };
            let stream: AiProviderEventStream =
                Box::pin(futures::stream::iter(events.into_iter().map(Ok)));
            Ok(stream)
        })
    }
}

#[test]
fn a_new_orb_is_told_what_to_do_and_then_takes_a_routine() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .set_ai_client(std::sync::Arc::new(SuggestsRoutine));
    harness
        .state_mut()
        .app_mut()
        .create_orb("Meetings")
        .unwrap();
    wait_until(harness, |harness| orbs(harness).len() == 1);
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, "Meetings")
            .is_some()
    });
    let panel = harness.get_by_role_and_label(Role::Complementary, "Meetings");
    // Profile shows About, Suggested ("Create a routine"), and Model/Access
    // directly in the panel, with Routines hidden while empty.
    let name = panel.get_by_role_and_label(Role::TextInput, "Name");
    let about = panel.get_by_role_and_label(Role::MultilineTextInput, WHAT_TO_DO);
    assert!(name.rect().bottom() <= about.rect().top());
    assert!(
        panel
            .query_by_role_and_label(Role::Heading, "Routines")
            .is_none()
    );
    panel.get_by_role_and_label(Role::ComboBox, "Model");
    panel.get_by_role_and_label(Role::ComboBox, "Access");
    let browser = panel.get_by_role_and_label(Role::Switch, "Browser");
    assert_eq!(
        browser.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    browser.click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, "Meetings")
            .and_then(|panel| panel.query_by_role_and_label(Role::Switch, "Browser"))
            .is_some_and(|switch| {
                switch.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
            })
    });
    harness
        .get_by_role_and_label(Role::Complementary, "Meetings")
        .get_by_role_and_label(Role::Switch, "Browser")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, "Meetings")
            .and_then(|panel| panel.query_by_role_and_label(Role::Switch, "Browser"))
            .is_some_and(|switch| {
                switch.accesskit_node().toggled() == Some(egui::accesskit::Toggled::False)
            })
    });
    let panel = harness.get_by_role_and_label(Role::Complementary, "Meetings");
    panel.get_by_role_and_label(Role::Heading, "Suggested");
    panel.get_by_role_and_label(Role::Button, "Hide");
    panel.get_by_role_and_label(Role::Button, "Close");

    // Clicking "Create a routine" starts a routine conversationally, even
    // while About is empty.
    panel
        .get_by_role_and_label(Role::Button, "Create a routine")
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Allow")
            .is_some()
    });
    harness.get_by_role_and_label(Role::Button, "Allow").click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::List, "Routines")
            .is_some_and(|list| {
                list.query_all(By::new().role(Role::ListItem))
                    .filter_map(|node| node.accesskit_node().label())
                    .collect::<Vec<_>>()
                    == ["Morning check"]
            })
    });
    // Quiet centered milestone renders in the thread, Suggested disappears,
    // and the Orb stays Idle with its About body untouched.
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Label, "Created routine Morning check")
            .is_some()
    });
    let panel = harness.get_by_role_and_label(Role::Complementary, "Meetings");
    assert!(
        panel
            .query_by_role_and_label(Role::Heading, "Suggested")
            .is_none()
    );
    let file = orb_file(&opened.root, "Meetings");
    assert!(file.contains("title: Morning check"), "{file}");
    assert!(file.contains("trigger: schedule 0 9 * * 1-5"), "{file}");
    assert!(file.contains("enabled: true"), "{file}");
    assert!(file.ends_with("---\n"), "{file}");

    // Toggling the routine switch off and back on signs silently.
    panel
        .get_by_role_and_label(Role::Switch, "Morning check")
        .click();
    wait_until(harness, |_| {
        orb_file(&opened.root, "Meetings").contains("enabled: false")
    });
    let harness = &mut opened.harness;
    assert!(harness.state().app().orb_review().is_none());
    harness
        .get_by_role_and_label(Role::Complementary, "Meetings")
        .get_by_role_and_label(Role::Switch, "Morning check")
        .click();
    wait_until(harness, |_| {
        orb_file(&opened.root, "Meetings").contains("enabled: true")
    });

    // Removing the routine hides Routines and brings Suggested back.
    let harness = &mut opened.harness;
    harness
        .get_by_role_and_label(Role::Button, "Remove Morning check")
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::List, "Routines")
            .is_none()
            && harness
                .query_by_role_and_label(Role::Heading, "Suggested")
                .is_some()
    });

    // Hide dismisses Suggested, and Close `×` closes the side panel.
    harness
        .get_by_role_and_label(Role::Complementary, "Meetings")
        .get_by_role_and_label(Role::Button, "Hide")
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Heading, "Suggested")
            .is_none()
    });
    harness
        .get_by_role_and_label(Role::Complementary, "Meetings")
        .get_by_role_and_label(Role::Button, "Close")
        .click();
    settle(harness);
    assert_eq!(expanded(harness, "Meetings"), Some(false));
    assert!(harness.query_by_role(Role::Complementary).is_none());
}

/// The field for what an Orb should do (About).
const WHAT_TO_DO: &str = "Add a description";

#[test]
fn what_an_orb_should_do_never_overwrites_a_change_made_elsewhere() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .create_orb("Meetings")
        .unwrap();
    wait_until(harness, |harness| orbs(harness).len() == 1);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::MultilineTextInput, WHAT_TO_DO)
            .is_some()
    });
    let field = what_to_do_node(harness);
    support::orbs::write(harness, WHAT_TO_DO, "Mine.");

    // Another app writes the file before Noura looks at it again.
    let path = opened.root.join("Orbs/Meetings/Meetings.md");
    let mut file = std::fs::read_to_string(&path).unwrap();
    file.push_str("Theirs.\n");
    std::fs::write(&path, file).unwrap();
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Message Meetings")
        .focus();

    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::MultilineTextInput, WHAT_TO_DO)
            .and_then(|field| field.value())
            .is_some_and(|text| text == "Theirs.")
    });
    assert!(orb_file(&opened.root, "Meetings").ends_with("---\nTheirs.\n"));

    // Text sent just before the field showed theirs arrives after it.
    let field = app_core::Field {
        node: field,
        value: app_core::InputValue::Multiline("Late.".to_owned()),
    };
    harness.state_mut().app_mut().send_plugin_event(
        &app_core::PluginPlace::Page("plugin:orbs:orbs".to_owned()),
        &app_core::PluginEvent::Changed(field),
    );
    wait_until(harness, |harness| {
        harness
            .query_by_label("The Orb changed elsewhere. Showing the latest version.")
            .is_some()
    });
    assert!(orb_file(&opened.root, "Meetings").ends_with("---\nTheirs.\n"));
}

/// The ID of the field for what the open Orb should do.
fn what_to_do_node(harness: &Ui) -> String {
    fn find(node: &app_core::ViewNode) -> Option<String> {
        if let app_core::ViewKind::Editable { label, .. } = &node.kind
            && label == WHAT_TO_DO
        {
            return Some(node.id.clone());
        }
        node.children.iter().find_map(find)
    }
    let frame = harness.state().app().plugin_frame();
    let view = frame.page("plugin:orbs:orbs").unwrap().as_ref().unwrap();
    find(view.root()).expect("the panel draws the field")
}

#[test]
fn what_you_wrote_for_an_orb_stays_when_you_choose_another() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    for name in ["Garden", "Meetings"] {
        harness.state_mut().app_mut().create_orb(name).unwrap();
    }
    wait_until(harness, |harness| orbs(harness).len() == 2);
    choose_orb(harness, "Garden");
    support::orbs::write(harness, WHAT_TO_DO, "Water the plants.");
    choose_orb(harness, "Meetings");
    wait_until(harness, |_| {
        orb_file(&opened.root, "Garden").ends_with("---\nWater the plants.\n")
    });
    assert!(!orb_file(&opened.root, "Meetings").contains("Water"));
}

/// Choose the Orb `name` in the list and wait for its panel.
fn choose_orb(harness: &mut Ui, name: &str) {
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, name)
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, name)
            .is_some_and(|panel| {
                panel
                    .query_by_role_and_label(Role::MultilineTextInput, WHAT_TO_DO)
                    .is_some()
            })
    });
}

#[test]
fn right_clicking_orbs_opens_context_menus() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .create_orb("Meetings")
        .unwrap();
    wait_until(harness, |harness| orbs(harness) == ["Meetings"]);

    // Custom Orb: Settings opens its panel.
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings")
        .click_secondary();
    settle(harness);
    harness
        .get_by_label("Orb options")
        .get_by_role_and_label(Role::MenuItem, "Settings")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, "Meetings")
            .is_some()
    });

    // Pause and Resume toggle state.
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings")
        .click_secondary();
    settle(harness);
    harness
        .get_by_label("Orb options")
        .get_by_role_and_label(Role::MenuItem, "Pause")
        .click();
    wait_until(harness, |harness| orbs(harness) == ["Meetings, Paused"]);
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings, Paused")
        .click_secondary();
    settle(harness);
    harness
        .get_by_label("Orb options")
        .get_by_role_and_label(Role::MenuItem, "Resume")
        .click();
    wait_until(harness, |harness| orbs(harness) == ["Meetings"]);

    // Rename edits inline.
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings")
        .click_secondary();
    settle(harness);
    harness
        .get_by_label("Orb options")
        .get_by_role_and_label(Role::MenuItem, "Rename")
        .click();
    settle(harness);
    let field = harness.get_by_role_and_label(Role::TextInput, "Orb name");
    assert!(field.is_focused());
    field.type_text(" Notes");
    settle(harness);
    press(harness, Key::Enter);
    wait_until(harness, |harness| orbs(harness) == ["Meetings Notes"]);

    // Delete removes the Orb.
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Meetings Notes")
        .click_secondary();
    settle(harness);
    harness
        .get_by_label("Orb options")
        .get_by_role_and_label(Role::MenuItem, "Delete")
        .click();
    wait_until(harness, |harness| orbs(harness).is_empty());
}

/// An Orb's settings show beside its chat when Orbs starts again, and stay
/// closed once you close them.
#[test]
fn an_orbs_settings_show_when_noura_starts_again() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    // Written by no click in the page, as an Orb from before is.
    harness
        .state_mut()
        .app_mut()
        .create_orb("Meetings")
        .unwrap();
    wait_until(harness, |harness| orbs(harness) == ["Meetings"]);
    settle(harness);
    assert_eq!(expanded(harness, "Meetings"), Some(true));
    harness.get_by_role_and_label(Role::Complementary, "Meetings");
    harness
        .get_by_role_and_label(Role::Button, "Meetings")
        .click();
    settle(harness);
    assert_eq!(expanded(harness, "Meetings"), Some(false));
}

/// A name or instructions you leave with a click on another Orb go to the
/// one you typed them in, whether you typed in its panel or in its row.
#[test]
fn what_you_type_for_an_orb_stays_its_own_when_you_click_another() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    for name in ["Garden", "Meetings"] {
        harness.state_mut().app_mut().create_orb(name).unwrap();
    }
    wait_until(harness, |harness| orbs(harness).len() == 2);
    let mut names = ["Garden".to_owned(), "Meetings".to_owned()];
    let ids: Vec<String> = names.iter().map(|name| id_of(&opened.root, name)).collect();
    for (turn, own) in [0, 1, 0, 1].into_iter().enumerate() {
        let other = names[1 - own].clone();
        choose_orb(harness, &names[own]);
        let typed = format!("Renamed {turn}");
        if turn < 2 {
            harness
                .get_by_role_and_label(Role::TextInput, "Name")
                .click();
        } else {
            harness
                .get_by_role_and_label(Role::ListBox, "Orbs")
                .get_by_role_and_label(Role::ListBoxOption, &names[own])
                .click_secondary();
            settle(harness);
            harness
                .get_by_role_and_label(Role::MenuItem, "Rename")
                .click();
        }
        settle(harness);
        press_with(harness, Modifiers::COMMAND, Key::A);
        harness.event(egui::Event::Text(typed.clone()));
        settle(harness);
        choose_orb(harness, &other);
        names[own] = typed;
        wait_until(harness, |harness| {
            let mut shown = orbs(harness);
            let mut names = names.to_vec();
            shown.sort();
            names.sort();
            shown == names
        });
        for (id, name) in ids.iter().zip(&names) {
            assert_eq!(&id_of(&opened.root, name), id);
        }
    }
}

/// A name or instructions you still type go to their Orb when you open another
/// page, and before the window closes.
#[test]
fn what_you_still_type_for_an_orb_is_saved_when_you_leave() {
    for closes in [false, true] {
        for renames in [false, true] {
            let Some(mut opened) = opened() else {
                return;
            };
            let harness = &mut opened.harness;
            for name in ["Garden", "Meetings"] {
                harness.state_mut().app_mut().create_orb(name).unwrap();
            }
            wait_until(harness, |harness| orbs(harness).len() == 2);
            choose_orb(harness, "Garden");
            let id = id_of(&opened.root, "Garden");
            let other = orb_file(&opened.root, "Meetings");
            let (role, label) = if renames {
                (Role::TextInput, "Name")
            } else {
                (Role::MultilineTextInput, WHAT_TO_DO)
            };
            harness.get_by_role_and_label(role, label).click();
            settle(harness);
            press_with(harness, Modifiers::COMMAND, Key::A);
            harness.event(Event::Text("Water the plants".to_owned()));
            settle(harness);
            let saved = || {
                if renames {
                    orb_file(&opened.root, "Water the plants").contains(&id)
                } else {
                    orb_file(&opened.root, "Garden").ends_with("---\nWater the plants\n")
                }
            };
            assert!(!saved());
            if closes {
                harness.state_mut().close_window();
                let start = Instant::now();
                while !harness.state().is_closed() {
                    assert!(start.elapsed() < Duration::from_secs(30), "it never closed");
                    harness.step();
                }
                assert!(saved(), "renames: {renames}");
            } else {
                harness.get_by_role_and_label(Role::Link, "Files").click();
                wait_until(harness, |_| saved());
            }
            assert_eq!(orb_file(&opened.root, "Meetings"), other);
        }
    }
}

/// The name you type for an Orb in the sidebar goes to it when you open
/// another page, whatever its file holds by then.
#[test]
fn an_orbs_name_you_still_type_in_the_sidebar_is_saved_when_you_leave_the_page() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    for name in ["Garden", "Meetings"] {
        harness.state_mut().app_mut().create_orb(name).unwrap();
    }
    wait_until(harness, |harness| orbs(harness).len() == 2);
    let id = id_of(&opened.root, "Garden");
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Garden")
        .click_secondary();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "Rename")
        .click();
    settle(harness);
    press_with(harness, Modifiers::COMMAND, Key::A);
    harness.event(Event::Text("Water the plants".to_owned()));
    settle(harness);
    harness.get_by_role_and_label(Role::Link, "Files").click();
    let saved = |root: &std::path::Path| {
        let file = root.join("Orbs/Water the plants/Water the plants.md");
        std::fs::read_to_string(file).is_ok_and(|text| text.contains(&id))
    };
    wait_until(harness, |_| saved(&opened.root));
    assert!(harness.state().app().notice().is_none());
}

/// With one window, a name you still type in the sidebar, for an Orb or a new
/// one, is saved however you leave.
#[test]
fn an_orbs_name_you_still_type_is_saved_however_you_leave() {
    for renames in [true, false] {
        for goes in own_object::ways_out() {
            let Some(mut opened) = opened() else {
                return;
            };
            let harness = &mut opened.harness;
            harness.state_mut().app_mut().create_orb("Garden").unwrap();
            wait_until(harness, |harness| orbs(harness).len() == 1);
            let id = id_of(&opened.root, "Garden");
            if renames {
                harness
                    .get_by_role_and_label(Role::ListBox, "Orbs")
                    .get_by_role_and_label(Role::ListBoxOption, "Garden")
                    .click_secondary();
                settle(harness);
                harness
                    .get_by_role_and_label(Role::MenuItem, "Rename")
                    .click();
            } else {
                harness
                    .query_all(By::new().role(Role::Button).label("New Orb"))
                    .next()
                    .unwrap()
                    .click();
            }
            wait_until(harness, |harness| {
                harness
                    .query_by_role_and_label(Role::TextInput, "Orb name")
                    .is_some()
            });
            settle(harness);
            press_with(harness, Modifiers::COMMAND, Key::A);
            harness.event(Event::Text("Water the plants".to_owned()));
            settle(harness);
            let file = opened
                .root
                .join("Orbs/Water the plants/Water the plants.md");
            let what = if renames { "Rename" } else { "New Orb" };
            own_object::go_with_a_name(harness, goes, what, || {
                std::fs::read_to_string(&file).is_ok_and(|text| text.contains(&id) == renames)
            });
        }
    }
}

/// Another app puts back exactly what the Orb should do from before you
/// changed it. The field shows that, and going in and out changes nothing.
#[test]
fn instructions_another_app_put_back_show_and_stay() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness.state_mut().app_mut().create_orb("Garden").unwrap();
    wait_until(harness, |harness| orbs(harness).len() == 1);
    choose_orb(harness, "Garden");
    let write = |harness: &mut Ui, text: &str| {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, WHAT_TO_DO)
            .click();
        settle(harness);
        press_with(harness, Modifiers::COMMAND, Key::A);
        harness.event(Event::Text(text.to_owned()));
        settle(harness);
        press(harness, Key::Tab);
        let ends = format!("---\n{text}\n");
        wait_until(harness, |_| {
            orb_file(&opened.root, "Garden").ends_with(&ends)
        });
        settle(harness);
    };
    let shows = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, WHAT_TO_DO)
            .value()
    };
    write(harness, "First.");
    let first = orb_file(&opened.root, "Garden");
    write(harness, "Second.");
    std::fs::write(opened.root.join("Orbs/Garden/Garden.md"), &first).unwrap();
    settle(harness);
    wait_until(harness, |harness| {
        shows(harness).as_deref() != Some("Second.")
    });
    assert_eq!(shows(harness).as_deref(), Some("First."));
    harness
        .get_by_role_and_label(Role::MultilineTextInput, WHAT_TO_DO)
        .click();
    settle(harness);
    press(harness, Key::Tab);
    settle(harness);
    assert_eq!(orb_file(&opened.root, "Garden"), first);
}

/// The page of an approved Orb named Garden, or of one that waits for review
/// since another member's device widened it.
fn garden(waits: bool) -> Option<Opened> {
    let mut opened = opened()?;
    let harness = &mut opened.harness;
    harness.state_mut().app_mut().create_orb("Garden").unwrap();
    wait_until(harness, |harness| orbs(harness) == ["Garden"]);
    if waits {
        let path = "Orbs/Garden/Garden.md";
        let widened =
            orb_file(&opened.root, "Garden").replace("network: []", "network:\n- api.github.com");
        std::fs::write(opened.root.join(path), widened).unwrap();
        let (grant, bytes) =
            app_core::grants::testing::grant_from(&opened.root, path, 2, 9, [0xb2; 16]);
        std::fs::write(opened.root.join(grant), bytes).unwrap();
        harness.state_mut().app_mut().rescan();
        wait_until(harness, |harness| orbs(harness) == ["Garden, Review"]);
    }
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(
            Role::ListBoxOption,
            if waits { "Garden, Review" } else { "Garden" },
        )
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::MultilineTextInput, WHAT_TO_DO)
            .is_some()
    });
    settle(harness);
    Some(opened)
}

/// What the field for what the Orb should do shows.
fn instructions(harness: &Ui) -> Option<String> {
    harness
        .get_by_role_and_label(Role::MultilineTextInput, WHAT_TO_DO)
        .value()
}

/// Go into that field and type `text` in place of what it holds, or nothing.
fn type_instructions(harness: &mut Ui, text: Option<&str>) {
    harness
        .get_by_role_and_label(Role::MultilineTextInput, WHAT_TO_DO)
        .click();
    settle(harness);
    if let Some(text) = text {
        press_with(harness, Modifiers::COMMAND, Key::A);
        harness.event(Event::Text(text.to_owned()));
        settle(harness);
    }
}

/// You type what the Orb should do and change its file in another app: that
/// change stays, and the notice holds your text. It's the same when the file
/// changes while Noura stays in front, seen or not before you leave the field.
#[test]
fn instructions_you_still_type_wait_in_the_notice_when_another_app_changes_them() {
    for waits in [false, true] {
        for (behind, leaves) in [(true, false), (false, false), (false, true)] {
            let Some(mut opened) = garden(waits) else {
                return;
            };
            let harness = &mut opened.harness;
            type_instructions(harness, Some("Mine."));
            if behind {
                harness.input_mut().focused = false;
                settle(harness);
            }
            let theirs = orb_file(&opened.root, "Garden") + "Theirs.\n";
            std::fs::write(opened.root.join("Orbs/Garden/Garden.md"), &theirs).unwrap();
            if leaves {
                press(harness, Key::Tab);
            }
            wait_until(harness, |harness| {
                instructions(harness).as_deref() == Some("Theirs.")
            });
            settle(harness);
            let case = format!("waits: {waits}, behind: {behind}, leaves: {leaves}");
            assert_eq!(orb_file(&opened.root, "Garden"), theirs, "{case}");
            let app = harness.state().app();
            assert_eq!(app.notice_text(), Some("Mine."), "{case}");
            let notice = app.notice().unwrap();
            assert_eq!(notice.title, "Your text wasn't saved", "{case}");
        }
    }
}

/// The same when the system ends Noura before you leave the field, with the
/// notice showing or not: it shows again at the next start.
#[test]
fn instructions_an_orb_didnt_take_wait_for_the_next_start() {
    for (waits, told) in [(false, false), (false, true), (true, true)] {
        let Some(mut opened) = garden(waits) else {
            return;
        };
        let harness = &mut opened.harness;
        type_instructions(harness, Some("Mine."));
        let theirs = orb_file(&opened.root, "Garden") + "Theirs.\n";
        let own = opened.root.join("Orbs/Garden/Garden.md");
        std::fs::write(&own, &theirs).unwrap();
        if told {
            wait_until(harness, |ui| ui.state().app().notice_text().is_some());
        }
        let app_data = opened._folders.0.path();
        own_object::waits_for_the_next_start(harness, app_data, &own, &theirs, "Mine.");
    }
}

/// Without a change to that text elsewhere, yours is saved, also when another
/// app changed something else in the file.
#[test]
fn instructions_you_type_are_saved_unless_they_changed_elsewhere() {
    for waits in [false, true] {
        for recolored in [false, true] {
            let Some(mut opened) = garden(waits) else {
                return;
            };
            let harness = &mut opened.harness;
            type_instructions(harness, Some("Mine."));
            if recolored {
                let file = orb_file(&opened.root, "Garden");
                let file = file.replace("color: null", "color: green");
                std::fs::write(opened.root.join("Orbs/Garden/Garden.md"), file).unwrap();
            }
            press(harness, Key::Tab);
            wait_until(harness, |_| {
                orb_file(&opened.root, "Garden").ends_with("---\nMine.\n")
            });
            settle(harness);
            let file = orb_file(&opened.root, "Garden");
            assert_eq!(file.contains("color: green"), recolored, "{waits}");
            assert_eq!(instructions(harness).as_deref(), Some("Mine."));
            assert_eq!(harness.state().app().notice_text(), None);
        }
    }
}

/// Another app's change shows without a notice when you typed nothing, also
/// with the keyboard in the field and Noura behind that app.
#[test]
fn instructions_another_app_changes_show_without_a_notice() {
    for waits in [false, true] {
        for inside in [false, true] {
            let Some(mut opened) = garden(waits) else {
                return;
            };
            let harness = &mut opened.harness;
            if inside {
                type_instructions(harness, None);
                harness.input_mut().focused = false;
                settle(harness);
            }
            let theirs = orb_file(&opened.root, "Garden") + "Theirs.\n";
            std::fs::write(opened.root.join("Orbs/Garden/Garden.md"), &theirs).unwrap();
            wait_until(harness, |harness| {
                instructions(harness).as_deref() == Some("Theirs.")
            });
            press(harness, Key::Tab);
            settle(harness);
            assert_eq!(orb_file(&opened.root, "Garden"), theirs);
            assert!(harness.state().app().notice().is_none());
        }
    }
}

/// The stable ID in the file of the Orb `name`.
fn id_of(root: &std::path::Path, name: &str) -> String {
    let mut folders = vec![root.join("Orbs")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.file_stem().is_some_and(|stem| stem == name) {
                let text = std::fs::read_to_string(&path).unwrap();
                let id = text.lines().find_map(|line| line.strip_prefix("id: "));
                return id.unwrap().to_owned();
            }
        }
    }
    panic!("no file is named {name}");
}
