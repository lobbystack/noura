//! The approval sheet through AccessKit: its title and the line under it,
//! no raw argument name, tool or plugin ID anywhere in it, Allow and the
//! four choices its menu offers with the record each one signs, Escape
//! denying, and a page read whose address a search result gave running
//! without the sheet while one the model built asks.

use crate::support;
use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use app_core::{
    AiToolDetail, AiToolPrompt, Platform, PluginAvatar, PluginColor,
    ai_client::{
        AiProviderEventStream, AiProviderStreamEvent, AiStreamer, AiToolCall,
        ResolvedAiStreamRequest, Result,
    },
    web_client::{
        NativeSearch, WebAccessFuture, WebAccessProvider, WebClient, WebFetchRequest,
        WebFetchResponse, WebSearchRequest, WebSearchResponse, WebSearchResult,
    },
};
use egui::{Key, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{
    FakePicker, FakeSystem, create_workspace, harness_with,
    kit::{Ui, focused},
    plugins::{self, CHAT, ORBS, TASKS},
    press, set_up_provider, settle, wait_until,
};

/// The chat message box.
const MESSAGE: &str = "Ask anything";

/// What you ask the default Orb in each test.
const ASKED: &str = "Add a note to water the tomatoes";

/// The sheet before writing the note.
const CREATE: &str = "Change Notes/Water the tomatoes.md";

/// The part of Allow that opens its menu.
const MORE: &str = "More ways to allow";

/// When the runs in these tests happen: 10:00 in New York, where the
/// test system's clock is.
const NOW: &str = "2026-12-14T15:00:00Z";

/// A provider that makes each call of `calls` in turn, one a request,
/// then answers Done.
pub(crate) struct Script {
    requests: AtomicUsize,
    calls: Vec<(&'static str, serde_json::Value)>,
}

impl Script {
    pub(crate) fn new(calls: Vec<(&'static str, serde_json::Value)>) -> Self {
        Self {
            requests: AtomicUsize::new(0),
            calls,
        }
    }
}

impl AiStreamer for Script {
    fn stream(
        &self,
        _request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let index = self.requests.fetch_add(1, Ordering::SeqCst);
        let call = self.calls.get(index).cloned();
        Box::pin(async move {
            let events = match call {
                Some((name, arguments)) => vec![Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: vec![AiToolCall {
                        call_id: format!("call_{index}"),
                        name: name.to_owned(),
                        arguments,
                    }],
                })],
                None => vec![
                    Ok(AiProviderStreamEvent::TextDelta("Done.".into())),
                    Ok(AiProviderStreamEvent::Completed {
                        usage: None,
                        stop_reason: None,
                        tool_calls: Vec::new(),
                    }),
                ],
            };
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

/// The address a search for anything finds.
const FOUND: &str = "https://garden.example.com/tomatoes";

/// A web that finds [`FOUND`] for any search, answers any page read, and
/// records the pages read.
#[derive(Default)]
struct Web {
    fetched: Arc<Mutex<Vec<String>>>,
}

impl WebClient for Web {
    fn provider(&self, _native: Option<NativeSearch>) -> Arc<dyn WebAccessProvider> {
        Arc::new(WebOf(self.fetched.clone()))
    }
}

impl Web {
    fn fetched(&self) -> Vec<String> {
        self.fetched.lock().unwrap().clone()
    }
}

struct WebOf(Arc<Mutex<Vec<String>>>);

impl WebAccessProvider for WebOf {
    fn search(&self, request: WebSearchRequest) -> WebAccessFuture<'_, WebSearchResponse> {
        Box::pin(async move {
            Ok(WebSearchResponse {
                results: vec![WebSearchResult {
                    title: format!("{} guide", request.query),
                    url: FOUND.into(),
                    snippet: "Water and feed tomatoes weekly.".into(),
                }],
                response_bytes: 256,
            })
        })
    }

    fn fetch(&self, request: WebFetchRequest) -> WebAccessFuture<'_, WebFetchResponse> {
        let url = request.url.to_string();
        self.0.lock().unwrap().push(url.clone());
        Box::pin(async move {
            Ok(WebFetchResponse {
                url,
                status: 200,
                content_type: Some("text/html".into()),
                content: "Plant them in full sun.".into(),
                response_bytes: 64,
                truncated: false,
            })
        })
    }
}

struct Sheet {
    harness: Ui,
    workspace: PathBuf,
    web: Arc<Web>,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace with `files`, Tasks and AI on, the provider Local set up
/// and Ask before the AI changes your workspace on, where the model makes
/// `calls` in turn once `start` sends your message.
fn chat(
    files: &[(&str, &str)],
    calls: Vec<(&'static str, serde_json::Value)>,
    start: impl FnOnce(&mut Ui),
) -> Option<Sheet> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let workspace = parent.path().join("Garden");
    create_workspace(app_data.path(), &workspace);
    for (path, text) in files {
        let path = workspace.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    plugins::install_shipped(app_data.path(), parent.path(), &[TASKS, CHAT, ORBS], true)?;
    set_up_provider(app_data.path());
    let system = FakeSystem::new(Platform::current());
    system.set_now(NOW);
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    let web = Arc::new(Web::default());
    let app = harness.state_mut().app_mut();
    app.set_ai_client(Arc::new(Script::new(calls)));
    app.set_web_client(web.clone());
    app.set_ai_asks_before_changes(true).unwrap();
    settle(&mut harness);
    // These tests drive a scripted provider one call at a time; keep the
    // daily suggestion prompt out of its queue.
    harness
        .state_mut()
        .app_mut()
        .set_ai_suggestions(false)
        .unwrap();
    start(&mut harness);
    Some(Sheet {
        harness,
        workspace,
        web,
        _folders: (app_data, parent),
    })
}

/// Send `text` to the default Orb from its page.
pub(crate) fn send(harness: &mut Ui, text: &str) {
    support::kit::open_page(harness, "Chat");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, MESSAGE)
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::Form, MESSAGE)
        .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
        .focus();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Form, MESSAGE)
        .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
        .type_text(text);
    settle(harness);
    harness
        .get_by_role_and_label(Role::Form, MESSAGE)
        .get_by_role_and_label(Role::Button, "Send")
        .click();
    settle(harness);
}

/// The default Orb asked to write the note Water the tomatoes.
fn asking_to_create() -> Option<Sheet> {
    let mut sheet = chat(
        &[],
        vec![(
            "write",
            serde_json::json!({
                "path": "Notes/Water the tomatoes.md",
                "content": "Water the tomatoes.\n",
            }),
        )],
        |harness| send(harness, ASKED),
    )?;
    wait_for_sheet(&mut sheet.harness, CREATE);
    Some(sheet)
}

pub(crate) fn wait_for_sheet(harness: &mut Ui, title: &str) {
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, title)
            .is_some()
    });
}

fn wait_until_answered(harness: &mut Ui, title: &str) {
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, title)
            .is_none()
            && harness
                .query_all(By::new().role(Role::Label))
                .any(|label| label.accesskit_node().value().as_deref() == Some("Done."))
    });
}

/// The text of each label under `node`, as it shows.
pub(crate) fn shown(node: &egui_kittest::Node<'_>) -> Vec<String> {
    node.query_all(By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .collect()
}

/// Every name, value and description in `node` and under it.
pub(crate) fn words(node: &egui_kittest::Node<'_>) -> Vec<String> {
    let own = node.accesskit_node();
    let mut words: Vec<String> = [own.label(), own.value(), own.description()]
        .into_iter()
        .flatten()
        .collect();
    for under in node.query_all(By::new()) {
        let found = under.accesskit_node();
        words.extend(
            [found.label(), found.value(), found.description()]
                .into_iter()
                .flatten(),
        );
    }
    words
}

/// The approval records in `workspace`, as text.
fn records(workspace: &Path) -> Vec<String> {
    let mut records = Vec::new();
    for run in std::fs::read_dir(workspace.join(".noura/approvals"))
        .into_iter()
        .flatten()
        .flatten()
    {
        for file in std::fs::read_dir(run.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            records.push(std::fs::read_to_string(file.path()).unwrap());
        }
    }
    records
}

/// The labels of the menu open now.
fn menu(harness: &Ui) -> Vec<String> {
    harness
        .query_all(By::new().role(Role::MenuItem))
        .filter_map(|item| item.accesskit_node().label())
        .collect()
}

/// The sheet names the action in the kernel's words, with the Orb and the
/// run under it and the call's one field by its label, and holds no raw
/// argument name, tool ID or plugin ID. Deny leads, focused, then Allow
/// and the part of it that opens its menu; Escape denies.
#[test]
fn the_sheet_reads_in_words_and_escape_denies() {
    let Some(mut sheet) = asking_to_create() else {
        return;
    };
    let harness = &mut sheet.harness;
    let dialog = harness.get_by_role_and_label(Role::AlertDialog, CREATE);
    assert_eq!(
        shown(&dialog),
        [CREATE, &format!("Noura · {ASKED}"), "Water the tomatoes.\n",]
    );
    let all = words(&dialog);
    for raw in ["content", "path", "write", "Noura · write"] {
        assert!(!all.iter().any(|word| word == raw), "{raw} in {all:?}");
    }
    assert!(
        !all.iter()
            .any(|word| word.contains("__") || word.contains('{')),
        "{all:?}"
    );
    assert!(dialog.query_by_role(Role::RadioGroup).is_none());
    let buttons: Vec<String> = dialog
        .query_all(By::new().role(Role::Button))
        .filter_map(|button| button.accesskit_node().label())
        .collect();
    assert_eq!(buttons, ["Deny", "Allow", MORE]);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    assert_eq!(focused(harness).as_deref(), Some("Deny"));

    press(harness, Key::Escape);
    wait_until_answered(harness, CREATE);
    assert!(!sheet.workspace.join("Notes/Water the tomatoes.md").exists());
    assert!(records(&sheet.workspace).is_empty());
}

/// Allow allows the call once, and Allow's menu offers this run, an hour
/// and today; each signs its own record. A plain chat has no Orb file, so
/// the menu offers no Always.
#[test]
fn allow_and_its_menu_sign_each_scope() {
    for (choice, scope) in [
        (None, "once".to_owned()),
        (Some("Allow for this run"), "run".to_owned()),
        (
            Some("Allow for 1 hour"),
            "until 2026-12-14T16:00:00Z".to_owned(),
        ),
        (Some("Allow today"), "until 2026-12-15T05:00:00Z".to_owned()),
    ] {
        let Some(mut sheet) = asking_to_create() else {
            return;
        };
        let harness = &mut sheet.harness;
        // The call waits until the test looked at the record, since the
        // run's end tidies this once and this run's records away.
        let release = Arc::new(AtomicBool::new(false));
        let held = release.clone();
        harness
            .state_mut()
            .app_mut()
            .set_ai_tool_gate(Some(Arc::new(move |_: &str| {
                while !held.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            })));
        match choice {
            None => harness
                .get_by_role_and_label(Role::AlertDialog, CREATE)
                .get_by_role_and_label(Role::Button, "Allow")
                .click(),
            Some(choice) => {
                harness
                    .get_by_role_and_label(Role::AlertDialog, CREATE)
                    .get_by_role_and_label(Role::Button, MORE)
                    .click();
                settle(harness);
                assert_eq!(
                    menu(harness),
                    ["Allow for this run", "Allow for 1 hour", "Allow today"]
                );
                assert_eq!(
                    harness
                        .get_by_role_and_label(Role::Button, MORE)
                        .accesskit_node()
                        .data()
                        .is_expanded(),
                    Some(true)
                );
                assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
                harness
                    .get_by_role_and_label(Role::MenuItem, choice)
                    .click();
            }
        }
        let workspace = sheet.workspace.clone();
        wait_until(harness, |_| !records(&workspace).is_empty());
        let signed = records(&workspace);
        assert_eq!(signed.len(), 1, "{choice:?}: {signed:?}");
        assert!(
            signed[0].contains(&format!("\nscope: {scope}\n")),
            "{choice:?}: {}",
            signed[0]
        );
        release.store(true, Ordering::SeqCst);
        wait_until_answered(harness, CREATE);
        assert!(workspace.join("Notes/Water the tomatoes.md").exists());
    }
}

/// A project and a note outside it.
const GARDEN_FILES: &[(&str, &str)] = &[
    (
        "Projects/Garden/Garden.md",
        "---\nid: project_01jd8x3k9q2m7v4c6b1n0p5r8g\ntype: project\nstatus: active\n---\nGrow.\n",
    ),
    (
        "Notes/Secret.md",
        "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nThe safe's code.\n",
    ),
];

/// Create the Orb Meetings on this device, narrowed to read only the
/// project Garden, which needs no review, and send it `message`.
fn meetings_reads_garden(harness: &mut Ui, root: &Path, message: &str) {
    let app = harness.state_mut().app_mut();
    let created = app.create_orb("Meetings").unwrap();
    let path = root.join("Orbs/Meetings/Meetings.md");
    let file = std::fs::read_to_string(&path).unwrap();
    let narrowed = file.replacen("reads: []\n", "reads:\n- '[[Garden]]'\n", 1);
    assert_ne!(file, narrowed, "{file}");
    std::fs::write(&path, narrowed).unwrap();
    app.rescan();
    settle(harness);
    harness
        .state_mut()
        .app_mut()
        .send_to_orb(&created.id, message)
        .unwrap();
}

/// A read outside the Orb's reads asks, and the menu's last choice allows
/// that note always: it lands in the Orb's file.
#[test]
fn always_allow_adds_the_path_to_the_orb_s_file() {
    let Some(mut sheet) = chat(
        GARDEN_FILES,
        vec![("read", serde_json::json!({ "path": "Notes/Secret.md" }))],
        |_| {},
    ) else {
        return;
    };
    let harness = &mut sheet.harness;
    support::kit::open_page(harness, "Orbs");
    meetings_reads_garden(harness, &sheet.workspace, "Read the secret note.");
    let title = "Read Notes/Secret.md";
    // The Orb's call waits inline inside its conversation, and Details opens the sheet.
    let line = "Read Notes/Secret.md, Meetings";
    wait_until(harness, |harness| {
        harness
            .query_by_role(Role::Log)
            .and_then(|log| log.query_by_role_and_label(Role::Group, line))
            .is_some()
    });
    assert!(
        harness
            .query_by_role_and_label(Role::List, "Waiting for you")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Group, line)
        .get_by_role_and_label(Role::Button, "Details")
        .click();
    settle(harness);
    wait_for_sheet(harness, title);
    // The sheet gives the Orb the color the AI plugin's sidebar gives it.
    let frame = harness.state().app().plugin_frame();
    let sidebar = frame.sidebar("plugin:orbs:orbs").unwrap().as_ref().unwrap();
    fn avatar_of(node: &app_core::ViewNode, name: &str) -> Option<PluginAvatar> {
        if let app_core::ViewKind::Item { label, avatar, .. } = &node.kind
            && label == name
        {
            return avatar.clone();
        }
        node.children
            .iter()
            .find_map(|child| avatar_of(child, name))
    }
    let listed = avatar_of(sidebar.root(), "Meetings").unwrap();
    let asked = harness.state().app().ai_tool_prompt().unwrap();
    assert_eq!(asked.avatar.color, listed.color);
    assert_eq!(asked.avatar.text, listed.text);
    let dialog = harness.get_by_role_and_label(Role::AlertDialog, title);
    // The title names the note, so nothing repeats it.
    assert_eq!(shown(&dialog), [title, "Meetings · Meetings"]);
    dialog.get_by_role_and_label(Role::Button, MORE).click();
    settle(harness);
    assert_eq!(
        menu(harness),
        [
            "Allow for this run",
            "Allow for 1 hour",
            "Allow today",
            "Always allow Notes/Secret.md"
        ]
    );
    harness
        .get_by_role_and_label(Role::MenuItem, "Always allow Notes/Secret.md")
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, title)
            .is_none()
    });
    let file = std::fs::read_to_string(sheet.workspace.join("Orbs/Meetings/Meetings.md")).unwrap();
    assert!(file.contains("- '[[Secret]]'"), "{file}");
}

/// After a search, a page read whose address a result holds verbatim runs
/// without the sheet; one whose address the model built asks, with the
/// host in the title and the whole address once under it.
#[test]
fn a_search_result_s_address_opens_and_a_built_one_asks() {
    let built = "https://garden.example.com/tomatoes?ref=chat";
    let Some(mut sheet) = chat(
        &[],
        vec![
            ("web_search", serde_json::json!({ "query": "tomato care" })),
            ("web_fetch", serde_json::json!({ "url": FOUND })),
            ("web_fetch", serde_json::json!({ "url": built })),
        ],
        |harness| send(harness, "Find a tomato guide"),
    ) else {
        return;
    };
    let harness = &mut sheet.harness;
    let title = "Open garden.example.com";
    wait_for_sheet(harness, title);
    assert_eq!(sheet.web.fetched(), [FOUND], "the result's page opened");
    let dialog = harness.get_by_role_and_label(Role::AlertDialog, title);
    assert_eq!(
        shown(&dialog),
        [
            title,
            "Noura · Find a tomato guide",
            built,
            "After a web search."
        ]
    );
    assert!(
        !words(&dialog)
            .iter()
            .any(|word| word == "url" || word == "URL")
    );
    press(harness, Key::Escape);
    wait_until_answered(harness, title);
    assert_eq!(
        sheet.web.fetched(),
        [FOUND],
        "the built address stayed shut"
    );
}

/// A long run title is cut between words with an ellipsis, and the whole
/// line stays the accessible name.
#[test]
fn a_long_run_title_is_cut_between_words() {
    let Some(mut sheet) = chat(&[], Vec::new(), |_| {}) else {
        return;
    };
    let harness = &mut sheet.harness;
    let run_title = "Compare the Italian number providers and draft the email to the board about \
                     pricing and porting";
    harness
        .state_mut()
        .app_mut()
        .show_ai_prompt(AiToolPrompt::sample(
            (
                "Client mail",
                PluginAvatar {
                    text: Some("C".to_owned()),
                    color: Some(PluginColor::Green),
                },
            ),
            run_title,
            "Send an email",
            vec![AiToolDetail::Field {
                label: "To".to_owned(),
                value: "anna@acme.co".to_owned(),
            }],
            None,
        ));
    settle(harness);
    let dialog = harness.get_by_role_and_label(Role::AlertDialog, "Send an email");
    let context = format!("Client mail · {run_title}");
    let line = dialog
        .query_all(By::new().role(Role::Label))
        .find(|label| label.accesskit_node().label().as_deref() == Some(context.as_str()))
        .unwrap_or_else(|| panic!("no line named {context}: {:?}", words(&dialog)));
    let value = line.accesskit_node().value().unwrap();
    assert!(value.ends_with('\u{2026}'), "{value}");
    let kept = value.trim_end_matches('\u{2026}');
    assert!(context.starts_with(kept), "{value}");
    assert!(
        context[kept.len()..].starts_with(' '),
        "cut between words: {value}"
    );
}

/// A long command folds under what it's for, and one click shows all of it.
#[test]
fn a_long_command_folds_under_what_its_for() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    settle(&mut harness);
    let script = "set -e\ncd \"$NOURA_WORKSPACE\"\nls Notes\nwc -l Notes/*.md\nrm Notes/Old.md";
    harness
        .state_mut()
        .app_mut()
        .show_ai_prompt(AiToolPrompt::sample(
            (
                "Planner",
                PluginAvatar {
                    text: None,
                    color: None,
                },
            ),
            "Morning summary",
            "Run a command",
            vec![
                AiToolDetail::Field {
                    label: "What the AI says it's for".to_owned(),
                    value: "Count your notes".to_owned(),
                },
                AiToolDetail::Command(script.to_owned()),
            ],
            None,
        ));
    settle(&mut harness);
    let shown = words(&harness.get_by_role_and_label(Role::AlertDialog, "Run a command"));
    let purpose = shown
        .iter()
        .position(|line| line.contains("Count your notes"));
    let command = shown.iter().position(|line| line.starts_with("set -e"));
    assert!(purpose.is_some() && purpose < command, "{shown:?}");
    assert!(shown[command.unwrap()].ends_with('\u{2026}'), "{shown:?}");
    harness
        .get_by_role_and_label(Role::Button, "Show the whole command")
        .click();
    settle(&mut harness);
    let shown = words(&harness.get_by_role_and_label(Role::AlertDialog, "Run a command"));
    assert!(shown.iter().any(|line| line == script), "{shown:?}");
}
