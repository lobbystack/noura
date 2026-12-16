//! Orbs Home through AccessKit: the rail and the sidebar count what waits
//! for you, the sidebar lists Home then the Orbs, the box starts a run of
//! the Orb you pick on this device, Running follows a run's steps, Done
//! lists the week's runs under a closed heading, empty sections hide, the
//! first run shows only the default Orb, the box and suggestions, and the
//! page fits the docked side panel.

use crate::support;
use std::{
    collections::HashSet,
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex, atomic::AtomicUsize, atomic::Ordering},
    time::Duration,
};

use app_core::{
    App, Platform, ViewKind, ViewNode,
    account::{AccountAction, AccountBackend, AccountPhase, AccountScreen, DeviceEntry, Id},
    ai_client::{
        AiProviderEventStream, AiProviderStreamEvent, AiStreamer, AiToolCall,
        ResolvedAiStreamRequest, Result,
    },
    folder_sync::{FolderSyncAction, FolderSyncBackend, FolderSyncPhase, FolderSyncScreen},
};
use egui::{Key, Modifiers, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{
    FakePicker, FakeSystem, create_workspace, harness_on,
    kit::{Ui, open_page},
    plugins::{self, AI},
    press, press_with, settle, wait_until,
};

/// The box's name while it starts runs of the default Orb.
const BOX: &str = "What should Noura do?";

/// The default Orb's ID.
const DEFAULT_ORB: &str = "orb_00000000000000000000000000";

/// A model that searches the notes, reads the first one it found, then
/// answers.
#[derive(Default)]
struct Steps {
    requests: AtomicUsize,
}

impl AiStreamer for Steps {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        let results = request
            .messages
            .iter()
            .flat_map(|message| &message.content)
            .filter(|part| matches!(part, app_core::ai_client::AiContentPart::ToolResult { .. }))
            .count();
        let call = |name: &str, arguments: serde_json::Value| AiProviderStreamEvent::Completed {
            usage: None,
            stop_reason: None,
            tool_calls: vec![AiToolCall {
                call_id: format!("call_{name}"),
                name: name.into(),
                arguments,
            }],
        };
        let events = match results {
            0 => vec![Ok(call(
                "noura__search_notes",
                serde_json::json!({ "query": "launch" }),
            ))],
            1 => vec![Ok(call(
                "noura__read",
                serde_json::json!({ "path": "Launch.md" }),
            ))],
            _ => vec![
                Ok(AiProviderStreamEvent::TextDelta(
                    "We ship May 4.".to_owned(),
                )),
                Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: Vec::new(),
                }),
            ],
        };
        Box::pin(async move {
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

/// Holds each tool call until the test lets its tool go.
#[derive(Default)]
struct Gate {
    let_go: Mutex<HashSet<String>>,
}

impl Gate {
    fn hold(&self, tool: &str) {
        for _ in 0..3000 {
            if self.let_go.lock().unwrap().contains(tool) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn let_go(&self, tool: &str) {
        self.let_go.lock().unwrap().insert(tool.to_owned());
    }
}

/// An account signed in on this device, whose ID run records name.
struct SignedIn;

/// This device's ID in the account.
const THIS_DEVICE: Id = Id([0x5a; 16]);

impl AccountBackend for SignedIn {
    fn screen(&self) -> AccountScreen {
        AccountScreen {
            server: "https://sync.example.com".into(),
            phase: AccountPhase::SignedIn(Box::new(app_core::account::SignedInView {
                devices: vec![DeviceEntry {
                    device: THIS_DEVICE,
                    fingerprint: "5a5a".into(),
                    how: "Started the account".into(),
                    this_device: true,
                    recovery: false,
                    removed: false,
                }],
                ..Default::default()
            })),
            ..AccountScreen::default()
        }
    }

    fn act(&self, _action: AccountAction) {}

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

/// A workspace that syncs.
struct Syncing;

impl FolderSyncBackend for Syncing {
    fn screen(&self) -> FolderSyncScreen {
        FolderSyncScreen {
            phase: FolderSyncPhase::On,
            ..FolderSyncScreen::default()
        }
    }

    fn act(&self, _action: FolderSyncAction) {}

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}

    fn attach(&self, _engine: Option<Arc<app_core::folder_sync::WorkspaceEngine>>) {}
}

struct Opened {
    harness: Ui,
    root: PathBuf,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// How the workspace starts.
#[derive(Default)]
struct Setup {
    /// Set up the provider Local.
    provider: bool,
    /// The workspace syncs, so run records name this device.
    syncs: bool,
    /// Files the workspace holds, by path.
    files: Vec<(String, String)>,
}

/// A workspace with the AI plugin on, opened on Orbs. `None` when the
/// plugin isn't built.
fn opened(setup: Setup) -> Option<Opened> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    create_workspace(app_data.path(), &root);
    for (path, text) in &setup.files {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    plugins::install_shipped(app_data.path(), parent.path(), &[AI], true)?;
    if setup.provider {
        support::set_up_provider(app_data.path());
    }
    let system = FakeSystem::new(Platform::current());
    let syncs = setup.syncs;
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |app| {
        app.set_ai_client(Arc::new(Steps::default()));
        if syncs {
            app.set_account_backend(Arc::new(SignedIn));
            app.set_folder_sync_backend(Arc::new(Syncing));
        }
    });
    settle(&mut harness);
    open_page(&mut harness, "Orbs");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBox, "Home")
            .is_some()
    });
    Some(Opened {
        harness,
        root,
        _folders: (app_data, parent),
    })
}

fn app(harness: &mut Ui) -> &mut App {
    harness.state_mut().app_mut()
}

/// The names of the Orbs the sidebar lists, each with how it stands.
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

/// The page's section headings, top to bottom.
fn sections(harness: &Ui) -> Vec<String> {
    harness
        .query_all(By::new().role(Role::Heading))
        .filter_map(|node| node.accesskit_node().label())
        .filter(|label| {
            [
                "Waiting for you",
                "Running",
                "Scheduled",
                "Suggested",
                "Done",
            ]
            .contains(&label.as_str())
        })
        .collect()
}

/// Each run row's title and description, top to bottom.
fn rows(harness: &Ui) -> Vec<(String, String)> {
    harness
        .query_all(By::new().role(Role::Link))
        .filter(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|label| !["Orbs", "Files", "Tasks"].contains(&label.as_str()))
        })
        .filter(|node| {
            // The rail's pages are links too.
            node.accesskit_node()
                .parent()
                .and_then(|parent| parent.label())
                .is_none_or(|label| label != "Pages")
        })
        .map(|node| {
            let node = node.accesskit_node();
            (
                node.label().unwrap_or_default(),
                node.description().unwrap_or_default(),
            )
        })
        .collect()
}

/// The detail at the end of the run row titled `title`, as the plugin
/// drew it.
fn row_detail(harness: &Ui, title: &str) -> Option<String> {
    fn find(node: &ViewNode, title: &str) -> Option<Option<String>> {
        if let ViewKind::LinkRow {
            title: shown,
            detail,
            ..
        } = &node.kind
            && shown == title
        {
            return Some(detail.clone());
        }
        node.children.iter().find_map(|child| find(child, title))
    }
    let frame = harness.state().app().plugin_frame();
    let view = frame.page("plugin:ai:ai")?.as_ref().ok()?;
    find(view.root(), title).flatten()
}

/// Type `text` in the box `name`.
fn write(harness: &mut Ui, name: &str, text: &str) {
    harness
        .get_by_role_and_label(Role::MultilineTextInput, name)
        .focus();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MultilineTextInput, name)
        .type_text(text);
    settle(harness);
}

/// The run records under `folder`, by path, with their text.
fn records(root: &Path, folder: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut stack = vec![root.join(folder)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("orb-run_"))
            {
                let text = std::fs::read_to_string(&path).unwrap();
                let relative = path.strip_prefix(root).unwrap().to_string_lossy().into();
                found.push((relative, text));
            }
        }
    }
    found
}

/// The value of `key` in a record's frontmatter.
fn field(record: &str, key: &str) -> Option<String> {
    record
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}: ")))
        .map(str::to_owned)
}

/// This platform's name for this device.
fn this_device() -> &'static str {
    match Platform::current() {
        Platform::MacOs => "This Mac",
        Platform::Windows => "This PC",
        Platform::Linux => "This computer",
        Platform::Ios | Platform::Android => "This device",
    }
}

/// A run record's file, ended `status` at `finished`, titled `title`.
fn record(id: &str, title: &str, status: &str, quiet: bool, finished: &str) -> (String, String) {
    let text = format!(
        "---\nid: {id}\ntype: orb-run\norb_id: orb_00000000000000000000000000\n\
         chat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\ntitle: {title}\nstarted_by: you\n\
         status: {status}\nquiet: {quiet}\nfinished: {finished}\ncreated: {finished}\n\
         updated: {finished}\n---\n"
    );
    (
        format!("Chats/garden--5r8c0c/Runs/2026-11-21/{id}.md"),
        text,
    )
}

/// `days` days before now, in RFC 3339.
fn days_ago(days: i64) -> String {
    let then = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(days * 24);
    then.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[test]
fn the_rail_counts_what_waits() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    let rail = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Navigation, "Pages")
            .get_by_role_and_label(Role::Link, "Orbs")
            .accesskit_node()
            .description()
    };
    let home = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::ListBox, "Home")
            .get_by_role_and_label(Role::ListBoxOption, "Home")
            .accesskit_node()
            .description()
    };
    // Nothing waits: no count anywhere.
    assert!(
        rail(harness).is_none_or(|said| said.parse::<u32>().is_err()),
        "{:?}",
        rail(harness)
    );
    assert_eq!(home(harness), None);

    // Someone widens an Orb, so it waits for review.
    app(harness).create_orb("Research").unwrap();
    wait_until(harness, |harness| orbs(harness) == ["Noura", "Research"]);
    let path = opened.root.join("Orbs/Research/Research.md");
    let widened = std::fs::read_to_string(&path)
        .unwrap()
        .replace("network: []", "network:\n- api.github.com");
    std::fs::write(&path, widened).unwrap();
    let harness = &mut opened.harness;
    app(harness).rescan();
    wait_until(harness, |harness| {
        orbs(harness) == ["Noura", "Research, Review"]
    });
    wait_until(harness, |harness| rail(harness).as_deref() == Some("1"));
    wait_until(harness, |harness| home(harness).as_deref() == Some("1"));
}

#[test]
fn the_sidebar_lists_home_then_orbs() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness).create_orb("Research").unwrap();
    wait_until(harness, |harness| orbs(harness) == ["Noura", "Research"]);
    // The rail item and the tab read Orbs.
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, "Orbs");
    harness.get_by_role_and_label(Role::Tab, "Orbs (preview)");

    // New Orb, Home, then the Orbs, top to bottom, Home selected.
    let top = |node: egui_kittest::Node<'_>| node.rect().min.y;
    let new_orb = top(harness.get_by_role_and_label(Role::Button, "New Orb"));
    let home = harness.get_by_role_and_label(Role::ListBox, "Home");
    let home_item = home.get_by_role_and_label(Role::ListBoxOption, "Home");
    assert_eq!(home_item.accesskit_node().is_selected(), Some(true));
    let home_top = top(home_item);
    let noura = top(harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Noura"));
    let research = top(harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, "Research"));
    assert!(new_orb < home_top && home_top < noura && noura < research);

    // Each Orb has its avatar, and a working one its dot.
    let frame = harness.state().app().plugin_frame();
    let sidebar = frame.sidebar("plugin:ai:ai").unwrap().as_ref().unwrap();
    let mut avatars = Vec::new();
    fn walk(node: &ViewNode, avatars: &mut Vec<(String, bool)>) {
        if let ViewKind::Item { label, avatar, .. } = &node.kind {
            avatars.push((label.clone(), avatar.is_some()));
        }
        for child in &node.children {
            walk(child, avatars);
        }
    }
    walk(sidebar.root(), &mut avatars);
    assert_eq!(
        avatars,
        [
            ("Home".to_owned(), false),
            ("Noura".to_owned(), true),
            ("Research".to_owned(), true)
        ]
    );
    // A paused Orb says so after its name.
    let research = app(harness)
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.title == "Research")
        .unwrap();
    app(harness)
        .set_orb_paused(&research.id, true, &research.revision)
        .unwrap();
    wait_until(harness, |harness| {
        orbs(harness) == ["Noura", "Research, Paused"]
    });

    // Selecting an Orb opens its thread; Home comes back from the sidebar.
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
    harness
        .get_by_role_and_label(Role::ListBox, "Home")
        .get_by_role_and_label(Role::ListBoxOption, "Home")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness.query_by_role_and_label(Role::Form, BOX).is_some()
    });
}

#[test]
fn the_composer_starts_a_run() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        syncs: true,
        files: vec![("Launch.md".into(), "# Launch\n\nWe ship May 4.\n".into())],
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    let form = harness.get_by_role_and_label(Role::Form, BOX);
    // The chips carry their names; the place is this device.
    form.get_by_role_and_label(Role::ComboBox, "Orb");
    let place = form.get_by_role_and_label(Role::ComboBox, "Where it runs");
    assert_eq!(place.value().as_deref(), Some(this_device()));
    // The menu picks a place, checked and kept as the next run's place.
    place.click();
    settle(harness);
    let picked = harness.get_by_role_and_label(Role::MenuItem, this_device());
    assert_eq!(picked.accesskit_node().is_selected(), Some(true));
    picked.click();
    settle(harness);
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Form, BOX)
            .get_by_role_and_label(Role::ComboBox, "Where it runs")
            .value()
            .as_deref(),
        Some(this_device())
    );
    let form = harness.get_by_role_and_label(Role::Form, BOX);
    form.get_by_role_and_label(Role::Button, "Repeat");
    form.get_by_role_and_label(Role::Button, "Start");

    // Shift-Return adds a line, and starts nothing.
    write(harness, BOX, "Find the launch date");
    press_with(harness, Modifiers::SHIFT, Key::Enter);
    write(harness, BOX, "and say it");
    let typed = harness
        .get_by_role_and_label(Role::MultilineTextInput, BOX)
        .value()
        .unwrap_or_default();
    assert_eq!(typed, "Find the launch date\nand say it");
    assert!(records(&opened.root, "Chats").is_empty());

    // Return starts the run on this device and opens it.
    let harness = &mut opened.harness;
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Message Noura")
            .is_some()
    });
    wait_until(&mut opened.harness, |_| {
        records(&opened.root, "Chats")
            .first()
            .is_some_and(|(_, record)| field(record, "status").as_deref() == Some("succeeded"))
    });
    let records = records(&opened.root, "Chats");
    assert_eq!(records.len(), 1, "{records:?}");
    let (_, record) = &records[0];
    assert_eq!(field(record, "orb_id").as_deref(), Some(DEFAULT_ORB));
    assert_eq!(
        field(record, "title").as_deref(),
        Some("Find the launch date")
    );
    assert_eq!(
        field(record, "executor"),
        Some(THIS_DEVICE.to_hex()),
        "{record}"
    );
    // Your message, both lines of it, opens the run's chat.
    let harness = &mut opened.harness;
    let yours = harness.get_by_role_and_label(Role::Article, "You");
    let said: Vec<String> = yours
        .query_all(By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .collect();
    assert_eq!(said.join("\n"), "Find the launch date\nand say it");
}

#[test]
fn home_messages_go_to_the_right_thread() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    let research = app(harness).create_orb("Research").unwrap();
    wait_until(harness, |harness| orbs(harness) == ["Noura", "Research"]);
    let home = |harness: &mut Ui| {
        harness
            .get_by_role_and_label(Role::ListBox, "Home")
            .get_by_role_and_label(Role::ListBoxOption, "Home")
            .click();
        settle(harness);
        wait_until(harness, |harness| {
            harness.query_all(By::new().role(Role::Form)).any(|form| {
                form.accesskit_node()
                    .label()
                    .is_some_and(|label| label.starts_with("What should"))
            })
        });
    };

    // Two messages to the default Orb start two plain chats.
    for message in ["First question", "Second question"] {
        home(harness);
        write(harness, BOX, message);
        press(harness, Key::Enter);
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(Role::Form, "Message Noura")
                .is_some()
        });
        wait_until(harness, |harness| {
            harness
                .state()
                .app()
                .orbs_home()
                .unwrap()
                .running
                .is_empty()
        });
    }
    let chats: HashSet<Option<String>> = records(&opened.root, "Chats")
        .iter()
        .map(|(_, record)| field(record, "chat_id"))
        .collect();
    assert_eq!(chats.len(), 2, "{chats:?}");
    let harness = &mut opened.harness;

    // Picking Research names it in the box, and its message goes to its
    // thread.
    home(harness);
    harness
        .get_by_role_and_label(Role::Form, BOX)
        .get_by_role_and_label(Role::ComboBox, "Orb")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "Research")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "What should Research do?")
            .is_some()
    });
    write(harness, "What should Research do?", "Compare providers");
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Message Research")
            .is_some()
    });
    let thread = app(harness)
        .orbs()
        .unwrap()
        .into_iter()
        .find(|orb| orb.id == research.id)
        .and_then(|orb| orb.thread);
    assert!(thread.is_some());
    let runs = records(&opened.root, "Orbs/Research");
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(field(&runs[0].1, "orb_id"), Some(research.id.clone()));
    assert_eq!(field(&runs[0].1, "chat_id"), thread);
    assert_eq!(
        field(&runs[0].1, "title").as_deref(),
        Some("Compare providers")
    );
}

#[test]
fn running_rows_follow_the_run() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        files: vec![("Launch.md".into(), "# Launch\n\nWe ship May 4.\n".into())],
        ..Setup::default()
    }) else {
        return;
    };
    let gate = Arc::new(Gate::default());
    let held = gate.clone();
    let harness = &mut opened.harness;
    app(harness).set_ai_tool_gate(Some(Arc::new(move |tool: &str| held.hold(tool))));
    write(harness, BOX, "When do we launch?");
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Message Noura")
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::ListBox, "Home")
        .get_by_role_and_label(Role::ListBoxOption, "Home")
        .click();
    settle(harness);

    // The row names the run, its step, where it runs and how long.
    let running = |step: &str| {
        (
            "When do we launch?".to_owned(),
            format!("{step}, {}", this_device()),
        )
    };
    wait_until(harness, |harness| {
        rows(harness) == [running("Searching notes")]
    });
    assert_eq!(sections(harness), ["Running"]);
    assert_eq!(
        row_detail(harness, "When do we launch?").as_deref(),
        Some("Just now")
    );

    gate.let_go("noura__search_notes");
    wait_until(harness, |harness| {
        rows(harness) == [running("Reading Launch.md")]
    });

    // Once it ends, it leaves Running for Done.
    gate.let_go("noura__read");
    wait_until(harness, |harness| sections(harness) == ["Done"]);

    // A click opens its chat.
    harness.get_by_role_and_label(Role::Button, "Done").click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Link, "When do we launch?")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Message Noura")
            .is_some()
    });
}

#[test]
fn done_lists_the_week() {
    // The first run changed two files, one of them twice.
    let (path, mut tidied) = record(
        "orb-run_01jd8x3k9q2m7v4c6b1n0p5r81",
        "Tidy the client list",
        "succeeded",
        false,
        &days_ago(1),
    );
    // A call's key and a file's revision: 64 hex digits each.
    let key = "534f".repeat(16);
    let rev = "9f86".repeat(16);
    for line in [
        format!("- created `Clients/Acme.md` \u{b7} to {rev} \u{b7} key {key}"),
        format!("- edited `Clients/Acme.md` \u{b7} from {rev} \u{b7} to {rev} \u{b7} key {key}"),
        format!("- edited `Clients/Beta.md` \u{b7} from {rev} \u{b7} to {rev} \u{b7} key {key}"),
    ] {
        tidied.push_str(&line);
        tidied.push('\n');
    }
    let files = vec![
        (path, tidied),
        record(
            "orb-run_01jd8x3k9q2m7v4c6b1n0p5r82",
            "Morning brief",
            "succeeded",
            true,
            &days_ago(2),
        ),
        record(
            "orb-run_01jd8x3k9q2m7v4c6b1n0p5r83",
            "Book the photographer",
            "failed",
            false,
            &days_ago(3),
        ),
        record(
            "orb-run_01jd8x3k9q2m7v4c6b1n0p5r84",
            "Last month's invoices",
            "succeeded",
            false,
            &days_ago(10),
        ),
    ];
    let Some(mut opened) = opened(Setup {
        provider: true,
        files,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    // Closed, with how many it holds.
    wait_until(harness, |harness| sections(harness) == ["Done"]);
    let done = harness.get_by_role_and_label(Role::Button, "Done");
    assert_eq!(done.accesskit_node().data().is_expanded(), Some(false));
    assert_eq!(done.accesskit_node().description().as_deref(), Some("3"));
    assert!(rows(harness).is_empty());

    done.click();
    settle(harness);
    let shown = |ended: &str| format!("{ended}, {}", this_device());
    assert_eq!(
        rows(harness),
        [
            (
                "Tidy the client list".to_owned(),
                shown("Done \u{b7} 2 files")
            ),
            ("Morning brief".to_owned(), shown("Nothing new")),
            ("Book the photographer".to_owned(), shown("Failed")),
        ]
    );
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Button, "Done")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(true)
    );
}

/// A run Undo run took back says Undone, not how it ended or how many
/// files it changed.
#[test]
fn an_undone_run_says_undone() {
    let (path, mut undone) = record(
        "orb-run_01jd8x3k9q2m7v4c6b1n0p5r81",
        "Tidy the client list",
        "succeeded",
        false,
        &days_ago(1),
    );
    undone = undone.replacen("quiet: false\n", "quiet: false\nundo: undone\n", 1);
    let key = "534f".repeat(16);
    let rev = "9f86".repeat(16);
    undone.push_str(&format!(
        "- created `Clients/Acme.md` \u{b7} to {rev} \u{b7} key {key}\n"
    ));
    let Some(mut opened) = opened(Setup {
        provider: true,
        files: vec![(path, undone)],
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    wait_until(harness, |harness| sections(harness) == ["Done"]);
    harness.get_by_role_and_label(Role::Button, "Done").click();
    settle(harness);
    assert_eq!(
        rows(harness),
        [(
            "Tidy the client list".to_owned(),
            format!("Undone, {}", this_device())
        )]
    );
}

#[test]
fn empty_sections_hide() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        files: vec![record(
            "orb-run_01jd8x3k9q2m7v4c6b1n0p5r84",
            "Last month's invoices",
            "succeeded",
            false,
            &days_ago(10),
        )],
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    // Past the first run, Home has its title and its box, and nothing
    // else: no section draws empty, heading included.
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Heading, "Orbs")
            .is_some()
    });
    harness.get_by_role_and_label(Role::Form, BOX);
    assert_eq!(sections(harness), Vec::<String>::new());
    assert!(rows(harness).is_empty());
}

#[test]
fn first_run_layout() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    assert!(harness.state().app().orbs_home().unwrap().first_run);
    // The default Orb's avatar stands in for the title, over the box.
    harness.get_by_role_and_label(Role::Form, BOX);
    assert!(
        harness
            .query_by_role_and_label(Role::Heading, "Orbs")
            .is_none()
    );
    let page = harness.state().app().plugin_frame();
    let view = page.page("plugin:ai:ai").unwrap().as_ref().unwrap();
    let column = &view.root().children[0];
    assert!(matches!(column.kind, ViewKind::Column { width: 640 }));
    assert!(matches!(column.children[0].kind, ViewKind::Avatar(_)));
    assert_eq!(sections(harness), Vec::<String>::new());
}

#[test]
fn first_run_without_a_provider() {
    let Some(mut opened) = opened(Setup::default()) else {
        return;
    };
    let harness = &mut opened.harness;
    // Choose a model takes the box's place.
    wait_until(harness, |harness| {
        harness.query_by_label("Choose a model").is_some()
    });
    assert!(harness.query_by_role_and_label(Role::Form, BOX).is_none());
    harness.get_by_role_and_label(Role::Button, "Continue with ChatGPT");
    harness
        .get_by_role_and_label(Role::Button, "Other providers")
        .click();
    settle(harness);
    // Other providers opens Settings on the AI providers.
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_some_and(|settings| {
                settings
                    .query_by_role_and_label(Role::Group, "Anthropic")
                    .is_some()
            })
    });
}

#[test]
fn home_fits_the_side_panel() {
    let Some(mut opened) = opened(Setup {
        provider: true,
        files: vec![("Launch.md".into(), "# Launch\n\nWe ship May 4.\n".into())],
        ..Setup::default()
    }) else {
        return;
    };
    let gate = Arc::new(Gate::default());
    let held = gate.clone();
    let harness = &mut opened.harness;
    app(harness).set_ai_tool_gate(Some(Arc::new(move |tool: &str| held.hold(tool))));
    write(harness, BOX, "When do we launch?");
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, "Message Noura")
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::ListBox, "Home")
        .get_by_role_and_label(Role::ListBoxOption, "Home")
        .click();
    settle(harness);
    wait_until(harness, |harness| !rows(harness).is_empty());

    // Home beside the Inbox, in a side panel 320 points wide.
    open_page(harness, "Files");
    let app = app(harness);
    app.set_side_panel_width(320.0);
    app.open_page_in_side_panel("plugin:ai:ai");
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, "Side panel")
            .is_some_and(|panel| panel.query_by_role_and_label(Role::Form, BOX).is_some())
    });
    let panel = harness.get_by_role_and_label(Role::Complementary, "Side panel");
    let form = panel.get_by_role_and_label(Role::Form, BOX);
    // The chips fold into one menu.
    assert!(
        form.query_by_role_and_label(Role::ComboBox, "Orb")
            .is_none()
    );
    form.get_by_role_and_label(Role::Button, "More").click();
    settle(harness);
    harness.get_by_role_and_label(Role::MenuItem, this_device());
    press(harness, Key::Escape);
    // A run row drops its place: once the run reaches its search, which
    // the gate holds, the row says only what the run does.
    let step = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Complementary, "Side panel")
            .get_by_role_and_label(Role::Link, "When do we launch?")
            .accesskit_node()
            .description()
    };
    wait_until(harness, |harness| {
        step(harness).as_deref() == Some("Searching notes")
    });
    assert_eq!(step(harness).as_deref(), Some("Searching notes"));
    gate.let_go("noura__search_notes");
    gate.let_go("noura__read");
}
